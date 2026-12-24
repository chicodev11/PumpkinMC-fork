use pumpkin_data::BlockState;
use pumpkin_data::dimension::Dimension;
use pumpkin_data::material_rule::MaterialRule;
use pumpkin_data::noise_router::BaseNoiseRouters;
use pumpkin_data::noise_settings::NoiseSettings;

use super::noise::router::proto_noise_router::{ProtoNoiseRouters, ProtoVeinRouter};
use crate::generation::proto_chunk::TerrainCache;
use crate::generation::{GlobalRandomConfig, Seed};

pub mod biome_finder;
pub mod structure_finder;

pub trait GeneratorInit {
    fn new(seed: Seed, dimension: Dimension) -> Self;
}

use pumpkin_data::structures::{StructureKeys, StructurePlacementCalculator, StructureSet};
use rustc_hash::{FxHashMap, FxHashSet};

use std::sync::Arc;

use crate::chunk_system::StagedChunkEnum;
use crate::generation::proto_chunk::ProtoChunk;

pub mod flat;

#[derive(Clone, Debug)]
pub struct FlatLayer {
    pub block: String,
    pub height: i32,
}

pub trait CustomChunkGenerator: Send + Sync {
    fn dimension(&self) -> &Dimension;
    fn seed(&self) -> u64;
    fn default_block(&self) -> &'static BlockState {
        pumpkin_data::Block::AIR.default_state
    }
    fn biome_mixer_seed(&self) -> i64 {
        0
    }
    fn global_structure_cache(
        &self,
    ) -> Option<&crate::generation::structure::placement::GlobalStructureCache> {
        None
    }

    fn step_to_biomes(&self, chunk: &mut ProtoChunk) {
        chunk.stage = StagedChunkEnum::Biomes;
    }

    fn step_to_noise(&self, chunk: &mut ProtoChunk) {
        chunk.stage = StagedChunkEnum::Noise;
    }

    fn step_to_surface(&self, chunk: &mut ProtoChunk) {
        chunk.stage = StagedChunkEnum::Surface;
    }

    fn step_to_carvers(&self, chunk: &mut ProtoChunk) {
        chunk.snapshot_wg_heightmaps();
        chunk.stage = StagedChunkEnum::Carvers;
    }

    fn step_to_features(
        &self,
        cache: &mut crate::chunk_system::generation_cache::Cache,
        _block_registry: &dyn crate::world::WorldPortalExt,
    ) {
        let mid = ((cache.size * cache.size) >> 1) as usize;
        cache.chunks[mid].get_proto_chunk_mut().stage = StagedChunkEnum::Features;
    }

    fn set_structure_starts(&self, _chunk: &mut ProtoChunk) {}
    fn set_structure_references(&self, _chunk: &mut ProtoChunk) {}
}

pub enum WorldGenerator {
    Noise(Box<VanillaGenerator>),
    Flat(Box<flat::FlatGenerator>),
    Custom(Arc<dyn CustomChunkGenerator>),
}

