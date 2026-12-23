#![allow(
    clippy::too_many_lines,
    clippy::collapsible_if,
    clippy::unnecessary_wraps,
    clippy::significant_drop_in_scrutinee,
    clippy::nonminimal_bool,
    clippy::if_not_else,
    clippy::explicit_auto_deref,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::match_same_arms,
    clippy::struct_excessive_bools
)]

use crate::block::entities::BlockEntity;
use crate::command::argument_builder::{
    ArgumentBuilder, LiteralArgumentBuilder, RequiredArgumentBuilder, argument, command, literal,
};
use crate::command::argument_types::argument_type::JavaClientArgumentType;
use crate::command::argument_types::block_predicate::BlockPredicateArgumentType;
use crate::command::argument_types::client_parsed::ClientParsed;
use crate::command::argument_types::coordinates::block_pos::{
    BlockPosArgumentType, NOT_LOADED_ERROR_TYPE,
};
use crate::command::argument_types::coordinates::rotation::RotationArgumentType;
use crate::command::argument_types::coordinates::swizzle::SwizzleArgumentType;
use crate::command::argument_types::coordinates::vec3::Vec3ArgumentType;
use crate::command::argument_types::core::double::DoubleArgumentType;
use crate::command::argument_types::core::string::StringArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::entity_anchor::{EntityAnchor, EntityAnchorArgumentType};
use crate::command::argument_types::function::FunctionArgumentType;
use crate::command::argument_types::identifier::IdentifierArgumentType;
use crate::command::argument_types::item_predicate::ItemPredicateArgumentType;
use crate::command::argument_types::nbt_path::{NbtPath, NbtPathArgumentType};
use crate::command::argument_types::objective::ObjectiveArgumentType;
use crate::command::argument_types::range::{FloatRangeArgumentType, IntRangeArgumentType};
use crate::command::argument_types::resource::{ENTITY_TYPE_ARGUMENT, ResourceArgument};
use crate::command::argument_types::resource_key::{
    BIOME_REGISTRY, DIMENSION_REGISTRY, ResourceKeyArgument,
};
use crate::command::argument_types::resource_or_id::ResourceOrIdArgumentType;
use crate::command::argument_types::resource_or_tag::{ResourceOrTag, ResourceOrTagArgument};
use crate::command::argument_types::score_holder::ScoreHolderArgumentType;
use crate::command::commands::bossbar::{BossbarIdArgumentType, ERROR_UNKNOWN_BOSSBAR};
use crate::command::commands::data::{DataAccessor, TargetKind, make_target_arg};
use crate::command::commands::function;
use crate::command::commands::item::{ArgSide, HolderKind};
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::{ResultValueTaker, ReturnValue, ReturnValueCallable};
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::frame;
use crate::command::node::attached::{CommandNodeId, NodeId};
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::tree::Tree;
use crate::command::node::{
    CommandExecutor, CommandExecutorResult, RedirectModifier, RedirectModifierResult, Redirection,
};
use crate::entity::EntityBase;
use crate::entity::area_effect_cloud::AreaEffectCloudEntity;
use crate::entity::interaction::InteractionEntity;
use crate::entity::mob::vex::VexEntity;
use crate::entity::projectile::evoker_fangs::EvokerFangsEntity;
use crate::world::loot::{LootContextParameters, evaluate_predicate_value};
use crate::world::scoreboard::Scoreboard;
use crate::world::stopwatches::Stopwatches;
use pumpkin_data::Block;
use pumpkin_data::block_properties::blocks_movement;
use pumpkin_data::translation;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::PermissionLvl;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_world::chunk::ChunkHeightmapType;
use std::sync::Arc;

const DESCRIPTION: &str = "Execute a command with a modified context.";
const PERMISSION: &str = "minecraft:command.execute";

static ERROR_INVALID_DIMENSION: CommandErrorType<1> =
    CommandErrorType::new("argument.dimension.invalid", "argument.dimension.invalid");

/// Vanilla `StringRepresentableArgument.ERROR_INVALID_VALUE`.
const ERROR_INVALID_HEIGHTMAP: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_ENUM_INVALID,
    translation::java::ARGUMENT_ENUM_INVALID,
);

const MAX_TEST_AREA: i64 = 32768;

const ERROR_AREA_TOO_LARGE: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_EXECUTE_BLOCKS_TOOBIG,
    translation::java::COMMANDS_EXECUTE_BLOCKS_TOOBIG,
);

const ERROR_CONDITIONAL_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_EXECUTE_CONDITIONAL_FAIL,
    translation::java::COMMANDS_EXECUTE_CONDITIONAL_FAIL,
);

const ERROR_CONDITIONAL_FAILED_COUNT: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_EXECUTE_CONDITIONAL_FAIL_COUNT,
    translation::java::COMMANDS_EXECUTE_CONDITIONAL_FAIL_COUNT,
);

fn execute_as_modifier(context: &CommandContext) -> RedirectModifierResult {
    Ok(
        EntityArgumentType::get_optional_entities(context, "targets")?
            .into_iter()
            .map(|target| Arc::new(context.source.as_ref().clone().with_entity(target)))
            .collect(),
    )
}

fn execute_at_modifier(context: &CommandContext) -> crate::command::node::RedirectModifierResult {
    let targets = EntityArgumentType::get_optional_entities(context, "targets")?;
    let mut sources = Vec::new();
    for target in targets {
        let entity = target.get_entity();
        let mut source = context.source.as_ref().clone();
        source.position = entity.pos.load();
        source.rotation = Vector2::new(entity.yaw.load(), entity.pitch.load());
        source.world = Some(entity.world.load().clone());
        sources.push(Arc::new(source));
    }
    Ok(sources)
}

fn dimension_argument(
    context: &CommandContext,
) -> Result<Arc<crate::world::World>, CommandSyntaxError> {
    let dimension_key = ResourceKeyArgument::get_registry_key(
        context,
        "dimension",
        &Identifier::vanilla_static("dimension"),
        &ERROR_INVALID_DIMENSION,
    )?;
    let dimension_name = dimension_key.identifier.to_string();
    context
        .server()
        .world_by_key(&dimension_name)
        .ok_or_else(|| {
            ERROR_INVALID_DIMENSION.create_without_context(TextComponent::text(dimension_name))
        })
}

