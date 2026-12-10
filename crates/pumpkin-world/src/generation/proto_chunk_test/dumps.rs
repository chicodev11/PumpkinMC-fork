use crate::generation::{generator::WorldGenerator, get_world_gen, proto_chunk::ProtoChunk};
use pumpkin_data::dimension::Dimension;
use pumpkin_util::world_seed::Seed;

#[derive(serde::Deserialize)]
struct BiomeTestData {
    x: i32,
    z: i32,
    data: Vec<(i32, i32, i32, u8)>,
}

fn verify_chunk_biomes(
    seed: u64,
    dimension: Dimension,
    expected_data: &[BiomeTestData],
    test_name: &str,
) {
    let seed = Seed(seed);
    let world_gen = get_world_gen(seed, dimension, false, Vec::new(), String::new());
    let WorldGenerator::Noise(generator) = &*world_gen else {
        unreachable!()
    };

    for data in expected_data {
        let mut chunk = ProtoChunk::new(data.x, data.z, &world_gen);
        chunk.step_to_biomes(generator);

        for &(biome_x, biome_y, biome_z, expected_id) in &data.data {
            let actual_biome = chunk.get_biome(biome_x, biome_y, biome_z);
            assert_eq!(
                actual_biome.id,
                expected_id,
                "[{test_name}] Biome mismatch at quart ({biome_x}, {biome_y}, {biome_z}) in chunk ({}, {}): got {} ({}), expected {} ({})",
                data.x,
                data.z,
                actual_biome.registry_id,
                actual_biome.id,
                pumpkin_data::chunk::Biome::from_id(expected_id)
                    .map_or("unknown", |b| b.registry_id),
                expected_id
            );
        }
    }
}

#[test]
fn biomes_no_blend_no_beard_5_5() {
    let expected: Vec<BiomeTestData> =
        include_json!("../../../../../assets/tests/biome_no_blend_no_beard_0.json");
    verify_chunk_biomes(
        0,
        Dimension::OVERWORLD,
        &expected,
        "biomes_no_blend_no_beard_5_5",
    );
}

#[test]
fn grid_8x8_biomes() {
    let expected: Vec<BiomeTestData> =
        include_json!("../../../../../assets/tests/grid_8x8_biomes.json");
    verify_chunk_biomes(0, Dimension::OVERWORLD, &expected, "grid_8x8_biomes");
}
