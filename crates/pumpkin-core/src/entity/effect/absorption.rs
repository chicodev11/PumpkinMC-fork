use pumpkin_data::effect::StatusEffect;

use crate::entity::effect::MobEffect;
use crate::entity::living::LivingEntity;

/// Vanilla `AbsorptionMobEffect`: ends once its hearts are gone.
pub struct AbsorptionMobEffect;

impl MobEffect for AbsorptionMobEffect {
    fn should_apply_effect_tick(&self, _duration: i32, _amplifier: u8) -> bool {
        true
    }

    fn apply_effect_tick(&self, living: &LivingEntity, _amplifier: u8) {
        if living.get_absorption() <= 0.0 {
            living.remove_effect(&StatusEffect::ABSORPTION);
        }
    }
}
