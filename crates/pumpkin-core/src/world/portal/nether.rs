use super::poi;
use pumpkin_data::{
    Block, BlockDirection, BlockState,
    block_properties::{HorizontalAxis, NetherPortalLikeProperties},
    tag,
    tag::Taggable,
};
use pumpkin_util::math::{
    boundingbox::{BoundingBox, EntityDimensions},
    position::BlockPos,
    vector2::Vector2,
    vector3::Vector3,
};
use pumpkin_world::{chunk::ChunkHeightmapType, world::BlockFlags};
use std::sync::Arc;

use crate::entity::EntityBase;
use crate::world::World;

const SEARCH_RADIUS_NETHER: i32 = 16;
const SEARCH_RADIUS_OVERWORLD: i32 = 128;

#[derive(Debug, Clone)]
pub struct PortalSearchResult {
    pub lower_corner: BlockPos,
    pub axis: HorizontalAxis,
    pub width: u32,
    pub height: u32,
}

impl PortalSearchResult {
    /// The largest rectangle of the same portal block around `pos`, whatever its frame looks
    /// like. `None` when there is no portal block.
    #[must_use]
    pub fn around(world: &World, pos: BlockPos) -> Option<Self> {
        let state_id = world.get_block_state_id(&pos);
        if Block::from_state_id(state_id) != &Block::NETHER_PORTAL {
            return None;
        }
        let axis = NetherPortalLikeProperties::from_state_id(state_id).axis;
        let (lower_corner, width, height) =
            largest_rectangle_around(pos, axis, &|pos: &BlockPos| {
                world.get_block_state_id(pos) == state_id
            });
        Some(Self {
            lower_corner,
            axis,
            width,
            height,
        })
    }

    #[must_use]
    pub fn get_teleport_position(&self) -> Vector3<f64> {
        let x = f64::from(self.lower_corner.0.x);
        let y = f64::from(self.lower_corner.0.y);
        let z = f64::from(self.lower_corner.0.z);

        match self.axis {
            HorizontalAxis::X => Vector3::new(x + f64::from(self.width) / 2.0, y, z + 0.5),
            HorizontalAxis::Z => Vector3::new(x + 0.5, y, z + f64::from(self.width) / 2.0),
        }
    }

    /// Calculates the yaw adjustment when teleporting between portals with different axes.
    /// Returns the new yaw value for the entity.
    #[must_use]
    pub fn calculate_teleport_yaw(
        &self,
        current_yaw: f32,
        source_axis: Option<HorizontalAxis>,
    ) -> f32 {
        let Some(src_axis) = source_axis else {
            return current_yaw;
        };

        // Vanilla `NetherPortalBlock.createDimensionTransition`: `outputRotation` is 90 both ways.
        if src_axis == self.axis {
            current_yaw
        } else {
            current_yaw + 90.0
        }
    }

