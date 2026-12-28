use crate::generation::structure::placement::GlobalStructureCache;
use std::sync::{Arc, LazyLock, Mutex};

use pumpkin_data::block_properties::is_air;
use pumpkin_data::chunk::DoublePerlinNoiseParameters;
use pumpkin_data::fluid::{Fluid, FluidState};
use pumpkin_data::structures::{
    Structure, StructureKeys, StructurePlacementType, StructureSet, WeightedEntry,
};
use pumpkin_data::{Block, BlockState, block_properties::blocks_movement, chunk::Biome};
use pumpkin_data::{BlockId, BlockStateId, tag};
use pumpkin_util::random::xoroshiro128::XoroshiroSplitter;
use pumpkin_util::random::{RandomImpl, get_large_feature_seed, legacy_rand::LegacyRand};
use pumpkin_util::{
    HeightMap,
    math::{block_box::BlockBox, position::BlockPos, vector3::Vector3},
    random::{RandomGenerator, get_decorator_seed, worldgen_random::WorldgenRandom},
};
use rustc_hash::FxHashMap;

use super::{
    GlobalRandomConfig, biome_coords,
    blender::{Blender, BlenderImpl},
    feature::placed_features::PLACED_FEATURES,
    feature_order::select_features,
    noise::router::{
        multi_noise_sampler::MultiNoiseSampler, proto_noise_router::DoublePerlinNoiseBuilder,
        surface_height_sampler::SurfaceHeightEstimateSampler,
    },
    positions::chunk_pos::{start_block_x, start_block_z},
    section_coords,
    surface::{
        MaterialRuleContext, VeinContext, estimate_surface_height, terrain::SurfaceTerrainBuilder,
    },
};
use crate::biome::BiomeSupplier;
use crate::chunk::format::LightContainer;
use crate::chunk::palette::{BiomePalette, BlockPalette};
use crate::chunk::{ChunkData, ChunkHeightmapType, ChunkLight};
use crate::chunk_system::{StagedChunkEnum, generation_cache::SurfaceBiomeNeighborhood};
use crate::generation::biome::BiomeSet;
use crate::generation::height_limit::HeightLimitView;
use crate::generation::noise::aquifer_sampler::{FluidLevel, FluidLevelSamplerImpl};
use crate::generation::noise::perlin::DoublePerlinNoiseSampler;
use crate::generation::noise::router::{
    chunk_noise_router::ChunkVeinRouter,
    density_volume::{DensityBuffer, DensityVolume},
    surface_height_sampler::SurfaceHeightSamplerBuilderOptions,
};
use crate::generation::noise::{CHUNK_DIM, ChunkNoiseGenerator};
use crate::generation::section_coords::section_to_block;
use crate::generation::structure::lazily_generate_structure;
use crate::generation::structure::placement::should_generate_structure;
use crate::generation::structure::reference_order::vanilla_reference_order;
use crate::generation::structure::structures::{
    StructureGeneratorContext, StructureInstance, StructurePiecesCollector, StructurePosition,
    create_chunk_random,
};
use crate::generation::surface::rule::try_apply_material_rule;
use crate::{
    chunk::CHUNK_AREA,
    generation::{biome, positions::chunk_pos},
    world::{BlockAccessor, WorldPortalExt},
};
use pumpkin_nbt::compound::NbtCompound;

use crate::generation::structure::template::BlockPlacer;
use crate::tick::{ScheduledTick, TickPriority};

pub trait GenerationCache: HeightLimitView + BlockAccessor {
    fn get_center_chunk_mut(&mut self) -> &mut ProtoChunk;
    fn get_center_chunk(&self) -> &ProtoChunk;

    fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut ProtoChunk>;
    fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&ProtoChunk>;

    fn try_get_proto_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&ProtoChunk>;

    fn get_block_state(&self, pos: &Vector3<i32>) -> BlockStateId;
    fn get_fluid_and_fluid_state(&self, position: &Vector3<i32>) -> (&'static Fluid, FluidState);
    /// Sets the block and nothing else (vanilla's ore veins write this way, through
    /// `BulkSectionAccess`).
    fn set_block_state_raw(&mut self, pos: &Vector3<i32>, block_state: &BlockState);
    /// Vanilla's `WorldGenRegion.setBlock`: sets the block and marks the position the block asks
    /// post-processing for (`BlockBehaviour.getPostProcessPos`).
    fn set_block_state(&mut self, pos: &Vector3<i32>, block_state: &BlockState) {
        self.set_block_state_raw(pos, block_state);
        if let Some(nbt) =
            crate::generation::structure::template::dummy_block_entity(block_state, pos)
        {
            self.add_block_entity(pos, nbt);
        }
        if let Some(mark) = post_process_pos(block_state, pos) {
            self.mark_pos_for_post_processing(&mark);
        }
    }
    /// Marks a block of a chunk that is still generating for post-processing (vanilla
    /// `ChunkAccess.markPosForPostProcessing`); a full chunk ignores it, as in vanilla.
    fn mark_pos_for_post_processing(&mut self, pos: &Vector3<i32>) {
        if let Some(chunk) = self.get_chunk_mut(pos.x >> 4, pos.z >> 4) {
            chunk.mark_pos_for_post_processing(pos.x, pos.y, pos.z);
        }
    }
    /// Vanilla's `WorldGenRegion.scheduleTick` for a fluid: the tick waits in the chunk of the
    /// position until that chunk ticks, then runs `delay` ticks later.
    fn schedule_fluid_tick_at(&mut self, pos: &Vector3<i32>, fluid: &'static Fluid, delay: u8) {
        if let Some(chunk) = self.get_chunk_mut(pos.x >> 4, pos.z >> 4) {
            chunk.schedule_fluid_tick(pos.x, pos.y, pos.z, fluid, delay);
        }
    }
    /// [`Self::schedule_fluid_tick_at`] for a block.
    fn schedule_block_tick_at(&mut self, pos: &Vector3<i32>, block: &'static Block, delay: u8) {
        if let Some(chunk) = self.get_chunk_mut(pos.x >> 4, pos.z >> 4) {
            chunk.schedule_block_tick(pos.x, pos.y, pos.z, block, delay);
        }
    }
    /// Vanilla's `Feature.markAboveForPostProcessing`: the up to two blocks above that are not
    /// air, so what stands on a replaced block checks it can stay.
    fn mark_above_for_post_processing(&mut self, pos: &Vector3<i32>) {
        for dy in 1..=2 {
            let above = Vector3::new(pos.x, pos.y + dy, pos.z);
            if GenerationCache::get_block_state(self, &above)
                .to_state()
                .is_air()
            {
                return;
            }
            self.mark_pos_for_post_processing(&above);
        }
    }

    /// Vanilla `LevelWriter.destroyBlock(pos, true)`: a chunk that still generates only loses the
    /// block; the running world also drops it.
    fn destroy_block(&mut self, pos: &Vector3<i32>) {
        let state_id = GenerationCache::get_block_state(self, pos);
        if !state_id.to_state().is_air() {
            let left = Fluid::fluid_state_of(state_id).1.block_state_id;
            self.set_block_state(pos, left.to_state());
        }
    }

    fn add_block_entity(&mut self, pos: &Vector3<i32>, nbt: NbtCompound);
    fn top_motion_blocking_block_height_exclusive(&self, x: i32, z: i32) -> i32;
    fn top_motion_blocking_block_no_leaves_height_exclusive(&self, x: i32, z: i32) -> i32;
    fn get_top_y(&self, heightmap: &HeightMap, x: i32, z: i32) -> i32;
    fn top_block_height_exclusive(&self, x: i32, z: i32) -> i32;
    fn ocean_floor_height_exclusive(&self, x: i32, z: i32) -> i32;
    fn top_block_wg_height_exclusive(&self, x: i32, z: i32) -> i32 {
        self.get_top_y(&HeightMap::WorldSurfaceWg, x, z)
    }
    fn ocean_floor_wg_height_exclusive(&self, x: i32, z: i32) -> i32 {
        self.get_top_y(&HeightMap::OceanFloorWg, x, z)
    }
    fn is_air(&self, local_pos: &Vector3<i32>) -> bool;
    fn get_biome_for_terrain_gen(&self, x: i32, y: i32, z: i32) -> &'static Biome;
    fn get_blending_data(
        &self,
        chunk_x: i32,
        chunk_z: i32,
    ) -> Option<&crate::generation::blender::blending_data::BlendingData>;
    fn get_sea_level(&self) -> i32 {
        self.get_center_chunk().get_sea_level()
    }
    /// The world seed, vanilla `WorldGenLevel.getSeed()`.
    fn seed(&self) -> u64 {
        self.get_center_chunk().seed()
    }
}

/// Vanilla's `DimensionType.WAY_BELOW_MIN_Y`.
const WAY_BELOW_MIN_Y: i32 = -2032 << 4;

/// Vanilla's `BlockBehaviour.getPostProcessPos`: a mushroom checks it can stay where it was put,
/// magma and soul sand mark the block above, where a bubble column may start.
#[must_use]
pub fn post_process_pos(state: &BlockState, pos: &Vector3<i32>) -> Option<Vector3<i32>> {
    match state.id.to_block_id() {
        pumpkin_data::BlockId::BROWN_MUSHROOM | pumpkin_data::BlockId::RED_MUSHROOM => Some(*pos),
        pumpkin_data::BlockId::MAGMA_BLOCK | pumpkin_data::BlockId::SOUL_SAND => {
            Some(Vector3::new(pos.x, pos.y + 1, pos.z))
        }
        _ => None,
    }
}

pub struct StandardChunkFluidLevelSampler {
    top_fluid: FluidLevel,
    bottom_fluid: FluidLevel,
    bottom_y: i32,
}

impl StandardChunkFluidLevelSampler {
    #[must_use]
    pub fn new(top_fluid: FluidLevel, bottom_fluid: FluidLevel) -> Self {
        let bottom_y = top_fluid
            .max_y_exclusive()
            .min(bottom_fluid.max_y_exclusive());
        Self {
            top_fluid,
            bottom_fluid,
            bottom_y,
        }
    }
}

impl FluidLevelSamplerImpl for StandardChunkFluidLevelSampler {
    fn get_fluid_level(&self, _x: i32, y: i32, _z: i32) -> &FluidLevel {
        if y < self.bottom_y {
            &self.bottom_fluid
        } else {
            &self.top_fluid
        }
    }
}

/// Key a saved proto chunk's pending entity carries when it is to be finalized (byte 1).
/// Vanilla's `entities` has no such flag; the key is removed again on load.
pub(crate) const FINALIZE_SPAWN_KEY: &str = "pumpkin:finalize_spawn";

/// A structure start's pieces, shared by every chunk it reaches.
type SharedCollector = Arc<Mutex<StructurePiecesCollector>>;

pub struct ProtoChunk {
    pub x: i32,
    pub z: i32,
    pub default_block: &'static BlockState,
    biome_mixer_seed: i64,
    seed: u64,
    pub(crate) flat_block_map: Vec<BlockStateId>,
    /// Vanilla's noise biomes, one per 4x4x4 blocks.
    pub flat_biome_map: Box<[u8]>,
    /// The biome of every block, one palette per section; made from the noise biomes of the
    /// chunk and its neighbours before the surface is built.
    block_biomes: Option<Box<[BiomePalette]>>,
    pub flat_surface_height_map: [i16; CHUNK_AREA],
    pub flat_ocean_floor_height_map: [i16; CHUNK_AREA],
    pub flat_surface_wg_height_map: [i16; CHUNK_AREA],
    pub flat_ocean_floor_wg_height_map: [i16; CHUNK_AREA],
    pub flat_motion_blocking_height_map: [i16; CHUNK_AREA],
    pub flat_motion_blocking_no_leaves_height_map: [i16; CHUNK_AREA],
    pub(crate) structure_starts: FxHashMap<StructureKeys, StructureInstance>,
    pub(crate) structure_references: Vec<(StructureKeys, Arc<Mutex<StructurePiecesCollector>>)>,
    /// The chunks holding the starts in `structure_references`, vanilla's `References`.
    pub(crate) structure_reference_chunks: Vec<(StructureKeys, i32, i32)>,
    /// The `structures` tag a chunk saved at or after its features was loaded with: its starts
    /// and references no longer change, and a resume does not rebuild them.
    loaded_structures: Option<pumpkin_nbt::compound::NbtCompound>,

