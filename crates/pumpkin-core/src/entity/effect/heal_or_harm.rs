use pumpkin_data::effect::StatusEffect;

use crate::entity::effect::MobEffect;
use crate::entity::living::LivingEntity;

/// Vanilla `HealOrHarmMobEffect`: `/effect` keeps it going for as many ticks as asked for.
pub struct HealOrHarmMobEffect {
    pub effect: &'static StatusEffect,
}

impl MobEffect for HealOrHarmMobEffect {
    fn should_apply_effect_tick(&self, duration: i32, _amplifier: u8) -> bool {
        duration >= 1
    }

    fn apply_effect_tick(&self, living: &LivingEntity, amplifier: u8) {
        living.apply_instant_effect(self.effect, amplifier, None, None);
    }
}
