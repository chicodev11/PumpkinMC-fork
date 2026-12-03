use pumpkin_data::BlockStateId;
use pumpkin_data::fluid::Fluid;
use pumpkin_macros::pumpkin_block;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;

use crate::block::BlockBehaviour;
use crate::block::CanPlaceAtArgs;
use crate::block::GetStateForNeighborUpdateArgs;
use crate::block::OnNeighborUpdateArgs;
use crate::block::OnPlaceArgs;
use crate::block::OnStateReplacedArgs;
use crate::block::PlacedArgs;
use crate::entity::EntityBase;

use super::common::{
    can_place_rail_at, is_new_rail, is_signal_source, placement_state, rail_placement_is_valid,
    update_dir,
};
use super::{RailProperties, RailState};

#[pumpkin_block("minecraft:rail")]
pub struct RailBlock;

impl BlockBehaviour for RailBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        placement_state(
            args.block,
            args.player.get_entity().get_horizontal_facing(),
            args.replacing.water_source(),
        )
    }

    /// Vanilla `BaseRailBlock.onPlace`.
    fn placed(&self, args: PlacedArgs<'_>) {
        if is_new_rail(args.block, args.old_state_id) {
            update_dir(args.world, args.position, args.state_id, true);
        }
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        if RailProperties::new(args.state_id, args.block).is_waterlogged() {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }
        args.state_id
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        if !rail_placement_is_valid(args.world, args.block, args.position) {
            args.world
                .break_block(args.position, None, BlockFlags::NOTIFY_ALL);
            return;
        }

        // Vanilla `RailBlock.updateState`: a junction re-picks its shape when a signal source
        // next to it changes.
        let state_id = args.world.get_block_state_id(args.position);
        if is_signal_source(args.world, args.source_block)
            && RailState::new(*args.position, state_id).count_potential_connections(args.world) == 3
        {
            update_dir(args.world, args.position, state_id, false);
        }
    }

    fn on_state_replaced(&self, args: OnStateReplacedArgs<'_>) {
        if !args.moved {
            let rail_props = RailProperties::new(args.old_state_id, args.block);
            if rail_props.shape().is_ascending() {
                args.world
                    .update_neighbors_at(&args.position.up(), args.block, None);
            }
        }
    }

    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        can_place_rail_at(args.block_accessor, args.position)
    }
}
