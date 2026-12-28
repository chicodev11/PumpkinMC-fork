//! Math, random numbers, positions and boxes.

use pumpkin_data::BlockDirection;
use pumpkin_util::{
    math::{
        self,
        boundingbox::BoundingBox,
        position::{BlockPos, pack_local_chunk_section},
        vector3::{Axis, Vector3, packed_chunk_pos},
    },
    random::{
        RandomDeriverImpl, RandomGenerator, RandomImpl, get_decorator_seed, get_large_feature_seed,
        get_large_feature_with_salt, hash_block_pos, legacy_rand::LegacyRand, seed_slime_chunk,
        worldgen_random::WorldgenRandom, xoroshiro128::Xoroshiro,
    },
};

use crate::{Args, double, float};

fn vector(a: &Args, i: usize) -> Vector3<f64> {
    Vector3::new(a.double(i), a.double(i + 1), a.double(i + 2))
}

fn vector_text(v: &Vector3<f64>) -> String {
    format!("{} {} {}", double(v.x), double(v.y), double(v.z))
}

/// Vanilla's constructor orders the corners.
fn sorted_box(a: &Args, i: usize) -> BoundingBox {
    let (p, q) = (vector(a, i), vector(a, i + 3));
    BoundingBox::new(
        Vector3::new(p.x.min(q.x), p.y.min(q.y), p.z.min(q.z)),
        Vector3::new(p.x.max(q.x), p.y.max(q.y), p.z.max(q.z)),
    )
}

/// The same calls in the same order as `Golden.sequence`.
fn sequence(seed: i64, mut random: RandomGenerator) -> String {
    let mut words = Vec::new();
    for i in 0..3 {
        words.push(random.next_i32().to_string());
        words.push(random.next_bounded_i32(1 + i * 7).to_string());
        words.push(random.next_bounded_i32(64).to_string());
        words.push(random.next_bounded_i32(1 << 30 | 5).to_string());
        words.push(random.next_i64().to_string());
        words.push(random.next_bool().to_string());
        words.push(float(random.next_f32()));
        words.push(double(random.next_f64()));
        words.push(double(random.next_gaussian()));
    }
    let splitter = random.next_splitter();
    words.push(
        splitter
            .split_pos(12, -40, seed as i32)
            .next_i64()
            .to_string(),
    );
    words.push(
        splitter
            .split_string("minecraft:test")
            .next_i64()
            .to_string(),
    );
    words.push(random.split().next_i64().to_string());
    words.push(double(random.next_gaussian()));
    words.join(" ")
}

pub fn answer(name: &str, a: &Args) -> Option<String> {
    math_answer(name, a)
        .or_else(|| random_answer(name, a))
        .or_else(|| space_answer(name, a))
}

fn math_answer(name: &str, a: &Args) -> Option<String> {
    let f = |i| a.float(i);
    let d = |i| a.double(i);
    let n = |i| a.int(i);
    Some(match name {
        "sin" => float(math::sin(f(0))),
        "cos" => float(math::cos(f(0))),
        "atan2" => double(math::atan2(d(0), d(1))),
        "wrap_degrees_f32" => float(math::wrap_degrees(f(0))),
        "wrap_degrees_f64" => double(math::wrap_degrees_f64(d(0))),
        "wrap_degrees_i32" => math::wrap_degrees_i32(n(0)).to_string(),
        "wrap_degrees_90" => float(math::wrap_degrees_90(f(0))),
        "pack_degrees" => math::pack_degrees(f(0)).to_string(),
        "degrees_difference" => float(math::degrees_difference(f(0), f(1))),
        "degrees_difference_abs" => float(math::degrees_difference_abs(f(0), f(1))),
        "rotate_if_necessary" => float(math::rotate_if_necessary(f(0), f(1), f(2))),
        "approach" => float(math::approach(f(0), f(1), f(2))),
        "approach_degrees" => float(math::approach_degrees(f(0), f(1), f(2))),
        "fast_inv_sqrt" => double(math::fast_inv_sqrt(d(0))),
        "fast_inv_cube_root" => float(math::fast_inv_cube_root(f(0))),
        "floor" => math::floor_to_i32(d(0)).to_string(),
        "lerp_f32" => float(math::lerp(f(0), f(1), f(2))),
        "lerp_f64" => double(math::lerp(d(0), d(1), d(2))),
        "clamped_lerp_f64" => double(math::clamped_lerp(d(1), d(2), d(0))),
        "inverse_lerp_f64" => double(math::inverse_lerp(d(0), d(1), d(2))),
        "map_f64" => double(math::map(d(0), d(1), d(2), d(3), d(4))),
        "clamped_map_f64" => double(math::clamped_map(d(0), d(1), d(2), d(3), d(4))),
        "catmullrom" => float(math::catmullrom(f(0), f(1), f(2), f(3), f(4))),
        "smoothstep" => float(math::smoothstep(f(0))),
        "smoothstep_derivative" => float(math::smoothstep_derivative(f(0))),
        "triangle_wave" => float(math::triangle_wave(f(0), f(1))),
        "rot_lerp" => float(math::rot_lerp(f(0), f(1), f(2))),
        "rot_lerp_f64" => double(math::rot_lerp_f64(d(0), d(1), d(2))),
        "rot_lerp_rad" => float(math::rot_lerp_rad(f(0), f(1), f(2))),
        "quantize" => math::quantize(d(0), n(1)).to_string(),
        "positive_ceil_div" => math::positive_ceil_div(n(0), n(1)).to_string(),
        "round_toward" => math::round_toward(n(0), n(1)).to_string(),
        "ceil_log2" => math::ceil_log2(n(0) as u32).to_string(),
        "floor_log2" => math::floor_log2(n(0) as u32).to_string(),
        "smallest_power_of_two" => {
            math::smallest_encompassing_power_of_two(n(0) as u32).to_string()
        }
        _ => return None,
    })
}