    #[must_use]
    pub fn entity_pos_in_portal(
        &self,
        entity_pos: Vector3<f64>,
        dimensions: &EntityDimensions,
    ) -> Vector3<f64> {
        let portal_width = f64::from(self.width) - f64::from(dimensions.width);
        let portal_height = f64::from(self.height) - f64::from(dimensions.height);
        let lower = self.lower_corner.0;

        let axis_progress = if portal_width > 0.0 {
            let axis_coord = match self.axis {
                HorizontalAxis::X => entity_pos.x,
                HorizontalAxis::Z => entity_pos.z,
            };
            let lower_axis = match self.axis {
                HorizontalAxis::X => f64::from(lower.x),
                HorizontalAxis::Z => f64::from(lower.z),
            };
            let offset = axis_coord - (lower_axis + f64::from(dimensions.width) / 2.0);
            (offset / portal_width).clamp(0.0, 1.0)
        } else {
            0.5
        };

        let y_progress = if portal_height > 0.0 {
            let offset = entity_pos.y - f64::from(lower.y);
            (offset / portal_height).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let perp_offset = match self.axis {
            HorizontalAxis::X => entity_pos.z - (f64::from(lower.z) + 0.5),
            HorizontalAxis::Z => entity_pos.x - (f64::from(lower.x) + 0.5),
        };

        Vector3::new(axis_progress, y_progress, perp_offset)
    }

    #[must_use]
    pub fn calculate_exit_position(
        &self,
        relative_pos: Vector3<f64>,
        dimensions: &EntityDimensions,
    ) -> Vector3<f64> {
        let portal_width = f64::from(self.width) - f64::from(dimensions.width);
        let portal_height = f64::from(self.height) - f64::from(dimensions.height);
        let lower = self.lower_corner.0;

        let axis_offset = if portal_width > 0.0 {
            relative_pos.x * portal_width + f64::from(dimensions.width) / 2.0
        } else {
            f64::from(self.width) / 2.0
        };

        let y_offset = if portal_height > 0.0 {
            relative_pos.y * portal_height
        } else {
            0.0
        };

        match self.axis {
            HorizontalAxis::X => Vector3::new(
                f64::from(lower.x) + axis_offset,
                f64::from(lower.y) + y_offset,
                f64::from(lower.z) + 0.5 + relative_pos.z,
            ),
            HorizontalAxis::Z => Vector3::new(
                f64::from(lower.x) + 0.5 + relative_pos.z,
                f64::from(lower.y) + y_offset,
                f64::from(lower.z) + axis_offset,
            ),
        }
    }

    /// Vanilla `PortalShape.findCollisionFreePosition`: the free spot closest to `bottom_center`
    /// within the entity's width and one block up, else `bottom_center` itself.
    #[must_use]
    pub fn find_collision_free_position(
        world: &World,
        bottom_center: Vector3<f64>,
        entity: &dyn EntityBase,
        dimensions: &EntityDimensions,
    ) -> Vector3<f64> {
        if dimensions.width > 4.0 || dimensions.height > 4.0 {
            return bottom_center;
        }

        let (width, height) = (f64::from(dimensions.width), f64::from(dimensions.height));
        let half_height = height / 2.0;
        let center = bottom_center.add_raw(0.0, half_height, 0.0);
        let allowed_centers = BoundingBox::of_size(center, width, 0.0, width)
            .expand_towards(0.0, 1.0, 0.0)
            .expand_all(1.0E-6);
        world
            .find_free_position(
                entity,
                &allowed_centers,
                center,
                Vector3::new(width, height, width),
            )
            .map_or(bottom_center, |free| free.add_raw(0.0, -half_height, 0.0))
    }
}

/// Vanilla `BlockUtil.getLimit`: how many positions after `start` in `direction` match in a row,
/// up to `limit`.
fn matching_run(
    start: BlockPos,
    direction: BlockDirection,
    limit: i32,
    matches: &impl Fn(&BlockPos) -> bool,
) -> i32 {
    let mut pos = start;
    let mut run = 0;
    while run < limit {
        pos = pos.offset(direction.to_offset());
        if !matches(&pos) {
            break;
        }
        run += 1;
    }
    run
}

/// Vanilla `BlockUtil.getMaxRectangleLocation`: the first column, the column after the last and
/// the height of the largest rectangle under the histogram `columns`.
fn max_rectangle_location(columns: &[i32]) -> (i32, i32, i32) {
    let (mut max_start, mut max_end, mut max_height) = (0, 0, 0);
    let mut stack = vec![0usize];
    for column in 1..=columns.len() {
        let height = columns.get(column).copied().unwrap_or(0);
        while let Some(&top) = stack.last() {
            let stack_height = columns[top];
            if height >= stack_height {
                stack.push(column);
                break;
            }
            stack.pop();
            let start = stack.last().map_or(0, |&below| below as i32 + 1);
            let end = column as i32;
            if stack_height * (end - start) > max_height * (max_end - max_start) {
                max_start = start;
                max_end = end;
                max_height = stack_height;
            }
        }
        if stack.is_empty() {
            stack.push(column);
        }
    }
    (max_start, max_end, max_height)
}

/// Vanilla `BlockUtil.getLargestRectangleAround` over a horizontal axis and Y, both limited to 21:
/// the lower corner, the width and the height.
fn largest_rectangle_around(
    center: BlockPos,
    axis: HorizontalAxis,
    matches: &impl Fn(&BlockPos) -> bool,
) -> (BlockPos, u32, u32) {
    const LIMIT: i32 = 21;
    let (negative, positive) = match axis {
        HorizontalAxis::X => (BlockDirection::West, BlockDirection::East),
        HorizontalAxis::Z => (BlockDirection::North, BlockDirection::South),
    };
    // How far each column reaches down and up from the center's height; a column never reaches
    // further than the one before it on the way out.
    let bounds_at = |pos: BlockPos, (down, up): (i32, i32)| {
        (
            matching_run(pos, BlockDirection::Down, down, matches),
            matching_run(pos, BlockDirection::Up, up, matches),
        )
    };
    let center_bounds = bounds_at(center, (LIMIT, LIMIT));
    let center_column = matching_run(center, negative, LIMIT, matches);

    let mut bounds = Vec::new();
    let mut last = center_bounds;
    for i in 1..=center_column {
        last = bounds_at(center.offset_dir(negative.to_offset(), i), last);
        bounds.push(last);
    }
    bounds.reverse();
    bounds.push(center_bounds);
    last = center_bounds;
    for i in 1..=matching_run(center, positive, LIMIT, matches) {
        last = bounds_at(center.offset_dir(positive.to_offset(), i), last);
        bounds.push(last);
    }

    let (mut min_column, mut min_y, mut width, mut height) = (0, 0, 0, 0);
    // `y` counts from the lowest row of the center column.
    for y in (0..=center_bounds.0).rev() {
        let columns: Vec<i32> = bounds
            .iter()
            .map(|(down, up)| {
                let (lowest, highest) = (center_bounds.0 - down, center_bounds.0 + up);
                if (lowest..=highest).contains(&y) {
                    highest + 1 - y
                } else {
                    0
                }
            })
            .collect();
        let (start, end, rows) = max_rectangle_location(&columns);
        if (end - start) * rows > width * height {
            (min_column, min_y, width, height) = (start, y, end - start, rows);
        }
    }

    (
        center
            .offset_dir(positive.to_offset(), min_column - center_column)
            .offset_dir(BlockDirection::Up.to_offset(), min_y - center_bounds.0),
        width as u32,
        height as u32,
    )
}

/// Vanilla `BlockPos.spiralAround` with EAST then SOUTH as its directions.
fn spiral_around(center: BlockPos, radius: i32) -> impl Iterator<Item = BlockPos> {
    let directions = [
        BlockDirection::East,
        BlockDirection::South,
        BlockDirection::West,
        BlockDirection::North,
    ];
    // Every leg is as long as the one before it, or one longer after two of them.
    let steps = (0..=4 * radius).flat_map(move |leg| {
        let direction = directions[leg as usize % 4];
        (0..=leg / 2).map(move |_| direction)
    });
    let side = 2 * radius as usize + 1;
    std::iter::once(center)
        .chain(steps.scan(center, |pos, direction| {
            *pos = pos.offset(direction.to_offset());
            Some(*pos)
        }))
        .take(side * side)
}

pub struct NetherPortal {
    axis: HorizontalAxis,
    found_portal_blocks: u32,
    negative_direction: BlockDirection,
    lower_conor: BlockPos,
    width: u32,
    height: u32,
}

impl NetherPortal {
    const MIN_WIDTH: u32 = 2;
    const MAX_WIDTH: u32 = 21;
    const MAX_HEIGHT: u32 = 21;
    const MIN_HEIGHT: u32 = 3;