    height: u16,
    bottom_y: i16,
    generation_height: u16,
    generation_bottom_y: i16,
    sea_level: i32,
    pub stage: StagedChunkEnum,
    pub light: ChunkLight,
    pub blending_data: Option<crate::generation::blender::blending_data::BlendingData>,
    pub pending_block_entities: Vec<NbtCompound>,
    /// Structure entities with vanilla's `finalizeEntities` choice for each.
    pending_structure_entities: Vec<(NbtCompound, bool)>,
    pub fluid_ticks: Vec<ScheduledTick<&'static Fluid>>,
    pub block_ticks: Vec<ScheduledTick<&'static Block>>,
    /// Blocks marked for post-processing, per section from the bottom, packed like vanilla
    /// (`x | y << 4 | z << 8` within the section).
    pub post_processing: Vec<Vec<u16>>,
    pub(crate) surface_height_cache: FxHashMap<u64, i32>,
    pub(crate) aquifer_sampler:
        Option<Box<crate::generation::noise::aquifer_sampler::WorldAquiferSampler>>,
    /// Vanilla's `WorldGenRegion` random (`level.getRandom()`) while the chunk's structures and
    /// features are placed.
    pub region_random: Option<RandomGenerator>,
    /// The heightmaps of the neighbouring chunks while the chunk's structures are placed.
    region_heights: Option<Box<RegionHeights>>,
}

/// The heightmaps a chunk's structure pieces read: vanilla's pieces measure the ground beyond
/// their chunk through the `WorldGenRegion`, so the neighbours' heights are taken from the cache.
pub(crate) struct RegionHeights {
    center_x: i32,
    center_z: i32,
    /// Per chunk of the 3x3 neighbourhood (x-major, the centre unused), per heightmap in
    /// [`REGION_HEIGHTMAPS`] order, per column.
    chunks: Box<[[[i32; CHUNK_AREA]; 6]]>,
}

const REGION_HEIGHTMAPS: [HeightMap; 6] = [
    HeightMap::WorldSurfaceWg,
    HeightMap::WorldSurface,
    HeightMap::OceanFloorWg,
    HeightMap::OceanFloor,
    HeightMap::MotionBlocking,
    HeightMap::MotionBlockingNoLeaves,
];

impl RegionHeights {
    fn snapshot<T: GenerationCache>(cache: &T, center_x: i32, center_z: i32) -> Self {
        let mut chunks = vec![[[0; CHUNK_AREA]; 6]; 9].into_boxed_slice();
        for (index, heights) in chunks.iter_mut().enumerate() {
            let (dx, dz) = (index as i32 / 3 - 1, index as i32 % 3 - 1);
            if dx == 0 && dz == 0 {
                continue;
            }
            let (start_x, start_z) = ((center_x + dx) << 4, (center_z + dz) << 4);
            for (map, columns) in REGION_HEIGHTMAPS.iter().zip(heights.iter_mut()) {
                for local_x in 0..16 {
                    for local_z in 0..16 {
                        columns[ProtoChunk::local_position_to_height_map_index(local_x, local_z)] =
                            cache.get_top_y(map, start_x + local_x, start_z + local_z);
                    }
                }
            }
        }
        Self {
            center_x,
            center_z,
            chunks,
        }
    }

    fn get(&self, map: HeightMap, x: i32, z: i32) -> Option<i32> {
        let (dx, dz) = ((x >> 4) - self.center_x, (z >> 4) - self.center_z);
        if dx.abs() > 1 || dz.abs() > 1 || (dx == 0 && dz == 0) {
            return None;
        }
        let map_index = REGION_HEIGHTMAPS.iter().position(|m| *m == map)?;
        Some(
            self.chunks[((dx + 1) * 3 + dz + 1) as usize][map_index]
                [ProtoChunk::local_position_to_height_map_index(x & 15, z & 15)],
        )
    }
}

pub struct TerrainCache {
    pub terrain_builder: SurfaceTerrainBuilder,
    pub surface_noise: DoublePerlinNoiseSampler,
    pub secondary_noise: DoublePerlinNoiseSampler,
}

impl TerrainCache {
    #[must_use]
    pub fn from_random(random_config: &GlobalRandomConfig) -> Self {
        let random = &random_config.base_random_deriver;
        let terrain_builder = SurfaceTerrainBuilder::new(random);
        let surface_noise = DoublePerlinNoiseBuilder::get_noise_sampler(
            &random_config.base_random_deriver,
            random_config.legacy_random_source,
            random_config.seed,
            &DoublePerlinNoiseParameters::SURFACE,
        );
        let secondary_noise = DoublePerlinNoiseBuilder::get_noise_sampler(
            &random_config.base_random_deriver,
            random_config.legacy_random_source,
            random_config.seed,
            &DoublePerlinNoiseParameters::SURFACE_SECONDARY,
        );
        Self {
            terrain_builder,
            surface_noise,
            secondary_noise,
        }
    }
}

impl ProtoChunk {
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    #[must_use]
    pub const fn get_sea_level(&self) -> i32 {
        self.sea_level
    }

    #[cfg(test)]
    pub(crate) fn has_structure(&self, key: StructureKeys) -> bool {
        self.structure_starts.contains_key(&key)
            || self.structure_references.iter().any(|(k, _)| *k == key)
    }

    #[must_use]
    pub fn new(x: i32, z: i32, generator: &super::generator::WorldGenerator) -> Self {
        let dimension = generator.dimension();
        let height = dimension.height as u16;
        let bottom_y = dimension.min_y as i16;
        let section_count = (height as usize) / 16;

        let (generation_height, generation_bottom_y, sea_level) = match generator {
            super::generator::WorldGenerator::Noise(noise_gen) => {
                let shape = noise_gen
                    .settings
                    .shape
                    .trim_height(bottom_y, (dimension.min_y + dimension.height) as u16);
                (shape.height, shape.min_y, noise_gen.settings.sea_level)
            }
            super::generator::WorldGenerator::Flat(_)
            | super::generator::WorldGenerator::Custom(_) => (height, bottom_y, 63),
        };

        let default_block = match generator {
            super::generator::WorldGenerator::Noise(noise_gen) => noise_gen.default_block,
            super::generator::WorldGenerator::Flat(_) => Block::AIR.default_state,
            super::generator::WorldGenerator::Custom(custom_gen) => custom_gen.default_block(),
        };
        let biome_mixer_seed = match generator {
            super::generator::WorldGenerator::Noise(noise_gen) => noise_gen.biome_mixer_seed,
            super::generator::WorldGenerator::Flat(flat_gen) => {
                crate::biome::hash_seed(flat_gen.seed)
            }
            super::generator::WorldGenerator::Custom(custom_gen) => custom_gen.biome_mixer_seed(),
        };

        let default_heightmap = [bottom_y - 1; CHUNK_AREA];
        let unprimed_wg_heightmap = [i16::MIN; CHUNK_AREA];
        Self {
            x,
            z,
            default_block,
            biome_mixer_seed,
            seed: generator.seed(),
            flat_block_map: Vec::new(),
            flat_biome_map: vec![
                Biome::PLAINS.id;
                biome_coords::from_block(CHUNK_DIM as i32) as usize
                    * biome_coords::from_block(CHUNK_DIM as i32) as usize
                    * biome_coords::from_block(height as i32) as usize
            ]
            .into_boxed_slice(),
            block_biomes: None,
            flat_surface_height_map: default_heightmap,
            flat_ocean_floor_height_map: default_heightmap,
            flat_surface_wg_height_map: unprimed_wg_heightmap,
            flat_ocean_floor_wg_height_map: unprimed_wg_heightmap,
            flat_motion_blocking_height_map: default_heightmap,
            flat_motion_blocking_no_leaves_height_map: default_heightmap,
            structure_starts: FxHashMap::default(),
            structure_references: Vec::new(),
            structure_reference_chunks: Vec::new(),
            loaded_structures: None,
            height,
            bottom_y,
            generation_height,
            generation_bottom_y,
            sea_level,
            stage: StagedChunkEnum::Empty,
            light: ChunkLight {
                sky_light: (0..section_count)
                    .map(|_| LightContainer::new_empty(0))
                    .collect(),
                block_light: (0..section_count)
                    .map(|_| LightContainer::new_empty(0))
                    .collect(),
            },
            blending_data: None,
            pending_block_entities: Vec::new(),
            pending_structure_entities: Vec::new(),
            fluid_ticks: Vec::new(),
            block_ticks: Vec::new(),
            post_processing: vec![Vec::new(); section_count],
            surface_height_cache: FxHashMap::default(),
            aquifer_sampler: None,
            region_random: None,
            region_heights: None,
        }
    }

    #[must_use]
    #[expect(clippy::too_many_lines)]
    pub fn from_chunk_data(
        chunk_data: &ChunkData,
        generator: &super::generator::WorldGenerator,
    ) -> Self {
        let mut proto_chunk = Self::new(chunk_data.x, chunk_data.z, generator);

        proto_chunk.light = chunk_data
            .light_engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        proto_chunk
            .blending_data
            .clone_from(&chunk_data.blending_data);

        // A chunk saved after its terrain keeps its scheduled ticks and post-processing marks
        // until it is full; one saved before generates them again with its terrain.
        let terrain_done = StagedChunkEnum::from(chunk_data.status) >= StagedChunkEnum::Carvers;
        if terrain_done {
            proto_chunk.fluid_ticks = chunk_data.fluid_ticks.to_vec();
            proto_chunk.block_ticks = chunk_data.block_ticks.to_vec();
        }
        // Chunks loaded from disk carry their block entities in the chunk data.
        // Keep them so the world can create the block entities when the chunk
        // becomes active, and so saving the chunk again does not drop them.
        proto_chunk.pending_block_entities = chunk_data
            .pending_block_entities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        if terrain_done {
            for (section, offsets) in chunk_data
                .post_processing
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .enumerate()
            {
                if let Some(target) = proto_chunk.post_processing.get_mut(section) {
                    target.extend_from_slice(offsets);
                }
            }
        }

        let section_data = &chunk_data.section;
        let heightmap_data = chunk_data
            .heightmap
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let block_sections_guard = section_data
            .block_sections
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let biome_sections_guard = section_data
            .biome_sections
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let noise_biomes_guard = section_data
            .noise_biome_sections
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if terrain_done {
            proto_chunk.block_biomes = Some(
                (0..proto_chunk.height() as usize / BiomePalette::SIZE)
                    .map(|i| biome_sections_guard.get(i).cloned().unwrap_or_default())
                    .collect(),
            );
        }

        let height = i32::from(proto_chunk.height());
        let y_offset = section_data.min_y - i32::from(proto_chunk.bottom_y());
        for (section_idx, block_palette) in block_sections_guard.iter().enumerate() {
            let section_base_y = section_idx as i32 * 16;

            if section_base_y >= height {
                continue;
            }

            // A new proto chunk is all air, so only other blocks need copying. The heightmaps
            // are restored below instead of being updated block by block.
            if !matches!(block_palette, BlockPalette::Homogeneous(id) if *id == BlockStateId::AIR) {
                for x in 0..16 {
                    for y in 0..16 {
                        let local_y = section_base_y + y as i32 + y_offset;
                        if !(0..height).contains(&local_y) {
                            continue;
                        }
                        for z in 0..16 {
                            let block_state_id = block_palette.get(x, y, z);
                            if block_state_id != BlockStateId::AIR {
                                let index =
                                    Self::local_pos_to_block_index(x as i32, local_y, z as i32);
                                if index >= proto_chunk.flat_block_map.len() {
                                    proto_chunk.reserve_block_section(local_y);
                                }
                                proto_chunk.flat_block_map[index] = block_state_id;
                            }
                        }
                    }
                }
            }

            if let Some(biome_palette) = biome_sections_guard.get(section_idx) {
                let noise_biomes = noise_biomes_guard
                    .as_ref()
                    .and_then(|sections| sections.get(section_idx));
                for x in 0..4 {
                    for y in 0..4 {
                        for z in 0..4 {
                            // Past the features a chunk has no noise biomes; vanilla then gives
                            // a neighbour the biome of the cell's first block.
                            let biome_id = noise_biomes.map_or_else(
                                || biome_palette.get(x * 4, y * 4, z * 4),
                                |noise_biomes| noise_biomes.get(x, y, z),
                            );
                            let biome_y_idx = (section_idx * 4) + y;
                            let index = proto_chunk.local_biome_pos_to_biome_index(
                                x as i32,
                                biome_y_idx as i32,
                                z as i32,
                            );
                            proto_chunk.flat_biome_map[index] = biome_id;
                        }
                    }
                }
            }
        }
        drop(block_sections_guard);
        drop(biome_sections_guard);
        let has_noise_biomes = noise_biomes_guard.is_some();
        drop(noise_biomes_guard);

        let populated_height = (proto_chunk.flat_block_map.len() / CHUNK_AREA) as i32;
        let bottom_y = i32::from(proto_chunk.bottom_y());
        for z in 0..16 {
            for x in 0..16 {
                let index = Self::local_position_to_height_map_index(x, z);

                proto_chunk.flat_motion_blocking_height_map[index] = heightmap_data.get(
                    ChunkHeightmapType::MotionBlocking,
                    x,
                    z,
                    section_data.min_y,
                ) as i16;

                proto_chunk.flat_motion_blocking_no_leaves_height_map[index] = heightmap_data.get(
                    ChunkHeightmapType::MotionBlockingNoLeaves,
                    x,
                    z,
                    section_data.min_y,
                )
                    as i16;

                let surface_height =
                    heightmap_data.get(ChunkHeightmapType::WorldSurface, x, z, section_data.min_y)
                        as i16;
                proto_chunk.flat_surface_height_map[index] = surface_height;
                proto_chunk.flat_surface_wg_height_map[index] = surface_height;

                // The ocean floor heightmap is not saved, so take the highest block that
                // blocks movement.
                let ocean_floor = (0..populated_height).rev().find(|&local_y| {
                    let state_id =
                        proto_chunk.flat_block_map[Self::local_pos_to_block_index(x, local_y, z)];
                    if state_id == BlockStateId::AIR {
                        return false;
                    }
                    let state = state_id.to_state();
                    !state.is_air() && blocks_movement(state, BlockId::from_state_id(state_id))
                });
                if let Some(local_y) = ocean_floor {
                    proto_chunk.flat_ocean_floor_height_map[index] = (bottom_y + local_y) as i16;
                }
                proto_chunk.flat_ocean_floor_wg_height_map[index] =
                    proto_chunk.flat_ocean_floor_height_map[index];
            }
        }

        let saved_stage = match StagedChunkEnum::from(chunk_data.status) {
            // Vanilla picks the noise biomes after the structures: such a chunk has none yet and
            // starts over.
            StagedChunkEnum::StructureStart | StagedChunkEnum::StructureReferences
                if !has_noise_biomes =>
            {
                StagedChunkEnum::Empty
            }
            stage => stage,
        };
        proto_chunk.stage = saved_stage;
        // Entities generation created wait for the spawn stage; a chunk saved at or after it
        // has spawned them already.
        if saved_stage < StagedChunkEnum::Spawn {
            proto_chunk.pending_structure_entities = chunk_data
                .pending_entities
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .cloned()
                .map(|mut nbt| {
                    let finalize = nbt
                        .child_tags
                        .remove(FINALIZE_SPAWN_KEY)
                        .is_some_and(|tag| tag.extract_byte() == Some(1));
                    (nbt, finalize)
                })
                .collect();
        }
        if saved_stage >= StagedChunkEnum::Features {
            proto_chunk.loaded_structures = Some(
                chunk_data
                    .structures
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone(),
            );
        }
        if let super::generator::WorldGenerator::Noise(generator) = generator
            && (StagedChunkEnum::StructureStart..StagedChunkEnum::Features).contains(&saved_stage)
        {
            // Structure starts and references are currently transient proto-chunk data.
            // Rebuild them when resuming a partially generated chunk so structures that
            // cross chunk boundaries are not truncated at the unload boundary.
            proto_chunk.stage = StagedChunkEnum::Biomes;
            proto_chunk.set_structure_starts(generator);
            if saved_stage >= StagedChunkEnum::StructureReferences {
                proto_chunk.set_structure_references(generator);
            }
            proto_chunk.stage = saved_stage;
        }
        proto_chunk
    }

