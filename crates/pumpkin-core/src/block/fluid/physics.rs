use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, BlockDirection, BlockState, BlockStateId, tag};
use pumpkin_util::math::boundingbox::BoundingBox;

/// Vanilla `LiquidBlockContainer`: every `SimpleWaterloggedBlock` plus kelp and seagrass.
#[must_use]
pub fn is_liquid_container(block: &Block) -> bool {
    block.is_waterloggable()
        // A custom block that always holds water, like seagrass.
        || (block.default_state.id.is_custom() && block.default_state.is_waterlogged())
        || block.id == Block::KELP.id
        || block.id == Block::KELP_PLANT.id
        || block.id == Block::SEAGRASS.id
        || block.id == Block::TALL_SEAGRASS.id
}

/// Vanilla `FlowingFluid.canHoldAnyFluid`: a liquid container or `#washed_away_by_fluids`.
#[must_use]
pub fn can_hold_any_fluid(state_id: BlockStateId) -> bool {
    let block = Block::from_state_id(state_id);
    is_liquid_container(block) || block.has_tag(&tag::Block::MINECRAFT_WASHED_AWAY_BY_FLUIDS)
}

/// Vanilla `FlowingFluid.canHoldSpecificFluid` (`LiquidBlockContainer.canPlaceLiquid` with no
/// entity).
///
/// Waterloggable blocks take only source water (a double slab or a barrier none), kelp and
/// seagrass nothing, every other block anything. `source_water` is `fluid == Fluids.WATER`.
#[must_use]
pub fn can_hold_specific_fluid(state_id: BlockStateId, source_water: bool) -> bool {
    let block = Block::from_state_id(state_id);
    if !is_liquid_container(block) {
        return true;
    }
    if !block.is_waterloggable() || block.id == Block::BARRIER.id || is_double_slab(state_id) {
        return false;
    }
    source_water
}

/// `SlabBlock`: a double slab cannot hold or take a liquid.
#[must_use]
pub fn is_double_slab(state_id: BlockStateId) -> bool {
    use pumpkin_data::block_properties::{SlabType, WhiteWoolSlabLikeProperties};
    if state_id.is_custom() {
        // Custom slabs follow the vanilla property.
        return Block::from_state_id(state_id).has_tag(&tag::Block::MINECRAFT_SLABS)
            && pumpkin_data::custom_block::state_properties(state_id)
                .contains(&("type", "double"));
    }
    Block::from_state_id(state_id).has_tag(&tag::Block::MINECRAFT_SLABS)
        && WhiteWoolSlabLikeProperties::from_state_id(state_id).r#type == SlabType::Double
}

const EPSILON: f64 = 1.0e-7;

fn is_full_block(shape: &BoundingBox) -> bool {
    shape.min.x <= EPSILON
        && shape.min.y <= EPSILON
        && shape.min.z <= EPSILON
        && shape.max.x >= 1.0 - EPSILON
        && shape.max.y >= 1.0 - EPSILON
        && shape.max.z >= 1.0 - EPSILON
}

/// Vanilla `FlowingFluid.canPassThroughWall`: fluid cannot move between two blocks when either
/// collision shape is a full block, or when their touching faces together cover the whole face.
#[must_use]
pub fn can_pass_through_wall(
    direction: BlockDirection,
    from: &BlockState,
    to: &BlockState,
) -> bool {
    if to.get_block_collision_shapes().any(|s| is_full_block(&s))
        || from.get_block_collision_shapes().any(|s| is_full_block(&s))
    {
        return false;
    }
    if to.collision_shapes.is_empty() && from.collision_shapes.is_empty() {
        return true;
    }
    !merged_face_occludes(from, to, direction)
}

/// `Shapes.mergedFaceOccludes`: `from`'s face towards `direction` plus `to`'s opposite face
/// cover the whole square (sampled on the 1/16 grid).
fn merged_face_occludes(from: &BlockState, to: &BlockState, direction: BlockDirection) -> bool {
    let touches = |shape: &BoundingBox, dir: BlockDirection| match dir {
        BlockDirection::Down => shape.min.y <= EPSILON,
        BlockDirection::Up => shape.max.y >= 1.0 - EPSILON,
        BlockDirection::North => shape.min.z <= EPSILON,
        BlockDirection::South => shape.max.z >= 1.0 - EPSILON,
        BlockDirection::West => shape.min.x <= EPSILON,
        BlockDirection::East => shape.max.x >= 1.0 - EPSILON,
    };
    let covers = |shape: &BoundingBox, u: f64, v: f64| match direction {
        BlockDirection::Down | BlockDirection::Up => {
            shape.min.x <= u && u <= shape.max.x && shape.min.z <= v && v <= shape.max.z
        }
        BlockDirection::North | BlockDirection::South => {
            shape.min.x <= u && u <= shape.max.x && shape.min.y <= v && v <= shape.max.y
        }
        BlockDirection::West | BlockDirection::East => {
            shape.min.z <= u && u <= shape.max.z && shape.min.y <= v && v <= shape.max.y
        }
    };
    let faces: Vec<BoundingBox> = from
        .get_block_collision_shapes()
        .filter(|s| touches(s, direction))
        .chain(
            to.get_block_collision_shapes()
                .filter(|s| touches(s, direction.opposite())),
        )
        .collect();
    if faces.is_empty() {
        return false;
    }
    (0..16).all(|i| {
        (0..16).all(|j| {
            let (u, v) = ((f64::from(i) + 0.5) / 16.0, (f64::from(j) + 0.5) / 16.0);
            faces.iter().any(|s| covers(s, u, v))
        })
    })
}
