use pumpkin_data::{
    Block, BlockState, BlockStateId,
    chunk::{Biome, DoublePerlinNoiseParameters},
};
use pumpkin_util::{
    math::vector3::Vector3,
    random::{
        RandomImpl,
        xoroshiro128::{Xoroshiro, XoroshiroSplitter},
    },
};

use crate::{
    ProtoChunk,
    generation::noise::{
        WATER_BLOCK, perlin::DoublePerlinNoiseSampler,
        router::proto_noise_router::DoublePerlinNoiseBuilder,
    },
};

pub struct SurfaceTerrainBuilder {
    // Badlands stuff
    terracotta_bands: Box<[BlockStateId]>,
    terracotta_bands_offset_noise: DoublePerlinNoiseSampler,
    badlands_pillar_noise: DoublePerlinNoiseSampler,
    badlands_surface_noise: DoublePerlinNoiseSampler,
    badlands_pillar_roof_noise: DoublePerlinNoiseSampler,
    // Iceberg stuff
    iceberg_pillar_noise: DoublePerlinNoiseSampler,
    iceberg_pillar_roof_noise: DoublePerlinNoiseSampler,
    iceberg_surface_noise: DoublePerlinNoiseSampler,
}

impl SurfaceTerrainBuilder {
    pub fn new(random_deriver: &XoroshiroSplitter) -> Self {
        Self {
            terracotta_bands: Self::create_terracotta_bands(
                random_deriver.split_string("minecraft:clay_bands"),
            ),
            terracotta_bands_offset_noise: DoublePerlinNoiseBuilder::get_noise_sampler_for_id(
                random_deriver,
                &DoublePerlinNoiseParameters::CLAY_BANDS_OFFSET,
            ),
            badlands_pillar_noise: DoublePerlinNoiseBuilder::get_noise_sampler_for_id(
                random_deriver,
                &DoublePerlinNoiseParameters::BADLANDS_PILLAR,
            ),
            badlands_surface_noise: DoublePerlinNoiseBuilder::get_noise_sampler_for_id(
                random_deriver,
                &DoublePerlinNoiseParameters::BADLANDS_SURFACE,
            ),
            badlands_pillar_roof_noise: DoublePerlinNoiseBuilder::get_noise_sampler_for_id(
                random_deriver,
                &DoublePerlinNoiseParameters::BADLANDS_PILLAR_ROOF,
            ),
            iceberg_pillar_noise: DoublePerlinNoiseBuilder::get_noise_sampler_for_id(
                random_deriver,
                &DoublePerlinNoiseParameters::ICEBERG_PILLAR,
            ),
            iceberg_pillar_roof_noise: DoublePerlinNoiseBuilder::get_noise_sampler_for_id(
                random_deriver,
                &DoublePerlinNoiseParameters::ICEBERG_PILLAR_ROOF,
            ),
            iceberg_surface_noise: DoublePerlinNoiseBuilder::get_noise_sampler_for_id(
                random_deriver,
                &DoublePerlinNoiseParameters::ICEBERG_SURFACE,
            ),
        }
    }

    const ORANGE_TERRACOTTA: BlockStateId = Block::ORANGE_TERRACOTTA.default_state.id;
    const YELLOW_TERRACOTTA: BlockStateId = Block::YELLOW_TERRACOTTA.default_state.id;
    const BROWN_TERRACOTTA: BlockStateId = Block::BROWN_TERRACOTTA.default_state.id;
    const RED_TERRACOTTA: BlockStateId = Block::RED_TERRACOTTA.default_state.id;
    const WHITE_TERRACOTTA: BlockStateId = Block::WHITE_TERRACOTTA.default_state.id;
    const LIGHT_GRAY_TERRACOTTA: BlockStateId = Block::LIGHT_GRAY_TERRACOTTA.default_state.id;
    const TERRACOTTA: BlockStateId = Block::TERRACOTTA.default_state.id;