/// Vanilla `CommandSourceStack.withLevel`: the position is scaled between the dimensions.
fn execute_in_modifier(context: &CommandContext) -> RedirectModifierResult {
    let target_world = dimension_argument(context)?;
    let mut source = context.source.as_ref().clone();
    let scale = source.world().dimension.coordinate_scale / target_world.dimension.coordinate_scale;
    source.position.x *= scale;
    source.position.z *= scale;
    source.world = Some(target_world);
    Ok(vec![Arc::new(source)])
}

fn execute_positioned_modifier(
    context: &CommandContext,
) -> crate::command::node::RedirectModifierResult {
    let pos = Vec3ArgumentType::get_vector3(context, "pos")?;
    let mut source = context.source.as_ref().clone();
    source.position = pos;
    source.entity_anchor = EntityAnchor::Feet;
    Ok(vec![Arc::new(source)])
}

fn execute_positioned_as_modifier(
    context: &CommandContext,
) -> crate::command::node::RedirectModifierResult {
    let targets = EntityArgumentType::get_optional_entities(context, "targets")?;
    let mut sources = Vec::new();
    for target in targets {
        let mut source = context.source.as_ref().clone();
        source.position = target.get_entity().pos.load();
        sources.push(Arc::new(source));
    }
    Ok(sources)
}

fn execute_positioned_over_modifier(context: &CommandContext) -> RedirectModifierResult {
    let heightmap = StringArgumentType::get(context, "heightmap")?;
    let mut source = context.source.as_ref().clone();
    let world = source.world();
    let block_x = source.position.x.floor() as i32;
    let block_z = source.position.z.floor() as i32;
    if !world
        .level
        .is_chunk_loaded(&Vector2::new(block_x >> 4, block_z >> 4))
    {
        return Err(NOT_LOADED_ERROR_TYPE.create_without_context());
    }
    let height = match heightmap {
        "world_surface" => {
            world.get_heightmap_height(ChunkHeightmapType::WorldSurface, block_x, block_z)
        }
        "motion_blocking" => {
            world.get_heightmap_height(ChunkHeightmapType::MotionBlocking, block_x, block_z)
        }
        "motion_blocking_no_leaves" => {
            world.get_heightmap_height(ChunkHeightmapType::MotionBlockingNoLeaves, block_x, block_z)
        }
        "ocean_floor" => {
            // Not kept in chunks: the topmost block that blocks movement.
            let mut y =
                world.get_heightmap_height(ChunkHeightmapType::MotionBlocking, block_x, block_z);
            while y > world.min_y {
                let state = world.get_block_state(&BlockPos::new(block_x, y - 1, block_z));
                if blocks_movement(state, state.id.to_block_id()) {
                    break;
                }
                y -= 1;
            }
            y
        }
        other => {
            return Err(ERROR_INVALID_HEIGHTMAP
                .create_without_context(TextComponent::text(other.to_string())));
        }
    };
    source.position.y = f64::from(height);
    Ok(vec![Arc::new(source)])
}

fn execute_rotated_modifier(
    context: &CommandContext,
) -> crate::command::node::RedirectModifierResult {
    let rot_coords = RotationArgumentType::get(context, "rot")?;
    let rot = rot_coords.rotation(&context.source);
    let mut source = context.source.as_ref().clone();
    source.rotation = rot;
    Ok(vec![Arc::new(source)])
}

fn execute_rotated_as_modifier(
    context: &CommandContext,
) -> crate::command::node::RedirectModifierResult {
    let targets = EntityArgumentType::get_optional_entities(context, "targets")?;
    let mut sources = Vec::new();
    for target in targets {
        let entity = target.get_entity();
        let mut source = context.source.as_ref().clone();
        source.rotation = Vector2::new(entity.yaw.load(), entity.pitch.load());
        sources.push(Arc::new(source));
    }
    Ok(sources)
}

fn execute_align_modifier(
    context: &CommandContext,
) -> crate::command::node::RedirectModifierResult {
    let swizzle = SwizzleArgumentType::get(context, "axes")?;
    let mut source = context.source.as_ref().clone();

    source.position = swizzle.align(source.position);

    Ok(vec![Arc::new(source)])
}

fn execute_anchored_modifier(
    context: &CommandContext,
) -> crate::command::node::RedirectModifierResult {
    let anchor = EntityAnchorArgumentType::get(context, "anchor")?;
    let mut source = context.source.as_ref().clone();
    source.entity_anchor = anchor;
    Ok(vec![Arc::new(source)])
}

fn execute_facing_modifier(context: &CommandContext) -> RedirectModifierResult {
    let pos = Vec3ArgumentType::get_vector3(context, "pos")?;
    Ok(vec![Arc::new(
        context.source.as_ref().clone().with_looking_at_pos(pos),
    )])
}

fn execute_facing_entity_modifier(context: &CommandContext) -> RedirectModifierResult {
    let targets = EntityArgumentType::get_optional_entities(context, "targets")?;
    let anchor = EntityAnchorArgumentType::get(context, "anchor")?;
    Ok(targets
        .iter()
        .map(|target| {
            Arc::new(
                context
                    .source
                    .as_ref()
                    .clone()
                    .with_looking_at_entity(target, anchor),
            )
        })
        .collect())
}

fn get_score_value(
    scoreboard: &Scoreboard,
    target: &str,
    objective: &str,
) -> Result<Option<i32>, CommandSyntaxError> {
    ObjectiveArgumentType::objective_or_error(scoreboard, objective)?;
    Ok(scoreboard
        .get_score(target, objective)
        .map(|score| score.value.0))
}

fn get_score(
    context: &CommandContext,
    target: &str,
    objective: &str,
) -> Result<Option<i32>, CommandSyntaxError> {
    let Some(world) = context.source.world.as_ref() else {
        return Ok(None);
    };
    let scoreboard = world
        .scoreboard
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    get_score_value(&scoreboard, target, objective)
}

/// Vanilla `ExecuteCommand.CommandPredicate`.
type Condition = fn(&CommandContext) -> Result<bool, CommandSyntaxError>;

struct ConditionalExecutor {
    expected: bool,
    test: Condition,
}