impl WorldGenerator {
    /// Vanilla `Level.getBiome` from the biome source, for positions whose chunks may not
    /// exist (explorer map previews): the biome zoom picks the noise cell, the source decides.
    /// `None` for flat and custom generators.
    #[must_use]
    pub fn noise_biomes_at(
        &self,
        positions: &[(i32, i32, i32)],
    ) -> Option<Vec<&'static pumpkin_data::chunk::Biome>> {
        use crate::biome::BiomeSupplier;
        use crate::generation::noise::router::multi_noise_sampler::MultiNoiseSampler;
        let Self::Noise(generator) = self else {
            return None;
        };
        let mut sampler = MultiNoiseSampler::generate(&generator.base_router.multi_noise);
        Some(
            positions
                .iter()
                .map(|&(x, y, z)| {
                    let cell = crate::generation::biome::get_biome_blend(
                        generator.dimension.min_y as i16,
                        generator.dimension.height as u16,
                        generator.biome_mixer_seed,
                        x,
                        y,
                        z,
                    );
                    generator
                        .biome_supplier
                        .biome(cell.x, cell.y, cell.z, &mut sampler)
                })
                .collect(),
        )
    }

    /// The generator that places this world's structures and features; `None` for plugins' ones.
    #[must_use]
    pub fn structure_generator(&self) -> Option<&VanillaGenerator> {
        match self {
            Self::Noise(noise_gen) => Some(noise_gen),
            Self::Flat(flat_gen) => Some(&flat_gen.structures),
            Self::Custom(_) => None,
        }
    }

    #[must_use]
    pub fn dimension(&self) -> &Dimension {
        match self {
            Self::Noise(noise_gen) => &noise_gen.dimension,
            Self::Flat(flat_gen) => &flat_gen.dimension,
            Self::Custom(custom_gen) => custom_gen.dimension(),
        }
    }

    #[must_use]
    pub fn seed(&self) -> u64 {
        match self {
            Self::Noise(noise_gen) => noise_gen.random_config.seed,
            Self::Flat(flat_gen) => flat_gen.seed,
            Self::Custom(custom_gen) => custom_gen.seed(),
        }
    }

    /// See [`VanillaGenerator::can_locate_structure`]. Other generators keep every structure.
    #[must_use]
    pub fn can_locate_structure(&self, set_index: usize, key: StructureKeys) -> bool {
        self.structure_generator()
            .is_none_or(|generator| generator.can_locate_structure(set_index, key))
    }

    /// Whether a piece of one of the `wanted` structures covers `pos`.
    #[must_use]
    pub fn has_structure_piece_at(
        &self,
        pos: pumpkin_util::math::position::BlockPos,
        wanted: &[StructureKeys],
    ) -> bool {
        self.structure_generator()
            .is_some_and(|generator| generator.has_structure_piece_at(pos, wanted))
    }

    #[must_use]
    pub fn global_structure_cache(
        &self,
    ) -> Option<&crate::generation::structure::placement::GlobalStructureCache> {
        match self {
            Self::Noise(noise_gen) => Some(&noise_gen.global_structure_cache),
            Self::Flat(flat_gen) => Some(&flat_gen.structures.global_structure_cache),
            Self::Custom(custom_gen) => custom_gen.global_structure_cache(),
        }
    }

    #[must_use]
    pub fn find_spawn_position(&self) -> pumpkin_util::math::position::BlockPos {
        match self {
            Self::Noise(noise_gen) => noise_gen.find_spawn_position(),
            _ => pumpkin_util::math::position::BlockPos::ZERO,
        }
    }
}

/// A coordinate warp applied to vanilla noise terrain: the block at (x, z) gets the terrain
/// shape and biome vanilla has at the warped position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoiseWarp {
    /// Turns (x, z) around the center by `strength` * r / 1000 radians, r being the distance
    /// to the center.
    Spiral {
        strength: f64,
        center_x: f64,
        center_z: f64,
    },
}

impl NoiseWarp {
    /// The position whose vanilla noise the block at (`x`, `z`) uses.
    #[must_use]
    pub fn apply(&self, x: f64, z: f64) -> (f64, f64) {
        match *self {
            Self::Spiral {
                strength,
                center_x,
                center_z,
            } => {
                let dx = x - center_x;
                let dz = z - center_z;
                let angle = strength * dx.hypot(dz) / 1000.0;
                let (sin, cos) = angle.sin_cos();
                (
                    center_x + dx * cos - dz * sin,
                    center_z + dx * sin + dz * cos,
                )
            }
        }
    }
}

pub struct VanillaGenerator {
    pub random_config: GlobalRandomConfig,
    /// Bends the terrain shape and biomes (plugin `noise-warped` worlds); vanilla has none.
    pub warp: Option<NoiseWarp>,
    /// Runs on each chunk right after the vanilla biome stage and may replace its biomes
    /// (plugin `noise-with-plugin-biomes` worlds); vanilla has none.
    pub biome_populator: Option<Arc<dyn crate::generation::populator::BiomePopulator>>,
    pub base_router: ProtoNoiseRouters,
    pub dimension: Dimension,
    pub settings: &'static NoiseSettings,
    pub surface_rule: &'static MaterialRule,
    /// Ore vein rules with data pack density functions, ready to sample.
    pub custom_ore_veins: Vec<(
        &'static pumpkin_data::noise_router::BaseVeinRouter,
        ProtoVeinRouter,
    )>,
    pub biome_supplier: crate::biome::ActiveBiomeSupplier,
    pub biome_mixer_seed: i64,

