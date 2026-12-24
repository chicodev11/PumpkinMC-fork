use pumpkin_data::structures::{
    RandomSpreadStructurePlacement, StructurePlacement, StructurePlacementType, StructureSet,
};
use pumpkin_util::math::{floor_div, position::BlockPos};

use crate::generation::structure::placement::{
    GlobalStructureCache, StrongholdLayout, get_structure_chunk_in_region,
};

use super::WorldGenerator;

/// Block-level position of a found structure plus squared distance from the
/// search origin, used internally to track the running nearest candidate.
#[derive(Debug, Clone)]
pub struct FoundStructure {
    pub pos: BlockPos,
    pub distance_sq: f64,
}

/// Vanilla `StructurePlacement.getLocatePos`.
const fn locate_pos(placement: &StructurePlacement, chunk_x: i32, chunk_z: i32) -> BlockPos {
    let [x, y, z] = placement.locate_offset;
    BlockPos::new((chunk_x << 4) + x, y, (chunk_z << 4) + z)
}

/// Finds the block position of the nearest structure whose placement is listed
/// in `placements`, within `max_search_radius` chunk-region rings.
///
/// Mirrors the two-pass logic in vanilla's
/// `ChunkGenerator.findNearestMapStructure`:
///
/// 1. **Concentric-rings** placements (strongholds) are resolved in one pass
///    from the pre-computed [`GlobalStructureCache`].
/// 2. **Random-spread** placements are searched ring-by-ring outward, stopping
///    at the first radius that produces any result.
///
/// The best candidate from both passes is returned.
///
/// Returns [`StructureSearch::Pending`] while the stronghold positions are still
/// being computed, so the caller can retry instead of reporting a wrong result.
pub fn find_nearest_structure(
    origin: BlockPos,
    placements: &[&StructurePlacement],
    max_search_radius: i32,
    world_seed: i64,
    global_cache: &GlobalStructureCache,
) -> StructureSearch {
    if placements.is_empty() {
        return StructureSearch::NotFound;
    }

    let mut nearest: Option<FoundStructure> = None;

    // ── Pass 1: Concentric-rings (strongholds) ──────────────────────────────
    for p in placements {
        if matches!(p.placement_type, StructurePlacementType::ConcentricRings(_)) {
            match find_nearest_concentric(origin, p, global_cache) {
                ConcentricSearch::Pending => return StructureSearch::Pending,
                ConcentricSearch::Done(Some(found))
                    if nearest
                        .as_ref()
                        .is_none_or(|n| found.distance_sq < n.distance_sq) =>
                {
                    nearest = Some(found);
                }
                ConcentricSearch::Done(_) => {}
            }
        }
    }

    let random_spread: Vec<(&RandomSpreadStructurePlacement, &StructurePlacement)> = placements
        .iter()
        .filter_map(|p| {
            if let StructurePlacementType::RandomSpread(r) = &p.placement_type {
                Some((r, *p))
            } else {
                None
            }
        })
        .collect();

    if !random_spread.is_empty() {
        let chunk_origin_x = origin.0.x >> 4;
        let chunk_origin_z = origin.0.z >> 4;

        'radius: for radius in 0..=max_search_radius {
            for (spread, placement) in &random_spread {
                if let Some(found) = find_nearest_random_spread_at_radius(
                    origin,
                    chunk_origin_x,
                    chunk_origin_z,
                    radius,
                    world_seed,
                    spread,
                    placement,
                ) {
                    if nearest
                        .as_ref()
                        .is_none_or(|n| found.distance_sq < n.distance_sq)
                    {
                        nearest = Some(found);
                    }
                    break 'radius;
                }
            }
        }
    }

    nearest.map_or(StructureSearch::NotFound, |f| StructureSearch::Found(f.pos))
}

/// Result of [`find_nearest_structure`].
#[derive(Debug, Clone)]
pub enum StructureSearch {
    Found(BlockPos),
    NotFound,
    Pending,
}