    /// Vanilla `PortalShape.FRAME`.
    fn is_frame(block: &Block) -> bool {
        block.has_tag(&tag::Block::MINECRAFT_NETHER_PORTAL_FRAME)
    }

    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.width >= Self::MIN_WIDTH
            && self.width <= Self::MAX_WIDTH
            && self.height >= Self::MIN_HEIGHT
            && self.height <= Self::MAX_HEIGHT
    }

    #[must_use]
    pub const fn was_already_valid(&self) -> bool {
        self.is_valid() && self.found_portal_blocks == self.width * self.height
    }

    #[must_use]
    pub const fn lower_corner(&self) -> BlockPos {
        self.lower_conor
    }

    #[must_use]
    pub const fn axis(&self) -> HorizontalAxis {
        self.axis
    }

    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    pub fn create(&self, world: &Arc<World>) {
        let mut props = NetherPortalLikeProperties::default(&Block::NETHER_PORTAL);
        props.axis = self.axis;
        let state = props.to_state_id(&Block::NETHER_PORTAL);
        let blocks = BlockPos::iterate(
            self.lower_conor,
            self.lower_conor
                .offset_dir(BlockDirection::Up.to_offset(), self.height as i32 - 1)
                .offset_dir(self.negative_direction.to_offset(), self.width as i32 - 1),
        );

        for pos in blocks {
            world.set_block_state(
                &pos,
                state,
                BlockFlags::NOTIFY_LISTENERS | BlockFlags::UPDATE_KNOWN_SHAPE,
            );
            world
                .portal_poi
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .add_portal(pos);
        }
    }