    pub terrain_cache: TerrainCache,

    pub default_block: &'static BlockState,

    pub global_structure_cache: crate::generation::structure::placement::GlobalStructureCache,
    pub structure_calculator: StructurePlacementCalculator,
    pub structure_allowed_biomes: FxHashMap<usize, Vec<u16>>,
    pub enabled_structure_sets: FxHashSet<usize>,
    pub uniform_carvers: Option<&'static [&'static pumpkin_data::carver::CarverConfig]>,
    pub possible_biomes: FxHashSet<u16>,
    /// The feature order of a biome source a data pack defines; vanilla's sources use the
    /// built-in orders.
    pub feature_order: Option<Arc<crate::generation::feature_order::FeatureOrder>>,
    /// The blocks of every column from the dimension's bottom up, for a flat world.
    pub flat_column: Option<Vec<&'static BlockState>>,
}

impl VanillaGenerator {
    /// Structure starts that reference the chunk (their bounding box reaches into it), like the
    /// `References` a vanilla chunk stores, limited to the structures `wanted` accepts. Starts are
    /// rebuilt from the seed through the global structure cache.
    #[must_use]
    pub fn structure_references_at(
        &self,
        chunk_x: i32,
        chunk_z: i32,
        wanted: &dyn Fn(pumpkin_data::structures::StructureKeys) -> bool,
    ) -> Vec<(
        pumpkin_data::structures::StructureKeys,
        crate::generation::structure::structures::StructurePosition,
    )> {
        let shape = self.settings.shape.trim_height(
            self.dimension.min_y as i16,
            (self.dimension.min_y + self.dimension.height) as u16,
        );
        let min_y = i32::from(shape.min_y).max(self.dimension.min_y);
        let height = shape.height.min(self.dimension.height as u16);
        crate::ProtoChunk::structure_references(self, chunk_x, chunk_z, min_y, height, wanted)
            .into_iter()
            .map(|(key, start, _)| (key, start))
            .collect()
    }

    /// [`Self::structure_references_at`] with each start's chunk.
    #[must_use]
    pub fn structure_starts_referencing(
        &self,
        chunk_x: i32,
        chunk_z: i32,
        wanted: &dyn Fn(pumpkin_data::structures::StructureKeys) -> bool,
    ) -> Vec<(
        pumpkin_data::structures::StructureKeys,
        crate::generation::structure::structures::StructurePosition,
        (i32, i32),
    )> {
        let shape = self.settings.shape.trim_height(
            self.dimension.min_y as i16,
            (self.dimension.min_y + self.dimension.height) as u16,
        );
        let min_y = i32::from(shape.min_y).max(self.dimension.min_y);
        let height = shape.height.min(self.dimension.height as u16);
        crate::ProtoChunk::structure_references(self, chunk_x, chunk_z, min_y, height, wanted)
    }

    /// Whether `/locate` may look for `key` through the set at `set_index`, like vanilla
    /// `ChunkGeneratorStructureState.getPlacementsForStructure`: the set has to generate in
    /// this dimension and one of the structure's own biomes has to be possible here.
    #[must_use]
    pub fn can_locate_structure(&self, set_index: usize, key: StructureKeys) -> bool {
        self.enabled_structure_sets.contains(&set_index)
            && ProtoChunk::structure_biomes(key)
                .iter()
                .any(|biome| self.possible_biomes.contains(biome))
    }

