use std::sync::Arc;

use pumpkin_data::{BlockState, BlockStateId, Rotation};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::{
    HeightMap,
    math::{
        pool::{Pool, Weighted},
        position::BlockPos,
        vector3::Vector3,
    },
    random::{RandomGenerator, RandomImpl},
};

use crate::generation::{
    proto_chunk::GenerationCache,
    structure::template::{
        BlockPlacer, StructurePlaceSettings, StructureProcessor, StructureTemplate,
        TemplatePlacement, get_template, place_template_with_options, processor::HeightmapType,
    },
};
use crate::world::WorldPortalExt;

/// Vanilla's `TemplateFeature`: one of several structure templates, turned at random and placed
/// with its middle on the origin.
pub struct TemplateFeature {
    pub templates: Vec<Weighted<TemplateEntry>>,
    pub processors: Arc<[StructureProcessor]>,
}

/// A template and the ways the feature may turn it.
pub struct TemplateEntry {
    pub template: &'static str,
    pub rotations: &'static [Rotation],
}

impl TemplateFeature {
    pub fn generate<T: GenerationCache>(
        &self,
        chunk: &mut T,
        _block_registry: &dyn WorldPortalExt,
        random: &mut RandomGenerator,
        origin: BlockPos,
    ) -> bool {
        // `WeightedList.getRandomOrThrow`, then `Util.getRandom` over the rotations.
        let Some(entry) = Pool::get(&self.templates, random) else {
            return false;
        };
        let rotation_index = random.next_bounded_i32(entry.rotations.len() as i32) as usize;
        let Some(&rotation) = entry.rotations.get(rotation_index) else {
            return false;
        };
        let name = entry
            .template
            .strip_prefix("minecraft:")
            .unwrap_or(entry.template);
        let Some(template) = get_template(name) else {
            return false;
        };
        place_in_world(chunk, &template, origin, rotation, &self.processors, random)
    }
}

/// `TemplateFeature.place` from the template on: `StructureTemplate.placeInWorld` with the
/// template's middle turned onto `origin` and the feature's random as the settings' random.
fn place_in_world<T: GenerationCache>(
    chunk: &mut T,
    template: &StructureTemplate,
    origin: BlockPos,
    rotation: Rotation,
    processors: &[StructureProcessor],
    random: &mut RandomGenerator,
) -> bool {
    if template.palettes.is_empty() {
        return false;
    }
    // `StructurePlaceSettings.getRandomPalette` draws from the settings' random, here the
    // feature's. The templates of template features have one palette, which is the one the
    // shared placement below places.
    random.next_bounded_i32(template.palettes.len() as i32);
    let size = template.size;
    if (template.blocks.is_empty() && template.entities.is_empty())
        || size.x < 1
        || size.y < 1
        || size.z < 1
    {
        return false;
    }

    // `getRotatedOffset`: west and north by half the width and depth, turned with the template.
    let (offset_x, offset_z) = rotation.rotate_offset(-(size.x / 2), -(size.z / 2));
    let position = Vector3::new(origin.0.x + offset_x, origin.0.y, origin.0.z + offset_z);
    // `StructurePlaceSettings`: turned around `position` itself, the processor list, and vanilla's
    // default liquid settings, which waterlog. Rule processors seed their random from the block's
    // position as in vanilla; processors drawing from the settings' random (block rot) draw from
    // a position random here instead of the feature's.
    let mut settings = StructurePlaceSettings::new()
        .set_rotation(rotation)
        .set_apply_waterlogging(true);
    settings.processors = processors.into();
    let level_seed = chunk.seed() as i64;
    place_template_with_options(
        &mut RegionPlacer(chunk),
        template,
        position,
        &settings,
        random,
        TemplatePlacement {
            reference: position,
            level_seed,
            skip_air: false,
            keep_jigsaws: true,
        },
    );
    // Vanilla then updates the shapes of the placed blocks and their neighbours (`knownShape` is
    // false), which the shared placement does not do.
    true
}

/// The generation region as a template sees it while a feature places one.
struct RegionPlacer<'a, T>(&'a mut T);

