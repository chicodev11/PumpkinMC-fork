use std::sync::Arc;

use pumpkin_data::translation;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::java::client::play::LootContextSet;
use pumpkin_protocol::ser::nbt_tag_to_json_ext;
use pumpkin_util::PermissionLvl;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::random::{RandomGenerator, legacy_rand::LegacyRand};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::FromStringReader;
use crate::command::argument_types::argument_type::{ArgumentType, JavaClientArgumentType};
use crate::command::argument_types::client_parsed::ClientParsed;
use crate::command::argument_types::coordinates::block_pos::BlockPosArgumentType;
use crate::command::argument_types::core::float::FloatArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::resource_or_id::ERROR_NO_SUCH_ELEMENT;
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::CommandSource;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::{CommandErrorType, LiteralCommandErrorType};
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::snbt::SnbtParser;
use crate::command::string_reader::StringReader;
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::data::datapack::DatapackManager;
use crate::entity::EntityBase;
use crate::world::loot::{
    LootContextParameters,
    numbers::{Calculator, NumberError, java_float},
};

const DESCRIPTION: &str = "Evaluates number providers.";
const PERMISSION: &str = "minecraft:command.compute";

const ARG_POS: &str = "computePos";
const ARG_TARGET: &str = "computeTarget";
const ARG_INT_PROVIDER: &str = "provider";
const ARG_FLOAT_PROVIDER: &str = "provider";
const ARG_SCALE: &str = "scale";

const ERROR_MALFORMED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Failed to evaluate number provider");

const ERROR_NAMED_INVALID: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_COMPUTE_RESULT_NAMED_INVALID,
    translation::java::COMMANDS_COMPUTE_RESULT_NAMED_INVALID,
);
const ERROR_UNNAMED_INVALID: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_INVALID,
    translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_INVALID,
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetType {
    Default,
    Block,
    Entity,
}

impl TargetType {
    /// Vanilla `LootContextSources.addContextSources`: `COMMAND_COMPUTE_*`.
    const fn context_set(self) -> LootContextSet {
        match self {
            Self::Default => LootContextSet::CommandComputeDefault,
            Self::Block => LootContextSet::CommandComputePosition,
            Self::Entity => LootContextSet::CommandComputeEntity,
        }
    }
}

/// Vanilla `ResourceOrIdArgument`: an id, or else an SNBT value. A plain number is an id.
#[derive(Clone, Debug, PartialEq)]
pub enum ProviderArg {
    Inline(NbtTag),
    Id(Identifier),
}

pub struct ProviderArgumentType;

impl ArgumentType<CommandSource> for ProviderArgumentType {
    type Item = ProviderArg;

    fn parse(&self, reader: &mut StringReader) -> Result<Self::Item, CommandSyntaxError> {
        reader.skip_whitespace();
        let is_id = reader.peek().is_some_and(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.' | '/' | ':')
        });
        if is_id {
            Identifier::from_reader(reader).map(ProviderArg::Id)
        } else {
            SnbtParser::parse_for_commands(reader).map(ProviderArg::Inline)
        }
    }

    fn client_side_parser(&self) -> JavaClientArgumentType {
        JavaClientArgumentType::NbtTag
    }

    fn examples(&self) -> Vec<String> {
        ["foo", "foo:bar", "012", "{}", "true"]
            .map(str::to_owned)
            .to_vec()
    }
}

impl ProviderArgumentType {
    pub fn get<'a>(
        context: &'a CommandContext,
        name: &str,
    ) -> Result<&'a ProviderArg, CommandSyntaxError> {
        context.get_argument(name)
    }
}

impl ProviderArg {
    /// The provider as JSON; an id must exist (`argument.resource_or_id.no_such_element`).
    fn to_json(
        &self,
        registry: &str,
        exists: impl Fn(&str) -> bool,
    ) -> Result<serde_json::Value, CommandSyntaxError> {
        match self {
            Self::Inline(tag) => match nbt_tag_to_json_ext(tag, true) {
                // Only the id form refers to a registered provider.
                serde_json::Value::String(_) => Err(ERROR_MALFORMED.create_without_context()),
                json => Ok(json),
            },
            Self::Id(id) => {
                let id = id.to_string();
                if exists(&id) {
                    Ok(serde_json::Value::String(id))
                } else {
                    Err(ERROR_NO_SUCH_ELEMENT.create_without_context(
                        TextComponent::text(id),
                        TextComponent::text(registry.to_owned()),
                    ))
                }
            }
        }
    }

    /// Vanilla `ComputeCommand.throwInvalidValue`.
    fn invalid(&self, value: String) -> CommandSyntaxError {
        let value = TextComponent::text(value);
        match self {
            Self::Id(id) => ERROR_NAMED_INVALID
                .create_without_context(TextComponent::text(id.to_string()), value),
            Self::Inline(_) => ERROR_UNNAMED_INVALID.create_without_context(value),
        }
    }

