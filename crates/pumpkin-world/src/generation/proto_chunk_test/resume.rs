#![allow(clippy::print_stdout, clippy::needless_pass_by_value)]

use crate::chunk_system::{
    chunk_state::{Chunk, StagedChunkEnum},
    generation_cache::SurfaceBiomeNeighborhood,
};
use crate::generation::{
    biome_coords, generator::WorldGenerator, get_world_gen, proto_chunk::ProtoChunk,
};
use pumpkin_data::dimension::Dimension;
use pumpkin_util::world_seed::Seed;

use super::surface_biomes;

#[test]
fn terrain_biome_lookup_crosses_chunk_boundary() {
    use pumpkin_data::chunk::Biome;

    let seed = Seed(1_786_192_857_164_469_025);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    let mut north = ProtoChunk::new(84, 599, &world_gen);
    let mut south = ProtoChunk::new(84, 600, &world_gen);
    north.step_to_biomes(generator);
    south.step_to_biomes(generator);

    // Biome zoom selects absolute quart (338, 17, 2399) on both sides of z=9600.
    // Vanilla resolves that quart through the owning chunk. It must not wrap the quart
    // coordinate into the chunk whose surface is currently being generated.
    let expected = north.get_biome_id(338, 17, 2399);
    assert_eq!(expected, Biome::SAVANNA.id);
    assert_eq!(north.get_terrain_gen_biome_id(1354, 68, 9599), expected);

    let mut surface_biomes = SurfaceBiomeNeighborhood::new(south.x, south.z);
    for chunk_x in south.x - 1..=south.x + 1 {
        for chunk_z in south.z - 1..=south.z + 1 {
            let mut chunk = ProtoChunk::new(chunk_x, chunk_z, &world_gen);
            chunk.step_to_biomes(generator);
            if (chunk_x, chunk_z) == (north.x, north.z) {
                // Make stored authority observably differ from a fresh biome-source sample.
                let index = chunk.local_biome_pos_to_biome_index(
                    338i32.rem_euclid(4),
                    17 - biome_coords::from_block(chunk.bottom_y() as i32),
                    2399i32.rem_euclid(4),
                );
                chunk.flat_biome_map[index] = Biome::DESERT.id;
            }
            assert!(surface_biomes.push_chunk(&Chunk::Proto(Box::new(chunk))));
        }
    }
    south.upscale_biomes(&surface_biomes);
    assert_eq!(
        south.get_terrain_gen_biome_id(1354, 68, 9600),
        Biome::DESERT.id
    );
}

#[test]
fn generation_cache_resolves_blended_biome_through_owning_chunk() {
    use crate::chunk_system::{Chunk, generation_cache::Cache};
    use crate::generation::proto_chunk::GenerationCache;
    use pumpkin_data::chunk::Biome;

    let seed = Seed(1_786_192_857_164_469_025);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    let mut cache = Cache::new(83, 599, 3);
    for chunk_x in 83..=85 {
        for chunk_z in 599..=601 {
            let mut chunk = ProtoChunk::new(chunk_x, chunk_z, &world_gen);
            chunk.step_to_biomes(generator);
            cache.chunks.push(Chunk::Proto(Box::new(chunk)));
        }
    }

    assert_eq!(
        cache.get_biome_for_terrain_gen(1354, 68, 9600).id,
        Biome::SAVANNA.id
    );
}

/// Verifies that references use the structure selected for the shared Nether start.
#[test]
fn nether_complex_references_use_selected_structure() {
    use crate::generation::structure::placement::get_structure_chunk_in_region;
    use pumpkin_data::structures::{StructureKeys, StructurePlacementType, StructureSet};

    let seed = Seed(0);
    let world_gen = get_world_gen(
        seed,
        Dimension::THE_NETHER,
        false,
        Vec::new(),
        String::new(),
    );
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };
    let set = &StructureSet::NETHER_COMPLEXES;
    let StructurePlacementType::RandomSpread(spread) = &set.placement.placement_type else {
        unreachable!()
    };

    for region_x in 0..8 {
        for region_z in 0..8 {
            let (chunk_x, chunk_z) = get_structure_chunk_in_region(
                spread,
                seed.0 as i64,
                region_x,
                region_z,
                set.placement.salt,
            );
            let mut proto = ProtoChunk::new(chunk_x, chunk_z, &world_gen);
            proto.step_to_biomes(generator);
            proto.set_structure_starts(generator);

            if !proto.has_structure(StructureKeys::BastionRemnant) {
                continue;
            }

            proto.set_structure_references(generator);
            assert!(proto.has_structure(StructureKeys::BastionRemnant));
            assert!(!proto.has_structure(StructureKeys::Fortress));
            return;
        }
    }

    panic!("no bastion remnant start found in sampled nether complex regions");
}