/// Finds the nearest candidate that actually produces one of the structures searched for, trying
/// every placement at each radius before advancing to the next ring.
///
/// Returns the position along with which of the targets was found. Explorer maps and
/// `/locate structure` use this instead of pointing at a placement-only candidate whose biome may
/// reject the requested structure.
#[must_use]
pub fn find_nearest_structure_start_in_sets(
    origin: BlockPos,
    searches: &[(&StructureSet, &[pumpkin_data::structures::StructureKeys])],
    max_search_radius: i32,
    generator: &WorldGenerator,
) -> Option<(BlockPos, pumpkin_data::structures::StructureKeys)> {
    search_structure_starts(
        origin,
        searches,
        max_search_radius,
        generator,
        &mut |_, _, _| true,
    )
}

/// [`find_nearest_structure_start_in_sets`] that passes over a start `accept` refuses.
#[must_use]
pub fn find_nearest_structure_start_in_sets_accepting(
    origin: BlockPos,
    searches: &[(&StructureSet, &[pumpkin_data::structures::StructureKeys])],
    max_search_radius: i32,
    generator: &WorldGenerator,
    accept: &mut dyn FnMut(pumpkin_data::structures::StructureKeys, i32, i32) -> bool,
) -> Option<(BlockPos, pumpkin_data::structures::StructureKeys)> {
    search_structure_starts(origin, searches, max_search_radius, generator, accept)
}

#[expect(clippy::too_many_lines)]
fn search_structure_starts(
    origin: BlockPos,
    searches: &[(&StructureSet, &[pumpkin_data::structures::StructureKeys])],
    max_search_radius: i32,
    generator: &WorldGenerator,
    accept: &mut dyn FnMut(pumpkin_data::structures::StructureKeys, i32, i32) -> bool,
) -> Option<(BlockPos, pumpkin_data::structures::StructureKeys)> {
    use crate::{
        biome::BiomeSupplier,
        generation::{
            noise::router::multi_noise_sampler::MultiNoiseSampler,
            proto_chunk::ProtoChunk,
            structure::{
                height_sampler::NoiseHeightSampler,
                lazily_generate_structure,
                placement::should_generate_structure,
                structures::{StructureGeneratorContext, create_chunk_random},
            },
        },
    };
    use pumpkin_data::structures::Structure;

    let noise_generator = generator.structure_generator()?;
    let chunk_origin_x = origin.0.x >> 4;
    let chunk_origin_z = origin.0.z >> 4;
    let world_seed = noise_generator.random_config.seed as i64;
    let global_cache = &noise_generator.global_structure_cache;

    for radius in 0..=max_search_radius {
        let mut nearest: Option<(FoundStructure, pumpkin_data::structures::StructureKeys)> = None;
        'placement: for &(structure_set, target_structures) in searches {
            let StructurePlacementType::RandomSpread(placement) =
                &structure_set.placement.placement_type
            else {
                continue;
            };
            let region_origin_x = floor_div(chunk_origin_x, placement.spacing);
            let region_origin_z = floor_div(chunk_origin_z, placement.spacing);
            for region_x_offset in -radius..=radius {
                for region_z_offset in -radius..=radius {
                    if region_x_offset.abs() != radius && region_z_offset.abs() != radius {
                        continue;
                    }
                    let (chunk_x, chunk_z) = get_structure_chunk_in_region(
                        placement,
                        world_seed,
                        region_origin_x + region_x_offset,
                        region_origin_z + region_z_offset,
                        structure_set.placement.salt,
                    );
                    if !should_generate_structure(
                        &structure_set.placement,
                        &noise_generator.structure_calculator,
                        chunk_x,
                        chunk_z,
                        global_cache,
                    ) {
                        continue;
                    }

                    let start_at = |key| {
                        global_cache.get_or_compute_structure_start(key, chunk_x, chunk_z, || {
                            let settings = noise_generator.settings;
                            let mut height_sampler = NoiseHeightSampler::new(noise_generator);
                            let mut biome_sampler = MultiNoiseSampler::generate(
                                &noise_generator.base_router.multi_noise,
                            );
                            // The start lands in the cache chunk generation reads, so it
                            // must use this world's biome source like vanilla
                            // `StructureCheck.canCreateStructure` (the overworld's rejects
                            // every nether structure).
                            let biome_supplier: &dyn BiomeSupplier =
                                &noise_generator.biome_supplier;
                            let context = StructureGeneratorContext {
                                random_config: Some(&noise_generator.random_config),
                                seed: world_seed,
                                chunk_x,
                                chunk_z,
                                random: create_chunk_random(world_seed, chunk_x, chunk_z),
                                sea_level: settings.sea_level,
                                min_y: (settings.shape.min_y as i32)
                                    .max(noise_generator.dimension.min_y),
                                height: settings
                                    .shape
                                    .height
                                    .min(noise_generator.dimension.height as u16),
                                height_sampler: Some(&mut height_sampler),
                                structure_key: Some(key),
                                biome_at: None,
                            };
                            lazily_generate_structure(
                                &key,
                                Structure::get(&key),
                                context,
                                biome_supplier,
                                &mut biome_sampler,
                            )
                        })
                    };
                    // Like vanilla's `StructureCheck`, look further only where a target can
                    // start at all, so most candidates cost one build as before.
                    if !target_structures.iter().any(|&key| start_at(key).is_some()) {
                        continue;
                    }
                    // Chunk generation tries the set's structures in this seeded weighted
                    // order and keeps the first that can start, so that is the only one
                    // here. Fortresses and bastions share `nether_complexes`.
                    let Some(key) = ProtoChunk::weighted_structure_order(
                        structure_set.structures,
                        noise_generator.random_config.seed,
                        chunk_x,
                        chunk_z,
                    )
                    .into_iter()
                    .map(|entry| entry.structure)
                    .find(|&key| start_at(key).is_some())
                    .filter(|key| target_structures.contains(key)) else {
                        continue;
                    };
                    if !accept(key, chunk_x, chunk_z) {
                        continue;
                    }
                    let position = locate_pos(&structure_set.placement, chunk_x, chunk_z);
                    let dx = f64::from(position.0.x - origin.0.x);
                    let dz = f64::from(position.0.z - origin.0.z);
                    let found = FoundStructure {
                        pos: position,
                        distance_sq: dx * dx + dz * dz,
                    };
                    if nearest
                        .as_ref()
                        .is_none_or(|(current, _)| found.distance_sq < current.distance_sq)
                    {
                        nearest = Some((found, key));
                    }
                    // Vanilla takes the first of a ring, not the nearest.
                    continue 'placement;
                }
            }
        }
        if let Some((found, key)) = nearest {
            return Some((found.pos, key));
        }
    }
    None
}

