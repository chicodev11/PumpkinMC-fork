use std::sync::Arc;

use pumpkin_data::BlockState;
use pumpkin_data::enchantment::ReplaceDiskPredicate;
use pumpkin_data::game_event::GameEvent;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::BlockFlags;

use super::EnchantmentEntityEffectExt;
use super::replace_disk::ReplaceDiskPredicateExt;
use crate::entity::Entity;
use crate::entity::player::Player;
use crate::world::World;

/// Vanilla `ReplaceBlock`: replaces the block at an offset position.
#[derive(Clone, Debug)]
pub struct ReplaceBlock {
    pub offset: Vector3<i32>,
    pub predicate: Option<ReplaceDiskPredicate>,
    pub block_state: &'static BlockState,
    pub trigger_game_event: Option<GameEvent>,
}

impl EnchantmentEntityEffectExt for ReplaceBlock {
    fn apply(
        &self,
        world: &Arc<World>,
        _enchantment_level: i32,
        _owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
        position: Vector3<f64>,
    ) {
        let target = BlockPos::containing_vec(position).offset(self.offset);
        if self
            .predicate
            .as_ref()
            .is_none_or(|predicate| predicate.test_world(world, &target))
        {
            set_block_and_emit(
                world,
                &target,
                self.block_state.id,
                entity,
                self.trigger_game_event,
            );
        }
    }
}

/// Vanilla `setBlockAndUpdate`, then the effect's game event if that changed the block.
pub(super) fn set_block_and_emit(
    world: &Arc<World>,
    pos: &BlockPos,
    state: pumpkin_data::BlockStateId,
    entity: Option<&Entity>,
    event: Option<GameEvent>,
) {
    let old_state = world.set_block_state(pos, state, BlockFlags::NOTIFY_ALL);
    if old_state != state
        && let Some(event) = event
    {
        let source = entity.and_then(|entity| world.get_entity_by_id(entity.entity_id));
        world.emit_game_event_by(source.as_deref(), event.name(), pos.to_centered_f64());
    }
}
