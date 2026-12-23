use pumpkin_data::damage::DamageType;

use crate::entity::effect::MobEffect;
use crate::entity::living::LivingEntity;

pub struct PoisonMobEffect;

impl MobEffect for PoisonMobEffect {
    fn should_apply_effect_tick(&self, duration: i32, amplifier: u8) -> bool {
        if duration <= 0 {
            return false;
        }
        // Vanilla `25 >> amplifier`: Java masks the shift distance to 5 bits.
        let tick_rate = 25i32.wrapping_shr(u32::from(amplifier));
        tick_rate <= 0 || duration % tick_rate == 0
    }

    fn apply_effect_tick(&self, living: &LivingEntity, _amplifier: u8) {
        if living.health.load() > 1.0
            && let Some(dyn_self) = living
                .entity
                .world
                .load()
                .get_entity_by_id(living.entity.entity_id)
        {
            dyn_self.damage(&*dyn_self, 1.0, DamageType::MAGIC);
        }
    }
}