    fn create_terracotta_bands(mut random: Xoroshiro) -> Box<[BlockStateId]> {
        let mut block_states = [Self::TERRACOTTA; 192];

        let mut i = 0;
        while i < block_states.len() {
            i += random.next_bounded_i32(5) as usize + 1;
            if i >= block_states.len() {
                break;
            }
            block_states[i] = Self::ORANGE_TERRACOTTA;
            i += 1;
        }

        Self::add_terracotta_bands(&mut random, &mut block_states, 1, Self::YELLOW_TERRACOTTA);
        Self::add_terracotta_bands(&mut random, &mut block_states, 2, Self::BROWN_TERRACOTTA);
        Self::add_terracotta_bands(&mut random, &mut block_states, 1, Self::RED_TERRACOTTA);

        let band_count = random.next_inbetween_i32(9, 15);
        let mut current_band = 0;
        let mut index = 0;

        while current_band < band_count && index < block_states.len() {
            block_states[index] = Self::WHITE_TERRACOTTA;

            if index > 1 && random.next_bool() {
                block_states[index - 1] = Self::LIGHT_GRAY_TERRACOTTA;
            }

            if index + 1 < block_states.len() && random.next_bool() {
                block_states[index + 1] = Self::LIGHT_GRAY_TERRACOTTA;
            }

            index += random.next_bounded_i32(16) as usize + 4;
            current_band += 1;
        }

        Box::new(block_states)
    }

    fn add_terracotta_bands(
        random: &mut Xoroshiro,
        terracotta_bands: &mut [BlockStateId],
        min_band_size: i32,
        state: BlockStateId,
    ) {
        let band_count = random.next_inbetween_i32(6, 15);

        for _ in 0..band_count {
            let band_width = min_band_size + random.next_bounded_i32(3);
            let start_index = random.next_bounded_i32(terracotta_bands.len() as i32);

            for m in 0..band_width {
                if (start_index + m < terracotta_bands.len() as i32) && (m < band_width) {
                    terracotta_bands[(start_index + m) as usize] = state;
                } else {
                    break; // Stop if we reach the end of the array
                }
            }
        }
    }

    /// Vanilla's `SurfaceExtensions.extendErodedBadlands`, on a column that still holds only
    /// what the noise placed.
    pub fn place_badlands_pillar(
        &self,
        chunk: &mut ProtoChunk,
        global_x: i32,
        global_z: i32,
        surface_y: i32,
    ) {
        let surface_noise = (f64::from(self.badlands_surface_noise.sample(
            global_x as f64,
            0.0,
            global_z as f64,
        )) * 8.25)
            .abs();
        let pillar_noise = f64::from(
            self.badlands_pillar_noise
                .sample(global_x as f64 * 0.2, 0.0, global_z as f64 * 0.2)
                * 15.0,
        );

        let threshold = surface_noise.min(pillar_noise);

        if threshold > 0.0 {
            let pillar_roof_noise = (f64::from(self.badlands_pillar_roof_noise.sample(
                global_x as f64 * 0.75,
                0.0,
                global_z as f64 * 0.75,
            )) * 1.5)
                .abs();

            let scaled_threshold = threshold * threshold * 2.5;
            let transformed_roof = (pillar_roof_noise * 50.0).ceil() + 24.0;
            let elevation = 64.0 + scaled_threshold.min(transformed_roof);
            let max_y =
                i32::from(chunk.generation_bottom_y()) + i32::from(chunk.generation_height()) - 1;
            let elevation_y = (elevation.floor() as i32).min(max_y);
            if surface_y <= elevation_y {
                for y in (chunk.bottom_y() as i32..=elevation_y).rev() {
                    let pos = Vector3::new(global_x, y, global_z);
                    let block_id = chunk.get_block_state(&pos).to_block_id();
                    if block_id == chunk.default_block.id.to_block_id() {
                        break;
                    }

                    if block_id == Block::WATER {
                        return;
                    }
                }

                for y in (chunk.bottom_y() as i32..=elevation_y).rev() {
                    let pos = Vector3::new(global_x, y, global_z);
                    let block_state = chunk.get_block_state(&pos).to_state();
                    if !block_state.is_air() {
                        break;
                    }

                    let default_block = &chunk.default_block;
                    chunk.set_block_state(global_x, y, global_z, default_block);
                }
            }
        }
    }