impl CommandExecutor for ConditionalExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        if (self.test)(context)? != self.expected {
            return Err(ERROR_CONDITIONAL_FAILED.create_without_context());
        }
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_EXECUTE_CONDITIONAL_PASS,
                translation::java::COMMANDS_EXECUTE_CONDITIONAL_PASS,
                [],
            ),
            false,
        );
        Ok(1)
    }
}

/// A terminal `if`/`unless` that reports how many things matched, like vanilla's numeric handler.
/// The count is `None` when the test did not match.
struct NumericConditionalExecutor<F> {
    expected: bool,
    count: F,
}

impl<F> CommandExecutor for NumericConditionalExecutor<F>
where
    F: Fn(&CommandContext) -> Result<Option<i32>, CommandSyntaxError> + Send + Sync,
{
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let count = (self.count)(context)?;
        match (self.expected, count) {
            (true, Some(count)) => {
                context.source.send_feedback(
                    TextComponent::translate_cross(
                        translation::java::COMMANDS_EXECUTE_CONDITIONAL_PASS_COUNT,
                        translation::java::COMMANDS_EXECUTE_CONDITIONAL_PASS_COUNT,
                        [TextComponent::text(count.to_string())],
                    ),
                    false,
                );
                Ok(count)
            }
            (false, None) => {
                context.source.send_feedback(
                    TextComponent::translate_cross(
                        translation::java::COMMANDS_EXECUTE_CONDITIONAL_PASS,
                        translation::java::COMMANDS_EXECUTE_CONDITIONAL_PASS,
                        [],
                    ),
                    false,
                );
                Ok(1)
            }
            (false, Some(count)) => Err(ERROR_CONDITIONAL_FAILED_COUNT
                .create_without_context(TextComponent::text(count.to_string()))),
            (true, None) => Err(ERROR_CONDITIONAL_FAILED.create_without_context()),
        }
    }
}

/// Vanilla `ExecuteCommand.expect`.
fn expect(context: &CommandContext, expected: bool, result: bool) -> RedirectModifierResult {
    Ok(if result == expected {
        vec![context.source.clone()]
    } else {
        vec![]
    })
}

/// Vanilla `ExecuteCommand.addConditional`.
fn add_conditional(
    builder: RequiredArgumentBuilder,
    expected: bool,
    test: Condition,
) -> RequiredArgumentBuilder {
    builder
        .fork(
            Redirection::Root,
            RedirectModifier::Custom(Arc::new(move |context: &CommandContext| {
                expect(context, expected, test(context)?)
            })),
        )
        .executes(ConditionalExecutor { expected, test })
}

/// A condition with vanilla's numeric handler: `count` is `None` when nothing matched.
fn add_numeric_conditional<B: ArgumentBuilder>(
    builder: B,
    expected: bool,
    count: impl Fn(&CommandContext) -> Result<Option<i32>, CommandSyntaxError>
    + Copy
    + Send
    + Sync
    + 'static,
) -> B {
    builder
        .fork(
            Redirection::Root,
            RedirectModifier::Custom(Arc::new(move |context: &CommandContext| {
                expect(context, expected, count(context)?.is_some())
            })),
        )
        .executes(NumericConditionalExecutor { expected, count })
}

/// Vanilla `createNumericConditionalHandler` with its fork: passes when `count` is above zero.
fn add_count_condition(
    builder: RequiredArgumentBuilder,
    expected: bool,
    count: impl Fn(&CommandContext) -> Result<i32, CommandSyntaxError> + Copy + Send + Sync + 'static,
) -> RequiredArgumentBuilder {
    add_numeric_conditional(builder, expected, move |context: &CommandContext| {
        Ok(Some(count(context)?).filter(|count| *count > 0))
    })
}

fn test_block(context: &CommandContext) -> Result<bool, CommandSyntaxError> {
    let pos = BlockPosArgumentType::get_loaded_block_pos(context, "pos")?;
    let predicate = BlockPredicateArgumentType::get(context, "block")?;
    let world = context.world();
    Ok(predicate.test(world.get_block_state_id(&pos), || {
        world.get_block_entity_nbt(&pos)
    }))
}

fn test_biome(context: &CommandContext) -> Result<bool, CommandSyntaxError> {
    let pos = BlockPosArgumentType::get_loaded_block_pos(context, "pos")?;
    let biomes = context.get_argument::<ResourceOrTag>("biome")?.biome_ids();
    Ok(biomes.contains(&context.world().get_biome(&pos).id))
}

/// Vanilla `isChunkLoaded`: the chunk ticks entities.
fn test_loaded(context: &CommandContext) -> Result<bool, CommandSyntaxError> {
    let pos = BlockPosArgumentType::get_block_pos(context, "pos")?;
    Ok(context.world().is_position_entity_ticking(&pos))
}

fn test_dimension(context: &CommandContext) -> Result<bool, CommandSyntaxError> {
    Ok(Arc::ptr_eq(&dimension_argument(context)?, context.world()))
}

/// Vanilla `checkCustomPredicate`.
fn test_predicate(context: &CommandContext) -> Result<bool, CommandSyntaxError> {
    let predicate = ResourceOrIdArgumentType::get(context, "predicate")?;
    let source = &context.source;
    let params = LootContextParameters {
        world: Some(source.world().as_ref()),
        this_entity: source.entity.as_deref(),
        position: Some(source.position),
        ..Default::default()
    };
    Ok(evaluate_predicate_value(&predicate.value, &params))
}

fn target_score(context: &CommandContext) -> Result<Option<i32>, CommandSyntaxError> {
    let holder = ScoreHolderArgumentType::get_score_holder(context, "target")?.name;
    let objective = ObjectiveArgumentType::get(context, "targetObjective")?;
    get_score(context, &holder, objective)
}

fn test_score_range(context: &CommandContext) -> Result<bool, CommandSyntaxError> {
    let range = IntRangeArgumentType::get(context, "range")?;
    Ok(target_score(context)?.is_some_and(|score| range.matches(score)))
}

fn test_scores(
    context: &CommandContext,
    operation: fn(&i32, &i32) -> bool,
) -> Result<bool, CommandSyntaxError> {
    let target = target_score(context)?;
    let holder = ScoreHolderArgumentType::get_score_holder(context, "source")?.name;
    let objective = ObjectiveArgumentType::get(context, "sourceObjective")?;
    let source = get_score(context, &holder, objective)?;
    Ok(target
        .zip(source)
        .is_some_and(|(target, source)| operation(&target, &source)))
}