    pub fn get_new_portal(
        world: &World,
        pos: &BlockPos,
        first_axis: HorizontalAxis,
    ) -> Option<Self> {
        if let Some(portal) = Self::get_on_axis(world, pos, first_axis)
            && portal.is_valid()
            && portal.found_portal_blocks == 0
        {
            return Some(portal);
        }
        let next_axis = if first_axis == HorizontalAxis::X {
            HorizontalAxis::Z
        } else {
            HorizontalAxis::X
        };
        if let Some(portal) = Self::get_on_axis(world, pos, next_axis)
            && portal.is_valid()
            && portal.found_portal_blocks == 0
        {
            return Some(portal);
        }
        None
    }

    pub fn get_on_axis(world: &World, pos: &BlockPos, axis: HorizontalAxis) -> Option<Self> {
        let direction = if axis == HorizontalAxis::X {
            BlockDirection::East
        } else {
            BlockDirection::South
        };
        let cornor = Self::get_lower_cornor(world, direction, pos)?;
        let width = Self::get_width(world, &cornor, direction);
        if !(Self::MIN_WIDTH..=Self::MAX_WIDTH).contains(&width) {
            return None;
        }
        let mut found_portal_blocks = 0;
        let height = Self::get_height(world, &cornor, direction, width, &mut found_portal_blocks)?;
        Some(Self {
            axis,
            found_portal_blocks,
            negative_direction: direction,
            lower_conor: cornor,
            width,
            height,
        })
    }

    fn get_lower_cornor(
        world: &World,
        direction: BlockDirection,
        pos: &BlockPos,
    ) -> Option<BlockPos> {
        let limit_y = world.min_y.max(pos.0.y - Self::MAX_HEIGHT as i32);
        let mut pos = *pos;
        while pos.0.y > limit_y {
            let (block, state) = world.get_block_and_state(&pos.down());
            if !Self::valid_state_inside_portal(block, state) {
                break;
            }
            pos = pos.down();
        }
        let neg_dir = direction.opposite();
        let width = (Self::get_width(world, &pos, neg_dir) as i32) - 1;
        if width < 0 {
            return None;
        }
        Some(pos.offset_dir(neg_dir.to_offset(), width))
    }

    fn get_width(
        world: &World,
        original_lower_corner: &BlockPos,
        negative_dir: BlockDirection,
    ) -> u32 {
        let mut lower_corner;
        for i in 0..=Self::MAX_WIDTH {
            lower_corner = original_lower_corner.offset_dir(negative_dir.to_offset(), i as i32);
            let (block, block_state) = world.get_block_and_state(&lower_corner);
            if !Self::valid_state_inside_portal(block, block_state) {
                if !Self::is_frame(block) {
                    break;
                }
                return i;
            }
            let block = world.get_block(&lower_corner.down());
            if !Self::is_frame(block) {
                break;
            }
        }
        0
    }

    fn get_height(
        world: &World,
        lower_corner: &BlockPos,
        negative_dir: BlockDirection,
        width: u32,
        found_portal_blocks: &mut u32,
    ) -> Option<u32> {
        let height = Self::get_potential_height(
            world,
            lower_corner,
            negative_dir,
            width,
            found_portal_blocks,
        );
        if !(Self::MIN_HEIGHT..=Self::MAX_HEIGHT).contains(&height)
            || !Self::is_horizontal_frame_valid(world, lower_corner, negative_dir, width, height)
        {
            return None;
        }
        Some(height)
    }

