use std::cell::RefCell;

use pumpkin_util::math::{square_f64, vector3::Vector3};

use super::biome_coords;
use crate::chunk::palette::BiomePalette;

/// The biomes a chunk holds.
#[derive(Clone, Copy, Default)]
pub struct BiomeSet([u64; 4]);

impl BiomeSet {
    pub const fn insert(&mut self, id: u8) {
        self.0[(id >> 6) as usize] |= 1 << (id & 63);
    }

    pub const fn merge(&mut self, other: Self) {
        let mut word = 0;
        while word < self.0.len() {
            self.0[word] |= other.0[word];
            word += 1;
        }
    }

    /// Adds every biome of a section.
    pub fn insert_section(&mut self, section: &BiomePalette) {
        let _ = section.contains_matching(|id| {
            self.insert(id);
            false
        });
    }

    #[must_use]
    pub const fn contains(&self, id: u8) -> bool {
        self.0[(id >> 6) as usize] & (1 << (id & 63)) != 0
    }

    /// The only biome of the set, if it has just one.
    #[must_use]
    pub fn single(&self) -> Option<u8> {
        let mut ids = self.iter();
        let first = ids.next()?;
        ids.next().is_none().then_some(first)
    }

    pub fn iter(&self) -> impl Iterator<Item = u8> + '_ {
        (0..=u8::MAX).filter(|&id| self.contains(id))
    }
}

/// Vanilla's `CachedChunkBiomeResolver`: the noise biomes (4x4x4 cells) of a chunk and one cell
/// around it, zoomed to the biome of every block.
pub struct ChunkBiomeUpscaler {
    noise_biomes: Vec<u8>,
    /// The cell range each axis covers starts one cell before the chunk.
    size_y: usize,
    min_quart: Vector3<i32>,
    seed: i64,
}

impl ChunkBiomeUpscaler {
    const SIZE: usize = 6;

    /// `noise_biome` is asked for cells up to one outside the chunk on every axis; it clamps y.
    pub fn new(
        chunk_x: i32,
        chunk_z: i32,
        bottom_y: i32,
        section_count: usize,
        seed: i64,
        mut noise_biome: impl FnMut(i32, i32, i32) -> u8,
    ) -> Self {
        let min_quart = Vector3::new(
            (chunk_x << 2) - 1,
            biome_coords::from_block(bottom_y) - 1,
            (chunk_z << 2) - 1,
        );
        let size_y = section_count * 4 + 2;
        let mut noise_biomes = Vec::with_capacity(Self::SIZE * Self::SIZE * size_y);
        for x in 0..Self::SIZE as i32 {
            for z in 0..Self::SIZE as i32 {
                for y in 0..size_y as i32 {
                    noise_biomes.push(noise_biome(
                        min_quart.x + x,
                        min_quart.y + y,
                        min_quart.z + z,
                    ));
                }
            }
        }
        Self {
            noise_biomes,
            size_y,
            min_quart,
            seed,
        }
    }

    fn noise_biome(&self, x: usize, y: usize, z: usize) -> u8 {
        self.noise_biomes[(x * Self::SIZE + z) * self.size_y + y]
    }

    /// The biomes of every block in the section at `index` from the bottom.
    #[must_use]
    pub fn section(&self, index: usize) -> BiomePalette {
        let min_quart_y = index * 4;
        let first = self.noise_biome(0, min_quart_y, 0);
        let uniform = (0..Self::SIZE).all(|x| {
            (0..Self::SIZE)
                .all(|z| (0..Self::SIZE).all(|y| self.noise_biome(x, min_quart_y + y, z) == first))
        });
        if uniform {
            return BiomePalette::Homogeneous(first);
        }

        // Between eight equal cells the zoom cannot pick anything else, so only the others are
        // looked up block by block.
        let mut uniform_cells = [[[None; 5]; 5]; 5];
        for (x, plane) in uniform_cells.iter_mut().enumerate() {
            for (y, row) in plane.iter_mut().enumerate() {
                for (z, cell) in row.iter_mut().enumerate() {
                    let biome = self.noise_biome(x, min_quart_y + y, z);
                    let same = (0..8).all(|corner| {
                        self.noise_biome(
                            x + (corner >> 2),
                            min_quart_y + y + ((corner >> 1) & 1),
                            z + (corner & 1),
                        ) == biome
                    });
                    *cell = same.then_some(biome);
                }
            }
        }
        BiomePalette::from_fn(|x, y, z| {
            uniform_cells[(x + 2) >> 2][(y + 2) >> 2][(z + 2) >> 2]
                .unwrap_or_else(|| self.block_biome(min_quart_y, x, y, z))
        })
    }

