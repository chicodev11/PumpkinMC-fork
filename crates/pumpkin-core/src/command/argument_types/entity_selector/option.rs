use crate::command::argument_types::FromStringReader;
use crate::command::argument_types::entity_selector::parser::{
    EntitySelectorParser, EntitySelectorParserSuggestions, Flags,
};
use crate::command::argument_types::entity_selector::{
    EntitySelectorPredicate, ExpectedProgress, Order,
};
use crate::command::argument_types::nbt::EXPECTED_COMPOUND_ERROR_TYPE;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::string_reader::StringReader;
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use pumpkin_data::entity::EntityType;
use pumpkin_data::translation;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::GameMode;
use pumpkin_util::identifier::{Identifier, VANILLA_NAMESPACE};
use pumpkin_util::math::bounds::{DoubleBounds, FloatDegreeBounds, IntBounds};
use pumpkin_util::text::TextComponent;
use std::collections::HashMap;
use std::hash::Hash;
use std::str::FromStr;

pub const UNKNOWN_OPTION_ERROR_TYPE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_UNKNOWN,
    translation::java::ARGUMENT_ENTITY_OPTIONS_UNKNOWN,
);
pub const INAPPLICABLE_OPTION_ERROR_TYPE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_INAPPLICABLE,
    translation::java::ARGUMENT_ENTITY_OPTIONS_INAPPLICABLE,
);
pub const DISTANCE_NEGATIVE_ERROR_TYPE: CommandErrorType<0> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_DISTANCE_NEGATIVE,
    translation::java::ARGUMENT_ENTITY_OPTIONS_DISTANCE_NEGATIVE,
);
pub const LEVEL_NEGATIVE_ERROR_TYPE: CommandErrorType<0> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_LEVEL_NEGATIVE,
    translation::java::ARGUMENT_ENTITY_OPTIONS_LEVEL_NEGATIVE,
);
pub const LIMIT_TOO_SMALL_ERROR_TYPE: CommandErrorType<0> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_LIMIT_TOOSMALL,
    translation::java::ARGUMENT_ENTITY_OPTIONS_LIMIT_TOOSMALL,
);
pub const SORT_UNKNOWN_ERROR_TYPE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_SORT_IRREVERSIBLE,
    translation::java::ARGUMENT_ENTITY_OPTIONS_SORT_IRREVERSIBLE,
);
pub const GAMEMODE_INVALID_ERROR_TYPE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_MODE_INVALID,
    translation::java::ARGUMENT_ENTITY_OPTIONS_MODE_INVALID,
);
pub const TYPE_INVALID_ERROR_TYPE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_ENTITY_OPTIONS_TYPE_INVALID,
    translation::java::ARGUMENT_ENTITY_OPTIONS_TYPE_INVALID,
);

/// Options to customize an [`EntitySelectorParser`].
///
/// These can be used in commands while specifying entity selectors.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum EntitySelectorOption {
    Name,
    Distance,
    Level,
    X,
    Y,
    Z,
    Dx,
    Dy,
    Dz,
    XRotation,
    YRotation,
    Limit,
    Sort,
    Gamemode,
    Team,
    Type,
    Tag,
    Nbt,
    Scores,
    Advancements,
    Predicate,
}

impl EntitySelectorOption {
    pub const VALUES: [Self; 21] = [
        Self::Name,
        Self::Distance,
        Self::Level,
        Self::X,
        Self::Y,
        Self::Z,
        Self::Dx,
        Self::Dy,
        Self::Dz,
        Self::XRotation,
        Self::YRotation,
        Self::Limit,
        Self::Sort,
        Self::Gamemode,
        Self::Team,
        Self::Type,
        Self::Tag,
        Self::Nbt,
        Self::Scores,
        Self::Advancements,
        Self::Predicate,
    ];
}

/// Parses `{key=value,…}`, where a comma may trail or be missing.
fn parse_entries<K: Eq + Hash, V>(
    reader: &mut StringReader,
    parse_key: impl Fn(&mut StringReader) -> Result<K, CommandSyntaxError>,
    parse_value: impl Fn(&mut StringReader) -> Result<V, CommandSyntaxError>,
) -> Result<HashMap<K, V>, CommandSyntaxError> {
    let mut entries = HashMap::new();
    reader.expect('{')?;
    reader.skip_whitespace();
    while reader.can_read_char() && reader.peek() != Some('}') {
        reader.skip_whitespace();
        let key = parse_key(reader)?;
        reader.skip_whitespace();
        reader.expect('=')?;
        reader.skip_whitespace();
        entries.insert(key, parse_value(reader)?);
        reader.skip_whitespace();
        if reader.peek() == Some(',') {
            reader.skip();
        }
    }
    reader.expect('}')?;
    Ok(entries)
}