/// Verifies that structure references survive a partial-generation round trip.
#[test]
fn structure_references_are_rebuilt_when_resuming_generation() {
    use crate::chunk_system::chunk_state::Chunk;
    use pumpkin_config::lighting::LightingEngineConfig;
    use pumpkin_data::structures::StructureKeys;

    let seed = Seed(1_782_124_772_053_846_960);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    // This chunk contains the far edge of a monument starting at (-553, 173).
    let mut proto = ProtoChunk::new(-553, 174, &world_gen);
    proto.step_to_biomes(generator);
    proto.set_structure_starts(generator);
    proto.set_structure_references(generator);
    assert!(proto.has_structure(StructureKeys::Monument));

    let mut staged = Chunk::Proto(Box::new(proto));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };

    let resumed = ProtoChunk::from_chunk_data(&chunk_data, &world_gen);
    assert_eq!(resumed.stage, StagedChunkEnum::StructureReferences);
    assert!(resumed.has_structure(StructureKeys::Monument));
}

#[test]
fn block_entities_survive_chunk_data_resume() {
    use crate::chunk_system::chunk_state::Chunk;
    use pumpkin_config::lighting::LightingEngineConfig;
    use pumpkin_nbt::compound::NbtCompound;

    let seed = Seed(4242);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());

    let mut proto = ProtoChunk::new(3, -2, &world_gen);
    let mut chest = NbtCompound::new();
    chest.put_string("id", "minecraft:chest".to_string());
    chest.put_int("x", 49);
    chest.put_int("y", 64);
    chest.put_int("z", -31);
    proto.add_block_entity(chest);

    let mut staged = Chunk::Proto(Box::new(proto));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };

    let resumed = ProtoChunk::from_chunk_data(&chunk_data, &world_gen);
    assert_eq!(resumed.pending_block_entities.len(), 1);
    assert_eq!(
        resumed.pending_block_entities[0].get_string("id"),
        Some("minecraft:chest")
    );

    let mut staged_again = Chunk::Proto(Box::new(resumed));
    staged_again.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_again) = staged_again else {
        unreachable!()
    };
    assert_eq!(chunk_again.pending_block_entities.lock().unwrap().len(), 1);
}

// Regression test for transposed heightmaps during Noise-stage chunk resume.
// Flat terrain cannot expose this bug, so use a sloped chunk.
#[test]
fn heightmap_roundtrip_through_chunk_data_resume() {
    use crate::chunk_system::chunk_state::Chunk;
    use pumpkin_config::lighting::LightingEngineConfig;
    use pumpkin_util::math::vector3::Vector3;

    let seed = Seed(1779920288596261407);
    let (cx, cz) = (67i32, 63i32);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    let mut proto = ProtoChunk::new(cx, cz, &world_gen);
    proto.step_to_biomes(generator);
    proto.set_structure_starts(generator);
    proto.set_structure_references(generator);
    proto.step_to_noise(generator);

    let mut expected_heights = [[0i32; 16]; 16];
    for z in 0..16i32 {
        for x in 0..16i32 {
            expected_heights[z as usize][x as usize] = proto.top_block_height_exclusive(x, z);
        }
    }

    let mut staged = Chunk::Proto(Box::new(proto));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };
    // Vanilla has one `terrain` status for noise, surface and carvers: a chunk part way through
    // it is saved before it and generates its terrain again.
    assert_eq!(
        chunk_data.status,
        pumpkin_data::chunk::ChunkStatus::NoiseBiomes
    );

    let mut resumed = ProtoChunk::from_chunk_data(&chunk_data, &world_gen);
    assert_eq!(resumed.stage, StagedChunkEnum::StructureReferences);

    let mut height_mismatches = 0;
    for z in 0..16i32 {
        for x in 0..16i32 {
            let expected = expected_heights[z as usize][x as usize];
            let got = resumed.top_block_height_exclusive(x, z);
            if got != expected {
                height_mismatches += 1;
            }
        }
    }
    assert_eq!(
        height_mismatches, 0,
        "heightmap corrupted by save/load roundtrip (transposed or lost)"
    );

    let surface_biomes = surface_biomes(&world_gen, cx, cz);
    resumed.step_to_noise(generator);
    resumed.step_to_surface(generator, &surface_biomes);

    let mut fresh = ProtoChunk::new(cx, cz, &world_gen);
    fresh.step_to_biomes(generator);
    fresh.set_structure_starts(generator);
    fresh.set_structure_references(generator);
    fresh.step_to_noise(generator);
    fresh.step_to_surface(generator, &surface_biomes);

    let bottom = fresh.bottom_y() as i32;
    let top = bottom + fresh.height() as i32;
    let mut surface_mismatches = 0;
    for lz in 0..16i32 {
        for lx in 0..16i32 {
            let (wx, wz) = (cx * 16 + lx, cz * 16 + lz);
            for y in (bottom..top).rev() {
                let f = fresh.get_block_state(&Vector3::new(wx, y, wz)).to_state();
                if f.is_air() || f.is_liquid() {
                    continue;
                }
                let r = resumed.get_block_state(&Vector3::new(wx, y, wz)).to_state();
                if f.id != r.id {
                    surface_mismatches += 1;
                }
                break;
            }
        }
    }
    assert_eq!(
        surface_mismatches, 0,
        "resumed chunk surface differs from uninterrupted generation (stone-trail bug)"
    );
}

