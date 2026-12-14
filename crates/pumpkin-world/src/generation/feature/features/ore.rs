use core::f32;

use pumpkin_data::{BlockDirection, BlockState, BlockStateId};
use pumpkin_util::{
    math::{lerp, position::BlockPos, vector3::Vector3},
    random::{RandomGenerator, RandomImpl},
};

use crate::generation::proto_chunk::GenerationCache;
use crate::{generation::rule::RuleTest, world::WorldPortalExt};

pub struct OreFeature {
    pub size: i32,
    pub discard_chance_on_air_exposure: f32,
    pub targets: Vec<OreTarget>,
}

pub struct OreTarget {
    pub target: RuleTest,
    pub state: &'static BlockState,
}

impl OreFeature {
    #[expect(clippy::too_many_arguments)]
    pub fn generate<T: GenerationCache>(
        &self,
        chunk: &mut T,
        _block_registry: &dyn WorldPortalExt,
        _min_y: i16,
        _height: u16,
        _feature: pumpkin_data::placed_feature::PlacedFeature, // This placed feature
        random: &mut RandomGenerator,
        pos: BlockPos,
    ) -> bool {
        let f = random.next_f32() * f32::consts::PI;
        let g = self.size as f32 / 8.0f32;
        let i = f32::midpoint(self.size as f32 / 16.0f32 * 2.0, 1.0).ceil() as i32;

        let d = pos.0.x as f64 + (f as f64).sin() * g as f64;
        let e = pos.0.x as f64 - (f as f64).sin() * g as f64;
        let h = pos.0.z as f64 + (f as f64).cos() * g as f64;
        let j = pos.0.z as f64 - (f as f64).cos() * g as f64;

        let l = pos.0.y as f64 + random.next_bounded_i32(3) as f64 - 2.0;
        let m = pos.0.y as f64 + random.next_bounded_i32(3) as f64 - 2.0;

        let n = pos.0.x - g.ceil() as i32 - i;
        let o = pos.0.y - 2 - i;
        let p = pos.0.z - g.ceil() as i32 - i;
        let q = 2 * (g.ceil() as i32 + i);
        // Vanilla's `LevelReader.anyHeightMatches` with no upper height.
        let reaches_ground = (n..n + q)
            .any(|x| (p..p + q).any(|z| o <= chunk.ocean_floor_wg_height_exclusive(x, z)));
        reaches_ground && self.do_place(chunk, random, [d, e], [l, m], [h, j], n, p, q)
    }

    /// Vanilla's `OreFeature.doPlace`. The balls along the line are gathered into one height range
    /// per column, which is then filled column by column.
    #[expect(clippy::too_many_arguments)]
    fn do_place<T: GenerationCache>(
        &self,
        chunk: &mut T,
        random: &mut RandomGenerator,
        [x0, x1]: [f64; 2],
        [y0, y1]: [f64; 2],
        [z0, z1]: [f64; 2],
        x_start: i32,
        z_start: i32,
        size_xz: i32,
    ) -> bool {
        let mut balls: Vec<Ball> = (0..self.size)
            .map(|i| {
                let step = i as f32 / self.size as f32;
                let ss = random.next_f64() * f64::from(self.size) / 16.0;
                let radius = f64::midpoint(
                    f64::from(pumpkin_util::math::sin(f32::consts::PI * step) + 1.0) * ss,
                    1.0,
                );
                Ball {
                    x: lerp(f64::from(step), x0, x1),
                    y: lerp(f64::from(step), y0, y1),
                    z: lerp(f64::from(step), z0, z1),
                    radius,
                }
            })
            .collect();
        let length = Vector3::new(x1 - x0, y1 - y0, z1 - z0).length();
        remove_contained_balls(&mut balls, length / f64::from(self.size));

        let min_y = i32::from(chunk.bottom_y());
        let max_y = min_y + i32::from(chunk.height()) - 1;
        let columns = column_ranges(&balls, x_start, z_start, size_xz, min_y, max_y);

        let mut placed = false;
        for (index, &(y_min, y_max)) in columns.iter().enumerate() {
            let x = x_start + index as i32 / size_xz;
            let z = z_start + index as i32 % size_xz;
            for y in y_min..=y_max {
                let pos = BlockPos::new(x, y, z);
                let state = GenerationCache::get_block_state(chunk, &pos.0);
                if let Some(target) = matching_target(&self.targets, state, &pos, random)
                    && Self::check_air_exposure(
                        self.discard_chance_on_air_exposure,
                        chunk,
                        random,
                        &pos,
                    )
                {
                    // Vanilla writes ore veins through `BulkSectionAccess`, which marks nothing for
                    // post-processing.
                    chunk.set_block_state_raw(&pos.0, target.state);
                    placed = true;
                }
            }
        }
        placed
    }