    fn block_biome(&self, min_quart_y: usize, x: usize, y: usize, z: usize) -> u8 {
        let (abs_x, abs_y, abs_z) = (x + 2, y + 2, z + 2);
        let (cell_x, cell_y, cell_z) = (abs_x >> 2, min_quart_y + (abs_y >> 2), abs_z >> 2);
        let offsets = cell_offsets(
            self.seed,
            self.min_quart.x + cell_x as i32,
            self.min_quart.y + cell_y as i32,
            self.min_quart.z + cell_z as i32,
        );
        let fract = |abs: usize, far: usize| (abs & 3) as f64 / 4.0 - far as f64;
        let mut best = 0;
        let mut best_score = f64::INFINITY;
        for (corner, offset) in offsets.iter().enumerate() {
            let score = square_f64(fract(abs_x, corner >> 2) + offset[0])
                + square_f64(fract(abs_y, (corner >> 1) & 1) + offset[1])
                + square_f64(fract(abs_z, corner & 1) + offset[2]);
            if best_score > score {
                best_score = score;
                best = corner;
            }
        }
        self.noise_biome(
            cell_x + (best >> 2),
            cell_y + ((best >> 1) & 1),
            cell_z + (best & 1),
        )
    }
}

// This blends biome boundaries, returning which biome to populate the surface on based on the seed
#[must_use]
pub fn get_biome_blend(
    bottom_y: i16,
    height: u16,
    seed: i64,
    x: i32,
    y: i32,
    z: i32,
) -> Vector3<i32> {
    // This is the "left" side of the biome boundary
    let offset_x = x - 2;
    let offset_y = y - 2;
    let offset_z = z - 2;
    let biome_x = biome_coords::from_block(offset_x);
    let biome_y = biome_coords::from_block(offset_y);
    let biome_z = biome_coords::from_block(offset_z);
    // &'ing 3 gives values of 0-3, it is also the data we removed when converting to biome coords
    // This is effectively "quarters" into the biome
    // Original was "/ 4.0" but we use "* 0.25" as multiplication can be faster
    let quarters_x = (offset_x & 0b11) as f64 * 0.25;
    let quarters_y = (offset_y & 0b11) as f64 * 0.25;
    let quarters_z = (offset_z & 0b11) as f64 * 0.25;

    let offsets = cell_offsets(seed, biome_x, biome_y, biome_z);
    let mut best_permutation = 0;
    let mut best_score = f64::INFINITY;
    for (permutation, offset) in offsets.iter().enumerate() {
        let shifted_quarters_x = if (permutation & 0b100) == 0 {
            quarters_x
        } else {
            quarters_x - 1.0
        };
        let shifted_quarters_y = if (permutation & 0b010) == 0 {
            quarters_y
        } else {
            quarters_y - 1.0
        };
        let shifted_quarters_z = if (permutation & 0b001) == 0 {
            quarters_z
        } else {
            quarters_z - 1.0
        };

        let permutation_score = score_offset(
            offset,
            shifted_quarters_x,
            shifted_quarters_y,
            shifted_quarters_z,
        );

        if best_score > permutation_score {
            best_score = permutation_score;
            best_permutation = permutation;
        }
    }

    // Now check if we want to use the "left" side or the "right" side
    let biome_x = if (best_permutation & 0b100) == 0 {
        biome_x
    } else {
        biome_x + 1
    };
    let biome_y = if (best_permutation & 0b010) == 0 {
        biome_y
    } else {
        biome_y + 1
    };
    let biome_z = if (best_permutation & 0b001) == 0 {
        biome_z
    } else {
        biome_z + 1
    };

    // Java's `getBiomeForNoiseGen`
    let bottom_y = bottom_y as i32;
    let biome_bottom = biome_coords::from_block(bottom_y);
    let biome_top = biome_bottom + biome_coords::from_block(height as i32) - 1;
    let biome_y = biome_y.clamp(biome_bottom, biome_top);

    Vector3::new(biome_x, biome_y, biome_z)
}

type CellOffsets = [[f64; 3]; 8];
type CellKey = (i64, i32, i32, i32);

thread_local! {
    static LAST_CELL_OFFSETS: RefCell<Option<(CellKey, CellOffsets)>> =
        const { RefCell::new(None) };
}

// A column scan asks for the same biome cell four times in a row, so the corner offsets are reused.
fn cell_offsets(seed: i64, x: i32, y: i32, z: i32) -> CellOffsets {
    let key = (seed, x, y, z);
    LAST_CELL_OFFSETS.with_borrow_mut(|last| {
        if let Some((last_key, prev_offsets)) = last {
            if *last_key == key {
                return *prev_offsets;
            }
            if *last_key == (seed, x, y + 1, z) {
                let mut offsets = [[0.0; 3]; 8];
                for permutation in 0..8 {
                    if (permutation & 0b010) != 0 {
                        offsets[permutation] = prev_offsets[permutation & !0b010];
                    } else {
                        let shifted_x = if (permutation & 0b100) == 0 { x } else { x + 1 };
                        let shifted_z = if (permutation & 0b001) == 0 { z } else { z + 1 };
                        offsets[permutation] = corner_offset(seed, shifted_x, y, shifted_z);
                    }
                }
                *last = Some((key, offsets));
                return offsets;
            }
        }
        let mut offsets = [[0.0; 3]; 8];
        for (permutation, offset) in offsets.iter_mut().enumerate() {
            let shifted_x = if (permutation & 0b100) == 0 { x } else { x + 1 };
            let shifted_y = if (permutation & 0b010) == 0 { y } else { y + 1 };
            let shifted_z = if (permutation & 0b001) == 0 { z } else { z + 1 };
            *offset = corner_offset(seed, shifted_x, shifted_y, shifted_z);
        }
        *last = Some((key, offsets));
        offsets
    })
}

