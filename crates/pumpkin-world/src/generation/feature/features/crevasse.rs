use std::f32::consts::{PI, TAU};

use pumpkin_data::{Block, BlockDirection, BlockState, BlockStateId, fluid::Fluid};
use pumpkin_util::{
    math::{int_provider::IntProvider, position::BlockPos},
    random::{RandomGenerator, RandomImpl},
};
use rustc_hash::FxHashMap;

use crate::{
    generation::{
        block_predicate::BlockPredicate, block_state_provider::BlockStateProvider,
        proto_chunk::GenerationCache,
    },
    world::WorldPortalExt,
};

const MAX_STEP_HEIGHT_DIFFERENCE: i32 = 1;

/// Vanilla's `CrevasseFeature`: a winding crack in the ice, filled from `fill_depth` blocks
/// below its surface.
pub struct CrevasseFeature {
    pub max_width: i32,
    pub max_length: i32,
    pub min_footprint: usize,
    pub cursor_surface_search_range: i32,
    pub column_surface_search_range: i32,
    pub twistiness: f32,
    pub tapering: f32,
    pub turn_factor: f32,
    pub carve_depth: IntProvider,
    pub fill_depth: IntProvider,
    pub surface_block: BlockStateProvider,
    pub fill_block: BlockStateProvider,
    pub carvable_blocks: BlockPredicate,
    pub acceptable_barrier: BlockPredicate,
}

#[derive(Clone, Copy)]
struct CarveColumn {
    surface_pos: BlockPos,
    original_surface_block: BlockStateId,
    depth: i32,
}

impl CarveColumn {
    const fn bottom_y(&self) -> i32 {
        self.surface_pos.0.y - self.depth
    }

    const fn contains_y(&self, y: i32) -> bool {
        y >= self.bottom_y() && y <= self.surface_pos.0.y
    }
}

/// The columns to carve by their x and z.
type Columns = FxHashMap<(i32, i32), CarveColumn>;

impl CrevasseFeature {
    pub fn generate<T: GenerationCache>(
        &self,
        chunk: &mut T,
        block_registry: &dyn WorldPortalExt,
        random: &mut RandomGenerator,
        pos: BlockPos,
    ) -> bool {
        let carve_depth = self.carve_depth.get(random);
        if pos.0.y <= i32::from(chunk.bottom_y()) + carve_depth {
            return false;
        }
        let branch_length = self.max_length / 2;
        let yaw = random.next_f32() * TAU;
        let fill_depth = self.fill_depth.get(random);
        let mut columns = Columns::default();
        for direction in 0..2u8 {
            self.append_branch_columns(
                &mut columns,
                chunk,
                block_registry,
                pos,
                branch_length,
                carve_depth,
                f32::from(direction).mul_add(PI, yaw),
                random,
            );
        }

        remove_disconnected_columns(&mut columns, pos);
        if columns.len() < self.min_footprint {
            return false;
        }
        // Vanilla's `getFillLevel`.
        let Some(lowest_surface) = columns.values().map(|c| c.surface_pos.0.y).min() else {
            return false;
        };
        let fill_level = (pos.0.y - fill_depth).min(lowest_surface - 1);

        let mut sorted: Vec<CarveColumn> = columns.values().copied().collect();
        sorted.sort_unstable_by_key(|column| (column.surface_pos.0.x, column.surface_pos.0.z));
        for column in &sorted {
            self.carve_column(chunk, block_registry, &columns, column, fill_level, random);
        }
        true
    }

    /// The highest carvable block with air above it around `center_pos`, and its state.
    fn find_carvable_surface<T: GenerationCache>(
        &self,
        chunk: &T,
        block_registry: &dyn WorldPortalExt,
        center_pos: BlockPos,
        search_range: i32,
    ) -> Option<(BlockPos, BlockStateId)> {
        let mut pos = center_pos.up_height(search_range / 2);
        let is_air = |pos: &BlockPos| {
            GenerationCache::get_block_state(chunk, &pos.0)
                .to_state()
                .is_air()
        };
        let mut is_block_above_empty = is_air(&pos.up());
        let min_y = i32::from(chunk.bottom_y()).max(pos.0.y - search_range);
        while pos.0.y >= min_y {
            if is_block_above_empty && self.carvable_blocks.test(block_registry, chunk, &pos) {
                return Some((pos, GenerationCache::get_block_state(chunk, &pos.0)));
            }
            is_block_above_empty = is_air(&pos);
            pos = pos.down();
        }
        None
    }

