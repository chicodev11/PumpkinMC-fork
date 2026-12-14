use pumpkin_data::BlockState;
use pumpkin_util::math::int_provider::IntProvider;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::random::RandomGenerator;

use super::TrunkPlacer;
use crate::generation::block_state_provider::BlockStateProvider;
use crate::generation::feature::features::tree::TreeNode;
use crate::generation::proto_chunk::GenerationCache;
use crate::world::WorldPortalExt;

pub struct StraightTrunkPlacer;

impl StraightTrunkPlacer {
    #[expect(clippy::too_many_arguments)]
    pub fn generate<T: GenerationCache>(
        block_registry: &dyn WorldPortalExt,
        _placer: &TrunkPlacer,
        height: u32,
        start_pos: BlockPos,
        chunk: &mut T,
        random: &mut RandomGenerator,
        below_trunk_provider: &BlockStateProvider,
        trunk_state: &BlockState,
    ) -> (Vec<TreeNode>, Vec<BlockPos>) {
        let mut logs = Vec::new();
        if TrunkPlacer::set_dirt(
            block_registry,
            chunk,
            random,
            &start_pos.down(),
            below_trunk_provider,
        ) {
            logs.push(start_pos.down());
        }
        for i in 0..height {
            let pos = start_pos.up_height(i as i32);
            if TrunkPlacer::place(chunk, &pos, trunk_state) {
                logs.push(pos);
            }
        }
        (
            vec![TreeNode {
                center: start_pos.up_height(height as i32),
                foliage_radius: 0,
                giant_trunk: false,
            }],
            logs,
        )
    }

    /// Vanilla `StraightTrunkPlacer` with a `trunk_width`: a square of logs, the foliage on its
    /// north-west corner (a double trunk when 2 wide).
    #[expect(clippy::too_many_arguments)]
    pub fn generate_wide<T: GenerationCache>(
        block_registry: &dyn WorldPortalExt,
        trunk_width: &IntProvider,
        height: u32,
        start_pos: BlockPos,
        chunk: &mut T,
        random: &mut RandomGenerator,
        below_trunk_provider: &BlockStateProvider,
        trunk_state: &BlockState,
    ) -> (Vec<TreeNode>, Vec<BlockPos>) {
        let width = trunk_width.get(random);
        let north_west = (width - 1) / 2;
        let south_east = width / 2;
        let (x, y, z) = (start_pos.0.x, start_pos.0.y, start_pos.0.z);
        // `BlockPos.betweenClosed`: x fastest, then y, then z.
        let square = || {
            (z - north_west..=z + south_east)
                .flat_map(move |z| (x - north_west..=x + south_east).map(move |x| (x, z)))
        };
        let mut logs = Vec::new();
        for (x, z) in square() {
            let below = BlockPos::new(x, y - 1, z);
            if TrunkPlacer::set_dirt(block_registry, chunk, random, &below, below_trunk_provider) {
                logs.push(below);
            }
        }
        for i in 0..height as i32 {
            for (x, z) in square() {
                let pos = BlockPos::new(x, y + i, z);
                if TrunkPlacer::place(chunk, &pos, trunk_state) {
                    logs.push(pos);
                }
            }
        }
        (
            vec![TreeNode {
                center: BlockPos::new(x - north_west, y + height as i32, z - north_west),
                foliage_radius: 0,
                giant_trunk: width == 2,
            }],
            logs,
        )
    }
}