fn count_entities(context: &CommandContext) -> Result<i32, CommandSyntaxError> {
    let targets = EntityArgumentType::get_optional_entities(context, "entities")?;
    Ok(i32::try_from(targets.len()).unwrap_or(i32::MAX))
}

/// Vanilla `checkRegions`: the number of compared blocks, `None` when the regions differ.
fn count_blocks_match(
    context: &CommandContext,
    masked: bool,
) -> Result<Option<i32>, CommandSyntaxError> {
    let start = BlockPosArgumentType::get_loaded_block_pos(context, "start")?.0;
    let end = BlockPosArgumentType::get_loaded_block_pos(context, "end")?.0;
    let destination = BlockPosArgumentType::get_loaded_block_pos(context, "destination")?.0;
    let world = context.world();
    let (min_x, max_x) = (start.x.min(end.x), start.x.max(end.x));
    let (min_y, max_y) = (start.y.min(end.y), start.y.max(end.y));
    let (min_z, max_z) = (start.z.min(end.z), start.z.max(end.z));
    let area = [(min_x, max_x), (min_y, max_y), (min_z, max_z)]
        .into_iter()
        .map(|(min, max)| i64::from(max) - i64::from(min) + 1)
        .product::<i64>();
    if area > MAX_TEST_AREA {
        return Err(ERROR_AREA_TOO_LARGE.create_without_context(
            TextComponent::text(MAX_TEST_AREA.to_string()),
            TextComponent::text(area.to_string()),
        ));
    }
    let mut count = 0;
    for z in min_z..=max_z {
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let source_pos = BlockPos::new(x, y, z);
                let destination_pos = BlockPos::new(
                    x - min_x + destination.x,
                    y - min_y + destination.y,
                    z - min_z + destination.z,
                );
                let state = world.get_block_state_id(&source_pos);
                if masked && state == Block::AIR.default_state.id {
                    continue;
                }
                if state != world.get_block_state_id(&destination_pos) {
                    return Ok(None);
                }
                if let Some(block_entity) = world.get_block_entity(&source_pos) {
                    let Some(other) = world.get_block_entity(&destination_pos) else {
                        return Ok(None);
                    };
                    if block_entity.resource_location() != other.resource_location()
                        || saved_data(block_entity.as_ref()) != saved_data(other.as_ref())
                    {
                        return Ok(None);
                    }
                }
                count += 1;
            }
        }
    }
    Ok(Some(count))
}

/// A block entity's data without its position (`saveCustomOnly` and the components).
fn saved_data(block_entity: &dyn BlockEntity) -> NbtCompound {
    let mut nbt = NbtCompound::new();
    block_entity.write_nbt(&mut nbt);
    nbt
}

/// Vanilla `ExecuteCommand.addConditionals`: everything after `if` or `unless`.
fn add_conditionals(parent: LiteralArgumentBuilder, expected: bool) -> LiteralArgumentBuilder {
    let mut objective = argument("targetObjective", ObjectiveArgumentType);
    for (operator, test) in [
        ("=", (|context| test_scores(context, i32::eq)) as Condition),
        ("<", |context| test_scores(context, i32::lt)),
        ("<=", |context| test_scores(context, i32::le)),
        (">", |context| test_scores(context, i32::gt)),
        (">=", |context| test_scores(context, i32::ge)),
    ] {
        objective = objective.then(literal(operator).then(
            argument("source", ScoreHolderArgumentType::Single).then(add_conditional(
                argument("sourceObjective", ObjectiveArgumentType),
                expected,
                test,
            )),
        ));
    }
    let objective = objective.then(literal("matches").then(add_conditional(
        argument("range", IntRangeArgumentType),
        expected,
        test_score_range,
    )));

    let mut data = literal("data");
    for (kind, name) in [
        (TargetKind::Block, "block"),
        (TargetKind::Entity, "entity"),
        (TargetKind::Storage, "storage"),
    ] {
        data = data.then(literal(name).then(make_target_arg(kind, "source").then(
            add_count_condition(
                argument("path", NbtPathArgumentType),
                expected,
                move |context: &CommandContext| {
                    let path = context.get_argument::<NbtPath>("path")?;
                    let data = kind.access(context, "source")?.get_data()?;
                    Ok(path.count_matching(&NbtTag::Compound(data)) as i32)
                },
            ),
        )));
    }

    item_conditions(parent, expected)
        .then(function_condition(expected))
        .then(
            literal("block").then(argument("pos", BlockPosArgumentType).then(add_conditional(
                argument("block", BlockPredicateArgumentType),
                expected,
                test_block,
            ))),
        )
        .then(
            literal("biome").then(argument("pos", BlockPosArgumentType).then(add_conditional(
                argument("biome", ResourceOrTagArgument(BIOME_REGISTRY.clone())),
                expected,
                test_biome,
            ))),
        )
        .then(literal("loaded").then(add_conditional(
            argument("pos", BlockPosArgumentType),
            expected,
            test_loaded,
        )))
        .then(literal("dimension").then(add_conditional(
            argument("dimension", ResourceKeyArgument(DIMENSION_REGISTRY)),
            expected,
            test_dimension,
        )))
        .then(
            literal("score")
                .then(argument("target", ScoreHolderArgumentType::Single).then(objective)),
        )
        .then(
            literal("blocks").then(
                argument("start", BlockPosArgumentType).then(
                    argument("end", BlockPosArgumentType).then(
                        argument("destination", BlockPosArgumentType)
                            .then(add_numeric_conditional(
                                literal("all"),
                                expected,
                                |context: &CommandContext| count_blocks_match(context, false),
                            ))
                            .then(add_numeric_conditional(
                                literal("masked"),
                                expected,
                                |context: &CommandContext| count_blocks_match(context, true),
                            )),
                    ),
                ),
            ),
        )
        .then(literal("entity").then(add_count_condition(
            argument("entities", EntityArgumentType::Entities),
            expected,
            count_entities,
        )))
        .then(literal("predicate").then(add_conditional(
            argument("predicate", ResourceOrIdArgumentType::Predicate),
            expected,
            test_predicate,
        )))
        .then(data)
        .then(
            literal("stopwatch").then(argument("id", IdentifierArgumentType).then(
                add_conditional(
                    argument("range", FloatRangeArgumentType),
                    expected,
                    check_stopwatch_matches,
                ),
            )),
        )
}