    #[inline]
    #[must_use]
    pub const fn stage_id(&self) -> u8 {
        self.stage as u8
    }

    #[must_use]
    pub const fn height(&self) -> u16 {
        self.height
    }

    #[must_use]
    pub const fn bottom_y(&self) -> i16 {
        self.bottom_y
    }

    #[must_use]
    pub const fn generation_height(&self) -> u16 {
        self.generation_height
    }

    #[must_use]
    pub const fn generation_bottom_y(&self) -> i16 {
        self.generation_bottom_y
    }

    pub fn add_block_entity(&mut self, nbt: NbtCompound) {
        self.pending_block_entities.push(nbt);
    }

    pub fn take_pending_block_entities(&mut self) -> Vec<NbtCompound> {
        std::mem::take(&mut self.pending_block_entities)
    }

    /// A structure entity waiting for the spawn step; `finalize` runs the mob's `finalizeSpawn`
    /// first, as vanilla does for data-marker mobs and templates placed with
    /// `setFinalizeEntities(true)`.
    pub fn add_structure_entity(&mut self, nbt: NbtCompound, finalize: bool) {
        self.pending_structure_entities.push((nbt, finalize));
    }

    /// The pending structure entities as a saved proto chunk's `entities` holds them; one to be
    /// finalized carries [`FINALIZE_SPAWN_KEY`], which vanilla's format has no field for.
    #[must_use]
    pub fn saved_structure_entities(&self) -> Vec<NbtCompound> {
        self.pending_structure_entities
            .iter()
            .map(|(nbt, finalize)| {
                let mut nbt = nbt.clone();
                if *finalize {
                    nbt.put_byte(FINALIZE_SPAWN_KEY, 1);
                }
                nbt
            })
            .collect()
    }

    pub fn take_pending_structure_entities(&mut self) -> Vec<(NbtCompound, bool)> {
        std::mem::take(&mut self.pending_structure_entities)
    }

    /// Vanilla's `ProtoChunk.markPosForPostProcessing`: the block runs its fluid tick and its shape
    /// update once the chunk starts ticking. Positions outside the build height are ignored.
    pub fn mark_pos_for_post_processing(&mut self, x: i32, y: i32, z: i32) {
        let relative_y = y - i32::from(self.bottom_y);
        if relative_y < 0 || relative_y >= i32::from(self.height) {
            return;
        }
        if let Some(offsets) = self.post_processing.get_mut((relative_y >> 4) as usize) {
            offsets.push(((x & 15) | ((y & 15) << 4) | ((z & 15) << 8)) as u16);
        }
    }

    pub fn schedule_fluid_tick(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        fluid: &'static Fluid,
        delay: u8,
    ) {
        self.fluid_ticks.push(ScheduledTick {
            delay: i32::from(delay),
            priority: TickPriority::Normal,
            position: BlockPos::new(x, y, z),
            value: fluid,
        });
    }

    pub fn schedule_block_tick(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        block: &'static Block,
        delay: u8,
    ) {
        self.block_ticks.push(ScheduledTick {
            delay: i32::from(delay),
            priority: TickPriority::Normal,
            position: BlockPos::new(x, y, z),
            value: block,
        });
    }

    fn update_height_map_column(
        &mut self,
        hm_index: usize,
        local_x: i32,
        local_y: i32,
        local_z: i32,
        y: i16,
        block_state: &BlockState,
    ) {
        if y < self.flat_ocean_floor_height_map[hm_index]
            .min(self.flat_motion_blocking_no_leaves_height_map[hm_index])
        {
            return;
        }
        let is_not_air = !block_state.is_air();
        let (is_ocean_floor, is_liquid, is_leaves) = if is_not_air {
            let block = BlockId::from_state_id(block_state.id);
            (
                blocks_movement(block_state, block),
                block_state.is_liquid(),
                block.has_tag(&tag::Block::MINECRAFT_LEAVES),
            )
        } else {
            (false, false, false)
        };
        let motion_blocking = is_ocean_floor || is_liquid;
        let motion_blocking_no_leaves = motion_blocking && !is_leaves;

        if is_not_air && y > self.flat_surface_height_map[hm_index] {
            self.flat_surface_height_map[hm_index] = y;
        }
        if is_ocean_floor && y > self.flat_ocean_floor_height_map[hm_index] {
            self.flat_ocean_floor_height_map[hm_index] = y;
        }
        if motion_blocking && y > self.flat_motion_blocking_height_map[hm_index] {
            self.flat_motion_blocking_height_map[hm_index] = y;
        }
        if motion_blocking_no_leaves && y > self.flat_motion_blocking_no_leaves_height_map[hm_index]
        {
            self.flat_motion_blocking_no_leaves_height_map[hm_index] = y;
        }

        let mut lower_surface = !is_not_air && y == self.flat_surface_height_map[hm_index];
        let mut lower_ocean = !is_ocean_floor && y == self.flat_ocean_floor_height_map[hm_index];
        let mut lower_mb = !motion_blocking && y == self.flat_motion_blocking_height_map[hm_index];
        let mut lower_mb_no_leaves = !motion_blocking_no_leaves
            && y == self.flat_motion_blocking_no_leaves_height_map[hm_index];

        if lower_surface || lower_ocean || lower_mb || lower_mb_no_leaves {
            let bottom_y = self.bottom_y() as i32;
            let default_y = (bottom_y - 1) as i16;
            if lower_surface {
                self.flat_surface_height_map[hm_index] = default_y;
            }
            if lower_ocean {
                self.flat_ocean_floor_height_map[hm_index] = default_y;
            }
            if lower_mb {
                self.flat_motion_blocking_height_map[hm_index] = default_y;
            }
            if lower_mb_no_leaves {
                self.flat_motion_blocking_no_leaves_height_map[hm_index] = default_y;
            }

            for scan_local_y in (0..local_y).rev() {
                let idx = Self::local_pos_to_block_index(local_x, scan_local_y, local_z);
                let Some(&state_id) = self.flat_block_map.get(idx) else {
                    continue;
                };
                if state_id == BlockStateId::AIR {
                    continue;
                }
                let state = state_id.to_state();
                if state.is_air() {
                    continue;
                }
                let scan_y = (bottom_y + scan_local_y) as i16;
                if lower_surface {
                    self.flat_surface_height_map[hm_index] = scan_y;
                    lower_surface = false;
                }
                let block = BlockId::from_state_id(state_id);
                let bm = blocks_movement(state, block);
                if lower_ocean && bm {
                    self.flat_ocean_floor_height_map[hm_index] = scan_y;
                    lower_ocean = false;
                }
                let mb = bm || state.is_liquid();
                if lower_mb && mb {
                    self.flat_motion_blocking_height_map[hm_index] = scan_y;
                    lower_mb = false;
                }
                if lower_mb_no_leaves && mb && !block.has_tag(&tag::Block::MINECRAFT_LEAVES) {
                    self.flat_motion_blocking_no_leaves_height_map[hm_index] = scan_y;
                    lower_mb_no_leaves = false;
                }
                if !(lower_surface || lower_ocean || lower_mb || lower_mb_no_leaves) {
                    break;
                }
            }
        }
    }

    #[must_use]
    pub fn get_top_y(&self, heightmap: &HeightMap, x: i32, z: i32) -> i32 {
        match heightmap {
            HeightMap::WorldSurfaceWg => self.top_block_wg_height_exclusive(x, z),
            HeightMap::WorldSurface => self.top_block_height_exclusive(x, z),
            HeightMap::OceanFloorWg => self.ocean_floor_wg_height_exclusive(x, z),
            HeightMap::OceanFloor => self.ocean_floor_height_exclusive(x, z),
            HeightMap::MotionBlocking => self.top_motion_blocking_block_height_exclusive(x, z),
            HeightMap::MotionBlockingNoLeaves => {
                self.top_motion_blocking_block_no_leaves_height_exclusive(x, z)
            }
        }
    }

    pub fn prime_heightmaps(&mut self) {
        let bottom_y = self.generation_bottom_y() as i32;
        let max_populated_y = bottom_y + (self.flat_block_map.len() / CHUNK_AREA) as i32 - 1;
        let top_y = (bottom_y + self.generation_height() as i32 - 1).min(max_populated_y);
        let default_y = (self.bottom_y() as i32 - 1) as i16;

        for lx in 0..16 {
            for lz in 0..16 {
                let index = Self::local_position_to_height_map_index(lx, lz);
                let prev_surface = self.flat_surface_height_map[index];
                let col_top_y = if prev_surface == i16::MIN {
                    top_y
                } else {
                    (prev_surface as i32).min(top_y)
                };
                let mut surface_found = false;
                let mut ocean_floor_found = false;
                let mut motion_blocking_found = false;
                let mut motion_blocking_no_leaves_found = false;

                self.flat_surface_height_map[index] = default_y;
                self.flat_ocean_floor_height_map[index] = default_y;
                self.flat_motion_blocking_height_map[index] = default_y;
                self.flat_motion_blocking_no_leaves_height_map[index] = default_y;

                for y in (bottom_y..=col_top_y).rev() {
                    let block_index = Self::local_pos_to_block_index(lx, y - bottom_y, lz);
                    let Some(&state_id) = self.flat_block_map.get(block_index) else {
                        continue;
                    };
                    if state_id == BlockStateId::AIR {
                        continue;
                    }
                    let state = state_id.to_state();
                    if !state.is_air() {
                        if !surface_found {
                            self.flat_surface_height_map[index] = y as i16;
                            surface_found = true;
                        }
                        let block = BlockId::from_state_id(state_id);
                        let blocks_movement = blocks_movement(state, block);
                        if blocks_movement && !ocean_floor_found {
                            self.flat_ocean_floor_height_map[index] = y as i16;
                            ocean_floor_found = true;
                        }
                        let is_liquid = state.is_liquid();
                        if (blocks_movement || is_liquid) && !motion_blocking_found {
                            self.flat_motion_blocking_height_map[index] = y as i16;
                            motion_blocking_found = true;
                        }
                        if (blocks_movement || is_liquid)
                            && !block.has_tag(&tag::Block::MINECRAFT_LEAVES)
                            && !motion_blocking_no_leaves_found
                        {
                            self.flat_motion_blocking_no_leaves_height_map[index] = y as i16;
                            motion_blocking_no_leaves_found = true;
                        }
                    }
                    if surface_found
                        && ocean_floor_found
                        && motion_blocking_found
                        && motion_blocking_no_leaves_found
                    {
                        break;
                    }
                }
            }
        }
    }

    #[inline]
    pub const fn snapshot_wg_heightmaps(&mut self) {
        self.flat_surface_wg_height_map = self.flat_surface_height_map;
        self.flat_ocean_floor_wg_height_map = self.flat_ocean_floor_height_map;
    }

    #[must_use]
    pub fn top_block_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if let Some(height) = self.region_height(HeightMap::WorldSurface, x, z) {
            return height;
        }
        let index = Self::local_position_to_height_map_index(x & 15, z & 15);
        self.flat_surface_height_map[index] as i32 + 1
    }