impl<T: GenerationCache> BlockPlacer for RegionPlacer<'_, T> {
    fn get_block_state(&self, pos: &Vector3<i32>) -> BlockStateId {
        GenerationCache::get_block_state(self.0, pos)
    }

    /// The block and its DUMMY block entity; the placement marks post-processing itself.
    fn set_block_state(&mut self, pos: &Vector3<i32>, state: &BlockState) {
        self.0.set_block_state_raw(pos, state);
        if let Some(nbt) = crate::generation::structure::template::dummy_block_entity(state, pos) {
            GenerationCache::add_block_entity(self.0, pos, nbt);
        }
    }

    fn mark_pos_for_post_processing(&mut self, pos: &Vector3<i32>) {
        GenerationCache::mark_pos_for_post_processing(self.0, pos);
    }

    fn add_block_entity(&mut self, pos: &Vector3<i32>, nbt: NbtCompound) {
        GenerationCache::add_block_entity(self.0, pos, nbt);
    }

    fn get_height(&self, heightmap: HeightmapType, x: i32, z: i32) -> Option<i32> {
        let heightmap = match heightmap {
            HeightmapType::WorldSurfaceWg => HeightMap::WorldSurfaceWg,
            HeightmapType::WorldSurface => HeightMap::WorldSurface,
            HeightmapType::OceanFloorWg => HeightMap::OceanFloorWg,
            HeightmapType::OceanFloor => HeightMap::OceanFloor,
            HeightmapType::MotionBlocking => HeightMap::MotionBlocking,
            HeightmapType::MotionBlockingNoLeaves => HeightMap::MotionBlockingNoLeaves,
        };
        Some(self.0.get_top_y(&heightmap, x, z))
    }

    fn schedule_fluid_tick(
        &mut self,
        pos: &Vector3<i32>,
        fluid: &'static pumpkin_data::fluid::Fluid,
        _delay: u8,
    ) {
        self.0.schedule_fluid_tick_at(pos, fluid);
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_data::{Block, BlockStateId};
    use pumpkin_util::random::{RandomGenerator, xoroshiro128::Xoroshiro};

    use super::*;
    use crate::generation::feature::configured_features::CONFIGURED_FEATURES;
    use crate::generation::feature::features::sculk::test_utils::empty_chunk;
    use crate::generation::proto_chunk_test::stage_parity::TestBlockRegistry;

    #[test]
    fn inline_processor_lists_parse() {
        let processors = crate::generation::structure::template::inline_processor_list(
            r#"{"processors":[{"processor_type":"minecraft:rule","rules":[{"input_predicate":{"predicate_type":"minecraft:always_true"},"location_predicate":{"predicate_type":"minecraft:always_true"},"output_state":{"Name":"minecraft:stone"}}]}]}"#,
        );
        assert_eq!(processors.len(), 1);
    }

    #[test]
    fn rotated_offset_keeps_the_middle_on_the_origin() {
        // A 5 by 3 template: west 2 and north 1 unturned; turned clockwise the offset turns too.
        assert_eq!(Rotation::None.rotate_offset(-2, -1), (-2, -1));
        assert_eq!(Rotation::Clockwise90.rotate_offset(-2, -1), (1, -2));
    }

    #[test]
    fn desert_well_places_blocks_and_suspicious_sand_loot() {
        let feature = CONFIGURED_FEATURES
            .get(&pumpkin_data::configured_feature::ConfiguredFeature::DesertWell)
            .expect("the desert well is a configured feature");
        let mut chunk = empty_chunk();
        let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(42));
        let origin = BlockPos::new(8, 64, 8);
        assert!(feature.generate(
            &mut chunk,
            &TestBlockRegistry,
            -64,
            384,
            pumpkin_data::placed_feature::PlacedFeature::DesertWell,
            &mut random,
            origin,
        ));

        let mut sandstone = 0;
        let mut suspicious_sand = 0;
        for pos in BlockPos::iterate(origin.add(-4, -4, -4), origin.add(4, 4, 4)) {
            let id: BlockStateId = GenerationCache::get_block_state(&chunk, &pos.0);
            let block = id.to_block_id();
            if block == Block::SANDSTONE.id {
                sandstone += 1;
            } else if block == Block::SUSPICIOUS_SAND.id {
                suspicious_sand += 1;
            }
        }
        assert!(sandstone > 0, "the well template was not placed");
        assert!(suspicious_sand > 0, "no suspicious sand was placed");
        let loot = chunk
            .take_pending_block_entities()
            .iter()
            .filter(|nbt| format!("{nbt:?}").contains("archaeology/desert_well"))
            .count();
        assert!(loot > 0, "the suspicious sand got no loot table");
    }
}
