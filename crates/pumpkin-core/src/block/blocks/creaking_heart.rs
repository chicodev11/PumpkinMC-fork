use std::sync::Arc;

use pumpkin_data::BlockStateId;
use pumpkin_data::block_properties::{
    Axis, CreakingHeartLikeProperties, CreakingHeartState, PaleOakWoodLikeProperties,
};
use pumpkin_data::environment_attribute::EnvironmentAttribute;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::{BlockAccessor, BlockFlags};

use crate::block::entities::creaking_heart::CreakingHeartBlockEntity;
use crate::block::{
    BlockBehaviour, GetComparatorOutputArgs, GetStateForNeighborUpdateArgs, OnPlaceArgs,
    OnScheduledTickArgs, PlacedArgs,
};
use crate::world::World;

#[pumpkin_block("minecraft:creaking_heart")]
pub struct CreakingHeartBlock;

impl CreakingHeartBlock {
    /// Vanilla `EnvironmentAttributes.CREAKING_ACTIVE` at the heart.
    #[must_use]
    pub fn creaking_active(world: &World, pos: &BlockPos) -> bool {
        world
            .environment_attributes()
            .get_value_bool(EnvironmentAttribute::GameplayCreakingActive, pos)
    }

    fn is_aligned_pale_oak_log(state_id: BlockStateId, axis: Axis) -> bool {
        let block = state_id.to_block();
        block.has_tag(&tag::Block::MINECRAFT_PALE_OAK_LOGS)
            && PaleOakWoodLikeProperties::from_state_id(state_id).axis == axis
    }

    /// Vanilla `hasRequiredLogs`: pale oak logs on both ends along the heart's axis.
    pub fn has_required_logs(world: &dyn BlockAccessor, pos: &BlockPos, axis: Axis) -> bool {
        let (pos_a, pos_b) = match axis {
            Axis::X => (pos.west(), pos.east()),
            Axis::Y => (pos.down(), pos.up()),
            Axis::Z => (pos.north(), pos.south()),
        };
        Self::is_aligned_pale_oak_log(world.get_block_state_id(&pos_a), axis)
            && Self::is_aligned_pale_oak_log(world.get_block_state_id(&pos_b), axis)
    }

    /// Vanilla `updateState`: only an uprooted heart that has its logs wakes up here; the block
    /// entity uproots it.
    fn update_state(world: &World, pos: &BlockPos, state_id: BlockStateId) -> BlockStateId {
        let mut props = CreakingHeartLikeProperties::from_state_id(state_id);
        if props.creaking_heart_state == CreakingHeartState::Uprooted
            && Self::has_required_logs(world, pos, props.axis)
        {
            props.creaking_heart_state = if Self::creaking_active(world, pos) {
                CreakingHeartState::Awake
            } else {
                CreakingHeartState::Dormant
            };
            return props.to_state_id(&pumpkin_data::Block::CREAKING_HEART);
        }
        state_id
    }
}

impl BlockBehaviour for CreakingHeartBlock {
    /// Vanilla `getStateForPlacement`.
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut props = CreakingHeartLikeProperties::from_state_id(args.block.default_state.id);
        props.axis = match args.direction {
            pumpkin_data::BlockDirection::North | pumpkin_data::BlockDirection::South => Axis::Z,
            pumpkin_data::BlockDirection::East | pumpkin_data::BlockDirection::West => Axis::X,
            pumpkin_data::BlockDirection::Up | pumpkin_data::BlockDirection::Down => Axis::Y,
        };
        Self::update_state(args.world, args.position, props.to_state_id(args.block))
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        if args.world.get_block_entity(args.position).is_none() {
            args.world
                .add_block_entity(Arc::new(CreakingHeartBlockEntity::new(*args.position)));
        }
    }

    /// Vanilla `updateShape`: re-checks the logs one tick later.
    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        args.world
            .schedule_block_tick(args.block, *args.position, 1, TickPriority::Normal);
        args.state_id
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let state_id = args.world.get_block_state_id(args.position);
        let new_state = Self::update_state(args.world, args.position, state_id);
        if new_state != state_id {
            args.world
                .set_block_state(args.position, new_state, BlockFlags::NOTIFY_ALL);
        }
    }

    /// Vanilla `getAnalogOutputSignal`.
    fn get_comparator_output(&self, args: GetComparatorOutputArgs<'_>) -> Option<u8> {
        if CreakingHeartLikeProperties::from_state_id(args.state.id).creaking_heart_state
            == CreakingHeartState::Uprooted
        {
            return Some(0);
        }
        Some(
            args.world
                .get_block_entity(args.position)
                .and_then(|be| {
                    be.as_any()
                        .downcast_ref::<CreakingHeartBlockEntity>()
                        .map(CreakingHeartBlockEntity::analog_output_signal)
                })
                .unwrap_or(0),
        )
    }
}