    /// Whether a piece of one of the `wanted` structures covers `pos`.
    #[must_use]
    pub fn has_structure_piece_at(
        &self,
        pos: pumpkin_util::math::position::BlockPos,
        wanted: &[StructureKeys],
    ) -> bool {
        let dimension = &self.dimension;
        let bottom_y = dimension.min_y as i16;
        let shape = self
            .settings
            .shape
            .trim_height(bottom_y, (dimension.min_y + dimension.height) as u16);
        let min_y = i32::from(shape.min_y.max(bottom_y));
        let height = shape.height.min(dimension.height as u16);
        ProtoChunk::structure_references(self, pos.0.x >> 4, pos.0.z >> 4, min_y, height, &|key| {
            wanted.contains(&key)
        })
        .iter()
        .any(|(_, start, _)| {
            start
                .collector
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .pieces
                .iter()
                .any(|piece| piece.bounding_box().contains_pos(&pos.0))
        })
    }

    #[must_use]
    pub fn find_spawn_position(&self) -> pumpkin_util::math::position::BlockPos {
        if self.settings.spawn_target.is_empty() {
            return pumpkin_util::math::position::BlockPos::ZERO;
        }
        let mut sampler =
            crate::generation::noise::router::multi_noise_sampler::MultiNoiseSampler::generate(
                &self.base_router.multi_noise,
            );
        crate::biome::position_finder::SpawnFinder::find_spawn_position(
            self.settings.spawn_target,
            &mut sampler,
        )
    }

    #[must_use]
    pub fn new_with_settings(
        seed: Seed,
        dimension: Dimension,
        settings_name: Option<&str>,
    ) -> Self {
        Self::new_with_all_settings(seed, dimension, settings_name, None, None)
    }

    #[must_use]
    pub fn new_with_all_settings(
        seed: Seed,
        dimension: Dimension,
        settings_name: Option<&str>,
        biome_source: Option<&crate::world_info::BiomeSource>,
        structure_overrides: Option<&[String]>,
    ) -> Self {
        let biome_supplier =
            crate::biome::ActiveBiomeSupplier::from_biome_source(biome_source, &dimension);
        Self::with_biomes(
            seed,
            dimension,
            settings_name,
            biome_supplier,
            structure_overrides,
        )
    }