    fn failed(&self, error: NumberError) -> CommandSyntaxError {
        match error {
            NumberError::Malformed => ERROR_MALFORMED.create_without_context(),
            NumberError::Arithmetic(message) => self.invalid(message),
        }
    }

    /// Vanilla `ComputeCommand.printExactOutput`.
    fn send_exact(&self, source: &CommandSource, result: i32) {
        let result = TextComponent::text(result.to_string());
        let message = match self {
            Self::Id(id) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_EXACT,
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_EXACT,
                [TextComponent::text(id.to_string()), result],
            ),
            Self::Inline(_) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_EXACT,
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_EXACT,
                [result],
            ),
        };
        source.send_feedback(message, false);
    }

    /// Vanilla `ComputeCommand.printRoundedOutput`.
    fn send_rounded(&self, source: &CommandSource, original: f32, result: i32) {
        let original = TextComponent::text(java_float(original));
        let result = TextComponent::text(result.to_string());
        let message = match self {
            Self::Id(id) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_ROUNDED,
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_ROUNDED,
                [TextComponent::text(id.to_string()), original, result],
            ),
            Self::Inline(_) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_ROUNDED,
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_ROUNDED,
                [original, result],
            ),
        };
        source.send_feedback(message, false);
    }
}

/// Runs `calculate` in the loot context of vanilla `LootContextSources.addContextSources`: the
/// source's entity and position, plus the block or target entity of the command.
fn calculate<T>(
    context: &CommandContext,
    target_type: TargetType,
    calculate: impl FnOnce(&mut Calculator<'_, '_>) -> T,
) -> Result<T, CommandSyntaxError> {
    let source = context.source.as_ref();
    let world = source.world.as_deref();
    let target: Option<Arc<dyn EntityBase>> = match target_type {
        TargetType::Entity => Some(EntityArgumentType::get_entity(context, ARG_TARGET)?),
        TargetType::Default | TargetType::Block => None,
    };
    let pos = match target_type {
        TargetType::Block => Some(BlockPosArgumentType::get_loaded_block_pos(
            context, ARG_POS,
        )?),
        TargetType::Default | TargetType::Entity => None,
    };
    let params = LootContextParameters {
        world,
        this_entity: source.entity.as_deref(),
        target_entity: target.as_deref(),
        position: Some(source.position),
        block_state: pos.and_then(|pos| world.map(|world| world.get_block_state(&pos))),
        block_entity: pos.and_then(|pos| world.and_then(|world| world.get_block_entity(&pos))),
        ..Default::default()
    };
    let mut rng = RandomGenerator::Legacy(LegacyRand::from_seed(rand::random()));
    let datapacks = datapacks(context);
    Ok(calculate(&mut Calculator::new(
        &params, &mut rng, datapacks,
    )))
}

fn datapacks<'a>(context: &'a CommandContext<'_>) -> Option<&'a DatapackManager> {
    context
        .source
        .server
        .as_ref()
        .map(|server| server.datapack_manager.as_ref())
}

struct ComputeIntegerExecutor {
    target_type: TargetType,
}

impl CommandExecutor for ComputeIntegerExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let provider = ProviderArgumentType::get(context, ARG_INT_PROVIDER)?;
        let json = provider.to_json("minecraft:context_int_provider", |id| {
            datapacks(context).is_some_and(|packs| packs.get_context_int_provider(id).is_some())
                || pumpkin_data::context_provider::get_context_int_provider_json(id).is_some()
        })?;
        let result = calculate(context, self.target_type, |calculator| {
            calculator.int(&json)
        })?
        .map_err(|error| provider.failed(error))?;
        provider.send_exact(&context.source, result);
        Ok(result)
    }
}

struct ComputeFloatExecutor {
    target_type: TargetType,
    has_scale: bool,
}

impl CommandExecutor for ComputeFloatExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let provider = ProviderArgumentType::get(context, ARG_FLOAT_PROVIDER)?;
        let scale = if self.has_scale {
            FloatArgumentType::get(context, ARG_SCALE)?
        } else {
            1.0
        };
        let json = provider.to_json("minecraft:context_float_provider", |id| {
            datapacks(context).is_some_and(|packs| packs.get_context_float_provider(id).is_some())
                || pumpkin_data::context_provider::get_context_float_provider_json(id).is_some()
        })?;
        let original = calculate(context, self.target_type, |calculator| {
            calculator.float(&json)
        })?
        .map_err(|error| provider.failed(error))?;
        if !original.is_finite() {
            return Err(provider.invalid(java_float(original)));
        }
        let result = (original * scale).floor() as i32;
        // Vanilla compares with the value before scaling.
        if result as f32 == original {
            provider.send_exact(&context.source, result);
        } else {
            provider.send_rounded(&context.source, original, result);
        }
        Ok(result)
    }
}

struct ContextIntProviderSuggestionProvider;

impl SuggestionProvider for ContextIntProviderSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        if let Some(server) = context.source.server.as_ref() {
            for name in server.datapack_manager.get_context_int_provider_names() {
                builder = builder.suggest(name);
            }
        }
        builder.build()
    }
}

