use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::coordinates::Coordinates;
use crate::command::argument_types::coordinates::block_pos::OUT_OF_WORLD_ERROR_TYPE;
use crate::command::argument_types::coordinates::column_pos::ColumnPosArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

const DESCRIPTION: &str = "Constantly load chunks in the world.";
const PERMISSION: &str = "minecraft:command.forceload";

static ERROR_FAILED_ADD: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_FORCELOAD_ADDED_FAILURE,
    translation::java::COMMANDS_FORCELOAD_ADDED_FAILURE,
);
static ERROR_FAILED_REMOVE: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_FORCELOAD_REMOVED_FAILURE,
    translation::java::COMMANDS_FORCELOAD_REMOVED_FAILURE,
);
static ERROR_NOT_TICKING: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_FORCELOAD_QUERY_FAILURE,
    translation::java::COMMANDS_FORCELOAD_QUERY_FAILURE,
);
static ERROR_TOO_MANY: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_FORCELOAD_TOOBIG,
    translation::java::COMMANDS_FORCELOAD_TOOBIG,
);

/// The most chunks one command may change.
const MAX_CHUNK_LIMIT: i64 = 256;

/// Vanilla `ChunkPos.toString`.
fn chunk_text(pos: Vector2<i32>) -> TextComponent {
    TextComponent::text(format!("[{}, {}]", pos.x, pos.y))
}

/// Vanilla `ForceLoadCommand.changeForceLoad`: only chunks whose state changed count.
fn change_force_load(context: &CommandContext, add: bool) -> CommandExecutorResult {
    let from = ColumnPosArgumentType::get_column_pos(context, "from")?.0;
    let to = if context.get_argument::<Coordinates>("to").is_ok() {
        ColumnPosArgumentType::get_column_pos(context, "to")?.0
    } else {
        from
    };

    let min = Vector2::new(from.x.min(to.x), from.y.min(to.y));
    let max = Vector2::new(from.x.max(to.x), from.y.max(to.y));
    if min.x < -30_000_000 || min.y < -30_000_000 || max.x >= 30_000_000 || max.y >= 30_000_000 {
        return Err(OUT_OF_WORLD_ERROR_TYPE.create_without_context());
    }

    let min = Vector2::new(min.x >> 4, min.y >> 4);
    let max = Vector2::new(max.x >> 4, max.y >> 4);
    let chunk_count = (i64::from(max.x - min.x) + 1) * (i64::from(max.y - min.y) + 1);
    if chunk_count > MAX_CHUNK_LIMIT {
        return Err(ERROR_TOO_MANY.create_without_context(
            TextComponent::text(MAX_CHUNK_LIMIT.to_string()),
            TextComponent::text(chunk_count.to_string()),
        ));
    }

    let world = context.source.world();
    let mut changed = Vec::new();
    {
        let mut forced = world
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for x in min.x..=max.x {
            for z in min.y..=max.y {
                let pos = Vector2::new(x, z);
                let did_change = if add {
                    forced.insert(pos)
                } else {
                    forced.remove(&pos)
                };
                if did_change {
                    changed.push(pos);
                }
            }
        }
    }

    let Some(first) = changed.first() else {
        let error = if add {
            &ERROR_FAILED_ADD
        } else {
            &ERROR_FAILED_REMOVE
        };
        return Err(error.create_without_context());
    };
    world.update_active_chunks();

    let dimension = TextComponent::text(world.dimension.minecraft_name.to_string());
    let text = if changed.len() == 1 {
        let key = if add {
            translation::java::COMMANDS_FORCELOAD_ADDED_SINGLE
        } else {
            translation::java::COMMANDS_FORCELOAD_REMOVED_SINGLE
        };
        TextComponent::translate_cross(key, key, [chunk_text(*first), dimension])
    } else {
        let key = if add {
            translation::java::COMMANDS_FORCELOAD_ADDED_MULTIPLE
        } else {
            translation::java::COMMANDS_FORCELOAD_REMOVED_MULTIPLE
        };
        TextComponent::translate_cross(
            key,
            key,
            [
                TextComponent::text(changed.len().to_string()),
                dimension,
                chunk_text(min),
                chunk_text(max),
            ],
        )
    };
    context.source.send_feedback(text, true);

    Ok(changed.len() as i32)
}

struct ForceloadAddExecutor;

