use pumpkin_data::custom_item;
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::RegistryKey;
use pumpkin_data::translation;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::math::bounds::IntBounds;
use pumpkin_util::text::TextComponent;

use crate::argument_types::FromStringReader;
use crate::argument_types::argument_type::{ArgumentType, JavaClientArgumentType};
use crate::argument_types::item::{ERROR_MALFORMED_COMPONENT, ERROR_UNKNOWN_COMPONENT};
use crate::component_predicate::{
    ComponentPredicate, ExactComponent, component_by_name, find_tag, has_component, int_bounds,
};
use crate::context::command_context::CommandContext;
use crate::errors::command_syntax_error::CommandSyntaxError;
use crate::errors::error_types::CommandErrorType;
use crate::snbt::SnbtParser;
use crate::string_reader::StringReader;
use crate::suggestion::suggestions::{Suggestions, SuggestionsBuilder};

pub const ERROR_UNKNOWN_ITEM: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_ITEM_ID_INVALID,
    translation::java::ARGUMENT_ITEM_ID_INVALID,
);

pub const ERROR_UNKNOWN_TAG: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENTS_ITEM_TAG_UNKNOWN,
    translation::java::ARGUMENTS_ITEM_TAG_UNKNOWN,
);

pub const ERROR_UNKNOWN_PREDICATE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENTS_ITEM_PREDICATE_UNKNOWN,
    translation::java::ARGUMENTS_ITEM_PREDICATE_UNKNOWN,
);

pub const ERROR_MALFORMED_PREDICATE: CommandErrorType<2> = CommandErrorType::new(
    translation::java::ARGUMENTS_ITEM_PREDICATE_MALFORMED,
    translation::java::ARGUMENTS_ITEM_PREDICATE_MALFORMED,
);