    /// Vanilla's `AbstractOreFeature.checkAirExposure`.
    pub fn check_air_exposure<T: GenerationCache>(
        discard_chance: f32,
        chunk: &T,
        random: &mut RandomGenerator,
        pos: &BlockPos,
    ) -> bool {
        Self::should_not_discard(random, discard_chance) || !Self::is_exposed_to_air(chunk, pos)
    }

    pub fn should_not_discard(random: &mut RandomGenerator, chance: f32) -> bool {
        if chance <= 0.0f32 {
            return true;
        }
        if chance >= 1.0f32 {
            return false;
        }
        random.next_f32() >= chance
    }

    pub fn is_exposed_to_air<T: GenerationCache>(chunk: &T, pos: &BlockPos) -> bool {
        for dir in BlockDirection::all() {
            if GenerationCache::get_block_state(chunk, &pos.offset(dir.to_offset()).0)
                .to_state()
                .is_air()
            {
                return true;
            }
        }
        false
    }
}

/// One ball of the vein; a negative radius marks one that lies inside another.
struct Ball {
    x: f64,
    y: f64,
    z: f64,
    radius: f64,
}

/// The first target whose rule accepts the state. Only this one can be placed, even if it then
/// fails the air exposure check.
pub fn matching_target<'a>(
    targets: &'a [OreTarget],
    state: BlockStateId,
    pos: &BlockPos,
    random: &mut RandomGenerator,
) -> Option<&'a OreTarget> {
    targets
        .iter()
        .find(|target| target.target.test(state, pos.0.y, random))
}

/// Drops the balls that lie inside another one, with the distance taken along the line.
fn remove_contained_balls(balls: &mut [Ball], step_distance: f64) {
    let max_radius = balls.iter().map(|ball| ball.radius).fold(0.0, f64::max);
    for i in 0..balls.len() {
        let radius = balls[i].radius;
        if radius <= 0.0 {
            continue;
        }
        for j in i + 1..balls.len() {
            let other_radius = balls[j].radius;
            if other_radius <= 0.0 {
                continue;
            }
            let distance = (j - i) as f64 * step_distance;
            let radius_difference = radius - other_radius;
            if radius_difference * radius_difference > distance * distance {
                if radius_difference > 0.0 {
                    balls[j].radius = -1.0;
                } else {
                    balls[i].radius = -1.0;
                    break;
                }
            }
            if distance > max_radius {
                break;
            }
        }
    }
}

/// The lowest and highest block of the vein in each column by x, then z; an untouched column has
/// an empty range.
fn column_ranges(
    balls: &[Ball],
    x_start: i32,
    z_start: i32,
    size_xz: i32,
    min_y: i32,
    max_y: i32,
) -> Vec<(i32, i32)> {
    let mut columns = vec![(i32::MAX, i32::MIN); (size_xz * size_xz) as usize];
    let (grid_max_x, grid_max_z) = (x_start + size_xz - 1, z_start + size_xz - 1);
    for ball in balls.iter().filter(|ball| ball.radius >= 0.0) {
        let radius_squared = ball.radius * ball.radius;
        let x_min = ((ball.x - ball.radius).floor() as i32).max(x_start);
        let z_min = ((ball.z - ball.radius).floor() as i32).max(z_start);
        let x_max = ((ball.x + ball.radius).floor() as i32).min(grid_max_x);
        let z_max = ((ball.z + ball.radius).floor() as i32).min(grid_max_z);
        for x in x_min..=x_max {
            let dx = f64::from(x) + 0.5 - ball.x;
            let remaining_after_x = radius_squared - dx * dx;
            if remaining_after_x <= 0.0 {
                continue;
            }
            for z in z_min..=z_max {
                let dz = f64::from(z) + 0.5 - ball.z;
                let remaining = remaining_after_x - dz * dz;
                if remaining <= 0.0 {
                    continue;
                }
                let half_span = remaining.sqrt();
                let y_low = ((ball.y - 0.5 - half_span).floor() as i32 + 1).max(min_y);
                let y_high = ((ball.y - 0.5 + half_span).ceil() as i32 - 1).min(max_y);
                if y_low <= y_high {
                    let column = &mut columns[((x - x_start) * size_xz + z - z_start) as usize];
                    column.0 = column.0.min(y_low);
                    column.1 = column.1.max(y_high);
                }
            }
        }
    }
    columns
}