// A chunk saved after its terrain resumes at features: surface and carvers do not run twice.
#[test]
fn terrain_resumes_after_carvers_with_its_ticks() {
    use pumpkin_config::lighting::LightingEngineConfig;

    let seed = Seed(1779920288596261407);
    let (cx, cz) = (67i32, 63i32);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    let mut proto = ProtoChunk::new(cx, cz, &world_gen);
    proto.step_to_biomes(generator);
    proto.set_structure_starts(generator);
    proto.set_structure_references(generator);
    proto.step_to_noise(generator);
    proto.step_to_surface(generator, &surface_biomes(&world_gen, cx, cz));
    proto.step_to_carvers();
    let (x, y, z) = (cx * 16 + 3, 40, cz * 16 + 5);
    proto.schedule_fluid_tick(x, y, z, &pumpkin_data::fluid::Fluid::WATER, 0);
    proto.schedule_block_tick(x, y + 1, z, &pumpkin_data::Block::OAK_LEAVES, 1);

    let mut staged = Chunk::Proto(Box::new(proto));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };
    assert_eq!(chunk_data.status, pumpkin_data::chunk::ChunkStatus::Terrain);

    let resumed = ProtoChunk::from_chunk_data(&chunk_data, &world_gen);
    assert_eq!(resumed.stage, StagedChunkEnum::Carvers);
    assert_eq!(resumed.fluid_ticks.len(), 1);
    assert_eq!(resumed.block_ticks.len(), 1);
}

// Guards the bulk block copy in `from_chunk_data`. The ocean floor heightmap is not saved,
// so an ocean chunk (floor below the water surface) shows whether it is rebuilt correctly.
#[test]
fn blocks_and_ocean_floor_survive_chunk_data_resume() {
    use pumpkin_config::lighting::LightingEngineConfig;

    let seed = Seed(1_782_124_772_053_846_960);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    let mut proto = ProtoChunk::new(-553, 174, &world_gen);
    proto.step_to_biomes(generator);
    proto.set_structure_starts(generator);
    proto.set_structure_references(generator);
    proto.step_to_noise(generator);
    assert_ne!(
        proto.flat_ocean_floor_height_map, proto.flat_surface_height_map,
        "test chunk must have water above its ocean floor"
    );

    let height = i32::from(proto.height());
    let expected_ocean_floor = proto.flat_ocean_floor_height_map;
    let mut expected_blocks = Vec::with_capacity((height * 256) as usize);
    for x in 0..16 {
        for y in 0..height {
            for z in 0..16 {
                expected_blocks.push(proto.get_block_state_raw(x, y, z));
            }
        }
    }

    let mut staged = Chunk::Proto(Box::new(proto));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };
    let resumed = ProtoChunk::from_chunk_data(&chunk_data, &world_gen);

    let mut resumed_blocks = Vec::with_capacity(expected_blocks.len());
    for x in 0..16 {
        for y in 0..height {
            for z in 0..16 {
                resumed_blocks.push(resumed.get_block_state_raw(x, y, z));
            }
        }
    }
    assert!(
        resumed_blocks == expected_blocks,
        "blocks changed in the round trip"
    );
    assert_eq!(resumed.flat_ocean_floor_height_map, expected_ocean_floor);
}

