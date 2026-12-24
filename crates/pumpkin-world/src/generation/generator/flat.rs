use super::{FlatLayer, VanillaGenerator};
use crate::biome::{ActiveBiomeSupplier, FixedBiomeSupplier};
use crate::chunk_system::StagedChunkEnum;
use crate::generation::Seed;
use crate::generation::feature_order::FeatureOrder;
use crate::generation::positions::chunk_pos::{start_block_x, start_block_z};
use crate::generation::proto_chunk::{GenerationCache, ProtoChunk};
use crate::world::WorldPortalExt;
use pumpkin_data::block_properties::blocks_movement;
use pumpkin_data::chunk::Biome;
use pumpkin_data::dimension::Dimension;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::{Block, BlockId, BlockState};
use pumpkin_util::math::vector3::Vector3;

/// Vanilla `FlatLevelSource.getSeaLevel`.
const SEA_LEVEL: i32 = -63;

/// Vanilla `FlatLevelGeneratorSettings`.
#[derive(Clone, Debug, Default)]
pub struct FlatSettings {
    pub layers: Vec<FlatLayer>,
    pub biome: String,
    /// Whether the biome's own features are placed.
    pub features: bool,
    /// Whether lava lakes are placed.
    pub lakes: bool,
}

pub struct FlatGenerator {
    pub seed: u64,
    pub dimension: Dimension,
    pub layers: Vec<FlatLayer>,
    pub biome: String,
    /// The blocks of the terrain stage from the bottom up; air where a layer waits for the
    /// features.
    column: Vec<&'static BlockState>,
    /// The layers a heightmap does not see (carpets, snow), by their height above the bottom.
    /// The last feature step places them.
    thin_layers: Vec<(i32, &'static BlockState)>,
    /// What this world places its structures and features with: the terrain it knows is the
    /// column above.
    pub structures: VanillaGenerator,
}

impl FlatGenerator {
    /// A world of layers alone.
    #[must_use]
    pub fn new(seed: Seed, dimension: Dimension, layers: Vec<FlatLayer>, biome: String) -> Self {
        let settings = FlatSettings {
            layers,
            biome,
            ..Default::default()
        };
        Self::with_settings(seed, dimension, settings, Some(&[]))
    }

    /// Vanilla `FlatLevelSource`: without `structure_overrides` it places every structure set
    /// the biome allows.
    #[must_use]
    pub fn with_settings(
        seed: Seed,
        dimension: Dimension,
        settings: FlatSettings,
        structure_overrides: Option<&[String]>,
    ) -> Self {
        let name = settings
            .biome
            .strip_prefix("minecraft:")
            .unwrap_or(&settings.biome);
        let biome = Biome::from_name(name).unwrap_or(&Biome::PLAINS);

        let mut column = Vec::new();
        let mut thin_layers = Vec::new();
        for layer in &settings.layers {
            let state = Block::from_name(&layer.block)
                .map_or(Block::AIR.default_state, |block| block.default_state);
            let seen = blocks_movement(state, BlockId::from_state_id(state.id)) || is_fluid(state);
            for _ in 0..layer.height {
                if column.len() >= dimension.height as usize {
                    break;
                }
                if seen {
                    column.push(state);
                } else {
                    if !state.is_air() {
                        thin_layers.push((column.len() as i32, state));
                    }
                    column.push(Block::AIR.default_state);
                }
            }
        }
        let is_void = settings.layers.iter().all(|layer| {
            Block::from_name(&layer.block).is_none_or(|block| block.id == Block::AIR.id)
        });

        let mut structures = VanillaGenerator::with_biomes(
            seed,
            dimension.clone(),
            None,
            ActiveBiomeSupplier::Fixed(FixedBiomeSupplier::new(biome)),
            structure_overrides,
        );
        // Vanilla `FlatLevelSource` builds from 0 up, whatever the dimension's bottom is.
        let min_y = dimension.min_y.max(0);
        let mut noise_settings = structures.settings.clone();
        noise_settings.sea_level = SEA_LEVEL;
        noise_settings.shape.min_y = min_y as i16;
        noise_settings.shape.height = (dimension.min_y + dimension.height - min_y) as u16;
        // Generators live as long as their world, which is for good on a server.
        structures.settings = Box::leak(Box::new(noise_settings));
        structures.flat_column = Some(
            column
                .iter()
                .map(|&state| {
                    // Vanilla's column only says "solid".
                    if state.is_air() || is_fluid(state) {
                        state
                    } else {
                        Block::STONE.default_state
                    }
                })
                .collect(),
        );
        // Vanilla `ChunkGeneratorStructureState.createForFlat`: the rings don't use the seed.
        structures.global_structure_cache =
            std::mem::take(&mut structures.global_structure_cache).with_ring_seed(0);
        structures.feature_order = Some(std::sync::Arc::new(FeatureOrder::flat(
            biome,
            settings.features && (!is_void || biome.id == Biome::THE_VOID.id),
            settings.lakes,
        )));

        Self {
            seed: seed.0,
            dimension,
            layers: settings.layers,
            biome: settings.biome,
            column,
            thin_layers,
            structures,
        }
    }

