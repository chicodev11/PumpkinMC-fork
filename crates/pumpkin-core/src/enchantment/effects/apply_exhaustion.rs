use std::sync::Arc;

use pumpkin_data::enchantment::LevelBasedValue;
use pumpkin_util::math::vector3::Vector3;

use super::EnchantmentEntityEffectExt;
use crate::entity::Entity;
use crate::entity::player::Player;
use crate::world::World;

/// Enchantment entity effect that applies food exhaustion to a player.
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyExhaustion {
    pub amount: LevelBasedValue,
}

impl ApplyExhaustion {
    #[must_use]
    pub const fn new(amount: LevelBasedValue) -> Self {
        Self { amount }
    }

    /// Vanilla `ApplyExhaustion.apply`: only the affected entity, and only if it is a player.
    pub fn apply(&self, world: &Arc<World>, enchantment_level: i32, entity: Option<&Entity>) {
        if let Some(player) = entity.and_then(|e| world.get_player_by_id(e.entity_id)) {
            player.add_exhaustion(self.amount.calculate(enchantment_level));
        }
    }
}

impl EnchantmentEntityEffectExt for ApplyExhaustion {
    fn apply(
        &self,
        world: &Arc<World>,
        enchantment_level: i32,
        _owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
        _position: Vector3<f64>,
    ) {
        self.apply(world, enchantment_level, entity);
    }
}
