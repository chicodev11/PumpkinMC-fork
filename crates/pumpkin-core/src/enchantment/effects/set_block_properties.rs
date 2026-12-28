use std::sync::Arc;

use pumpkin_data::Block;
use pumpkin_data::game_event::GameEvent;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use super::EnchantmentEntityEffectExt;
use super::replace_block::set_block_and_emit;
use crate::entity::Entity;
use crate::entity::player::Player;
use crate::world::World;

/// Vanilla `SetBlockProperties`: sets the properties the block at an offset position has.
#[derive(Clone, Debug)]
pub struct SetBlockProperties {
    pub properties: &'static [(&'static str, &'static str)],
    pub offset: Vector3<i32>,
    pub trigger_game_event: Option<GameEvent>,
}

impl EnchantmentEntityEffectExt for SetBlockProperties {
    fn apply(
        &self,
        world: &Arc<World>,
        _enchantment_level: i32,
        _owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
        position: Vector3<f64>,
    ) {
        let target = BlockPos::containing_vec(position).offset(self.offset);
        let state = world.get_block_state_id(&target);
        let block = Block::from_state_id(state);
        let properties: Vec<_> = self
            .properties
            .iter()
            .filter_map(|(key, value)| block.parse_property(key, value).ok())
            .collect();
        let modified = block.apply_properties(state, &properties);
        if modified != state {
            set_block_and_emit(world, &target, modified, entity, self.trigger_game_event);
        }
    }
}
