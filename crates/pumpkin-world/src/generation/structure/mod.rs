use pumpkin_data::{
    noise_settings::NoiseSettings,
    structures::{Structure, StructureKeys},
    tag::{RegistryKey, get_tag_ids},
};

use crate::{
    ProtoChunk,
    biome::BiomeSupplier,
    generation::{
        biome_coords,
        generator::WorldGenerator,
        noise::router::multi_noise_sampler::MultiNoiseSampler,
        structure::structures::{
            StructureGenerator, StructureGeneratorContext, StructurePosition,
            buried_treasure::BuriedTreasureGenerator,
            create_chunk_random,
            desert_pyramid::DesertPyramidGenerator,
            end_city::EndCityGenerator,
            igloo::IglooGenerator,
            jigsaw::JigsawGenerator,
            jigsaw_placement::{
                DimensionPadding, JigsawPlacement, LiquidSettings, MaxDistance, PoolAliasLookup,
            },
            jungle_temple::JungleTempleGenerator,
            mansion::MansionGenerator,
            mineshaft::MineshaftGenerator,
            nether_fortress::NetherFortressGenerator,
            nether_fossil::NetherFossilGenerator,
            ocean_monument::{OceanMonumentGenerator, has_valid_biomes},
            ocean_ruin::OceanRuinGenerator,
            ruined_portal::RuinedPortalGenerator,
            shipwreck::ShipwreckGenerator,
            stronghold::StrongholdGenerator,
            swamp_hut::SwampHutGenerator,
        },
    },
};

use height_sampler::NoiseHeightSampler;
use pumpkin_util::math::position::BlockPos;

pub(crate) mod height_sampler;
pub mod piece;
pub mod placement;
pub mod reference_order;
pub mod shiftable_piece;
pub mod structures;
pub mod template;

/// Creates a structure position by dispatching to the appropriate generator.
/// Does NOT perform biome validation — callers that require it should add
/// their own check after calling this function.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn generate_structure_position(
    key: &StructureKeys,
    structure: &Structure,
    context: StructureGeneratorContext<'_>,
) -> Option<StructurePosition> {
    generate_structure_position_checked(*key, structure, context, |_| true)
}

