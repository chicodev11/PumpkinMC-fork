use std::sync::Arc;

use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::{Block, BlockState, BlockStateId};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockFlags;

use crate::block::registry::BlockActionResult;
use crate::block::{
    BlockBehaviour, BrokenArgs, CanPlaceAtArgs, GetStateForNeighborUpdateArgs, NormalUseArgs,
    OnPlaceArgs, OnStateReplacedArgs, PathComputationType, PlacedArgs,
};
use crate::world::World;

use super::bed::BedBlock;

/// Vanilla `StrawBedBlock`: an `AbstractBedBlock` that is used up instead of exploding. The
/// sleeping itself, with the straw bed's rule and statistic, is [`BedBlock::use_bed`].
#[pumpkin_block("minecraft:straw_bed")]
pub struct StrawBedBlock;

impl BlockBehaviour for StrawBedBlock {
    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        BedBlock.can_place_at(args)
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        BedBlock.on_place(args)
    }

    fn multi_place_extra(
        &self,
        world: &World,
        block: &Block,
        state: BlockStateId,
        position: &BlockPos,
    ) -> Vec<(BlockPos, BlockStateId)> {
        BedBlock.multi_place_extra(world, block, state, position)
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        BedBlock.placed(args);
    }

    fn broken(&self, args: BrokenArgs<'_>) {
        BedBlock.broken(args);
    }

    fn on_state_replaced(&self, args: OnStateReplacedArgs<'_>) {
        BedBlock.on_state_replaced(args);
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        BedBlock.get_state_for_neighbor_update(args)
    }

    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        BedBlock.normal_use(args)
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }
}

impl StrawBedBlock {
    /// Vanilla `StrawBedBlock.destroyBed`: only this half is cleared, the other follows it.
    pub fn destroy_after_use(world: &Arc<World>, pos: BlockPos) {
        if world.get_block(&pos) != &Block::STRAW_BED {
            return;
        }
        world.play_block_sound(Sound::BlockStrawBedBreakLeave, SoundCategory::Blocks, pos);
        world.set_block_state(&pos, BlockStateId::AIR, BlockFlags::NOTIFY_ALL);
    }
}