    fn get_potential_height(
        world: &World,
        lower_corner: &BlockPos,
        negative_dir: BlockDirection,
        width: u32,
        found_portal_blocks: &mut u32,
    ) -> u32 {
        for i in 0..Self::MAX_HEIGHT as i32 {
            let mut pos = lower_corner
                .offset_dir(BlockDirection::Up.to_offset(), i)
                .offset_dir(negative_dir.to_offset(), -1);
            if !Self::is_frame(world.get_block(&pos)) {
                return i as u32;
            }

            pos = lower_corner
                .offset_dir(BlockDirection::Up.to_offset(), i)
                .offset_dir(negative_dir.to_offset(), width as i32);
            if !Self::is_frame(world.get_block(&pos)) {
                return i as u32;
            }

            for j in 0..width {
                pos = lower_corner
                    .offset_dir(BlockDirection::Up.to_offset(), i)
                    .offset_dir(negative_dir.to_offset(), j as i32);
                let (block, block_state) = world.get_block_and_state(&pos);
                if !Self::valid_state_inside_portal(block, block_state) {
                    return i as u32;
                }
                if block == &Block::NETHER_PORTAL {
                    *found_portal_blocks += 1;
                }
            }
        }
        21
    }

    fn is_horizontal_frame_valid(
        world: &World,
        lower_corner: &BlockPos,
        dir: BlockDirection,
        width: u32,
        height: u32,
    ) -> bool {
        let mut pos;
        for i in 0..width {
            pos = lower_corner
                .offset_dir(BlockDirection::Up.to_offset(), height as i32)
                .offset_dir(dir.to_offset(), i as i32);
            if !Self::is_frame(world.get_block(&pos)) {
                return false;
            }
        }
        true
    }

    /// Vanilla `PortalShape.isEmpty`: portal blocks of either axis count.
    fn valid_state_inside_portal(block: &Block, state: &BlockState) -> bool {
        state.is_air()
            || block.has_tag(&tag::Block::MINECRAFT_FIRE)
            || block == &Block::NETHER_PORTAL
    }