/// Implements parsing for a coordinate option.
macro_rules! coordinate_option_impl {
    ($parser:ident, $vector:ident, $axis:ident) => {{
        $parser.set_flag(Flags::WORLD_LIMITED, true);
        $parser.$vector.$axis = Some($parser.reader.read_double()?);
        Ok(())
    }};
}

/// Implements parsing for a rotation option.
macro_rules! rotation_option_impl {
    ($parser:ident, $axis:ident) => {{
        $parser.rotation.$axis = Some(FloatDegreeBounds::from_reader($parser.reader)?);
        Ok(())
    }};
}

pub struct InvalidEntitySelectorOptionError;

impl FromStr for EntitySelectorOption {
    type Err = InvalidEntitySelectorOptionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "name" => Ok(Self::Name),
            "distance" => Ok(Self::Distance),
            "level" => Ok(Self::Level),
            "x" => Ok(Self::X),
            "y" => Ok(Self::Y),
            "z" => Ok(Self::Z),
            "dx" => Ok(Self::Dx),
            "dy" => Ok(Self::Dy),
            "dz" => Ok(Self::Dz),
            "x_rotation" => Ok(Self::XRotation),
            "y_rotation" => Ok(Self::YRotation),
            "limit" => Ok(Self::Limit),
            "sort" => Ok(Self::Sort),
            "gamemode" => Ok(Self::Gamemode),
            "team" => Ok(Self::Team),
            "type" => Ok(Self::Type),
            "tag" => Ok(Self::Tag),
            "nbt" => Ok(Self::Nbt),
            "scores" => Ok(Self::Scores),
            "advancements" => Ok(Self::Advancements),
            "predicate" => Ok(Self::Predicate),
            _ => Err(InvalidEntitySelectorOptionError),
        }
    }
}

