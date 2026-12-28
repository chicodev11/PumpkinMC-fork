use crate::block::{
    BlockBehaviour, GetStateForNeighborUpdateArgs, OnPlaceArgs, PathComputationType,
    is_exception_for_connection,
};
use crate::world::World;
use pumpkin_data::block_properties::HorizontalFacing;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, BlockDirection, BlockState, BlockStateId, HorizontalFacingExt, tag};
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;

type GlassPaneProperties = pumpkin_data::block_properties::OakFenceLikeProperties;

#[pumpkin_block_from_tag("c:glass_panes")]
pub struct GlassPaneBlock;

impl BlockBehaviour for GlassPaneBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut pane_props = GlassPaneProperties::default(args.block);
        pane_props.waterlogged = args.replacing.water_source();

        compute_pane_state(pane_props, args.world, args.block, args.position)
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let mut pane_props = GlassPaneProperties::from_state_id(args.state_id);
        if pane_props.waterlogged {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }
        // Vanilla `IronBarsBlock.updateShape`: only the side towards the changed neighbour.
        let Some(direction) = args.direction.to_horizontal_facing() else {
            return args.state_id;
        };
        set_side(
            &mut pane_props,
            args.world,
            args.block,
            args.position,
            direction,
        );
        pane_props.to_state_id(args.block)
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }
}

pub fn compute_pane_state(
    mut pane_props: GlassPaneProperties,
    world: &World,
    block: &Block,
    block_pos: &BlockPos,
) -> BlockStateId {
    for direction in BlockDirection::horizontal() {
        set_side(&mut pane_props, world, block, block_pos, direction);
    }

    pane_props.to_state_id(block)
}

/// Vanilla `IronBarsBlock.attachsTo` for one side.
fn set_side(
    pane_props: &mut GlassPaneProperties,
    world: &World,
    block: &Block,
    block_pos: &BlockPos,
    direction: HorizontalFacing,
) {
    let other_block_pos = block_pos.offset(direction.to_offset());
    let other_block = world.get_block(&other_block_pos);

    let connected = other_block == block
        || (!is_exception_for_connection(other_block)
            && world.is_face_sturdy(&other_block_pos, direction.opposite().to_block_direction()))
        || other_block.has_tag(&tag::Block::C_GLASS_PANES)
        || other_block.has_tag(&tag::Block::MINECRAFT_BARS)
        || other_block.has_tag(&tag::Block::MINECRAFT_WALLS);

    match direction {
        HorizontalFacing::North => pane_props.north = connected,
        HorizontalFacing::South => pane_props.south = connected,
        HorizontalFacing::West => pane_props.west = connected,
        HorizontalFacing::East => pane_props.east = connected,
    }
}