fn find_nearest_concentric(
    origin: BlockPos,
    placement: &StructurePlacement,
    global_cache: &GlobalStructureCache,
) -> ConcentricSearch {
    // No block, callers run in server tasks and the tick, which shutdown waits on
    let strongholds = match global_cache.try_get_stronghold_chunks() {
        StrongholdLayout::Ready(strongholds) => strongholds,
        StrongholdLayout::Pending => return ConcentricSearch::Pending,
        StrongholdLayout::Failed => return ConcentricSearch::Done(None),
    };

    let ox = origin.0.x as f64;
    let oz = origin.0.z as f64;

    strongholds
        .iter()
        .map(|(cx, cz)| {
            // The nearest is told by the chunks' centres.
            let dx = f64::from((cx << 4) + 8) - ox;
            let dz = f64::from((cz << 4) + 8) - oz;
            FoundStructure {
                pos: locate_pos(placement, *cx, *cz),
                distance_sq: dx * dx + dz * dz,
            }
        })
        .min_by(|a, b| a.distance_sq.total_cmp(&b.distance_sq))
        .map_or(ConcentricSearch::Done(None), |found| {
            ConcentricSearch::Done(Some(found))
        })
}

/// Outcome of a stronghold lookup: the ring positions may still be computing.
enum ConcentricSearch {
    Pending,
    Done(Option<FoundStructure>),
}