impl EntitySelectorOption {
    /// Returns the name required to specify this option.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Distance => "distance",
            Self::Level => "level",
            Self::X => "x",
            Self::Y => "y",
            Self::Z => "z",
            Self::Dx => "dx",
            Self::Dy => "dy",
            Self::Dz => "dz",
            Self::XRotation => "x_rotation",
            Self::YRotation => "y_rotation",
            Self::Limit => "limit",
            Self::Sort => "sort",
            Self::Gamemode => "gamemode",
            Self::Team => "team",
            Self::Type => "type",
            Self::Tag => "tag",
            Self::Nbt => "nbt",
            Self::Scores => "scores",
            Self::Advancements => "advancements",
            Self::Predicate => "predicate",
        }
    }

    /// Returns the name required to specify this option as a [`TextComponent`].
    pub fn name_component(self) -> TextComponent {
        TextComponent::text(self.name())
    }

    fn inapplicable_error(self, reader: &StringReader) -> CommandSyntaxError {
        INAPPLICABLE_OPTION_ERROR_TYPE.create(reader, self.name_component())
    }

    /// Modifies the provided [`EntitySelectorParser`].
    ///
    /// Any required fields will be parsed by this method using [`StringReader`]
    /// methods, and any required predicates will be added.
    /// Any found errors will be returned.
    #[allow(clippy::too_many_lines)]
    pub fn modify_parser(
        self,
        parser: &mut EntitySelectorParser,
    ) -> Result<(), CommandSyntaxError> {
        let i = parser.reader.cursor();
        match self {
            Self::Distance => {
                let bounds = DoubleBounds::from_reader(parser.reader)?;
                if bounds.min().is_some_and(|n| n < 0.0) || bounds.max().is_some_and(|n| n < 0.0) {
                    parser.reader.set_cursor(i);
                    Err(DISTANCE_NEGATIVE_ERROR_TYPE.create(parser.reader))
                } else {
                    parser.distance = Some(bounds);
                    parser.set_flag(Flags::WORLD_LIMITED, true);
                    Ok(())
                }
            }
            Self::Level => {
                let bounds = IntBounds::from_reader(parser.reader)?;
                if bounds.min().is_some_and(|n| n < 0) || bounds.max().is_some_and(|n| n < 0) {
                    parser.reader.set_cursor(i);
                    Err(LEVEL_NEGATIVE_ERROR_TYPE.create(parser.reader))
                } else {
                    parser.experience_level = Some(bounds);
                    parser.set_includes_entities(false);
                    Ok(())
                }
            }
            Self::X => coordinate_option_impl!(parser, pos, x),
            Self::Y => coordinate_option_impl!(parser, pos, y),
            Self::Z => coordinate_option_impl!(parser, pos, z),
            Self::Dx => coordinate_option_impl!(parser, delta, x),
            Self::Dy => coordinate_option_impl!(parser, delta, y),
            Self::Dz => coordinate_option_impl!(parser, delta, z),
            Self::XRotation => rotation_option_impl!(parser, x),
            Self::YRotation => rotation_option_impl!(parser, y),
            Self::Limit => {
                let limit = parser.reader.read_int()?;
                if limit < 1 {
                    parser.reader.set_cursor(i);
                    Err(LIMIT_TOO_SMALL_ERROR_TYPE.create(parser.reader))
                } else {
                    parser.max_selected = limit;
                    parser.set_flag(Flags::LIMIT_SET, true);
                    Ok(())
                }
            }
            Self::Sort => {
                let string = parser.reader.read_unquoted_string();
                parser.suggestions = EntitySelectorParserSuggestions::Sort;
                parser.order = match string.as_str() {
                    "nearest" => Ok(Order::Nearest),
                    "furthest" => Ok(Order::Furthest),
                    "random" => Ok(Order::Random),
                    "arbitrary" => Ok(Order::Arbitrary),
                    _ => {
                        parser.reader.set_cursor(i);
                        Err(SORT_UNKNOWN_ERROR_TYPE
                            .create(parser.reader, TextComponent::text(string)))
                    }
                }?;
                parser.set_flag(Flags::SORT_SET, true);
                Ok(())
            }
            Self::Gamemode => {
                parser.suggestions = EntitySelectorParserSuggestions::Gamemode;
                let start = parser.reader.cursor();
                let invert = parser.consume_inverted_start();
                if !parser.gamemode_option.can_use_value(invert) {
                    parser.reader.set_cursor(start);
                    return Err(self.inapplicable_error(parser.reader));
                }
                let string = parser.reader.read_unquoted_string();
                if let Ok(gamemode) = GameMode::from_str(&string) {
                    parser.set_includes_entities(false);
                    parser.add_predicate(EntitySelectorPredicate::GameMode(gamemode, invert));
                    parser.gamemode_option.use_value(invert);
                    Ok(())
                } else {
                    parser.reader.set_cursor(start);
                    Err(GAMEMODE_INVALID_ERROR_TYPE
                        .create(parser.reader, TextComponent::text(string)))
                }
            }
            Self::Type => {
                parser.suggestions = EntitySelectorParserSuggestions::Type;
                let start = parser.reader.cursor();
                let invert = parser.consume_inverted_start();
                if parser.consume_tag_start() {
                    if !parser.type_option.can_use() {
                        parser.reader.set_cursor(start);
                        return Err(self.inapplicable_error(parser.reader));
                    }
                    let tag = Identifier::from_reader(parser.reader)?;
                    if !parser.type_option.can_use_tag(&tag) {
                        parser.reader.set_cursor(start);
                        return Err(self.inapplicable_error(parser.reader));
                    }
                    parser
                        .add_predicate(EntitySelectorPredicate::EntityTypeTag(tag.clone(), invert));
                    parser.type_option.use_tag(tag);
                    return Ok(());
                }
                if !parser.type_option.can_use_value(invert) {
                    parser.reader.set_cursor(start);
                    return Err(self.inapplicable_error(parser.reader));
                }
                let id = Identifier::from_reader(parser.reader)?;
                let Some(entity_type) = Some(&id)
                    .filter(|id| id.namespace() == VANILLA_NAMESPACE)
                    .and_then(|id| EntityType::from_name(id.path()))
                else {
                    parser.reader.set_cursor(start);
                    return Err(TYPE_INVALID_ERROR_TYPE
                        .create(parser.reader, TextComponent::text(id.to_string())));
                };
                if entity_type.id == EntityType::PLAYER.id && !invert {
                    parser.set_includes_entities(false);
                }
                parser.add_predicate(EntitySelectorPredicate::EntityType(entity_type, invert));
                if !invert {
                    parser.entity_type = Some(entity_type);
                }
                parser.type_option.use_value(invert);
                Ok(())
            }
            Self::Name => {
                let start = parser.reader.cursor();
                let invert = parser.consume_inverted_start();
                let string = parser.reader.read_string()?;
                if !parser.name_option.can_use_value(invert) {
                    parser.reader.set_cursor(start);
                    return Err(self.inapplicable_error(parser.reader));
                }
                parser.name_option.use_value(invert);
                parser.add_predicate(EntitySelectorPredicate::Name(string, invert));
                Ok(())
            }
            Self::Tag => {
                let invert = parser.consume_inverted_start();
                let string = parser.reader.read_unquoted_string();
                parser.add_predicate(EntitySelectorPredicate::Tag(string, invert));
                Ok(())
            }
            Self::Team => {
                let start = parser.reader.cursor();
                let invert = parser.consume_inverted_start();
                let string = parser.reader.read_unquoted_string();
                if !parser.team_option.can_use_value(invert) {
                    parser.reader.set_cursor(start);
                    return Err(self.inapplicable_error(parser.reader));
                }
                parser.add_predicate(EntitySelectorPredicate::Team(string, invert));
                parser.team_option.use_value(invert);
                Ok(())
            }
            Self::Scores => {
                let scores = parse_entries(
                    parser.reader,
                    |reader| Ok(reader.read_unquoted_string()),
                    IntBounds::from_reader,
                )?;
                parser.add_predicate(EntitySelectorPredicate::Scores(scores));
                parser.set_flag(Flags::SCORES_SET, true);
                Ok(())
            }
            Self::Advancements => {
                let expected = parse_entries(parser.reader, Identifier::from_reader, |reader| {
                    if reader.peek() == Some('{') {
                        parse_entries(
                            reader,
                            |reader| Ok(reader.read_unquoted_string()),
                            |reader| reader.read_bool(),
                        )
                        .map(ExpectedProgress::Criteria)
                    } else {
                        reader.read_bool().map(ExpectedProgress::Done)
                    }
                })?;
                if !expected.is_empty() {
                    parser.set_includes_entities(false);
                    parser.add_predicate(EntitySelectorPredicate::Advancements(expected));
                }
                parser.set_flag(Flags::ADVANCEMENTS_SET, true);
                Ok(())
            }
            Self::Nbt => {
                let invert = parser.consume_inverted_start();
                let tag = crate::command::snbt::SnbtParser::parse_for_commands(parser.reader)?;
                let NbtTag::Compound(compound) = tag else {
                    return Err(EXPECTED_COMPOUND_ERROR_TYPE.create(parser.reader));
                };
                parser.add_predicate(EntitySelectorPredicate::Nbt(compound, invert));
                Ok(())
            }
            Self::Predicate => {
                let invert = parser.consume_inverted_start();
                let id = Identifier::from_reader(parser.reader)?;
                parser.add_predicate(EntitySelectorPredicate::Predicate(id, invert));
                Ok(())
            }
        }
    }

    /// Returns whether this option can be used by the provided [`EntitySelectorParser`].
    pub fn can_use(self, parser: &EntitySelectorParser) -> bool {
        match self {
            Self::Name => parser.name_option.can_use(),
            Self::Distance => parser.distance.is_none(),
            Self::Level => parser.experience_level.is_none(),
            Self::X => parser.pos.x.is_none(),
            Self::Y => parser.pos.y.is_none(),
            Self::Z => parser.pos.z.is_none(),
            Self::Dx => parser.delta.x.is_none(),
            Self::Dy => parser.delta.y.is_none(),
            Self::Dz => parser.delta.z.is_none(),
            Self::XRotation => parser.rotation.x.is_none(),
            Self::YRotation => parser.rotation.y.is_none(),
            Self::Limit => !parser.is_current_entity && !parser.has_flag(Flags::LIMIT_SET),
            Self::Sort => !parser.is_current_entity && !parser.has_flag(Flags::SORT_SET),
            Self::Gamemode => parser.gamemode_option.can_use(),
            Self::Team => parser.team_option.can_use(),
            Self::Type => parser.type_option.can_use(),
            Self::Scores => !parser.has_flag(Flags::SCORES_SET),
            Self::Advancements => !parser.has_flag(Flags::ADVANCEMENTS_SET),
            Self::Tag | Self::Nbt | Self::Predicate => true,
        }
    }

    pub fn suggest_names(
        parser: &EntitySelectorParser,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionsBuilder {
        for option in Self::VALUES {
            let lower_prefix = builder.remaining_lowercase();
            if option.name().starts_with(lower_prefix) && option.can_use(parser) {
                let key = format!("argument.entity.options.{}.description", option.name());
                builder = builder.suggest_with_tooltip(
                    format!("{}=", option.name()),
                    TextComponent::translate_cross(key.clone(), key, []),
                );
            }
        }
        builder
    }
}