// A random offset (+/- 0.0-0.8ish) for one corner of a biome cell
const fn corner_offset(seed: i64, x: i32, y: i32, z: i32) -> [f64; 3] {
    let mix = salt_mix(seed, x as i64);
    let mix = salt_mix(mix, y as i64);
    let mix = salt_mix(mix, z as i64);
    let mix = salt_mix(mix, x as i64);
    let mix = salt_mix(mix, y as i64);
    let mix = salt_mix(mix, z as i64);
    let offset_x = scale_mix(mix);
    let mix = salt_mix(mix, seed);
    let offset_y = scale_mix(mix);
    let mix = salt_mix(mix, seed);
    let offset_z = scale_mix(mix);
    [offset_x, offset_y, offset_z]
}

// The hypotenuse squared of the quarters plus the corner's offset
const fn score_offset(offset: &[f64; 3], x_part: f64, y_part: f64, z_part: f64) -> f64 {
    square_f64(z_part + offset[2]) + square_f64(y_part + offset[1]) + square_f64(x_part + offset[0])
}

#[cfg(test)]
const fn score_permutation(
    seed: i64,
    x: i32,
    y: i32,
    z: i32,
    x_part: f64,
    y_part: f64,
    z_part: f64,
) -> f64 {
    score_offset(&corner_offset(seed, x, y, z), x_part, y_part, z_part)
}

#[inline]
#[must_use]
pub const fn scale_mix(l: i64) -> f64 {
    // Shifting and then masking with 1023 (1024 - 1)
    // This is mathematically identical to floor_mod(l >> 24, 1024)
    // but executes in a single CPU cycle.
    let d = ((l >> 24) & 1023) as f64 / 1024.0;

    (d - 0.5) * 0.9
}

#[inline]
const fn salt_mix(seed: i64, salt: i64) -> i64 {
    let mixed_seed = seed.wrapping_mul(
        seed.wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407),
    );
    mixed_seed.wrapping_add(salt)
}

#[cfg(test)]
mod test {
    use pumpkin_util::math::vector3::Vector3;

    /// The whole-chunk upscale must give every block what the zoom gives it alone.
    #[test]
    fn upscale_matches_the_biome_zoom() {
        let seed = hash_seed(42);
        let (chunk_x, chunk_z) = (-3, 7);
        let noise_biome =
            |x: i32, y: i32, z: i32| ((x * 31 + y.clamp(-16, 79) * 17 + z * 7) >> 2) as u8 & 3;
        let upscaler = ChunkBiomeUpscaler::new(chunk_x, chunk_z, -64, 24, seed, noise_biome);
        for section in [0, 11, 23] {
            let biomes = upscaler.section(section);
            for (x, y, z) in (0..4096).map(|i| (i >> 8, (i >> 4) & 15, i & 15)) {
                let cell = get_biome_blend(
                    -64,
                    384,
                    seed,
                    chunk_x * 16 + x as i32,
                    section as i32 * 16 - 64 + y as i32,
                    chunk_z * 16 + z as i32,
                );
                assert_eq!(
                    biomes.get(x, y, z),
                    noise_biome(cell.x, cell.y, cell.z),
                    "section {section} at {x} {y} {z}"
                );
            }
        }
    }

    use crate::{
        biome::hash_seed,
        generation::biome::{ChunkBiomeUpscaler, get_biome_blend, scale_mix, score_permutation},
    };

    use super::salt_mix;

    #[test]
    fn mix_seed() {
        let seed = salt_mix(12345678, 12345678);
        assert_eq!(seed, 2937271135939595220);
    }

    #[test]
    fn permutation() {
        let seed = hash_seed(0);
        let score = score_permutation(seed, 123, 456, 456, 0.25, 0.5, 0.75);
        assert_eq!(score, 1.276986312866211);
    }

    #[test]
    fn biome_blend() {
        let biome_pos = get_biome_blend(-64, 384, 1234567890, 123, 123, 123);
        assert_eq!(biome_pos, Vector3::new(31, 30, 30));
    }

    #[test]
    fn scale() {
        let seed = scale_mix(12345678);
        assert_eq!(seed, -0.45);
    }

    #[test]
    fn chunk_wide_blend() {
        let data: Vec<(i32, i32, i32, i32, i32, i32)> =
            include_json!("../../../../assets/tests/biome_mixer.json");

        let seed = hash_seed((-777i64) as u64);
        for (i, (x, y, z, result_x, result_y, result_z)) in data.into_iter().enumerate() {
            let result = get_biome_blend(i16::MIN, u16::MAX, seed, x, y, z);
            let expected = Vector3::new(result_x, result_y, result_z);
            assert_eq!(
                result, expected,
                "Expected: {expected:?}, was: {result:?} ({i})"
            );
        }
    }
}
