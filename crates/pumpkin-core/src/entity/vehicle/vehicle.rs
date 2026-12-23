use crossbeam::atomic::AtomicCell;
use pumpkin_data::damage::DamageType;
use std::sync::atomic::{AtomicI32, Ordering};

use crate::entity::Entity;
use pumpkin_protocol::java::client::play::Metadata;

use crate::entity::EntityBase;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_util::GameMode;

pub struct VehicleEntity {
    pub entity: Entity,
    pub hurt_time: AtomicI32,
    pub hurt_dir: AtomicI32,
    pub damage: AtomicCell<f32>,
}

impl VehicleEntity {
    pub const fn new(entity: Entity) -> Self {
        Self {
            entity,
            hurt_time: AtomicI32::new(0),
            hurt_dir: AtomicI32::new(1),
            damage: AtomicCell::new(0.0),
        }
    }

    pub fn tick(&self) {
        let current_hurt = self.hurt_time.load(Ordering::Relaxed);
        let hurt_ticked = current_hurt > 0;
        if hurt_ticked {
            self.hurt_time.store(current_hurt - 1, Ordering::Relaxed);
        }

        let current_damage = self.damage.load();
        let damage_ticked = current_damage > 0.0;
        if damage_ticked {
            self.damage.store(current_damage - 1.0);
        }

        if hurt_ticked || damage_ticked {
            self.send_wobble_metadata();
        }

        let mut update_event =
            crate::plugin::api::events::vehicle::vehicle_update::VehicleUpdateEvent::new(
                self.entity.entity_id,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut update_event);
        }