fn find_nearest_random_spread_at_radius(
    origin: BlockPos,
    chunk_origin_x: i32,
    chunk_origin_z: i32,
    radius: i32,
    world_seed: i64,
    spread: &RandomSpreadStructurePlacement,
    placement: &StructurePlacement,
) -> Option<FoundStructure> {
    let spacing = spread.spacing;
    let ox = origin.0.x as f64;
    let oz = origin.0.z as f64;

    let mut best: Option<FoundStructure> = None;

    for rx_off in -radius..=radius {
        for rz_off in -radius..=radius {
            if rx_off.abs() != radius && rz_off.abs() != radius {
                continue;
            }

            let rx = floor_div(chunk_origin_x, spacing) + rx_off;
            let rz = floor_div(chunk_origin_z, spacing) + rz_off;

            let (struct_cx, struct_cz) =
                get_structure_chunk_in_region(spread, world_seed, rx, rz, placement.salt);

            let pos = locate_pos(placement, struct_cx, struct_cz);
            let (bx, bz) = (pos.0.x, pos.0.z);
            let dx = bx as f64 - ox;
            let dz = bz as f64 - oz;
            let dist_sq = dx * dx + dz * dz;

            if best.as_ref().is_none_or(|b| dist_sq < b.distance_sq) {
                best = Some(FoundStructure {
                    pos,
                    distance_sq: dist_sq,
                });
            }
        }
    }

    best
}

#[cfg(test)]
mod tests {
    use pumpkin_data::dimension::Dimension;
    use pumpkin_data::structures::{StructureKeys, StructureSet};
    use pumpkin_util::math::position::BlockPos;
    use pumpkin_util::world_seed::Seed;

    use super::super::{GeneratorInit, VanillaGenerator, WorldGenerator};
    use super::{find_nearest_structure_start_in_sets, locate_pos};
    use crate::generation::proto_chunk::ProtoChunk;

    #[test]
    fn maps_point_at_the_chest_of_a_buried_treasure() {
        assert_eq!(
            locate_pos(&StructureSet::BURIED_TREASURES.placement, 2, -1),
            BlockPos::new(41, 0, -7)
        );
        assert_eq!(
            locate_pos(&StructureSet::VILLAGES.placement, 2, -1),
            BlockPos::new(32, 0, -16)
        );
    }

    /// A nether structure resolves through the nether's biome source: with the
    /// overworld's, no candidate passed the fortress biome test, `/locate` found
    /// no fortress and cached the miss for chunk generation.
    #[test]
    fn nether_structure_starts_resolve() {
        let generator = WorldGenerator::Noise(Box::new(VanillaGenerator::new(
            Seed(13579),
            Dimension::THE_NETHER,
        )));
        let set =
            StructureSet::get("nether_complexes").expect("nether_complexes is a structure set");
        let found = find_nearest_structure_start_in_sets(
            BlockPos::new(0, 64, 0),
            &[(set, &[StructureKeys::Fortress])],
            8,
            &generator,
        );
        assert!(matches!(found, Some((_, StructureKeys::Fortress))));
    }

    /// Fortresses share `nether_complexes` with bastions, so a hit has to be a
    /// chunk where chunk generation really starts a fortress. The search starts
    /// on a bastion (chunk 11, -14 with seed 0) that a fortress could also have
    /// claimed. The chunk is built with a second generator so locate's cached
    /// starts can't answer for it.
    #[test]
    fn nether_fortress_is_where_chunk_generation_starts_one() {
        let nether = || {
            WorldGenerator::Noise(Box::new(VanillaGenerator::new(
                Seed(0),
                Dimension::THE_NETHER,
            )))
        };
        let locate_gen = nether();
        let chunk_gen = nether();
        let WorldGenerator::Noise(generator) = &chunk_gen else {
            unreachable!()
        };

        let (pos, key) = find_nearest_structure_start_in_sets(
            BlockPos::new(11 * 16, 64, -14 * 16),
            &[(&StructureSet::NETHER_COMPLEXES, &[StructureKeys::Fortress])],
            100,
            &locate_gen,
        )
        .expect("a fortress should be within range");
        assert_eq!(key, StructureKeys::Fortress);

        let mut chunk = ProtoChunk::new(pos.0.x >> 4, pos.0.z >> 4, &chunk_gen);
        chunk.step_to_biomes(generator);
        chunk.set_structure_starts(generator);
        assert!(
            chunk.has_structure(StructureKeys::Fortress),
            "no fortress starts in the chunk at {pos:?}"
        );
    }
}
