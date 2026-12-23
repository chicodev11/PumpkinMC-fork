use crate::block::PlayerPlacedArgs;
use std::sync::{Arc, atomic::Ordering};

use super::redstone::block_receives_redstone_power;
use crate::block::entities::command_block::CommandBlockEntity;
use crate::command::CommandSender;
use crate::entity::EntityBase;
use crate::{
    block::{
        BlockBehaviour, BlockMetadata, NormalUseArgs, OnNeighborUpdateArgs, OnPlaceArgs,
        OnScheduledTickArgs, PlacedArgs, registry::BlockActionResult,
    },
    server::Server,
    world::World,
};

use pumpkin_data::block_properties::{CommandBlockLikeProperties, Facing};
use pumpkin_data::{Block, BlockId, BlockState, BlockStateId, FacingExt, Rotation};

use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use tracing::warn;

pub struct CommandBlock;

impl CommandBlock {
    fn get_relative_facing(
        world: &World,
        pos: &BlockPos,
        dir: Facing,
    ) -> Option<(BlockPos, CommandBlockLikeProperties)> {
        let target_pos = pos.offset(dir.to_block_direction().to_offset());
        let (block, state_id) = world.get_block_and_state_id(&target_pos);
        if !matches!(
            block.id,
            BlockId::COMMAND_BLOCK
                | BlockId::CHAIN_COMMAND_BLOCK
                | BlockId::REPEATING_COMMAND_BLOCK
        ) {
            return None;
        }

        let props = CommandBlockLikeProperties::from_state_id(state_id);

        Some((target_pos, props))
    }

    /// Equivalent to vanilla `CommandBlockEntity.markConditionMet()`. Conditional
    /// command blocks inspect the command block behind their own facing direction.
    fn conditions_met(world: &World, pos: &BlockPos) -> bool {
        let (_block, state_id) = world.get_block_and_state_id(pos);
        let props = CommandBlockLikeProperties::from_state_id(state_id);

        if !props.conditional {
            return true;
        }

        let Some(before) = Self::get_relative_facing(world, pos, props.facing.opposite()) else {
            return false;
        };
        let Some(before_entity) = world.get_block_entity(&before.0) else {
            warn!("Command block has no matching entity");
            return false;
        };
        let Some(command_entity) = before_entity.as_any().downcast_ref::<CommandBlockEntity>()
        else {
            warn!("Block entity at {} is not a command block", before.0);
            return false;
        };

        command_entity.success_count.load(Ordering::Relaxed) > 0
    }

    fn mark_condition_met(
        world: &World,
        command_block: &CommandBlockEntity,
        pos: &BlockPos,
    ) -> bool {
        let condition_met = Self::conditions_met(world, pos);
        command_block
            .condition_met
            .store(condition_met, Ordering::Release);
        condition_met
    }

    /// Mirrors `CommandBlockEntity.setAutomatic` when `loadAdditional` transitions `auto` from
    /// `false` to `true` on an unpowered non-sequence command block.
    pub(crate) fn schedule_auto_if_needed(
        world: &World,
        command_block: &CommandBlockEntity,
        pos: &BlockPos,
        previous_auto: bool,
    ) {
        if previous_auto
            || !command_block.auto.load(Ordering::Relaxed)
            || command_block.powered.load(Ordering::Relaxed)
        {
            return;
        }
        let block = world.get_block(pos);
        if !matches!(
            block.id,
            BlockId::COMMAND_BLOCK | BlockId::REPEATING_COMMAND_BLOCK
        ) {
            return;
        }
        Self::schedule(world, command_block, pos);
    }

    /// Vanilla `CommandBlockEntity.scheduleTick`
    pub(crate) fn schedule(world: &World, command_block: &CommandBlockEntity, pos: &BlockPos) {
        Self::mark_condition_met(world, command_block, pos);
        world.schedule_block_tick(world.get_block(pos), *pos, 1, TickPriority::Normal);
    }

    /// Mirrors vanilla CommandBlock.setPoweredAndUpdate: only a power edge mutates
    /// the powered state, and a REDSTONE-mode rising edge records the condition and
    /// schedules execution one tick later. Chain/automatic blocks do not schedule
    /// themselves from the edge.
    fn update(
        world: &World,
        block: &Block,
        command_block: &CommandBlockEntity,
        pos: &BlockPos,
        powered: bool,
    ) {
        let was_powered = command_block.powered.load(Ordering::Relaxed);
        if was_powered == powered {
            return;
        }

        command_block.powered.store(powered, Ordering::Relaxed);
        if !powered
            || command_block.auto.load(Ordering::Relaxed)
            || block.id == Block::CHAIN_COMMAND_BLOCK.id
        {
            return;
        }

        Self::mark_condition_met(world, command_block, pos);
        world.schedule_block_tick(block, *pos, 1, TickPriority::Normal);
    }

