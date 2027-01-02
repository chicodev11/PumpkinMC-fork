use crate::block::{BonemealArgs, BrokenArgs, PlayerPlacedArgs};
use crate::world::World;
use pumpkin_data::Block;
use pumpkin_data::BlockDirection;
use pumpkin_data::BlockId;
use pumpkin_data::BlockStateId;
use pumpkin_data::block_properties::{DoubleBlockHalf, TallSeagrassLikeProperties};
use pumpkin_data::fluid::Fluid;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_util::GameMode;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockAccessor;
use pumpkin_world::world::BlockFlags;

use crate::block::{
    BlockBehaviour, BlockMetadata, CanPlaceAtArgs, GetStateForNeighborUpdateArgs,
    blocks::plant::PlantBlockBase,
};

/// Vanilla `DoublePlantBlock.preventDropFromBottomPart`: breaking the upper half removes the
/// lower one without drops. `upper` tells whether the broken state is the upper half.
pub fn prevent_drop_from_bottom_part(
    args: &BrokenArgs<'_>,
    upper: bool,
    is_lower: impl Fn(BlockStateId) -> bool,
) {
    if !upper {
        return;
    }
    let bottom_pos = args.position.down();
    let (bottom_block, bottom_state) = args.world.get_block_and_state(&bottom_pos);
    if bottom_block != args.block || !is_lower(bottom_state.id) {
        return;
    }
    let (fluid, fluid_state) = Fluid::fluid_state_of(bottom_state.id);
    let new_state = if fluid.matches_type(&Fluid::WATER) && fluid_state.is_source {
        Block::WATER.default_state.id
    } else {
        BlockStateId::AIR
    };
    args.world.set_block_state(
        &bottom_pos,
        new_state,
        BlockFlags::NOTIFY_ALL | BlockFlags::SKIP_DROPS,
    );
    args.world.broadcast_destroy_block_particles(
        &bottom_pos,
        bottom_state.id,
        new_state,
        Some(args.player),
    );
}

/// Vanilla `DoublePlantBlock.updateShape`: whether the neighbour in `direction` should be the
/// other half and is not.
#[must_use]
pub fn is_missing_other_half(
    half: DoubleBlockHalf,
    direction: BlockDirection,
    neighbor_is_other_half: impl FnOnce() -> bool,
) -> bool {
    let toward_other = match half {
        DoubleBlockHalf::Lower => BlockDirection::Up,
        DoubleBlockHalf::Upper => BlockDirection::Down,
    };
    direction == toward_other && !neighbor_is_other_half()
}

pub struct TallPlantBlock;

impl BlockMetadata for TallPlantBlock {
    fn ids() -> Box<[BlockId]> {
        [
            BlockId::TALL_GRASS,
            BlockId::LARGE_FERN,
            BlockId::PITCHER_PLANT,
            // TallFlowerBlocks
            BlockId::SUNFLOWER,
            BlockId::LILAC,
            BlockId::PEONY,
            BlockId::ROSE_BUSH,
        ]
        .into()
    }
}

impl TallPlantBlock {
    /// Vanilla `DoublePlantBlock.canSurvive`.
    fn can_survive(
        block_accessor: &dyn BlockAccessor,
        block: &Block,
        pos: &BlockPos,
        half: DoubleBlockHalf,
    ) -> bool {
        if half == DoubleBlockHalf::Lower {
            return <Self as PlantBlockBase>::can_place_at(&Self, block_accessor, pos);
        }
        let (below_block, below_state) = block_accessor.get_block_and_state(&pos.down());
        below_block == block
            && TallSeagrassLikeProperties::from_state_id(below_state.id).half
                == DoubleBlockHalf::Lower
    }
}

impl BlockBehaviour for TallPlantBlock {
    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        let half = TallSeagrassLikeProperties::from_state_id(args.state.id).half;
        if half == DoubleBlockHalf::Lower && args.player.is_some() {
            let up_pos = args.position.up();
            if args
                .world
                .is_some_and(|world| up_pos.0.y > world.get_top_y())
                || !args.block_accessor.get_block_state(&up_pos).replaceable()
            {
                return false;
            }
        }
        Self::can_survive(args.block_accessor, args.block, args.position, half)
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let half = TallSeagrassLikeProperties::from_state_id(args.state_id).half;
        let missing_half = is_missing_other_half(half, args.direction, || {
            Block::from_state_id(args.neighbor_state_id) == args.block
                && TallSeagrassLikeProperties::from_state_id(args.neighbor_state_id).half != half
        });
        if missing_half || !Self::can_survive(args.world, args.block, args.position, half) {
            return BlockStateId::AIR;
        }
        args.state_id
    }

    fn multi_place_extra(
        &self,
        _world: &World,
        block: &Block,
        state: BlockStateId,
        position: &BlockPos,
    ) -> Vec<(BlockPos, BlockStateId)> {
        let mut upper = TallSeagrassLikeProperties::from_state_id(state);
        if upper.half != DoubleBlockHalf::Lower {
            return Vec::new();
        }
        upper.half = DoubleBlockHalf::Upper;
        vec![(position.up(), upper.to_state_id(block))]
    }

    fn player_placed(&self, args: PlayerPlacedArgs<'_>) {
        let mut tall_plant_props = TallSeagrassLikeProperties::from_state_id(args.state_id);
        tall_plant_props.half = DoubleBlockHalf::Upper;
        args.world.set_block_state(
            &args.position.up(),
            tall_plant_props.to_state_id(args.block),
            BlockFlags::NOTIFY_ALL,
        );
    }

    fn player_will_destroy(&self, args: BrokenArgs<'_>) {
        if args.player.gamemode.load() == GameMode::Creative {
            let upper = TallSeagrassLikeProperties::from_state_id(args.state.id).half
                == DoubleBlockHalf::Upper;
            prevent_drop_from_bottom_part(&args, upper, |state| {
                TallSeagrassLikeProperties::from_state_id(state).half == DoubleBlockHalf::Lower
            });
        }
    }

    fn is_valid_bonemeal_target(&self, args: BonemealArgs<'_>) -> bool {
        matches!(
            args.block.id,
            BlockId::SUNFLOWER | BlockId::LILAC | BlockId::PEONY | BlockId::ROSE_BUSH
        )
    }

    fn is_bonemeal_success(&self, args: BonemealArgs<'_>) -> bool {
        matches!(
            args.block.id,
            BlockId::SUNFLOWER | BlockId::LILAC | BlockId::PEONY | BlockId::ROSE_BUSH
        )
    }

    fn perform_bonemeal(&self, args: BonemealArgs<'_>) {
        if matches!(
            args.block.id,
            BlockId::SUNFLOWER | BlockId::LILAC | BlockId::PEONY | BlockId::ROSE_BUSH
        ) && let Some(item) = Item::from_id(args.block.item_id)
        {
            args.world
                .pop_resource(args.position, ItemStack::new(1, item));
        }
    }
}

impl PlantBlockBase for TallPlantBlock {}
