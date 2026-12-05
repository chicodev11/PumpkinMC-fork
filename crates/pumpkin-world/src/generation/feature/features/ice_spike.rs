use pumpkin_data::{BlockState, block_properties::is_air};
use pumpkin_util::{
    math::{position::BlockPos, vector3::Vector3},
    random::{RandomGenerator, RandomImpl},
};

use crate::generation::{block_predicate::BlockPredicate, proto_chunk::GenerationCache};
use crate::world::WorldPortalExt;

/// Vanilla's `SpikeFeature` (`minecraft:spike`, the ice spike).
pub struct IceSpikeFeature {
    pub state: &'static BlockState,
    pub can_place_on: BlockPredicate,
    pub can_replace: BlockPredicate,
}

impl IceSpikeFeature {
    pub fn generate<T: GenerationCache>(
        &self,
        chunk: &mut T,
        block_registry: &dyn WorldPortalExt,
        random: &mut RandomGenerator,
        pos: BlockPos,
    ) -> bool {
        let mut origin = pos.0;

        // Walk down while block is air, staying above minY + 2
        while chunk.is_air(&origin) && origin.y > chunk.bottom_y() as i32 + 2 {
            origin.y -= 1;
        }

        if !self
            .can_place_on
            .test(block_registry, chunk, &BlockPos(origin))
        {
            return false;
        }

        origin.y += random.next_bounded_i32(4);
        let height = random.next_bounded_i32(4) + 7;
        let width = height / 4 + random.next_bounded_i32(2);

        // Occasionally create extra-tall spires
        if width > 1 && random.next_bounded_i32(60) == 0 {
            origin.y += 10 + random.next_bounded_i32(30);
        }

        for y_off in 0..height {
            let scale = (1.0f32 - y_off as f32 / height as f32) * width as f32;
            let new_width = scale.ceil() as i32;

            for xo in -new_width..=new_width {
                let dx = xo.abs() as f32 - 0.25f32;

                for zo in -new_width..=new_width {
                    let dz = zo.abs() as f32 - 0.25f32;

                    // Vanilla draws the edge chance only inside the circle (`&&`).
                    let in_circle = (xo == 0 && zo == 0) || (dx * dx + dz * dz <= scale * scale);
                    let placed = in_circle
                        && ((xo != -new_width
                            && xo != new_width
                            && zo != -new_width
                            && zo != new_width)
                            || (random.next_f32() <= 0.75f32));

                    if placed {
                        let place_pos = origin.add(&Vector3::new(xo, y_off, zo));
                        self.place_if_replaceable(chunk, block_registry, place_pos);

                        // Mirror downward
                        if y_off != 0 && new_width > 1 {
                            let neg_pos = origin.add(&Vector3::new(xo, -y_off, zo));
                            self.place_if_replaceable(chunk, block_registry, neg_pos);
                        }
                    }
                }
            }
        }

        // Build roots downward from the spike base
        let pillar_width = (width - 1).clamp(0, 1);

        for xo in -pillar_width..=pillar_width {
            for zo in -pillar_width..=pillar_width {
                let mut ice_block = origin.add(&Vector3::new(xo, -1, zo));
                // Corner positions get a short random run; others run 50 blocks
                let mut run_length: i32 = if xo.abs() == 1 && zo.abs() == 1 {
                    random.next_bounded_i32(5)
                } else {
                    50
                };

                while ice_block.y > 50 {
                    let state_id = GenerationCache::get_block_state(chunk, &ice_block);
                    if !is_air(state_id)
                        && !self
                            .can_replace
                            .test(block_registry, chunk, &BlockPos(ice_block))
                        && state_id != self.state.id
                    {
                        break;
                    }

                    chunk.set_block_state(&ice_block, self.state);
                    ice_block.y -= 1;
                    run_length -= 1;
                    if run_length <= 0 {
                        ice_block.y -= random.next_bounded_i32(5) + 1;
                        run_length = random.next_bounded_i32(5);
                    }
                }
            }
        }

        true
    }

    /// Vanilla's placement test: air, or a block `can_replace` accepts.
    fn place_if_replaceable<T: GenerationCache>(
        &self,
        chunk: &mut T,
        block_registry: &dyn WorldPortalExt,
        pos: Vector3<i32>,
    ) {
        if is_air(GenerationCache::get_block_state(chunk, &pos))
            || self.can_replace.test(block_registry, chunk, &BlockPos(pos))
        {
            chunk.set_block_state(&pos, self.state);
        }
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_data::Block;
    use pumpkin_util::random::xoroshiro128::Xoroshiro;

    use super::*;
    use crate::generation::block_predicate::{
        MatchingBlocksBlockPredicate, MatchingBlocksWrapper, OffsetBlocksBlockPredicate,
    };
    use crate::generation::feature::features::sculk::test_utils::{empty_chunk, set};
    use crate::generation::proto_chunk_test::stage_parity::TestBlockRegistry;

    fn matching(block: &str) -> BlockPredicate {
        BlockPredicate::MatchingBlocks(MatchingBlocksBlockPredicate {
            offset: OffsetBlocksBlockPredicate { offset: None },
            blocks: MatchingBlocksWrapper::Single(block.to_string()),
        })
    }

    fn spike() -> IceSpikeFeature {
        IceSpikeFeature {
            state: Block::PACKED_ICE.default_state,
            can_place_on: matching("minecraft:snow_block"),
            can_replace: matching("minecraft:snow_block"),
        }
    }

    #[test]
    fn needs_a_block_it_can_place_on() {
        let mut chunk = empty_chunk();
        set(
            &mut chunk,
            BlockPos::new(8, 60, 8),
            Block::STONE.default_state,
        );
        let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(5));
        assert!(!spike().generate(
            &mut chunk,
            &TestBlockRegistry,
            &mut random,
            BlockPos::new(8, 70, 8)
        ));
    }

    #[test]
    fn places_its_state_on_snow() {
        let mut chunk = empty_chunk();
        set(
            &mut chunk,
            BlockPos::new(8, 60, 8),
            Block::SNOW_BLOCK.default_state,
        );
        let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(5));
        assert!(spike().generate(
            &mut chunk,
            &TestBlockRegistry,
            &mut random,
            BlockPos::new(8, 70, 8)
        ));
        // The column above the snow block is always placed.
        assert_eq!(
            GenerationCache::get_block_state(&chunk, &Vector3::new(8, 61, 8)),
            Block::PACKED_ICE.default_state.id
        );
    }
}