    #[expect(clippy::too_many_lines)]
    fn with_biomes(
        seed: Seed,
        dimension: Dimension,
        settings_name: Option<&str>,
        biome_supplier: crate::biome::ActiveBiomeSupplier,
        structure_overrides: Option<&[String]>,
    ) -> Self {
        // Settings a data pack changed or added compile from data; the rest are generated.
        let compiled = settings_name.and_then(crate::generation::datapack::noise_settings);
        let settings = compiled
            .map(|compiled| compiled.settings)
            .or_else(|| settings_name.and_then(NoiseSettings::from_name))
            .unwrap_or_else(|| NoiseSettings::from_dimension(&dimension));
        let surface_rule = compiled
            .map(|compiled| compiled.surface_rule)
            .or_else(|| settings_name.and_then(MaterialRule::from_name))
            .unwrap_or_else(|| MaterialRule::from_dimension(&dimension));
        let random_config = GlobalRandomConfig::new(seed.0, settings.legacy_random_source);

        let base = compiled
            .map(|compiled| compiled.routers)
            .or_else(|| settings_name.and_then(BaseNoiseRouters::from_name))
            .unwrap_or_else(|| BaseNoiseRouters::from_dimension(&dimension));
        let terrain_cache = TerrainCache::from_random(&random_config);

        // 26.4 noise only says "solid" (`NoiseColumn.SOLID`); the material rule picks the block.
        let default_block = pumpkin_data::Block::STONE.default_state;
        let base_router = ProtoNoiseRouters::generate(base, &random_config);
        let custom_ore_veins = crate::generation::surface::rule::custom_ore_veins(surface_rule)
            .into_iter()
            .map(|router| {
                let proto = ProtoVeinRouter {
                    full_component_stack: ProtoNoiseRouters::generate_proto_stack(
                        router.full_component_stack,
                        &random_config,
                    ),
                    vein_toggle: router.vein_toggle,
                    vein_ridged: router.vein_ridged,
                    vein_gap: router.vein_gap,
                };
                (router, proto)
            })
            .collect();
        let biome_mixer_seed = crate::biome::hash_seed(seed.0);

        let mut structure_allowed_biomes = FxHashMap::default();
        for (i, (_, set)) in StructureSet::all().iter().enumerate() {
            structure_allowed_biomes.insert(
                i,
                crate::generation::proto_chunk::ProtoChunk::get_allowed_biomes(set),
            );
        }

        let possible_biomes = biome_supplier.possible_biomes();
        let uniform_carvers = {
            let mut iter = possible_biomes
                .iter()
                .filter_map(|&id| pumpkin_data::chunk::Biome::from_id(id as u8).map(|b| b.carvers));
            iter.next().map_or(Some(&[][..]), |first| {
                iter.all(|carvers| {
                    std::ptr::eq(first, carvers)
                        || (first.len() == carvers.len()
                            && first
                                .iter()
                                .zip(carvers.iter())
                                .all(|(&a, &b)| std::ptr::eq(a, b)))
                })
                .then_some(first)
            })
        };
        let enabled_structure_sets: FxHashSet<usize> = StructureSet::all()
            .iter()
            .enumerate()
            .filter_map(|(index, &(name, _))| {
                let has_biomes = structure_allowed_biomes[&index]
                    .iter()
                    .any(|biome| possible_biomes.contains(biome));
                let selected = structure_overrides.is_none_or(|overrides| {
                    overrides
                        .iter()
                        .any(|value| value.strip_prefix("minecraft:").unwrap_or(value) == name)
                });
                (has_biomes && selected).then_some(index)
            })
            .collect();

        // Vanilla `ChunkGeneratorStructureState` places every dimension's concentric rings with its
        // own biome source, so any dimension whose biomes hold strongholds searches their rings.
        let strongholds_enabled = StructureSet::all()
            .iter()
            .position(|&(name, _)| name == "strongholds")
            .is_some_and(|index| enabled_structure_sets.contains(&index));
        let global_structure_cache = if strongholds_enabled {
            // A data pack may change the strongholds' rings.
            match StructureSet::get("strongholds").map(|set| &set.placement.placement_type) {
                Some(pumpkin_data::structures::StructurePlacementType::ConcentricRings(rings)) => {
                    crate::generation::structure::placement::GlobalStructureCache::with_background_strongholds(
                        seed.0 as i64,
                        rings,
                        &base_router.multi_noise,
                    )
                }
                _ => crate::generation::structure::placement::GlobalStructureCache::new(),
            }
        } else {
            crate::generation::structure::placement::GlobalStructureCache::new()
        }
        .with_ring_router(&base_router.multi_noise, biome_supplier);

        Self {
            random_config,
            warp: None,
            biome_populator: None,
            base_router,
            dimension,
            settings,
            surface_rule,
            custom_ore_veins,
            biome_supplier,
            biome_mixer_seed,
            terrain_cache,
            default_block,
            global_structure_cache,
            structure_calculator: StructurePlacementCalculator::new(seed.0 as i64),
            structure_allowed_biomes,
            enabled_structure_sets,
            uniform_carvers,
            possible_biomes,
            feature_order: match &biome_supplier {
                crate::biome::ActiveBiomeSupplier::Fixed(fixed) => {
                    Some(std::slice::from_ref(&fixed.biome))
                }
                supplier => supplier.data_pack_biome_order(),
            }
            .map(|biomes| {
                Arc::new(crate::generation::feature_order::FeatureOrder::for_biomes(
                    biomes,
                ))
            }),
            flat_column: None,
        }
    }
}

