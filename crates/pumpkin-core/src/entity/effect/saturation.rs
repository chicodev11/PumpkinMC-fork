use crate::entity::effect::MobEffect;
use crate::entity::living::LivingEntity;

pub struct SaturationMobEffect;

impl MobEffect for SaturationMobEffect {
    fn should_apply_effect_tick(&self, _duration: i32, _amplifier: u8) -> bool {
        true
    }

    fn apply_effect_tick(&self, living: &LivingEntity, amplifier: u8) {
        let world = living.entity.world.load();
        if let Some(entity) = world.get_entity_by_id(living.entity.entity_id)
            && let Some(player) = entity.get_player()
        {
            // Vanilla `eat(amplifier + 1, 1.0)`; the food level caps at 20, so clamping the
            // nutrition there keeps amplifier 255 from overflowing.
            let hunger = (u16::from(amplifier) + 1).min(20) as u8;
            player.hunger_manager.add_hunger(hunger);
            player
                .hunger_manager
                .add_saturation(f32::from(hunger) * 2.0);
        }
    }
}
