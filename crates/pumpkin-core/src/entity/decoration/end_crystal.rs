use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::entity::boss::ender_dragon::EnderDragonEntity;
use crate::entity::{Entity, EntityBase, living::LivingEntity};
use crate::server::Server;
use pumpkin_data::{
    damage::DamageType,
    tag::{self, Taggable},
};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use pumpkin_world::world::BlockFlags;

pub struct EndCrystalEntity {
    entity: Entity,
    beam_target: Mutex<Option<BlockPos>>,
    show_bottom: AtomicBool,
}

impl EndCrystalEntity {
    #[must_use]
    pub const fn new(mut entity: Entity) -> Self {
        entity.blocks_building = true;
        Self {
            entity,
            beam_target: Mutex::new(None),
            // Vanilla `DEFAULT_SHOW_BOTTOM`
            show_bottom: AtomicBool::new(true),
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

    /// Vanilla `setPermanentlyInvulnerable`: the entity's own `Invulnerable` flag, saved with it.
    pub fn set_invulnerable(&self, invulnerable: bool) {
        self.entity
            .invulnerable
            .store(invulnerable, Ordering::Relaxed);
    }

    pub fn is_invulnerable(&self) -> bool {
        self.entity.is_invulnerable()
    }

    /// Vanilla `onDestroyedBy`: the fight counts its crystals again, or stops a respawn this
    /// crystal was part of, and the dragon hears of it.
    fn on_destroyed_by(&self, cause: Option<&dyn EntityBase>) {
        let world = self.entity.world.load();
        let dragon = world.dragon_fight.as_ref().and_then(|fight_mutex| {
            match fight_mutex.try_lock() {
                Ok(mut fight) => fight.on_crystal_destroyed(&world, self.entity.entity_uuid),
                Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned
                    .into_inner()
                    .on_crystal_destroyed(&world, self.entity.entity_uuid),
                // The fight's own explosions (its respawn) blew this one up while it holds the
                // lock: it counts the crystal on its next tick.
                Err(std::sync::TryLockError::WouldBlock) => {
                    world
                        .dragon_fight_pending
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(self.entity.entity_uuid);
                    None
                }
            }
        });
        if let Some(dragon) = dragon.and_then(|uuid| {
            world
                .entities
                .load()
                .iter()
                .find(|entity| entity.get_entity().entity_uuid == uuid)
                .cloned()
        }) && let Some(dragon) = dragon.cast_any().downcast_ref::<EnderDragonEntity>()
        {
            dragon.on_crystal_destroyed(self, cause);
        }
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
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        // Vanilla `isInvulnerableToBase`: creative players and what bypasses invulnerability
        // break even a crystal of a respawn; fire never does.
        if self.entity.is_invulnerable_to(&damage_type, cause) {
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

        self.on_destroyed_by(cause.or(source));
        true
    }

    /// Vanilla `EndCrystal.kill`: no explosion, but the fight still hears of it.
    fn kill(&self, caller: &dyn EntityBase) {
        self.on_destroyed_by(None);
        self.entity.emit_die_event(caller);
        self.entity.remove();
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        if let Some(target) = self.beam_target() {
            nbt.put(
                "beam_target",
                pumpkin_nbt::tag::NbtTag::IntArray(vec![target.0.x, target.0.y, target.0.z]),
            );
        }
        nbt.put_bool("ShowBottom", self.show_bottom());
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        let target = nbt
            .get_int_array("beam_target")
            .filter(|pos| pos.len() == 3)
            .map(|pos| BlockPos::new(pos[0], pos[1], pos[2]));
        self.set_beam_target(target);
        self.set_show_bottom(nbt.get_bool("ShowBottom").unwrap_or(true));
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}