        // Coalesce pushed velocity to once per tick (boats use the default push()).
        if self.entity.velocity_dirty.swap(false, Ordering::SeqCst) {
            self.entity.send_velocity();
        }
    }

    pub async fn create(&self) {
        let mut create_event =
            crate::plugin::api::events::vehicle::vehicle_create::VehicleCreateEvent::new(
                self.entity.entity_id,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server.plugin_manager.fire(&server, &mut create_event).await;
        }
    }

    pub async fn move_vehicle(
        &self,
        from: pumpkin_util::math::vector3::Vector3<f64>,
        to: pumpkin_util::math::vector3::Vector3<f64>,
    ) {
        let mut move_event =
            crate::plugin::api::events::vehicle::vehicle_move::VehicleMoveEvent::new(
                self.entity.entity_id,
                from,
                to,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server.plugin_manager.fire(&server, &mut move_event).await;
        }
    }

    pub async fn collide_entity(&self, collided_entity_id: i32) {
        let mut base_event =
            crate::plugin::api::events::vehicle::vehicle_collision::VehicleCollisionEvent::new(
                self.entity.entity_id,
            );
        let mut collide_event = crate::plugin::api::events::vehicle::vehicle_entity_collision::VehicleEntityCollisionEvent::new(
            self.entity.entity_id,
            collided_entity_id,
        );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server.plugin_manager.fire(&server, &mut base_event).await;
            server
                .plugin_manager
                .fire(&server, &mut collide_event)
                .await;
        }
    }

    pub async fn collide_block(&self, block_pos: pumpkin_util::math::position::BlockPos) {
        let mut base_event =
            crate::plugin::api::events::vehicle::vehicle_collision::VehicleCollisionEvent::new(
                self.entity.entity_id,
            );
        let mut collide_event = crate::plugin::api::events::vehicle::vehicle_block_collision::VehicleBlockCollisionEvent::new(
            self.entity.entity_id,
            block_pos,
        );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server.plugin_manager.fire(&server, &mut base_event).await;
            server
                .plugin_manager
                .fire(&server, &mut collide_event)
                .await;
        }
    }

    pub fn set_damage(&self, damage: f32) {
        self.damage.store(damage);
    }

    pub fn get_damage(&self) -> f32 {
        self.damage.load()
    }

    pub fn set_hurt_time(&self, hurt_time: i32) {
        self.hurt_time.store(hurt_time, Ordering::Relaxed);
    }

    pub fn get_hurt_time(&self) -> i32 {
        self.hurt_time.load(Ordering::Relaxed)
    }

    pub fn set_hurt_dir(&self, hurt_dir: i32) {
        self.hurt_dir.store(hurt_dir, Ordering::Relaxed);
    }

    pub fn get_hurt_dir(&self) -> i32 {
        self.hurt_dir.load(Ordering::Relaxed)
    }

    pub fn send_wobble_metadata(&self) {
        self.entity.send_meta_data(
            &[
                Metadata::new(
                    pumpkin_data::tracked_data::boat::ID_HURT,
                    VarInt(self.get_hurt_time()),
                ),
                Metadata::new(
                    pumpkin_data::tracked_data::boat::ID_HURTDIR,
                    VarInt(self.get_hurt_dir()),
                ),
            ],
            None,
        );
        self.entity.send_meta_data(
            &[Metadata::new(
                pumpkin_data::tracked_data::boat::ID_DAMAGE,
                self.get_damage(),
            )],
            None,
        );
    }

    /// Vanilla `VehicleEntity.destroy`: killed, and its item dropped.
    pub fn destroy(&self, caller: &dyn EntityBase, cause: Option<&dyn EntityBase>) {
        self.entity.kill_by(caller, cause);
        let world = self.entity.world.load();
        if !world.level_info.load().game_rules.entity_drops {
            return;
        }
        let item_key = match self.entity.entity_type.resource_name {
            "command_block_minecart" | "spawner_minecart" => "minecart",
            name => name,
        };
        let Some(item) = pumpkin_data::item::Item::from_registry_key(item_key) else {
            return;
        };
        let mut stack = pumpkin_data::item_stack::ItemStack::new(1, item);
        if let Some(name) = self.entity.custom_name.load().as_ref().clone() {
            stack.set_data_component(pumpkin_data::data_component_impl::CustomNameImpl { name });
        }
        self.entity.spawn_at_location(stack);
    }

    /// Vanilla `VehicleEntity.hurtServer`. `source_destroys` is `shouldSourceDestroy`, and
    /// `destroy` runs when the vehicle breaks for anyone but a creative player.
    pub fn hurt(
        &self,
        amount: f32,
        damage_type: &DamageType,
        cause: Option<&dyn EntityBase>,
        source_destroys: bool,
        destroy: &dyn Fn(),
    ) -> bool {
        if self.entity.is_removed() {
            return true;
        }
        if self.entity.is_invulnerable_to(damage_type, cause) {
            return false;
        }

        let attacker_id = cause.map(|cause| cause.get_entity().entity_id);
        let mut damage_event =
            crate::plugin::api::events::vehicle::vehicle_damage::VehicleDamageEvent::new(
                self.entity.entity_id,
                amount,
                attacker_id,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut damage_event);
        }
        if damage_event.cancelled {
            return false;
        }

        let new_strength = self.apply_damage_wobble(amount);
        self.entity.world.load().emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::EntityDamage.name(),
            self.entity.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: cause,
            },
        );

        let is_creative = cause
            .and_then(EntityBase::get_player)
            .is_some_and(|player| player.gamemode.load() == GameMode::Creative);
        if !is_creative && new_strength <= 40.0 && !source_destroys {
            return true;
        }

        let mut destroy_event =
            crate::plugin::api::events::vehicle::vehicle_destroy::VehicleDestroyEvent::new(
                self.entity.entity_id,
                attacker_id,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut destroy_event);
        }
        if destroy_event.cancelled {
            return false;
        }

        if is_creative && !source_destroys {
            self.entity.remove();
        } else {
            destroy();
        }
        true
    }

    /// Vanilla `ContainerEntity.chestVehicleDestroyed`: breaking it by hand angers piglins.
    pub fn anger_piglins(&self, source: Option<&dyn EntityBase>) {
        let world = self.entity.world.load();
        if let Some(player) = source
            .and_then(EntityBase::get_player)
            .and_then(|player| world.get_player_by_uuid(player.gameprofile.id))
        {
            crate::entity::mob::piglin_ai::anger_nearby_piglins(&world, &player, true);
        }
    }

    /// Applies the standard minecart damage wobble without destroying the vehicle.
    /// TNT minecarts use this before deciding whether damage primes or breaks them.
    pub fn apply_damage_wobble(&self, amount: f32) -> f32 {
        let current_side = self.get_hurt_dir();
        self.set_hurt_dir(-current_side);
        self.set_hurt_time(10);
        self.entity.velocity_dirty.store(true, Ordering::SeqCst);

        let current_strength = self.get_damage();
        let new_strength = current_strength + amount * 10.0;
        self.set_damage(new_strength);

        self.send_wobble_metadata();
        new_strength
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_protocol::codec::var_int::VarInt;
    use pumpkin_protocol::java::client::play::Metadata;
    use pumpkin_util::version::JavaMinecraftVersion;

    fn wobble_metadata(version: JavaMinecraftVersion) -> Vec<u8> {
        let mut bytes = Vec::new();
        Metadata::new(pumpkin_data::tracked_data::boat::ID_HURT, VarInt(10))
            .write(&mut bytes, &version)
            .unwrap();
        Metadata::new(pumpkin_data::tracked_data::boat::ID_HURTDIR, VarInt(-1))
            .write(&mut bytes, &version)
            .unwrap();
        Metadata::new(pumpkin_data::tracked_data::boat::ID_DAMAGE, 10.0f32)
            .write(&mut bytes, &version)
            .unwrap();
        bytes
    }

    #[test]
    fn wobble_metadata_serializes_hurt_and_damage_together() {
        let mut expected = vec![8, 1, 10, 9, 1, 0xff, 0xff, 0xff, 0xff, 0x0f, 10, 3];
        expected.extend(10.0f32.to_be_bytes());

        assert_eq!(wobble_metadata(JavaMinecraftVersion::V_1_21_11), expected);
        assert_eq!(wobble_metadata(JavaMinecraftVersion::V_26_2), expected);
    }
}
