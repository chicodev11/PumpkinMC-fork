use crate::entity::effect::MobEffect;
use crate::entity::living::LivingEntity;

/// Vanilla 26.4 `FreezingMobEffect`: freezes the mob one tick further every tick.
pub struct FreezingMobEffect;

impl FreezingMobEffect {
    /// Vanilla `FreezingMobEffect.TICKS_ADDED`.
    const TICKS_ADDED: i32 = 1;
}

impl MobEffect for FreezingMobEffect {
    fn should_apply_effect_tick(&self, _duration: i32, _amplifier: u8) -> bool {
        true
    }

    fn apply_effect_tick(&self, living: &LivingEntity, _amplifier: u8) {
        let world = living.entity.world.load();
        if let Some(entity) = world.get_entity_by_id(living.entity.entity_id) {
            living
                .entity
                .freeze_for_ticks(entity.as_ref(), Self::TICKS_ADDED);
        }
    }
}