    pub async fn search_for_portal(
        world: &Arc<World>,
        target_pos: BlockPos,
    ) -> Option<PortalSearchResult> {
        tracing::debug!(
            "Searching for portal in {:?} around {:?}",
            world.dimension.minecraft_name,
            target_pos
        );
        let min_y = world.min_y;
        let max_y = min_y + world.dimension.height - 1;

        let search_radius = if world.dimension.has_ceiling {
            SEARCH_RADIUS_NETHER
        } else {
            SEARCH_RADIUS_OVERWORLD
        };

        let portal_positions = {
            let mut poi_storage = world
                .portal_poi
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            poi_storage.get_in_square(target_pos, search_radius, Some(poi::POI_TYPE_NETHER_PORTAL))
        };

        let mut candidate_chunks: Vec<Vector2<i32>> = Vec::new();
        for pos in &portal_positions {
            let chunk = Vector2::new(pos.0.x >> 4, pos.0.z >> 4);
            if !candidate_chunks.contains(&chunk) {
                candidate_chunks.push(chunk);
            }
        }
        for chunk in &candidate_chunks {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    world
                        .level
                        .get_or_fetch_chunk(Vector2::new(chunk.x + dx, chunk.y + dz), |_| ())
                        .await;
                }
            }
        }

        let worldborder = world
            .worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        // The closest portal block, the lowest one on a tie (distance, y).
        let mut best: Option<(BlockPos, (i32, i32))> = None;

        for pos in portal_positions {
            if pos.0.y < min_y || pos.0.y > max_y {
                continue;
            }

            if !worldborder.contains(f64::from(pos.0.x), f64::from(pos.0.z)) {
                continue;
            }

            if world.get_block(&pos) != &Block::NETHER_PORTAL {
                continue;
            }
            let rank = (
                target_pos.0.squared_distance_to(pos.0.x, pos.0.y, pos.0.z),
                pos.0.y,
            );
            if best.is_none_or(|(_, best_rank)| rank < best_rank) {
                best = Some((pos, rank));
            }
        }
        drop(worldborder);

        // Vanilla `NetherPortalBlock.getExitPortal`: the largest rectangle of that portal state,
        // whether or not its frame is complete.
        best.and_then(|(pos, _)| PortalSearchResult::around(world, pos))
    }

    /// Vanilla `PortalForcer.createPortal`: where to build the exit portal, and whether it is the
    /// fallback that has to clear its surroundings.
    #[allow(clippy::too_many_lines)]
    pub fn find_safe_location(
        world: &Arc<World>,
        target_pos: BlockPos,
        axis: HorizontalAxis,
    ) -> Option<(BlockPos, HorizontalAxis, bool)> {
        tracing::debug!(
            "Finding safe location for portal in {:?} around {:?}",
            world.dimension.minecraft_name,
            target_pos
        );
        let min_y = world.min_y;
        let max_placeable_y =
            min_y + (world.dimension.height - 1).min(world.dimension.logical_height - 1);
        let worldborder = world
            .worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let in_border =
            |pos: BlockPos| worldborder.contains(f64::from(pos.0.x), f64::from(pos.0.z));

        let direction = if axis == HorizontalAxis::X {
            BlockDirection::East
        } else {
            BlockDirection::South
        };
        let can_replace = |pos: BlockPos| Self::is_valid_portal_air(world.get_block_state(&pos));

        let mut closest_full: Option<(BlockPos, i32)> = None;
        let mut closest_partial: Option<(BlockPos, i32)> = None;

        for column in spiral_around(target_pos, SEARCH_RADIUS_NETHER) {
            if !in_border(column) || !in_border(column.offset(direction.to_offset())) {
                continue;
            }
            let (x, z) = (column.0.x, column.0.z);
            // Vanilla `Level.getHeight` is the first free position above the heightmap's block.
            let height = world.get_heightmap_height(ChunkHeightmapType::MotionBlocking, x, z) + 1;

            let mut y = height.min(max_placeable_y);
            while y >= min_y {
                if can_replace(BlockPos::new(x, y, z)) {
                    let first_empty_y = y;
                    while y > min_y && can_replace(BlockPos::new(x, y - 1, z)) {
                        y -= 1;
                    }
                    let delta_y = first_empty_y - y;
                    let floor_pos = BlockPos::new(x, y, z);
                    if y + 4 <= max_placeable_y
                        && !(1..3).contains(&delta_y)
                        && Self::is_valid_portal_pos(world, floor_pos, axis, 0)
                    {
                        let distance = target_pos.0.squared_distance_to(x, y, z);
                        if closest_full.is_none_or(|(_, closest)| closest > distance)
                            && Self::is_valid_portal_pos(world, floor_pos, axis, -1)
                            && Self::is_valid_portal_pos(world, floor_pos, axis, 1)
                        {
                            closest_full = Some((floor_pos, distance));
                        }
                        if closest_full.is_none()
                            && closest_partial.is_none_or(|(_, closest)| closest > distance)
                        {
                            closest_partial = Some((floor_pos, distance));
                        }
                    }
                }
                y -= 1;
            }
        }

        if let Some((pos, _)) = closest_full.or(closest_partial) {
            return Some((pos, axis, false));
        }

        let min_start_y = (min_y + 1).max(70);
        let max_start_y = max_placeable_y - 9;
        if max_start_y < min_start_y {
            return None;
        }
        let fallback_pos = target_pos.offset_dir(direction.to_offset(), -1);
        let (x, z) =
            worldborder.clamp_to_bound(f64::from(fallback_pos.0.x), f64::from(fallback_pos.0.z));
        Some((
            BlockPos::new(
                x.floor() as i32,
                target_pos.0.y.clamp(min_start_y, max_start_y),
                z.floor() as i32,
            ),
            axis,
            true,
        ))
    }

    const fn is_valid_portal_air(state: &BlockState) -> bool {
        state.replaceable() && !state.is_liquid()
    }

    fn is_valid_portal_pos(
        world: &Arc<World>,
        floor_pos: BlockPos,
        axis: HorizontalAxis,
        perpendicular_offset: i32,
    ) -> bool {
        let direction = if axis == HorizontalAxis::X {
            BlockDirection::East
        } else {
            BlockDirection::South // Fixed: positive Z direction
        };
        let perpendicular = if axis == HorizontalAxis::X {
            BlockDirection::South // Fixed: East.rotateYClockwise()
        } else {
            BlockDirection::West // Fixed: South.rotateYClockwise()
        };

        for portal_dir in -1..3 {
            for height in -1..4 {
                let pos = floor_pos
                    .offset_dir(direction.to_offset(), portal_dir)
                    .offset_dir(perpendicular.to_offset(), perpendicular_offset)
                    .offset_dir(BlockDirection::Up.to_offset(), height);

                let state = world.get_block_state(&pos);

                if height < 0 {
                    if !state.is_solid() {
                        return false;
                    }
                } else if !Self::is_valid_portal_air(state) {
                    return false;
                }
            }
        }

        true
    }

    pub fn build_portal_frame(
        world: &Arc<World>,
        lower_corner: BlockPos,
        axis: HorizontalAxis,
        is_fallback: bool,
    ) {
        let direction = if axis == HorizontalAxis::X {
            BlockDirection::East
        } else {
            BlockDirection::South // Fixed: positive Z direction
        };
        let perpendicular = if axis == HorizontalAxis::X {
            BlockDirection::South // Fixed: East.rotateYClockwise()
        } else {
            BlockDirection::West // Fixed: South.rotateYClockwise()
        };

        let obsidian_state = Block::OBSIDIAN.default_state.id;
        let air_state = Block::AIR.default_state.id;

        if is_fallback {
            // Clear area around the portal matching vanilla exactly:
            // perpendicular: -1, 0, 1 (3 blocks)
            // portal_dir: 0, 1 (2 blocks - portal interior only)
            // height: -1, 0, 1, 2 (4 blocks)
            for perp in -1..2 {
                for portal_dir in 0..2 {
                    for height in -1..3 {
                        let pos = lower_corner
                            .offset_dir(direction.to_offset(), portal_dir)
                            .offset_dir(perpendicular.to_offset(), perp)
                            .offset_dir(BlockDirection::Up.to_offset(), height);

                        let state = if height < 0 {
                            obsidian_state
                        } else {
                            air_state
                        };
                        world.set_block_state(&pos, state, BlockFlags::NOTIFY_ALL);
                    }
                }
            }
        }

        for portal_dir in -1..3 {
            for height in -1..4 {
                if portal_dir == -1 || portal_dir == 2 || height == -1 || height == 3 {
                    let pos = lower_corner
                        .offset_dir(direction.to_offset(), portal_dir)
                        .offset_dir(BlockDirection::Up.to_offset(), height);
                    world.set_block_state(&pos, obsidian_state, BlockFlags::NOTIFY_ALL);
                }
            }
        }

        let mut props = NetherPortalLikeProperties::default(&Block::NETHER_PORTAL);
        props.axis = axis;
        let portal_state = props.to_state_id(&Block::NETHER_PORTAL);

        for x in 0..2 {
            for y in 0..3 {
                let pos = lower_corner
                    .offset_dir(direction.to_offset(), x)
                    .offset_dir(BlockDirection::Up.to_offset(), y);
                world.set_block_state(
                    &pos,
                    portal_state,
                    BlockFlags::NOTIFY_LISTENERS | BlockFlags::UPDATE_KNOWN_SHAPE,
                );
                world
                    .portal_poi
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .add_portal(pos);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_util::math::boundingbox::EntityDimensions;

    #[test]
    fn portal_teleport_position_x_axis() {
        let portal = PortalSearchResult {
            lower_corner: BlockPos::new(10, 64, 5),
            axis: HorizontalAxis::X,
            width: 2,
            height: 3,
        };
        let pos = portal.get_teleport_position();
        // Width is 2 along X, so center X is 10 + 1.0 = 11.0, Y is 64.0, Z is 5.5
        assert_eq!(pos, Vector3::new(11.0, 64.0, 5.5));
    }

    #[test]
    fn portal_teleport_position_z_axis() {
        let portal = PortalSearchResult {
            lower_corner: BlockPos::new(5, 64, 10),
            axis: HorizontalAxis::Z,
            width: 2,
            height: 3,
        };
        let pos = portal.get_teleport_position();
        // Width is 2 along Z, so center X is 5.5, Y is 64.0, Z is 10 + 1.0 = 11.0
        assert_eq!(pos, Vector3::new(5.5, 64.0, 11.0));
    }

    #[test]
    fn largest_rectangle_skips_the_uneven_edge() {
        // Two full columns of three and one lone block beside them.
        let blocks = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (2, 1)];
        let matches = |pos: &BlockPos| pos.0.z == 0 && blocks.contains(&(pos.0.x, pos.0.y));
        assert_eq!(
            largest_rectangle_around(BlockPos::new(1, 1, 0), HorizontalAxis::X, &matches),
            (BlockPos::new(0, 0, 0), 2, 3)
        );
    }

    #[test]
    fn spiral_covers_the_square_from_the_center() {
        let positions: Vec<BlockPos> = spiral_around(BlockPos::new(0, 0, 0), 1).collect();
        assert_eq!(
            positions[..5],
            [
                BlockPos::new(0, 0, 0),
                BlockPos::new(1, 0, 0),
                BlockPos::new(1, 0, 1),
                BlockPos::new(0, 0, 1),
                BlockPos::new(-1, 0, 1),
            ]
        );
        assert_eq!(positions.len(), 9);
        assert_eq!(positions[8], BlockPos::new(1, 0, -1));
    }

    #[test]
    fn portal_relative_exit_position() {
        let src_portal = PortalSearchResult {
            lower_corner: BlockPos::new(100, 64, 200),
            axis: HorizontalAxis::X,
            width: 2,
            height: 3,
        };
        let dest_portal = PortalSearchResult {
            lower_corner: BlockPos::new(12, 70, 25),
            axis: HorizontalAxis::X,
            width: 2,
            height: 3,
        };
        let dimensions = EntityDimensions {
            width: 0.6,
            height: 1.8,
            eye_height: 1.62,
        };

        // Player is at the center of the source portal
        let player_pos = src_portal.get_teleport_position();
        let rel_pos = src_portal.entity_pos_in_portal(player_pos, &dimensions);
        let exit_pos = dest_portal.calculate_exit_position(rel_pos, &dimensions);

        // Should exit near the center of the destination portal
        assert!((exit_pos.x - 13.0).abs() < 0.01);
        assert!((exit_pos.y - 70.0).abs() < 0.01);
        assert!((exit_pos.z - 25.5).abs() < 0.01);
    }

    #[test]
    fn portal_cross_axis_x_to_z() {
        let src_portal = PortalSearchResult {
            lower_corner: BlockPos::new(100, 64, 200),
            axis: HorizontalAxis::X,
            width: 2,
            height: 3,
        };
        let dest_portal = PortalSearchResult {
            lower_corner: BlockPos::new(12, 70, 25),
            axis: HorizontalAxis::Z,
            width: 2,
            height: 3,
        };
        let dimensions = EntityDimensions {
            width: 0.6,
            height: 1.8,
            eye_height: 1.62,
        };

        // Player is at the center of the source X portal
        let player_pos = src_portal.get_teleport_position();
        let rel_pos = src_portal.entity_pos_in_portal(player_pos, &dimensions);
        let exit_pos = dest_portal.calculate_exit_position(rel_pos, &dimensions);

        // In Z portal: X is perpendicular (12 + 0.5 = 12.5), Z is along portal (25 + 1.0 = 26.0)
        assert!((exit_pos.x - 12.5).abs() < 0.01);
        assert!((exit_pos.y - 70.0).abs() < 0.01);
        assert!((exit_pos.z - 26.0).abs() < 0.01);
    }

    #[test]
    fn portal_yaw_rotation() {
        let x_portal = PortalSearchResult {
            lower_corner: BlockPos::new(0, 64, 0),
            axis: HorizontalAxis::X,
            width: 2,
            height: 3,
        };
        let z_portal = PortalSearchResult {
            lower_corner: BlockPos::new(0, 64, 0),
            axis: HorizontalAxis::Z,
            width: 2,
            height: 3,
        };

        // Same axis -> no rotation
        assert_eq!(
            x_portal.calculate_teleport_yaw(45.0, Some(HorizontalAxis::X)),
            45.0
        );
        assert_eq!(
            z_portal.calculate_teleport_yaw(45.0, Some(HorizontalAxis::Z)),
            45.0
        );

        // Cross axis -> 90 degree rotation
        assert_eq!(
            z_portal.calculate_teleport_yaw(45.0, Some(HorizontalAxis::X)),
            135.0
        );
        assert_eq!(
            x_portal.calculate_teleport_yaw(45.0, Some(HorizontalAxis::Z)),
            135.0
        );
    }
}