    pub fn step_to_biomes(&self, chunk: &mut ProtoChunk) {
        let clean_biome = self.biome.strip_prefix("minecraft:").unwrap_or(&self.biome);
        let biome_id = Biome::from_name(clean_biome).map_or(Biome::PLAINS.id, |b| b.id);
        chunk.flat_biome_map.fill(biome_id);
        chunk.stage = StagedChunkEnum::Biomes;
    }

    pub fn step_to_noise(&self, chunk: &mut ProtoChunk) {
        let start_x = start_block_x(chunk.x);
        let start_z = start_block_z(chunk.z);
        let bottom_y = i32::from(chunk.bottom_y());
        for x in 0..16 {
            for z in 0..16 {
                for (y, state) in (bottom_y..).zip(&self.column) {
                    if !state.is_air() {
                        chunk.set_block_state(start_x + x, y, start_z + z, state);
                    }
                }
            }
        }
        chunk.stage = StagedChunkEnum::Noise;
    }

    pub const fn step_to_surface(&self, chunk: &mut ProtoChunk) {
        chunk.stage = StagedChunkEnum::Surface;
    }

    pub const fn step_to_carvers(&self, chunk: &mut ProtoChunk) {
        chunk.snapshot_wg_heightmaps();
        chunk.stage = StagedChunkEnum::Carvers;
    }

    /// Vanilla `ChunkGenerator.applyBiomeDecoration` with the features of
    /// `FlatLevelGeneratorSettings.adjustGenerationSettings`.
    pub fn step_to_features<T: GenerationCache>(
        &self,
        cache: &mut T,
        block_registry: &dyn WorldPortalExt,
    ) {
        ProtoChunk::generate_features_and_structure_ordered(
            cache,
            block_registry,
            &self.structures.random_config,
            self.structures.feature_order.as_deref(),
        );
        // Vanilla `FillLayerFeature`.
        let chunk = cache.get_center_chunk();
        let (start_x, start_z) = (start_block_x(chunk.x), start_block_z(chunk.z));
        let bottom_y = i32::from(chunk.bottom_y());
        for &(height, state) in &self.thin_layers {
            for x in 0..16 {
                for z in 0..16 {
                    let pos = Vector3::new(start_x + x, bottom_y + height, start_z + z);
                    if cache.is_air(&pos) {
                        cache.set_block_state(&pos, state);
                    }
                }
            }
        }
    }
}

fn is_fluid(state: &BlockState) -> bool {
    !Fluid::fluid_state_of(state.id).1.is_empty
}

#[cfg(test)]
mod tests {
    use pumpkin_data::structures::{StructureKeys, StructureSet};

    use super::*;
    use crate::generation::generator::WorldGenerator;
    use crate::generation::structure::height_sampler::NoiseHeightSampler;
    use crate::generation::structure::structures::HeightSampler;

    fn layer(block: &str, height: i32) -> FlatLayer {
        FlatLayer {
            block: block.to_string(),
            height,
        }
    }

    #[test]
    fn structures_stand_on_the_layers() {
        let settings = FlatSettings {
            layers: vec![
                layer("minecraft:bedrock", 1),
                layer("minecraft:dirt", 3),
                layer("minecraft:snow", 1),
            ],
            biome: "minecraft:snowy_plains".to_string(),
            ..Default::default()
        };
        let generator = FlatGenerator::with_settings(Seed(0), Dimension::OVERWORLD, settings, None);
        assert_eq!(generator.thin_layers, [(4, Block::SNOW.default_state)]);
        let mut heights = NoiseHeightSampler::new(&generator.structures);
        assert_eq!(heights.estimate_height(100, -100), -60);
        assert_eq!(heights.estimate_ocean_floor_height(100, -100), -61);
        drop(heights);

        let villages = StructureSet::all()
            .iter()
            .position(|(name, _)| *name == "villages")
            .unwrap();
        let world = WorldGenerator::Flat(Box::new(generator));
        assert!(world.can_locate_structure(villages, StructureKeys::VillageSnowy));
        assert!(!world.can_locate_structure(villages, StructureKeys::VillageDesert));
    }

    #[test]
    fn overrides_choose_the_structures() {
        let world = |overrides: Option<&[String]>| {
            let settings = FlatSettings {
                layers: vec![layer("minecraft:grass_block", 1)],
                biome: "minecraft:plains".to_string(),
                ..Default::default()
            };
            FlatGenerator::with_settings(Seed(0), Dimension::OVERWORLD, settings, overrides)
                .structures
                .enabled_structure_sets
                .len()
        };
        assert_eq!(world(Some(&[])), 0);
        assert_eq!(world(Some(&["minecraft:villages".to_string()])), 1);
        assert!(world(None) > 1);
    }
}
