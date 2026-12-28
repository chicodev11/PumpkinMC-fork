use crate::entity::EntityBase;
use crate::entity::player::Player;
use pumpkin_data::Block;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::damage::DamageType;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::entity::EntityStatus;
use pumpkin_protocol::bedrock::server::actor_event::ActorEventID;
use pumpkin_protocol::codec::var_int::VarInt;
use std::sync::atomic::{AtomicI32, Ordering};

pub const MAX_AIR: i32 = 300;
pub const AIR_RECOVERY_RATE: i32 = 4;
pub const AIR_DEPLETION_RATE: i32 = 1;
pub const DROWNING_INTERVAL: i32 = 20;
pub const DROWNING_DAMAGE: f32 = 2.0;

pub struct BreathManager {
    pub air_supply: AtomicI32,
}

impl Default for BreathManager {
    fn default() -> Self {
        Self {
            air_supply: AtomicI32::new(MAX_AIR),
        }
    }
}

impl BreathManager {
    /// The air part of vanilla `LivingEntity.baseTick` for a player.
    pub fn tick(&self, player: &Player) {
        let living = &player.living_entity;
        if !living.is_alive() {
            return;
        }
        let entity = &living.entity;
        let world = player.world();
        let air = self.air_supply.load(Ordering::Relaxed);
        if !entity.is_submerged_in_water()
            || world.get_block(&entity.get_eye_pos().to_block_pos()) == &Block::BUBBLE_COLUMN
        {
            self.recover_air(player, air);
            return;
        }

        let water_breathing = living.has_effect(&StatusEffect::WATER_BREATHING)
            || living.has_effect(&StatusEffect::CONDUIT_POWER);
        let nautilus_breathing = living.has_effect(&StatusEffect::BREATH_OF_THE_NAUTILUS);
        let invulnerable = player
            .abilities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .invulnerable;
        if !water_breathing && !nautilus_breathing && !invulnerable {
            // Vanilla `decreaseAirSupply`: with `oxygen_bonus` (Respiration) a tick only costs
            // air with chance 1 / (bonus + 1).
            let oxygen_bonus = living.get_attribute_value(&Attributes::OXYGEN_BONUS);
            if oxygen_bonus <= 0.0 || rand::random::<f64>() < 1.0 / (oxygen_bonus + 1.0) {
                self.set_air_supply(player, air - AIR_DEPLETION_RATE);
            }
            if self.air_supply.load(Ordering::Relaxed) <= -DROWNING_INTERVAL {
                self.set_air_supply(player, 0);
                world.send_entity_status(entity, EntityStatus::DrownParticles, ActorEventID::None);
                living.damage(player, DROWNING_DAMAGE, DamageType::DROWN);
            }
        } else if !nautilus_breathing || water_breathing {
            self.recover_air(player, air);
        }
        living.dismount_underwater();
    }

    fn recover_air(&self, player: &Player, air: i32) {
        if air < MAX_AIR {
            self.set_air_supply(player, (air + AIR_RECOVERY_RATE).min(MAX_AIR));
        }
    }

    /// Vanilla `Entity.setAirSupply`, through Bukkit's `EntityAirChangeEvent`.
    fn set_air_supply(&self, player: &Player, mut air: i32) {
        if air == self.air_supply.load(Ordering::Relaxed) {
            return;
        }
        if let Some(server) = player.world().server.upgrade() {
            let mut event =
                crate::plugin::api::events::entity::entity_air_change::EntityAirChangeEvent::new(
                    player.entity_id(),
                    air,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
            air = event.amount;
        }
        self.air_supply.store(air, Ordering::Relaxed);
        self.send_air_supply(player);
    }

    pub fn send_air_supply(&self, player: &Player) {
        let air = self.air_supply.load(Ordering::Relaxed);

        let mut bedrock_meta =
            pumpkin_protocol::bedrock::client::set_actor_data::SyncedActorDataList::new();
        bedrock_meta.set(
            pumpkin_protocol::bedrock::client::set_actor_data::entity_data_key::AIR_SUPPLY,
            pumpkin_protocol::bedrock::client::set_actor_data::MetadataValue::Short(
                air.clamp(0, MAX_AIR) as i16,
            ),
        );

        player.get_entity().set_synced_data(
            pumpkin_data::tracked_data::entity::DATA_AIR_SUPPLY_ID,
            VarInt(air),
        );
        player.get_entity().send_bedrock_actor_data(&bedrock_meta);
    }

    pub fn reset(&self, player: &Player) {
        self.air_supply.store(MAX_AIR, Ordering::Relaxed);
        self.send_air_supply(player);
    }
}