fn random_answer(name: &str, a: &Args) -> Option<String> {
    let seed = a.long(0);
    Some(match name {
        "random_legacy" => sequence(
            seed,
            RandomGenerator::Legacy(LegacyRand::from_seed(seed as u64)),
        ),
        "random_xoroshiro" => sequence(
            seed,
            RandomGenerator::Xoroshiro(Xoroshiro::from_seed(seed as u64)),
        ),
        "random_worldgen" => sequence(
            seed,
            RandomGenerator::Worldgen(WorldgenRandom::from_seed(seed as u64)),
        ),
        "decoration_seed" => (WorldgenRandom::get_population_seed(seed as u64, a.int(1), a.int(2))
            as i64)
            .to_string(),
        "feature_seed" => {
            let seed = get_decorator_seed(seed as u64, a.long(1) as u64, a.long(2) as u64);
            WorldgenRandom::from_seed(seed).next_i64().to_string()
        }
        "large_feature_seed" => {
            let seed = get_large_feature_seed(seed as u64, a.int(1), a.int(2));
            LegacyRand::from_seed(seed).next_i64().to_string()
        }
        "large_feature_with_salt" => {
            let seed = get_large_feature_with_salt(seed, a.int(1), a.int(2), a.int(3));
            LegacyRand::from_seed(seed).next_i64().to_string()
        }
        "slime_chunk" => {
            let seed = seed_slime_chunk(a.int(0), a.int(1), a.long(2) as u64, a.long(3) as u64);
            LegacyRand::from_seed(seed).next_bounded_i32(10).to_string()
        }
        _ => return None,
    })
}

fn space_answer(name: &str, a: &Args) -> Option<String> {
    let (x, y, z) = (a.int(0), a.int(1), a.int(2));
    let pos = BlockPos::new(x, y, z);
    Some(match name {
        "direction_from_rotation" => {
            vector_text(&Vector3::direction_from_rotation(a.float(0), a.float(1)))
        }
        "view_vector" => vector_text(&Vector3::view_vector(a.float(0), a.float(1))),
        "normalize" => vector_text(&vector(a, 0).normalize()),
        "nearest_direction" => BlockDirection::get_nearest(a.double(0), a.double(1), a.double(2))
            .to_index()
            .to_string(),
        "position_seed" => hash_block_pos(x, y, z).to_string(),
        "block_pos_long" => pos.as_long().to_string(),
        "section_relative" => pack_local_chunk_section(&pos).to_string(),
        "section_long" => packed_chunk_pos(&Vector3::new(x, y, z)).to_string(),
        "chunk_pos" => {
            let chunk = pos.chunk_position();
            format!("{} {}", chunk.x, chunk.y)
        }
        "box_intersects" => sorted_box(a, 0).intersects(&sorted_box(a, 6)).to_string(),
        "box_clip" => sorted_box(a, 0)
            .clip(vector(a, 6), vector(a, 9))
            .map_or_else(|| "-".to_owned(), |hit| vector_text(&hit)),
        "box_distance" => double(sorted_box(a, 0).squared_magnitude(vector(a, 6))),
        "box_collide" => {
            let axis = [Axis::X, Axis::Y, Axis::Z][a.int(0) as usize];
            let (distance, _) =
                sorted_box(a, 1).collide_along(axis, &[sorted_box(a, 7)], a.double(13));
            double(distance)
        }
        _ => return None,
    })
}