impl CommandExecutor for ForceloadAddExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        change_force_load(context, true)
    }
}

struct ForceloadRemoveExecutor;

impl CommandExecutor for ForceloadRemoveExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        change_force_load(context, false)
    }
}

struct ForceloadRemoveAllExecutor;

impl CommandExecutor for ForceloadRemoveAllExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let world = context.source.world();
        world
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        world.update_active_chunks();

        let text = TextComponent::translate_cross(
            translation::java::COMMANDS_FORCELOAD_REMOVED_ALL,
            translation::java::COMMANDS_FORCELOAD_REMOVED_ALL,
            [TextComponent::text(
                world.dimension.minecraft_name.to_string(),
            )],
        );
        context.source.send_feedback(text, true);

        // Vanilla `ForceLoadCommand.removeAll` always returns 0.
        Ok(0)
    }
}

/// Vanilla `ForceLoadCommand.queryForceLoad`.
struct ForceloadQueryExecutor;

impl CommandExecutor for ForceloadQueryExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let pos = ColumnPosArgumentType::get_column_pos(context, "pos")?.0;
        let chunk_pos = Vector2::new(pos.x >> 4, pos.y >> 4);

        let world = context.source.world();
        let is_forced = world
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&chunk_pos);
        let dimension = TextComponent::text(world.dimension.minecraft_name.to_string());

        if !is_forced {
            return Err(ERROR_NOT_TICKING.create_without_context(chunk_text(chunk_pos), dimension));
        }
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_FORCELOAD_QUERY_SUCCESS,
                translation::java::COMMANDS_FORCELOAD_QUERY_SUCCESS,
                [chunk_text(chunk_pos), dimension],
            ),
            false,
        );
        Ok(1)
    }
}

/// Vanilla `ForceLoadCommand.listForceLoad`.
struct ForceloadListExecutor;

impl CommandExecutor for ForceloadListExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let world = context.source.world();
        let mut chunks: Vec<Vector2<i32>> = world
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .copied()
            .collect();
        // Sorted like the packed longs: z is the high half, x the unsigned low half.
        chunks.sort_unstable_by_key(|pos| (pos.y, pos.x as u32));

        let dimension = TextComponent::text(world.dimension.minecraft_name.to_string());
        if chunks.is_empty() {
            context.source.send_error(TextComponent::translate_cross(
                translation::java::COMMANDS_FORCELOAD_ADDED_NONE,
                translation::java::COMMANDS_FORCELOAD_ADDED_NONE,
                [dimension],
            ));
            return Ok(0);
        }

        let list = chunks
            .iter()
            .map(|pos| format!("[{}, {}]", pos.x, pos.y))
            .collect::<Vec<_>>()
            .join(", ");
        let text = if chunks.len() == 1 {
            TextComponent::translate_cross(
                translation::java::COMMANDS_FORCELOAD_LIST_SINGLE,
                translation::java::COMMANDS_FORCELOAD_LIST_SINGLE,
                [dimension, TextComponent::text(list)],
            )
        } else {
            TextComponent::translate_cross(
                translation::java::COMMANDS_FORCELOAD_LIST_MULTIPLE,
                translation::java::COMMANDS_FORCELOAD_LIST_MULTIPLE,
                [
                    TextComponent::text(chunks.len().to_string()),
                    dimension,
                    TextComponent::text(list),
                ],
            )
        };
        context.source.send_feedback(text, false);

        Ok(chunks.len() as i32)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let builder = command("forceload", DESCRIPTION)
        .requires(PERMISSION)
        .then(
            literal("add").then(
                argument("from", ColumnPosArgumentType)
                    .executes(ForceloadAddExecutor)
                    .then(argument("to", ColumnPosArgumentType).executes(ForceloadAddExecutor)),
            ),
        )
        .then(
            literal("remove")
                .then(literal("all").executes(ForceloadRemoveAllExecutor))
                .then(
                    argument("from", ColumnPosArgumentType)
                        .executes(ForceloadRemoveExecutor)
                        .then(
                            argument("to", ColumnPosArgumentType).executes(ForceloadRemoveExecutor),
                        ),
                ),
        )
        .then(
            literal("query")
                .executes(ForceloadListExecutor)
                .then(argument("pos", ColumnPosArgumentType).executes(ForceloadQueryExecutor)),
        );

    dispatcher.register(builder);
}
