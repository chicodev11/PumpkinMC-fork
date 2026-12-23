use crate::block::{
    BlockBehaviour, GetStateForNeighborUpdateArgs, OnPlaceArgs, PathComputationType,
    is_exception_for_connection,
};
use crate::world::World;
use pumpkin_data::block_properties::EastWall;
use pumpkin_data::block_properties::HorizontalFacing;
use pumpkin_data::block_properties::NorthWall;
use pumpkin_data::block_properties::SouthWall;
use pumpkin_data::block_properties::WestWall;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, BlockDirection, BlockState, BlockStateId, tag};
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;

type FenceGateProperties = pumpkin_data::block_properties::OakFenceGateLikeProperties;
type WallProperties = pumpkin_data::block_properties::SnowBrickWallLikeProperties;

#[pumpkin_block_from_tag("minecraft:walls")]
pub struct WallBlock;

impl BlockBehaviour for WallBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut wall_props = WallProperties::default(args.block);
        wall_props.waterlogged = args.replacing.water_source();

        compute_wall_state(wall_props, args.world, args.block, args.position)
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let wall_props = WallProperties::from_state_id(args.state_id);
        if wall_props.waterlogged {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }
        let side = match args.direction {
            BlockDirection::Down => return args.state_id,
            BlockDirection::Up => None,
            side => side.to_horizontal_facing(),
        };
        // The other sides keep what they were connected to.
        update_wall_state(
            wall_props,
            args.world,
            args.block,
            args.position,
            |direction| side == Some(direction),
        )
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }
}

pub fn compute_wall_state(
    wall_props: WallProperties,
    world: &World,
    block: &Block,
    block_pos: &BlockPos,
) -> BlockStateId {
    update_wall_state(wall_props, world, block, block_pos, |_| true)
}

/// Vanilla `WallBlock.updateShape`; only the sides `reconnects` names look at their neighbour.
fn update_wall_state(
    mut wall_props: WallProperties,
    world: &World,
    block: &Block,
    block_pos: &BlockPos,
    reconnects: impl Fn(HorizontalFacing) -> bool,
) -> BlockStateId {
    let above_pos = block_pos.up();
    let (block_above, block_above_state) = world.get_block_and_state(&above_pos);
    let above = shape_above(block_above, block_above_state, &above_pos);

    for direction in HorizontalFacing::all() {
        let connected = if reconnects(direction) {
            let other_block_pos = block_pos.offset(direction.to_offset());
            let (other_block, other_block_state) = world.get_block_and_state(&other_block_pos);

            let sturdy = world.is_face_sturdy(
                &other_block_pos,
                BlockDirection::from_cardinal_direction(direction.opposite()),
            );
            is_connected(block, direction, other_block, other_block_state, sturdy)
        } else {
            match direction {
                HorizontalFacing::North => wall_props.north != NorthWall::None,
                HorizontalFacing::South => wall_props.south != SouthWall::None,
                HorizontalFacing::East => wall_props.east != EastWall::None,
                HorizontalFacing::West => wall_props.west != WestWall::None,
            }
        };
        let shape = if connected {
            let raise = is_covered(&above, wall_test_area(direction));
            if raise {
                WallShape::Tall
            } else {
                WallShape::Low
            }
        } else {
            WallShape::None
        };

        match direction {
            HorizontalFacing::North => wall_props.north = shape.into(),
            HorizontalFacing::South => wall_props.south = shape.into(),
            HorizontalFacing::East => wall_props.east = shape.into(),
            HorizontalFacing::West => wall_props.west = shape.into(),
        }
    }

    wall_props.up = should_raise_post(wall_props, block_above, block_above_state, &above);
    wall_props.to_state_id(block)
}

/// Vanilla `shouldRaisePost`.
fn should_raise_post(
    wall_props: WallProperties,
    block_above: &Block,
    block_above_state: &BlockState,
    above: &[Area],
) -> bool {
    if block_above.has_tag(&tag::Block::MINECRAFT_WALLS)
        && WallProperties::from_state_id(block_above_state.id).up
    {
        return true;
    }
    let north = wall_props.north != NorthWall::None;
    let south = wall_props.south != SouthWall::None;
    let east = wall_props.east != EastWall::None;
    let west = wall_props.west != WestWall::None;
    if (!north && !south && !west && !east) || north != south || west != east {
        return true;
    }
    let has_high_wall = (wall_props.north == NorthWall::Tall
        && wall_props.south == SouthWall::Tall)
        || (wall_props.east == EastWall::Tall && wall_props.west == WestWall::Tall);
    !has_high_wall
        && (block_above.has_tag(&tag::Block::MINECRAFT_WALL_POST_OVERRIDE)
            || is_covered(above, POST_TEST_AREA))
}

/// A horizontal rectangle: the lowest x and z, then the highest.
type Area = [f64; 4];

/// Vanilla `TEST_SHAPE_POST`.
const POST_TEST_AREA: Area = [7.0 / 16.0, 7.0 / 16.0, 9.0 / 16.0, 9.0 / 16.0];

