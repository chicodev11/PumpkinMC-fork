//! Driver for the sculk-patch configured feature.
//!
//! This module keeps the public struct / field layout required by the
//! codegen (`configured_features_generated.rs`) and the two generation entry
//! points (`generate` / `generate_in_proto_chunk`). The actual spreading
//! algorithm lives in the [`sculk`] sub-module.
//!
//! In 26.3 the feature only spreads sculk; the catalyst and the shriekers of
//! `sculk_patch_deep_dark` / `sculk_patch_ancient_city` are features of their own,
//! placed after it by a `minecraft:sequence`.

use pumpkin_util::math::position::BlockPos;
use pumpkin_util::random::RandomGenerator;

use crate::generation::feature::features::sculk;
use crate::generation::feature::features::sculk::ProtoChunkSculkView;
use crate::generation::feature::features::sculk::SculkLevel;
use crate::generation::feature::features::sculk::spreader::SculkSpreader;
use crate::generation::proto_chunk::GenerationCache;
use crate::world::WorldPortalExt;

/// Vanilla's `SculkPatchFeature`.
pub struct SculkPatchFeature {
    pub charge_count: i32,
    pub amount_per_charge: i32,
    pub spread_attempts: i32,
    pub growth_rounds: i32,
    pub spread_rounds: i32,
}

impl SculkPatchFeature {
    /// Post-terrain generation entry point. `T: GenerationCache` also
    /// implements `SculkLevel` via the blanket impl.
    pub fn generate<T: GenerationCache>(
        &self,
        _block_registry: &dyn WorldPortalExt,
        chunk: &mut T,
        random: &mut RandomGenerator,
        pos: BlockPos,
    ) -> bool {
        self.spread(chunk, random, pos)
    }

    /// In-chunk (proto-chunk) generation entry point used during terrain.
    pub fn generate_in_proto_chunk(
        &self,
        chunk: &mut crate::ProtoChunk,
        random: &mut RandomGenerator,
        pos: BlockPos,
    ) -> bool {
        let mut view = ProtoChunkSculkView::new(chunk);
        self.spread(&mut view, random, pos)
    }

    fn spread<L: SculkLevel>(
        &self,
        level: &mut L,
        random: &mut RandomGenerator,
        pos: BlockPos,
    ) -> bool {
        if !sculk::can_spread_from(&*level, pos) {
            return false;
        }

        let mut spreader = SculkSpreader::new_world_gen_spreader();
        let total_rounds = self.spread_rounds + self.growth_rounds;
        for round in 0..total_rounds {
            for _ in 0..self.charge_count {
                spreader.add_cursors(pos, self.amount_per_charge);
            }
            for _ in 0..self.spread_attempts {
                spreader.update_cursors(level, pos, random, round < self.spread_rounds);
            }
            spreader.clear();
        }

        true
    }
}
