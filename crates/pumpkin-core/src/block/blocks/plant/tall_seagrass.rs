use crate::block::blocks::plant::tall_plant::{
    is_missing_other_half, prevent_drop_from_bottom_part,
};
use pumpkin_data::{
    Block, BlockId, BlockStateId,
    block_properties::{DoubleBlockHalf, TallSeagrassLikeProperties, WaterLikeProperties},
};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::GameMode;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::{BlockAccessor, BlockFlags};

use crate::block::{
    BlockBehaviour, BrokenArgs, CanPlaceAtArgs, GetStateForNeighborUpdateArgs, PlayerPlacedArgs,
    blocks::plant::{PlantBlockBase, seagrass::supports_seagrass},
};
#[pumpkin_block("minecraft:tall_seagrass")]
pub struct TallSeaGrassBlock;

impl TallSeaGrassBlock {
    #[must_use]
    pub fn is_full_water(block_accessor: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        let (block, state) = block_accessor.get_block_and_state(pos);
        if block == &Block::WATER {
            let level = WaterLikeProperties::from_state_id(state.id).level;
            return level == 0 || level == 8;
        }
        state.id.is_waterlogged()
            || matches!(
                block.id,
                BlockId::KELP
                    | BlockId::KELP_PLANT
                    | BlockId::SEAGRASS
                    | BlockId::TALL_SEAGRASS
                    | BlockId::BUBBLE_COLUMN
            )
    }

    fn can_survive(
        block_accessor: &dyn BlockAccessor,
        pos: &BlockPos,
        state_id: BlockStateId,
    ) -> bool {
        let props = TallSeagrassLikeProperties::from_state_id(state_id);
        if props.half == DoubleBlockHalf::Upper {
            let (below_block, below_state) = block_accessor.get_block_and_state(&pos.down());
            return below_block == &Block::TALL_SEAGRASS
                && TallSeagrassLikeProperties::from_state_id(below_state.id).half
                    == DoubleBlockHalf::Lower;
        }
        if !Self::is_full_water(block_accessor, pos) {
            return false;
        }
        supports_seagrass(block_accessor, &pos.down())
    }
}

impl BlockBehaviour for TallSeaGrassBlock {
    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        let props = TallSeagrassLikeProperties::from_state_id(args.state.id);
        if props.half == DoubleBlockHalf::Upper {
            return Self::can_survive(args.block_accessor, args.position, args.state.id);
        }
        if args.player.is_some() {
            let up_pos = args.position.up();
            if let Some(world) = args.world
                && up_pos.0.y > world.get_top_y()
            {
                return false;
            }
            if !args.block_accessor.get_block_state(&up_pos).replaceable()
                || !Self::is_full_water(args.block_accessor, &up_pos)
            {
                return false;
            }
        }
        Self::can_survive(args.block_accessor, args.position, args.state.id)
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
        if missing_half || !Self::can_survive(args.world, args.position, args.state_id) {
            return BlockStateId::AIR;
        }
        args.state_id
    }

    fn player_placed(&self, args: PlayerPlacedArgs<'_>) {
        let mut props = TallSeagrassLikeProperties::from_state_id(args.state_id);
        props.half = DoubleBlockHalf::Upper;
        args.world.set_block_state(
            &args.position.up(),
            props.to_state_id(args.block),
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
}

impl PlantBlockBase for TallSeaGrassBlock {
    fn can_plant_on_top(&self, block_accessor: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        supports_seagrass(block_accessor, pos)
    }
}