/// The chunk `structures` tag has vanilla's layout: the start chunk keeps the monument start
/// with its pieces, every chunk it reaches lists the start chunk in `References`, and both
/// chunk formats keep the tag.
#[test]
fn structures_tag_matches_vanilla_layout() {
    use crate::chunk::ChunkData;
    use pumpkin_config::lighting::LightingEngineConfig;
    use pumpkin_nbt::tag::NbtTag;
    use pumpkin_util::math::vector2::Vector2;

    let seed = Seed(1_782_124_772_053_846_960);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };
    // `ChunkPos.asLong` of (-553, 173)
    let start_chunk = (i64::from(-553) & 0xFFFF_FFFF) | (i64::from(173) << 32);

    let mut start = ProtoChunk::new(-553, 173, &world_gen);
    start.step_to_biomes(generator);
    start.set_structure_starts(generator);
    start.set_structure_references(generator);
    let tag = start.structures_tag();
    let monument = tag
        .get_compound("starts")
        .and_then(|starts| starts.get_compound("minecraft:monument"))
        .expect("monument start");
    assert_eq!(monument.get_int("ChunkX"), Some(-553));
    assert_eq!(monument.get_int("ChunkZ"), Some(173));
    assert_eq!(monument.get_int("references"), Some(0));
    let children = monument.get_list("Children").expect("children");
    let Some(NbtTag::Compound(building)) = children.first() else {
        panic!("no monument piece");
    };
    assert_eq!(building.get_string("id"), Some("minecraft:omb"));
    assert!(matches!(building.get("BB"), Some(NbtTag::IntArray(bb)) if bb.len() == 6));
    assert!(building.get_int("O").is_some_and(|o| (0..4).contains(&o)));
    assert_eq!(building.get_int("GD"), Some(0));
    let references = |tag: &pumpkin_nbt::compound::NbtCompound| match tag
        .get_compound("References")
        .and_then(|refs| refs.get("minecraft:monument"))
    {
        Some(NbtTag::LongArray(chunks)) => chunks.clone(),
        other => panic!("no monument references: {other:?}"),
    };
    assert!(references(&tag).contains(&start_chunk));

    let mut edge = ProtoChunk::new(-553, 174, &world_gen);
    edge.step_to_biomes(generator);
    edge.set_structure_starts(generator);
    edge.set_structure_references(generator);
    let edge_tag = edge.structures_tag();
    assert!(
        edge_tag
            .get_compound("starts")
            .is_some_and(|starts| starts.get_compound("minecraft:monument").is_none())
    );
    assert_eq!(references(&edge_tag), vec![start_chunk]);

    let mut staged = Chunk::Proto(Box::new(start));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };
    let stored = chunk_data.structures.lock().unwrap().clone();
    assert_eq!(stored, tag);
    let position = Vector2::new(-553, 173);
    for bytes in [
        chunk_data.internal_to_bytes(),
        chunk_data.internal_to_pump_bytes(),
    ] {
        let read = ChunkData::internal_from_bytes(&bytes, position).expect("chunk reads back");
        assert_eq!(*read.structures.lock().unwrap(), tag);
    }
}

/// A village start saves its jigsaw pieces with vanilla's `pool_element` codec.
#[test]
fn village_start_saves_jigsaw_pieces() {
    use crate::generation::structure::placement::get_structure_chunk_in_region;
    use pumpkin_data::structures::{StructurePlacementType, StructureSet};
    use pumpkin_nbt::tag::NbtTag;

    let seed = Seed(0);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };
    let set = &StructureSet::VILLAGES;
    let StructurePlacementType::RandomSpread(spread) = &set.placement.placement_type else {
        unreachable!()
    };
    for region_x in 0..8 {
        for region_z in 0..8 {
            let (chunk_x, chunk_z) = get_structure_chunk_in_region(
                spread,
                seed.0 as i64,
                region_x,
                region_z,
                set.placement.salt,
            );
            let mut proto = ProtoChunk::new(chunk_x, chunk_z, &world_gen);
            proto.step_to_biomes(generator);
            proto.set_structure_starts(generator);
            let tag = proto.structures_tag();
            let Some(starts) = tag.get_compound("starts") else {
                continue;
            };
            let Some((_, NbtTag::Compound(start))) = starts
                .child_tags
                .iter()
                .find(|(id, _)| id.starts_with("minecraft:village_"))
            else {
                continue;
            };
            let children = start.get_list("Children").expect("children");
            assert!(!children.is_empty());
            for child in children {
                let NbtTag::Compound(piece) = child else {
                    panic!("piece is not a compound");
                };
                assert_eq!(piece.get_string("id"), Some("minecraft:jigsaw"));
                assert!(piece.get_int("PosX").is_some());
                assert!(piece.get_string("rotation").is_some());
                assert!(piece.get_list("junctions").is_some());
                let element = piece.get_compound("pool_element").expect("pool element");
                let element_type = element.get_string("element_type").expect("element type");
                assert!(element_type.starts_with("minecraft:"), "{element_type}");
                if element_type == "minecraft:single_pool_element"
                    || element_type == "minecraft:legacy_single_pool_element"
                {
                    let location = element.get_string("location").expect("location");
                    assert!(location.starts_with("minecraft:village/"), "{location}");
                    // A named list, or vanilla's unnamed empty one saved in place.
                    assert!(
                        element.get_string("processors").is_some()
                            || element
                                .get_compound("processors")
                                .is_some_and(|list| list.get_list("processors").is_some())
                    );
                    assert!(element.get_string("projection").is_some());
                }
            }
            return;
        }
    }
    panic!("no village start found in sampled regions");
}

