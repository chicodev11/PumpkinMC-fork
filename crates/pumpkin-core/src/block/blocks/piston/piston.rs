use std::sync::Arc;

use crate::block::entities::piston::PistonBlockEntity;
use crate::entity::EntityBase;
use pumpkin_data::BlockId;
use pumpkin_data::{
    Block, BlockDirection, BlockState, BlockStateId, FacingExt,
    block_properties::{MovingPistonLikeProperties, PistonHeadLikeProperties, PistonType},
    block_state::PistonBehavior,
    fluid::Fluid,
    sound::{Sound, SoundCategory},
};
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;

use crate::{
    block::{
        BlockBehaviour, BlockMetadata, OnNeighborUpdateArgs, OnPlaceArgs, OnSyncedBlockEventArgs,
        PathComputationType, PlacedArgs, blocks::redstone::is_emitting_redstone_power,
    },
    world::World,
};

use super::PistonHandler;

pub(crate) type PistonProps = pumpkin_data::block_properties::StickyPistonLikeProperties;

pub struct PistonBlock;

impl BlockMetadata for PistonBlock {
    fn ids() -> Box<[BlockId]> {
        [Block::PISTON.id, Block::STICKY_PISTON.id].into()
    }
}

impl PistonBlock {
    /// Vanilla `PistonBaseBlock.isPushable`.
    #[must_use]
    pub fn is_movable(
        world: &World,
        pos: &BlockPos,
        block: &Block,
        state: &BlockState,
        dir: BlockDirection,
        can_break: bool,
        piston_dir: BlockDirection,
    ) -> bool {
        if !world.is_in_height_limit(pos.0.y)
            || !world
                .worldborder
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_within_bounds(f64::from(pos.0.x), f64::from(pos.0.z), 0.0)
        {
            return false;
        }
        if state.is_air() {
            return true;
        }
        if (dir == BlockDirection::Down && pos.0.y == world.get_bottom_y())
            || (dir == BlockDirection::Up && pos.0.y == world.get_top_y())
        {
            return false;
        }
        // 26.3 gives these `PushReaction.BLOCK` in their properties; Pumpkin's generated
        // push reaction does not carry it for every one of them.
        if block == &Block::OBSIDIAN
            || block == &Block::CRYING_OBSIDIAN
            || block == &Block::RESPAWN_ANCHOR
            || block == &Block::REINFORCED_DEEPSLATE
        {
            return false;
        }
        if block == &Block::PISTON || block == &Block::STICKY_PISTON {
            let props = PistonProps::from_state_id(state.id);
            // Extended pistons are immovable. Non-extended pistons are movable
            return !props.extended;
        }
        #[expect(clippy::float_cmp)]
        if state.hardness == -1.0 {
            return false;
        }
        match state.piston_behavior {
            pumpkin_data::block_state::PistonBehavior::Destroy => return can_break,
            pumpkin_data::block_state::PistonBehavior::Block => return false,
            pumpkin_data::block_state::PistonBehavior::PushOnly => return dir == piston_dir,
            _ => {}
        }
        // Vanilla `isPushable`: `!state.hasBlockEntity()`. Block entity type names are not block
        // names (`oak_sign` has a `sign`), so this reads the state's own type.
        state.block_entity_type == u16::MAX
    }
}

impl BlockBehaviour for PistonBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut props = PistonProps::default(args.block);
        props.extended = false;
        props.facing = args.player.get_entity().get_facing().opposite();
        props.to_state_id(args.block)
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        if Block::from_state_id(args.old_state_id) != args.block
            && args.world.get_block_entity(args.position).is_none()
        {
            try_move(args.world, args.block, args.position);
        }
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        try_move(args.world, args.block, args.position);
    }

    fn on_synced_block_event(&self, args: OnSyncedBlockEventArgs<'_>) -> bool {
        let block_id = args.block.id;
        let block = Block::from_id(block_id);
        Self::handle_synced_block_event(block, args.world, args.position, args.r#type, args.data)
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }
}