    #[must_use]
    pub fn top_block_wg_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if let Some(height) = self.region_height(HeightMap::WorldSurfaceWg, x, z) {
            return height;
        }
        let index = Self::local_position_to_height_map_index(x & 15, z & 15);
        self.flat_surface_wg_height_map[index] as i32 + 1
    }

    #[must_use]
    pub fn ocean_floor_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if let Some(height) = self.region_height(HeightMap::OceanFloor, x, z) {
            return height;
        }
        let index = Self::local_position_to_height_map_index(x & 15, z & 15);
        self.flat_ocean_floor_height_map[index] as i32 + 1
    }

    #[must_use]
    pub fn ocean_floor_wg_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if let Some(height) = self.region_height(HeightMap::OceanFloorWg, x, z) {
            return height;
        }
        let index = Self::local_position_to_height_map_index(x & 15, z & 15);
        self.flat_ocean_floor_wg_height_map[index] as i32 + 1
    }

    #[must_use]
    pub fn top_motion_blocking_block_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if let Some(height) = self.region_height(HeightMap::MotionBlocking, x, z) {
            return height;
        }
        let index = Self::local_position_to_height_map_index(x & 15, z & 15);
        self.flat_motion_blocking_height_map[index] as i32 + 1
    }

    #[must_use]
    pub fn top_motion_blocking_block_no_leaves_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if let Some(height) = self.region_height(HeightMap::MotionBlockingNoLeaves, x, z) {
            return height;
        }
        let index = Self::local_position_to_height_map_index(x & 15, z & 15);
        self.flat_motion_blocking_no_leaves_height_map[index] as i32 + 1
    }

    /// Lets the pieces placed in the cache's center chunk read the neighbours' heights, as
    /// generation does while it places a chunk's structures.
    pub fn share_region_heights<T: GenerationCache>(cache: &mut T) {
        let center = cache.get_center_chunk();
        let heights = RegionHeights::snapshot(cache, center.x, center.z);
        cache.get_center_chunk_mut().region_heights = Some(Box::new(heights));
    }

    /// A neighbour's height while this chunk's structures are placed.
    fn region_height(&self, map: HeightMap, x: i32, z: i32) -> Option<i32> {
        if x >> 4 == self.x && z >> 4 == self.z {
            return None;
        }
        self.region_heights.as_ref()?.get(map, x, z)
    }

    #[inline]
    pub(crate) const fn local_position_to_height_map_index(x: i32, z: i32) -> usize {
        x as usize * CHUNK_DIM as usize + z as usize
    }

    #[inline]
    const fn local_pos_to_block_index(x: i32, y: i32, z: i32) -> usize {
        ((y as usize) >> 4) * BlockPalette::VOLUME
            + (x as usize) * CHUNK_AREA
            + ((y as usize) & 15) * CHUNK_DIM as usize
            + z as usize
    }

    #[inline]
    #[must_use]
    pub const fn local_biome_pos_to_biome_index(&self, x: i32, y: i32, z: i32) -> usize {
        let biome_height = self.height() as usize >> 2;
        biome_height * biome_coords::from_block(CHUNK_DIM as i32) as usize * x as usize
            + biome_coords::from_block(CHUNK_DIM as i32) as usize * y as usize
            + z as usize
    }

    #[inline]
    #[must_use]
    pub fn is_air(&self, local_pos: &Vector3<i32>) -> bool {
        is_air(self.get_block_state(local_pos))
    }

    #[inline]
    #[must_use]
    pub fn get_block_state_raw(&self, x: i32, y: i32, z: i32) -> BlockStateId {
        debug_assert!((0..i32::from(self.height())).contains(&y));
        self.flat_block_map
            .get(Self::local_pos_to_block_index(x, y, z))
            .copied()
            .unwrap_or(BlockStateId::AIR)
    }

    #[inline]
    #[must_use]
    pub fn get_block_state(&self, local_pos: &Vector3<i32>) -> BlockStateId {
        let local_y = local_pos.y - self.bottom_y() as i32;
        if local_y < 0 || local_y >= self.height() as i32 {
            return Block::VOID_AIR.default_state.id;
        }
        self.get_block_state_raw(local_pos.x & 15, local_y, local_pos.z & 15)
    }

    /// Grows `flat_block_map` with air up to the end of the section holding `local_y`. This
    /// happens once per section, so keep it out of the per-block paths.
    #[cold]
    #[inline(never)]
    fn reserve_block_section(&mut self, local_y: i32) {
        let section_end = ((local_y as usize >> 4) + 1) * BlockPalette::VOLUME;
        if section_end > self.flat_block_map.len() {
            self.flat_block_map
                .reserve_exact(section_end - self.flat_block_map.len());
            self.flat_block_map.resize(section_end, BlockStateId::AIR);
        }
    }

    pub fn set_block_state(&mut self, x: i32, y: i32, z: i32, block_state: &BlockState) {
        let local_x = x & 15;
        let local_y = y - self.bottom_y() as i32;
        let local_z = z & 15;

        if local_y < 0 || local_y >= self.height() as i32 {
            return;
        }

        let index = Self::local_pos_to_block_index(local_x, local_y, local_z);
        if index >= self.flat_block_map.len() {
            if block_state.id == BlockStateId::AIR {
                return;
            }
            self.reserve_block_section(local_y);
        } else if self.flat_block_map[index] == block_state.id {
            return;
        }
        self.flat_block_map[index] = block_state.id;

        let hm_index = Self::local_position_to_height_map_index(local_x, local_z);
        self.update_height_map_column(hm_index, local_x, local_y, local_z, y as i16, block_state);
    }

    #[inline]
    #[must_use]
    pub fn get_biome(&self, x: i32, y: i32, z: i32) -> &'static Biome {
        Biome::from_id(self.get_biome_id(x, y, z)).unwrap_or(&Biome::PLAINS)
    }

    #[inline]
    #[must_use]
    pub fn get_biome_id(&self, x: i32, y: i32, z: i32) -> u8 {
        let index = self.local_biome_pos_to_biome_index(
            x & 3,
            y - biome_coords::from_block(self.bottom_y() as i32),
            z & 3,
        );
        self.flat_biome_map[index]
    }

    /// Sets a noise biome by its cell in the chunk, and the biome of its blocks if they have
    /// one already. Cells outside the chunk are ignored.
    pub fn set_noise_biome(&mut self, cell_x: i32, layer: i32, cell_z: i32, id: u8) {
        let layers = i32::from(self.height() >> 2);
        if !(0..4).contains(&cell_x) || !(0..4).contains(&cell_z) || !(0..layers).contains(&layer) {
            return;
        }
        let index = self.local_biome_pos_to_biome_index(cell_x, layer, cell_z);
        self.flat_biome_map[index] = id;
        if let Some(section) = self
            .block_biomes
            .as_mut()
            .and_then(|sections| sections.get_mut(layer as usize / 4))
        {
            let (x, y, z) = (
                cell_x as usize * 4,
                layer as usize % 4 * 4,
                cell_z as usize * 4,
            );
            for block in 0..64 {
                section.set(
                    x + (block >> 4),
                    y + ((block >> 2) & 3),
                    z + (block & 3),
                    id,
                );
            }
        }
    }

    /// Gives the whole chunk one biome.
    pub fn fill_biome(&mut self, id: u8) {
        self.flat_biome_map.fill(id);
        if let Some(sections) = &mut self.block_biomes {
            sections.fill(BiomePalette::Homogeneous(id));
        }
    }

    /// Vanilla's `biomes` status: the biome of every block, zoomed from the noise biomes.
    pub(crate) fn upscale_biomes(&mut self, noise_biomes: &SurfaceBiomeNeighborhood) {
        if self.block_biomes.is_some() {
            return;
        }
        let min_quart_y = biome_coords::from_block(i32::from(self.bottom_y()));
        let max_quart_y = min_quart_y + i32::from(self.height() >> 2) - 1;
        let section_count = self.height() as usize / BiomePalette::SIZE;
        let upscaler = biome::ChunkBiomeUpscaler::new(
            self.x,
            self.z,
            i32::from(self.bottom_y()),
            section_count,
            self.biome_mixer_seed,
            |x, y, z| {
                noise_biomes
                    .get_biome_id(x, y.clamp(min_quart_y, max_quart_y), z)
                    .unwrap_or(Biome::PLAINS.id)
            },
        );
        self.block_biomes = Some((0..section_count).map(|i| upscaler.section(i)).collect());
    }

    /// The biomes of every block to save or send with the chunk.
    pub(crate) fn block_biome_sections(&self, section_count: usize) -> Box<[BiomePalette]> {
        let plains = BiomePalette::Homogeneous(Biome::PLAINS.id);
        (0..section_count)
            .map(|i| {
                self.block_biomes
                    .as_ref()
                    .and_then(|sections| sections.get(i))
                    .unwrap_or(&plains)
                    .clone()
            })
            .collect()
    }

    /// The biomes the chunk's blocks have.
    pub(crate) fn possible_biomes(&self) -> BiomeSet {
        let mut biomes = BiomeSet::default();
        if let Some(sections) = &self.block_biomes {
            for section in sections {
                biomes.insert_section(section);
            }
        } else {
            for &id in &self.flat_biome_map {
                biomes.insert(id);
            }
        }
        biomes
    }

    pub(crate) const fn has_block_biomes(&self) -> bool {
        self.block_biomes.is_some()
    }

    pub fn step_to_biomes(&mut self, generator: &super::generator::VanillaGenerator) {
        debug_assert_eq!(self.stage, StagedChunkEnum::Empty);
        let mut multi_noise_sampler =
            MultiNoiseSampler::generate(&generator.base_router.multi_noise);
        self.populate_biomes(generator, &mut multi_noise_sampler);
        self.stage = StagedChunkEnum::Biomes;
    }

    #[expect(clippy::too_many_lines)]
    pub fn step_to_noise(&mut self, generator: &super::generator::VanillaGenerator) {
        debug_assert_eq!(self.stage, StagedChunkEnum::StructureReferences);
        let settings = generator.settings;
        let generation_shape = &settings.shape;
        let start_x = start_block_x(self.x);
        let start_z = start_block_z(self.z);

        let sampler = StandardChunkFluidLevelSampler::new(
            FluidLevel::new(
                settings.sea_level,
                Block::from_state_id(settings.default_fluid.id),
            ),
            FluidLevel::new(-54, &Block::LAVA),
        );

        let mut beardifier_structures = Vec::new();
        let mut beardifier_junctions = Vec::new();
        let mut any_piece_bounding_box: Option<BlockBox> = None;

        let chunk_start_x = self.start_block_x();
        let chunk_start_z = self.start_block_z();
        let mut seen_collectors: Vec<&Arc<Mutex<StructurePiecesCollector>>> = Vec::new();

        for (key, collector) in self
            .structure_starts
            .iter()
            .map(|(k, inst)| {
                let col = match inst {
                    StructureInstance::Start(pos) => &pos.collector,
                    StructureInstance::Reference(collector) => collector,
                };
                (k, col)
            })
            .chain(self.structure_references.iter().map(|(k, col)| (k, col)))
        {
            if seen_collectors
                .iter()
                .any(|seen| Arc::ptr_eq(seen, collector))
            {
                continue;
            }
            seen_collectors.push(collector);
            let structure = pumpkin_data::structures::Structure::get(key);
            let terrain_adaptation = structure.terrain_adaptation;

            // Vanilla strictly skips filtering Beardifier parts if adaptation is None early-on
            if terrain_adaptation == pumpkin_data::structures::TerrainAdaptation::None {
                continue;
            }

            let collector = collector
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for piece in &collector.pieces {
                let bounding_box = piece.get_structure_piece().bounding_box;

                // Match `piece.isCloseToChunk(chunkPos, 12)`
                // Validates if an expansion 12 blocks out covers the chunk borders
                if !bounding_box.intersects_raw_xz(
                    chunk_start_x - 12,
                    chunk_start_z - 12,
                    chunk_start_x + 15 + 12,
                    chunk_start_z + 15 + 12,
                ) {
                    continue;
                }

                let mut ground_level_delta = 0;

                if let Some(jigsaw_piece) = piece.as_any().downcast_ref::<crate::generation::structure::structures::jigsaw::PoolElementStructurePiece>() {
                    // Java only adds to rigids if projection is RIGID
                    if jigsaw_piece.projection == crate::generation::structure::structures::jigsaw::JigsawProjection::Rigid {
                        ground_level_delta = jigsaw_piece.ground_level_delta;
                        any_piece_bounding_box = any_piece_bounding_box.map_or(Some(bounding_box), |mut b| {
                            b.encompass(&bounding_box);
                            Some(b)
                        });

                        beardifier_structures.push(
                            crate::generation::noise::router::density_function::beardifier::BeardifierStructure {
                                bounding_box,
                                terrain_adaptation,
                                ground_level_delta,
                            },
                        );
                    }

                    for j in &jigsaw_piece.junctions {
                        let j_x = j.source_x;
                        let j_z = j.source_z;
                        // Junction bounds filter (match vanilla proximity checks)
                        if j_x > chunk_start_x - 12
                            && j_z > chunk_start_z - 12
                            && j_x < chunk_start_x + 15 + 12
                            && j_z < chunk_start_z + 15 + 12
                        {
                            beardifier_junctions.push(
                                crate::generation::noise::router::density_function::beardifier::BeardifierJunction {
                                    x: j_x,
                                    ground_y: j.source_ground_y,
                                    z: j_z,
                                },
                            );
                            let junction_box = BlockBox::from_pos(BlockPos::new(j_x, j.source_ground_y, j_z));
                            any_piece_bounding_box = any_piece_bounding_box.map_or(Some(junction_box), |mut b| {
                                b.encompass(&junction_box);
                                Some(b)
                            });
                        }
                    }
                } else {
                    any_piece_bounding_box = any_piece_bounding_box.map_or(Some(bounding_box), |mut b| {
                        b.encompass(&bounding_box);
                        Some(b)
                    });

                    beardifier_structures.push(
                        crate::generation::noise::router::density_function::beardifier::BeardifierStructure {
                            bounding_box,
                            terrain_adaptation,
                            ground_level_delta,
                        },
                    );
                }
            }
        }

        let affected_box = any_piece_bounding_box.map(|b| b.expand(24, 24, 24));

        // Passed the newly mapped beardifier structures & junctions arrays independently!
        let mut noise_sampler = ChunkNoiseGenerator::new(
            &generator.base_router.noise,
            &generator.random_config,
            DensityVolume::with_block_step(
                CHUNK_DIM as usize,
                generation_shape.height as usize,
                CHUNK_DIM as usize,
                start_x,
                i32::from(generation_shape.min_y),
                start_z,
            ),
            generation_shape,
            sampler,
            settings.aquifers_enabled,
            false,
            beardifier_structures,
            beardifier_junctions,
            affected_box,
        );

        let surface_config = SurfaceHeightSamplerBuilderOptions::new(
            generation_shape.min_y as i32,
            generation_shape.max_y() as i32,
            generation_shape.vertical_cell_block_count() as usize,
        );
        let mut surface_height_estimate_sampler = SurfaceHeightEstimateSampler::generate_with_cache(
            &generator.base_router.surface_estimator,
            &surface_config,
            std::mem::take(&mut self.surface_height_cache),
        );
        if let Some(warp) = generator.warp {
            self.populate_noise_warped(
                generator,
                warp,
                &mut noise_sampler,
                &generator.random_config.ore_random_deriver,
                &mut surface_height_estimate_sampler,
            );
        } else {
            self.populate_noise(
                generator,
                &mut noise_sampler,
                &generator.random_config.ore_random_deriver,
                &mut surface_height_estimate_sampler,
            );
        }
        self.surface_height_cache = surface_height_estimate_sampler.into_cache();
        self.aquifer_sampler = noise_sampler.into_aquifer();

        self.stage = StagedChunkEnum::Noise;
    }

    pub(crate) fn step_to_surface(
        &mut self,
        generator: &super::generator::VanillaGenerator,
        surface_biomes: &SurfaceBiomeNeighborhood,
    ) {
        debug_assert_eq!(self.stage, StagedChunkEnum::Noise);
        let generation_shape = &generator.settings.shape;
        let surface_config = SurfaceHeightSamplerBuilderOptions::new(
            generation_shape.min_y as i32,
            generation_shape.max_y() as i32,
            generation_shape.vertical_cell_block_count() as usize,
        );
        let mut surface_height_estimate_sampler = SurfaceHeightEstimateSampler::generate_with_cache(
            &generator.base_router.surface_estimator,
            &surface_config,
            std::mem::take(&mut self.surface_height_cache),
        );

        self.build_surface(
            generator,
            surface_biomes,
            &mut surface_height_estimate_sampler,
        );
        self.surface_height_cache = surface_height_estimate_sampler.into_cache();
        self.stage = StagedChunkEnum::Surface;
    }

    pub fn step_to_carvers(&mut self) {
        debug_assert_eq!(self.stage, StagedChunkEnum::Surface);
        self.finish_terrain();
    }

    /// Runs the vanilla carvers on blocks a plugin generator placed.
    pub fn carve_placed_terrain(&mut self, generator: &super::generator::VanillaGenerator) {
        super::carver::carve(self, generator);
        self.finish_terrain();
    }

    fn finish_terrain(&mut self) {
        self.surface_height_cache = FxHashMap::default();
        self.aquifer_sampler = None;
        self.prime_heightmaps();
        self.snapshot_wg_heightmaps();
        self.stage = StagedChunkEnum::Carvers;
    }

    #[expect(clippy::too_many_lines)]
    pub fn populate_biomes(
        &mut self,
        generator: &super::generator::VanillaGenerator,
        multi_noise_sampler: &mut MultiNoiseSampler,
    ) {
        let start_block_x = start_block_x(self.x);
        let start_block_z = start_block_z(self.z);

        let start_biome_x = biome_coords::from_block(start_block_x);
        let start_biome_z = biome_coords::from_block(start_block_z);

        match generator.biome_supplier {
            crate::biome::ActiveBiomeSupplier::Fixed(fixed) => {
                self.flat_biome_map.fill(fixed.biome.id);
            }
            crate::biome::ActiveBiomeSupplier::End(end) => {
                let biome = end.biome(start_biome_x, 0, start_biome_z, multi_noise_sampler);
                self.flat_biome_map.fill(biome.id);
            }
            crate::biome::ActiveBiomeSupplier::Checkerboard(checkerboard) => {
                let biome_height = biome_coords::from_block(self.height() as i32);
                let biomes_per_chunk = biome_coords::from_block(CHUNK_DIM as i32);
                for x in 0..biomes_per_chunk {
                    for z in 0..biomes_per_chunk {
                        let biome = checkerboard.biome(
                            start_biome_x + x,
                            0,
                            start_biome_z + z,
                            multi_noise_sampler,
                        );
                        for y in 0..biome_height {
                            let index = self.local_biome_pos_to_biome_index(x, y, z);
                            self.flat_biome_map[index] = biome.id;
                        }
                    }
                }
            }
            crate::biome::ActiveBiomeSupplier::MultiNoise(multi) if generator.warp.is_some() => {
                let warp = generator
                    .warp
                    .unwrap_or(super::generator::NoiseWarp::Spiral {
                        strength: 0.0,
                        center_x: 0.0,
                        center_z: 0.0,
                    });
                let min_biome_y = biome_coords::from_block(self.bottom_y() as i32);
                let biome_height = biome_coords::from_block(self.height() as i32);
                let biomes_per_chunk = biome_coords::from_block(CHUNK_DIM as i32);
                for x in 0..biomes_per_chunk {
                    for z in 0..biomes_per_chunk {
                        // The biome cell's center, warped, back to a biome cell.
                        let (warped_x, warped_z) = warp.apply(
                            f64::from(biome_coords::to_block(start_biome_x + x) + 2),
                            f64::from(biome_coords::to_block(start_biome_z + z) + 2),
                        );
                        let biome_x = biome_coords::from_block(warped_x.floor() as i32);
                        let biome_z = biome_coords::from_block(warped_z.floor() as i32);
                        for y in 0..biome_height {
                            let biome =
                                multi.biome(biome_x, min_biome_y + y, biome_z, multi_noise_sampler);
                            let index = self.local_biome_pos_to_biome_index(x, y, z);
                            self.flat_biome_map[index] = biome.id;
                        }
                    }
                }
            }
            crate::biome::ActiveBiomeSupplier::MultiNoise(multi) => {
                let min_y = self.bottom_y();
                let bottom_section = section_coords::block_to_section(min_y as i32);
                let top_section =
                    section_coords::block_to_section(min_y as i32 + self.height() as i32 - 1);
                let min_biome_y = biome_coords::from_block(min_y as i32);

                let biome_step = biome_coords::to_block(1);
                multi_noise_sampler.fill_volume(DensityVolume::new(
                    biome_coords::from_block(CHUNK_DIM as i32) as usize,
                    biome_coords::from_block(self.height() as i32) as usize,
                    biome_coords::from_block(CHUNK_DIM as i32) as usize,
                    start_block_x,
                    min_y as i32,
                    start_block_z,
                    biome_step,
                    biome_step,
                    biome_step,
                ));

                let biomes_per_section = biome_coords::from_block(CHUNK_DIM as i32);
                for i in bottom_section..=top_section {
                    let start_block_y = section_coords::section_to_block(i);
                    let start_biome_y = biome_coords::from_block(start_block_y);
                    for x in 0..biomes_per_section {
                        for y in 0..biomes_per_section {
                            for z in 0..biomes_per_section {
                                let biome = multi.biome(
                                    start_biome_x + x,
                                    start_biome_y + y,
                                    start_biome_z + z,
                                    multi_noise_sampler,
                                );
                                let index = self.local_biome_pos_to_biome_index(
                                    x,
                                    start_biome_y + y - min_biome_y,
                                    z,
                                );
                                self.flat_biome_map[index] = biome.id;
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn populate_noise(
        &mut self,
        generator: &super::generator::VanillaGenerator,
        noise_sampler: &mut ChunkNoiseGenerator,
        ore_random_deriver: &XoroshiroSplitter,
        surface_height_estimate_sampler: &mut SurfaceHeightEstimateSampler,
    ) {
        let volume = *noise_sampler.volume();
        let densities = noise_sampler.sample_density();

        for z in 0..volume.size_z {
            let block_z = volume.block_z(z);
            for x in 0..volume.size_x {
                let block_x = volume.block_x(x);
                for y in (0..volume.size_y).rev() {
                    let block_y = volume.block_y(y);
                    let index = volume.index_unchecked(x, y, z);
                    let block_state = noise_sampler
                        .sample_block_state(
                            ore_random_deriver,
                            &Vector3::new(block_x, block_y, block_z),
                            densities.density[index],
                            densities.vein_sample(index).as_ref(),
                            surface_height_estimate_sampler,
                        )
                        .unwrap_or(generator.default_block);
                    // Noise is the first stage to place blocks, so air is already there.
                    if block_state.id != BlockStateId::AIR {
                        self.set_block_state(block_x, block_y, block_z, block_state);
                        if noise_sampler.should_schedule_fluid_update() && block_state.is_liquid() {
                            self.mark_pos_for_post_processing(block_x, block_y, block_z);
                        }
                    }
                }
            }
        }
    }

    /// `populate_noise` with the terrain density taken from warped positions: the final density
    /// is sampled at the warped noise-cell corners (snapped to the cell grid, where vanilla's
    /// interpolation reads its input directly) and interpolated between them like vanilla
    /// cells. Aquifers and ores still use the real positions; ore veins and structure terrain
    /// adaptation are left out.
    fn populate_noise_warped(
        &mut self,
        generator: &super::generator::VanillaGenerator,
        warp: super::generator::NoiseWarp,
        noise_sampler: &mut ChunkNoiseGenerator,
        ore_random_deriver: &XoroshiroSplitter,
        surface_height_estimate_sampler: &mut SurfaceHeightEstimateSampler,
    ) {
        use crate::generation::noise::router::chunk_density_function::ChunkNoiseFunctionBuilderOptions;
        use crate::generation::noise::router::chunk_noise_router::ChunkNoiseRouter;

        let volume = *noise_sampler.volume();
        let shape = &generator.settings.shape;
        let cell_xz = i32::from(shape.horizontal_cell_block_count()).max(1);
        let cell_y = i32::from(shape.vertical_cell_block_count()).max(1);
        let corners_x = volume.size_x as i32 / cell_xz + 1;
        let corners_z = volume.size_z as i32 / cell_xz + 1;
        let corners_y = (volume.size_y as i32 + cell_y - 1) / cell_y + 1;
        let min_x = volume.block_x(0);
        let min_y = volume.block_y(0);
        let min_z = volume.block_z(0);

        let options = ChunkNoiseFunctionBuilderOptions::new(Vec::new(), Vec::new(), None);
        let mut router =
            ChunkNoiseRouter::generate_without_veins(&generator.base_router.noise, &options);
        let corner_index =
            |cx: i32, cy: i32, cz: i32| ((cx * corners_z + cz) * corners_y + cy) as usize;
        let mut corners = vec![0.0f32; (corners_x * corners_y * corners_z) as usize];
        for cx in 0..corners_x {
            for cz in 0..corners_z {
                let (warped_x, warped_z) = warp.apply(
                    f64::from(min_x + cx * cell_xz),
                    f64::from(min_z + cz * cell_xz),
                );
                let sample_x = (warped_x / f64::from(cell_xz)).round() as i32 * cell_xz;
                let sample_z = (warped_z / f64::from(cell_xz)).round() as i32 * cell_xz;
                for cy in 0..corners_y {
                    corners[corner_index(cx, cy, cz)] = router.final_density(&Vector3::new(
                        sample_x,
                        min_y + cy * cell_y,
                        sample_z,
                    ));
                }
            }
        }

        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        for z in 0..volume.size_z {
            let block_z = volume.block_z(z);
            let (cz, tz) = (
                (block_z - min_z) / cell_xz,
                ((block_z - min_z) % cell_xz) as f32 / cell_xz as f32,
            );
            for x in 0..volume.size_x {
                let block_x = volume.block_x(x);
                let (cx, tx) = (
                    (block_x - min_x) / cell_xz,
                    ((block_x - min_x) % cell_xz) as f32 / cell_xz as f32,
                );
                for y in (0..volume.size_y).rev() {
                    let block_y = volume.block_y(y);
                    let cy = ((block_y - min_y) / cell_y).min(corners_y - 2);
                    let ty = (block_y - min_y - cy * cell_y) as f32 / cell_y as f32;
                    let c = |dx: i32, dy: i32, dz: i32| {
                        corners[corner_index(cx + dx, cy + dy, cz + dz)]
                    };
                    let density = lerp(
                        lerp(
                            lerp(c(0, 0, 0), c(1, 0, 0), tx),
                            lerp(c(0, 0, 1), c(1, 0, 1), tx),
                            tz,
                        ),
                        lerp(
                            lerp(c(0, 1, 0), c(1, 1, 0), tx),
                            lerp(c(0, 1, 1), c(1, 1, 1), tx),
                            tz,
                        ),
                        ty,
                    );
                    let block_state = noise_sampler
                        .sample_block_state(
                            ore_random_deriver,
                            &Vector3::new(block_x, block_y, block_z),
                            density,
                            None,
                            surface_height_estimate_sampler,
                        )
                        .unwrap_or(generator.default_block);
                    if block_state.id != BlockStateId::AIR {
                        self.set_block_state(block_x, block_y, block_z, block_state);
                        if noise_sampler.should_schedule_fluid_update() && block_state.is_liquid() {
                            self.mark_pos_for_post_processing(block_x, block_y, block_z);
                        }
                    }
                }
            }
        }
    }

    pub fn spawn_mobs<T: GenerationCache>(cache: &mut T, block_registry: &dyn WorldPortalExt) {
        let chunk = cache.get_center_chunk();
        if chunk.stage >= StagedChunkEnum::Spawn {
            return;
        }
        debug_assert_eq!(chunk.stage, StagedChunkEnum::Lighting);

        let biome = chunk.get_terrain_gen_biome(
            section_to_block(chunk.x),
            chunk.bottom_y() as i32 + chunk.height() as i32 - 1,
            section_to_block(chunk.z),
        );
        let x = chunk.x;
        let z = chunk.z;

        block_registry.spawn_mobs_for_chunk_generation(cache, biome, x, z);

        let center = cache.get_center_chunk_mut();
        let entities = center
            .take_pending_structure_entities()
            .into_iter()
            .map(|(nbt, finalize)| {
                let entity_biome = structure_entity_position(&nbt)
                    .map_or(biome, |(x, y, z)| center.get_terrain_gen_biome(x, y, z));
                (nbt, entity_biome, finalize)
            })
            .collect();
        block_registry.spawn_structure_entities(entities);

        cache.get_center_chunk_mut().stage = StagedChunkEnum::Spawn;
    }

    #[must_use]
    pub fn get_terrain_gen_biome_id(&self, x: i32, y: i32, z: i32) -> u8 {
        if let Some(sections) = &self.block_biomes {
            let y = (y - i32::from(self.bottom_y())).clamp(0, i32::from(self.height()) - 1);
            return sections[y as usize / BiomePalette::SIZE].get(
                (x & 15) as usize,
                y as usize % BiomePalette::SIZE,
                (z & 15) as usize,
            );
        }
        let biome_pos = self.get_terrain_gen_biome_pos(x, y, z);

        self.get_biome_id(biome_pos.x, biome_pos.y, biome_pos.z)
    }

    #[must_use]
    pub(crate) fn get_terrain_gen_biome_pos(&self, x: i32, y: i32, z: i32) -> Vector3<i32> {
        biome::get_biome_blend(
            self.bottom_y(),
            self.height(),
            self.biome_mixer_seed,
            x,
            y,
            z,
        )
    }

    #[must_use]
    pub fn get_terrain_gen_biome(&self, x: i32, y: i32, z: i32) -> &'static Biome {
        Biome::from_id(self.get_terrain_gen_biome_id(x, y, z)).unwrap_or(&Biome::PLAINS)
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn build_surface<'a>(
        &mut self,
        generator: &'a super::generator::VanillaGenerator,
        surface_biomes: &SurfaceBiomeNeighborhood,
        surface_height_estimate_sampler: &mut SurfaceHeightEstimateSampler<'a>,
    ) {
        self.upscale_biomes(surface_biomes);
        let possible_biomes = self.possible_biomes();

        let start_x = chunk_pos::start_block_x(self.x);
        let start_z = chunk_pos::start_block_z(self.z);
        let min_y = self.bottom_y();

        let settings = generator.settings;
        let random_config = &generator.random_config;
        let terrain_cache = &generator.terrain_cache;

        let random = &random_config.base_random_deriver;
        let mut context = MaterialRuleContext::new(
            self.generation_bottom_y(),
            self.generation_height(),
            random,
            random_config.legacy_random_source,
            random_config.seed,
            &terrain_cache.terrain_builder,
            &terrain_cache.surface_noise,
            &terrain_cache.secondary_noise,
            settings.sea_level,
        );
        context.possible_biomes = Some(possible_biomes);
        let mut vein_context = settings.ore_veins_enabled.then(|| {
            let chunk_min_y = i32::from(min_y);
            let chunk_max_y = chunk_min_y + i32::from(self.height());
            let vein_min_y = (-60).max(chunk_min_y);
            let vein_max_y = 52.min(chunk_max_y);
            let vein_height = (vein_max_y - vein_min_y).max(0) as usize;
            let volume =
                DensityVolume::with_block_step(16, vein_height, 16, start_x, vein_min_y, start_z);
            let mut router = ChunkVeinRouter::generate(&generator.base_router.vein);
            let mut vein_toggle = DensityBuffer::acquire(&volume);
            router.vein_toggle_volume(&mut vein_toggle, &volume);
            VeinContext {
                volume,
                vein_toggle,
                vein_ridged: None,
                router,
                ore_random_deriver: &random_config.ore_random_deriver,
            }
        });
        context.vein_context = vein_context.as_mut();
        let mut custom_veins = (!generator.custom_ore_veins.is_empty()).then(|| {
            crate::generation::surface::CustomVeinContext {
                routers: generator
                    .custom_ore_veins
                    .iter()
                    .map(|(base, proto)| (*base, ChunkVeinRouter::generate(proto)))
                    .collect(),
                ore_random_deriver: &random_config.ore_random_deriver,
            }
        });
        context.custom_veins = custom_veins.as_mut();
        let has_eroded_badlands = possible_biomes.contains(Biome::ERODED_BADLANDS.id);
        let has_frozen_ocean = possible_biomes.contains(Biome::FROZEN_OCEAN.id)
            || possible_biomes.contains(Biome::DEEP_FROZEN_OCEAN.id);
        let check_column_biome = has_eroded_badlands || has_frozen_ocean;

        let mask = super::carver::carving_mask(self.x, self.z, generator);
        let mut aquifer = mask
            .is_some()
            .then(|| super::carver::carver_aquifer(self, generator))
            .flatten();
        // The tops of the noise columns; what the surface does to one column does not change the
        // gradient of the next.
        let column_max_ys = self.flat_surface_height_map;
        let column_max_y = |x: i32, z: i32| {
            i32::from(column_max_ys[Self::local_position_to_height_map_index(x, z)])
        };

        for local_x in 0..16 {
            for local_z in 0..16 {
                let x = start_x + local_x;
                let z = start_z + local_z;

                let initial_height = self.top_block_height_exclusive(local_x, local_z);

                let this_biome = check_column_biome.then(|| {
                    let id = self.get_terrain_gen_biome_id(x, initial_height, z);
                    if id == Biome::ERODED_BADLANDS {
                        terrain_cache.terrain_builder.place_badlands_pillar(
                            self,
                            x,
                            z,
                            initial_height,
                        );
                    }
                    id
                });

                let gradient_x = column_max_y((local_x + 1).min(15), local_z)
                    - column_max_y((local_x - 1).max(0), local_z);
                let gradient_z = column_max_y(local_x, (local_z + 1).min(15))
                    - column_max_y(local_x, (local_z - 1).max(0));
                context.init_horizontal(x, z);
                context.set_steep_material_condition(gradient_x <= -4 || gradient_z >= 4);

                self.fill_column(
                    generator,
                    &mut context,
                    surface_height_estimate_sampler,
                    mask.as_ref(),
                    aquifer.as_mut(),
                    x,
                    z,
                );
                if let Some(this_biome) = this_biome
                    && (this_biome == Biome::FROZEN_OCEAN || this_biome == Biome::DEEP_FROZEN_OCEAN)
                {
                    let surface_estimate =
                        estimate_surface_height(&mut context, surface_height_estimate_sampler);

                    terrain_cache.terrain_builder.place_iceberg(
                        self,
                        Biome::from_id(this_biome).unwrap_or(&Biome::PLAINS),
                        x,
                        z,
                        surface_estimate,
                        initial_height,
                        settings.sea_level,
                        &random_config.base_random_deriver,
                        |y| {
                            mask.as_ref()
                                .is_some_and(|mask| mask.get(local_x as usize, y, local_z as usize))
                        },
                    );
                }
            }
        }
    }

    /// Vanilla's `ChunkTerrainBuilder.fillColumn`: turns a column of noise blocks (solid, fluid
    /// or air) into terrain. The material rule picks the block of every solid one, and a carved
    /// one gets what the aquifer has there unless its block is `uncarvable`.
    #[expect(clippy::too_many_arguments)]
    fn fill_column<'a>(
        &mut self,
        generator: &super::generator::VanillaGenerator,
        context: &mut MaterialRuleContext,
        surface_height_estimate_sampler: &mut SurfaceHeightEstimateSampler<'a>,
        mask: Option<&super::carver::mask::CarvingMask>,
        mut aquifer: Option<&mut super::noise::aquifer_sampler::CarverAquiferSampler<'a>>,
        x: i32,
        z: i32,
    ) {
        let min_y = i32::from(self.generation_bottom_y());
        let (local_x, local_z) = (x & 15, z & 15);
        let top_y = self.top_block_height_exclusive(local_x, local_z) - 1;

        let mut solid_above_depth = 0;
        let mut fluid_height = i32::MIN;
        let mut next_ceiling_y = i32::MAX;
        let mut carved_top_block = false;
        for y in (min_y..=top_y).rev() {
            let carved = mask.is_some_and(|mask| mask.get(local_x as usize, y, local_z as usize));
            let noise_block = self.get_block_state(&Vector3::new(x, y, z)).to_state();
            if noise_block.is_air() {
                solid_above_depth = 0;
                fluid_height = i32::MIN;
                carved_top_block &= carved;
                continue;
            }
            if noise_block.is_liquid() {
                if fluid_height == i32::MIN {
                    fluid_height = y + 1;
                }
                carved_top_block &= carved;
                continue;
            }

            if y <= next_ceiling_y {
                // Vanilla's `NoiseColumn.getCeilingBelowIndex`.
                next_ceiling_y = (min_y..y)
                    .rev()
                    .find(|&below| {
                        let below = self.get_block_state(&Vector3::new(x, below, z)).to_state();
                        below.is_air() || below.is_liquid()
                    })
                    .map_or(WAY_BELOW_MIN_Y, |below| below + 1);
            }
            solid_above_depth += 1;
            let solid_below_depth = y - next_ceiling_y + 1;
            context.init_vertical(solid_above_depth, solid_below_depth, y, fluid_height);
            let mut block = try_apply_material_rule(
                generator.surface_rule,
                self,
                context,
                surface_height_estimate_sampler,
            );

            if carved
                && block.is_none_or(|block| {
                    !block
                        .id
                        .to_block_id()
                        .has_tag(&tag::Block::MINECRAFT_UNCARVABLE)
                })
            {
                let (aquifer_block, schedule_update) = aquifer.as_mut().map_or_else(
                    || {
                        (
                            Some(super::carver::disabled_aquifer_block(generator, y)),
                            false,
                        )
                    },
                    |aquifer| {
                        let result = aquifer.compute_with_estimator(
                            &Vector3::new(x, y, z),
                            0.0,
                            surface_height_estimate_sampler,
                        );
                        (result.state, result.should_schedule_fluid_update)
                    },
                );
                if let Some(state) = aquifer_block {
                    carved_top_block |= solid_above_depth == 1;
                    self.set_block_state(x, y, z, state);
                    if schedule_update && state.is_liquid() {
                        self.mark_pos_for_post_processing(x, y, z);
                    }
                    continue;
                }
            }

            if carved_top_block {
                if block.is_some_and(|block| block.id.to_block_id() == BlockId::DIRT) {
                    context.init_vertical(1, solid_below_depth, y, fluid_height);
                    block = try_apply_material_rule(
                        generator.surface_rule,
                        self,
                        context,
                        surface_height_estimate_sampler,
                    );
                }
                carved_top_block = false;
            }

            // The noise stage holds a stand-in where vanilla's column only says "solid".
            let block = block.unwrap_or(Block::AIR.default_state);
            self.set_block_state(x, y, z, block);
            // A fluid may be inside a block here, so read the fluid state like vanilla does.
            if !Fluid::fluid_state_of(block.id).1.is_empty {
                self.mark_pos_for_post_processing(x, y, z);
            }
        }
    }

    /// The feature stage of a generator whose biome source a data pack defines.
    pub fn generate_features_and_structure_ordered<T: GenerationCache>(
        cache: &mut T,
        block_registry: &dyn WorldPortalExt,
        random_config: &GlobalRandomConfig,
        feature_order: Option<&crate::generation::feature_order::FeatureOrder>,
    ) {
        Self::generate_features_and_structure_filtered(
            cache,
            block_registry,
            random_config,
            true,
            true,
            feature_order,
        );
    }

    pub fn generate_features_and_structure<T: GenerationCache>(
        cache: &mut T,
        block_registry: &dyn WorldPortalExt,
        random_config: &GlobalRandomConfig,
    ) {
        Self::generate_features_and_structure_filtered(
            cache,
            block_registry,
            random_config,
            true,
            true,
            None,
        );
    }

    /// The vanilla feature stage with only the placed features, only the structure pieces, or
    /// both; plugin generators that keep part of vanilla generation use this.
    pub fn generate_features_and_structure_filtered<T: GenerationCache>(
        cache: &mut T,
        block_registry: &dyn WorldPortalExt,
        random_config: &GlobalRandomConfig,
        features: bool,
        structures: bool,
        feature_order: Option<&crate::generation::feature_order::FeatureOrder>,
    ) {
        let (center_x, center_z, min_y, generation_min_y, generation_height) = {
            let chunk = cache.get_center_chunk();
            (
                chunk.x,
                chunk.z,
                chunk.bottom_y() as i32,
                chunk.generation_bottom_y(),
                chunk.generation_height(),
            )
        };

        // Vanilla gathers every biome stored in the 3x3 chunk neighborhood before selecting the
        // globally ordered feature set.
        let mut possible_biomes = BiomeSet::default();
        for chunk_x in center_x - 1..=center_x + 1 {
            for chunk_z in center_z - 1..=center_z + 1 {
                if let Some(chunk) = cache.get_chunk(chunk_x, chunk_z) {
                    possible_biomes.merge(chunk.possible_biomes());
                }
            }
        }

        let possible_biomes: Vec<u8> = possible_biomes.iter().collect();

        let start_block_x = chunk_pos::start_block_x(center_x);
        let start_block_z = chunk_pos::start_block_z(center_z);
        let origin_pos = BlockPos::new(start_block_x, min_y, start_block_z);

        let population_seed =
            WorldgenRandom::get_population_seed(random_config.seed, start_block_x, start_block_z);
        cache.get_center_chunk_mut().region_random = Some(RandomGenerator::Xoroshiro(
            random_config
                .base_random_deriver
                .split_string("minecraft:worldgen_region_random")
                .next_splitter()
                .split_pos(start_block_x, 0, start_block_z),
        ));

        for chunk_x in center_x - 1..=center_x + 1 {
            for chunk_z in center_z - 1..=center_z + 1 {
                if let Some(chunk) = cache.get_chunk_mut(chunk_x, chunk_z)
                    && chunk.flat_surface_wg_height_map[0] == i16::MIN
                {
                    chunk.prime_heightmaps();
                    chunk.snapshot_wg_heightmaps();
                }
            }
        }

        // Vanilla `applyBiomeDecoration` decorates the chunk with one `WorldgenRandom` and
        // reseeds it before every structure and feature; the reseed keeps the Gaussian the last
        // `nextGaussian` cached, so it carries over into the next structure or feature. The 0
        // seed is never drawn from: every use reseeds first.
        let mut random = RandomGenerator::Worldgen(WorldgenRandom::from_seed(0));
        for step in 0..11 {
            if structures {
                Self::generate_structure_step(
                    cache,
                    block_registry,
                    step,
                    population_seed,
                    random_config.seed as i64,
                    &mut random,
                );
            }
            if !features {
                continue;
            }

            let selected = select_features(&possible_biomes, step, feature_order);

            for (global_index, feature_enum) in selected {
                if let Some(feature) = PLACED_FEATURES.get(&feature_enum) {
                    let decorator_seed =
                        get_decorator_seed(population_seed, global_index as u64, step as u64);
                    random.set_worldgen_seed(decorator_seed);

                    feature.generate(
                        cache,
                        block_registry,
                        generation_min_y,
                        generation_height,
                        feature_enum,
                        &mut random,
                        origin_pos,
                    );
                }
            }
        }

        let center = cache.get_center_chunk_mut();
        center.region_random = None;
        center.stage = StagedChunkEnum::Features;
    }

    #[expect(clippy::too_many_lines)]
    fn generate_structure_step<T: GenerationCache>(
        cache: &mut T,
        block_registry: &dyn WorldPortalExt,
        step: usize,
        population_seed: u64,
        world_seed: i64,
        random: &mut RandomGenerator,
    ) {
        static STRUCTURES_PER_STEP: LazyLock<[Vec<StructureKeys>; 11]> = LazyLock::new(|| {
            let mut steps: [Vec<StructureKeys>; 11] = Default::default();
            for name in StructureKeys::all_names() {
                if let Some(key) = StructureKeys::from_name(name) {
                    let s = Structure::get(&key);
                    steps[s.step.ordinal()].push(key);
                }
            }
            steps
        });

        let (center_x, center_z) = {
            let center_chunk = cache.get_center_chunk();
            (center_chunk.x, center_chunk.z)
        };

        let structures = &STRUCTURES_PER_STEP[step];
        let mut region_heights = None;
        for (index, &structure_key) in structures.iter().enumerate() {
            // Each start with the chunk holding it, when known.
            let mut tasks: Vec<(Option<(i32, i32)>, SharedCollector)> = Vec::new();
            let mut add_task =
                |start_chunk: Option<(i32, i32)>,
                 collector_arc: &Arc<Mutex<StructurePiecesCollector>>| {
                    if let Some(task) = tasks
                        .iter_mut()
                        .find(|(_, t)| Arc::ptr_eq(t, collector_arc))
                    {
                        task.0 = task.0.or(start_chunk);
                    } else {
                        tasks.push((start_chunk, collector_arc.clone()));
                    }
                };
            {
                let center_chunk = cache.get_center_chunk();

                for (id, instance) in &center_chunk.structure_starts {
                    if *id == structure_key {
                        match instance {
                            StructureInstance::Start(pos) => {
                                add_task(Some((center_x, center_z)), &pos.collector);
                            }
                            StructureInstance::Reference(collector) => add_task(None, collector),
                        }
                    }
                }

                let reference_chunks = &center_chunk.structure_reference_chunks;
                for (reference_index, (id, collector_arc)) in
                    center_chunk.structure_references.iter().enumerate()
                {
                    if *id == structure_key {
                        let start_chunk = reference_chunks
                            .get(reference_index)
                            .filter(|(key, _, _)| key == id)
                            .map(|&(_, x, z)| (x, z));
                        add_task(start_chunk, collector_arc);
                    }
                }

                let start_x = chunk_pos::start_block_x(center_x);
                let start_z = chunk_pos::start_block_z(center_z);
                let end_x = start_x + 15;
                let end_z = start_z + 15;

                let radius = 8;
                for dx in -radius..=radius {
                    for dz in -radius..=radius {
                        if dx == 0 && dz == 0 {
                            continue;
                        }

                        let neighbor_x = center_x + dx;
                        let neighbor_z = center_z + dz;

                        if let Some(neighbor) = cache.try_get_proto_chunk(neighbor_x, neighbor_z) {
                            for (id, instance) in &neighbor.structure_starts {
                                if *id == structure_key
                                    && let StructureInstance::Start(pos) = instance
                                    && pos
                                        .get_bounding_box()
                                        .intersects_raw_xz(start_x, start_z, end_x, end_z)
                                {
                                    add_task(Some((neighbor_x, neighbor_z)), &pos.collector);
                                }
                            }
                        }
                    }
                }
            }

            if tasks.is_empty() {
                continue;
            }

            let decorator_seed = get_decorator_seed(population_seed, index as u64, step as u64);
            random.set_worldgen_seed(decorator_seed);

            // Only this chunk changes while its structures are placed, so one snapshot of the
            // neighbours' heights serves the whole step.
            let heights = region_heights
                .take()
                .unwrap_or_else(|| Box::new(RegionHeights::snapshot(cache, center_x, center_z)));
            cache.get_center_chunk_mut().region_heights = Some(heights);
            // Vanilla seeds one random per structure and step and runs the chunk's starts of that
            // structure in its reference set's order with it, so the order decides every later
            // draw. Starts whose chunk is unknown (references loaded without one) come last.
            let start_chunks: Vec<(i32, i32)> = tasks
                .iter()
                .filter_map(|(start_chunk, _)| *start_chunk)
                .collect();
            let known: Vec<&Arc<Mutex<StructurePiecesCollector>>> = tasks
                .iter()
                .filter(|(start_chunk, _)| start_chunk.is_some())
                .map(|(_, t)| t)
                .collect();
            let ordered = vanilla_reference_order(&start_chunks)
                .into_iter()
                .map(|known_index| known[known_index])
                .chain(
                    tasks
                        .iter()
                        .filter(|(start_chunk, _)| start_chunk.is_none())
                        .map(|(_, t)| t),
                );
            for collector_arc in ordered {
                let mut collector = collector_arc
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                collector.generate_in_chunk(cache, block_registry, random, world_seed);
            }
            region_heights = cache.get_center_chunk_mut().region_heights.take();
        }
    }

    /// Returns every biome allowed by at least one structure in the set.
    #[must_use]
    pub fn get_allowed_biomes(set: &StructureSet) -> Vec<u16> {
        let mut allowed_biomes = Vec::new();
        for entry in set.structures {
            allowed_biomes.extend_from_slice(Self::structure_biomes(entry.structure));
        }
        allowed_biomes
    }

    /// The biomes a structure may start in (vanilla `Structure.biomes()`).
    #[must_use]
    pub fn structure_biomes(key: StructureKeys) -> &'static [u16] {
        crate::generation::structure::holder_set_biomes(Structure::get(&key).biomes)
            .unwrap_or_default()
    }

    /// Returns the deterministic weighted fallback order for structures in a set.
    pub(crate) fn weighted_structure_order(
        entries: &[WeightedEntry],
        seed: u64,
        chunk_x: i32,
        chunk_z: i32,
    ) -> Vec<WeightedEntry> {
        let mut candidates = entries.to_vec();
        let large_feature_seed = get_large_feature_seed(seed, chunk_x, chunk_z);
        let mut random = LegacyRand::from_seed(large_feature_seed);
        let mut total_weight: u32 = candidates.iter().map(|entry| entry.weight).sum();
        let mut ordered = Vec::with_capacity(candidates.len());

        while !candidates.is_empty() {
            let mut roll = random.next_bounded_i32(total_weight as i32);
            let mut selected_idx = 0;

            for (index, entry) in candidates.iter().enumerate() {
                roll -= entry.weight as i32;
                if roll < 0 {
                    selected_idx = index;
                    break;
                }
            }

            let selected = candidates.remove(selected_idx);
            total_weight -= selected.weight;
            ordered.push(selected);
        }

        ordered
    }

    /// Creates the structure starts owned by this chunk.
    pub fn set_structure_starts(&mut self, generator: &super::generator::VanillaGenerator) {
        debug_assert_eq!(self.stage, StagedChunkEnum::Biomes);
        let random_config = &generator.random_config;
        let settings = generator.settings;
        let global_cache = &generator.global_structure_cache;
        let calculator = &generator.structure_calculator;

        let seed = random_config.seed;

        let mut height_sampler: Option<
            crate::generation::structure::height_sampler::NoiseHeightSampler,
        > = None;
        let mut multi_noise_sampler: Option<MultiNoiseSampler<'_>> = None;

        for (i, &(_, set)) in StructureSet::all().iter().enumerate() {
            if !generator.enabled_structure_sets.contains(&i) {
                continue;
            }

            if !should_generate_structure(&set.placement, calculator, self.x, self.z, global_cache)
            {
                continue;
            }

            if set.structures.len() == 1 {
                if let Some(entry) = set.structures.first() {
                    self.try_set_structure_start(
                        global_cache,
                        settings.sea_level,
                        entry,
                        generator,
                        &mut height_sampler,
                        &mut multi_noise_sampler,
                    );
                }
                continue;
            }

            for entry in Self::weighted_structure_order(set.structures, seed, self.x, self.z) {
                if self.try_set_structure_start(
                    global_cache,
                    settings.sea_level,
                    &entry,
                    generator,
                    &mut height_sampler,
                    &mut multi_noise_sampler,
                ) {
                    break;
                }
            }
        }
        self.stage = StagedChunkEnum::StructureStart;
    }

    /// Attempts to create and store the selected structure start in this chunk.
    fn try_set_structure_start<'a>(
        &mut self,
        global_cache: &GlobalStructureCache,
        sea_level: i32,
        entry: &WeightedEntry,
        generator: &'a super::generator::VanillaGenerator,
        height_sampler: &mut Option<
            crate::generation::structure::height_sampler::NoiseHeightSampler<'a>,
        >,
        multi_noise_sampler: &mut Option<MultiNoiseSampler<'a>>,
    ) -> bool {
        let chunk_x = self.x;
        let chunk_z = self.z;
        let min_y = (self.generation_bottom_y() as i32).max(self.bottom_y() as i32);
        let height = self.generation_height().min(self.height());
        let position =
            global_cache.get_or_compute_structure_start(entry.structure, chunk_x, chunk_z, || {
                let hs = height_sampler.get_or_insert_with(|| {
                    crate::generation::structure::height_sampler::NoiseHeightSampler::new(generator)
                });
                let mns = multi_noise_sampler.get_or_insert_with(|| {
                    MultiNoiseSampler::generate(&generator.base_router.multi_noise)
                });
                let structure = Structure::get(&entry.structure);
                let context = StructureGeneratorContext {
                    random_config: Some(&generator.random_config),
                    seed: generator.random_config.seed as i64,
                    chunk_x,
                    chunk_z,
                    random: create_chunk_random(
                        generator.random_config.seed as i64,
                        chunk_x,
                        chunk_z,
                    ),
                    sea_level,
                    min_y,
                    height,
                    height_sampler: Some(hs),
                    structure_key: Some(entry.structure),
                    biome_at: None,
                };
                lazily_generate_structure(
                    &entry.structure,
                    structure,
                    context,
                    &generator.biome_supplier,
                    mns,
                )
            });

        if let Some(pos) = position {
            self.structure_starts
                .insert(entry.structure, StructureInstance::Start(pos));
            return true;
        }
        false
    }

    /// Vanilla `SerializableChunkData.packStructureData`: the starts this chunk holds, then
    /// for each structure the chunks whose start reaches into this one (`ChunkPos.asLong`).
    #[must_use]
    pub fn structures_tag(&self) -> pumpkin_nbt::compound::NbtCompound {
        use pumpkin_nbt::compound::NbtCompound;
        if let Some(loaded) = &self.loaded_structures {
            return loaded.clone();
        }
        let mut starts = NbtCompound::new();
        for (key, instance) in &self.structure_starts {
            if let StructureInstance::Start(pos) = instance {
                let collector = pos
                    .collector
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if collector.is_empty() {
                    continue;
                }
                let id = key.full_name();
                let start = collector.start_tag(self.x, self.z);
                starts.put_compound(&id, start);
            }
        }
        let mut grouped: Vec<(StructureKeys, Vec<i64>)> = Vec::new();
        for &(key, x, z) in &self.structure_reference_chunks {
            let packed = (i64::from(x) & 0xFFFF_FFFF) | ((i64::from(z) & 0xFFFF_FFFF) << 32);
            match grouped.iter_mut().find(|(k, _)| *k == key) {
                Some((_, chunks)) if chunks.contains(&packed) => {}
                Some((_, chunks)) => chunks.push(packed),
                None => grouped.push((key, vec![packed])),
            }
        }
        let mut references = NbtCompound::new();
        for (key, chunks) in grouped {
            references.put(
                &key.full_name(),
                pumpkin_nbt::tag::NbtTag::LongArray(chunks),
            );
        }
        let mut tag = NbtCompound::new();
        tag.put_compound("starts", starts);
        tag.put_compound("References", references);
        tag
    }

    /// Adds references to nearby structure starts that intersect this chunk.
    pub fn set_structure_references(&mut self, generator: &super::generator::VanillaGenerator) {
        debug_assert_eq!(self.stage, StagedChunkEnum::StructureStart);
        // Matches vanilla WorldGenerationContext:
        // minY = Math.max(heightAccessor.getMinY(), generator.getMinY())
        // height = Math.min(heightAccessor.getHeight(), generator.getGenDepth())
        let chunk_min_y = (self.generation_bottom_y() as i32).max(self.bottom_y() as i32);
        let chunk_height = self.generation_height().min(self.height());
        let references = Self::structure_references(
            generator,
            self.x,
            self.z,
            chunk_min_y,
            chunk_height,
            &|_| true,
        );

        for (key, start, (start_x, start_z)) in references {
            let pos = start.collector;
            self.structure_starts
                .entry(key)
                .or_insert_with(|| StructureInstance::Reference(pos.clone()));
            self.structure_references.push((key, pos));
            self.structure_reference_chunks
                .push((key, start_x, start_z));
        }

        self.stage = StagedChunkEnum::StructureReferences;
    }

    /// Structure starts whose bounding box reaches into the chunk, vanilla
    /// `ChunkGenerator.createReferences`, limited to the structures `wanted` accepts.
    #[expect(clippy::too_many_lines)]
    pub(crate) fn structure_references(
        generator: &super::generator::VanillaGenerator,
        chunk_x: i32,
        chunk_z: i32,
        chunk_min_y: i32,
        chunk_height: u16,
        wanted: &dyn Fn(StructureKeys) -> bool,
    ) -> Vec<(StructureKeys, StructurePosition, (i32, i32))> {
        let random_config = &generator.random_config;
        let settings = generator.settings;
        let noise_router = &generator.base_router;
        let global_cache = &generator.global_structure_cache;
        let calculator = &generator.structure_calculator;

        let start_x = chunk_pos::start_block_x(chunk_x);
        let start_z = chunk_pos::start_block_z(chunk_z);
        let end_x = start_x + 15;
        let end_z = start_z + 15;

        let seed = random_config.seed as i64;

        let base_supplier: &dyn BiomeSupplier = &generator.biome_supplier;
        let blender = Blender::empty();
        let biome_supplier = blender.get_biome_supplier(base_supplier);
        let mut multi_noise_sampler = None;
        let mut height_sampler = None;

        let mut references = Vec::new();
        let mut candidate_chunks = Vec::with_capacity(4);

        for (set_index, &(_, set)) in StructureSet::all().iter().enumerate() {
            if !generator.enabled_structure_sets.contains(&set_index)
                || !set.structures.iter().any(|entry| wanted(entry.structure))
            {
                continue;
            }

            candidate_chunks.clear();

            match &set.placement.placement_type {
                StructurePlacementType::RandomSpread(spread) => {
                    let min_rx = pumpkin_util::math::floor_div(chunk_x - 8, spread.spacing);
                    let max_rx = pumpkin_util::math::floor_div(chunk_x + 8, spread.spacing);
                    let min_rz = pumpkin_util::math::floor_div(chunk_z - 8, spread.spacing);
                    let max_rz = pumpkin_util::math::floor_div(chunk_z + 8, spread.spacing);

                    for rx in min_rx..=max_rx {
                        for rz in min_rz..=max_rz {
                            let (cx, cz) =
                                crate::generation::structure::placement::get_structure_chunk_in_region(
                                    spread,
                                    seed,
                                    rx,
                                    rz,
                                    set.placement.salt,
                                );
                            if (cx - chunk_x).abs() <= 8 && (cz - chunk_z).abs() <= 8 {
                                candidate_chunks.push((cx, cz));
                            }
                        }
                    }
                }
                StructurePlacementType::ConcentricRings(placement) => {
                    global_cache.collect_strongholds_in_range(
                        seed,
                        placement,
                        chunk_x,
                        chunk_z,
                        8,
                        &mut candidate_chunks,
                    );
                }
            }

            for &(candidate_chunk_x, candidate_chunk_z) in &candidate_chunks {
                if !should_generate_structure(
                    &set.placement,
                    calculator,
                    candidate_chunk_x,
                    candidate_chunk_z,
                    global_cache,
                ) {
                    continue;
                }

                let entries = if set.structures.len() == 1 {
                    set.structures.to_vec()
                } else {
                    Self::weighted_structure_order(
                        set.structures,
                        random_config.seed,
                        candidate_chunk_x,
                        candidate_chunk_z,
                    )
                };

                for entry in entries {
                    let structure = Structure::get(&entry.structure);

                    // A structure's placement depends only on its start chunk and the
                    // world seed, so cache it: otherwise every surrounding chunk whose
                    // references overlap it would re-run the (expensive) jigsaw
                    // expansion. `context` is only built on a cache miss.
                    let start_data = global_cache.get_or_compute_structure_start(
                        entry.structure,
                        candidate_chunk_x,
                        candidate_chunk_z,
                        || {
                            let hs = height_sampler.get_or_insert_with(|| {
                                crate::generation::structure::height_sampler::NoiseHeightSampler::new(
                                    generator,
                                )
                            });
                            let mns = multi_noise_sampler.get_or_insert_with(|| {
                                MultiNoiseSampler::generate(&noise_router.multi_noise)
                            });
                            let context = StructureGeneratorContext {
                                random_config: Some(&generator.random_config),
                                seed,
                                chunk_x: candidate_chunk_x,
                                chunk_z: candidate_chunk_z,
                                random: create_chunk_random(
                                    seed,
                                    candidate_chunk_x,
                                    candidate_chunk_z,
                                ),
                                sea_level: settings.sea_level,
                                min_y: chunk_min_y,
                                height: chunk_height,
                                height_sampler: Some(hs),
                                structure_key: Some(entry.structure),
                                biome_at: None,
                            };
                            lazily_generate_structure(
                                &entry.structure,
                                structure,
                                context,
                                &biome_supplier,
                                mns,
                            )
                        },
                    );

                    if let Some(start_data) = start_data {
                        if wanted(entry.structure)
                            && start_data
                                .get_adjusted_bounding_box(&entry.structure)
                                .intersects_raw_xz(start_x, start_z, end_x, end_z)
                        {
                            references.push((
                                entry.structure,
                                start_data,
                                (candidate_chunk_x, candidate_chunk_z),
                            ));
                        }
                        break;
                    }
                }
            }
        }

        references
    }

    const fn start_cell_x(&self, horizontal_cell_block_count: i32) -> i32 {
        self.start_block_x() / horizontal_cell_block_count
    }

    const fn start_cell_z(&self, horizontal_cell_block_count: i32) -> i32 {
        self.start_block_z() / horizontal_cell_block_count
    }

    const fn start_block_x(&self) -> i32 {
        start_block_x(self.x)
    }

    const fn start_block_z(&self) -> i32 {
        start_block_z(self.z)
    }
}

impl BlockAccessor for ProtoChunk {
    fn get_block(&self, position: &BlockPos) -> &'static Block {
        self.get_block_state(&position.0).to_block()
    }

    fn get_block_state(&self, position: &BlockPos) -> &'static BlockState {
        self.get_block_state(&position.0).to_state()
    }

    fn get_block_state_id(&self, position: &BlockPos) -> BlockStateId {
        self.get_block_state(&position.0)
    }

    fn get_block_and_state(&self, position: &BlockPos) -> (&'static Block, &'static BlockState) {
        let id = self.get_block_state(&position.0);
        BlockState::from_id_with_block(id)
    }
}