/// The `if|unless items` and `if|unless slots` conditions.
fn item_conditions(mut parent: LiteralArgumentBuilder, expected: bool) -> LiteralArgumentBuilder {
    for kind in HolderKind::ALL {
        let count_items = move |context: &CommandContext| {
            let predicate = ItemPredicateArgumentType::get(context, "item_predicate")?;
            kind.with_source_slots(context, "slots", |slots| {
                slots
                    .item_copies()
                    .iter()
                    .filter(|stack| predicate.test(stack))
                    .map(|stack| i32::from(stack.item_count))
                    .sum()
            })
        };
        let count_slots = move |context: &CommandContext| {
            kind.with_source_slots(context, "slots", |slots| slots.size() as i32)
        };
        parent = parent
            .then(literal("items").then(kind.wrap(ArgSide::Source, |node| {
                node.then(
                    argument("slots", ResourceOrIdArgumentType::SlotSource).then(
                        add_count_condition(
                            argument("item_predicate", ItemPredicateArgumentType),
                            expected,
                            count_items,
                        ),
                    ),
                )
            })))
            .then(literal("slots").then(kind.wrap(ArgSide::Source, |node| {
                node.then(add_count_condition(
                    argument("slots", ResourceOrIdArgumentType::SlotSource),
                    expected,
                    count_slots,
                ))
            })));
    }
    parent
}

fn check_stopwatch_matches(context: &CommandContext) -> Result<bool, CommandSyntaxError> {
    let id = context.get_argument::<Identifier>("id")?;
    let range = FloatRangeArgumentType::get(context, "range")?;
    let stopwatches = context
        .server()
        .stopwatches
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let id_str = id.to_string();
    let Some(stopwatch) = stopwatches.get(&id_str) else {
        return Err(crate::command::commands::stopwatch::ERROR_DOES_NOT_EXIST
            .create_without_context(TextComponent::text(id_str)));
    };
    let now = Stopwatches::current_time();
    let elapsed = stopwatch.elapsed_seconds(now);
    Ok(range.matches(elapsed))
}

fn execute_summon_modifier(context: &CommandContext) -> RedirectModifierResult {
    let entity_type = ResourceArgument::get_summonable_entity_type(context, "entity")?;
    let entity = super::summon::create_entity(context, entity_type, context.source.position, None)?;
    Ok(vec![Arc::new(
        context.source.as_ref().clone().with_entity(entity),
    )])
}

/// Vanilla `TraceableEntity.getOwner`.
fn traced_owner(entity: &dyn EntityBase) -> Option<Arc<dyn EntityBase>> {
    let world = entity.get_entity().world.load();
    if let Some(owner) = entity.get_projectile_owner() {
        return owner.get(&world);
    }
    let any = entity.cast_any();
    if let Some(fangs) = any.downcast_ref::<EvokerFangsEntity>() {
        return fangs.owner.get(&world);
    }
    if let Some(cloud) = any.downcast_ref::<AreaEffectCloudEntity>() {
        return cloud.owner.get(&world);
    }
    if let Some(vex) = any.downcast_ref::<VexEntity>() {
        return vex.get_owner();
    }
    // Items; every other entity has no owner here.
    entity.get_tnt_owner().or_else(|| entity.get_owner_entity())
}

/// Vanilla `OwnableEntity.getOwner`.
fn tame_owner(entity: &dyn EntityBase) -> Option<Arc<dyn EntityBase>> {
    if let Some(vex) = entity.cast_any().downcast_ref::<VexEntity>() {
        return vex.get_owner();
    }
    let uuid = entity.get_mob()?.get_owner_uuid()?;
    let world = entity.get_entity().world.load();
    if let Some(player) = world.get_player_by_uuid(uuid) {
        return Some(player);
    }
    world.get_entity_by_uuid(uuid)
}

/// Vanilla `Targeting.getTarget`.
fn target_of(entity: &dyn EntityBase) -> Option<Arc<dyn EntityBase>> {
    if let Some(interaction) = entity.cast_any().downcast_ref::<InteractionEntity>() {
        let player = interaction.get_target()?.player;
        let world = entity.get_entity().world.load();
        return world
            .get_player_by_uuid(player)
            .map(|player| player as Arc<dyn EntityBase>);
    }
    entity.get_mob()?.get_mob_entity().get_target()
}

/// Vanilla `Attackable.getLastAttacker`.
fn last_attacker(entity: &dyn EntityBase) -> Option<Arc<dyn EntityBase>> {
    if let Some(interaction) = entity.cast_any().downcast_ref::<InteractionEntity>() {
        let player = interaction.get_last_attacker()?.player;
        let world = entity.get_entity().world.load();
        return world
            .get_player_by_uuid(player)
            .map(|player| player as Arc<dyn EntityBase>);
    }
    entity.get_living_entity()?.get_last_hurt_by_mob()
}

/// Vanilla `expandOneToOneEntityRelation`.
fn relation(related: fn(&dyn EntityBase) -> Option<Arc<dyn EntityBase>>) -> RedirectModifier {
    RedirectModifier::Custom(Arc::new(move |context: &CommandContext| {
        let source = &context.source;
        Ok(source
            .entity
            .as_ref()
            .and_then(|entity| related(entity.as_ref()))
            .filter(|entity| !entity.get_entity().is_removed())
            .map(|entity| Arc::new(source.as_ref().clone().with_entity(entity)))
            .into_iter()
            .collect())
    }))
}

/// Vanilla `expandOneToManyEntityRelation` over the passengers.
fn execute_on_passengers_modifier(context: &CommandContext) -> RedirectModifierResult {
    let source = &context.source;
    let Some(entity) = &source.entity else {
        return Ok(vec![]);
    };
    let passengers = entity
        .get_entity()
        .passengers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    Ok(passengers
        .into_iter()
        .filter(|passenger| !passenger.get_entity().is_removed())
        .map(|passenger| Arc::new(source.as_ref().clone().with_entity(passenger)))
        .collect())
}

