//! Vanilla `ResourceOrIdArgument` and `SlotSourceArgument`: a datapack element by id, or written
//! inline as SNBT.

use pumpkin_data::slot_ranges::{SLOT_RANGE_ALL_NAMES, get_slot_range};
use pumpkin_data::translation;
use pumpkin_protocol::java::client::play::LootContextSet;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::text::TextComponent;
use serde_json::Value;

use crate::command::CommandSource;
use crate::command::argument_types::FromStringReader;
use crate::command::argument_types::argument_type::{ArgumentType, JavaClientArgumentType};
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::snbt::SnbtParser;
use crate::command::string_reader::StringReader;
use crate::command::suggestion::suggestions::{Suggestions, SuggestionsBuilder};
use crate::world::loot::slots::validate_slot_source;

const ERROR_FAILED_TO_PARSE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_RESOURCE_OR_ID_FAILED_TO_PARSE,
    translation::java::ARGUMENT_RESOURCE_OR_ID_FAILED_TO_PARSE,
);

pub const ERROR_NO_SUCH_ELEMENT: CommandErrorType<2> = CommandErrorType::new(
    translation::java::ARGUMENT_RESOURCE_OR_ID_NO_SUCH_ELEMENT,
    translation::java::ARGUMENT_RESOURCE_OR_ID_NO_SUCH_ELEMENT,
);

/// A parsed element: its JSON (an id stays a string) and the name messages use for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceOrInline {
    pub name: Option<String>,
    pub value: Value,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResourceOrIdArgumentType {
    /// Also takes a slot range name such as `container.*`.
    SlotSource,
    ItemModifier,
    Predicate,
    LootTable(LootContextSet),
}

impl ResourceOrIdArgumentType {
    const fn registry(self) -> &'static str {
        match self {
            Self::SlotSource => "minecraft:slot_source",
            Self::ItemModifier => "minecraft:item_modifier",
            Self::Predicate => "minecraft:predicate",
            Self::LootTable(_) => "minecraft:loot_table",
        }
    }

    fn ids(self, source: &CommandSource) -> Vec<String> {
        let datapacks = &source.server().datapack_manager;
        match self {
            Self::SlotSource => datapacks.get_slot_source_ids(),
            Self::ItemModifier => datapacks.get_item_modifier_ids(),
            Self::Predicate => datapacks.get_predicate_ids(),
            Self::LootTable(_) => datapacks.get_loot_table_names(),
        }
    }

    fn exists(self, source: &CommandSource, id: &str) -> bool {
        let datapacks = &source.server().datapack_manager;
        match self {
            Self::SlotSource => datapacks.get_slot_source(id),
            Self::ItemModifier => datapacks.get_item_modifier(id),
            Self::Predicate => datapacks.get_predicate(id),
            Self::LootTable(_) => return datapacks.get_loot_table(id).is_some(),
        }
        .is_some()
    }

    fn validate(self, value: &Value) -> Result<(), String> {
        use pumpkin_util::loot_table::parser::{
            parse_condition_with_predicates, parse_loot_table_with_predicates,
        };
        let predicates = |name: &str| pumpkin_data::loot_table::get_loot_predicate(name).cloned();
        let valid = match self {
            Self::SlotSource => return validate_slot_source(value),
            Self::ItemModifier => {
                let table = serde_json::json!({ "pools": [], "functions": value });
                parse_loot_table_with_predicates(&table.to_string(), &predicates).is_some()
            }
            Self::Predicate => parse_condition_with_predicates(value, &predicates).is_some(),
            Self::LootTable(_) => {
                parse_loot_table_with_predicates(&value.to_string(), &predicates).is_some()
            }
        };
        if valid {
            Ok(())
        } else {
            Err(format!("Not a valid element: {value}"))
        }
    }

    fn read(
        self,
        reader: &mut StringReader,
        source: Option<&CommandSource>,
    ) -> Result<ResourceOrInline, CommandSyntaxError> {
        if self == Self::SlotSource {
            let start = reader.cursor();
            reader.read_until_space();
            let name = reader.string()[start..reader.cursor()].to_string();
            if get_slot_range(&name).is_some() {
                return Ok(ResourceOrInline {
                    value: serde_json::json!({
                        "type": "minecraft:slot_range",
                        "slots": name,
                    }),
                    name: Some(name),
                });
            }
            reader.set_cursor(start);
        }

        if matches!(reader.peek(), Some('{' | '[' | '"' | '\'')) {
            let tag = SnbtParser::parse_for_commands(reader)?;
            let value = pumpkin_protocol::ser::nbt_tag_to_json_ext(&tag, true);
            self.validate(&value).map_err(|message| {
                ERROR_FAILED_TO_PARSE.create(reader, TextComponent::text(message))
            })?;
            return Ok(ResourceOrInline { name: None, value });
        }

        let id = Identifier::from_reader(reader)?.to_string();
        if source.is_some_and(|source| !self.exists(source, &id)) {
            return Err(ERROR_NO_SUCH_ELEMENT.create(
                reader,
                TextComponent::text(id),
                TextComponent::text(self.registry()),
            ));
        }
        Ok(ResourceOrInline {
            name: Some(id.clone()),
            value: Value::String(id),
        })
    }

    pub fn get<'a>(
        context: &'a CommandContext,
        name: &str,
    ) -> Result<&'a ResourceOrInline, CommandSyntaxError> {
        context.get_argument(name)
    }
}

impl ArgumentType<CommandSource> for ResourceOrIdArgumentType {
    type Item = ResourceOrInline;

    fn parse(&self, reader: &mut StringReader) -> Result<Self::Item, CommandSyntaxError> {
        self.read(reader, None)
    }

    fn parse_with_source(
        &self,
        reader: &mut StringReader,
        source: &CommandSource,
    ) -> Result<Self::Item, CommandSyntaxError> {
        self.read(reader, Some(source))
    }

    fn client_side_parser(&self) -> JavaClientArgumentType {
        match self {
            Self::SlotSource => JavaClientArgumentType::SlotSource,
            Self::ItemModifier => JavaClientArgumentType::LootModifier,
            Self::Predicate => JavaClientArgumentType::LootPredicate,
            Self::LootTable(set) => JavaClientArgumentType::LootTable(*set),
        }
    }

    fn list_suggestions(
        &self,
        context: &CommandContext,
        builder: SuggestionsBuilder,
    ) -> Suggestions {
        let builder = if *self == Self::SlotSource {
            builder.filter_and_suggest(&SLOT_RANGE_ALL_NAMES)
        } else {
            builder
        };
        builder
            .filter_and_suggest_iter(self.ids(&context.source))
            .build()
    }

    fn examples(&self) -> Vec<String> {
        examples!("foo", "foo:bar", "012", "{}", "true")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_source_reads_ranges_ids_and_inline_sources() {
        let parse = |text: &str| {
            ResourceOrIdArgumentType::SlotSource.read(&mut StringReader::new(text), None)
        };
        let range = parse("container.* with").unwrap();
        assert_eq!(range.name.as_deref(), Some("container.*"));
        assert_eq!(range.value["slots"], "container.*");
        let id = parse("foo:bar").unwrap();
        assert_eq!(id.value, Value::String("foo:bar".to_owned()));
        let inline = parse(r#"[{type:"slot_range",slots:"hotbar.0"},{type:empty}] with"#).unwrap();
        assert_eq!(inline.name, None);
        assert_eq!(inline.value.as_array().unwrap().len(), 2);
        assert!(parse(r#"{type:"slot_range",slots:"nowhere"}"#).is_err());
    }
}