impl BlockPlacer for ProtoChunk {
    fn get_block_state(&self, pos: &Vector3<i32>) -> BlockStateId {
        self.get_block_state(pos)
    }

    fn set_block_state(&mut self, pos: &Vector3<i32>, state: &BlockState) {
        Self::set_block_state(self, pos.x, pos.y, pos.z, state);
    }

    fn add_block_entity(&mut self, _pos: &Vector3<i32>, nbt: NbtCompound) {
        Self::add_block_entity(self, nbt);
    }

    fn get_height(
        &self,
        heightmap: crate::generation::structure::template::processor::HeightmapType,
        x: i32,
        z: i32,
    ) -> Option<i32> {
        use crate::generation::structure::template::processor::HeightmapType as H;
        let heightmap = match heightmap {
            H::WorldSurfaceWg => HeightMap::WorldSurfaceWg,
            H::WorldSurface => HeightMap::WorldSurface,
            H::OceanFloorWg => HeightMap::OceanFloorWg,
            H::OceanFloor => HeightMap::OceanFloor,
            H::MotionBlocking => HeightMap::MotionBlocking,
            H::MotionBlockingNoLeaves => HeightMap::MotionBlockingNoLeaves,
        };
        Some(self.get_top_y(&heightmap, x, z))
    }