#[allow(clippy::too_many_lines)]
/// Vanilla `ExecuteCommand.storeValue` (scores): every holder gets the result (or 1/0 for
/// `success`) whenever the command reports one.
struct StoreScore {
    world: Arc<crate::world::World>,
    holders: Vec<String>,
    objective: String,
    requests_result: bool,
}

const fn stored_value(requests_result: bool, value: ReturnValue) -> i32 {
    if requests_result {
        value.result_value()
    } else if value.success_value() {
        1
    } else {
        0
    }
}

impl ReturnValueCallable for StoreScore {
    fn call(&self, value: ReturnValue) {
        let value = stored_value(self.requests_result, value);
        let mut scoreboard = self
            .world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for holder in &self.holders {
            scoreboard.set_score_value(
                self.world.as_ref(),
                holder.clone(),
                self.objective.clone(),
                value,
            );
        }
    }
}

/// Vanilla `ExecuteCommand.storeValue` (custom boss bars).
struct StoreBossbar {
    server: Arc<crate::server::Server>,
    id: String,
    value: bool,
    requests_result: bool,
}

impl ReturnValueCallable for StoreBossbar {
    fn call(&self, value: ReturnValue) {
        let value = stored_value(self.requests_result, value);
        let mut bossbars = self
            .server
            .bossbars
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // `CustomBossEvent.setValue/setMax` have no "unchanged" failure.
        let _ = if self.value {
            bossbars.update_value(&self.server, self.id.clone(), value)
        } else {
            bossbars.update_max(&self.server, self.id.clone(), value)
        };
    }
}

#[derive(Clone, Copy)]
enum StoreNumberType {
    Int,
    Float,
    Short,
    Long,
    Double,
    Byte,
}

/// Vanilla `ExecuteCommand.storeData`: errors while writing are ignored.
struct StoreData {
    accessor: Box<dyn DataAccessor>,
    path: NbtPath,
    number_type: StoreNumberType,
    scale: f64,
    requests_result: bool,
}

impl ReturnValueCallable for StoreData {
    fn call(&self, value: ReturnValue) {
        let value = f64::from(stored_value(self.requests_result, value)) * self.scale;
        let tag = match self.number_type {
            StoreNumberType::Int => NbtTag::Int(value as i32),
            StoreNumberType::Float => NbtTag::Float(value as f32),
            StoreNumberType::Short => NbtTag::Short(value as i32 as i16),
            StoreNumberType::Long => NbtTag::Long(value as i64),
            StoreNumberType::Double => NbtTag::Double(value),
            StoreNumberType::Byte => NbtTag::Byte(value as i32 as i8),
        };
        let Ok(data) = self.accessor.get_data() else {
            return;
        };
        let mut root = NbtTag::Compound(data);
        if self.path.set(&mut root, tag).is_ok()
            && let NbtTag::Compound(data) = root
        {
            let _ = self.accessor.set_data(&data);
        }
    }
}

/// Vanilla `CommandSourceStack.withCallback(callback, CommandResultCallback::chain)`.
fn with_store(
    context: &CommandContext,
    store: impl ReturnValueCallable + 'static,
) -> RedirectModifierResult {
    let store = ResultValueTaker(vec![Arc::new(store)]);
    Ok(vec![Arc::new(
        context
            .source
            .as_ref()
            .clone()
            .merge_command_result_taker(&store),
    )])
}

fn store_score_modifier(requests_result: bool) -> RedirectModifier {
    RedirectModifier::Custom(Arc::new(move |context: &CommandContext| {
        let holders = ScoreHolderArgumentType::get_score_holders(context, "targets")?
            .into_iter()
            .map(|holder| holder.name)
            .collect();
        let objective = ObjectiveArgumentType::get(context, "objective")?.to_string();
        let world = context.world().clone();
        ObjectiveArgumentType::objective_or_error(
            &world
                .scoreboard
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            &objective,
        )?;
        with_store(
            context,
            StoreScore {
                world,
                holders,
                objective,
                requests_result,
            },
        )
    }))
}

fn store_bossbar_modifier(requests_result: bool, value: bool) -> RedirectModifier {
    RedirectModifier::Custom(Arc::new(move |context: &CommandContext| {
        let id = BossbarIdArgumentType::get(context, "id")?;
        if !context
            .server()
            .bossbars
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .has_bossbar(&id)
        {
            return Err(ERROR_UNKNOWN_BOSSBAR.create_without_context(TextComponent::text(id)));
        }
        with_store(
            context,
            StoreBossbar {
                server: context.server().clone(),
                id,
                value,
                requests_result,
            },
        )
    }))
}

fn store_data_modifier(
    requests_result: bool,
    kind: TargetKind,
    number_type: StoreNumberType,
) -> RedirectModifier {
    RedirectModifier::Custom(Arc::new(move |context: &CommandContext| {
        let accessor = kind.access(context, "target")?;
        let path = context.get_argument::<NbtPath>("path")?.clone();
        let scale = DoubleArgumentType::get(context, "scale")?;
        with_store(
            context,
            StoreData {
                accessor,
                path,
                number_type,
                scale,
                requests_result,
            },
        )
    }))
}

/// Vanilla `ExecuteCommand.wrapStores` for `store result` / `store success`.
fn store_branch(name: &'static str, requests_result: bool) -> LiteralArgumentBuilder {
    let mut node = literal(name)
        .then(literal("score").then(
            argument("targets", ScoreHolderArgumentType::Multiple).then(
                argument("objective", ObjectiveArgumentType).redirect_with_modifier(
                    Redirection::Root,
                    store_score_modifier(requests_result),
                ),
            ),
        ))
        .then(
            literal("bossbar").then(
                argument("id", BossbarIdArgumentType)
                    .then(literal("value").redirect_with_modifier(
                        Redirection::Root,
                        store_bossbar_modifier(requests_result, true),
                    ))
                    .then(literal("max").redirect_with_modifier(
                        Redirection::Root,
                        store_bossbar_modifier(requests_result, false),
                    )),
            ),
        );
    for (kind, kind_name) in [
        (TargetKind::Block, "block"),
        (TargetKind::Entity, "entity"),
        (TargetKind::Storage, "storage"),
    ] {
        let mut path = argument("path", NbtPathArgumentType);
        for (number_type, type_name) in [
            (StoreNumberType::Int, "int"),
            (StoreNumberType::Float, "float"),
            (StoreNumberType::Short, "short"),
            (StoreNumberType::Long, "long"),
            (StoreNumberType::Double, "double"),
            (StoreNumberType::Byte, "byte"),
        ] {
            path = path.then(literal(type_name).then(
                argument("scale", DoubleArgumentType::any()).redirect_with_modifier(
                    Redirection::Root,
                    store_data_modifier(requests_result, kind, number_type),
                ),
            ));
        }
        node = node.then(literal(kind_name).then(make_target_arg(kind, "target").then(path)));
    }
    node
}