impl PistonBlock {
    #[expect(clippy::too_many_lines)]
    fn handle_synced_block_event(
        block: &Block,
        world: &Arc<World>,
        pos: &BlockPos,
        r#type: u8,
        data: u8,
    ) -> bool {
        let state = world.get_block_state(pos);
        let mut props = PistonProps::from_state_id(state.id);
        let dir = props.facing.to_block_direction();

        // I don't think this is optimal ?
        let sticky = block == &Block::STICKY_PISTON;

        let should_extend = should_extend(world, pos, dir);
        if should_extend && (r#type == 1 || r#type == 2) {
            props.extended = true;
            world.set_block_state(pos, props.to_state_id(block), BlockFlags::NOTIFY_LISTENERS);
            return false;
        }

        // This may prevents when something happens in the one tick before this function got called
        if !should_extend && r#type == 0 {
            return false;
        }

        // Extend Piston
        if r#type == 0 {
            if let Some(server) = world.server.upgrade()
                && let Some(event_world) = world.arc_self()
            {
                let mut event =
                    crate::plugin::api::events::block::block_piston::BlockPistonExtendEvent::new(
                        event_world,
                        *pos,
                        format!("{dir:?}"),
                    );
                server.plugin_manager.fire_blocking(&server, &mut event);
                if event.cancelled {
                    return false;
                }
            }

            if !move_piston(world, dir, pos, true, sticky) {
                return false;
            }
            props.extended = true;
            world.set_block_state(
                pos,
                props.to_state_id(block),
                BlockFlags::NOTIFY_ALL | BlockFlags::MOVED,
            );
            // Play piston extend sound
            let pitch = rand::rng().random_range(0.6f32..0.85);
            world.play_sound_fine(
                Sound::BlockPistonExtend,
                SoundCategory::Blocks,
                &pos.to_centered_f64(),
                0.5,
                pitch,
            );
            world.emit_game_event(
                pumpkin_data::game_event::GameEvent::BlockActivate.name(),
                pos.to_centered_f64(),
            );
            return true;
        }
        // Reduce Piston

        if let Some(server) = world.server.upgrade()
            && let Some(event_world) = world.arc_self()
        {
            let mut event =
                crate::plugin::api::events::block::block_piston::BlockPistonRetractEvent::new(
                    event_world,
                    *pos,
                    format!("{dir:?}"),
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return false;
            }
        }

        let extended_pos = pos.offset(dir.to_offset());

        if let Some(block_entity) = world.get_block_entity(&extended_pos)
            && let Some(piston) = block_entity.as_any().downcast_ref::<PistonBlockEntity>()
        {
            piston.finish(world);
        }

        let mut props = MovingPistonLikeProperties::default(&Block::MOVING_PISTON);
        props.facing = dir.to_facing();
        props.r#type = if sticky {
            PistonType::Sticky
        } else {
            PistonType::Normal
        };

        // Vanilla flags 276: nobody is told yet, the updates follow below.
        world.set_block_state(
            pos,
            props.to_state_id(&Block::MOVING_PISTON),
            BlockFlags::UPDATE_KNOWN_SHAPE | BlockFlags::SKIP_BLOCK_ENTITY_REPLACED_CALLBACK,
        );

        let mut props = PistonProps::default(block);
        props.facing = BlockDirection::by_index((data & 7) as usize)
            .unwrap_or(BlockDirection::North)
            .to_facing();

        world.add_block_entity(Arc::new(PistonBlockEntity {
            position: *pos,
            facing: dir,
            pushed_block_state: BlockState::from_id(props.to_state_id(block)),
            current_progress: 0.0.into(),
            last_progress: 0.0.into(),
            extending: false,
            source: true,
            last_ticked: std::sync::atomic::AtomicI64::new(0),
        }));

        world.update_neighbors_at(pos, &Block::MOVING_PISTON, None);
        world
            .block_registry
            .update_neighbors(world, pos, BlockFlags::NOTIFY_LISTENERS);
        if sticky {
            let pull_pos = pos.offset_dir(dir.to_offset(), 2);
            let (block, _) = world.get_block_and_state(&pull_pos);
            // Vanilla `triggerEvent`: a block still being pushed out by another piston is
            // finished in place and nothing is pulled (`pistonPiece`), whatever its progress.
            let piston_piece = if block == &Block::MOVING_PISTON
                && let Some(entity) = world.get_block_entity(&pull_pos)
                && let Some(piston) = entity.as_any().downcast_ref::<PistonBlockEntity>()
                && piston.facing == dir
                && piston.extending
            {
                piston.finish(world);
                true
            } else {
                false
            };
            if !piston_piece {
                let (block, state) = world.get_block_and_state(&pull_pos);
                if r#type == 1
                    && !state.is_air()
                    && Self::is_movable(world, &pull_pos, block, state, dir.opposite(), false, dir)
                    && (state.piston_behavior == PistonBehavior::Normal
                        || block == &Block::PISTON
                        || block == &Block::STICKY_PISTON)
                {
                    move_piston(world, dir, pos, false, sticky);
                } else {
                    remove_block(world, &extended_pos);
                }
            }
        } else {
            remove_block(world, &extended_pos);
        }
        // Play piston contract sound
        let pitch = rand::rng().random_range(0.6f32..0.75);
        world.play_sound_fine(
            Sound::BlockPistonContract,
            SoundCategory::Blocks,
            &pos.to_centered_f64(),
            0.5,
            pitch,
        );
        world.emit_game_event(
            pumpkin_data::game_event::GameEvent::BlockDeactivate.name(),
            pos.to_centered_f64(),
        );
        true
    }
}

