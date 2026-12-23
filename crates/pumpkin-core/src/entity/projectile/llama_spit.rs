use crate::entity::projectile::owner::ProjectileOwner;
use std::sync::atomic::Ordering;

use pumpkin_data::damage::DamageType;
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use pumpkin_world::clip::ClipBlock;

use crate::{
    entity::{
        Entity, EntityBase,
        living::LivingEntity,
        projectile::{
            ProjectileHit, ThrownItemEntity, get_hit_result_on_move_vector,
            hit_target_or_deflect_self, update_rotation,
        },
    },
    server::Server,
};

pub const LLAMA_SPIT_GRAVITY: f64 = 0.06;

pub struct LlamaSpitEntity {
    pub thrown: ThrownItemEntity,
}

impl LlamaSpitEntity {
    #[must_use]
    pub const fn new(entity: Entity) -> Self {
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: LLAMA_SPIT_GRAVITY,
        };

        Self { thrown }
    }

    #[must_use]
    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let owner_pos = shooter.pos.load();
        let body_yaw_rad = f64::from(shooter.body_yaw.load()).to_radians();
        let bb_width = f64::from(shooter.entity_dimension.load().width);
        let offset = f64::midpoint(bb_width, 1.0);
        let x = owner_pos.x - offset * body_yaw_rad.sin();
        let y = owner_pos.y + shooter.get_eye_height() - 0.1;
        let z = owner_pos.z + offset * body_yaw_rad.cos();
        entity.set_pos(Vector3::new(x, y, z));

        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::new(Some(shooter)),
            gravity: LLAMA_SPIT_GRAVITY,
        };

        Self { thrown }
    }
}

impl EntityBase for LlamaSpitEntity {
    fn get_projectile_owner(&self) -> Option<&ProjectileOwner> {
        Some(&self.thrown.owner)
    }

    /// Vanilla `LlamaSpit.tick`: it flies on through what it hits, only a block stops it.
    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        const AIR_DRAG: f64 = 0.99f32 as f64;
        let entity = self.get_entity();
        self.thrown.owner.tick(entity);
        entity.tick(caller, server);
        if entity.is_removed() {
            return;
        }
        let world = entity.world.load();
        let movement = entity.velocity.load();
        let hit = get_hit_result_on_move_vector(
            caller,
            |other| self.thrown.can_hit_entity(&world, other),
            ClipBlock::Collider,
        );
        if let Some(hit) = hit {
            hit_target_or_deflect_self(caller, hit, server);
        }
        update_rotation(entity, false);
        let bounding_box = entity.bounding_box.load();
        let touches_air =
            BlockPos::iterate(bounding_box.min_block_pos(), bounding_box.max_block_pos())
                .any(|pos| world.get_block_state(&pos).is_air());
        if !touches_air || entity.touching_water.load(Ordering::Relaxed) {
            entity.remove();
        }
        if entity.is_removed() {
            return;
        }
        let mut velocity = movement * AIR_DRAG;
        if !entity.has_no_gravity() {
            velocity.y -= LLAMA_SPIT_GRAVITY;
        }
        entity.velocity.store(velocity);
        entity.set_pos(entity.pos.load() + movement);
    }

    fn get_entity(&self) -> &Entity {
        self.thrown.get_entity()
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }

    fn on_hit(&self, hit: ProjectileHit) {
        if matches!(hit, ProjectileHit::Block { .. }) {
            self.get_entity().remove();
        }
        if let ProjectileHit::Entity {
            ref entity,
            hit_pos,
            ..
        } = hit
        {
            let world = self.get_entity().world.load();
            // Only a living owner's spit hurts.
            let Some(owner) = self
                .thrown
                .owner
                .get(&world)
                .filter(|owner| owner.get_living_entity().is_some())
            else {
                return;
            };

            if entity.damage_with_context(
                entity.as_ref(),
                1.0,
                DamageType::SPIT,
                Some(hit_pos),
                Some(self),
                Some(owner.as_ref()),
            ) {
                crate::enchantment::EnchantmentHelper::do_post_attack_effects(
                    entity.as_ref(),
                    Some(owner.as_ref()),
                    self,
                    DamageType::SPIT,
                );
            }
        }
    }
}