#[must_use]
#[allow(clippy::too_many_lines)]
fn generate_structure_position_checked(
    key: StructureKeys,
    structure: &Structure,
    context: StructureGeneratorContext<'_>,
    is_valid_biome: impl FnOnce(pumpkin_util::math::position::BlockPos) -> bool,
) -> Option<StructurePosition> {
    match key {
        StructureKeys::BuriedTreasure => {
            BuriedTreasureGenerator::get_structure_position(&BuriedTreasureGenerator, context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::SwampHut => {
            SwampHutGenerator::get_structure_position(&SwampHutGenerator, context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::Stronghold => {
            StrongholdGenerator::get_structure_position(&StrongholdGenerator, context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::Fortress => {
            NetherFortressGenerator::get_structure_position(&NetherFortressGenerator, context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::NetherFossil => {
            NetherFossilGenerator::get_structure_position(&NetherFossilGenerator, context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::Igloo => IglooGenerator::get_structure_position(&IglooGenerator, context)
            .filter(|pos| is_valid_biome(pos.start_pos)),
        StructureKeys::DesertPyramid => DesertPyramidGenerator
            .get_structure_position(context)
            .filter(|pos| is_valid_biome(pos.start_pos)),
        StructureKeys::JunglePyramid => JungleTempleGenerator
            .get_structure_position(context)
            .filter(|pos| is_valid_biome(pos.start_pos)),
        StructureKeys::VillagePlains
        | StructureKeys::VillageDesert
        | StructureKeys::VillageSavanna
        | StructureKeys::VillageSnowy
        | StructureKeys::VillageTaiga
        | StructureKeys::AbandonedCampBambooJungle
        | StructureKeys::AbandonedCampBirchForest
        | StructureKeys::AbandonedCampCherryGrove
        | StructureKeys::AbandonedCampDappledForest
        | StructureKeys::AbandonedCampFlowerForest
        | StructureKeys::AbandonedCampForest
        | StructureKeys::AbandonedCampMeadow
        | StructureKeys::AbandonedCampOldGrowthBirchForest
        | StructureKeys::AbandonedCampOldGrowthPineTaiga
        | StructureKeys::AbandonedCampOldGrowthSpruceTaiga
        | StructureKeys::AbandonedCampPaleGarden
        | StructureKeys::AbandonedCampSavanna
        | StructureKeys::AbandonedCampSnowyTaiga
        | StructureKeys::AbandonedCampSparseJungle
        | StructureKeys::AbandonedCampSwamp
        | StructureKeys::AbandonedCampTaiga
        | StructureKeys::AbandonedCampWindsweptForest
        | StructureKeys::AbandonedCampWoodedBadlands
        | StructureKeys::AncientCity
        | StructureKeys::BastionRemnant
        | StructureKeys::PillagerOutpost
        | StructureKeys::TrailRuins
        | StructureKeys::TrialChambers => {
            let (Some(start_pool), Some(size)) = (structure.start_pool, structure.size) else {
                return None;
            };
            let mut generator =
                JigsawGenerator::new(start_pool, size).with_pool_aliases(structure.pool_aliases);
            if structure.use_expansion_hack.unwrap_or(false) {
                generator = generator.with_expansion_hack(true);
            }
            if let Some(start_jigsaw_name) = structure.start_jigsaw_name {
                generator = generator.with_start_jigsaw(start_jigsaw_name);
            }
            generator.get_structure_position_checked(context, is_valid_biome)
        }
        StructureKeys::Shipwreck | StructureKeys::ShipwreckBeached => {
            let generator = ShipwreckGenerator {
                is_beached: structure
                    .is_beached
                    .unwrap_or(key == StructureKeys::ShipwreckBeached),
            };
            generator
                .get_structure_position(context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::RuinedPortal
        | StructureKeys::RuinedPortalDesert
        | StructureKeys::RuinedPortalJungle
        | StructureKeys::RuinedPortalSwamp
        | StructureKeys::RuinedPortalMountain
        | StructureKeys::RuinedPortalOcean
        | StructureKeys::RuinedPortalNether => {
            let generator = RuinedPortalGenerator { variant: key };
            generator
                .get_structure_position(context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::OceanRuinCold | StructureKeys::OceanRuinWarm => {
            let generator = OceanRuinGenerator {
                is_warm: structure
                    .biome_temp
                    .map_or(key == StructureKeys::OceanRuinWarm, |t| t == "warm"),
                // Vanilla's `OceanRuinStructure` reads both probabilities from the structure's
                // data (26.3: large 0.3, cluster 0.9).
                large_probability: structure.large_probability.unwrap_or(0.3),
                cluster_probability: structure.cluster_probability.unwrap_or(0.9),
            };
            generator
                .get_structure_position(context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
        StructureKeys::EndCity => EndCityGenerator
            .get_structure_position(context)
            .filter(|pos| is_valid_biome(pos.start_pos)),
        StructureKeys::Mansion => MansionGenerator
            .get_structure_position(context)
            .filter(|pos| is_valid_biome(pos.start_pos)),
        StructureKeys::Monument => OceanMonumentGenerator
            .get_structure_position(context)
            .filter(|pos| is_valid_biome(pos.start_pos)),
        StructureKeys::Mineshaft | StructureKeys::MineshaftMesa => {
            let generator = MineshaftGenerator {
                is_mesa: structure
                    .mineshaft_type
                    .map_or(key == StructureKeys::MineshaftMesa, |t| t == "mesa"),
            };
            generator
                .get_structure_position(context)
                .filter(|pos| is_valid_biome(pos.start_pos))
        }
    }
}

#[must_use]
pub fn try_generate_structure(
    key: &StructureKeys,
    structure: &Structure,
    seed: i64,
    chunk: &ProtoChunk,
    sea_level: i32,
    height_sampler: Option<&mut dyn crate::generation::structure::structures::HeightSampler>,
) -> Option<StructurePosition> {
    let biomes = get_tag_ids(
        RegistryKey::WorldgenBiome,
        structure
            .biomes
            .strip_prefix('#')
            .unwrap_or(structure.biomes),
    )?;
    let random = create_chunk_random(seed, chunk.x, chunk.z);
    let context = StructureGeneratorContext {
        seed,
        chunk_x: chunk.x,
        chunk_z: chunk.z,
        random,
        sea_level,
        min_y: (chunk.generation_bottom_y() as i32).max(chunk.bottom_y() as i32),
        height: chunk.generation_height().min(chunk.height()),
        height_sampler,
        structure_key: Some(*key),
        biome_at: None,
    };
    generate_structure_position_checked(*key, structure, context, |start_pos| {
        let biome_y = biome_coords::from_block(start_pos.0.y);
        let biome_height = (chunk.height() >> 2) as i32;
        let biome_bottom = biome_coords::from_block(chunk.bottom_y() as i32);
        let clamped_biome_y = biome_y.clamp(biome_bottom, biome_bottom + biome_height - 1);

        let current_biome = chunk.get_biome_id(
            biome_coords::from_block(start_pos.0.x),
            clamped_biome_y,
            biome_coords::from_block(start_pos.0.z),
        ) as u16;

        biomes.contains(&current_biome)
    })
}

/// Runs `run` with the context vanilla's `Structure.GenerationContext` gives a start in the
/// chunk: the world's seed, the chunk's random and the generator's terrain heights. A generator
/// without noise has no heights to sample.
fn with_start_context<R>(
    generator: &WorldGenerator,
    key: Option<StructureKeys>,
    seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    run: impl FnOnce(StructureGeneratorContext<'_>) -> R,
) -> R {
    let dimension = generator.dimension();
    let settings = match generator {
        WorldGenerator::Noise(generator) => generator.settings,
        _ => NoiseSettings::from_dimension(dimension),
    };
    let mut height_sampler = match generator {
        WorldGenerator::Noise(generator) => Some(NoiseHeightSampler::new(generator)),
        _ => None,
    };
    run(StructureGeneratorContext {
        seed,
        chunk_x,
        chunk_z,
        random: create_chunk_random(seed, chunk_x, chunk_z),
        sea_level: settings.sea_level,
        min_y: i32::from(settings.shape.min_y).max(dimension.min_y),
        height: settings.shape.height.min(dimension.height as u16),
        height_sampler: height_sampler.as_mut().map(|sampler| sampler as _),
        structure_key: key,
        biome_at: None,
    })
}

/// Vanilla's `Structure.generate` as `/place structure` calls it.
///
/// The structure starts in the chunk with the world's seed and terrain, and every biome is
/// valid for it. A structure that looks for its own biomes (the ocean monument) still does.
#[must_use]
pub fn generate_structure_at(
    generator: &WorldGenerator,
    key: StructureKeys,
    seed: i64,
    chunk_x: i32,
    chunk_z: i32,
) -> Option<StructurePosition> {
    let structure = Structure::get(&key);
    let position = with_start_context(generator, Some(key), seed, chunk_x, chunk_z, |context| {
        if let WorldGenerator::Noise(generator) = generator {
            generate_with_biome_source(
                key,
                structure,
                context,
                &generator.biome_supplier,
                &mut MultiNoiseSampler::generate(&generator.base_router.multi_noise),
                |_| true,
            )
        } else {
            generate_structure_position(&key, structure, context)
        }
    })?;
    // A start without pieces is vanilla's `StructureStart.INVALID_START`.
    let empty = position
        .collector
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pieces
        .is_empty();
    (!empty).then_some(position)
}

/// The pieces of vanilla's `JigsawPlacement.generateJigsaw`, which `/place jigsaw` runs.
#[must_use]
pub fn generate_jigsaw_at(
    generator: &WorldGenerator,
    seed: i64,
    pool: &str,
    target: &str,
    max_depth: i32,
    position: BlockPos,
) -> Option<StructurePosition> {
    let (chunk_x, chunk_z) = (position.0.x >> 4, position.0.z >> 4);
    with_start_context(generator, None, seed, chunk_x, chunk_z, |mut context| {
        JigsawPlacement::add_pieces(
            &mut context,
            pool,
            Some(target),
            max_depth,
            position,
            false,
            false,
            &MaxDistance::new(128),
            DimensionPadding::ZERO,
            LiquidSettings::ApplyWaterlog,
            &PoolAliasLookup::default(),
        )
    })
}

#[must_use]
pub fn lazily_generate_structure(
    key: &StructureKeys,
    structure: &Structure,
    context: StructureGeneratorContext,
    biome_supplier: &dyn BiomeSupplier,
    multi_noise_sampler: &mut MultiNoiseSampler,
) -> Option<StructurePosition> {
    let biomes = get_tag_ids(
        RegistryKey::WorldgenBiome,
        structure
            .biomes
            .strip_prefix('#')
            .unwrap_or(structure.biomes),
    )?;
    generate_with_biome_source(
        *key,
        structure,
        context,
        biome_supplier,
        multi_noise_sampler,
        |biome| biomes.contains(&biome),
    )
}

fn generate_with_biome_source(
    key: StructureKeys,
    structure: &Structure,
    mut context: StructureGeneratorContext,
    biome_supplier: &dyn BiomeSupplier,
    multi_noise_sampler: &mut MultiNoiseSampler,
    is_valid_biome: impl FnOnce(u16) -> bool,
) -> Option<StructurePosition> {
    if key == StructureKeys::Monument {
        let center_x = crate::generation::positions::chunk_pos::get_center_x(context.chunk_x);
        let center_z = crate::generation::positions::chunk_pos::get_center_z(context.chunk_z);
        let start_y = context
            .height_sampler
            .as_deref_mut()
            .map_or(context.sea_level, |sampler| {
                sampler.estimate_ocean_floor_height(center_x, center_z)
            });
        if !has_valid_biomes(
            biome_supplier,
            multi_noise_sampler,
            context.chunk_x,
            context.chunk_z,
            context.sea_level,
            start_y,
        ) {
            return None;
        }
    }

    // One lookup serves the structure (a ruined portal's coldness) and the biome test.
    let lookup = std::cell::RefCell::new(|x: i32, y: i32, z: i32| {
        biome_supplier.biome(
            biome_coords::from_block(x),
            biome_coords::from_block(y),
            biome_coords::from_block(z),
            multi_noise_sampler,
        )
    });
    let mut biome_at = |x: i32, y: i32, z: i32| (lookup.borrow_mut())(x, y, z);
    let context = StructureGeneratorContext {
        seed: context.seed,
        chunk_x: context.chunk_x,
        chunk_z: context.chunk_z,
        random: context.random,
        sea_level: context.sea_level,
        min_y: context.min_y,
        height: context.height,
        height_sampler: context.height_sampler.map(|sampler| {
            sampler as &mut dyn crate::generation::structure::structures::HeightSampler
        }),
        structure_key: context.structure_key,
        biome_at: Some(&mut biome_at),
    };
    generate_structure_position_checked(key, structure, context, |start_pos| {
        let biome = (lookup.borrow_mut())(start_pos.0.x, start_pos.0.y, start_pos.0.z);
        is_valid_biome(biome.id as u16)
    })
}