    /// Vanilla `BaseCommandBlock.performCommand`: false when it already ran this tick.
    fn perform_command(
        server: &Arc<Server>,
        world: &Arc<World>,
        command_entity: Arc<CommandBlockEntity>,
    ) -> bool {
        let game_time = world.get_world_age();
        if command_entity.last_execution.load(Ordering::Acquire) == game_time {
            return false;
        }
        let command = command_entity
            .command
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if command.eq_ignore_ascii_case("Searge") {
            "#itzlipofutzli".clone_into(
                &mut command_entity
                    .last_output
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            );
            command_entity.success_count.store(1, Ordering::Release);
            return true;
        }
        command_entity.success_count.store(0, Ordering::Release);
        command_entity.last_execution.store(
            if command_entity.update_last_execution.load(Ordering::Acquire) {
                game_time
            } else {
                -1
            },
            Ordering::Release,
        );
        if world.level_info.load().game_rules.command_blocks_work && !command.is_empty() {
            command_entity
                .last_output
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
            let source =
                CommandSender::CommandBlock(command_entity, world.clone()).into_source(server);
            server
                .command_dispatcher
                .load()
                .handle_command(&source, &command);
        }
        true
    }

    /// Vanilla `CommandBlock.execute`: the block's own command, then the chain in front of it.
    fn execute(
        server: &Arc<Server>,
        world: &Arc<World>,
        command_entity: Arc<CommandBlockEntity>,
        pos: BlockPos,
        facing: Facing,
    ) {
        let has_command = !command_entity
            .command
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty();
        if has_command {
            Self::perform_command(server, world, command_entity);
        } else {
            command_entity.success_count.store(0, Ordering::Release);
        }
        Self::execute_chain(server, world, pos, facing);
    }

    /// Vanilla `CommandBlock.executeChain`.
    fn execute_chain(
        server: &Arc<Server>,
        world: &Arc<World>,
        mut pos: BlockPos,
        mut direction: Facing,
    ) {
        let limit = world
            .level_info
            .load()
            .game_rules
            .max_command_sequence_length
            .max(0);
        let mut remaining = limit;
        while remaining > 0 {
            remaining -= 1;
            pos = pos.offset(direction.to_block_direction().to_offset());
            let (block, state_id) = world.get_block_and_state_id(&pos);
            if block != &Block::CHAIN_COMMAND_BLOCK {
                return;
            }
            let Some(command_entity) = world
                .get_block_entity(&pos)
                .and_then(|entity| Arc::downcast::<CommandBlockEntity>(entity).ok())
            else {
                return;
            };
            let props = CommandBlockLikeProperties::from_state_id(state_id);
            if command_entity.powered.load(Ordering::Relaxed)
                || command_entity.auto.load(Ordering::Relaxed)
            {
                if Self::mark_condition_met(world, &command_entity, &pos) {
                    if !Self::perform_command(server, world, command_entity) {
                        return;
                    }
                    world.update_neighbour_for_output_signal(&pos, block);
                } else if props.conditional {
                    command_entity.success_count.store(0, Ordering::Release);
                }
            }
            // Each chain block's own facing leads on, so chains can turn.
            direction = props.facing;
        }
        warn!("Command Block chain tried to execute more than {limit} steps!");
    }
}

impl BlockMetadata for CommandBlock {
    fn ids() -> Box<[BlockId]> {
        [
            BlockId::COMMAND_BLOCK,
            BlockId::CHAIN_COMMAND_BLOCK,
            BlockId::REPEATING_COMMAND_BLOCK,
        ]
        .into()
    }
}

