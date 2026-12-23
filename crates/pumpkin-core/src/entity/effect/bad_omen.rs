use pumpkin_data::effect::StatusEffect;
use pumpkin_data::potion::Effect;
use pumpkin_util::Difficulty;

use crate::entity::effect::MobEffect;
use crate::entity::living::LivingEntity;
use crate::world::raid::Raid;

/// Vanilla `BadOmenMobEffect`: turns into Raid Omen in a village.
pub struct BadOmenMobEffect;

impl BadOmenMobEffect {
    const RAID_OMEN_DURATION: i32 = 600;
}

impl MobEffect for BadOmenMobEffect {
    fn should_apply_effect_tick(&self, _duration: i32, _amplifier: u8) -> bool {
        true
    }

    fn apply_effect_tick(&self, living: &LivingEntity, amplifier: u8) {
        let world = living.entity.world.load();
        let Some(player) = world.get_player_by_id(living.entity.entity_id) else {
            return;
        };
        let pos = living.entity.block_pos.load();
        if player.is_spectator()
            || world.level_info.load().difficulty == Difficulty::Peaceful
            || !world.is_village(&pos)
        {
            return;
        }
        let raid_is_full = world
            .raids
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_raid_at(&pos)
            .is_some_and(|raid| raid.get_raid_omen_level() >= Raid::MAX_RAID_OMEN_LEVEL);
        if raid_is_full {
            return;
        }
        player.add_effect(Effect {
            effect_type: &StatusEffect::RAID_OMEN,
            duration: Self::RAID_OMEN_DURATION,
            amplifier,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: true,
        });
        player.set_raid_omen_position(pos);
        living.remove_effect(&StatusEffect::BAD_OMEN);
    }
}