struct ContextFloatProviderSuggestionProvider;

impl SuggestionProvider for ContextFloatProviderSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        if let Some(server) = context.source.server.as_ref() {
            for name in server.datapack_manager.get_context_float_provider_names() {
                builder = builder.suggest(name);
            }
        }
        builder.build()
    }
}

fn add_provider_nodes<B: ArgumentBuilder>(builder: B, target_type: TargetType) -> B {
    builder
        .then(
            literal("integer").then(
                argument(
                    ARG_INT_PROVIDER,
                    ClientParsed::new(
                        ProviderArgumentType,
                        JavaClientArgumentType::ContextIntProvider(target_type.context_set()),
                    ),
                )
                .suggests(ContextIntProviderSuggestionProvider)
                .executes(ComputeIntegerExecutor { target_type }),
            ),
        )
        .then(
            literal("float").then(
                argument(
                    ARG_FLOAT_PROVIDER,
                    ClientParsed::new(
                        ProviderArgumentType,
                        JavaClientArgumentType::ContextFloatProvider(target_type.context_set()),
                    ),
                )
                .suggests(ContextFloatProviderSuggestionProvider)
                .executes(ComputeFloatExecutor {
                    target_type,
                    has_scale: false,
                })
                .then(
                    argument(
                        ARG_SCALE,
                        // Vanilla's scale is a float.
                        ClientParsed::new(
                            FloatArgumentType::any(),
                            JavaClientArgumentType::Float {
                                min: None,
                                max: None,
                            },
                        ),
                    )
                    .executes(ComputeFloatExecutor {
                        target_type,
                        has_scale: true,
                    }),
                ),
            ),
        )
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let default_node = add_provider_nodes(literal("default"), TargetType::Default);
    let block_arg = add_provider_nodes(argument(ARG_POS, BlockPosArgumentType), TargetType::Block);
    let block_node = literal("block").then(block_arg);
    let entity_arg = add_provider_nodes(
        argument(ARG_TARGET, EntityArgumentType::Entity),
        TargetType::Entity,
    );
    let entity_node = literal("entity").then(entity_arg);

    dispatcher.register(
        command("compute", DESCRIPTION)
            .requires(PERMISSION)
            .then(default_node)
            .then(block_node)
            .then(entity_node),
    );
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_compute() {
        let mut dispatcher = CommandDispatcher::new();
        let registry = PermissionRegistry::default();
        register(&mut dispatcher, &registry);

        let source = Arc::new(CommandSource::dummy());

        let res = dispatcher.parse_input("compute default integer 42", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute default float 3.14", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute default float 3.14 2.0", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute block ~ ~ ~ integer 42", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute block ~ ~ ~ float 3.14", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute block ~ ~ ~ float 3.14 2.0", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute entity @s integer 42", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute entity @s float 3.14", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute entity @s float 3.14 2.0", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input(
            "compute default integer {type:\"constant\",value:5}",
            &source,
        );
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input(
            "compute default float {type:\"add\",left:1.5,right:2.5} 1.0",
            &source,
        );
        assert!(res.errors.is_empty(), "{:?}", res.errors);
    }

    fn parse(input: &str) -> ProviderArg {
        ProviderArgumentType
            .parse(&mut StringReader::new(input))
            .unwrap()
    }

    #[test]
    fn plain_numbers_are_ids() {
        assert_eq!(
            parse("42"),
            ProviderArg::Id(Identifier::parse("minecraft:42").unwrap())
        );
        assert_eq!(parse("+5"), ProviderArg::Inline(NbtTag::Int(5)));
        assert!(matches!(
            parse("{type:\"constant\",value:5}"),
            ProviderArg::Inline(NbtTag::Compound(_))
        ));
        assert!(parse("42").to_json("registry", |_| false).is_err());
    }

    #[test]
    fn datapack_providers() {
        let packs = DatapackManager::new();
        let insert = |id: &str, snbt: &str| {
            let tag = SnbtParser::parse_for_commands(&mut StringReader::new(snbt)).unwrap();
            packs.insert_context_int_provider(id.to_string(), tag.clone());
            packs.insert_context_float_provider(id.to_string(), tag);
        };
        insert("my_pack:base", "{type:\"constant\",value:20}");
        insert("my_pack:sum", "{type:\"add\",inputs:[\"my_pack:base\",22]}");
        insert("my_pack:loop", "{type:\"add\",inputs:[\"my_pack:loop\",1]}");

        let params = LootContextParameters::default();
        let mut rng = RandomGenerator::Legacy(LegacyRand::from_seed(1));
        let mut calculator = Calculator::new(&params, &mut rng, Some(&packs));
        let sum = serde_json::json!("my_pack:sum");
        assert_eq!(calculator.int(&sum), Ok(42));
        assert_eq!(calculator.float(&sum), Ok(42.0));
        let endless = serde_json::json!("my_pack:loop");
        assert_eq!(calculator.int(&endless), Err(NumberError::Malformed));
    }
}