impl BlockBehaviour for CommandBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut props = CommandBlockLikeProperties::default(args.block);
        props.facing = args.player.get_entity().get_facing().opposite();
        props.to_state_id(args.block)
    }

    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        {
            if !args.player.can_use_game_master_blocks() {
                return BlockActionResult::Pass;
            }
            let Some(block_entity) = args.world.get_block_entity(args.position) else {
                return BlockActionResult::Pass;
            };
            // Vanilla `ServerPlayer.openCommandBlock`: only this player gets the command.
            if let Some(command) = block_entity.as_any().downcast_ref::<CommandBlockEntity>() {
                let mut nbt = pumpkin_nbt::compound::NbtCompound::new();
                command.write_sync_nbt(&mut nbt);
                let bytes = pumpkin_nbt::Nbt::from(nbt).write_unnamed();
                args.player.try_send_client_packet(
                    &pumpkin_protocol::java::client::play::CBlockEntityData::new(
                        *args.position,
                        pumpkin_protocol::codec::var_int::VarInt(block_entity.get_id() as i32),
                        bytes.as_ref().into(),
                    ),
                );
            }
            // Bedrock clients read the command from the block actor.
            args.world.update_block_entity(&block_entity);
            BlockActionResult::SuccessServer
        }
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        {
            if let Some(block_entity) = args.world.get_block_entity(args.position) {
                if block_entity.resource_location() != CommandBlockEntity::ID {
                    return;
                }
                let Some(command_entity) =
                    block_entity.as_any().downcast_ref::<CommandBlockEntity>()
                else {
                    warn!("Block entity at {} is not a command block", args.position);
                    return;
                };

                Self::update(
                    args.world,
                    args.block,
                    command_entity,
                    args.position,
                    block_receives_redstone_power(args.world, args.position),
                );
            }
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let Some(block_entity) = args.world.get_block_entity(args.position) else {
            return;
        };
        if block_entity.resource_location() != CommandBlockEntity::ID {
            return;
        }

        let Some(command_entity) = block_entity.as_any().downcast_ref::<CommandBlockEntity>()
        else {
            warn!("Block entity at {} is not a command block", args.position);
            return;
        };
        let Some(server) = args.world.server.upgrade() else {
            return;
        };

        let block = args.world.get_block(args.position);
        let state_id = args.world.get_block_state_id(args.position);
        let props = CommandBlockLikeProperties::from_state_id(state_id);
        let was_condition_met = command_entity.condition_met.load(Ordering::Acquire);

        let should_execute = if block == &Block::REPEATING_COMMAND_BLOCK {
            // Vanilla computes the next condition before using the condition captured
            // for this tick.
            Self::mark_condition_met(args.world, command_entity, args.position);
            was_condition_met
        } else if block == &Block::COMMAND_BLOCK {
            was_condition_met
        } else {
            // Sequence command blocks execute only as part of a chain.
            false
        };

        if should_execute {
            if let Ok(command_entity) = Arc::downcast::<CommandBlockEntity>(block_entity.clone()) {
                Self::execute(
                    &server,
                    args.world,
                    command_entity,
                    *args.position,
                    props.facing,
                );
            }
        } else if props.conditional {
            command_entity.success_count.store(0, Ordering::Release);
        }

        let is_auto = command_entity.auto.load(Ordering::Relaxed);
        let can_run = command_entity.powered.load(Ordering::Relaxed) || is_auto;
        if block == &Block::REPEATING_COMMAND_BLOCK && can_run {
            args.world
                .schedule_block_tick(block, *args.position, 1, TickPriority::Normal);
        }

        args.world
            .update_neighbour_for_output_signal(args.position, block);
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        // Switching the mode keeps the entity.
        if !args
            .world
            .get_block_entity(args.position)
            .is_some_and(|entity| entity.as_any().is::<CommandBlockEntity>())
        {
            args.world
                .add_block_entity(Arc::new(CommandBlockEntity::new(
                    *args.position,
                    true,
                    false,
                )));
        }
    }

    /// Vanilla `CommandBlock.setPlacedBy`: an item without block entity data starts with the
    /// world's feedback rule, and a chain block always active.
    fn player_placed(&self, args: PlayerPlacedArgs<'_>) {
        let Some(entity) = args.world.get_block_entity(args.position) else {
            return;
        };
        let Some(command_entity) = entity.as_any().downcast_ref::<CommandBlockEntity>() else {
            return;
        };
        if !args.item_stack.is_some_and(|stack| {
            stack
                .get_data_component::<pumpkin_data::data_component_impl::BlockEntityDataImpl>()
                .is_some()
        }) {
            command_entity.track_output.store(
                args.world
                    .level_info
                    .load()
                    .game_rules
                    .send_command_feedback,
                Ordering::Relaxed,
            );
            command_entity
                .auto
                .store(args.block == &Block::CHAIN_COMMAND_BLOCK, Ordering::Relaxed);
        }
        Self::update(
            args.world,
            args.block,
            command_entity,
            args.position,
            block_receives_redstone_power(args.world, args.position),
        );
    }

    fn get_comparator_output(&self, args: crate::block::GetComparatorOutputArgs<'_>) -> Option<u8> {
        {
            let entity = args.world.get_block_entity(args.position);

            entity.map_or_else(
                || {
                    warn!("Command block is missing its corresponding block entity");
                    None
                },
                |entity| {
                    let command_block_entity: Option<&CommandBlockEntity> =
                        entity.as_any().downcast_ref();
                    command_block_entity
                        .map(|e| e.success_count.load(Ordering::Acquire).min(255) as u8)
                },
            )
        }
    }

    fn rotate(
        &self,
        block: &Block,
        state_id: BlockStateId,
        rotation: Rotation,
    ) -> &'static BlockState {
        let mut props = CommandBlockLikeProperties::from_state_id(state_id);
        props.facing = rotation
            .rotate(props.facing.to_block_direction())
            .to_facing();
        BlockState::from_id(props.to_state_id(block))
    }
}