fn should_extend(world: &World, block_pos: &BlockPos, piston_dir: BlockDirection) -> bool {
    for dir in BlockDirection::all() {
        let neighbor_pos = block_pos.offset(dir.to_offset());
        let (block, state) = world.get_block_and_state(&neighbor_pos);
        // Pistons can't be powered from the same direction as they are facing
        if dir == piston_dir || !is_emitting_redstone_power(block, state, world, &neighbor_pos, dir)
        {
            continue;
        }
        return true;
    }
    for dir in BlockDirection::all() {
        let neighbor_pos = block_pos.up().offset(dir.to_offset());
        let (block, state) = world.get_block_and_state(&neighbor_pos);
        if dir == BlockDirection::Down
            || !is_emitting_redstone_power(block, state, world, &neighbor_pos, dir)
        {
            continue;
        }
        return true;
    }
    false
}

pub fn try_move(world: &Arc<World>, _block: &Block, block_pos: &BlockPos) {
    let state = world.get_block_state(block_pos);
    let props = PistonProps::from_state_id(state.id);
    let dir = props.facing.to_block_direction();
    let should_extent = should_extend(world, block_pos, dir);

    if should_extent && !props.extended {
        if PistonHandler::new(world, *block_pos, dir, true).calculate_push() {
            world.add_synced_block_event(*block_pos, 0, dir.to_index());
        }
    } else if !should_extent && props.extended {
        let new_pos = block_pos.offset_dir(dir.to_offset(), 2);
        let (new_block, new_state) = world.get_block_and_state_id(&new_pos);
        let mut r#type = 1;

        if new_block == &Block::MOVING_PISTON {
            let new_props = MovingPistonLikeProperties::from_state_id(new_state);
            if new_props.facing == props.facing
                && let Some(entity) = world.get_block_entity(&new_pos)
                && let Some(piston) = entity.as_any().downcast_ref::<PistonBlockEntity>()
            {
                // Vanilla `checkIfExtend`: a piston still extending this tick, or any piston
                // retracted while the level handles its tick (scheduled ticks, block events),
                // retracts instantly without pulling.
                // `getProgress(0.0F)` is the progress before the last tick (`progressO`).
                if piston.extending
                    && (piston.last_progress.load() < 0.5
                        || world.get_world_age()
                            == piston
                                .last_ticked
                                .load(std::sync::atomic::Ordering::Relaxed)
                        || world.is_handling_tick())
                {
                    // Piston reduced too quickly, if its a stick piston no blocks will be dragged
                    r#type = 2;
                }
            }
        }
        world.add_synced_block_event(*block_pos, r#type, dir.to_index());
    }
}

#[expect(clippy::too_many_lines)]
fn move_piston(
    world: &Arc<World>,
    dir: BlockDirection,
    block_pos: &BlockPos,
    extend: bool,
    sticky: bool,
) -> bool {
    let extended_pos = block_pos.offset(dir.to_offset());
    if !extend && world.get_block(&extended_pos) == &Block::PISTON_HEAD {
        // Vanilla flags 276: no shape updates.
        world.set_block_state(
            &extended_pos,
            Block::AIR.default_state.id,
            BlockFlags::UPDATE_KNOWN_SHAPE | BlockFlags::SKIP_BLOCK_ENTITY_REPLACED_CALLBACK,
        );
    }
    let mut handler = PistonHandler::new(world, *block_pos, dir, extend);
    if !handler.calculate_push() {
        return false;
    }

    // Vanilla `deleteAfterMove`
    let mut left_blocks: Vec<(BlockPos, &BlockState)> = Vec::new();
    let moved_blocks: Vec<BlockPos> = handler.moved_blocks;

    let mut moved_block_states: Vec<&BlockState> = Vec::new();

    for &block_pos in &moved_blocks {
        let block_state = world.get_block_state(&block_pos);
        moved_block_states.push(block_state);
        left_blocks.push((block_pos, block_state));
    }

    let broken_blocks: Vec<BlockPos> = handler.broken_blocks;
    let mut affected_block_states: Vec<&BlockState> =
        Vec::with_capacity(moved_blocks.len() + broken_blocks.len());
    let move_direction = if extend { dir } else { dir.opposite() };

    for &broken_block_pos in broken_blocks.iter().rev() {
        let block_state = world.get_block_state(&broken_block_pos);
        destroy_popped_block(world, &broken_block_pos, block_state);
        affected_block_states.push(block_state);
    }

    for (index, &moved_block_pos) in moved_blocks.iter().rev().enumerate() {
        let block_state = world.get_block_state(&moved_block_pos);
        let target_pos = moved_block_pos.offset(move_direction.to_offset());
        left_blocks.retain(|(pos, _)| *pos != target_pos);

        let mut props = MovingPistonLikeProperties::default(&Block::MOVING_PISTON);
        props.facing = dir.to_facing();
        let state = props.to_state_id(&Block::MOVING_PISTON);

        world.set_block_state(
            &target_pos,
            state,
            // Vanilla flags 324
            BlockFlags::MOVED | BlockFlags::SKIP_BLOCK_ENTITY_REPLACED_CALLBACK,
        );

        if let Some(moved_state) = moved_block_states.get(moved_blocks.len() - 1 - index) {
            world.add_block_entity(Arc::new(PistonBlockEntity {
                position: target_pos,
                facing: dir.to_facing().to_block_direction(),
                pushed_block_state: moved_state,
                current_progress: 0.0.into(),
                last_progress: 0.0.into(),
                extending: extend,
                source: false,
                last_ticked: std::sync::atomic::AtomicI64::new(0),
            }));
        }
        affected_block_states.push(block_state);
    }

    if extend {
        let pistion_type = if sticky {
            PistonType::Sticky
        } else {
            PistonType::Normal
        };
        let mut props = MovingPistonLikeProperties::default(&Block::MOVING_PISTON);
        props.facing = dir.to_facing();
        props.r#type = pistion_type;
        left_blocks.retain(|(pos, _)| *pos != extended_pos);
        world.set_block_state(
            &extended_pos,
            props.to_state_id(&Block::MOVING_PISTON),
            BlockFlags::MOVED | BlockFlags::SKIP_BLOCK_ENTITY_REPLACED_CALLBACK,
        );
        let mut props = PistonHeadLikeProperties::default(&Block::PISTON_HEAD);
        props.facing = dir.to_facing();
        props.r#type = pistion_type;
        world.add_block_entity(Arc::new(PistonBlockEntity {
            position: extended_pos,
            facing: dir.to_facing().to_block_direction(),
            pushed_block_state: BlockState::from_id(props.to_state_id(&Block::PISTON_HEAD)),
            current_progress: 0.0.into(),
            last_progress: 0.0.into(),
            extending: true,
            source: true,
            last_ticked: std::sync::atomic::AtomicI64::new(0),
        }));
    }

    // Stable, so positions of one bucket stay in insertion order.
    left_blocks.sort_by_key(|(pos, _)| java_hash_bucket(pos));
    let air_state = Block::AIR.default_state.id;
    for (pos, _) in &left_blocks {
        world.set_block_state(
            pos,
            air_state,
            // Vanilla flags 82
            BlockFlags::NOTIFY_LISTENERS
                | BlockFlags::FORCE_STATE
                | BlockFlags::MOVED
                | BlockFlags::UPDATE_KNOWN_SHAPE,
        );
    }

    for (pos, state) in &left_blocks {
        world.block_registry.prepare(
            world,
            pos,
            Block::from_state_id(state.id),
            state.id,
            BlockFlags::NOTIFY_LISTENERS,
        );
        world
            .block_registry
            .update_neighbors(world, pos, BlockFlags::NOTIFY_LISTENERS);
        world.block_registry.prepare(
            world,
            pos,
            &Block::AIR,
            air_state,
            BlockFlags::NOTIFY_LISTENERS,
        );
    }

    for (i, &broken_block_pos) in broken_blocks.iter().rev().enumerate() {
        if let Some(block_state) = affected_block_states.get(i) {
            world.block_registry.on_state_replaced(
                world,
                Block::from_state_id(block_state.id),
                &broken_block_pos,
                block_state.id, // ?
                false,
                BlockFlags::NOTIFY_ALL,
            );
            world.block_registry.prepare(
                world,
                &broken_block_pos,
                Block::from_state_id(block_state.id),
                block_state.id,
                BlockFlags::NOTIFY_LISTENERS,
            );
            world.update_neighbors_at(
                &broken_block_pos,
                Block::from_state_id(block_state.id),
                None,
            );
        }
    }
    for (i, &moved_block_pos) in moved_blocks.iter().rev().enumerate() {
        if let Some(old_state) = affected_block_states.get(broken_blocks.len() + i) {
            let old_block = Block::from_state_id(old_state.id);
            world.update_neighbors_at(&moved_block_pos, old_block, None);
        }
    }

    if extend {
        world.update_neighbors_at(&extended_pos, &Block::PISTON_HEAD, None);
    }

    true
}

/// The bucket of a `java.util.HashMap<BlockPos, _>` with 16 buckets, which holds the at most 12
/// moved blocks without a resize: vanilla clears and updates the left positions in that order.
const fn java_hash_bucket(pos: &BlockPos) -> i32 {
    let hash = pos
        .0
        .y
        .wrapping_add(pos.0.z.wrapping_mul(31))
        .wrapping_mul(31)
        .wrapping_add(pos.0.x);
    (hash ^ (hash.cast_unsigned() >> 16).cast_signed()) & 15
}

/// Vanilla `Level.removeBlock(pos, false)`: the block's fluid stays.
pub(super) fn remove_block(world: &Arc<World>, pos: &BlockPos) {
    let fluid_state = Fluid::fluid_state_of(world.get_block_state_id(pos)).1;
    world.set_block_state(pos, fluid_state.block_state_id, BlockFlags::NOTIFY_ALL);
}

/// Vanilla `moveBlocks` for a block the piston pops: `dropResources`, air with flags 18 (no
/// neighbour or shape updates until after the move) and a `BLOCK_DESTROY` game event. The server
/// sends no break particles (level event 2001): every client runs the block event itself and
/// shows them, so sending them would play the break twice. Air replaces a waterlogged block.
fn destroy_popped_block(world: &Arc<World>, pos: &BlockPos, state: &'static BlockState) {
    let block = Block::from_state_id(state.id);
    // Paper `BlockDestroyEvent`; a cancelled one only keeps the drops back, the piston still
    // needs the space.
    let drop = world
        .plugin_event(
            || crate::plugin::api::events::block::block_destroy::BlockDestroyEvent {
                block: *pos,
                will_drop: true,
                play_effect: false,
                cancelled: false,
            },
        )
        .is_none_or(|event| !event.cancelled && event.will_drop);
    if drop {
        let params = crate::world::loot::LootContextParameters {
            world: Some(world),
            block_state: Some(state),
            position: Some(pos.to_f64()),
            ..Default::default()
        };
        crate::block::drop_loot(world, block, pos, true, &params);
    }
    world.set_block_state(
        pos,
        Block::AIR.default_state.id,
        BlockFlags::NOTIFY_LISTENERS | BlockFlags::UPDATE_KNOWN_SHAPE,
    );
    world.emit_game_event(
        pumpkin_data::game_event::GameEvent::BlockDestroy.name(),
        pos.to_centered_f64(),
    );
}