/// What the argument says about the item itself.
#[derive(Clone)]
enum ItemType {
    Any,
    Item(&'static Item),
    Tag(&'static pumpkin_data::tag::Tag),
    /// A plugin's item: a vanilla item with the plugin's components.
    Custom(Box<ItemStack>),
}

#[derive(Clone)]
enum Test {
    Count(IntBounds),
    Present(DataComponent),
    Equals(ExactComponent),
    Matches(ComponentPredicate),
}

#[derive(Clone)]
struct Condition {
    negated: bool,
    test: Test,
}

impl Condition {
    fn test(&self, stack: &ItemStack) -> bool {
        let result = match &self.test {
            Test::Count(bounds) => bounds.matches(i32::from(stack.item_count)),
            Test::Present(component) => has_component(stack, *component),
            Test::Equals(exact) => exact.test(stack),
            Test::Matches(predicate) => predicate.test(stack),
        };
        result != self.negated
    }
}

/// An item, an item tag or `*`, with conditions on the components of the stack.
#[derive(Clone)]
pub struct ItemPredicate {
    item: ItemType,
    /// Every entry must hold, through any of its alternatives.
    conditions: Vec<Vec<Condition>>,
}

impl ItemPredicate {
    /// The predicate every stack matches.
    #[must_use]
    pub const fn any() -> Self {
        Self {
            item: ItemType::Any,
            conditions: Vec::new(),
        }
    }

    #[must_use]
    pub fn test(&self, stack: &ItemStack) -> bool {
        let item_matches = match &self.item {
            ItemType::Any => true,
            ItemType::Item(item) => stack.get_item().id == item.id,
            ItemType::Tag(tag) => tag.contains(stack.get_item().id),
            ItemType::Custom(template) => custom_item::is_made_from(stack, template),
        };
        item_matches
            && self
                .conditions
                .iter()
                .all(|alternatives| alternatives.iter().any(|condition| condition.test(stack)))
    }
}

fn read_item_type(reader: &mut StringReader) -> Result<ItemType, CommandSyntaxError> {
    match reader.peek() {
        Some('*') => {
            reader.skip();
            Ok(ItemType::Any)
        }
        Some('#') => {
            reader.skip();
            let id = Identifier::from_reader(reader)?.to_string();
            find_tag(RegistryKey::Item, &id)
                .map(|tag| ItemType::Tag(tag))
                .ok_or_else(|| ERROR_UNKNOWN_TAG.create(reader, TextComponent::text(id)))
        }
        _ => {
            let id = Identifier::from_reader(reader)?.to_string();
            if let Some(template) = custom_item::get(&id) {
                return Ok(ItemType::Custom(Box::new(template)));
            }
            Item::from_registry_key(&id)
                .map(ItemType::Item)
                .ok_or_else(|| ERROR_UNKNOWN_ITEM.create(reader, TextComponent::text(id)))
        }
    }
}

fn read_value(reader: &mut StringReader) -> Result<NbtTag, CommandSyntaxError> {
    reader.skip();
    reader.skip_whitespace();
    SnbtParser::parse_for_commands(reader)
}

/// Reads `component`, `component=value` or `predicate~value`.
fn read_test(reader: &mut StringReader) -> Result<Test, CommandSyntaxError> {
    reader.skip_whitespace();
    let id = Identifier::from_reader(reader)?.to_string();
    let after_id = reader.cursor();
    reader.skip_whitespace();
    let is_count = id == "minecraft:count";

    if reader.peek() == Some('~') {
        if !is_count && !ComponentPredicate::is_type(&id) {
            reader.set_cursor(after_id);
            return Err(ERROR_UNKNOWN_PREDICATE.create(reader, TextComponent::text(id)));
        }
        let value = read_value(reader)?;
        let test = if is_count {
            int_bounds(&value).map(Test::Count)
        } else {
            ComponentPredicate::decode(&id, &value).map(Test::Matches)
        };
        return test.map_err(|message| {
            ERROR_MALFORMED_PREDICATE.create(
                reader,
                TextComponent::text(id),
                TextComponent::text(message),
            )
        });
    }

    let component = component_by_name(&id).filter(|component| !component.is_transient());
    if !is_count && component.is_none() {
        reader.set_cursor(after_id);
        return Err(ERROR_UNKNOWN_COMPONENT.create(reader, TextComponent::text(id)));
    }
    if reader.peek() != Some('=') {
        // A bare `count` holds for every stack.
        return Ok(component.map_or_else(|| Test::Count(IntBounds::new_at_least(0)), Test::Present));
    }
    let value = read_value(reader)?;
    component
        .map_or_else(
            || int_bounds(&value).map(Test::Count),
            |component| {
                ExactComponent::read(component, &value)
                    .map(Test::Equals)
                    .ok_or_else(|| "Invalid value".into())
            },
        )
        .map_err(|message| {
            ERROR_MALFORMED_COMPONENT.create(
                reader,
                TextComponent::text(id),
                TextComponent::text(message),
            )
        })
}

fn read_condition(reader: &mut StringReader) -> Result<Condition, CommandSyntaxError> {
    reader.skip_whitespace();
    let negated = reader.peek() == Some('!');
    if negated {
        reader.skip();
    }
    Ok(Condition {
        negated,
        test: read_test(reader)?,
    })
}

/// Reads the conditions after their `[`: `,` separates those that must all hold, `|` the
/// alternatives of one.
fn read_conditions(reader: &mut StringReader) -> Result<Vec<Vec<Condition>>, CommandSyntaxError> {
    let mut conditions = Vec::new();
    reader.skip_whitespace();
    if reader.peek() != Some(']') {
        loop {
            let mut alternatives = vec![read_condition(reader)?];
            reader.skip_whitespace();
            while reader.peek() == Some('|') {
                reader.skip();
                alternatives.push(read_condition(reader)?);
                reader.skip_whitespace();
            }
            conditions.push(alternatives);
            if reader.peek() != Some(',') {
                break;
            }
            reader.skip();
        }
    }
    reader.expect(']')?;
    Ok(conditions)
}

pub struct ItemPredicateArgumentType;

impl<S: crate::source::CommandSource> ArgumentType<S> for ItemPredicateArgumentType {
    type Item = ItemPredicate;

    fn parse(&self, reader: &mut StringReader) -> Result<Self::Item, CommandSyntaxError> {
        let item = read_item_type(reader)?;
        let after_item = reader.cursor();
        reader.skip_whitespace();
        let conditions = if reader.peek() == Some('[') {
            reader.skip();
            read_conditions(reader)?
        } else {
            reader.set_cursor(after_item);
            Vec::new()
        };
        Ok(ItemPredicate { item, conditions })
    }

    fn client_side_parser(&self) -> JavaClientArgumentType {
        JavaClientArgumentType::ItemPredicate
    }

    fn examples(&self) -> Vec<String> {
        [
            "*",
            "stick",
            "minecraft:stick",
            "stick[custom_data={foo:bar}]",
            "stick[custom_data]",
            "stick[!custom_data]",
            "#stick",
            "#stick[custom_data={foo:bar}]",
            "#stick[custom_data~{foo:bar}]",
        ]
        .map(str::to_string)
        .to_vec()
    }

    fn list_suggestions(
        &self,
        _context: &CommandContext<S>,
        builder: SuggestionsBuilder,
    ) -> Suggestions {
        builder.build()
    }
}

impl ItemPredicateArgumentType {
    pub fn get<S: crate::source::CommandSource>(
        context: &CommandContext<S>,
        name: &str,
    ) -> Result<ItemPredicate, CommandSyntaxError> {
        Ok(context.get_argument::<ItemPredicate>(name)?.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::argument_types::item::ItemStackArgumentType;
    use crate::source::DummySource;

    fn parse(text: &str) -> Result<ItemPredicate, CommandSyntaxError> {
        let mut reader = StringReader::new(text);
        let predicate = ArgumentType::<DummySource>::parse(&ItemPredicateArgumentType, &mut reader);
        if predicate.is_ok() {
            assert_eq!(reader.remaining_part(), "", "{text}");
        }
        predicate
    }

    fn stack(text: &str, count: u8) -> ItemStack {
        let mut reader = StringReader::new(text);
        let mut stack =
            ArgumentType::<DummySource>::parse(&ItemStackArgumentType, &mut reader).unwrap();
        stack.item_count = count;
        stack
    }

    #[track_caller]
    fn check(stack: &ItemStack, matching: &[&str], other: &[&str]) {
        for text in matching {
            assert!(parse(text).unwrap().test(stack), "{text} should match");
        }
        for text in other {
            assert!(!parse(text).unwrap().test(stack), "{text} should not match");
        }
    }

    #[track_caller]
    fn check_error(text: &str, key: &str) {
        let error = parse(text).err().expect(text);
        assert!(
            format!("{:?}", error.message).contains(key),
            "{text}: {:?}",
            error.message
        );
    }

    #[test]
    fn item_types() {
        let sword = stack("diamond_sword", 1);
        check(
            &sword,
            &["*", "diamond_sword", "#swords", "*[]", "diamond_sword [ ]"],
            &["stick", "#axes", "*[count=2]"],
        );
        check_error("nothing", translation::java::ARGUMENT_ITEM_ID_INVALID);
        check_error("#nothing", translation::java::ARGUMENTS_ITEM_TAG_UNKNOWN);
    }

    #[test]
    fn stops_before_the_next_argument() {
        let mut reader = StringReader::new("stick 5");
        ArgumentType::<DummySource>::parse(&ItemPredicateArgumentType, &mut reader)
            .ok()
            .unwrap();
        assert_eq!(reader.remaining_part(), " 5");
    }

    #[test]
    fn components_by_value_and_presence() {
        let sword = stack("diamond_sword[damage=5,custom_data={foo:1b,bar:[1,2]}]", 1);
        check(
            &sword,
            &[
                "*[damage=5]",
                "*[damage]",
                "*[custom_data={foo:1b,bar:[1,2]}]",
                "*[!damage=0]",
                "*[ ! unbreakable , damage = 5 ]",
                "*[damage=0|damage=5]",
            ],
            &[
                "*[damage=0]",
                "*[!damage]",
                "*[custom_data={foo:1b}]",
                "*[damage=5,unbreakable]",
                "*[damage=0|unbreakable]",
            ],
        );
    }

    #[test]
    fn component_predicates() {
        let sword = stack(
            "diamond_sword[damage=5,custom_data={foo:1b,bar:[1,2]},enchantments={sharpness:3}]",
            1,
        );
        check(
            &sword,
            &[
                "*[damage~{damage:{min:1,max:5}}]",
                "*[damage~{durability:{min:1000}}]",
                "*[custom_data~{foo:1b}]",
                "*[custom_data~'{bar:[2]}']",
                "*[enchantments~[{enchantments:'sharpness',levels:{min:3}}]]",
                "*[enchantments~[{enchantments:['smite','minecraft:sharpness']}]]",
                "*[attribute_modifiers~{modifiers:{size:2}}]",
                "*[max_damage~{}]",
            ],
            &[
                "*[damage~{damage:{min:6}}]",
                "*[custom_data~{foo:1}]",
                "*[enchantments~[{levels:{min:4}}]]",
                "*[enchantments~[{enchantments:'smite'}]]",
                "*[unbreakable~{}]",
                "*[container~{}]",
            ],
        );
    }

    #[test]
    fn container_contents_and_potions() {
        let chest = stack(
            "chest[container=[{slot:0,item:{id:stick,count:3}},{slot:5,item:{id:dirt,count:1}}]]",
            1,
        );
        check(
            &chest,
            &[
                "*[container~{items:{size:2}}]",
                "*[container~{items:{contains:[{items:'stick',count:3}]}}]",
                "*[container~{items:{count:[{test:{items:'stick'},count:1}]}}]",
                "*[container=[{slot:5,item:{id:dirt,count:1}},{slot:0,item:{id:stick,count:3}}]]",
            ],
            &[
                "*[container~{items:{contains:[{items:'stone'}]}}]",
                "*[container=[{slot:0,item:{id:stick,count:3}}]]",
            ],
        );
        let potion = stack("potion[potion_contents={potion:strong_swiftness}]", 1);
        check(
            &potion,
            &[
                "*[potion_contents~{potions:'strong_swiftness'}]",
                "*[potion_contents~{effects:{contains:[{speed:{amplifier:1}}]}}]",
            ],
            &[
                "*[potion_contents~{potions:['swiftness','water']}]",
                "*[potion_contents~{effects:{contains:[{speed:{amplifier:0}}]}}]",
            ],
        );
    }

    #[test]
    fn count_is_a_component_and_a_predicate() {
        check(
            &stack("stick", 5),
            &["*[count=5]", "*[count~{min:2}]", "*[count]"],
            &["*[count={max:4}]", "*[count~6]", "*[!count]"],
        );
    }

    #[test]
    fn malformed_conditions() {
        use translation::java;
        check_error("*[nothing]", java::ARGUMENTS_ITEM_COMPONENT_UNKNOWN);
        check_error("*[nothing=1]", java::ARGUMENTS_ITEM_COMPONENT_UNKNOWN);
        check_error("*[nothing~{}]", java::ARGUMENTS_ITEM_PREDICATE_UNKNOWN);
        check_error("*[damage='a']", java::ARGUMENTS_ITEM_COMPONENT_MALFORMED);
        check_error("*[damage~5]", java::ARGUMENTS_ITEM_PREDICATE_MALFORMED);
        check_error(
            "*[count~{min:3,max:1}]",
            java::ARGUMENTS_ITEM_PREDICATE_MALFORMED,
        );
        for text in ["*[damage", "*[damage,]", "*[damage=5", "*[damage|]"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