/// Vanilla `TEST_SHAPES_WALL`.
const fn wall_test_area(direction: HorizontalFacing) -> Area {
    const NEAR: f64 = 7.0 / 16.0;
    const FAR: f64 = 9.0 / 16.0;
    match direction {
        HorizontalFacing::North => [NEAR, 0.0, FAR, FAR],
        HorizontalFacing::South => [NEAR, NEAR, FAR, 1.0],
        HorizontalFacing::West => [0.0, NEAR, FAR, FAR],
        HorizontalFacing::East => [NEAR, NEAR, 1.0, FAR],
    }
}

/// Bottom face of the block above, which raises the parts of the wall it covers: its collision
/// shape, or its outline for `#wall_side_shape_override`.
fn shape_above(block: &Block, state: &BlockState, pos: &BlockPos) -> Vec<Area> {
    const FACE: f64 = 1.0E-7;
    let face = |shape: BoundingBox| {
        (shape.min.y < FACE && shape.max.y > FACE).then_some([
            shape.min.x,
            shape.min.z,
            shape.max.x,
            shape.max.z,
        ])
    };
    if block.has_tag(&tag::Block::MINECRAFT_WALL_SIDE_SHAPE_OVERRIDE) {
        state
            .get_block_outline_shapes_at(pos)
            .filter_map(face)
            .collect()
    } else {
        state
            .get_block_collision_shapes_at(pos)
            .filter_map(face)
            .collect()
    }
}

/// Vanilla `isCovered`: the boxes together leave nothing of the test area open.
fn is_covered(above: &[Area], test: Area) -> bool {
    const EPSILON: f64 = 1.0E-7;
    let cuts = |low: usize, high: usize| {
        let mut cuts: Vec<f64> = above
            .iter()
            .flat_map(|area| [area[low], area[high]])
            .filter(|cut| *cut > test[low] && *cut < test[high])
            .chain([test[low], test[high]])
            .collect();
        cuts.sort_by(f64::total_cmp);
        cuts
    };
    let (xs, zs) = (cuts(0, 2), cuts(1, 3));
    xs.windows(2).all(|x| {
        zs.windows(2).all(|z| {
            x[1] - x[0] < EPSILON
                || z[1] - z[0] < EPSILON
                || above.iter().any(|area| {
                    let (mid_x, mid_z) = (x[0].midpoint(x[1]), z[0].midpoint(z[1]));
                    area[0] < mid_x && mid_x < area[2] && area[1] < mid_z && mid_z < area[3]
                })
        })
    })
}

fn is_connected(
    block: &Block,
    direction: HorizontalFacing,
    other_block: &Block,
    other_block_state: &BlockState,
    sturdy: bool,
) -> bool {
    let not_exception = !is_exception_for_connection(other_block);
    let mut connected = other_block == block
        || (not_exception && sturdy)
        || other_block.has_tag(&tag::Block::MINECRAFT_WALLS)
        || other_block.has_tag(&tag::Block::MINECRAFT_BARS)
        || other_block.has_tag(&tag::Block::C_GLASS_PANES);

    // fence gates do not pass is_side_solid check
    if !connected && other_block.has_tag(&tag::Block::MINECRAFT_FENCE_GATES) {
        let fence_props = FenceGateProperties::from_state_id(other_block_state.id);
        if fence_props.facing == direction.rotate_clockwise()
            || fence_props.facing == direction.rotate_counter_clockwise()
        {
            connected = true;
        }
    }
    connected
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WallShape {
    None,
    Low,
    Tall,
}

impl From<WallShape> for NorthWall {
    fn from(value: WallShape) -> Self {
        match value {
            WallShape::None => Self::None,
            WallShape::Low => Self::Low,
            WallShape::Tall => Self::Tall,
        }
    }
}

impl From<WallShape> for SouthWall {
    fn from(value: WallShape) -> Self {
        match value {
            WallShape::None => Self::None,
            WallShape::Low => Self::Low,
            WallShape::Tall => Self::Tall,
        }
    }
}

impl From<WallShape> for EastWall {
    fn from(value: WallShape) -> Self {
        match value {
            WallShape::None => Self::None,
            WallShape::Low => Self::Low,
            WallShape::Tall => Self::Tall,
        }
    }
}

impl From<WallShape> for WestWall {
    fn from(value: WallShape) -> Self {
        match value {
            WallShape::None => Self::None,
            WallShape::Low => Self::Low,
            WallShape::Tall => Self::Tall,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fully_covered_side_is_tall() {
        let north = wall_test_area(HorizontalFacing::North);
        assert!(is_covered(&[[0.0, 0.0, 1.0, 1.0]], north));
        assert!(is_covered(
            &[[0.0, 0.0, 1.0, 0.5], [0.0, 0.5, 1.0, 1.0]],
            north
        ));
        assert!(!is_covered(&[[0.0, 0.0, 1.0, 0.5]], north));
        assert!(!is_covered(&[], POST_TEST_AREA));
        // The bottom of a honey block's collision shape is one pixel narrower than its outline.
        let inset = [1.0 / 16.0, 1.0 / 16.0, 15.0 / 16.0, 15.0 / 16.0];
        assert!(!is_covered(&[inset], north));
        assert!(is_covered(&[inset], POST_TEST_AREA));
    }
}
