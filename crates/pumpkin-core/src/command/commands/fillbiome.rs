use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::coordinates::block_pos::{
    BlockPosArgumentType, OUT_OF_BOUNDS_ERROR_TYPE,
};
use crate::command::argument_types::resource_key::{BIOME_REGISTRY, ResourceKeyArgument};
use crate::command::argument_types::resource_or_tag::{ResourceOrTag, ResourceOrTagArgument};
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::net::java::chunk_data::CChunkData;
use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_world::chunk::io::Dirtiable;

const DESCRIPTION: &str = "Changes biomes of an area.";
const PERMISSION: &str = "minecraft:command.fillbiome";

static ERROR_TOOBIG: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_FILLBIOME_TOOBIG,
    translation::java::COMMANDS_FILLBIOME_TOOBIG,
);

static UNLOADED_ERROR_TYPE: CommandErrorType<0> = CommandErrorType::new(
    translation::java::ARGUMENT_POS_UNLOADED,
    translation::java::ARGUMENT_POS_UNLOADED,
);

static ERROR_NO_BIOMES_SET: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_FILLBIOME_NO_CHANGES,
    translation::java::COMMANDS_FILLBIOME_NO_CHANGES,
);

struct FillBiomeExecutor {
    has_replace: bool,
}

impl CommandExecutor for FillBiomeExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let from_pos = BlockPosArgumentType::get_block_pos(context, "from")?;
        let to_pos = BlockPosArgumentType::get_block_pos(context, "to")?;

        let world = context.world();
        if !world.is_in_build_limit(from_pos) || !world.is_in_build_limit(to_pos) {
            return Err(OUT_OF_BOUNDS_ERROR_TYPE.create_without_context());
        }

        let min_x = from_pos.0.x.min(to_pos.0.x);
        let max_x = from_pos.0.x.max(to_pos.0.x);
        let min_y = from_pos.0.y.min(to_pos.0.y);
        let max_y = from_pos.0.y.max(to_pos.0.y);
        let min_z = from_pos.0.z.min(to_pos.0.z);
        let max_z = from_pos.0.z.max(to_pos.0.z);

        let volume = i64::from(max_x - min_x + 1)
            * i64::from(max_y - min_y + 1)
            * i64::from(max_z - min_z + 1);

        // Vanilla `FillBiomeCommand.fill`: the `max_block_modifications` game rule.
        let limit = world.level_info.load().game_rules.max_block_modifications;
        if volume > limit {
            return Err(ERROR_TOOBIG.create_without_context_args_slice(&[
                TextComponent::text(limit.to_string()),
                TextComponent::text(volume.to_string()),
            ]));
        }

        let target_biome = ResourceKeyArgument::get_biome(context, "biome")?;

        let replace_biomes = if self.has_replace {
            Some(context.get_argument::<ResourceOrTag>("filter")?.biome_ids())
        } else {
            None
        };

        let target_biome_id = target_biome.id;
        let chunks = (min_z >> 4..=max_z >> 4)
            .flat_map(|z| (min_x >> 4..=max_x >> 4).map(move |x| Vector2::new(x, z)));
        // Vanilla touches nothing unless every chunk is loaded.
        if chunks
            .clone()
            .any(|pos| world.level.read_chunk_sync(&pos, |_| ()).is_none())
        {
            return Err(UNLOADED_ERROR_TYPE.create_without_context());
        }

        let mut changed_count = 0;
        for chunk_pos in chunks {
            let start = (chunk_pos.x << 4, chunk_pos.y << 4);
            let changed = world.level.read_chunk_sync(&chunk_pos, |chunk| {
                let mut count = 0;
                for y in min_y..=max_y {
                    let rel_y = (y - chunk.section.min_y) as usize;
                    for z in min_z.max(start.1)..=max_z.min(start.1 + 15) {
                        for x in min_x.max(start.0)..=max_x.min(start.0 + 15) {
                            let (rel_x, rel_z) = ((x & 15) as usize, (z & 15) as usize);
                            let current = chunk.section.get_relative_biome(rel_x, rel_y, rel_z);
                            if current.is_some_and(|current| {
                                current != target_biome_id
                                    && replace_biomes
                                        .as_ref()
                                        .is_none_or(|replace| replace.contains(&current))
                            }) {
                                chunk.section.set_relative_biome(
                                    rel_x,
                                    rel_y,
                                    rel_z,
                                    target_biome_id,
                                );
                                count += 1;
                            }
                        }
                    }
                }
                (count > 0).then(|| {
                    chunk.mark_dirty(true);
                    (count, chunk.clone())
                })
            });

            if let Some(Some((count, chunk))) = changed {
                changed_count += count;
                world.broadcast_to_chunk_except(chunk_pos, &[], &CChunkData(&chunk));
            }
        }
        if changed_count == 0 {
            return Err(ERROR_NO_BIOMES_SET.create_without_context());
        }

        let msg = TextComponent::translate_cross(
            translation::java::COMMANDS_FILLBIOME_SUCCESS_COUNT,
            translation::java::COMMANDS_FILLBIOME_SUCCESS_COUNT,
            [
                TextComponent::text(changed_count.to_string()),
                TextComponent::text(min_x.to_string()),
                TextComponent::text(min_y.to_string()),
                TextComponent::text(min_z.to_string()),
                TextComponent::text(max_x.to_string()),
                TextComponent::text(max_y.to_string()),
                TextComponent::text(max_z.to_string()),
            ],
        );
        context.source.send_feedback(msg, true);

        Ok(changed_count)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let builder = command("fillbiome", DESCRIPTION).requires(PERMISSION).then(
        argument("from", BlockPosArgumentType).then(
            argument("to", BlockPosArgumentType).then(
                argument("biome", ResourceKeyArgument(BIOME_REGISTRY))
                    .executes(FillBiomeExecutor { has_replace: false })
                    .then(
                        literal("replace").then(
                            argument("filter", ResourceOrTagArgument(BIOME_REGISTRY.clone()))
                                .executes(FillBiomeExecutor { has_replace: true }),
                        ),
                    ),
            ),
        ),
    );

    dispatcher.register(builder);
}