    fn schedule_fluid_tick(&mut self, pos: &Vector3<i32>, fluid: &'static Fluid, delay: u8) {
        // A generating chunk keeps its ticks until it becomes a full chunk, like the other
        // generation ticks here.
        Self::schedule_fluid_tick(self, pos.x, pos.y, pos.z, fluid, delay);
    }

    fn add_entity(&mut self, nbt: NbtCompound, finalize: bool) {
        self.add_structure_entity(nbt, finalize);
    }

    fn mark_pos_for_post_processing(&mut self, pos: &Vector3<i32>) {
        GenerationCache::mark_pos_for_post_processing(self, pos);
    }
}

impl GenerationCache for ProtoChunk {
    fn get_center_chunk_mut(&mut self) -> &mut ProtoChunk {
        self
    }
    fn get_center_chunk(&self) -> &ProtoChunk {
        self
    }
    fn get_chunk_mut(&mut self, cx: i32, cz: i32) -> Option<&mut ProtoChunk> {
        (cx == self.x && cz == self.z).then_some(self)
    }
    fn get_chunk(&self, cx: i32, cz: i32) -> Option<&ProtoChunk> {
        (cx == self.x && cz == self.z).then_some(self)
    }
    fn try_get_proto_chunk(&self, cx: i32, cz: i32) -> Option<&ProtoChunk> {
        self.get_chunk(cx, cz)
    }
    // A lone chunk is a cache of one chunk: like `Cache` outside its chunks, it reads air around
    // itself and ignores writes there.
    fn get_block_state(&self, pos: &Vector3<i32>) -> BlockStateId {
        if GenerationCache::get_chunk(self, pos.x >> 4, pos.z >> 4).is_none() {
            return BlockStateId::AIR;
        }
        Self::get_block_state(self, pos)
    }
    fn get_fluid_and_fluid_state(&self, pos: &Vector3<i32>) -> (&'static Fluid, FluidState) {
        Fluid::fluid_state_of(GenerationCache::get_block_state(self, pos))
    }
    fn set_block_state_raw(&mut self, pos: &Vector3<i32>, block_state: &BlockState) {
        if GenerationCache::get_chunk(self, pos.x >> 4, pos.z >> 4).is_some() {
            Self::set_block_state(self, pos.x, pos.y, pos.z, block_state);
        }
    }
    fn add_block_entity(&mut self, pos: &Vector3<i32>, nbt: NbtCompound) {
        if GenerationCache::get_chunk(self, pos.x >> 4, pos.z >> 4).is_some() {
            self.add_block_entity(nbt);
        }
    }
    fn top_motion_blocking_block_height_exclusive(&self, x: i32, z: i32) -> i32 {
        Self::top_motion_blocking_block_height_exclusive(self, x, z)
    }
    fn top_motion_blocking_block_no_leaves_height_exclusive(&self, x: i32, z: i32) -> i32 {
        Self::top_motion_blocking_block_no_leaves_height_exclusive(self, x, z)
    }
    fn get_top_y(&self, heightmap: &HeightMap, x: i32, z: i32) -> i32 {
        Self::get_top_y(self, heightmap, x, z)
    }
    fn top_block_height_exclusive(&self, x: i32, z: i32) -> i32 {
        Self::top_block_height_exclusive(self, x, z)
    }
    fn top_block_wg_height_exclusive(&self, x: i32, z: i32) -> i32 {
        Self::top_block_wg_height_exclusive(self, x, z)
    }
    fn ocean_floor_height_exclusive(&self, x: i32, z: i32) -> i32 {
        Self::ocean_floor_height_exclusive(self, x, z)
    }
    fn ocean_floor_wg_height_exclusive(&self, x: i32, z: i32) -> i32 {
        Self::ocean_floor_wg_height_exclusive(self, x, z)
    }
    fn is_air(&self, local_pos: &Vector3<i32>) -> bool {
        is_air(GenerationCache::get_block_state(self, local_pos))
    }
    fn get_biome_for_terrain_gen(&self, x: i32, y: i32, z: i32) -> &'static Biome {
        self.get_terrain_gen_biome(x, y, z)
    }
    fn get_blending_data(
        &self,
        _cx: i32,
        _cz: i32,
    ) -> Option<&crate::generation::blender::blending_data::BlendingData> {
        None
    }
    fn get_sea_level(&self) -> i32 {
        Self::get_sea_level(self)
    }
}

fn structure_entity_position(nbt: &NbtCompound) -> Option<(i32, i32, i32)> {
    let pos = nbt.get_list("Pos")?;
    let coordinate = |index: usize| {
        pos.get(index)?
            .extract_double()
            .map(|value| value.floor() as i32)
    };
    Some((coordinate(0)?, coordinate(1)?, coordinate(2)?))
}