/// Vanilla `ExecuteCommand.scheduleFunctionConditionsAndTest` for one source: the functions
/// run in an isolated frame (`IsolatedCall`) as the source with its callbacks cleared, output
/// suppressed and at most game master permissions; the first one to return decides, none
/// returning counts as a failure (0, `FallthroughTask`).
fn function_condition_modifier(passes_if_nonzero: bool) -> RedirectModifier {
    RedirectModifier::CustomExecutor(Arc::new(move |context: &CommandContext| {
        let functions = function::get_functions(context, "name")?;
        if functions.is_empty() {
            return Ok(vec![]);
        }
        let server = context.server();
        // A function that fails to instantiate is left out (the error is not shown: the
        // condition is forked).
        let instantiated: Vec<_> = functions
            .iter()
            .filter_map(|function| {
                server
                    .datapack_manager
                    .instantiate(server, function, None)
                    .ok()
            })
            .collect();
        let executor = context
            .source
            .as_ref()
            .clone()
            .with_command_result_taker(ResultValueTaker::new())
            .with_silent()
            .with_maximum_permission(pumpkin_util::permission::PermissionLvl::Two);
        let result = Arc::new(std::sync::Mutex::new(None));
        let callback = ResultValueTaker(vec![Arc::new(ConditionResult(result.clone()))]);
        let finished = frame::run_isolated(callback, |isolated| {
            for lines in instantiated {
                frame::queue_call_function(
                    isolated,
                    server.clone(),
                    executor.clone(),
                    lines,
                    return_value_consumer_of(isolated),
                    true,
                );
            }
            frame::queue_fallthrough(isolated);
        });
        if !finished {
            return Ok(vec![]);
        }
        let value = *result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(match value {
            Some(value) if (value != 0) == passes_if_nonzero => vec![context.source.clone()],
            _ => vec![],
        })
    }))
}

/// `o.currentFrame().returnValueConsumer()` of an isolated call.
fn return_value_consumer_of(isolated: &frame::Frame) -> ResultValueTaker {
    isolated.return_value_consumer()
}

struct ConditionResult(Arc<std::sync::Mutex<Option<i32>>>);

impl ReturnValueCallable for ConditionResult {
    fn call(&self, value: ReturnValue) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(value.result_value());
    }
}

fn function_condition(passes_if_nonzero: bool) -> LiteralArgumentBuilder {
    literal("function").then(
        argument("name", FunctionArgumentType)
            .suggests(function::FunctionSuggestionProvider)
            .fork(
                Redirection::Root,
                function_condition_modifier(passes_if_nonzero),
            ),
    )
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let builder = command("execute", DESCRIPTION)
        .requires(PERMISSION)
        .then(literal("run").redirect(Redirection::Root))
        .then(
            literal("store")
                .then(store_branch("result", true))
                .then(store_branch("success", false)),
        )
        .then(
            literal("as").then(argument("targets", EntityArgumentType::Entities).fork(
                Redirection::Root,
                RedirectModifier::Custom(Arc::new(execute_as_modifier)),
            )),
        )
        .then(
            literal("at").then(argument("targets", EntityArgumentType::Entities).fork(
                Redirection::Root,
                RedirectModifier::Custom(Arc::new(execute_at_modifier)),
            )),
        )
        .then(literal("in").then(
            argument("dimension", ResourceKeyArgument(DIMENSION_REGISTRY)).redirect_with_modifier(
                Redirection::Root,
                RedirectModifier::Custom(Arc::new(execute_in_modifier)),
            ),
        ))
        .then(
            literal("positioned")
                .then(
                    literal("as").then(argument("targets", EntityArgumentType::Entities).fork(
                        Redirection::Root,
                        RedirectModifier::Custom(Arc::new(execute_positioned_as_modifier)),
                    )),
                )
                .then(
                    literal("over").then(
                        argument(
                            "heightmap",
                            ClientParsed::new(
                                StringArgumentType::SingleWord,
                                JavaClientArgumentType::Heightmap,
                            ),
                        )
                        .redirect_with_modifier(
                            Redirection::Root,
                            RedirectModifier::Custom(Arc::new(execute_positioned_over_modifier)),
                        ),
                    ),
                )
                .then(
                    argument("pos", Vec3ArgumentType::Default).redirect_with_modifier(
                        Redirection::Root,
                        RedirectModifier::Custom(Arc::new(execute_positioned_modifier)),
                    ),
                ),
        )
        .then(
            literal("rotated")
                .then(
                    literal("as").then(argument("targets", EntityArgumentType::Entities).fork(
                        Redirection::Root,
                        RedirectModifier::Custom(Arc::new(execute_rotated_as_modifier)),
                    )),
                )
                .then(
                    argument("rot", RotationArgumentType).redirect_with_modifier(
                        Redirection::Root,
                        RedirectModifier::Custom(Arc::new(execute_rotated_modifier)),
                    ),
                ),
        )
        .then(literal("align").then(
            argument("axes", SwizzleArgumentType).redirect_with_modifier(
                Redirection::Root,
                RedirectModifier::Custom(Arc::new(execute_align_modifier)),
            ),
        ))
        .then(literal("anchored").then(
            argument("anchor", EntityAnchorArgumentType).redirect_with_modifier(
                Redirection::Root,
                RedirectModifier::Custom(Arc::new(execute_anchored_modifier)),
            ),
        ))
        .then(
            literal("facing")
                .then(literal("entity").then(
                    argument("targets", EntityArgumentType::Entities).then(
                        argument("anchor", EntityAnchorArgumentType).fork(
                            Redirection::Root,
                            RedirectModifier::Custom(Arc::new(execute_facing_entity_modifier)),
                        ),
                    ),
                ))
                .then(
                    argument("pos", Vec3ArgumentType::Default).redirect_with_modifier(
                        Redirection::Root,
                        RedirectModifier::Custom(Arc::new(execute_facing_modifier)),
                    ),
                ),
        )
        .then(literal("summon").then(
            argument("entity", ENTITY_TYPE_ARGUMENT.clone()).redirect_with_modifier(
                Redirection::Root,
                RedirectModifier::Custom(Arc::new(execute_summon_modifier)),
            ),
        ))
        .then(
            literal("on")
                .then(literal("owner").fork(Redirection::Root, relation(tame_owner)))
                .then(literal("leasher").fork(
                    Redirection::Root,
                    relation(|entity| entity.get_entity().get_leash_holder()),
                ))
                .then(literal("target").fork(Redirection::Root, relation(target_of)))
                .then(literal("attacker").fork(Redirection::Root, relation(last_attacker)))
                .then(literal("vehicle").fork(
                    Redirection::Root,
                    relation(|entity| entity.get_entity().get_vehicle()),
                ))
                .then(literal("controller").fork(
                    Redirection::Root,
                    relation(EntityBase::get_controlling_passenger),
                ))
                .then(literal("origin").fork(Redirection::Root, relation(traced_owner)))
                .then(literal("passengers").fork(
                    Redirection::Root,
                    RedirectModifier::Custom(Arc::new(execute_on_passengers_modifier)),
                )),
        )
        .then(add_conditionals(literal("if"), true))
        .then(add_conditionals(literal("unless"), false));
    let execute_node_id = dispatcher.register(builder);

    set_redirects_to_execute(
        &mut dispatcher.tree,
        NodeId::from(execute_node_id),
        execute_node_id,
    );
}