    const SNOW_BLOCK: Block = Block::SNOW_BLOCK;
    const PACKED_ICE: Block = Block::PACKED_ICE;

    /// Vanilla's `SurfaceExtensions.extendFrozenOcean`; `is_carved` tells which blocks of the
    /// column a carver took out, those stay as they are.
    #[expect(clippy::too_many_arguments)]
    pub fn place_iceberg(
        &self,
        chunk: &mut ProtoChunk,
        biome: &Biome,
        x: i32,
        z: i32,
        estimated_surface_y: i32,
        initial_height: i32,
        sea_level: i32,
        random_deriver: &XoroshiroSplitter,
        is_carved: impl Fn(i32) -> bool,
    ) {
        let (block_x, block_z) = (f64::from(x), f64::from(z));
        let surface_noise =
            (f64::from(self.iceberg_surface_noise.sample(block_x, 0.0, block_z)) * 8.25).abs();
        let pillar_noise = f64::from(
            self.iceberg_pillar_noise
                .sample(block_x * 1.28, 0.0, block_z * 1.28)
                * 15.0,
        );
        let iceberg = surface_noise.min(pillar_noise);
        if iceberg <= 1.8 {
            return;
        }

        let roof_noise = (f64::from(self.iceberg_pillar_roof_noise.sample(
            block_x * 1.17,
            0.0,
            block_z * 1.17,
        )) * 1.5)
            .abs();
        let mut top = (iceberg * iceberg * 1.2).min((roof_noise * 40.0).ceil() + 14.0);
        // Vanilla's `Biome.shouldMeltFrozenOceanIcebergSlightly`.
        let temperature = biome
            .weather
            .compute_temperature(block_x, sea_level, block_z, sea_level);
        if temperature > 0.1f32 {
            top -= 2.0;
        }
        if top <= 2.0 {
            return;
        }

        let extension_bottom = (f64::from(sea_level) - top - 7.0) as i32;
        let extension_top = (top + f64::from(sea_level)) as i32;

        let mut random = random_deriver.split_pos(x, 0, z);
        let max_snow_depth = 2 + random.next_bounded_i32(4);
        let min_snow_height = sea_level + 18 + random.next_bounded_i32(10);
        let mut snow_depth = 0;

        let generation_bottom_y = i32::from(chunk.generation_bottom_y());
        let generation_range =
            generation_bottom_y..generation_bottom_y + i32::from(chunk.generation_height());
        for y in (estimated_surface_y..=initial_height.max(extension_top + 1)).rev() {
            let block_state = chunk.get_block_state(&Vector3::new(x, y, z));
            if (block_state.to_state().is_air() && y < extension_top && random.next_f64() > 0.01)
                || (block_state.to_block_id() == WATER_BLOCK
                    && y > extension_bottom
                    && y < sea_level
                    && random.next_f64() > 0.15)
            {
                let state = if snow_depth <= max_snow_depth && y > min_snow_height {
                    snow_depth += 1;
                    Self::SNOW_BLOCK.default_state
                } else {
                    Self::PACKED_ICE.default_state
                };
                if generation_range.contains(&y) && !is_carved(y) {
                    chunk.set_block_state(x, y, z, state);
                }
            }
        }
    }

    pub fn get_terracotta_block(&self, x: i32, y: i32, z: i32) -> &'static BlockState {
        let offset = (self
            .terracotta_bands_offset_noise
            .sample(x as f64, 0.0, z as f64)
            * 4.0)
            .round() as i32;
        let band_index = (y + offset).rem_euclid(self.terracotta_bands.len() as i32) as usize;
        self.terracotta_bands[band_index].to_state()
    }
}
