use crate::block::blocks::plant::PlantBlockBase;
use crate::block::blocks::plant::big_dripleaf::{BigDripleafBlock, is_water_source};
use crate::block::blocks::plant::tall_plant::{
    is_missing_other_half, prevent_drop_from_bottom_part,
};
use crate::block::{
    BlockBehaviour, BonemealArgs, BrokenArgs, CanPlaceAtArgs, GetStateForNeighborUpdateArgs,
    OnPlaceArgs, PlayerPlacedArgs,
};
use crate::world::World;
use pumpkin_data::BlockStateId;
use pumpkin_data::block_properties::{DoubleBlockHalf, SmallDripleafLikeProperties};
use pumpkin_data::fluid::Fluid;
use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, tag};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::GameMode;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::{BlockAccessor, BlockFlags};

#[pumpkin_block("minecraft:small_dripleaf")]
pub struct SmallDripleafBlock;

impl SmallDripleafBlock {
    fn has_other_half(world: &World, pos: &BlockPos, state_id: BlockStateId) -> bool {
        let half = SmallDripleafLikeProperties::from_state_id(state_id).half;
        let other_pos = match half {
            DoubleBlockHalf::Lower => pos.up(),
            DoubleBlockHalf::Upper => pos.down(),
        };
        let (other_block, other_state_id) = world.get_block_and_state_id(&other_pos);
        other_block == &Block::SMALL_DRIPLEAF
            && SmallDripleafLikeProperties::from_state_id(other_state_id).half != half
    }

    fn can_survive(
        &self,
        block_accessor: &dyn BlockAccessor,
        pos: &BlockPos,
        state_id: BlockStateId,
    ) -> bool {
        let props = SmallDripleafLikeProperties::from_state_id(state_id);
        if props.half == DoubleBlockHalf::Upper {
            let (below_block, below_state) = block_accessor.get_block_and_state(&pos.down());
            return below_block == &Block::SMALL_DRIPLEAF
                && SmallDripleafLikeProperties::from_state_id(below_state.id).half
                    == DoubleBlockHalf::Lower;
        }
        <Self as PlantBlockBase>::can_plant_on_top(self, block_accessor, &pos.down())
    }
}

/// Vanilla `LevelReader.isWaterAt`: flowing water counts too.
fn is_water_at(world: &World, pos: &BlockPos) -> bool {
    world.get_fluid(pos).has_tag(&tag::Fluid::MINECRAFT_WATER)
}

impl BlockBehaviour for SmallDripleafBlock {
    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        let props = SmallDripleafLikeProperties::from_state_id(args.state.id);
        if props.half == DoubleBlockHalf::Upper {
            return self.can_survive(args.block_accessor, args.position, args.state.id);
        }

        if args.player.is_some() {
            let up_pos = args.position.up();
            if let Some(world) = args.world
                && up_pos.0.y > world.get_top_y()
            {
                return false;
            }
            let upper_state = args.block_accessor.get_block_state(&up_pos);
            if !upper_state.replaceable() {
                return false;
            }
        }

        self.can_survive(args.block_accessor, args.position, args.state.id)
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let facing = args
            .player
            .living_entity
            .entity
            .get_horizontal_facing()
            .opposite();
        let mut small_dripleaf_props = SmallDripleafLikeProperties::default(args.block);

        small_dripleaf_props.facing = facing;
        small_dripleaf_props.waterlogged = is_water_at(args.world, args.position);
        small_dripleaf_props.half = DoubleBlockHalf::Lower;

        small_dripleaf_props.to_state_id(args.block)
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let props = SmallDripleafLikeProperties::from_state_id(args.state_id);
        if props.waterlogged {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }

        let missing_half = is_missing_other_half(props.half, args.direction, || {
            Block::from_state_id(args.neighbor_state_id) == args.block
                && SmallDripleafLikeProperties::from_state_id(args.neighbor_state_id).half
                    != props.half
        });
        if missing_half || !self.can_survive(args.world, args.position, args.state_id) {
            return BlockStateId::AIR;
        }
        args.state_id
    }

    fn multi_place_extra(
        &self,
        world: &World,
        _block: &Block,
        state: BlockStateId,
        position: &BlockPos,
    ) -> Vec<(BlockPos, BlockStateId)> {
        let lower = SmallDripleafLikeProperties::from_state_id(state);
        if lower.half != DoubleBlockHalf::Lower {
            return Vec::new();
        }
        let up_pos = position.up();
        let mut upper = SmallDripleafLikeProperties::default(&Block::SMALL_DRIPLEAF);
        upper.facing = lower.facing;
        upper.waterlogged = is_water_at(world, &up_pos);
        upper.half = DoubleBlockHalf::Upper;
        vec![(up_pos, upper.to_state_id(&Block::SMALL_DRIPLEAF))]
    }

    fn player_placed(&self, args: PlayerPlacedArgs<'_>) {
        for (pos, state) in
            self.multi_place_extra(args.world, args.block, args.state_id, args.position)
        {
            args.world
                .set_block_state(&pos, state, BlockFlags::NOTIFY_ALL);
        }
    }

    fn player_will_destroy(&self, args: BrokenArgs<'_>) {
        if args.player.gamemode.load() == GameMode::Creative {
            let upper = SmallDripleafLikeProperties::from_state_id(args.state.id).half
                == DoubleBlockHalf::Upper;
            prevent_drop_from_bottom_part(&args, upper, |state| {
                SmallDripleafLikeProperties::from_state_id(state).half == DoubleBlockHalf::Lower
            });
        }
    }

    fn is_valid_bonemeal_target(&self, args: BonemealArgs<'_>) -> bool {
        Self::has_other_half(args.world, args.position, args.state_id)
    }

    fn is_bonemeal_success(&self, _args: BonemealArgs<'_>) -> bool {
        true
    }

    fn perform_bonemeal(&self, args: BonemealArgs<'_>) {
        if !Self::has_other_half(args.world, args.position, args.state_id) {
            return;
        }
        let props = SmallDripleafLikeProperties::from_state_id(args.state_id);
        if props.half == DoubleBlockHalf::Lower {
            let above = args.position.up();
            let above_state = if is_water_source(args.world.as_ref(), &above) {
                Block::WATER.default_state.id
            } else {
                Block::AIR.default_state.id
            };
            args.world.set_block_state(
                &above,
                above_state,
                BlockFlags::NOTIFY_LISTENERS | BlockFlags::UPDATE_KNOWN_SHAPE,
            );
            BigDripleafBlock::place_with_random_height(args.world, args.position, props.facing);
        } else {
            let below_pos = args.position.down();
            let (below_block, below_state_id) = args.world.get_block_and_state_id(&below_pos);
            if below_block == &Block::SMALL_DRIPLEAF {
                self.perform_bonemeal(BonemealArgs {
                    world: args.world,
                    block: below_block,
                    position: &below_pos,
                    state_id: below_state_id,
                });
            }
        }
    }
}

impl PlantBlockBase for SmallDripleafBlock {
    fn can_plant_on_top(&self, block_accessor: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        let support_block = block_accessor.get_block(pos);
        if support_block.has_tag(&tag::Block::MINECRAFT_SUPPORTS_SMALL_DRIPLEAF) {
            return true;
        }
        is_water_source(block_accessor, &pos.up())
            && support_block.has_tag(&tag::Block::MINECRAFT_SUPPORTS_VEGETATION)
    }
}