fn set_redirects_to_execute(tree: &mut Tree, parent: NodeId, execute_id: CommandNodeId) {
    for child_id in tree.get_children(parent) {
        if let Some(redirect) = tree[child_id].redirect()
            && matches!(redirect, Redirection::Root)
            && tree[child_id].name() != "run"
        {
            tree[child_id].set_redirect(Some(Redirection::Local(NodeId::from(execute_id))));
        }
        set_redirects_to_execute(tree, child_id, execute_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::CommandSource;
    use crate::world::scoreboard::{NoTarget, ScoreboardObjective};
    use pumpkin_protocol::java::client::play::RenderType;

    #[test]
    fn positioned_coordinates_reset_the_entity_anchor() {
        use pumpkin_util::math::vector3::Vector3;

        let mut dispatcher = CommandDispatcher::new();
        register(&mut dispatcher, &PermissionRegistry::default());
        let mut source = CommandSource::dummy();
        source.entity_anchor = EntityAnchor::Eyes;
        source.position = Vector3::new(4.0, 60.0, 6.0);
        for (input, expected) in [
            (
                "execute positioned 1.25 64 -2.5",
                Vector3::new(1.25, 64.0, -2.5),
            ),
            ("execute positioned ~1 ~2 ~-3", Vector3::new(5.0, 62.0, 3.0)),
        ] {
            let parsed = dispatcher.parse_input(input, &source);
            assert!(parsed.errors.is_empty(), "{input}: {:?}", parsed.errors);
            let context = parsed.context.build(input);
            let sources = execute_positioned_modifier(&context).unwrap();
            assert_eq!(sources.len(), 1);
            assert_eq!(sources[0].position, expected);
            assert_eq!(sources[0].entity_anchor, EntityAnchor::Feet);
            assert_eq!(source.entity_anchor, EntityAnchor::Eyes);
        }
    }

    #[test]
    fn score_lookup_distinguishes_missing_objectives_and_scores() {
        let mut scoreboard = Scoreboard::new();
        let error = get_score_value(&scoreboard, "#target", "missing").unwrap_err();
        let message = serde_json::to_value(error.message).unwrap();
        assert_eq!(
            message["translate"],
            translation::java::ARGUMENTS_OBJECTIVE_NOTFOUND
        );
        assert_eq!(message["with"][0]["text"], "missing");

        for criterion in ["dummy", "health"] {
            scoreboard.add_objective(
                &NoTarget,
                ScoreboardObjective::new(
                    criterion,
                    TextComponent::text(criterion),
                    RenderType::Integer,
                    None,
                    criterion,
                ),
            );
            assert_eq!(
                get_score_value(&scoreboard, "#target", criterion).unwrap(),
                None
            );
            assert!(scoreboard.get_score("#target", criterion).is_none());
            for value in [0, -7, i32::MAX] {
                scoreboard.set_score_value(&NoTarget, "#target", criterion, value);
                assert_eq!(
                    get_score_value(&scoreboard, "#target", criterion).unwrap(),
                    Some(value)
                );
            }
        }
    }

    #[test]
    fn add_conditionals_accept_single_score_holders() {
        let mut dispatcher = CommandDispatcher::new();
        register(&mut dispatcher, &PermissionRegistry::default());
        let source = Arc::new(CommandSource::dummy());
        for condition in ["if", "unless"] {
            for holder in ["Fake", "#temp", "$x", "@s", "@e[limit=1]"] {
                for comparison in [
                    "matches 1..",
                    "= @s other",
                    "< @e[limit=1] other",
                    "<= $reference other",
                    "> #reference other",
                    ">= Fake other",
                ] {
                    let input = format!("execute {condition} score {holder} test {comparison}");
                    let result = dispatcher.parse_input(&input, &source);
                    assert!(result.errors.is_empty(), "{input}: {:?}", result.errors);
                    assert_eq!(result.reader.remaining_length(), 0, "{input}");
                    assert!(result.context.build(&input).command.is_some(), "{input}");
                }
            }
        }
    }

    #[test]
    fn add_conditionals_reject_multiple_holder_selectors() {
        let mut dispatcher = CommandDispatcher::new();
        register(&mut dispatcher, &PermissionRegistry::default());
        let source = Arc::new(CommandSource::dummy());
        for condition in ["if", "unless"] {
            for arguments in [
                "@a test matches 1",
                "@e test matches 1",
                "Fake test = @a other",
                "@s test >= @e other",
            ] {
                let input = format!("execute {condition} score {arguments}");
                let result = dispatcher.parse_input(&input, &source);
                assert!(!result.errors.is_empty(), "{input}");
            }
        }
    }
}
