use uuid::Uuid;

use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::effect::MobEffect;
use crate::entity::living::LivingEntity;
use crate::entity::mob::slime::SlimeEntity;
use crate::entity::r#type::from_type;

/// The medium slimes a mob leaves behind.
const SLIMES: usize = 2;

pub struct OozingMobEffect;

impl MobEffect for OozingMobEffect {
    fn on_mob_death(&self, living: &LivingEntity, _amplifier: u8, _damage_type: &DamageType) {
        let world = living.entity.world.load();
        // Vanilla `numberOfSlimesToSpawn`: no more than `max_entity_cramming` slimes around.
        let cramming = world.level_info.load().game_rules.max_entity_cramming;
        let count = if cramming < 1 {
            SLIMES
        } else {
            let nearby = world
                .get_entities_at_box(&living.entity.bounding_box.load().expand(2.0, 2.0, 2.0))
                .iter()
                .filter(|entity| {
                    let entity = entity.get_entity();
                    entity.entity_type == &EntityType::SLIME
                        && entity.entity_id != living.entity.entity_id
                })
                .count();
            SLIMES.min(
                usize::try_from(cramming)
                    .unwrap_or(0)
                    .saturating_sub(nearby),
            )
        };
        let pos = living.entity.pos.load();
        let spawn_pos = Vector3::new(pos.x, pos.y + 0.5, pos.z);

        for _ in 0..count {
            let entity_arc = from_type(&EntityType::SLIME, spawn_pos, &world, Uuid::new_v4());
            let entity = entity_arc.get_entity();
            entity.set_pos(spawn_pos);
            entity.yaw.store(rand::random::<f32>() * 360.0);
            entity.pitch.store(0.0);

            if let Some(slime) = entity_arc.cast_any().downcast_ref::<SlimeEntity>() {
                slime.set_size(2, true);
            }

            world.spawn_entity(entity_arc);
        }
    }
}