/// A chunk saved at or after its features keeps its `structures` tag (starts and references)
/// across a resume, which does not rebuild them.
#[test]
fn structures_tag_survives_resuming_after_features() {
    use pumpkin_config::lighting::LightingEngineConfig;

    let seed = Seed(1_782_124_772_053_846_960);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    // This chunk holds the monument start at (-553, 173).
    let mut proto = ProtoChunk::new(-553, 173, &world_gen);
    proto.step_to_biomes(generator);
    proto.set_structure_starts(generator);
    proto.set_structure_references(generator);
    proto.stage = StagedChunkEnum::Features;

    let mut staged = Chunk::Proto(Box::new(proto));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };
    let saved = chunk_data.structures.lock().unwrap().clone();
    assert!(
        saved
            .get_compound("starts")
            .is_some_and(|starts| starts.get_compound("minecraft:monument").is_some())
    );

    let resumed = ProtoChunk::from_chunk_data(&chunk_data, &world_gen);
    assert_eq!(resumed.stage, StagedChunkEnum::Features);
    let mut staged_again = Chunk::Proto(Box::new(resumed));
    staged_again.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_again) = staged_again else {
        unreachable!()
    };
    assert_eq!(*chunk_again.structures.lock().unwrap(), saved);
}

#[test]
fn structure_entities_survive_saving_before_the_spawn_stage() {
    use crate::chunk::ChunkData;
    use pumpkin_config::lighting::LightingEngineConfig;
    use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
    use pumpkin_util::math::vector2::Vector2;

    fn entity(id: &str, x: f64) -> NbtCompound {
        let mut nbt = NbtCompound::new();
        nbt.put_string("id", id.to_string());
        nbt.put_list(
            "Pos",
            vec![
                NbtTag::Double(x),
                NbtTag::Double(64.5),
                NbtTag::Double(-30.5),
            ],
        );
        nbt
    }

    let seed = Seed(4242);
    let world_gen = get_world_gen(seed, Dimension::OVERWORLD, false, Vec::new(), String::new());

    let mut proto = ProtoChunk::new(3, -2, &world_gen);
    let minecart = entity("minecraft:chest_minecart", 50.5);
    let villager = entity("minecraft:villager", 52.5);
    proto.add_structure_entity(minecart.clone(), false);
    proto.add_structure_entity(villager.clone(), true);
    // Saved after its features, before its spawn stage took the entities.
    proto.stage = StagedChunkEnum::Features;

    let mut staged = Chunk::Proto(Box::new(proto));
    staged.upgrade_to_level_chunk(&Dimension::OVERWORLD, &LightingEngineConfig::Default);
    let Chunk::Level(chunk_data) = staged else {
        unreachable!()
    };
    for bytes in [
        chunk_data.internal_to_bytes(),
        chunk_data.internal_to_pump_bytes(),
    ] {
        let read = if bytes.starts_with(&crate::chunk::format::pump::PUMP_CHUNK_MAGIC) {
            ChunkData::internal_from_pump_bytes(&bytes, Vector2::new(3, -2)).unwrap()
        } else {
            ChunkData::internal_from_bytes(&bytes, Vector2::new(3, -2)).unwrap()
        };
        let mut resumed = ProtoChunk::from_chunk_data(&read, &world_gen);
        assert_eq!(resumed.stage, StagedChunkEnum::Features);
        assert_eq!(
            resumed.take_pending_structure_entities(),
            vec![(minecart.clone(), false), (villager.clone(), true)]
        );

        // A chunk saved at its spawn stage has spawned them already.
        let spawned = ChunkData {
            status: pumpkin_data::chunk::ChunkStatus::Spawn,
            ..read
        };
        let mut resumed = ProtoChunk::from_chunk_data(&spawned, &world_gen);
        assert!(resumed.take_pending_structure_entities().is_empty());
    }
}