    #[expect(clippy::too_many_arguments)]
    fn append_branch_columns<T: GenerationCache>(
        &self,
        columns: &mut Columns,
        chunk: &T,
        block_registry: &dyn WorldPortalExt,
        origin_surface_pos: BlockPos,
        branch_length: i32,
        carve_depth: i32,
        mut yaw: f32,
        random: &mut RandomGenerator,
    ) {
        let mut cursor_x = f64::from(origin_surface_pos.0.x);
        let mut cursor_z = f64::from(origin_surface_pos.0.z);
        let mut previous_surface_y = origin_surface_pos.0.y;
        let mut yaw_acceleration = 0.0f32;

        for step in 0..branch_length {
            cursor_x += f64::from(yaw).cos();
            cursor_z += f64::from(yaw).sin();
            let turn_direction = random.next_gaussian() as f32;
            let turn_magnitude = random.next_f32();
            yaw_acceleration =
                yaw_acceleration * 0.5 + turn_direction * turn_magnitude * self.twistiness;
            yaw += yaw_acceleration * self.turn_factor;
            let block_x = cursor_x.floor() as i32;
            let block_z = cursor_z.floor() as i32;
            let Some((surface, _)) = self.find_carvable_surface(
                chunk,
                block_registry,
                BlockPos::new(block_x, previous_surface_y, block_z),
                self.cursor_surface_search_range,
            ) else {
                continue;
            };
            let progress = step as f32 / branch_length as f32;
            let taper = 1.0 - progress * self.tapering;
            let radius = (self.max_width as f32 * 0.5 * taper).max(0.5);
            let max_depth = ((carve_depth as f32 * taper) as i32).max(1);
            let expanded_radius = radius.ceil() as i32;

            for x in block_x - expanded_radius..=block_x + expanded_radius {
                for z in block_z - expanded_radius..=block_z + expanded_radius {
                    let (dx, dz) = ((x - block_x) as f32, (z - block_z) as f32);
                    if dx * dx + dz * dz > radius * radius || columns.contains_key(&(x, z)) {
                        continue;
                    }
                    let Some((surface_pos, original_surface_block)) = self.find_carvable_surface(
                        chunk,
                        block_registry,
                        BlockPos::new(x, surface.0.y, z),
                        self.column_surface_search_range,
                    ) else {
                        continue;
                    };
                    let mut depth = 1;
                    let mut test_pos = surface_pos.down();
                    while depth < max_depth
                        && self.carvable_blocks.test(block_registry, chunk, &test_pos)
                    {
                        test_pos = test_pos.down();
                        depth += 1;
                    }
                    columns.insert(
                        (x, z),
                        CarveColumn {
                            surface_pos,
                            original_surface_block,
                            depth: depth - 1,
                        },
                    );
                }
            }
            previous_surface_y = surface.0.y;
        }
    }

    /// Puts the surface block where something would flow into the crevasse from the side.
    fn seal_external_sides<T: GenerationCache>(
        &self,
        chunk: &mut T,
        block_registry: &dyn WorldPortalExt,
        columns: &Columns,
        column: &CarveColumn,
        pos: BlockPos,
        placement_block: &Block,
    ) {
        for facing in BlockDirection::horizontal_worldgen() {
            let neighbor_pos = pos.offset(facing.to_offset());
            if self
                .acceptable_barrier
                .test(block_registry, chunk, &neighbor_pos)
                || columns
                    .get(&(neighbor_pos.0.x, neighbor_pos.0.z))
                    .is_some_and(|neighbor| neighbor.contains_y(pos.0.y))
            {
                continue;
            }
            seal(chunk, neighbor_pos, column, placement_block);
        }
    }

