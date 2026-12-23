use crate::block::blocks::block_set_type::BlockSetType;
use crate::block::blocks::redstone::block_receives_redstone_power;
use crate::block::registry::BlockActionResult;
use crate::block::{
    BlockBehaviour, GetStateForNeighborUpdateArgs, NormalUseArgs, OnNeighborUpdateArgs,
    OnPlaceArgs, PathComputationType,
};
use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::world::World;
use pumpkin_data::BlockDirection;
use pumpkin_data::block_properties::Half;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::{Block, BlockState, BlockStateId};
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;
use std::sync::Arc;

type TrapDoorProperties = pumpkin_data::block_properties::OakTrapdoorLikeProperties;

/// Vanilla `TrapDoorBlock.toggle`; `player` does not hear the sound their client predicted.
fn toggle_trapdoor(player: Option<&Player>, world: &Arc<World>, block_pos: &BlockPos) {
    let (block, block_state) = world.get_block_and_state_id(block_pos);
    let mut trapdoor_props = TrapDoorProperties::from_state_id(block_state);
    trapdoor_props.open = !trapdoor_props.open;
    world.set_block_state(
        block_pos,
        trapdoor_props.to_state_id(block),
        BlockFlags::NOTIFY_LISTENERS,
    );
    if trapdoor_props.waterlogged {
        schedule_water_tick(world, block_pos);
    }
    play_sound(player, world, block, block_pos, trapdoor_props.open);
}

/// Vanilla `TrapDoorBlock.playSound`.
fn play_sound(
    player: Option<&Player>,
    world: &World,
    block: &Block,
    block_pos: &BlockPos,
    open: bool,
) {
    world.play_open_close_sound(
        player,
        BlockSetType::of(block).trapdoor_sound(open),
        *block_pos,
    );
    world.emit_open_close_event(
        player.map(|player| player as &dyn crate::entity::EntityBase),
        open,
        block_pos,
    );
}

fn schedule_water_tick(world: &World, block_pos: &BlockPos) {
    world.schedule_fluid_tick(
        &Fluid::WATER,
        *block_pos,
        Fluid::WATER.flow.tick_delay,
        TickPriority::Normal,
    );
}

#[pumpkin_block_from_tag("minecraft:trapdoors")]
pub struct TrapDoorBlock;

impl BlockBehaviour for TrapDoorBlock {
    /// Vanilla `TrapDoorBlock.onExplosionHit` and `toggle` without a player: a wind charge
    /// flips a trapdoor that opens by hand and is not powered.
    fn explode(&self, args: crate::block::ExplodeArgs<'_>) {
        let (block, state) = args.world.get_block_and_state_id(args.position);
        if block != args.block || !BlockSetType::of(block).can_open_by_hand() {
            return;
        }
        if !TrapDoorProperties::from_state_id(state).powered {
            toggle_trapdoor(None, args.world, args.position);
        }
    }

    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        {
            if !BlockSetType::of(args.block).can_open_by_hand() {
                return BlockActionResult::Pass;
            }

            toggle_trapdoor(Some(args.player), args.world, args.position);

            BlockActionResult::Success
        }
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut trapdoor_props = TrapDoorProperties::default(args.block);
        trapdoor_props.waterlogged = args.replacing.water_source();

        let powered = block_receives_redstone_power(args.world, args.position);

        // Vanilla TrapDoorBlock.getStateForPlacement. `args.direction` is the clicked face reversed.
        let clicked_face = args.direction.opposite();
        let replacing_clicked = args.replacing_clicked();
        if !replacing_clicked && let Some(facing) = clicked_face.to_horizontal_facing() {
            trapdoor_props.facing = facing;
            trapdoor_props.half = if args.use_item_on.cursor_pos.y > 0.5 {
                Half::Top
            } else {
                Half::Bottom
            };
        } else {
            trapdoor_props.facing = args.player.get_entity().get_horizontal_facing().opposite();
            trapdoor_props.half = if clicked_face == BlockDirection::Up {
                Half::Bottom
            } else {
                Half::Top
            };
        }

        trapdoor_props.powered = powered;
        trapdoor_props.open = powered;

        trapdoor_props.to_state_id(args.block)
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let trapdoor_props = TrapDoorProperties::from_state_id(args.state_id);
        if trapdoor_props.waterlogged {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }
        args.state_id
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        let block_state = args.world.get_block_state(args.position);
        let mut trapdoor_props = TrapDoorProperties::from_state_id(block_state.id);
        let powered = block_receives_redstone_power(args.world, args.position);
        if powered == trapdoor_props.powered {
            return;
        }
        if powered != trapdoor_props.open {
            trapdoor_props.open = powered;
            play_sound(None, args.world, args.block, args.position, powered);
        }
        trapdoor_props.powered = powered;
        args.world.set_block_state(
            args.position,
            trapdoor_props.to_state_id(args.block),
            BlockFlags::NOTIFY_LISTENERS,
        );
        if trapdoor_props.waterlogged {
            schedule_water_tick(args.world, args.position);
        }
    }

    fn is_pathfindable(&self, state: &BlockState, computation_type: PathComputationType) -> bool {
        let props = TrapDoorProperties::from_state_id(state.id);
        match computation_type {
            PathComputationType::Land | PathComputationType::Air => props.open,
            PathComputationType::Water => props.waterlogged,
        }
    }
}