impl GeneratorInit for VanillaGenerator {
    fn new(seed: Seed, dimension: Dimension) -> Self {
        Self::new_with_settings(seed, dimension, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_generator_settings() {
        let seed = Seed(42);

        // Default overworld
        let default_gen = VanillaGenerator::new_with_settings(seed, Dimension::OVERWORLD, None);
        assert_eq!(*default_gen.settings, NoiseSettings::OVERWORLD);

        // Amplified preset
        let amplified_gen = VanillaGenerator::new_with_settings(
            seed,
            Dimension::OVERWORLD,
            Some("minecraft:amplified"),
        );
        assert_eq!(*amplified_gen.settings, NoiseSettings::AMPLIFIED);

        // Large biomes preset
        let large_biomes_gen = VanillaGenerator::new_with_settings(
            seed,
            Dimension::OVERWORLD,
            Some("minecraft:large_biomes"),
        );
        assert_eq!(*large_biomes_gen.settings, NoiseSettings::LARGE_BIOMES);

        // Nether
        let nether_gen = VanillaGenerator::new_with_settings(
            seed,
            Dimension::THE_NETHER,
            Some("minecraft:nether"),
        );
        assert_eq!(*nether_gen.settings, NoiseSettings::NETHER);

        // End
        let end_gen =
            VanillaGenerator::new_with_settings(seed, Dimension::THE_END, Some("minecraft:end"));
        assert_eq!(*end_gen.settings, NoiseSettings::END);
    }

    #[test]
    fn vanilla_generator_structure_overrides() {
        let seed = Seed(42);

        // Default biome source keeps only compatible structure sets.
        let all_gen =
            VanillaGenerator::new_with_all_settings(seed, Dimension::OVERWORLD, None, None, None);
        assert!(!all_gen.enabled_structure_sets.is_empty());

        // Overrides with villages only
        let village_overrides = vec!["minecraft:villages".to_string()];
        let filtered_gen = VanillaGenerator::new_with_all_settings(
            seed,
            Dimension::OVERWORLD,
            None,
            None,
            Some(&village_overrides),
        );
        let enabled = filtered_gen.enabled_structure_sets;
        let village_idx = StructureSet::all()
            .iter()
            .position(|&(n, _)| n == "villages")
            .unwrap();
        let mineshaft_idx = StructureSet::all()
            .iter()
            .position(|&(n, _)| n == "mineshafts")
            .unwrap();
        assert!(enabled.contains(&village_idx));
        assert!(!enabled.contains(&mineshaft_idx));

        let void_source = crate::world_info::BiomeSource::Fixed {
            biome: "minecraft:the_void".to_string(),
            biome_type: "minecraft:fixed".to_string(),
        };
        let void_gen = VanillaGenerator::new_with_all_settings(
            seed,
            Dimension::OVERWORLD,
            None,
            Some(&void_source),
            Some(&village_overrides),
        );
        assert!(void_gen.enabled_structure_sets.is_empty());
    }

    #[test]
    fn other_dimensions_do_not_calculate_overworld_strongholds() {
        for dimension in [Dimension::THE_NETHER, Dimension::THE_END] {
            let generator = VanillaGenerator::new(Seed(42), dimension);
            let world_gen = WorldGenerator::Noise(Box::new(generator));
            let mut chunk = ProtoChunk::new(0, 0, &world_gen);
            let WorldGenerator::Noise(generator) = &world_gen else {
                unreachable!()
            };
            chunk.step_to_biomes(generator);
            chunk.set_structure_starts(generator);
            chunk.set_structure_references(generator);
            assert!(
                generator
                    .global_structure_cache
                    .get_stronghold_chunks()
                    .is_empty()
            );
        }
    }

    #[test]
    fn vanilla_generator_fixed_biome_source() {
        use crate::biome::BiomeSupplier;

        let seed = Seed(42);
        let biome_source = crate::world_info::BiomeSource::Fixed {
            biome: "minecraft:desert".to_string(),
            biome_type: "minecraft:fixed".to_string(),
        };

        let desert_gen = VanillaGenerator::new_with_all_settings(
            seed,
            Dimension::OVERWORLD,
            None,
            Some(&biome_source),
            None,
        );

        let mut sampler =
            crate::generation::noise::router::multi_noise_sampler::MultiNoiseSampler::generate(
                &desert_gen.base_router.multi_noise,
            );
        let sampled_biome = desert_gen.biome_supplier.biome(0, 64, 0, &mut sampler);
        assert_eq!(sampled_biome.registry_id, "desert");
    }
}
