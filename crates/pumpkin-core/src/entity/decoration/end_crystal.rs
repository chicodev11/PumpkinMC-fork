use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::entity::{Entity, EntityBase, living::LivingEntity};
use crate::server::Server;
use pumpkin_data::{
    damage::DamageType,
    tag::{self, Taggable},
};
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use pumpkin_world::world::BlockFlags;

pub struct EndCrystalEntity {
    entity: Entity,
    beam_target: Mutex<Option<BlockPos>>,
    show_bottom: AtomicBool,
    invulnerable: AtomicBool,
}

impl EndCrystalEntity {
    #[must_use]
    pub const fn new(mut entity: Entity) -> Self {
        entity.blocks_building = true;
        Self {
            entity,
            beam_target: Mutex::new(None),
            show_bottom: AtomicBool::new(false),
            invulnerable: AtomicBool::new(false),
        }
    }

    pub fn set_show_bottom(&self, show_bottom: bool) {
        self.show_bottom.store(show_bottom, Ordering::Relaxed);
        self.entity.set_synced_data(
            pumpkin_data::tracked_data::end_crystal::SHOW_BOTTOM,
            show_bottom,
        );
    }

    pub fn show_bottom(&self) -> bool {
        self.show_bottom.load(Ordering::Relaxed)
    }

    pub fn set_beam_target(&self, beam_target: Option<BlockPos>) {
        *self
            .beam_target
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = beam_target;
        self.entity.set_synced_data(
            pumpkin_data::tracked_data::end_crystal::BEAM_TARGET,
            beam_target,
        );
    }

    pub fn beam_target(&self) -> Option<BlockPos> {
        *self
            .beam_target
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_invulnerable(&self, invulnerable: bool) {
        self.invulnerable.store(invulnerable, Ordering::Relaxed);
    }

    pub fn is_invulnerable(&self) -> bool {
        self.invulnerable.load(Ordering::Relaxed)
    }
}

impl EntityBase for EndCrystalEntity {
    /// Vanilla `EndCrystal.tick`: no base tick, but block effects, portals, and fire under the
    /// crystal while the dimension has a dragon fight.
    fn tick(&self, caller: &dyn EntityBase, _server: &Server) {
        let entity = &self.entity;
        entity.update_last_pos();
        entity.tick_block_collisions(caller);
        entity.tick_portal(caller);
        if entity.is_removed() {
            return;
        }
        let world = entity.world.load();
        let pos = entity.block_pos.load();
        if world.dragon_fight.is_some() && world.get_block_state(&pos).is_air() {
            let fire = crate::block::blocks::fire::FireBlockBase::get_state(&world, &pos);
            world.set_block_state(&pos, fire, BlockFlags::NOTIFY_ALL);
        }
    }

    fn can_hit(&self) -> bool {
        true
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn damage_with_context(
        &self,
        _caller: &dyn EntityBase,
        _amount: f32,
        damage_type: DamageType,
        _position: Option<Vector3<f64>>,
        _source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        if self.is_invulnerable() {
            return false;
        }
        // Vanilla `EndCrystal.hurtServer`: the dragon cannot break its own crystals.
        if cause.is_some_and(|cause| {
            cause.get_entity().entity_type == &pumpkin_data::entity::EntityType::ENDER_DRAGON
        }) {
            return false;
        }
        if self.entity.is_removed() {
            return true;
        }

        self.entity.remove();
        let world = self.entity.world.load();
        if !damage_type.has_tag(&tag::DamageType::MINECRAFT_IS_EXPLOSION) {
            let pos = self.entity.pos.load();
            // Vanilla `EndCrystal.hurtServer`: whoever broke it is credited.
            let damage_source = cause.and_then(|cause| {
                let world = cause.get_entity().world.load();
                world
                    .get_entity_by_uuid(cause.get_entity().entity_uuid)
                    .or_else(|| {
                        world
                            .get_player_by_uuid(cause.get_entity().entity_uuid)
                            .map(|player| player as std::sync::Arc<dyn EntityBase>)
                    })
                    .map(|attacker| crate::world::explosion::ExplosionDamageSource {
                        damage_type: DamageType::PLAYER_EXPLOSION,
                        attacker: Some(attacker),
                    })
            });
            world.explode_with(
                pos,
                6.0,
                crate::world::ExplosionInteraction::Block,
                crate::world::explosion::ExplosionOptions {
                    damage_source,
                    ..crate::world::explosion::ExplosionOptions::from_source(self)
                },
            );
        }

        if let Some(ref fight_mutex) = world.dragon_fight
            && let Ok(mut fight) = fight_mutex.lock()
        {
            fight.on_crystal_destroyed(&world, self.entity.entity_uuid);
        }

        true
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}