    fn carve_column<T: GenerationCache>(
        &self,
        chunk: &mut T,
        block_registry: &dyn WorldPortalExt,
        columns: &Columns,
        column: &CarveColumn,
        fill_level: i32,
        random: &mut RandomGenerator,
    ) {
        let carve_min_y = column.bottom_y();
        let mut carved_any_block = false;
        let mut carve_pos = column.surface_pos;
        while carve_pos.0.y >= carve_min_y {
            let fill = self
                .fill_block
                .get_optional(block_registry, chunk, random, carve_pos)
                .filter(|_| carve_pos.0.y <= fill_level);
            if fill.is_none() && would_expose_side_liquid(chunk, carve_pos) {
                break;
            }
            let state: &BlockState = fill.unwrap_or(Block::AIR.default_state);
            let placement_block = state.id.to_block();
            self.seal_external_sides(
                chunk,
                block_registry,
                columns,
                column,
                carve_pos,
                placement_block,
            );
            chunk.set_block_state(&carve_pos.0, state);
            if fill.is_some() && carve_pos.0.y == carve_min_y {
                // Vanilla's `sealFilledBottom`.
                let below_pos = carve_pos.down();
                if !self
                    .acceptable_barrier
                    .test(block_registry, chunk, &below_pos)
                {
                    seal(chunk, below_pos, column, placement_block);
                }
            }
            carved_any_block = true;
            carve_pos = carve_pos.down();
        }

        if carved_any_block
            && let Some(state) =
                self.surface_block
                    .get_optional(block_registry, chunk, random, column.surface_pos)
        {
            chunk.set_block_state(&column.surface_pos.0, state);
        }
    }
}

fn seal<T: GenerationCache>(
    chunk: &mut T,
    pos: BlockPos,
    column: &CarveColumn,
    placement_block: &Block,
) {
    if GenerationCache::get_block_state(chunk, &pos.0).to_block_id() != placement_block.id {
        chunk.set_block_state(&pos.0, column.original_surface_block.to_state());
    }
}

fn would_expose_side_liquid<T: GenerationCache>(chunk: &T, pos: BlockPos) -> bool {
    BlockDirection::horizontal_worldgen().iter().any(|facing| {
        let (fluid, _) = chunk.get_fluid_and_fluid_state(&pos.offset(facing.to_offset()).0);
        fluid.id != Fluid::EMPTY.id
    })
}

fn has_steep_neighbor(columns: &Columns, column: &CarveColumn) -> bool {
    BlockDirection::horizontal_worldgen().iter().any(|facing| {
        let neighbor_pos = column.surface_pos.offset(facing.to_offset());
        columns
            .get(&(neighbor_pos.0.x, neighbor_pos.0.z))
            .is_some_and(|neighbor| {
                (column.surface_pos.0.y - neighbor.surface_pos.0.y).abs()
                    > MAX_STEP_HEIGHT_DIFFERENCE
            })
    })
}

/// Keeps only the columns reachable from the origin over steps of one block.
fn remove_disconnected_columns(columns: &mut Columns, origin_surface_pos: BlockPos) {
    let origin = (origin_surface_pos.0.x, origin_surface_pos.0.z);
    let mut connected = Columns::default();
    let mut queue = Vec::new();
    if let Some(column) = columns
        .get(&origin)
        .filter(|column| !has_steep_neighbor(columns, column))
    {
        connected.insert(origin, *column);
        queue.push(*column);
    }
    while let Some(column) = queue.pop() {
        for facing in BlockDirection::horizontal_worldgen() {
            let neighbor_pos = column.surface_pos.offset(facing.to_offset());
            let key = (neighbor_pos.0.x, neighbor_pos.0.z);
            if let Some(neighbor) = columns.get(&key)
                && !connected.contains_key(&key)
                && !has_steep_neighbor(columns, neighbor)
            {
                connected.insert(key, *neighbor);
                queue.push(*neighbor);
            }
        }
    }
    *columns = connected;
}
