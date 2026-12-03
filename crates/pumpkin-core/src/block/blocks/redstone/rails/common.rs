use std::sync::Arc;

use pumpkin_data::{
    Block, BlockDirection, BlockStateId,
    block_properties::{HorizontalFacing, RailShape},
};
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockAccessor;

use crate::world::World;

use super::super::block_receives_redstone_power;
use super::{RailProperties, RailState};

pub(super) fn rail_placement_is_valid(world: &World, block: &Block, pos: &BlockPos) -> bool {
    if !can_place_rail_at(world, pos) {
        return false;
    }

    let state_id = world.get_block_state_id(pos);
    let rail_props = RailProperties::new(state_id, block);
    let rail_leaning_direction = match rail_props.shape() {
        RailShape::AscendingNorth => Some(HorizontalFacing::North),
        RailShape::AscendingSouth => Some(HorizontalFacing::South),
        RailShape::AscendingEast => Some(HorizontalFacing::East),
        RailShape::AscendingWest => Some(HorizontalFacing::West),
        _ => None,
    };

    if let Some(direction) = rail_leaning_direction
        && !can_place_rail_at(world, &pos.offset(direction.to_offset()).up())
    {
        return false;
    }

    true
}

pub(super) fn can_place_rail_at(world: &dyn BlockAccessor, pos: &BlockPos) -> bool {
    world.is_face_sturdy(&pos.down(), BlockDirection::Up)
}

/// Vanilla `BaseRailBlock.getStateForPlacement`: a flat shape along the player's facing.
pub(super) fn placement_state(
    block: &Block,
    player_facing: HorizontalFacing,
    waterlogged: bool,
) -> BlockStateId {
    let mut props = RailProperties::default(block);
    props.set_waterlogged(waterlogged);
    props.set_shape(match player_facing {
        HorizontalFacing::East | HorizontalFacing::West => RailShape::EastWest,
        HorizontalFacing::North | HorizontalFacing::South => RailShape::NorthSouth,
    });
    props.to_state_id(block)
}

/// Vanilla `BaseRailBlock.onPlace` runs only when the block was not already this rail.
pub(super) fn is_new_rail(block: &Block, old_state_id: BlockStateId) -> bool {
    Block::from_state_id(old_state_id) != block
}

/// Vanilla `BaseRailBlock.updateDir`: `RailState.place` with the rail's current shape as
/// the default.
pub(super) fn update_dir(
    world: &Arc<World>,
    pos: &BlockPos,
    state_id: BlockStateId,
    first: bool,
) -> BlockStateId {
    let shape = RailProperties::new(state_id, Block::from_state_id(state_id)).shape();
    RailState::new(*pos, state_id)
        .place(
            world,
            block_receives_redstone_power(world, pos),
            first,
            shape,
        )
        .state_id()
}

/// Vanilla `BlockState.isSignalSource` for a neighbour's default state.
pub(super) fn is_signal_source(world: &World, block: &Block) -> bool {
    let state = block.default_state;
    BlockDirection::all().into_iter().any(|direction| {
        world
            .block_registry
            .emits_redstone_power(block, state, direction)
    })
}
