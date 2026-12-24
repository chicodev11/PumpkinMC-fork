use pumpkin_data::particle::Particle;
use pumpkin_data::potion::Effect;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::tracked_data;
use pumpkin_inventory::build_equipment_slots;
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_protocol::bedrock::client::take_item_actor::CTakeItemActor;
use pumpkin_protocol::bedrock::server::actor_event::{ActorEventID, SActorEvent};
use pumpkin_protocol::codec::var_ulong::VarULong;
use pumpkin_util::Difficulty;
use pumpkin_util::GameMode;
use pumpkin_util::Hand;
use pumpkin_util::math::position::BlockPos;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicU8,
    Ordering::{Relaxed, SeqCst},
};
use tracing::warn;
use uuid::Uuid;

use super::experience_orb::ExperienceOrbEntity;
use super::{Entity, EntityBase, GearDamage, NBTStorageInit};
use crate::entity::NBTStorage;
use crate::entity::attributes::Modifier;
use crate::entity::attributes::ModifierOperation;
use crate::entity::attributes::{AttributeInstance, apply_attributes, pack_attributes};
use crate::entity::breath::DROWNING_INTERVAL;
use crate::entity::combat::{CombatRules, CombatTracker, FallLocation, knockback_after_resistance};
use crate::entity::mob::equipment::DEFAULT_EQUIPMENT_DROP_CHANCE;
use crate::entity::mob::neutral::find_by_uuid;
use crate::entity::player::statistics::{CustomStatistic, StatisticCategory};
use crate::server::Server;
use crate::world::World;
use crate::world::loot::LootContextParameters;
use crate::world::scoreboard::NameTagVisibility;
use crossbeam::atomic::AtomicCell;
use pumpkin_data::AttributeModifierSlot;
use pumpkin_data::Block;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::block_properties::{LadderLikeProperties, OakTrapdoorLikeProperties};
use pumpkin_data::data_component_impl::Operation;
use pumpkin_data::data_component_impl::SwingAnimationImpl;
use pumpkin_data::data_component_impl::food::{ConsumableImpl, ConsumeAnimation, ConsumeEffect};
use pumpkin_data::data_component_impl::{
    AttributeModifiersImpl, BlocksAttacksImpl, DeathProtectionImpl, EnchantmentsImpl,
    EquipmentSlot, EquippableImpl, FoodImpl, UseRemainderImpl,
};
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::entity::{EntityPose, EntityStatus, EntityType};
use pumpkin_data::fluid::Fluid;
use pumpkin_data::game_rules::{GameRule, GameRuleValue};
use pumpkin_data::item_stack::{DamageResult, ItemStack};
use pumpkin_data::sound::SoundCategory;
use pumpkin_data::{damage::DamageType, sound::Sound};
use pumpkin_inventory::entity_equipment::EntityEquipment;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::client::play::{
    CHurtAnimation, CSwingArm, CTakeItemEntity, CUpdateMobEffect,
};
use pumpkin_protocol::{
    codec::item_stack_seralizer::ItemStackSerializer,
    java::client::play::{CSetEquipment, MetadataSerializer},
    ser::{NetworkWriteExt, WritingError},
};
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;
use rand::RngExt;
use std::sync::RwLock;

#[derive(Clone, Copy)]
struct LastHurtByMob {
    uuid: Uuid,
    entity_id: i32,
}

/// Enchantments of one slot with their active location-changed effect indices.
pub type ActiveLocationEnchantments =
    Vec<(&'static pumpkin_data::enchantment::Enchantment, Vec<usize>)>;

/// Represents a living entity within the game world.
///
/// This struct encapsulates the core properties and behaviors of living entities, including players, mobs, and other creatures.
#[repr(C)]
pub struct LivingEntity {
    /// The underlying entity object, providing basic entity information and functionality.
    pub entity: Entity,
    /// While set, this (player) entity's own client is sent a `block_break_speed` of zero, so it
    /// does not predict the dig the server is driving (custom blocks, see `Player::continue_mining`).
    pub client_break_speed_locked: AtomicBool,
    /// Vanilla `LivingEntity.locatorBarIcon` (`/waypoint modify`).
    pub locator_bar_icon: std::sync::Mutex<crate::world::waypoints::LocatorBarIcon>,
    /// Tracks the remaining time until the entity can regenerate health.
    pub hurt_cooldown: AtomicI32,
    /// Bukkit `maximumNoDamageTicks`: the hurt cooldown a full hit starts (vanilla 20); a
    /// weaker hit only lands its excess while the cooldown is above half of it.
    pub max_hurt_cooldown: AtomicI32,
    /// Vanilla `LivingEntity.hurtTime`: set to 10 by a full hit, counted down in `baseTick`,
    /// saved as `HurtTime`. `wasHurtRecently` while above zero.
    pub hurt_time: AtomicI32,
    /// Bukkit `setCollidable`: false stops this entity pushing and being pushed by others.
    pub collides: AtomicBool,
    /// Arrows sticking out of the entity, synced so the client renders them.
    arrow_count: AtomicI32,
    remove_arrow_time: AtomicI32,
    stinger_count: AtomicI32,
    remove_stinger_time: AtomicI32,
    /// Stores the amount of damage the entity last received.
    pub last_damage_taken: AtomicCell<f32>,
    /// The current health level of the entity.
    pub health: AtomicCell<f32>,
    /// The current absorption (yellow hearts) on the entity.
    pub absorption: AtomicCell<f32>,
    pub item_use_time: AtomicI32,
    pub item_in_use: std::sync::Mutex<Option<ItemStack>>,
    pub active_hand: std::sync::Mutex<Option<Hand>>,
    /// Vanilla `LivingEntity.swingState`: the swing in progress, which gates new ones.
    swing_state: std::sync::Mutex<SwingState>,
    pub recent_kinetic_enemies: std::sync::Mutex<FxHashMap<i32, i32>>,
    pub death_time: AtomicU8,
    /// Indicates whether the entity is dead. (`on_death` called)
    pub dead: AtomicBool,
    /// Vanilla `wasExperienceConsumed`: a sculk catalyst already took this death's experience.
    pub experience_consumed: AtomicBool,
    /// The distance the entity has been falling.
    pub fall_distance: AtomicCell<f32>,
    /// Vanilla `LivingEntity.fallFlyTicks` for non-player gliders (players keep their own).
    pub fall_fly_ticks: AtomicI32,
    pub active_effects: std::sync::Mutex<FxHashMap<&'static StatusEffect, Effect>>,
    /// Vanilla `MobEffectInstance.hiddenEffect`: instances of an active effect that a stronger
    /// (or longer) one took over, nearest first; they come back when the covering one runs out.
    /// Locked after `active_effects`.
    pub hidden_effects: std::sync::Mutex<FxHashMap<&'static StatusEffect, Vec<Effect>>>,
    pub entity_equipment: Arc<std::sync::Mutex<EntityEquipment>>,
    pub equipment_drop_chances: Arc<std::sync::Mutex<FxHashMap<EquipmentSlot, f32>>>,
    pub movement_input: AtomicCell<Vector3<f64>>,
    speed: AtomicCell<f32>,
    pub equipment_slots: Arc<FxHashMap<usize, EquipmentSlot>>,

    pub jumping: AtomicBool,
    /// Paper `Player.setHealthScaled`: the own client sees health scaled to `health_scale`
    /// (players only).
    pub health_scaled: AtomicBool,
    /// Paper `Player.getHealthScale` (20 by default).
    pub health_scale: AtomicCell<f64>,
    /// Air movement keeps its horizontal speed and skips drag, used during long jumps.
    pub discard_friction: AtomicBool,

    pub jumping_cooldown: AtomicU8,

    pub climbing: AtomicBool,

    /// The position where the entity was last climbing, used for death messages
    pub climbing_pos: AtomicCell<Option<BlockPos>>,

    last_hurt_by_mob: AtomicCell<Option<LastHurtByMob>>,
    last_hurt_by_mob_timestamp: AtomicI32,
    last_damage_type: std::sync::Mutex<Option<DamageType>>,
    /// Entity id of the last damage source's causing entity, 0 when it had none.
    last_damage_attacker: AtomicI32,
    /// Entity id of the last damage source's direct entity, 0 when it had none.
    last_damage_direct: AtomicI32,
    last_damage_stamp: std::sync::atomic::AtomicI64,

    /// The entity ID of the entity this living entity last attacked.
    pub last_attacking_id: AtomicI32,
    /// The tick at which this entity last attacked something (entity age).
    pub last_attack_time: AtomicI32,

    /// Tracks combat entries, assisted falls, kill credit, and death messages.
    pub combat_tracker: std::sync::Mutex<CombatTracker>,

    pub last_hurt_by_player: AtomicCell<Option<Uuid>>,
    pub last_hurt_by_player_memory_time: AtomicI32,
    pub no_action_time: AtomicI32,

    water_movement_speed_multiplier: f32,
    livings_flags: AtomicU8,

    /// The last block position the entity occupied, used to trigger location changed effects.
    pub last_block_pos: AtomicCell<Option<BlockPos>>,

    /// Vanilla `currentImpulseImpactPos` (persisted as `current_explosion_impact_pos`).
    pub current_impulse_impact_pos: AtomicCell<Option<Vector3<f64>>>,
    /// Vanilla `currentImpulseContextResetGraceTime`.
    pub current_impulse_context_reset_grace_time: AtomicI32,

    /// Vanilla `autoSpinAttackTicks`, `autoSpinAttackDmg`, and `autoSpinAttackItemStack`.
    pub auto_spin_attack_ticks: AtomicI32,
    pub auto_spin_attack_dmg: AtomicCell<f32>,
    pub auto_spin_attack_item_stack: std::sync::Mutex<Option<(ItemStack, Option<EquipmentSlot>)>>,

    /// The attributes of the entity
    pub attributes: RwLock<FxHashMap<u8, AttributeInstance>>,
    /// Modifier ids applied from the current item in each equipment slot.
    /// Used to remove them on unequip without the previous stack.
    equipment_attribute_modifier_ids: std::sync::Mutex<FxHashMap<EquipmentSlot, Vec<(u8, String)>>>,
    /// Vanilla `LivingEntity.activeLocationDependentEnchantments`: per slot, the enchantments
    /// whose location-changed effects (by index) are currently on.
    pub active_location_enchantments:
        std::sync::Mutex<FxHashMap<EquipmentSlot, ActiveLocationEnchantments>>,
}

#[derive(Clone)]
struct EffectParticle {
    particle_id: VarInt,
    /// Only `entity_effect` carries a color.
    color: Option<i32>,
}

#[derive(Clone)]
struct EffectParticles(Vec<EffectParticle>);

impl MetadataSerializer for EffectParticles {
    fn write_metadata(
        &self,
        writer: &mut impl std::io::Write,
        _version: &pumpkin_util::version::JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        let count = i32::try_from(self.0.len())
            .map_err(|_| WritingError::Message("Too many effect particles".into()))?;
        writer.write_var_int(&VarInt(count))?;
        for particle in &self.0 {
            writer.write_var_int(&particle.particle_id)?;
            if let Some(color) = particle.color {
                writer.write_i32(color)?;
            }
        }
        Ok(())
    }
}

impl EffectParticle {
    /// Vanilla `MobEffectInstance.getParticleOptions`: some effects have a particle of their own.
    fn from_effect(effect: &Effect) -> Self {
        let own = [
            (&StatusEffect::FREEZING, Particle::Freezing),
            (&StatusEffect::INFESTED, Particle::Infested),
            (&StatusEffect::OOZING, Particle::ItemSlime),
            (&StatusEffect::WEAVING, Particle::ItemCobweb),
            (&StatusEffect::WIND_CHARGED, Particle::SmallGust),
            (&StatusEffect::TRIAL_OMEN, Particle::TrialOmen),
            (&StatusEffect::RAID_OMEN, Particle::RaidOmen),
        ];
        if let Some((_, particle)) = own
            .into_iter()
            .find(|(effect_type, _)| *effect_type == effect.effect_type)
        {
            return Self {
                particle_id: VarInt(particle as i32),
                color: None,
            };
        }
        Self {
            particle_id: VarInt(Particle::EntityEffect as i32),
            color: Some(
                (((if effect.ambient { 38 } else { 255 }) as u32) << 24
                    | effect.effect_type.color as u32) as i32,
            ),
        }
    }
}

fn is_allowed_by_team_rules(
    own_team: Option<&crate::world::scoreboard::Team>,
    their_team: Option<&crate::world::scoreboard::Team>,
) -> bool {
    use crate::world::scoreboard::CollisionRule;

    let own_rule = own_team.map_or(CollisionRule::Always, |team| team.collision_rule);
    let their_rule = their_team.map_or(CollisionRule::Always, |team| team.collision_rule);

    if own_rule == CollisionRule::Never || their_rule == CollisionRule::Never {
        return false;
    }

    let same_team = own_team
        .zip(their_team)
        .is_some_and(|(own, their)| own.name == their.name);

    if (own_rule == CollisionRule::PushOwnTeam || their_rule == CollisionRule::PushOwnTeam)
        && same_team
    {
        return false;
    }

    (own_rule != CollisionRule::PushOtherTeams && their_rule != CollisionRule::PushOtherTeams)
        || same_team
}

/// Who an instant effect came from: the potion or cloud, and who threw or placed it.
#[derive(Clone, Copy)]
pub struct EffectSource<'a> {
    pub direct: &'a dyn EntityBase,
    pub owner: Option<&'a dyn EntityBase>,
}

/// Who hears of a player's death (vanilla `ServerPlayer.die` with the team's
/// `deathMessageVisibility`).
enum DeathMessageAudience {
    Everyone,
    Nobody,
    /// The rest of the team, not the dead player.
    Teammates {
        players: Vec<String>,
        dead: String,
    },
    AllExceptTeam(Vec<String>),
}

impl DeathMessageAudience {
    fn of(world: &World, dead: &str) -> Self {
        let scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(team) = scoreboard.get_entity_team(dead) else {
            return Self::Everyone;
        };
        match team.death_message_visibility {
            NameTagVisibility::Always => Self::Everyone,
            NameTagVisibility::Never => Self::Nobody,
            NameTagVisibility::HideForOtherTeams => Self::Teammates {
                players: team.players.clone(),
                dead: dead.to_string(),
            },
            NameTagVisibility::HideForOwnTeam => Self::AllExceptTeam(team.players.clone()),
        }
    }

    fn includes(&self, name: &str) -> bool {
        let among = |players: &[String]| players.iter().any(|player| player == name);
        match self {
            Self::Everyone => true,
            Self::Nobody => false,
            Self::Teammates { players, dead } => name != dead && among(players),
            Self::AllExceptTeam(players) => !among(players),
        }
    }
}

/// What a death says, after plugins heard of it.
enum PlayerDeathMessage {
    NotAPlayer,
    /// A plugin cancelled `PlayerDeathEvent`: no message, no death screen.
    Cancelled,
    Message(TextComponent),
}

impl LivingEntity {
    pub(crate) const DEFAULT_OFF_GROUND_SPEED: f64 = 0.02;
    pub(crate) const FRICTION_SPEED_THRESHOLD: f64 = 0.6;

    pub fn is_dead_or_dying(&self) -> bool {
        self.health.load() <= 0.0 || self.dead.load(Relaxed)
    }

    pub fn get_speed(&self) -> f32 {
        self.speed.load()
    }

    pub fn set_speed(&self, speed: f32) {
        self.speed.store(speed);
    }

    const USING_ITEM_FLAG: u8 = 1;
    const OFF_HAND_ACTIVE_FLAG: u8 = 2;
    const RANDOM_TELEPORT_ATTEMPTS: usize = 16;
    const USING_RIPTIDE_FLAG: u8 = 4;

    #[must_use]
    pub fn is_auto_spin_attack(&self) -> bool {
        (self.livings_flags.load(Relaxed) & Self::USING_RIPTIDE_FLAG) != 0
    }

    pub fn start_auto_spin_attack(
        &self,
        activation_ticks: i32,
        dmg: f32,
        item_stack: ItemStack,
        slot: Option<EquipmentSlot>,
    ) {
        self.auto_spin_attack_ticks.store(activation_ticks, Relaxed);
        self.auto_spin_attack_dmg.store(dmg);
        *self
            .auto_spin_attack_item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((item_stack, slot));
        self.set_living_flag(Self::USING_RIPTIDE_FLAG, true);
    }

    pub fn stop_auto_spin_attack(&self) {
        self.auto_spin_attack_ticks.store(0, Relaxed);
        self.set_living_flag(Self::USING_RIPTIDE_FLAG, false);
        self.auto_spin_attack_dmg.store(0.0);
        *self
            .auto_spin_attack_item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    /// Vanilla `LivingEntity.checkAutoSpinAttack`.
    pub(crate) fn check_auto_spin_attack(
        &self,
        caller: &dyn EntityBase,
        old_box: BoundingBox,
        current_box: BoundingBox,
    ) {
        let minmax = old_box.minmax(&current_box);
        let world = self.entity.world.load();
        let entities: Vec<Arc<dyn EntityBase>> = world
            .get_all_at_box(&minmax)
            .into_iter()
            .filter(|e| {
                let ent = e.get_entity();
                ent.entity_id != self.entity.entity_id && !e.is_spectator()
            })
            .collect();

        if !entities.is_empty() {
            for entity in entities {
                // Paper `EntityAttemptSpinAttackEvent`
                if entity.get_living_entity().is_some()
                    && world
                        .entity_event(self.entity.entity_id, |attacker| {
                            crate::plugin::api::events::entity::entity_attempt_spin_attack::EntityAttemptSpinAttackEvent {
                                entity: attacker,
                                target: entity.clone(),
                                cancelled: false,
                            }
                        })
                        .is_some_and(|event| event.cancelled)
                {
                    continue;
                }
                if entity.get_living_entity().is_some() {
                    if let Some(player) = caller.get_player() {
                        player.attack(&entity);
                    }
                    self.auto_spin_attack_ticks.store(0, Relaxed);
                    self.entity
                        .velocity
                        .store(self.entity.velocity.load() * -0.2);
                    self.entity.velocity_dirty.store(true, SeqCst);
                    break;
                }
            }
        } else if self.entity.horizontal_collision.load(Relaxed) {
            self.auto_spin_attack_ticks.store(0, Relaxed);
        }

        if self.auto_spin_attack_ticks.load(Relaxed) <= 0 {
            self.stop_auto_spin_attack();
        }
    }

    /// Vanilla `LivingEntity.hasLandedInLiquid`.
    #[must_use]
    pub fn has_landed_in_liquid(&self) -> bool {
        self.entity.velocity.load().y < f64::from(1.0e-5f32) && self.entity.is_in_liquid()
    }

    pub fn set_ignore_fall_damage_from_current_impulse(
        &self,
        ignore_fall_damage: bool,
        new_impulse_impact_pos: Vector3<f64>,
    ) {
        if ignore_fall_damage {
            self.apply_post_impulse_grace_time(POST_IMPULSE_GRACE_TIME);
            self.current_impulse_impact_pos
                .store(Some(new_impulse_impact_pos));
        } else {
            self.current_impulse_context_reset_grace_time
                .store(0, Relaxed);
        }
    }

    pub fn apply_post_impulse_grace_time(&self, ticks: i32) {
        self.current_impulse_context_reset_grace_time
            .fetch_max(ticks, Relaxed);
    }

    #[must_use]
    pub fn is_ignoring_fall_damage_from_current_impulse(&self) -> bool {
        self.current_impulse_impact_pos.load().is_some()
    }

    pub fn try_reset_current_impulse_context(&self) {
        if self.current_impulse_context_reset_grace_time.load(Relaxed) == 0 {
            self.reset_current_impulse_context();
        }
    }

    #[must_use]
    pub fn is_in_post_impulse_grace_time(&self) -> bool {
        self.current_impulse_context_reset_grace_time.load(Relaxed) > 0
    }

    pub fn reset_current_impulse_context(&self) {
        self.current_impulse_context_reset_grace_time
            .store(0, Relaxed);
        self.current_impulse_impact_pos.store(None);
    }

    /// Mirrors `MaceItem.calculateImpactPosition`.
    #[must_use]
    pub fn calculate_impact_position(&self) -> Vector3<f64> {
        let current_pos = self.entity.pos.load();
        match self.current_impulse_impact_pos.load() {
            Some(impact_pos) if impact_pos.y <= current_pos.y => impact_pos,
            _ => current_pos,
        }
    }

    fn hurt_sound_for_entity(entity_type: &'static EntityType) -> Sound {
        entity_type.hurt_sound.unwrap_or(Sound::EntityGenericHurt)
    }

    fn death_sound_for_entity(entity_type: &'static EntityType) -> Sound {
        entity_type.death_sound.unwrap_or(Sound::EntityGenericDeath)
    }

    #[must_use]
    pub fn is_baby(&self) -> bool {
        self.entity.age.load(Relaxed) < 0
    }

    #[must_use]
    pub fn should_drop_loot(&self) -> bool {
        !self.is_baby()
            && self
                .entity
                .world
                .load()
                .level_info
                .load()
                .game_rules
                .mob_drops
    }

    #[must_use]
    pub fn should_drop_experience(&self) -> bool {
        !self.is_baby()
    }

    pub fn make_sound(&self, sound: Sound, category: SoundCategory, volume: f32, pitch: f32) {
        if self.entity.is_silent() {
            return;
        }
        self.entity.world.load().play_sound_fine(
            sound,
            category,
            &self.entity.pos.load(),
            volume,
            pitch,
        );
    }

    fn make_voice_sound(&self, caller: &dyn EntityBase, sound: Sound) {
        // Vanilla Player.playSound: level().playSound(this, ...) leaves out the player itself,
        // whose client plays its own hurt/death sound from the damage event / entity event 3.
        if let Some(player) = caller.get_player() {
            if self.entity.is_silent() {
                return;
            }
            self.entity.world.load().play_sound_raw_expect(
                player,
                sound as u16,
                caller.sound_source(),
                &self.entity.pos.load(),
                1.0,
                self.get_pitch(),
            );
            return;
        }
        let custom_sound = caller.get_mob().and_then(|mob| mob.as_custom_sound());
        self.make_sound(
            sound,
            custom_sound.map_or_else(
                || caller.sound_source(),
                super::custom_sound::CustomSound::sound_category,
            ),
            caller.get_mob().map_or(1.0, |mob| mob.mob_sound_volume()),
            custom_sound.map_or_else(
                || self.get_pitch(),
                super::custom_sound::CustomSound::voice_pitch,
            ),
        );
    }

    pub(crate) fn get_pitch(&self) -> f32 {
        let mut rng = rand::rng();
        if self.is_baby() {
            (rng.random::<f32>() - rng.random::<f32>()) * 0.2 + 1.5
        } else {
            (rng.random::<f32>() - rng.random::<f32>()) * 0.2 + 1.0
        }
    }

    pub fn new(mut entity: Entity) -> Self {
        entity.blocks_building = true;
        let water_movement_speed_multiplier = if entity.entity_type == &EntityType::POLAR_BEAR {
            0.98
        } else if entity.entity_type == &EntityType::SKELETON_HORSE {
            0.96
        } else {
            0.8
        };
        let mut max_health: f32 = 20.0; // Overridden by attribute base below
        Self {
            client_break_speed_locked: AtomicBool::new(false),
            // Populate local attribute instances from the default registry and get initial vars
            attributes: {
                let mut m = FxHashMap::default();

                for (attr, base) in entity.entity_type.attributes {
                    if attr.id == Attributes::MAX_HEALTH.id {
                        max_health = *base as f32;
                    }
                    m.insert(attr.id, AttributeInstance::new(*base));
                }
                std::sync::RwLock::new(m)
            },
            health: AtomicCell::new(max_health), // Initial health value from attributes
            entity,
            hurt_cooldown: AtomicI32::new(0),
            max_hurt_cooldown: AtomicI32::new(20),
            hurt_time: AtomicI32::new(0),
            collides: AtomicBool::new(true),
            arrow_count: AtomicI32::new(0),
            locator_bar_icon: std::sync::Mutex::new(
                crate::world::waypoints::LocatorBarIcon::default(),
            ),
            remove_arrow_time: AtomicI32::new(0),
            stinger_count: AtomicI32::new(0),
            remove_stinger_time: AtomicI32::new(0),
            last_damage_taken: AtomicCell::new(0.0),
            absorption: AtomicCell::new(0.0),
            fall_distance: AtomicCell::new(0.0),
            fall_fly_ticks: AtomicI32::new(0),
            death_time: AtomicU8::new(0),
            dead: AtomicBool::new(false),
            experience_consumed: AtomicBool::new(false),
            item_use_time: AtomicI32::new(0),
            item_in_use: std::sync::Mutex::new(None),
            active_hand: std::sync::Mutex::new(None),
            swing_state: std::sync::Mutex::new(SwingState::default()),
            recent_kinetic_enemies: std::sync::Mutex::new(FxHashMap::default()),
            livings_flags: AtomicU8::new(0),
            active_effects: std::sync::Mutex::new(FxHashMap::default()),
            hidden_effects: std::sync::Mutex::new(FxHashMap::default()),
            entity_equipment: Arc::new(std::sync::Mutex::new(EntityEquipment::new())),
            equipment_drop_chances: Arc::new(std::sync::Mutex::new(FxHashMap::default())),
            equipment_slots: Arc::new(build_equipment_slots()),
            jumping: AtomicBool::new(false),
            health_scaled: AtomicBool::new(false),
            health_scale: AtomicCell::new(20.0),
            discard_friction: AtomicBool::new(false),
            jumping_cooldown: AtomicU8::new(0),
            climbing: AtomicBool::new(false),
            climbing_pos: AtomicCell::new(None),
            last_hurt_by_mob: AtomicCell::new(None),
            last_hurt_by_mob_timestamp: AtomicI32::new(0),
            last_damage_type: std::sync::Mutex::new(None),
            last_damage_attacker: AtomicI32::new(0),
            last_damage_direct: AtomicI32::new(0),
            last_damage_stamp: std::sync::atomic::AtomicI64::new(0),
            last_attacking_id: AtomicI32::new(0),
            last_attack_time: AtomicI32::new(0),
            combat_tracker: std::sync::Mutex::new(CombatTracker::new()),
            last_hurt_by_player: AtomicCell::new(None),
            last_hurt_by_player_memory_time: AtomicI32::new(0),
            no_action_time: AtomicI32::new(0),
            movement_input: AtomicCell::new(Vector3::default()),
            speed: AtomicCell::new(0.0),
            water_movement_speed_multiplier,
            last_block_pos: AtomicCell::new(None),
            current_impulse_impact_pos: AtomicCell::new(None),
            current_impulse_context_reset_grace_time: AtomicI32::new(0),
            auto_spin_attack_ticks: AtomicI32::new(0),
            auto_spin_attack_dmg: AtomicCell::new(0.0),
            auto_spin_attack_item_stack: std::sync::Mutex::new(None),
            equipment_attribute_modifier_ids: std::sync::Mutex::new(FxHashMap::default()),
            active_location_enchantments: std::sync::Mutex::new(FxHashMap::default()),
        }
    }

    pub fn get_last_hurt_by_mob(&self) -> Option<Arc<dyn EntityBase>> {
        let reference = self.last_hurt_by_mob.load()?;
        let world = self.entity.world.load();
        if reference.entity_id != 0 {
            return world.get_entity_by_id(reference.entity_id);
        }
        let attacker = find_by_uuid(&world, reference.uuid)?;
        self.last_hurt_by_mob.store(Some(LastHurtByMob {
            entity_id: attacker.get_entity().entity_id,
            ..reference
        }));
        Some(attacker)
    }

    pub fn get_last_hurt_by_mob_id(&self) -> Option<i32> {
        match self.last_hurt_by_mob.load()?.entity_id {
            0 => self
                .get_last_hurt_by_mob()
                .map(|attacker| attacker.get_entity().entity_id),
            entity_id => Some(entity_id),
        }
    }

    /// Still inside the hurt animation of the last hit taken.
    #[must_use]
    pub fn was_hurt_recently(&self) -> bool {
        self.hurt_time.load(Relaxed) > 0
    }

    pub fn get_last_hurt_by_mob_timestamp(&self) -> i32 {
        self.last_hurt_by_mob_timestamp.load(Relaxed)
    }

    /// Vanilla `setLastHurtMob`: tamed animals go after it.
    pub fn set_last_hurt_mob(&self, target: &Entity) {
        self.last_attacking_id.store(target.entity_id, Relaxed);
        self.last_attack_time
            .store(self.entity.tick_count.load(Relaxed), Relaxed);
    }

    pub fn set_last_hurt_by_mob(&self, attacker: Option<&dyn EntityBase>) {
        self.last_hurt_by_mob.store(attacker.map(|attacker| {
            let entity = attacker.get_entity();
            LastHurtByMob {
                uuid: entity.entity_uuid,
                entity_id: entity.entity_id,
            }
        }));
        self.last_hurt_by_mob_timestamp
            .store(self.entity.tick_count.load(Relaxed), Relaxed);
    }

    fn tick_last_hurt_by_mob(&self) {
        if self.last_hurt_by_mob.load().is_none() {
            return;
        }
        if self.entity.tick_count.load(Relaxed) - self.get_last_hurt_by_mob_timestamp() > 100
            || self
                .get_last_hurt_by_mob()
                .is_some_and(|attacker| !attacker.get_living_entity().is_some_and(Self::is_alive))
        {
            self.set_last_hurt_by_mob(None);
        }
    }

    pub fn get_last_hurt_by_player(&self) -> Option<Arc<crate::entity::player::Player>> {
        let uuid = self.last_hurt_by_player.load()?;
        self.entity.world.load().get_player_by_uuid(uuid)
    }

    /// Returns the entity that should receive kill credit for this entity's death.
    /// Following vanilla Java logic (`LivingEntity.getKillCredit`):
    /// 1. Prioritize `last_hurt_by_player`, which is forgotten 100 ticks after the hit.
    /// 2. Then `last_hurt_by_mob`, which is cleared 100 ticks after the hit.
    pub fn get_kill_credit(&self) -> Option<Arc<dyn EntityBase>> {
        if self.last_hurt_by_player.load().is_some() {
            return self
                .get_last_hurt_by_player()
                .map(|player| player as Arc<dyn EntityBase>);
        }

        if let Some(mob) = self.get_last_hurt_by_mob() {
            return Some(mob);
        }

        None
    }

    /// Vanilla `LivingEntity.onChangedBlock`: location-changed enchantment effects of every
    /// equipped item (Frost Walker, Soul Speed).
    pub fn on_changed_block(&self, caller: &dyn EntityBase, _pos: BlockPos) {
        crate::enchantment::EnchantmentHelper::run_location_changed_effects(caller, self);
        if let Some(mob) = caller.get_mob() {
            mob.on_changed_block(&self.entity.world.load_full());
        }
    }

    /// Vanilla `EntityEquipment.tick` from `LivingEntity.aiStep`: `Item.inventoryTick` for
    /// every equipped stack, then the changed ones go to watchers.
    fn tick_equipment(&self) {
        let world = self.entity.world.load();
        let mut changed = Vec::new();
        {
            let mut equipment = self
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for (slot, stack) in &mut equipment.equipment {
                if !stack.is_empty() && crate::item::items::compass::inventory_tick(stack, &world) {
                    changed.push((slot.clone(), stack.clone()));
                }
            }
        }
        self.send_equipment_changes(&changed);
    }

    pub fn send_equipment_changes(&self, equipment: &[(EquipmentSlot, ItemStack)]) {
        self.send_equipment_changes_with(equipment, false);
    }

    /// [`Self::send_equipment_changes`]; `hand_swap` is vanilla `LivingEntity.handleHandSwap`:
    /// hands that only traded places reach Java trackers as entity event 55 instead of an
    /// equipment packet.
    pub fn send_equipment_changes_with(
        &self,
        equipment: &[(EquipmentSlot, ItemStack)],
        hand_swap: bool,
    ) {
        if equipment.is_empty() {
            return;
        }
        // Paper `EntityEquipmentChangedEvent`
        self.entity
            .world
            .load()
            .entity_event(self.entity.entity_id, |entity| {
                crate::plugin::api::events::entity::entity_equipment_changed::EntityEquipmentChangedEvent {
                    entity,
                    slots: equipment
                        .iter()
                        .map(|(slot, _)| {
                            crate::entity::player::Player::equipment_slot_name(slot).to_string()
                        })
                        .collect(),
                    new_items: equipment.iter().map(|(_, stack)| stack.clone()).collect(),
                }
            });
        self.apply_and_send_equipment_attribute_modifiers(equipment);

        // Vanilla `collectEquipmentChanges`: the old item's location-based effects stop and the
        // new item's run.
        let world = self.entity.world.load_full();
        let caller = world
            .get_player_by_id(self.entity.entity_id)
            .map(|player| player as Arc<dyn EntityBase>)
            .or_else(|| world.get_entity_by_id(self.entity.entity_id));
        for (slot, stack) in equipment {
            crate::enchantment::EnchantmentHelper::stop_location_based_effects_in_slot(self, slot);
            if let Some(caller) = &caller
                && !stack.is_empty()
            {
                crate::enchantment::EnchantmentHelper::run_location_changed_effects_in_slot(
                    caller.as_ref(),
                    self,
                    stack,
                    slot,
                );
            }
        }

        let equipment_java: Vec<(i8, ItemStackSerializer)> = equipment
            .iter()
            .map(|(slot, stack)| {
                (
                    slot.discriminant(),
                    ItemStackSerializer::from(stack.clone()),
                )
            })
            .collect();
        let world = self.entity.world.load();
        if hand_swap {
            world.send_to_tracking_players(
                &self.entity,
                &pumpkin_protocol::java::client::play::CEntityStatus::new(
                    self.entity_id(),
                    pumpkin_data::entity::EntityStatus::SwapHands as i8,
                ),
            );
        } else {
            let je_packet = CSetEquipment::new(self.entity_id().into(), equipment_java);
            world.send_to_tracking_players(&self.entity, &je_packet);
        }

        let mut armor_changed = false;
        for (slot, stack) in equipment {
            if *slot == EquipmentSlot::MAIN_HAND || *slot == EquipmentSlot::OFF_HAND {
                let window_id = if *slot == EquipmentSlot::OFF_HAND {
                    pumpkin_protocol::bedrock::server::inventory_transaction::WINDOW_ID_OFF_HAND
                        as u8
                } else {
                    0
                };

                let be_packet = pumpkin_protocol::bedrock::client::CMobEquipment {
                    target_runtime_id: (self.entity_id() as u64).into(),
                    item: pumpkin_protocol::bedrock::network_item::NetworkItemStackDescriptor::from(
                        stack,
                    ),
                    slot: 0,
                    selected_slot: 0,
                    container_id: window_id,
                };
                world.send_to_tracking_players_bedrock(&self.entity, &be_packet);
            } else if slot.is_armor_slot() || matches!(slot, EquipmentSlot::Body(_)) {
                armor_changed = true;
            }
        }

        if armor_changed {
            let armor_packet = self.bedrock_armor_packet(equipment);
            world.send_to_tracking_players_bedrock(&self.entity, &armor_packet);
        }
    }

    #[must_use]
    pub fn bedrock_armor_packet(
        &self,
        overrides: &[(EquipmentSlot, ItemStack)],
    ) -> pumpkin_protocol::bedrock::client::CMobArmorEquipment {
        use pumpkin_protocol::bedrock::network_item::NetworkItemStackDescriptor;

        let equipment_guard = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let slot_desc = |target: &EquipmentSlot| -> NetworkItemStackDescriptor {
            if let Some((_, stack)) = overrides.iter().rfind(|(slot, _)| slot == target) {
                NetworkItemStackDescriptor::from(stack)
            } else {
                let stack = equipment_guard.get(target);
                NetworkItemStackDescriptor::from(&stack)
            }
        };

        let packet = pumpkin_protocol::bedrock::client::CMobArmorEquipment {
            target_runtime_id: (self.entity_id() as u64).into(),
            head: slot_desc(&EquipmentSlot::HEAD),
            chest: slot_desc(&EquipmentSlot::CHEST),
            legs: slot_desc(&EquipmentSlot::LEGS),
            feet: slot_desc(&EquipmentSlot::FEET),
            body: slot_desc(&EquipmentSlot::BODY),
        };
        drop(equipment_guard);
        packet
    }

    /// Applies item `attribute_modifiers` for the given slots and notifies clients.
    ///
    /// The local HUD armor bar is driven by `minecraft:armor` / `minecraft:armor_toughness`
    /// on `UPDATE_ATTRIBUTES`, not by `SET_EQUIPMENT`.
    pub fn apply_and_send_equipment_attribute_modifiers(
        &self,
        equipment: &[(EquipmentSlot, ItemStack)],
    ) {
        let mut touched = Vec::new();
        for (slot, stack) in equipment {
            self.apply_equipment_slot_attribute_modifiers(slot, stack, &mut touched);
        }
        if !touched.is_empty() {
            crate::entity::attributes::send_attribute_updates_for_living(self, touched);
        }
    }

    /// Re-applies modifiers from every currently equipped stack without notifying clients.
    pub fn apply_current_equipment_attribute_modifiers(&self) {
        let equipment = self.snapshot_equipped_stacks();
        let mut touched = Vec::new();
        for (slot, stack) in &equipment {
            self.apply_equipment_slot_attribute_modifiers(slot, stack, &mut touched);
        }
    }

    /// Re-applies modifiers from every currently equipped stack and sends updates.
    pub fn send_current_equipment_attribute_modifiers(&self) {
        self.apply_and_send_equipment_attribute_modifiers(&self.snapshot_equipped_stacks());
    }

    pub(crate) fn snapshot_equipped_stacks(&self) -> Vec<(EquipmentSlot, ItemStack)> {
        let guard = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .equipment
            .iter()
            .map(|(slot, stack)| (slot.clone(), stack.clone()))
            .collect()
    }

    fn apply_equipment_slot_attribute_modifiers(
        &self,
        slot: &EquipmentSlot,
        stack: &ItemStack,
        touched: &mut Vec<Attributes>,
    ) {
        let previous = {
            let mut map = self
                .equipment_attribute_modifier_ids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.remove(slot).unwrap_or_default()
        };
        for (attr_id, modifier_id) in previous {
            if let Some(attr) = attributes_by_id(attr_id) {
                self.update_attribute(attr, |inst| inst.remove_modifier(&modifier_id));
                push_unique_attribute(touched, attr);
            }
        }

        if stack.is_empty() {
            return;
        }

        let mut applied = Vec::new();
        // Vanilla `ItemStack.forEachModifier`: the item's own modifiers, then
        // `EnchantmentHelper.forEachModifier` for enchantments active in this slot.
        if let Some(enchantments) = stack.get_data_component::<EnchantmentsImpl>() {
            let slot_name = equipment_slot_name(slot);
            for (enchantment, level) in enchantments.enchantment.iter() {
                if !enchantment
                    .slots
                    .iter()
                    .any(|s| attribute_modifier_slot_matches(s, slot))
                {
                    continue;
                }
                for effect in enchantment.effects.attributes {
                    let id = format!("{}/{slot_name}", effect.id);
                    let amount = f64::from(effect.amount.calculate(*level));
                    let operation = match effect.operation {
                        Operation::AddValue => ModifierOperation::Add,
                        Operation::AddMultipliedBase => ModifierOperation::MultiplyBase,
                        Operation::AddMultipliedTotal => ModifierOperation::MultiplyTotal,
                    };
                    self.update_attribute(effect.attribute, |inst| {
                        inst.add_or_replace_modifier(Modifier {
                            id: id.clone(),
                            amount,
                            operation,
                        });
                    });
                    applied.push((effect.attribute.id, id));
                    push_unique_attribute(touched, effect.attribute);
                }
            }
        }

        let Some(modifiers) = stack.get_data_component::<AttributeModifiersImpl>() else {
            if !applied.is_empty() {
                self.equipment_attribute_modifier_ids
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(slot.clone(), applied);
            }
            return;
        };
        for item_mod in modifiers.attribute_modifiers.iter() {
            if !attribute_modifier_slot_matches(&item_mod.slot, slot) {
                continue;
            }
            let operation = match item_mod.operation {
                Operation::AddValue => ModifierOperation::Add,
                Operation::AddMultipliedBase => ModifierOperation::MultiplyBase,
                Operation::AddMultipliedTotal => ModifierOperation::MultiplyTotal,
            };
            self.update_attribute(item_mod.r#type, |inst| {
                inst.add_or_replace_modifier(Modifier {
                    id: item_mod.id.to_string(),
                    amount: item_mod.amount,
                    operation,
                });
            });
            applied.push((item_mod.r#type.id, item_mod.id.to_string()));
            push_unique_attribute(touched, item_mod.r#type);
        }

        if !applied.is_empty() {
            let mut map = self
                .equipment_attribute_modifier_ids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.insert(slot.clone(), applied);
        }
    }

    /// Vanilla `Mob.pickUpItem` steps shared by every mob: pickup event, `onItemPickup`, `take`,
    /// then shrinking or discarding the item entity.
    ///
    /// `take` moves items out of the ground stack under its lock, so a parallel pickup can't take
    /// the same items, and returns what the mob keeps. `planned` is the count the event reports.
    /// `None` when cancelled, already gone, or nothing moved.
    pub fn pick_up_from<R>(
        &self,
        item: &crate::entity::item::ItemEntity,
        planned: u8,
        take: impl FnOnce(&mut ItemStack) -> R,
    ) -> Option<R> {
        if planned == 0 {
            return None;
        }
        let approved = item
            .get_item_stack()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if self.entity.world.load().cancelled_by_plugin(|| {
            crate::plugin::api::events::entity::entity_pickup_item::EntityPickupItemEvent::new(
                self.entity.entity_id,
                approved.item.registry_key.to_string(),
                planned,
            )
        }) {
            return None;
        }
        // A handler may have killed the collector or swapped the item the caller checked.
        if self.entity.is_removed() || self.is_dead_or_dying() {
            return None;
        }

        let (before, kept, taken, emptied) = {
            let mut ground = item
                .get_item_stack()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if ground.is_empty()
                || item.get_entity().is_removed()
                || !ground.are_items_and_components_equal(&approved)
            {
                return None;
            }
            let before = ground.clone();
            let kept = take(&mut ground);
            let left = if ground.is_empty() {
                0
            } else {
                ground.item_count
            };
            let taken = before.item_count.saturating_sub(left);
            (before, kept, taken, ground.is_empty())
        };
        if taken == 0 {
            return None;
        }

        self.on_item_pickup(item, &before);
        self.send_pickup_animation(item.get_entity(), u32::from(taken));
        if emptied {
            item.get_entity().remove();
        } else {
            item.on_count_changed();
        }
        Some(kept)
    }

    /// Vanilla `LivingEntity.onItemPickup`, with the ground stack as it was before the pickup.
    pub(crate) fn on_item_pickup(&self, item: &crate::entity::item::ItemEntity, stack: &ItemStack) {
        let Some(owner) = item.get_owner_entity() else {
            return;
        };
        let Some(player) = owner.get_player() else {
            return;
        };
        let Some(entity) = crate::entity::player::advancement::trigger::EntityRef::of(&self.entity)
        else {
            return;
        };
        player.trigger_advancement(
            crate::entity::player::advancement::trigger::AdvancementTrigger::ThrownItemPickedUpByEntity {
                entity,
                item: crate::entity::player::advancement::trigger::TriggerStack(stack.clone()),
            },
        );
    }

    /// `EntityPickupItemEvent` for a non-item entity (XP orb, arrow, trident): call it before
    /// taking anything and stop on `false`, then [`Self::send_pickup_animation`].
    pub fn pickup_allowed(&self, item: &Entity, stack_amount: u32) -> bool {
        !self.entity.world.load().cancelled_by_plugin(|| {
            crate::plugin::api::events::entity::entity_pickup_item::EntityPickupItemEvent::new(
                self.entity.entity_id,
                item.entity_type.id.to_string(),
                stack_amount as u8,
            )
        })
    }

    /// Picks up a non-item entity such as an XP orb or arrow.
    pub fn pickup(&self, item: &Entity, stack_amount: u32) -> bool {
        if self.entity.world.load().cancelled_by_plugin(|| {
            crate::plugin::api::events::entity::entity_pickup_item::EntityPickupItemEvent::new(
                self.entity.entity_id,
                item.entity_type.id.to_string(),
                stack_amount as u8,
            )
        }) {
            return false;
        }

        self.send_pickup_animation(item, stack_amount);
        true
    }

    /// The take-item packets after a pickup
    pub fn send_pickup_animation(&self, item: &Entity, stack_amount: u32) {
        let chunk_pos = self.entity.chunk_pos.load();
        self.entity.world.load().broadcast_to_chunk_editioned(
            chunk_pos,
            &CTakeItemEntity::new(
                item.entity_id.into(),
                self.entity.entity_id.into(),
                VarInt(stack_amount as i32),
            ),
            &CTakeItemActor {
                item_runtime_id: VarULong(item.entity_id as u64),
                actor_runtime_id: VarULong(self.entity.entity_id as u64),
            },
        );
    }

    /// Sends the Hand animation to all others, used when Eating for example
    /// Vanilla `ItemStack.causeUseVibration`: emits the game event only when `use_effects.interact_vibrations` is true.
    pub fn cause_use_vibration(
        &self,
        stack: &ItemStack,
        event: pumpkin_data::game_event::GameEvent,
    ) {
        if stack
            .get_data_component::<pumpkin_data::data_component_impl::UseEffectsImpl>()
            .is_none_or(|u| u.interact_vibrations)
        {
            self.entity
                .world
                .load()
                .emit_entity_game_event(&self.entity, event);
        }
    }

    pub fn set_active_hand(&self, hand: Hand, stack: ItemStack, duration: i32) {
        let is_blocking = stack.get_data_component::<BlocksAttacksImpl>().is_some();
        self.cause_use_vibration(
            &stack,
            pumpkin_data::game_event::GameEvent::ItemInteractStart,
        );
        self.item_use_time.store(duration, Ordering::Relaxed);
        *self
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(stack);
        *self
            .active_hand
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(hand);
        self.recent_kinetic_enemies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.set_living_flag(Self::USING_ITEM_FLAG, true);
        self.set_living_flag(Self::OFF_HAND_ACTIVE_FLAG, hand == Hand::Left);
        if is_blocking {
            self.set_bedrock_blocking(true);
        }
    }

    fn set_living_flag(&self, flag: u8, value: bool) {
        let index = flag;
        let mut b = self.livings_flags.load(Ordering::Relaxed);
        if value {
            b |= index;
        } else {
            b &= !index;
        }
        self.livings_flags.store(b, Ordering::Relaxed);

        let bedrock_flag = if flag == Self::USING_ITEM_FLAG {
            Some(pumpkin_protocol::bedrock::client::set_actor_data::entity_data_flag::USING_ITEM)
        } else if flag == Self::USING_RIPTIDE_FLAG {
            Some(
                pumpkin_protocol::bedrock::client::set_actor_data::entity_data_flag::DAMAGE_NEARBY_MOBS,
            )
        } else {
            None
        };
        let bedrock_meta = bedrock_flag.map(|index| {
            let mask = 1i64 << index;
            if value {
                self.entity.bedrock_flags.fetch_or(mask, Ordering::Relaxed);
            } else {
                self.entity
                    .bedrock_flags
                    .fetch_and(!mask, Ordering::Relaxed);
            }

            let mut meta =
                pumpkin_protocol::bedrock::client::set_actor_data::SyncedActorDataList::new();
            meta.set(
                pumpkin_protocol::bedrock::client::set_actor_data::entity_data_key::FLAGS,
                pumpkin_protocol::bedrock::client::set_actor_data::MetadataValue::Int64(
                    self.entity.bedrock_flags.load(Ordering::Relaxed),
                ),
            );
            meta
        });

        self.entity
            .set_synced_data(tracked_data::living_entity::DATA_LIVING_ENTITY_FLAGS, b);
        if let Some(bedrock_meta) = &bedrock_meta {
            self.entity.send_bedrock_actor_data(bedrock_meta);
        }
    }

    pub fn set_bedrock_blocking(&self, blocking: bool) {
        let flag = pumpkin_protocol::bedrock::client::set_actor_data::entity_data_flag::BLOCKING;
        let index = (flag - 64) as u8;
        let mask = 1i64 << index;
        if blocking {
            self.entity
                .bedrock_flags_two
                .fetch_or(mask, Ordering::Relaxed);
        } else {
            self.entity
                .bedrock_flags_two
                .fetch_and(!mask, Ordering::Relaxed);
        }

        let mut meta =
            pumpkin_protocol::bedrock::client::set_actor_data::SyncedActorDataList::new();
        meta.set(
            pumpkin_protocol::bedrock::client::set_actor_data::entity_data_key::FLAGS_TWO,
            pumpkin_protocol::bedrock::client::set_actor_data::MetadataValue::Int64(
                self.entity.bedrock_flags_two.load(Ordering::Relaxed),
            ),
        );
        self.entity.send_bedrock_actor_data(&meta);
    }

    pub fn clear_active_hand(&self) {
        let prev = self
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(ref stack) = prev {
            self.cause_use_vibration(
                stack,
                pumpkin_data::game_event::GameEvent::ItemInteractFinish,
            );
        }
        *self
            .active_hand
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        self.recent_kinetic_enemies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.item_use_time.store(0, Ordering::Relaxed);

        self.set_living_flag(Self::USING_ITEM_FLAG, false);
        self.set_bedrock_blocking(false);
    }

    pub fn was_recently_stabbed(&self, target_id: i32, now: i32, allowed_ticks: i32) -> bool {
        self.recent_kinetic_enemies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&target_id)
            .is_some_and(|stabbed_at| now - stabbed_at < allowed_ticks)
    }

    pub fn remember_stabbed_entity(&self, target_id: i32, now: i32) {
        self.recent_kinetic_enemies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(target_id, now);
    }

    pub fn is_blocking(&self) -> bool {
        self.item_blocking_with().is_some()
    }

    /// Vanilla `getItemBlockingWith`: the used item once its block delay has passed.
    pub fn item_blocking_with(&self) -> Option<ItemStack> {
        let item_in_use = self
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let item = item_in_use.as_ref()?;
        let blocks_attacks = item.get_data_component::<BlocksAttacksImpl>()?;
        // Bedrock clients block as soon as they raise the shield
        let required_time = if let Some(dyn_self) = self
            .entity
            .world
            .load()
            .get_entity_by_id(self.entity.entity_id)
            && let Some(player) = dyn_self
                .cast_any()
                .downcast_ref::<crate::entity::player::Player>()
            && matches!(
                player.client.as_ref(),
                crate::net::ClientPlatform::Bedrock(_)
            ) {
            0
        } else {
            blocks_attacks.block_delay_ticks()
        };
        let use_time = self.item_use_time.load(Ordering::Relaxed);
        (item.get_max_use_time() - use_time >= required_time).then(|| item.clone())
    }

    /// Vanilla `healNaturally`: only when alive and hurt.
    pub fn heal_naturally(&self, amount: f32) {
        if amount > 0.0 && self.health.load() < self.get_max_health() {
            self.heal(amount);
        }
    }

    /// Like vanilla, the dead are not healed and a negative amount takes health.
    ///
    /// A negative amount can only come from a splash or lingering instant health
    /// potion with a custom amplifier of 29 mod 32 (`4 << 29` overflows). In vanilla:
    /// 1. Health is clamped to 0, `die` is never called.
    /// 2. Mobs then play the death animation and vanish after 20 ticks, without drops.
    /// 3. A player at 0 health gets the death screen and respawns, without drops.
    ///
    /// Kept for parity, the tick and respawn paths already treat 0 health like vanilla.
    pub fn heal(&self, additional_health: f32) {
        if self.health.load() <= 0.0 || additional_health == 0.0 {
            return;
        }
        let mut event =
            crate::plugin::api::events::entity::entity_regain_health::EntityRegainHealthEvent::new(
                self.entity.entity_id,
                additional_health,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }
        // A handler may have changed health, or killed the entity.
        let health = self.health.load();
        if health > 0.0 {
            self.set_health(health + additional_health);
        }
    }

    pub fn set_health(&self, health: f32) {
        // Clamp to [0, max_health]
        let max_health = self.get_max_health();
        let clamped = health.max(0.0).min(max_health);
        self.health.store(clamped);
        // tell everyone entities health changed
        self.entity
            .set_synced_data(tracked_data::living_entity::DATA_HEALTH_ID, clamped);
    }

    /// Returns the current maximum health for this entity
    pub fn get_max_health(&self) -> f32 {
        self.get_attribute_value(&Attributes::MAX_HEALTH) as f32
    }

    /// Sets the maximum health for this entity
    pub fn set_max_health(&self, max_health: f32) {
        // Update base attribute
        self.set_attribute_base(&Attributes::MAX_HEALTH, max_health as f64);

        // Broadcast the attribute change
        crate::entity::attributes::send_attribute_updates_for_living(
            self,
            vec![Attributes::MAX_HEALTH],
        );

        // Clamp current health to new max if needed and send metadata update
        let current_health = self.health.load();
        if current_health > max_health {
            self.set_health(max_health);
        }
    }

    /// Returns the current absorption amount for this entity (yellow hearts)
    pub fn get_absorption(&self) -> f32 {
        self.absorption.load()
    }

    /// Sets the current absorption amount for this entity (yellow hearts)
    pub fn set_absorption(&self, new_abs: f32) {
        // Must be at least 0
        let new_abs = new_abs.max(0.0);

        // Set local state
        self.absorption.store(new_abs);

        // Broadcast attribute update for max_absorption so clients receive
        // the updated absorption value via the attribute packet.
        crate::entity::attributes::send_attribute_updates_for_living(
            self,
            vec![Attributes::MAX_ABSORPTION],
        );

        // Send absorption metadata for players (visual yellow hearts)
        if self.entity.entity_type == &EntityType::PLAYER {
            self.entity
                .set_synced_data(tracked_data::player::DATA_PLAYER_ABSORPTION_ID, new_abs);
        }
    }

    /// Changes an attribute instance. Like `AttributeMap.getInstance`, attributes the entity type
    /// doesn't have are left out.
    pub fn update_attribute<F: FnOnce(&mut AttributeInstance)>(
        &self,
        attribute: &Attributes,
        f: F,
    ) {
        let mut map = self
            .attributes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(inst) = map.get_mut(&attribute.id) {
            f(inst);
            inst.mark_dirty();
        }
    }

    /// Queues every existing attribute for the next `refresh_dirty_attributes`, for a client that
    /// starts over from defaults (join, respawn).
    pub fn mark_all_attributes_updated(&self) {
        for instance in self
            .attributes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
        {
            instance.mark_dirty();
        }
    }

    /// Vanilla `refreshDirtyAttributes`: reports every attribute modified since the last refresh.
    fn refresh_dirty_attributes(&self, caller: &dyn EntityBase) {
        let updated: Vec<u8> = self
            .attributes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter_mut()
            .filter_map(|(id, instance)| std::mem::take(instance.updated.get_mut()).then_some(*id))
            .collect();
        // Vanilla ServerEntity.sendChanges: syncable attributes changed since the last tick go
        // to the entity's own client and its trackers.
        let syncable: Vec<Attributes> = updated
            .iter()
            .filter_map(|id| attributes_by_id(*id))
            .filter(|attribute| attribute.client_syncable)
            .cloned()
            .collect();
        if !syncable.is_empty() {
            crate::entity::attributes::send_attribute_updates_for_living(self, syncable);
        }
        // Vanilla `LivingEntity.onAttributeUpdated`: a transmit range above zero tracks the
        // waypoint (players are picked up by the waypoint pass itself).
        if caller.get_player().is_none()
            && updated.contains(&Attributes::WAYPOINT_TRANSMIT_RANGE.id)
            && crate::world::waypoints::is_transmitting(caller)
        {
            let world = self.entity.world.load_full();
            if let Some(entity) = world.get_entity_by_id(self.entity.entity_id) {
                world
                    .waypoints
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .track(entity);
            }
        }
        if let Some(mob) = caller.get_mob() {
            for attribute in updated {
                mob.get_mob_entity().on_attribute_updated(attribute);
            }
        }
    }

    #[must_use]
    pub fn get_arrow_count(&self) -> i32 {
        self.arrow_count.load(Relaxed)
    }

    pub fn set_arrow_count(&self, count: i32) {
        let old = self.get_arrow_count();
        let mut count = count;
        if old != count {
            // Bukkit `ArrowBodyCountChangeEvent`.
            let mut event = crate::plugin::api::events::entity::arrow_body_count_change::ArrowBodyCountChangeEvent {
                entity_id: self.entity.entity_id,
                old_amount: old.max(0) as u32,
                new_amount: count.max(0) as u32,
                cancelled: false,
            };
            if self.entity.world.load().fire_plugin_event(&mut event) {
                return;
            }
            count = event.new_amount as i32;
        }
        self.arrow_count.store(count, Relaxed);
        self.entity.set_synced_data(
            tracked_data::living_entity::DATA_ARROW_COUNT_ID,
            VarInt(count),
        );
    }

    /// Sets the stuck arrow count without `ArrowBodyCountChangeEvent` (Paper
    /// `setArrowsInBody(count, false)`).
    pub fn set_arrow_count_silent(&self, count: i32) {
        self.arrow_count.store(count, Relaxed);
        self.entity.set_synced_data(
            tracked_data::living_entity::DATA_ARROW_COUNT_ID,
            VarInt(count),
        );
    }

    pub fn get_stinger_count(&self) -> i32 {
        self.stinger_count.load(Relaxed)
    }

    pub fn set_stinger_count(&self, count: i32) {
        self.stinger_count.store(count, Relaxed);
        self.entity.set_synced_data(
            tracked_data::living_entity::DATA_STINGER_COUNT_ID,
            VarInt(count),
        );
    }

    /// Bukkit `getArrowCooldown`: ticks until the next stuck arrow falls out.
    pub fn arrow_cooldown(&self) -> i32 {
        self.remove_arrow_time.load(Relaxed)
    }

    pub fn set_arrow_cooldown(&self, ticks: i32) {
        self.remove_arrow_time.store(ticks, Relaxed);
    }

    /// Paper `getBeeStingerCooldown`: ticks until the next stuck stinger falls out.
    pub fn stinger_cooldown(&self) -> i32 {
        self.remove_stinger_time.load(Relaxed)
    }

    pub fn set_stinger_cooldown(&self, ticks: i32) {
        self.remove_stinger_time.store(ticks, Relaxed);
    }

    /// Stuck arrows and stingers fall out one at a time, faster the more there are.
    fn tick_stuck_count(count: i32, removal_time: &AtomicI32) -> bool {
        if count <= 0 {
            return false;
        }
        if removal_time.load(Relaxed) <= 0 {
            removal_time.store(20 * (30 - count), Relaxed);
        }
        removal_time.fetch_sub(1, Relaxed) - 1 <= 0
    }

    /// Returns the computed value for `attribute` using the local instance, falling back
    /// to `attribute.default_value` if no local instance exists.
    pub fn get_attribute_value(&self, attribute: &Attributes) -> f64 {
        let map = self
            .attributes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(&attribute.id)
            .map_or(attribute.default_value, |instance| {
                instance.sanitized_value(attribute)
            })
    }

    /// Returns the base attribute value for `attribute` for this entity's type.
    pub fn get_attribute_base(&self, attribute: &Attributes) -> f64 {
        // Check the local base value first (could be modified)
        let map = self
            .attributes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(instance) = map.get(&attribute.id) {
            return instance.base_value;
        }

        // Fall back to registry base value if no local instance exists
        self.entity
            .entity_type
            .attributes
            .iter()
            .find(|a| a.0.id == attribute.id)
            .map_or(attribute.default_value, |a| a.1)
    }

    /// Undead: healing hurts them, harming heals them.
    #[must_use]
    pub fn is_inverted_heal_and_harm(&self) -> bool {
        self.entity
            .entity_type
            .has_tag(&tag::EntityType::MINECRAFT_INVERTED_HEALING_AND_HARM)
    }

    /// Vanilla `HealOrHarmMobEffect`. False for other effects.
    /// `scale` from splash distance or 1 when drunk, `None` for an added effect,
    /// whose heal never goes negative. With a `source`, harm is indirect magic
    /// credited to it and its owner.
    pub fn apply_instant_effect(
        &self,
        effect_type: &StatusEffect,
        amplifier: u8,
        scale: Option<f64>,
        source: Option<EffectSource<'_>>,
    ) -> bool {
        let is_harm = if effect_type == &StatusEffect::INSTANT_DAMAGE {
            true
        } else if effect_type == &StatusEffect::INSTANT_HEALTH {
            false
        } else {
            return false;
        };
        // Java's int shift: wraps the count, so high amplifiers stay in range.
        let scaled = |base: i32| {
            let shifted = base.wrapping_shl(u32::from(amplifier));
            scale.map_or(shifted, |scale| (scale * f64::from(shifted) + 0.5) as i32) as f32
        };
        if is_harm == self.is_inverted_heal_and_harm() {
            let amount = scaled(4);
            self.heal(if scale.is_none() {
                amount.max(0.0)
            } else {
                amount
            });
        } else if let Some(dyn_self) = self
            .entity
            .world
            .load()
            .get_entity_by_id(self.entity.entity_id)
        {
            let (damage_type, direct, owner) = source
                .map_or((DamageType::MAGIC, None, None), |s| {
                    (DamageType::INDIRECT_MAGIC, Some(s.direct), s.owner)
                });
            dyn_self.damage_with_context(&*dyn_self, scaled(6), damage_type, None, direct, owner);
        }
        true
    }

    /// Sets the base value of an attribute the entity type has.
    pub fn set_attribute_base(&self, attribute: &Attributes, new_base: f64) {
        self.update_attribute(attribute, |inst| inst.base_value = new_base);
    }

    /// Vanilla `MobEffect.applyInstantaneousEffect`: healing and harming scale with `scale`; the
    /// others (saturation) just tick once.
    pub fn apply_instantaneous_effect(
        &self,
        effect_type: &'static StatusEffect,
        amplifier: u8,
        scale: f64,
        source: EffectSource<'_>,
    ) {
        if !self.apply_instant_effect(effect_type, amplifier, Some(scale), Some(source))
            && let Some(effect) = crate::entity::effect::get_mob_effect(effect_type)
        {
            effect.apply_effect_tick(self, amplifier);
        }
    }

    pub fn reset_effects_and_attributes(&self) {
        // Clear active effects and reset modified attributes
        let effects_to_remove: Vec<_> = {
            let lock = self
                .active_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            lock.keys().copied().collect()
        };

        for effect_type in effects_to_remove {
            self.remove_effect(effect_type);
        }
    }

    pub const fn entity_id(&self) -> i32 {
        self.entity.entity_id
    }

    /// Vanilla 26.4 `LivingEntity.canBeAffected` (final; immunities are entity type tags).
    pub(crate) fn can_be_affected(&self, effect: &Effect) -> bool {
        let entity_type = self.entity.entity_type;
        // Vanilla `EnderDragon.addEffect` refuses everything.
        if entity_type == &EntityType::ENDER_DRAGON {
            return false;
        }
        let immunities = [
            (
                &StatusEffect::INFESTED,
                &tag::EntityType::MINECRAFT_IMMUNE_TO_INFESTED,
            ),
            (
                &StatusEffect::FREEZING,
                &tag::EntityType::MINECRAFT_IMMUNE_TO_FREEZING,
            ),
            (
                &StatusEffect::OOZING,
                &tag::EntityType::MINECRAFT_IMMUNE_TO_OOZING,
            ),
            (
                &StatusEffect::REGENERATION,
                &tag::EntityType::MINECRAFT_IMMUNE_TO_REGENERATION,
            ),
            (
                &StatusEffect::POISON,
                &tag::EntityType::MINECRAFT_IMMUNE_TO_POISON,
            ),
            (
                &StatusEffect::WITHER,
                &tag::EntityType::MINECRAFT_IMMUNE_TO_WITHER,
            ),
            (
                &StatusEffect::WEAKNESS,
                &tag::EntityType::MINECRAFT_IMMUNE_TO_WEAKNESS,
            ),
        ];
        !immunities
            .iter()
            .any(|(kind, tag)| effect.effect_type == *kind && entity_type.has_tag(tag))
    }

    /// Vanilla `LivingEntity.addEffect`: returns whether the running instance changed (what
    /// `/effect give` counts as a success).
    pub fn add_effect(&self, effect: Effect) -> bool {
        self.add_effect_with_source(effect, None)
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn add_effect_with_source(&self, effect: Effect, source: Option<&dyn EntityBase>) -> bool {
        if !self.can_be_affected(&effect) {
            return false;
        }

        let mut effect_event =
            crate::plugin::api::events::entity::entity_potion_effect::EntityPotionEffectEvent::new(
                self.entity.entity_id,
                effect.effect_type.translation_key.to_string(),
                effect.duration,
                effect.amplifier,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut effect_event);
        }
        if effect_event.cancelled {
            return false;
        }

        // Vanilla `addEffect`: a new effect is stored as given; an existing one is merged with
        // `MobEffectInstance.update`, which may file either instance in the hidden chain.
        let (changed, is_new, current) = {
            let mut active_effects = self
                .active_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut hidden_effects = self
                .hidden_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(existing) = active_effects.get_mut(effect.effect_type) {
                let mut chain = Vec::with_capacity(2);
                chain.push(existing.clone());
                chain.extend(
                    hidden_effects
                        .remove(effect.effect_type)
                        .unwrap_or_default(),
                );
                let changed = update_effect_chain(&mut chain, 0, &effect);
                let head = chain.remove(0);
                *existing = head.clone();
                if !chain.is_empty() {
                    hidden_effects.insert(effect.effect_type, chain);
                }
                (changed, false, head)
            } else {
                hidden_effects.remove(effect.effect_type);
                active_effects.insert(effect.effect_type, effect.clone());
                (true, true, effect.clone())
            }
        };

        if changed {
            self.on_effect_changed(&current, is_new, source);
        }
        // `MobEffectInstance.onEffectStarted` runs for every call, changed or not.
        self.on_effect_started(&effect);
        self.sync_effect_particles();
        changed
    }

    /// Vanilla `onEffectAdded` / `onEffectUpdated(effect, true, source)`: (re)apply the
    /// attribute modifiers for the running amplifier and send the instance to clients.
    fn on_effect_changed(&self, effect: &Effect, is_new: bool, source: Option<&dyn EntityBase>) {
        // Effects that modify attributes (ex. speed) should also update the
        // entity's attribute instances (server-side) and then notify clients.
        if !effect.effect_type.attribute_modifiers.is_empty() {
            // Apply each attribute modifier into the local AttributeInstance
            for m in effect.effect_type.attribute_modifiers {
                let id = m.id.to_string();
                let op = match m.operation {
                    Operation::AddValue => ModifierOperation::Add,
                    Operation::AddMultipliedBase => ModifierOperation::MultiplyBase,
                    Operation::AddMultipliedTotal => ModifierOperation::MultiplyTotal,
                };
                let scaled_amount = m.base_value * (f64::from(effect.amplifier) + 1.);
                let mod_inst = Modifier {
                    id,
                    amount: scaled_amount,
                    operation: op,
                };

                self.update_attribute(m.attribute, |inst| {
                    inst.add_or_replace_permanent_modifier(mod_inst.clone());
                });
            }

            // Recompute packet modifiers from active effects for each affected attribute
            let mut touched_attrs: Vec<pumpkin_data::attributes::Attributes> = Vec::new();
            for m in effect.effect_type.attribute_modifiers {
                if !touched_attrs.iter().any(|a| a.id == m.attribute.id) {
                    touched_attrs.push(m.attribute.clone());
                }
            }

            if !touched_attrs.is_empty() {
                crate::entity::attributes::send_attribute_updates_for_living(self, touched_attrs);
            }
        }

        self.send_effect_update(effect);
        if is_new
            && !self.entity.is_silent()
            && let Some(sound) = effect.effect_type.apply_sound
        {
            let category = self.entity.entity_type.sound_source;
            self.entity.world.load().play_sound_fine(
                sound,
                category,
                &self.entity.pos.load(),
                1.0,
                1.0,
            );
        }
        if is_new && effect.effect_type == &StatusEffect::LEVITATION {
            // `ServerPlayer.onEffectAdded`: where and when the levitation started.
            if let Some(player) = self
                .entity
                .world
                .load()
                .get_player_by_id(self.entity.entity_id)
            {
                player.start_levitation_tracking();
            }
        }
        self.trigger_effects_changed(source);
    }

    /// Vanilla `MobEffect.onEffectStarted` side effects.
    fn on_effect_started(&self, effect: &Effect) {
        // Apply absorption effect (+4 absorption per level)
        if effect.effect_type == &StatusEffect::ABSORPTION {
            // Vanilla `AbsorptionMobEffect.onEffectStarted`: at least 4 per level, never added
            // on top of what is left.
            let amount = 4.0 * (effect.amplifier as f32 + 1.0);
            let max_abs = self.get_attribute_value(&Attributes::MAX_ABSORPTION) as f32;
            let new_abs = self.absorption.load().max(amount).min(max_abs);
            self.set_absorption(new_abs);
        }

        // Apply invisible effect
        if effect.effect_type == &StatusEffect::INVISIBILITY {
            self.entity.set_invisible(true);
        }

        // Apply glowing effect
        if effect.effect_type == &StatusEffect::GLOWING {
            self.entity.set_glowing_from_effect(true);
        }
    }

    /// Sends the running instance of an effect to the players around.
    fn send_effect_update(&self, effect: &Effect) {
        // Broadcast effect to nearby players
        let mut flag: i8 = 0;
        if effect.ambient {
            flag |= 1;
        }
        if effect.show_particles {
            flag |= 2;
        }
        if effect.show_icon {
            flag |= 4;
        }
        if effect.blend
            || effect.effect_type.fade_in_ticks != 0
            || effect.effect_type.fade_out_ticks != 0
            || effect.effect_type.fade_out_threshold_ticks != 0
        {
            flag |= 8;
        }

        let je_packet = CUpdateMobEffect::new(
            self.entity.entity_id.into(),
            VarInt(i32::from(effect.effect_type.id)),
            effect.amplifier.into(),
            effect.duration.into(),
            flag,
        );

        let be_packet = pumpkin_protocol::bedrock::client::CMobEffect {
            target_runtime_id: VarULong(self.entity.entity_id as u64),
            event_id: pumpkin_protocol::bedrock::client::CMobEffect::EVENT_ADD,
            effect_id: VarInt(effect.effect_type.to_bedrock_id()),
            effect_amplifier: VarInt(i32::from(effect.amplifier)),
            show_particles: effect.show_particles,
            effect_duration_ticks: VarInt(effect.duration),
            tick: VarULong(0),
            ambient: effect.ambient,
        };

        let chunk_pos = self.entity.chunk_pos.load();
        let world = self.entity.world.load();
        world.broadcast_to_chunk_editioned(chunk_pos, &je_packet, &be_packet);
    }

    fn trigger_effects_changed(&self, source: Option<&dyn EntityBase>) {
        let world = self.entity.world.load();
        if let Some(player) = world.get_player_by_id(self.entity.entity_id) {
            player.trigger_effects_changed(source);
        }
    }

    /// Whether this is a spectating player, which vanilla keeps invisible and particle free.
    fn is_spectating(&self) -> bool {
        self.entity.entity_type == &EntityType::PLAYER
            && self
                .entity
                .world
                .load()
                .get_player_by_id(self.entity.entity_id)
                .is_some_and(|player| player.gamemode.load() == GameMode::Spectator)
    }

    /// Vanilla `updateInvisibilityStatus`, also `ServerPlayer`'s.
    pub fn update_invisibility(&self, spectator: bool) {
        self.entity
            .set_invisible(spectator || self.has_effect(&StatusEffect::INVISIBILITY));
        self.sync_effect_particles();
    }

    fn sync_effect_particles(&self) {
        let spectating = self.is_spectating();
        let effects = self
            .active_effects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let has_effects = !effects.is_empty();
        let particles = EffectParticles(
            effects
                .values()
                .filter(|effect| effect.show_particles && !spectating)
                .map(EffectParticle::from_effect)
                .collect(),
        );
        let ambient = effects
            .values()
            .filter(|effect| effect.show_particles)
            .all(|effect| effect.ambient);
        drop(effects);

        self.entity
            .set_synced_data(tracked_data::living_entity::EFFECT_PARTICLES, particles);
        if has_effects {
            self.entity
                .set_synced_data(tracked_data::living_entity::EFFECT_AMBIENCE_ID, ambient);
        }
    }

    pub fn remove_effect(&self, effect_type: &'static StatusEffect) -> bool {
        // Remove the effect, with the instances it hid
        let succeeded = {
            let mut active_effects = self
                .active_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.hidden_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&effect_type);
            active_effects.remove(&effect_type).is_some()
        };

        // Broadcast effect removal
        self.entity
            .world
            .load()
            .send_remove_mob_effect(&self.entity, effect_type);

        // Remove attribute modifiers, if any
        if !effect_type.attribute_modifiers.is_empty() {
            let mut touched_attrs = Vec::new();

            for m in effect_type.attribute_modifiers {
                let id = m.id.to_string();

                // Clean local server state
                self.update_attribute(m.attribute, |inst| {
                    inst.remove_modifier(&id);
                });

                // Track unique attributes for the packet update
                if !touched_attrs
                    .iter()
                    .any(|a: &Attributes| a.id == m.attribute.id)
                {
                    touched_attrs.push(m.attribute.clone());
                }
            }

            // Sync the clean state to the client
            if !touched_attrs.is_empty() {
                crate::entity::attributes::send_attribute_updates_for_living(self, touched_attrs);
            }
        }

        // If absorption effect removed, clear current absorption amount and notify clients
        if effect_type == &StatusEffect::ABSORPTION {
            self.set_absorption(0.0);
        }

        // If health boost effect removed, clamp current health to new max and notify clients
        if effect_type == &StatusEffect::HEALTH_BOOST {
            let new_max = self.get_max_health();
            if self.health.load() > new_max {
                // Update local health and send both health and absorption metadata together
                self.set_health(new_max.max(0.0));
            }
        }

        // If invisible effect removed, disable invisibility
        if effect_type == &StatusEffect::INVISIBILITY {
            self.entity.set_invisible(self.is_spectating());
        }

        // If glowing effect removed, disable glowing
        if effect_type == &StatusEffect::GLOWING {
            self.entity.set_glowing_from_effect(false);
        }

        if succeeded {
            // `ServerPlayer.onEffectsRemoved`: levitation tracking ends with the effect.
            if effect_type == &StatusEffect::LEVITATION
                && let Some(player) = self
                    .entity
                    .world
                    .load()
                    .get_player_by_id(self.entity.entity_id)
            {
                player.levitation_start.store(None);
            }
            self.sync_effect_particles();
            self.trigger_effects_changed(None);
        }

        succeeded
    }

    /// Vanilla `LivingEntity.isWearingFreezeImmuneWearables`.
    pub fn is_wearing_freeze_immune_wearables(&self) -> bool {
        let Ok(equipment) = self.entity_equipment.try_lock() else {
            return false;
        };
        equipment.equipment.iter().any(|(slot, stack)| {
            (*slot == EquipmentSlot::HEAD
                || *slot == EquipmentSlot::CHEST
                || *slot == EquipmentSlot::LEGS
                || *slot == EquipmentSlot::FEET)
                && stack
                    .get_item()
                    .has_tag(&tag::Item::MINECRAFT_FREEZE_IMMUNE_WEARABLES)
        })
    }

    pub fn has_effect(&self, effect: &'static StatusEffect) -> bool {
        self.active_effects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(&effect)
    }

    pub fn get_effect(&self, effect: &'static StatusEffect) -> Option<Effect> {
        self.active_effects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&effect)
            .cloned()
    }

    // Check if the entity is in water
    pub fn is_in_water(&self) -> bool {
        self.entity.touching_water.load(Ordering::Relaxed)
    }

    // Check if the entity is in powder snow
    pub fn is_in_powder_snow(&self) -> bool {
        self.entity.is_in_powder_snow.load(Ordering::Relaxed)
    }

    pub fn is_immune_to_fall_damage(&self) -> bool {
        self.entity
            .entity_type
            .has_tag(&tag::EntityType::MINECRAFT_FALL_DAMAGE_IMMUNE)
    }

    /// Vanilla `LivingEntity.getAirDrag`: 0.91 for omnidirectional air movers, else 0.98,
    /// scaled by `air_drag_modifier`.
    pub(crate) fn get_air_drag(&self, caller: &dyn EntityBase) -> f64 {
        let base = if caller.is_flutterer() { 0.91 } else { 0.98 };
        let modifier = self.get_attribute_value(&Attributes::AIR_DRAG_MODIFIER) as f32;
        Self::compute_modified_friction(base, modifier)
    }

    pub(crate) fn get_effective_gravity(&self, caller: &dyn EntityBase) -> f64 {
        let final_gravity = if self.entity.has_no_gravity() {
            0.0
        } else {
            caller.get_gravity()
        };

        if self.entity.velocity.load().y <= 0.0 && self.has_effect(&StatusEffect::SLOW_FALLING) {
            final_gravity.min(0.01)
        } else {
            final_gravity
        }
    }

    /// Vanilla `resolvePlayerResponsibleForDamage`: a player, or a tame wolf's owner.
    fn resolve_player_responsible_for_damage(&self, attacker: &dyn EntityBase) {
        if let Some(attacker_player) = attacker.get_player() {
            self.last_hurt_by_player
                .store(Some(attacker_player.gameprofile.id));
            self.last_hurt_by_player_memory_time
                .store(LAST_HURT_BY_PLAYER_MEMORY_TIME, Relaxed);
        } else if attacker.get_entity().entity_type == &EntityType::WOLF
            && let Some(wolf) = attacker.get_mob()
            && wolf.is_tamed()
        {
            let owner = wolf.get_owner_uuid();
            self.last_hurt_by_player.store(owner);
            self.last_hurt_by_player_memory_time.store(
                if owner.is_some() {
                    LAST_HURT_BY_PLAYER_MEMORY_TIME
                } else {
                    0
                },
                Relaxed,
            );
        }
    }

    /// Vanilla `blameSourceForDamage`: the attacker becomes the last hurting mob and player, as
    /// for a hit, without one.
    ///
    /// Returns whether a player is responsible.
    pub fn blame_source_for_damage(
        &self,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        let Some(attacker) = cause.or(source) else {
            return false;
        };
        if attacker.get_living_entity().is_some() {
            self.set_last_hurt_by_mob(Some(attacker));
        }
        self.resolve_player_responsible_for_damage(attacker);
        attacker.get_player().is_some()
            || attacker.get_entity().entity_type == &EntityType::WOLF
                && attacker
                    .get_mob()
                    .is_some_and(|wolf| wolf.is_tamed() && wolf.get_owner_uuid().is_some())
    }

    /// Vanilla `isSwinging`.
    #[must_use]
    pub fn is_swinging(&self) -> bool {
        self.swing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .current
            .is_some()
    }

    /// Vanilla `getModifiedSwingDuration`: Haste or Conduit Power shorten a swing, Mining
    /// Fatigue lengthens it.
    fn modified_swing_duration(&self, duration: i32) -> i32 {
        let haste = self.get_effect(&StatusEffect::HASTE);
        let conduit = self.get_effect(&StatusEffect::CONDUIT_POWER);
        if haste.is_some() || conduit.is_some() {
            let amplifier = haste
                .map_or(0, |effect| effect.amplifier)
                .max(conduit.map_or(0, |effect| effect.amplifier));
            return duration - (1 + i32::from(amplifier));
        }
        self.get_effect(&StatusEffect::MINING_FATIGUE)
            .map_or(duration, |effect| {
                duration + (1 + i32::from(effect.amplifier)) * 2
            })
    }

    /// Vanilla `LivingEntity.swing(hand, animation, includeSelf)`: starts a swing unless one is
    /// still in its first half, and only then shows it to the players tracking this entity
    /// (and to this player too with `include_self`).
    pub fn swing(&self, hand: Hand, animation: SwingAnimationImpl, include_self: bool) -> bool {
        let duration = self.modified_swing_duration(animation.duration);
        if !self
            .swing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .start_if_able(hand, animation, duration)
        {
            return false;
        }
        let world = self.entity.world.load();
        let entity_id = self.entity_id();
        let je_packet = CSwingArm::with_animation(
            entity_id.into(),
            hand == Hand::Left,
            animation.animation_type.to_id(),
            animation.duration,
        );
        let be_packet = pumpkin_protocol::bedrock::server::animate::SAnimate {
            action: pumpkin_protocol::bedrock::server::animate::AnimateAction::SwingArm,
            target_actor_runtime_id: pumpkin_protocol::codec::var_ulong::VarULong(entity_id as u64),
            data: 0.0,
            swing_source: None,
            hand: u8::from(hand == Hand::Left),
        };
        if include_self || self.entity.entity_type != &EntityType::PLAYER {
            world.broadcast_editioned(&je_packet, &be_packet);
        } else {
            world.broadcast_packet_except_editioned(
                &[self.entity.entity_uuid],
                &je_packet,
                &be_packet,
            );
        }
        true
    }

    /// Vanilla `ItemStack.getAttackAnimation`.
    #[must_use]
    pub fn attack_animation(stack: &ItemStack) -> SwingAnimationImpl {
        stack
            .get_data_component::<SwingAnimationImpl>()
            .copied()
            .unwrap_or_default()
    }

    /// Vanilla `ItemStack.getInteractAnimation`.
    #[must_use]
    pub fn interact_animation(stack: &ItemStack) -> SwingAnimationImpl {
        stack
            .get_data_component::<pumpkin_data::data_component_impl::InteractAnimationImpl>()
            .map_or_else(SwingAnimationImpl::default, |animation| {
                SwingAnimationImpl {
                    animation_type: animation.animation_type,
                    duration: animation.duration,
                }
            })
    }

    /// Vanilla `Mob.swingForAttack`: the attack animation of the item in that hand.
    pub fn swing_for_attack(&self, hand: Hand) -> bool {
        let slot = if hand == Hand::Left {
            EquipmentSlot::OFF_HAND
        } else {
            EquipmentSlot::MAIN_HAND
        };
        let animation = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .equipment
            .get(&slot)
            .map_or_else(SwingAnimationImpl::default, Self::attack_animation);
        self.swing(hand, animation, false)
    }

    pub fn swing_hand(&self) {
        self.swing_for_attack(Hand::Right);
    }

    pub fn swing_off_hand(&self) {
        self.swing_for_attack(Hand::Left);
    }

    /// Paper `EntityMoveEvent`, right after `aiStep`: a cancelled move snaps the entity back,
    /// a changed destination snaps it there (`absSnapTo`).
    fn fire_entity_move(&self, (from, from_yaw, from_pitch): (Vector3<f64>, f32, f32)) {
        let world = self.entity.world.load_full();
        let Some(server) = world.server.upgrade() else {
            return;
        };
        if !server
            .plugin_manager
            .has_handlers::<crate::plugin::api::events::entity::entity_move::EntityMoveEvent>()
        {
            return;
        }
        let to = self.entity.pos.load();
        let (to_yaw, to_pitch) = (self.entity.yaw.load(), self.entity.pitch.load());
        if (from, from_yaw, from_pitch) == (to, to_yaw, to_pitch) {
            return;
        }
        let Some(entity) = world.get_entity_by_id(self.entity.entity_id) else {
            return;
        };
        let mut event = crate::plugin::api::events::entity::entity_move::EntityMoveEvent {
            entity,
            from,
            from_yaw,
            from_pitch,
            to,
            to_yaw,
            to_pitch,
            cancelled: false,
        };
        server.plugin_manager.fire_blocking(&server, &mut event);
        if event.cancelled {
            self.abs_snap_to(from, from_yaw, from_pitch);
        } else if (event.to, event.to_yaw, event.to_pitch) != (to, to_yaw, to_pitch) {
            self.abs_snap_to(event.to, event.to_yaw, event.to_pitch);
        }
    }

    /// Vanilla `Entity.absSnapTo`: position and rotation, with the old position reset.
    fn abs_snap_to(&self, pos: Vector3<f64>, yaw: f32, pitch: f32) {
        self.entity.set_pos(pos);
        self.entity.set_rotation(yaw, pitch);
        self.entity.last_pos.store(pos);
    }

    /// The mob part at the start of `aiStep`, then vanilla `Monster.updateNoActionTime`: +2 in
    /// bright light; `Raider` overrides it to always add 2.
    fn before_mob_ai_step(&self, caller: &dyn EntityBase) {
        let Some(mob) = caller.get_mob() else {
            return;
        };
        mob.before_mob_ai_step();
        let bright = || {
            let world = self.entity.world.load();
            world.get_light_level_dependent_magic_value(&self.entity.get_eye_pos().to_block_pos())
                > 0.5
        };
        if mob.as_raider().is_some() || (mob.is_monster_class() && bright()) {
            self.no_action_time.fetch_add(2, Relaxed);
        }
    }

    /// The jump key held in a fluid: some mobs leap out of lava instead.
    fn swim_upward(&self, caller: &dyn EntityBase, in_water: bool) {
        let mob = caller.get_mob();
        let mut velo = self.entity.velocity.load();
        if !in_water && let Some(speed) = mob.and_then(crate::entity::mob::Mob::lava_jump_velocity)
        {
            velo.y = speed;
        } else {
            velo.y += mob.map_or(0.04, crate::entity::mob::Mob::fluid_jump_velocity);
        }
        self.entity.velocity.store(velo);
    }

    fn tick_movement(&self, caller: &dyn EntityBase) {
        self.before_mob_ai_step(caller);
        let client_controlled = caller.get_mob().is_some()
            && caller
                .get_controlling_passenger()
                .is_some_and(|rider| rider.get_player().is_some());
        if self.jumping_cooldown.load(Relaxed) != 0 {
            self.jumping_cooldown.fetch_sub(1, Relaxed);
        }

        let should_swim_in_fluids = caller.get_player().is_none_or(|player| !player.is_flying());

        self.entity.check_zero_velo();

        let mut movement_input = self.movement_input.load();

        movement_input.x *= 0.98;

        movement_input.z *= 0.98;

        self.movement_input.store(movement_input);

        if caller.is_immobile() {
            self.jumping.store(false, Relaxed);
            let input = self.movement_input.load();
            self.movement_input.store(Vector3::new(0.0, input.y, 0.0));
        } else if let Some(mob) = caller.get_mob()
            && !mob.get_mob_entity().is_no_ai()
            && !client_controlled
        {
            // Prepare old motion before controllers produce this tick's inputs.
            mob.get_mob_entity().server_ai_step(mob, caller);
        }

        if self.jumping.load(SeqCst) && should_swim_in_fluids {
            let on_ground = self.entity.on_ground.load(SeqCst);
            // Vanilla `getFluidsToJumpIn`: on the ground only a fluid deeper than the jump
            // threshold is swum in.
            let threshold = if on_ground {
                self.get_swim_height()
            } else {
                0.0
            };
            let in_fluid = |touching: &std::sync::atomic::AtomicBool, height: &AtomicCell<f64>| {
                touching.load(SeqCst) && height.load() > threshold
            };

            let in_water = in_fluid(&self.entity.touching_water, &self.entity.water_height);
            if in_water || in_fluid(&self.entity.touching_lava, &self.entity.lava_height) {
                self.swim_upward(caller, in_water);
            } else if on_ground && self.jumping_cooldown.load(SeqCst) == 0 {
                self.jump(caller);

                self.jumping_cooldown.store(10, SeqCst);
            }
        } else {
            self.jumping_cooldown.store(0, SeqCst);
        }

        if self.has_effect(&StatusEffect::SLOW_FALLING)
            || self.has_effect(&StatusEffect::LEVITATION)
        {
            crate::entity::reset_fall_distance(caller);
        }

        // Vanilla Mob.isEffectiveAi / Mannequin.isEffectiveAi: non-effective AI entities don't travel.
        let effective_ai = caller.is_effective_ai() && !client_controlled;

        // Vanilla `aiStep`: `updateFallFlying` before travel. Players glide client-side and
        // run their own `tick_fall_flying`.
        let non_player = caller.get_player().is_none();
        if non_player && self.entity.is_fall_flying() {
            self.update_fall_flying(caller);
        }

        if client_controlled {
            self.entity.velocity.store(Vector3::default());
        } else if effective_ai && !caller.get_mob().is_some_and(|mob| mob.travel(caller)) {
            // A mob with its own travel, e.g. the allay, replaces the default one
            self.travel(caller);
        }

        if non_player {
            self.advance_fall_fly_ticks();
        }

        let suffocating = self.entity.tick_block_collisions(caller);

        if suffocating && self.entity.pose.load() != EntityPose::Sleeping {
            caller.damage(caller, 1.0, DamageType::IN_WALL);
        }

        self.push_entities(caller);

        if let Some(ageable) = caller.get_mob().and_then(|mob| mob.as_ageable()) {
            ageable.ageable_ai_step();
        }

        // Vanilla `LivingEntity.aiStep`: water and rain hurt the water sensitive
        if caller.is_sensitive_to_water()
            && self.entity.is_alive()
            && self.entity.is_in_water_or_rain()
        {
            caller.damage(caller, 1.0, DamageType::DROWN);
        }

        if let Some(mob) = caller.get_mob() {
            mob.mob_ai_step();
            crate::entity::mob::pick_up_nearby_items(mob);
            if mob.ticks_body_rotation() {
                mob.get_mob_entity()
                    .body_rotation_control
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .client_tick(mob);
            }
        }
    }

    pub(crate) fn push_entities(&self, dyn_self: &dyn EntityBase) {
        if dyn_self.get_mob().is_some_and(|mob| !mob.pushes_entities())
            || !self.collides.load(Relaxed)
        {
            return;
        }

        let world = self.entity.world.load();
        let entity_bb = self.entity.bounding_box.load();
        // Vanilla `ArmorStand.pushEntities`: only rideable minecarts that are very close.
        if self.entity.entity_type == &EntityType::ARMOR_STAND {
            let pos = self.entity.pos.load();
            for minecart in world.get_entities_at_box(&entity_bb) {
                let other = minecart.get_entity();
                if other.entity_type == &EntityType::MINECART
                    && (other.pos.load() - pos).length_squared() <= 0.2
                {
                    minecart.push(dyn_self);
                }
            }
            return;
        }
        let mut own_team: Option<Option<crate::world::scoreboard::Team>> = None;

        let pushable: Vec<Arc<dyn EntityBase>> = world
            .get_all_at_box(&entity_bb)
            .into_iter()
            .filter(|entity| {
                let entity_ref = entity.get_entity();
                if entity_ref.entity_id == self.entity.entity_id
                    || entity.is_spectator()
                    || !entity.is_pushable()
                {
                    return false;
                }
                let own = own_team.get_or_insert_with(|| dyn_self.get_team());
                is_allowed_by_team_rules(own.as_ref(), entity.get_team().as_ref())
            })
            .collect();

        if pushable.is_empty() {
            return;
        }

        // Entity cramming check
        let max_cramming = match world.get_game_rule(&GameRule::MaxEntityCramming) {
            GameRuleValue::Int(value) => value,
            GameRuleValue::Bool(_) => 0,
        };
        if max_cramming > 0
            && pushable.len() as i64 > max_cramming - 1
            && rand::random::<u32>().is_multiple_of(4)
        {
            let count = pushable
                .iter()
                .filter(|entity| !entity.is_passenger())
                .count();
            if count as i64 > max_cramming - 1 {
                dyn_self.damage(dyn_self, 6.0, DamageType::CRAMMING);
            }
        }

        for entity in pushable {
            // Paper `EntityCollideWithEntityEvent`: a cancelled pair does not push
            if world
                .entity_event(self.entity.entity_id, |me| {
                    crate::plugin::api::events::entity::entity_collide_with_entity::EntityCollideWithEntityEvent {
                        entity: me,
                        collided: entity.clone(),
                        cancelled: false,
                    }
                })
                .is_some_and(|event| event.cancelled)
            {
                continue;
            }
            let mob = dyn_self.get_mob();
            if let Some(mob) = mob {
                mob.do_push(&entity);
            }
            if mob.is_none_or(|mob| mob.can_push_entity(entity.as_ref())) {
                entity.push(dyn_self);
            }
        }
    }

    /// Vanilla `LivingEntity.travel`, without gliding yet. Returns the horizontal friction.
    fn travel(&self, caller: &dyn EntityBase) -> f64 {
        let should_swim_in_fluids = caller.get_player().is_none_or(|player| !player.is_flying());
        let touching_water = self.entity.touching_water.load(SeqCst);
        // Vanilla `shouldTravelInFluid`: `!canStandOnFluid(fluid at blockPosition)`, which only
        // the strider overrides (lava), so a strider in water swims like anything else.
        let stands_on_fluid = self.entity.entity_type == &EntityType::STRIDER
            && self
                .entity
                .world
                .load()
                .get_fluid(&self.entity.block_pos.load())
                .has_tag(&tag::Fluid::MINECRAFT_LAVA);
        if self.entity.is_in_liquid() && should_swim_in_fluids && !stands_on_fluid {
            self.travel_in_fluid(caller, touching_water)
        } else if self.entity.is_fall_flying() && caller.get_player().is_none() {
            self.travel_fall_flying(caller)
        } else {
            self.travel_in_air(caller)
        }
    }

    /// Vanilla `LivingEntity.canGlideUsing` for each slot in `EquipmentSlot.VALUES` order: a
    /// glider equipped in its own slot that the next damage would not break.
    fn glider_slots(&self) -> Vec<EquipmentSlot> {
        let equipment = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        [
            EquipmentSlot::MAIN_HAND,
            EquipmentSlot::OFF_HAND,
            EquipmentSlot::FEET,
            EquipmentSlot::LEGS,
            EquipmentSlot::CHEST,
            EquipmentSlot::HEAD,
            EquipmentSlot::BODY,
            EquipmentSlot::SADDLE,
        ]
        .into_iter()
        .filter(|slot| {
            let stack = equipment.get(slot);
            stack
                .get_data_component::<pumpkin_data::data_component_impl::GliderImpl>()
                .is_some()
                && stack
                    .get_data_component::<EquippableImpl>()
                    .is_some_and(|equippable| *equippable.slot == *slot)
                && !stack.next_damage_will_break()
        })
        .collect()
    }

    /// Vanilla `LivingEntity.canGlide`.
    fn can_glide(&self) -> bool {
        !self.entity.on_ground.load(Relaxed)
            && !self.entity.has_vehicle()
            && !self.has_effect(&StatusEffect::LEVITATION)
            && !self.glider_slots().is_empty()
    }

    /// Vanilla `LivingEntity.updateFallFlying` for non-player gliders.
    fn update_fall_flying(&self, caller: &dyn EntityBase) {
        self.entity.check_fall_distance_accumulation(self);
        if !self.can_glide() {
            self.entity.set_fall_flying(false);
            return;
        }
        let ticks = self.fall_fly_ticks.load(Relaxed) + 1;
        if ticks % 10 != 0 {
            return;
        }
        if (ticks / 10) % 2 == 0 {
            let slots = self.glider_slots();
            if !slots.is_empty() {
                let slot = &slots[rand::random_range(0..slots.len())];
                self.damage_equipped_item(&self.entity.world.load(), slot, 1);
            }
        }
        self.entity.world.load().emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::ElytraGlide.name(),
            self.entity.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(caller),
            },
        );
    }

    /// The `fallFlyTicks` update at the end of vanilla `LivingEntity.tick`.
    fn advance_fall_fly_ticks(&self) {
        if self.entity.is_fall_flying() {
            self.fall_fly_ticks.fetch_add(1, Relaxed);
        } else {
            self.fall_fly_ticks.store(0, Relaxed);
        }
    }

    /// Vanilla `LivingEntity.travelFallFlying` for non-player gliders.
    fn travel_fall_flying(&self, caller: &dyn EntityBase) -> f64 {
        if caller.on_climbable() {
            let friction = self.travel_in_air(caller);
            self.entity.stop_fall_flying();
            return friction;
        }
        let velocity = self.entity.velocity.load();
        let last_speed = velocity.horizontal_length();
        self.entity
            .velocity
            .store(self.update_fall_flying_movement(caller, velocity));
        self.make_move(caller);
        let new_speed = self.entity.velocity.load().horizontal_length();
        // `handleFallFlyingCollisions`.
        if self.entity.horizontal_collision.load(SeqCst) {
            let damage = (last_speed - new_speed).mul_add(10.0, -3.0) as f32;
            if damage > 0.0 {
                self.entity
                    .play_sound(Self::get_fall_damage_sound(caller, damage as i32));
                caller.damage(caller, damage, DamageType::FLY_INTO_WALL);
            }
        }
        1.0
    }

    /// Vanilla `LivingEntity.updateFallFlyingMovement`.
    fn update_fall_flying_movement(
        &self,
        caller: &dyn EntityBase,
        movement: Vector3<f64>,
    ) -> Vector3<f64> {
        let pitch = self.entity.pitch.load();
        let look = Vector3::rotation_vector(f64::from(pitch), f64::from(self.entity.yaw.load()));
        let pitch_radians = pitch * 0.017_453_292;
        let look_horizontal = look.x.hypot(look.z);
        let speed = movement.horizontal_length();
        let gravity = self.get_effective_gravity(caller);
        let lift = f64::from(pitch_radians).cos().powi(2);
        let mut movement = movement;
        movement.y += gravity * lift.mul_add(0.75, -1.0);
        if movement.y < 0.0 && look_horizontal > 0.0 {
            let convert = movement.y * -0.1 * lift;
            movement = movement.add(&Vector3::new(
                look.x * convert / look_horizontal,
                convert,
                look.z * convert / look_horizontal,
            ));
        }
        if pitch_radians < 0.0 && look_horizontal > 0.0 {
            let convert = speed * f64::from(-pitch_radians.sin()) * 0.04;
            movement = movement.add(&Vector3::new(
                -look.x * convert / look_horizontal,
                convert * 3.2,
                -look.z * convert / look_horizontal,
            ));
        }
        if look_horizontal > 0.0 {
            movement.x += (look.x / look_horizontal).mul_add(speed, -movement.x) * 0.1;
            movement.z += (look.z / look_horizontal).mul_add(speed, -movement.z) * 0.1;
        }
        movement.multiply(f64::from(0.99f32), f64::from(0.98f32), f64::from(0.99f32))
    }

    pub(crate) fn compute_modified_friction(friction: f32, modifier: f32) -> f64 {
        f64::from((1.0 - (1.0 - friction) * modifier).clamp(0.0, 1.0))
    }

    /// `getFrictionInfluencedSpeed`.
    pub(crate) fn friction_influenced_speed(speed: f64, block_friction: f64) -> f64 {
        if block_friction > Self::FRICTION_SPEED_THRESHOLD {
            speed * 0.216_000_02 / block_friction.powi(3)
        } else {
            speed
        }
    }

    fn get_block_friction(&self) -> f64 {
        if self.entity.on_ground.load(Relaxed) {
            Self::compute_modified_friction(
                self.entity
                    .get_block_with_y_offset(0.500_001)
                    .1
                    .slipperiness,
                self.get_attribute_value(&Attributes::FRICTION_MODIFIER) as f32,
            )
        } else {
            1.0
        }
    }

    fn travel_in_air(&self, caller: &dyn EntityBase) -> f64 {
        // applyMovementInput

        let effective_speed = if caller.get_mob().is_some() {
            f64::from(self.get_speed())
        } else {
            self.get_attribute_value(&Attributes::MOVEMENT_SPEED)
        };

        let air_drag_modifier = self.get_attribute_value(&Attributes::AIR_DRAG_MODIFIER) as f32;
        let air_drag = Self::compute_modified_friction(0.91, air_drag_modifier);
        let block_friction = self.get_block_friction();
        let speed = if self.entity.on_ground.load(Relaxed) {
            Self::friction_influenced_speed(effective_speed, block_friction)
        } else {
            caller.get_player().map_or(
                Self::DEFAULT_OFF_GROUND_SPEED,
                super::player::Player::get_off_ground_speed,
            )
        };
        let friction = block_friction * air_drag;

        self.entity
            .update_velocity_from_input(self.movement_input.load(), speed);

        self.apply_climbing_speed(caller);

        self.make_move(caller);

        let mut velo = self.entity.velocity.load();

        let can_powder_snow_climb = if self.entity.was_in_powder_snow.load(Relaxed) {
            crate::block::blocks::powder_snow::can_entity_walk_on_powder_snow(caller)
        } else {
            false
        };

        if (self.entity.horizontal_collision.load(SeqCst) || self.jumping.load(SeqCst))
            && (caller.on_climbable() || can_powder_snow_climb)
        {
            velo.y = 0.2;
        }

        let levitation = self.get_effect(&StatusEffect::LEVITATION);

        if let Some(lev) = levitation {
            velo.y += 0.05f64.mul_add(f64::from(lev.amplifier + 1), -velo.y) * 0.2;
        } else {
            // Vanilla's unloaded-chunk gravity branch is client-side only.
            velo.y -= self.get_effective_gravity(caller);
        }

        if !self.discard_friction.load(Relaxed) {
            velo.x *= friction;
            velo.z *= friction;
            velo.y *= caller.get_y_velocity_drag().unwrap_or_else(|| {
                if caller.is_flutterer() {
                    air_drag
                } else {
                    Self::compute_modified_friction(0.98, air_drag_modifier)
                }
            });
        }

        self.entity.velocity.store(velo);
        friction
    }

    pub(crate) fn travel_flying(&self, caller: &dyn EntityBase) {
        self.travel_flying_with_speeds(caller, 0.02, self.get_speed());
    }

    /// Flies with `air_speed` out of fluids, slowing down in water and lava.
    pub(crate) fn travel_flying_with_speed(&self, caller: &dyn EntityBase, air_speed: f32) {
        self.travel_flying_with_speeds(caller, 0.02, air_speed);
    }

    /// Vanilla `LivingEntity.travelFlying(input, fluidSpeed, airSpeed)`: in several fluids the
    /// strongest drag wins.
    pub(crate) fn travel_flying_with_speeds(
        &self,
        caller: &dyn EntityBase,
        fluid_speed: f32,
        speed: f32,
    ) {
        let (speed, drag) = if self.entity.touching_lava.load(Relaxed) {
            (f64::from(fluid_speed), 0.5)
        } else if self.entity.is_in_water() {
            (f64::from(fluid_speed), f64::from(0.8f32))
        } else {
            (f64::from(speed), f64::from(0.91f32))
        };
        self.entity
            .update_velocity_from_input(self.movement_input.load(), speed);
        self.make_move(caller);
        self.entity
            .velocity
            .store(self.entity.velocity.load() * drag);
    }

    /// Vanilla `LivingEntity.travelInWater`. Returns the horizontal friction.
    pub(crate) fn travel_in_water(
        &self,
        caller: &dyn EntityBase,
        gravity: f64,
        falling: bool,
    ) -> f64 {
        let old_y = self.entity.pos.load().y;
        let movement_input = self.movement_input.load();
        let effective_speed = if caller.get_mob().is_some() {
            f64::from(self.get_speed())
        } else {
            self.get_attribute_value(&Attributes::MOVEMENT_SPEED)
        };
        let mut friction = if self.entity.sprinting.load(Relaxed) {
            0.9
        } else {
            f64::from(self.water_movement_speed_multiplier)
        };

        let mut speed = 0.02;

        // Apply water movement efficiency attribute
        let mut water_movement_efficiency =
            self.get_attribute_value(&Attributes::WATER_MOVEMENT_EFFICIENCY);

        if water_movement_efficiency > 0.0 {
            if !self.entity.on_ground.load(SeqCst) {
                water_movement_efficiency *= 0.5;
            }

            friction += (0.546_000_06 - friction) * water_movement_efficiency;
            speed += (effective_speed - speed) * water_movement_efficiency;
        }

        if self.has_effect(&StatusEffect::DOLPHINS_GRACE) {
            friction = 0.96;
        }

        self.entity
            .update_velocity_from_input(movement_input, speed);

        self.make_move(caller);

        let mut velo = self.entity.velocity.load();
        if self.entity.horizontal_collision.load(SeqCst) && caller.on_climbable() {
            velo.y = 0.2;
        }

        velo = velo.multiply(friction, 0.8, friction);

        self.apply_fluid_moving_speed(&mut velo.y, gravity, falling);
        self.entity.velocity.store(velo);
        self.jump_out_of_fluid(caller, old_y);
        friction
    }

    fn travel_in_fluid(&self, caller: &dyn EntityBase, water: bool) -> f64 {
        let movement_input = self.movement_input.load();

        let falling = self.entity.velocity.load().y <= 0.0;
        let gravity = self.get_effective_gravity(caller);

        if water {
            // Only players read the friction, and they are never mobs.
            if let Some(mob) = caller.get_mob() {
                mob.travel_in_water(caller, gravity, falling);
                mob.mob_travel_in_fluid(caller);
                return 1.0;
            }
            return self.travel_in_water(caller, gravity, falling);
        }

        let old_y = self.entity.pos.load().y;
        self.entity.update_velocity_from_input(movement_input, 0.02);

        self.make_move(caller);

        let mut velo = self.entity.velocity.load();

        if self.entity.lava_height.load() <= self.get_swim_height() {
            velo.x *= 0.5;
            velo.z *= 0.5;
            velo.y *= 0.8;

            self.apply_fluid_moving_speed(&mut velo.y, gravity, falling);
        } else {
            velo = velo * 0.5;
        }

        if gravity != 0.0 {
            velo.y -= gravity / 4.0; // Negative gravity = buoyancy
        }

        self.entity.velocity.store(velo);
        self.jump_out_of_fluid(caller, old_y);
        if let Some(mob) = caller.get_mob() {
            mob.mob_travel_in_fluid(caller);
        }
        0.5
    }

    /// Vanilla `jumpOutOfFluid`: only what wants to leave the fluid climbs its shore.
    fn jump_out_of_fluid(&self, caller: &dyn EntityBase, old_y: f64) {
        let mut velo = self.entity.velocity.load();
        if !self.entity.horizontal_collision.load(SeqCst)
            || !(self.jumping.load(Relaxed)
                || self.entity.is_swimming()
                || caller.get_controlling_passenger().is_some())
        {
            return;
        }
        let lift = velo.y + f64::from(0.6f32) - self.entity.pos.load().y + old_y;
        let bounding_box = self
            .entity
            .bounding_box
            .load()
            .shift(Vector3::new(velo.x, lift, velo.z));
        let world = self.entity.world.load();
        if world.is_space_empty(bounding_box) && !world.contains_any_liquid(bounding_box) {
            velo.y = f64::from(0.3f32);
            self.entity.velocity.store(velo);
        }
    }

    fn apply_fluid_moving_speed(&self, dy: &mut f64, gravity: f64, falling: bool) {
        if gravity != 0.0 && !self.entity.sprinting.load(Relaxed) {
            if falling && (*dy - 0.005).abs() >= 0.003 && (*dy - gravity / 16.0).abs() < 0.003 {
                *dy = -0.003;
            } else {
                *dy -= gravity / 16.0;
            }
        }
    }

    pub(crate) fn make_move(&self, caller: &dyn EntityBase) {
        if self.entity.entity_type == &EntityType::PLAYER {
            // The client owns the position, only the landing of `move` applies
            let mut velo = self.entity.velocity.load();
            if self.entity.on_ground.load(Relaxed) && velo.y < 0.0 {
                velo.y = 0.0;
            }
            // Vanilla `restituteMovementAfterCollisions`: a wall stops or bounces that axis
            let moved = if velo.horizontal_length_squared() > 0.0 {
                self.entity.collide(velo, caller).movement
            } else {
                velo
            };
            let x_hit = (velo.x - moved.x).abs() >= 1.0e-5;
            let z_hit = (velo.z - moved.z).abs() >= 1.0e-5;
            if x_hit || z_hit {
                let bounce = if self.entity.is_sneaking() {
                    0.0
                } else {
                    -self.get_attribute_value(&Attributes::BOUNCINESS)
                };
                if x_hit {
                    velo.x *= bounce;
                }
                if z_hit {
                    velo.z *= bounce;
                }
            }
            self.entity.velocity.store(velo);
        } else {
            self.entity.move_entity(caller, self.entity.velocity.load());
        }

        self.check_climbing(caller);
    }

    /// Vanilla `LivingEntity.onClimbable` for the block at the feet. Read-only, since other
    /// entities query it from their own tick (`is_pushable`).
    pub fn on_climbable(&self) -> bool {
        let pos = self.entity.block_pos.load();
        let world = self.entity.world.load();
        let (block, state_id) = world.get_block_and_state_id(&pos);

        if self.entity.fall_flying.load(Relaxed)
            && block.has_tag(&tag::Block::MINECRAFT_CAN_GLIDE_THROUGH)
        {
            return false;
        }

        if block.has_tag(&tag::Block::MINECRAFT_CLIMBABLE) {
            return true;
        }

        if block.has_tag(&tag::Block::MINECRAFT_TRAPDOORS) {
            let trapdoor = OakTrapdoorLikeProperties::from_state_id(state_id);
            if trapdoor.open {
                let below = pos.down();
                let (below_block, below_id) = world.get_block_and_state_id(&below);
                if below_block == &Block::LADDER {
                    let ladder = LadderLikeProperties::from_state_id(below_id);
                    if ladder.facing == trapdoor.facing {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Vanilla `LivingEntity.isPushable` for the caller's own `onClimbable`, without the
    /// unloaded-chunk short circuit: Pumpkin only ticks entities in ticking chunks.
    pub fn can_be_pushed(&self, on_climbable: bool) -> bool {
        self.health.load() > 0.0
            && !self.dead.load(Relaxed)
            && !on_climbable
            && self.collides.load(Relaxed)
    }

    /// Stores the climb state of the end position, only from this entity's own tick.
    fn check_climbing(&self, caller: &dyn EntityBase) {
        let climbing = caller.on_climbable();
        self.climbing.store(climbing, Relaxed);
        if climbing {
            self.climbing_pos.store(Some(self.entity.block_pos.load()));
        } else if self.entity.on_ground.load(SeqCst) {
            self.climbing_pos.store(None);
        }
    }

    fn apply_climbing_speed(&self, caller: &dyn EntityBase) {
        if caller.on_climbable() {
            crate::entity::reset_fall_distance(caller);

            let mut velo = self.entity.velocity.load();

            let pos = 0.15;

            let neg = -0.15;

            if velo.x < neg {
                velo.x = neg;
            } else if velo.x > pos {
                velo.x = pos;
            }

            if velo.z < neg {
                velo.z = neg;
            } else if velo.z > pos {
                velo.z = pos;
            }

            velo.y = velo.y.max(neg);

            // Vanilla's sneaking-on-a-ladder stop only applies to players, whose movement the
            // client computes.
            self.entity.velocity.store(velo);
        }
    }

    pub fn get_swim_height(&self) -> f64 {
        let eye_height = self.entity.get_eye_height();

        if self.entity.entity_type == &EntityType::BREEZE {
            eye_height
        } else if self.entity.entity_type == &EntityType::SULFUR_CUBE {
            f64::from(self.entity.height()) * 0.2
        } else if eye_height < 0.4 {
            0.0
        } else {
            0.4
        }
    }

    pub(crate) fn jump(&self, caller: &dyn EntityBase) {
        // Paper `EntityJumpEvent` (players have `PlayerJumpEvent`)
        if caller.get_player().is_none() {
            let world = self.entity.world.load_full();
            if let Some(server) = world.server.upgrade()
                && server
                    .plugin_manager
                    .has_handlers::<crate::plugin::api::events::entity::entity_jump::EntityJumpEvent>()
                && let Some(entity) = world.get_entity_by_id(self.entity.entity_id)
            {
                let mut event = crate::plugin::api::events::entity::entity_jump::EntityJumpEvent {
                    entity,
                    cancelled: false,
                };
                server.plugin_manager.fire_blocking(&server, &mut event);
                if event.cancelled {
                    // Paper: a cancelled jump also stops the jump input
                    self.jumping.store(false, SeqCst);
                    return;
                }
            }
        }
        let mob = caller.get_mob();
        self.jump_from_ground(mob.map_or(1.0, crate::entity::mob::Mob::jump_power_multiplier));
        if let Some(mob) = mob {
            mob.on_jump_from_ground();
        }
    }

    pub(crate) fn jump_from_ground(&self, multiplier: f32) {
        let jump = self.get_jump_velocity(f64::from(multiplier));

        if jump <= 1.0e-5 {
            return;
        }

        let mut velo = self.entity.velocity.load();

        velo.y = jump.max(velo.y);

        if self.entity.sprinting.load(Relaxed) {
            let yaw = f64::from(self.entity.yaw.load()).to_radians();

            velo.x -= yaw.sin() * 0.2;
            velo.z += yaw.cos() * 0.2;
        }

        self.entity.velocity.store(velo);

        self.entity.velocity_dirty.store(true, SeqCst);
    }

    pub(crate) fn get_jump_velocity(&self, mut strength: f64) -> f64 {
        strength *= self.get_attribute_value(&Attributes::JUMP_STRENGTH);
        strength *= f64::from(self.entity.get_jump_velocity_multiplier());
        strength + f64::from(self.get_jump_boost_power())
    }

    #[must_use]
    pub fn get_jump_boost_power(&self) -> f32 {
        self.get_effect(&StatusEffect::JUMP_BOOST)
            .map_or(0.0, |effect| 0.1 * (f32::from(effect.amplifier) + 1.0))
    }

    /// Vanilla `LivingEntity.checkFallDamage`: what a landing does, then the fall is over.
    pub fn check_fall_damage(&self, caller: &dyn EntityBase, on_ground: bool) {
        if !on_ground
            || caller
                .get_mob()
                .is_some_and(|mob| !mob.should_check_fall_damage())
        {
            return;
        }
        let fall_distance = self.fall_distance.load();
        if fall_distance > 0.0 {
            self.on_changed_block(caller, self.entity.block_pos.load());
            self.spawn_landing_particles(fall_distance);
            // Vanilla `fallOn` runs for creative players and fall immune mobs too (farmland,
            // turtle eggs); `cause_fall_damage` filters the damage itself
            self.land_on_block(caller, fall_distance);
        }
        crate::entity::reset_fall_distance(caller);
    }

    /// The block dust of a landing above the safe fall distance.
    fn spawn_landing_particles(&self, fall_distance: f32) {
        let power = (f64::from(fall_distance) + 1.0E-6
            - self.get_attribute_value(&Attributes::SAFE_FALL_DISTANCE))
        .floor()
        .max(0.0);
        let world = self.entity.world.load();
        let on = self.entity.get_pos_with_y_offset(0.2).0;
        let state = world.get_block_state(&on);
        if power <= 0.0 || state.is_air() {
            return;
        }
        let mut pos = self.entity.pos.load();
        let entity_block = self.entity.block_pos.load();
        if on.0.x != entity_block.0.x || on.0.z != entity_block.0.z {
            // Standing on the edge of a neighbour: the dust comes from that block's side.
            let center_x = f64::from(on.0.x) + 0.5;
            let center_z = f64::from(on.0.z) + 0.5;
            let (dx, dz) = (pos.x - center_x, pos.z - center_z);
            let max = dx.abs().max(dz.abs());
            pos.x = center_x + dx / max * 0.5;
            pos.z = center_z + dz / max * 0.5;
        }
        let scale = (f64::from(0.2f32) + power / 15.0).min(2.5);
        world.spawn_block_particle(
            pos,
            Vector3::new(0.0, 0.0, 0.0),
            0.15,
            (150.0 * scale) as i32,
            state.id.as_u16(),
        );
    }

    /// Vanilla `Entity.checkFallDamage` landing: the block's `fallOn`, then `HIT_GROUND`.
    fn land_on_block(&self, caller: &dyn EntityBase, fall_distance: f32) {
        let world = self.entity.world.load();
        let (block, state) = world.get_block_and_state(&self.entity.get_pos_with_y_offset(0.2).0);
        world
            .block_registry
            .on_landed_upon(block, &world, fall_distance, caller);
        self.entity.emit_hit_ground(caller, state);
    }

    /// Applies fall damage through the mob's override when it has one.
    pub fn handle_fall_damage(
        &self,
        caller: &dyn EntityBase,
        fall_distance: f32,
        damage_modifier: f32,
        damage_type: pumpkin_data::damage::DamageType,
    ) -> bool {
        caller.get_mob().map_or_else(
            || self.cause_fall_damage(caller, fall_distance, damage_modifier, damage_type),
            |mob| mob.cause_fall_damage(caller, fall_distance, damage_modifier, damage_type),
        )
    }

    pub fn cause_fall_damage(
        &self,
        caller: &dyn EntityBase,
        fall_distance: f32,
        damage_modifier: f32,
        damage_type: pumpkin_data::damage::DamageType,
    ) -> bool {
        let may_fly = caller.get_player().is_some_and(|player| {
            player
                .abilities
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .allow_flying
                && !player.flying_fall_damage.load().unwrap_or(false)
        });
        if may_fly || self.is_immune_to_fall_damage() {
            return false;
        }

        // The `fall_damage` game rule is checked in `Player.isInvulnerableTo`, after the
        // fall stat and sounds.
        if fall_distance >= 2.0
            && let Some(player) = caller.get_player()
        {
            player.increment_stat(
                StatisticCategory::Custom,
                CustomStatistic::FallOneCm as i32,
                (fall_distance * 100.0).round() as i32,
            );
        }

        let effective_fall_distance =
            self.current_impulse_impact_pos
                .load()
                .map_or(fall_distance, |impact_pos| {
                    let effective = f64::from(fall_distance)
                        .min(impact_pos.y - self.entity.pos.load().y)
                        as f32;
                    if effective <= 0.0 {
                        self.reset_current_impulse_context();
                    } else {
                        self.try_reset_current_impulse_context();
                    }
                    effective
                });

        self.propagate_fall_to_passengers(effective_fall_distance, damage_modifier, damage_type);
        let damage = self.calculate_fall_damage(caller, effective_fall_distance, damage_modifier);
        if damage <= 0 {
            return false;
        }
        self.reset_current_impulse_context();
        caller.play_entity_sound(Self::get_fall_damage_sound(caller, damage), 1.0, 1.0);
        self.play_block_fall_sound(caller);
        self.damage(caller, damage as f32, damage_type);
        true
    }

    fn calculate_fall_damage(
        &self,
        caller: &dyn EntityBase,
        fall_distance: f32,
        damage_modifier: f32,
    ) -> i32 {
        caller.get_mob().map_or_else(
            || self.base_fall_damage(fall_distance, damage_modifier),
            |mob| mob.calculate_fall_damage(fall_distance, damage_modifier),
        )
    }

    pub fn base_fall_damage(&self, fall_distance: f32, damage_modifier: f32) -> i32 {
        if self.is_immune_to_fall_damage() {
            return 0;
        }
        let fall_power = f64::from(fall_distance) + 1.0E-6
            - self.get_attribute_value(&Attributes::SAFE_FALL_DISTANCE);
        (fall_power
            * f64::from(damage_modifier)
            * self.get_attribute_value(&Attributes::FALL_DAMAGE_MULTIPLIER))
        .floor() as i32
    }

    pub fn propagate_fall_to_passengers(
        &self,
        fall_distance: f32,
        damage_modifier: f32,
        damage_type: DamageType,
    ) {
        crate::entity::propagate_fall_to_passengers(
            &self.entity,
            fall_distance,
            damage_modifier,
            damage_type,
        );
    }

    /// Vanilla `getFallDamageSound`.
    pub(crate) fn get_fall_damage_sound(caller: &dyn EntityBase, damage: i32) -> Sound {
        let (small, big) = caller.get_fall_sounds();
        if damage > 4 { big } else { small }
    }

    /// Vanilla `playBlockFallSound`: the fall sound of the block landed on.
    pub fn play_block_fall_sound(&self, caller: &dyn EntityBase) {
        if self.entity.is_silent() {
            return;
        }
        let pos = self.entity.pos.load();
        let block_pos = BlockPos::new(
            pos.x.floor() as i32,
            (pos.y - 0.2).floor() as i32,
            pos.z.floor() as i32,
        );
        let state = self.entity.world.load().get_block_state(&block_pos);
        if state.id.is_custom()
            && !self.entity.is_silent()
            && crate::block::custom::play_custom_sound(
                &self.entity.world.load(),
                state.id,
                &pos,
                crate::block::custom::SoundKind::Fall,
                0.5,
                0.75,
            )
        {
            return;
        }
        if !state.is_air() {
            let sound_type = state.get_sound_type();
            if let Some(fall_sound) = sound_type.fall_sound {
                caller.play_entity_sound(
                    fall_sound,
                    sound_type.volume * 0.5,
                    sound_type.pitch * 0.75,
                );
            }
        }
    }

    #[allow(clippy::redundant_closure_for_method_calls)]
    /// Builds the chat death message for this entity: picks the
    /// `death.attack.<id>` (or the `.player` variant when a killer entity is
    /// known, or the kill-credit name when the killer is offline/removed)
    /// translation and fills in the victim and killer display names.
    pub fn get_death_message(
        dyn_self: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> TextComponent {
        let kill_credit = dyn_self.get_living_entity().and_then(Self::get_kill_credit);
        let kill_credit_name = kill_credit.as_ref().map(|c| c.get_display_name());

        if let Some(living) = dyn_self.get_living_entity() {
            let tracker = living
                .combat_tracker
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            return tracker.get_death_message(dyn_self.get_display_name(), kill_credit_name);
        }

        if let Some(cause) = cause
            && source.is_some()
        {
            TextComponent::translate_cross(
                format!("death.attack.{}", damage_type.message_id),
                format!("death.attack.{}", damage_type.message_id),
                [dyn_self.get_display_name(), cause.get_display_name()],
            )
        } else if let Some(killer) = cause
            .or(source)
            .map(|c| c.get_display_name())
            .or(kill_credit_name)
        {
            TextComponent::translate_cross(
                format!("death.attack.{}.player", damage_type.message_id),
                format!("death.attack.{}.player", damage_type.message_id),
                [dyn_self.get_display_name(), killer],
            )
        } else {
            TextComponent::translate_cross(
                format!("death.attack.{}", damage_type.message_id),
                format!("death.attack.{}", damage_type.message_id),
                [dyn_self.get_display_name()],
            )
        }
    }

    /// Marks the entity as dead exactly once and runs the server-side death
    /// flow: stop movement input, attribute the kill, drop loot, broadcast the
    /// `Death` (3) entity event, and hand out XP. Safe to call on every lethal
    /// damage event; only the first call has an effect.
    #[allow(clippy::too_many_lines)]
    pub fn on_death(
        &self,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
        death_sound: bool,
    ) {
        let world = self.entity.world.load();
        let Some(dyn_self) = world.get_entity_by_id(self.entity.entity_id) else {
            return;
        };
        if dyn_self
            .get_mob()
            .is_some_and(|mob| mob.mob_handle_killing_blow(damage_type))
        {
            let kill_credit = self.get_kill_credit();
            self.update_death_stats(
                &*dyn_self,
                kill_credit.as_deref(),
                crate::entity::player::advancement::predicate::KillingBlow {
                    damage_type,
                    direct: source,
                    attacker: cause,
                },
            );
            return;
        }
        if self
            .dead
            .compare_exchange(false, true, Relaxed, Relaxed)
            .is_ok()
        {
            if let Some(mob) = dyn_self.get_mob() {
                mob.on_die(cause.or(source));
                if let Some(raider) = mob.as_raider() {
                    crate::world::raid::on_raider_death(raider, cause.or(source));
                }
            }
            // Like Bukkit, plugins hear of a player's death before anything drops, so they
            // still see the whole inventory.
            let death_message = if self.entity.entity_type == &EntityType::PLAYER {
                self.fire_player_death_event(&*dyn_self, damage_type, source, cause)
            } else {
                PlayerDeathMessage::NotAPlayer
            };
            self.movement_input.store(Vector3::default());
            self.jumping.store(false, Relaxed);

            // Like vanilla, stats go to the kill credit, loot and XP to the killing blow.
            let kill_credit = self.get_kill_credit();
            let killer = cause.or(source);

            self.update_death_stats(
                &*dyn_self,
                kill_credit.as_deref(),
                crate::entity::player::advancement::predicate::KillingBlow {
                    damage_type,
                    direct: source,
                    attacker: cause,
                },
            );

            if death_sound {
                self.make_voice_sound(&*dyn_self, self.death_sound(&*dyn_self));
            }
            let perished = killer
                .and_then(EntityBase::get_mob)
                .is_none_or(|mob| mob.killed_entity(&*dyn_self));
            world.send_entity_status(&self.entity, EntityStatus::Death, ActorEventID::Death);
            let tool = cause
                .and_then(|cause_ent| {
                    cause_ent
                        .cast_any()
                        .downcast_ref::<crate::entity::player::Player>()
                })
                .map(|player| {
                    player
                        .inventory()
                        .get_stack_in_hand(pumpkin_util::Hand::Right)
                })
                .filter(|hand_stack| !hand_stack.is_empty());

            let is_raining = world.is_raining();
            let is_thundering = world.is_thundering();

            let has_player_kill = self.last_hurt_by_player_memory_time.load(Relaxed) > 0;

            let params = LootContextParameters {
                killed_by_player: Some(has_player_kill),
                world: Some(&world),
                this_entity: Some(dyn_self.as_ref()),
                killer_entity: killer,
                direct_killer_entity: source,
                position: Some(self.entity.pos.load()),
                damage_type: Some(damage_type),
                tool,
                is_raining: Some(is_raining),
                is_thundering: Some(is_thundering),
                is_on_fire: Some(
                    self.entity
                        .fire_ticks
                        .load(std::sync::atomic::Ordering::Relaxed)
                        > 0,
                ),
                direct_attacker_weapon: source.and_then(|direct| {
                    direct
                        .get_living_entity()
                        .map(|living| living.held_item(direct))
                }),
                ..Default::default()
            };

            // Vanilla `die`: the death is heard (sculk catalysts) before anything drops.
            world.emit_game_event_with_context(
                pumpkin_data::game_event::GameEvent::EntityDie.name(),
                self.entity.pos.load(),
                &crate::world::game_event::GameEventContext {
                    source_entity: Some(dyn_self.as_ref()),
                },
            );

            // Bukkit `EntityDeathEvent`: the drops are collected first so plugins can edit them
            // (players have `PlayerDeathEvent` instead).
            let capture = self.entity.entity_type != &EntityType::PLAYER;
            if capture {
                *self
                    .entity
                    .captured_drops
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Vec::new());
            }

            // Vanilla `die`: nothing drops when the killer's `killedEntity` keeps the body,
            // like a zombie converting a villager.
            let should_drop_loot = perished && dyn_self.should_drop_loot();
            if should_drop_loot {
                self.drop_loot(&*dyn_self, &params);
            }

            // Award experience
            // Vanilla `dropExperience`: players (`isAlwaysExperienceDropper`) always drop theirs.
            let experience = if perished
                && !self.experience_consumed.load(Relaxed)
                && (dyn_self.get_player().is_some()
                    || params.killed_by_player.unwrap_or(false)
                        && world.level_info.load().game_rules.mob_drops
                        && dyn_self.should_drop_experience())
            {
                dyn_self.get_experience_reward(killer)
            } else {
                0
            };
            self.entity.pose.store(EntityPose::Dying);

            // Vanilla `Player.dropEquipment` drops everything through `Inventory.dropAll`
            // instead, without the mob drop chances.
            if should_drop_loot && dyn_self.get_player().is_none() {
                self.drop_equipment(has_player_kill, damage_type, source, cause);
                if let Some(mob) = dyn_self.get_mob() {
                    mob.drop_custom_death_loot();
                }
            }
            if perished && let Some(mob) = dyn_self.get_mob() {
                mob.drop_inventory();
            }

            let experience = if capture {
                let drops = self
                    .entity
                    .captured_drops
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take()
                    .unwrap_or_default();
                let mut death_event =
                    crate::plugin::api::events::entity::entity_death::EntityDeathEvent::new(
                        dyn_self.clone(),
                        damage_type,
                        source.map(|entity| entity.get_entity().entity_id),
                        cause.map(|entity| entity.get_entity().entity_id),
                        i32::try_from(experience).unwrap_or(i32::MAX),
                        drops,
                    );
                if let Some(server) = world.server.upgrade() {
                    server
                        .plugin_manager
                        .fire_blocking(&server, &mut death_event);
                }
                for stack in death_event.drops {
                    self.entity.spawn_at_location(stack);
                }
                u32::try_from(death_event.dropped_exp).unwrap_or(0)
            } else {
                experience
            };
            if experience > 0 {
                ExperienceOrbEntity::spawn(&world, self.entity.pos.load(), experience);
            }
            if perished
                && kill_credit
                    .as_ref()
                    .is_some_and(|killer| killer.get_entity().entity_type == &EntityType::WITHER)
            {
                self.create_wither_rose(&world);
            }

            // Broadcast death message if it's a player and the gamerule is enabled
            self.broadcast_death_message(&*dyn_self, damage_type, source, cause, death_message);

            // The effects stay until the body is removed (`triggerOnDeathMobEffects`).
        }
    }

    /// Vanilla `LivingEntity.triggerOnDeathMobEffects` for `RemovalReason.KILLED`: Oozing,
    /// Weaving and Wind Charged act when the body goes (after the death animation, when a
    /// creeper explodes, or when a dead player respawns, whose respawn then clears them).
    pub fn trigger_on_death_mob_effects(&self) {
        let effects: Vec<_> = self
            .active_effects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .map(|effect| (effect.effect_type, effect.amplifier))
            .collect();
        let damage_type = self.get_last_damage_type().unwrap_or(DamageType::GENERIC);
        for (effect_type, amplifier) in effects {
            if let Some(mob_effect) = crate::entity::effect::get_mob_effect(effect_type) {
                mob_effect.on_mob_death(self, amplifier, &damage_type);
            }
        }
    }

    /// Vanilla `LivingEntity.createWitherRose`: a victim of the wither leaves a wither rose,
    /// planted where it fits when mobs may grief, dropped otherwise.
    fn create_wither_rose(&self, world: &Arc<crate::world::World>) {
        if world.level_info.load().game_rules.mob_griefing {
            let pos = self.entity.block_pos.load();
            let block = &pumpkin_data::Block::WITHER_ROSE;
            let state = pumpkin_data::BlockState::from_id(block.default_state.id);
            let server = world.server.upgrade();
            if world.get_block_state(&pos).is_air()
                && world.block_registry.can_place_at(
                    server.as_deref(),
                    Some(world),
                    world.as_ref(),
                    None,
                    block,
                    state,
                    &pos,
                    None,
                    None,
                )
            {
                world.set_block_state(
                    &pos,
                    block.default_state.id,
                    pumpkin_world::world::BlockFlags::NOTIFY_ALL,
                );
                return;
            }
        }
        self.entity
            .spawn_at_location(ItemStack::new(1, &pumpkin_data::item::Item::WITHER_ROSE));
    }

    /// Vanilla `Mob.dropCustomDeathLoot`: each slot drops with its chance after
    /// `processEquipmentDropChance` (Looting), only when a player killed it or the slot is
    /// preserved.
    fn drop_equipment(
        &self,
        killed_by_player: bool,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) {
        let drop_chances = self
            .equipment_drop_chances
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let slots_to_drop: Vec<EquipmentSlot> = {
            let mut slots: Vec<_> = self.equipment_slots.values().cloned().collect();
            slots.extend([
                EquipmentSlot::MAIN_HAND,
                EquipmentSlot::BODY,
                EquipmentSlot::SADDLE,
            ]);
            slots
        };

        for slot in &slots_to_drop {
            let mut chance = drop_chances
                .get(slot)
                .copied()
                .unwrap_or(DEFAULT_EQUIPMENT_DROP_CHANCE);
            // A chance above 1.0 marks a guaranteed, undamaged drop.
            let preserved = chance > 1.0;
            if chance == 0.0 {
                continue;
            }
            // Vanilla passes the living attacker as the entity whose equipment counts as the
            // victim's (and as the context's this entity).
            if let Some(attacker) = cause.filter(|cause| cause.get_living_entity().is_some()) {
                chance = crate::enchantment::EnchantmentHelper::process_equipment_drop_chance(
                    attacker,
                    damage_type,
                    source,
                    cause,
                    chance,
                );
            }
            if !(killed_by_player || preserved) || rand::random::<f32>() >= chance {
                continue;
            }
            let mut item = self
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .equipment
                .remove(slot)
                .unwrap_or_else(|| ItemStack::EMPTY.clone());
            if item.is_empty() {
                continue;
            }
            if prevents_equipment_drop(&item) {
                continue;
            }
            // Vanilla approximation: Mob.dropCustomDeathLoot applies random
            // damage to dropped equipment using two chained random calls:
            // setDamageValue(maxDamage - random.nextInt(1 + random.nextInt(max(maxDamage - 3, 1))))
            if !preserved && let Some(max_damage) = item.get_max_damage() {
                let mut rng = rand::rng();
                let inner = rng.random_range(0..(max_damage - 3).max(1));
                let outer = rng.random_range(0..=inner);
                item.set_damage((max_damage - outer).max(0));
            }
            // Vanilla `Mob.dropCustomDeathLoot` uses `spawnAtLocation`, which also puts the
            // stack in the death event's drop list while drops are captured.
            self.entity.spawn_at_location(item);
        }
    }

    /// The player's death message after `PlayerDeathEvent`.
    fn fire_player_death_event(
        &self,
        dyn_self: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> PlayerDeathMessage {
        let world = self.entity.world.load();
        let death_message = Self::get_death_message(dyn_self, damage_type, source, cause);
        let Some(player) = dyn_self.get_player() else {
            return PlayerDeathMessage::Message(death_message);
        };
        let (Some(player_arc), Some(server)) = (
            world.get_player_by_uuid(player.gameprofile.id),
            world.server.upgrade(),
        ) else {
            return PlayerDeathMessage::Message(death_message);
        };
        let mut event = crate::plugin::api::events::entity::entity_death::PlayerDeathEvent::new(
            player_arc,
            death_message,
            0,
        );
        event.keep_inventory = world.level_info.load().game_rules.keep_inventory;
        server.plugin_manager.fire_blocking(&server, &mut event);
        if event.cancelled {
            PlayerDeathMessage::Cancelled
        } else {
            PlayerDeathMessage::Message(event.death_message)
        }
    }

    fn broadcast_death_message(
        &self,
        dyn_self: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
        player_death_message: PlayerDeathMessage,
    ) {
        let world = self.entity.world.load();
        let show_death_messages = { world.level_info.load().game_rules.show_death_messages };
        if let PlayerDeathMessage::Message(final_death_message) = player_death_message {
            if let Some(player) = dyn_self.get_player() {
                player.handle_killed(&final_death_message);
            }

            if show_death_messages && let Some(server) = world.server.upgrade() {
                let audience = DeathMessageAudience::of(&world, &dyn_self.get_scoreboard_name());
                for player in server.get_all_players() {
                    if audience.includes(&player.get_scoreboard_name()) {
                        player.send_system_message(&final_death_message);
                    }
                }
            }
        } else if matches!(player_death_message, PlayerDeathMessage::NotAPlayer)
            && show_death_messages
            && [
                &EntityType::WOLF,
                &EntityType::CAT,
                &EntityType::PARROT,
                &EntityType::NAUTILUS,
                &EntityType::ZOMBIE_NAUTILUS,
            ]
            .contains(&self.entity.entity_type)
            && let Some(owner) = dyn_self
                .get_mob()
                .and_then(super::mob::Mob::get_owner_uuid)
                .and_then(|uuid| world.server.upgrade()?.get_player_by_uuid(uuid))
        {
            // Vanilla `TamableAnimal.die`: the owner hears how their pet died, through Paper
            // `TameableDeathMessageEvent`
            let mut message = Self::get_death_message(dyn_self, damage_type, source, cause);
            match world.entity_event(self.entity.entity_id, |pet| {
                crate::plugin::api::events::entity::tameable_death_message::TameableDeathMessageEvent {
                    entity: pet,
                    death_message: message.clone().get_text(),
                    cancelled: false,
                }
            }) {
                Some(event) if event.cancelled => return,
                Some(event) if event.death_message != message.clone().get_text() => {
                    message = TextComponent::text(event.death_message);
                }
                _ => {}
            }
            owner.send_system_message(&message);
            if self.entity.custom_name.load().is_some() {
                tracing::info!(
                    "Named entity {} died: {}",
                    dyn_self.get_display_name().to_pretty_console(),
                    message.to_pretty_console()
                );
            }
        } else if matches!(player_death_message, PlayerDeathMessage::NotAPlayer)
            && self.entity.custom_name.load().is_some()
        {
            let death_message = Self::get_death_message(dyn_self, damage_type, source, cause);
            tracing::info!(
                "Named entity {} died: {}",
                dyn_self.get_display_name().to_pretty_console(),
                death_message.to_pretty_console()
            );
        }
    }

    fn update_death_stats(
        &self,
        dyn_self: &dyn EntityBase,
        cause: Option<&dyn EntityBase>,
        blow: crate::entity::player::advancement::predicate::KillingBlow<'_>,
    ) {
        if dyn_self.get_player().is_some() {
            crate::world::score_criteria::update_scores(
                dyn_self,
                |criterion| criterion == "deathCount",
                |score| score.wrapping_add(1),
            );
        }
        // Vanilla `awardKillScore` on the kill credit: `ENTITY_KILLED_PLAYER` for a player
        // victim, and `PLAYER_KILLED_ENTITY` for a player killer (not killing itself).
        if let Some(killer) = cause {
            let victim_player = dyn_self.get_player();
            if let Some(victim_player) = victim_player {
                victim_player.increment_stat(
                    StatisticCategory::KilledBy,
                    i32::from(killer.get_entity().entity_type.id),
                    1,
                );
            }
            if killer.get_entity().entity_id != self.entity.entity_id {
                if let Some(victim_player) = victim_player {
                    victim_player.trigger_entity_killed_player(killer, blow);
                }
                if let Some(killer_player) = killer.get_player() {
                    crate::world::score_criteria::on_player_kill(killer, dyn_self);
                    killer_player.increment_custom_stat(
                        if victim_player.is_some() {
                            CustomStatistic::PlayerKills
                        } else {
                            CustomStatistic::MobKills
                        },
                        1,
                    );
                    killer_player.trigger_player_killed_entity(dyn_self, blow);
                }
            }
        }
        if let Some(victim_player) = dyn_self.get_player() {
            victim_player.increment_custom_stat(CustomStatistic::Deaths, 1);
            victim_player.set_stat(
                StatisticCategory::Custom,
                CustomStatistic::TimeSinceDeath as i32,
                0,
            );
            victim_player.set_stat(
                StatisticCategory::Custom,
                CustomStatistic::TimeSinceRest as i32,
                0,
            );
        } else if let Some(killer) = blow.attacker.and_then(EntityBase::get_player) {
            // Vanilla `Player.killedEntity`, which a player's own death does not go through.
            killer.increment_stat(
                StatisticCategory::Killed,
                i32::from(self.entity.entity_type.id),
                1,
            );
        }
    }

    fn drop_loot(&self, dyn_self: &dyn EntityBase, params: &LootContextParameters) {
        let mob = dyn_self
            .get_mob()
            .map(crate::entity::mob::Mob::get_mob_entity);
        let key = mob
            .and_then(|mob| {
                mob.death_loot_table
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take()
            })
            .unwrap_or_else(|| {
                format!(
                    "minecraft:entities/{}",
                    self.get_entity().entity_type.resource_name
                )
            });
        let world = self.entity.world.load();
        if let Some(loot_table) = world.get_loot_table(&key) {
            // Vanilla `getLootTableSeed()`: 0 rolls the table's random sequence.
            let seed = mob.map_or(0, |mob| mob.death_loot_table_seed.load(Relaxed));
            // Vanilla `dropFromLootTable` -> `spawnAtLocation`.
            for stack in crate::world::loot::generate_loot_from_handle(&loot_table, seed, params) {
                self.entity.spawn_at_location(stack);
            }
        }
    }

    fn tick_effects(&self) {
        let mut effects_to_remove = Vec::new();
        let mut effects_to_apply = Vec::new();
        let mut effects_downgraded = Vec::new();

        {
            let Ok(mut effects) = self.active_effects.try_lock() else {
                return;
            };
            let mut hidden_effects = self
                .hidden_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let entity_age = self.entity.tick_count.load(Relaxed);
            for effect in effects.values_mut() {
                // Vanilla `MobEffectInstance.tickServer`: nothing left, removed.
                if effect.duration == 0 {
                    effects_to_remove.push(effect.effect_type);
                    continue;
                }

                let tick_duration = if effect.duration == -1 {
                    entity_age
                } else {
                    effect.duration
                };

                if let Some(mob_effect) = crate::entity::effect::get_mob_effect(effect.effect_type)
                    && mob_effect.should_apply_effect_tick(tick_duration, effect.amplifier)
                {
                    effects_to_apply.push((mob_effect, effect.amplifier, effect.effect_type));
                }

                // `tickDownDuration` counts the hidden chain down too.
                if let Some(chain) = hidden_effects.get_mut(effect.effect_type) {
                    for hidden in chain.iter_mut() {
                        if hidden.duration > 0 {
                            hidden.duration -= 1;
                        }
                    }
                    if effect.duration > 0 {
                        effect.duration -= 1;
                    }
                    // `downgradeToHiddenEffect`: the nearest hidden instance takes over.
                    if effect.duration == 0 && !chain.is_empty() {
                        let next = chain.remove(0);
                        effect.duration = next.duration;
                        effect.amplifier = next.amplifier;
                        effect.ambient = next.ambient;
                        effect.show_particles = next.show_particles;
                        effect.show_icon = next.show_icon;
                        effects_downgraded.push(effect.clone());
                    }
                    if chain.is_empty() {
                        hidden_effects.remove(effect.effect_type);
                    }
                } else if effect.duration > 0 {
                    effect.duration -= 1;
                }
                // `hasRemainingDuration`: removed the tick it runs out.
                if effect.duration == 0 {
                    effects_to_remove.push(effect.effect_type);
                }
            }
        }

        // Call the central removal function for each expired effect
        for effect_type in effects_to_remove {
            self.remove_effect(effect_type);
        }
        // Vanilla `onEffectUpdated(effect, true, null)` after a downgrade.
        if !effects_downgraded.is_empty() {
            for effect in effects_downgraded.iter().filter(|e| e.duration != 0) {
                self.on_effect_changed(effect, false, None);
            }
            self.sync_effect_particles();
        }

        for (mob_effect, amplifier, effect_type) in effects_to_apply {
            // Paper `EntityEffectTickEvent`
            if self
                .entity
                .world
                .load()
                .entity_event(self.entity.entity_id, |entity| {
                    crate::plugin::api::events::entity::entity_effect_tick::EntityEffectTickEvent {
                        entity,
                        effect_type: effect_type.minecraft_name.to_string(),
                        amplifier: i32::from(amplifier),
                        cancelled: false,
                    }
                })
                .is_some_and(|event| event.cancelled)
            {
                continue;
            }
            mob_effect.apply_effect_tick(self, amplifier);
        }
    }

    /// Vanilla `checkTotemDeathProtection`: a death protection item (totem of undying) in a hand
    /// is used up instead of dying, unless the damage bypasses invulnerability.
    fn check_totem_death_protection(
        &self,
        caller: &dyn EntityBase,
        damage_type: DamageType,
    ) -> bool {
        if damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_INVULNERABILITY) {
            return false;
        }
        // `InteractionHand.values()`: main hand first
        let Some((hand, mut stack)) = [Hand::Right, Hand::Left].into_iter().find_map(|hand| {
            let stack = self.get_stack_in_hand(caller, hand);
            stack
                .get_data_component::<DeathProtectionImpl>()
                .is_some()
                .then_some((hand, stack))
        }) else {
            return false;
        };

        let mut resurrect_event =
            crate::plugin::api::events::entity::entity_resurrect::EntityResurrectEvent::new(
                self.entity.entity_id,
            );
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut resurrect_event);
        }
        if resurrect_event.cancelled {
            return false;
        }

        let totem = stack.copy_with_count(1);
        stack.decrement(1);
        if stack.item_count == 0 {
            stack = ItemStack::EMPTY.clone();
        }
        if let Some(player) = caller.get_player() {
            player.inventory.set_stack_in_hand(hand, stack.clone());
            let slot = if hand == Hand::Right {
                player.inventory.get_selected_slot() as usize
            } else {
                PlayerInventory::OFF_HAND_SLOT
            };
            player.sync_hand_slot(slot, stack);
            player.increment_stat(StatisticCategory::Used, i32::from(totem.item.id), 1);
            player.trigger_advancement(
                crate::entity::player::advancement::trigger::AdvancementTrigger::UsedTotem {
                    item: crate::entity::player::advancement::trigger::TriggerStack(totem.clone()),
                },
            );
            // `causeUseVibration(ITEM_INTERACT_FINISH)` (the totem's default use effects)
            self.entity.world.load().emit_game_event_with_context(
                pumpkin_data::game_event::GameEvent::ItemInteractFinish.name(),
                self.entity.pos.load(),
                &crate::world::game_event::GameEventContext {
                    source_entity: Some(caller),
                },
            );
        } else if let Some(mob) = caller.get_mob() {
            let slot = if hand == Hand::Right {
                EquipmentSlot::MAIN_HAND
            } else {
                EquipmentSlot::OFF_HAND
            };
            mob.get_mob_entity().set_item_slot(&slot, stack);
        }

        self.set_health(1.0);
        // `DeathProtection.applyEffects`
        if let Some(protection) = totem.get_data_component::<DeathProtectionImpl>() {
            self.apply_consume_effects(caller, &protection.death_effects);
        }
        self.entity.world.load().send_entity_status(
            &self.entity,
            EntityStatus::ProtectedFromDeath,
            ActorEventID::InstantDeath,
        );
        true
    }

    pub fn do_hurt_equipment(&self, damage_type: DamageType, damage: f32, slots: &[EquipmentSlot]) {
        if damage <= 0.0 {
            return;
        }
        let durability_damage = (damage / 4.0).max(1.0) as i32;
        let world = self.entity.world.load();
        for slot in slots {
            let stack = self
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(slot);
            let damage_on_hurt = stack
                .get_data_component::<EquippableImpl>()
                .is_some_and(|equippable| equippable.damage_on_hurt);
            if !damage_on_hurt || !stack.is_damageable() || !stack.can_be_hurt_by(damage_type) {
                continue;
            }
            self.damage_equipped_item(&world, slot, durability_damage);
        }
    }

    /// Damages the item currently equipped in `slot`, or returns false when nothing changed.
    pub fn damage_equipped_item(
        &self,
        world: &crate::world::World,
        slot: &EquipmentSlot,
        amount: i32,
    ) -> bool {
        if amount <= 0 {
            return false;
        }
        if let Some(player) = world.get_player_by_id(self.entity.entity_id) {
            return player.damage_item_in_slot(slot, amount);
        }
        let mut stack = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(slot);
        // Paper `EntityDamageItemEvent` (players use `PlayerItemDamageEvent`)
        let amount = match world.entity_event(self.entity.entity_id, |entity| {
            crate::plugin::api::events::entity::entity_damage_item::EntityDamageItemEvent {
                entity,
                item: stack.clone(),
                damage: amount,
                cancelled: false,
            }
        }) {
            Some(event) if event.cancelled => return false,
            Some(event) => event.damage,
            None => amount,
        };
        let result = stack.damage_item(amount);
        if result == DamageResult::Untouched {
            return false;
        }
        self.entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .put(slot, stack.clone());
        self.send_equipment_changes(&[(slot.clone(), stack)]);
        if result == DamageResult::Broken {
            world.send_entity_status(
                &self.entity,
                super::equipment_break_status(slot),
                ActorEventID::None,
            );
        }
        true
    }

    pub fn held_item(&self, caller: &dyn EntityBase) -> ItemStack {
        if let Some(player) = caller.get_player() {
            return player.inventory.held_item();
        }
        self.held_item_from_equipment()
    }

    pub fn held_item_from_equipment(&self) -> ItemStack {
        let equipment = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        equipment
            .equipment
            .get(&EquipmentSlot::MAIN_HAND)
            .cloned()
            .unwrap_or_else(|| ItemStack::EMPTY.clone())
    }

    pub fn get_stack_in_hand(&self, caller: &dyn EntityBase, hand: Hand) -> ItemStack {
        match hand {
            Hand::Left => self.off_hand_item(caller),
            Hand::Right => self.held_item(caller),
        }
    }

    /// getOffHandStack in source
    pub fn off_hand_item(&self, caller: &dyn EntityBase) -> ItemStack {
        if let Some(player) = caller.get_player() {
            return player.inventory.off_hand_item();
        }
        let Some(slot) = self.equipment_slots.get(&PlayerInventory::OFF_HAND_SLOT) else {
            return ItemStack::EMPTY.clone();
        };
        let equipment = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        equipment
            .equipment
            .get(slot)
            .cloned()
            .unwrap_or_else(|| ItemStack::EMPTY.clone())
    }

    /// Forgotten after 40 ticks.
    pub fn get_last_damage_type(&self) -> Option<DamageType> {
        self.get_last_damage_source()
            .map(|(damage_type, _)| damage_type)
    }

    /// Vanilla `getLastDamageSource`: the last damage type and the entity id of its causing
    /// entity (0 when none), forgotten after 40 ticks.
    pub fn get_last_damage_source(&self) -> Option<(DamageType, i32)> {
        self.get_last_damage_source_within(40)
    }

    /// Vanilla `getLastDamageSource(int)`: `None` once more than `ticks` have passed since the
    /// last damage. The source itself is kept (a longer window still sees it).
    pub fn get_last_damage_source_within(&self, ticks: i64) -> Option<(DamageType, i32)> {
        let stamp = self.last_damage_stamp.load(Ordering::Relaxed);
        if self.entity.world.load().get_world_age() - stamp > ticks {
            return None;
        }
        self.last_damage_type
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .map(|damage_type| (damage_type, self.last_damage_attacker.load(Relaxed)))
    }

    /// The direct entity of [`Self::get_last_damage_source`] (vanilla
    /// `DamageSource.getDirectEntity`), 0 when it had none.
    pub fn get_last_damage_direct_id(&self) -> i32 {
        self.last_damage_direct.load(Relaxed)
    }

    /// Vanilla `LivingEntity.baseTick`: a player whose box leaves the border takes
    /// `damagePerBlock` per block beyond the safe zone, at least 1.
    fn hurt_outside_border(&self, caller: &dyn EntityBase) {
        let world = self.entity.world.load();
        let damage = {
            let border = world
                .worldborder
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if border.is_within_bounds_box(&self.entity.bounding_box.load()) {
                return;
            }
            let pos = self.entity.pos.load();
            let dist = border.get_distance_to_border(pos.x, pos.z) + f64::from(border.buffer);
            let per_block = f64::from(border.damage_per_block);
            if dist >= 0.0 || per_block <= 0.0 {
                return;
            }
            ((-dist * per_block).floor() as i32).max(1)
        };
        caller.damage(caller, damage as f32, DamageType::OUTSIDE_BORDER);
    }

    #[must_use]
    pub fn should_take_drowning_damage(&self) -> bool {
        self.entity.air_supply.load(Relaxed) <= -DROWNING_INTERVAL
    }

    /// The breathing of vanilla `LivingEntity.baseTick`, for players and mobs.
    pub(crate) fn tick_air_supply(&self, caller: &dyn EntityBase) {
        if !self.is_alive() {
            return;
        }
        let entity = &self.entity;
        let current = entity.air_supply.load(Relaxed);
        let max_air = caller.get_max_air_supply();
        let in_water = entity.is_submerged_in_water()
            && entity
                .world
                .load()
                .get_block(&entity.get_eye_pos().to_block_pos())
                != &Block::BUBBLE_COLUMN;
        if !in_water {
            if current < max_air {
                entity.set_air_supply(caller.increase_air_supply(current));
            }
            return;
        }
        // `MobEffectUtil.hasWaterBreathing` and `shouldEffectsRefillAirsupply`.
        let water_breathing = self.has_effect(&StatusEffect::WATER_BREATHING)
            || self.has_effect(&StatusEffect::CONDUIT_POWER);
        let nautilus_breathing = self.has_effect(&StatusEffect::BREATH_OF_THE_NAUTILUS);
        let can_drown = !water_breathing
            && !nautilus_breathing
            && !caller
                .get_mob()
                .is_some_and(crate::entity::mob::Mob::can_breathe_underwater)
            && !caller.get_player().is_some_and(|player| {
                matches!(
                    player.gamemode.load(),
                    GameMode::Creative | GameMode::Spectator
                )
            });
        if can_drown {
            entity.set_air_supply(caller.get_mob().map_or_else(
                || self.decrease_air_supply(current),
                |mob| mob.mob_decrease_air_supply(current),
            ));
            if self.should_take_drowning_damage() {
                entity.set_air_supply(0);
                entity.world.load().send_entity_status(
                    entity,
                    EntityStatus::DrownParticles,
                    ActorEventID::None,
                );
                caller.damage(
                    caller,
                    crate::entity::breath::DROWNING_DAMAGE,
                    DamageType::DROWN,
                );
            }
        } else if current < max_air && (!nautilus_breathing || water_breathing) {
            entity.set_air_supply(caller.increase_air_supply(current));
        }
        // Vanilla `Entity.dismountsUnderwater`.
        if entity.get_vehicle().is_some_and(|vehicle| {
            vehicle
                .get_entity()
                .entity_type
                .has_tag(&tag::EntityType::MINECRAFT_DISMOUNTS_UNDERWATER)
        }) {
            entity.stop_riding();
        }
    }

    /// Vanilla `LivingEntity.decreaseAirSupply`: Respiration may save the air of a tick.
    pub(crate) fn decrease_air_supply(&self, current: i32) -> i32 {
        let oxygen_bonus = self.get_attribute_value(&Attributes::OXYGEN_BONUS);
        if oxygen_bonus <= 0.0 || rand::random::<f64>() < 1.0 / (oxygen_bonus + 1.0) {
            current.wrapping_sub(1)
        } else {
            current
        }
    }

    #[must_use]
    pub fn is_alive(&self) -> bool {
        self.entity.is_alive() && self.health.load() > 0.0
    }

    pub fn can_attack(&self, target: &dyn EntityBase) -> bool {
        if target.get_player().is_some()
            && self.entity.world.load().level_info.load().difficulty == Difficulty::Peaceful
        {
            return false;
        }
        target.can_be_seen_as_enemy()
    }

    /// Vanilla `LivingEntity.isLookingAtMe(target, ...)`: `watcher` faces one of the gaze heights
    /// of this entity, within the cone and with nothing in between.
    #[must_use]
    pub fn is_looking_at_me(
        &self,
        watcher: &Entity,
        cone_size: f64,
        adjust_for_distance: bool,
        block: pumpkin_world::clip::ClipBlock,
        gaze_heights: &[f64],
    ) -> bool {
        const LINE_OF_SIGHT_RANGE: f64 = 128.0;
        let look = watcher.rotation();
        let look =
            Vector3::new(f64::from(look.x), f64::from(look.y), f64::from(look.z)).normalize();
        let pos = self.entity.pos.load();
        let from = watcher.get_eye_pos();
        let world = self.entity.world.load();
        gaze_heights.iter().any(|&gaze_height| {
            let to = Vector3::new(pos.x, gaze_height, pos.z);
            let direction = to - from;
            let distance = direction.length();
            let cone = if adjust_for_distance {
                cone_size / distance
            } else {
                cone_size
            };
            look.dot(&direction.normalize()) > 1.0 - cone
                && distance <= LINE_OF_SIGHT_RANGE
                && world
                    .clip(&pumpkin_world::clip::ClipContext::new(
                        from,
                        to,
                        block,
                        pumpkin_world::clip::ClipFluid::None,
                    ))
                    .is_miss
        })
    }

    /// Vanilla `PLAYER_NOT_WEARING_DISGUISE_ITEM`, negated: a carved pumpkin hides the gaze.
    #[must_use]
    pub fn wears_gaze_disguise(&self) -> bool {
        self.entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&EquipmentSlot::HEAD)
            .item
            .has_tag(&tag::Item::MINECRAFT_GAZE_DISGUISE_EQUIPMENT)
    }

    pub fn reset_state(&self) {
        self.entity.reset_state();

        self.reset_effects_and_attributes();
        for instance in self
            .attributes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values_mut()
        {
            instance.remove_permanent_modifiers();
        }

        // Restore to maximum health for this entity type
        let max_health = self.get_max_health();
        self.set_health(max_health);
        // Clear any absorption
        self.absorption.store(0.0);
        // Send health metadata
        self.entity
            .set_synced_data(tracked_data::living_entity::DATA_HEALTH_ID, max_health);

        self.entity.set_frozen_ticks(0);
        self.set_arrow_count_silent(0);
        self.set_stinger_count(0);

        // Fresh damage cooldown, as on a new vanilla player
        self.hurt_cooldown.store(0, Relaxed);
        self.hurt_time.store(0, Relaxed);
        self.last_damage_taken.store(0f32);

        self.entity.portal_cooldown.store(0, Relaxed);
        *self
            .entity
            .portal_manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;

        // Clear fall/fire state
        self.fall_distance.store(0f32);
        self.reset_current_impulse_context();
        self.death_time.store(0, Relaxed);
        self.entity.extinguish();
        self.entity.fire_ticks.store(0, Relaxed);

        // Clear velocity and movement input to remove persisted momentum
        self.entity.velocity.store(Vector3::default());
        self.entity.velocity_dirty.store(true, SeqCst);
        self.movement_input.store(Vector3::default());
        self.jumping.store(false, Relaxed);

        // If this LivingEntity corresponds to a Player, reset their hunger manager
        let world = self.entity.world.load();
        if let Some(player) = world.get_player_by_id(self.entity.entity_id) {
            player.hunger_manager.restart();
            player
                .spawn_extra_particles_on_fall
                .store(false, Ordering::Relaxed);
        }

        self.dead.store(false, Relaxed);
    }

    pub fn is_player(&self) -> bool {
        let world = self.entity.world.load();
        world.get_player_by_id(self.entity.entity_id).is_some()
    }

    pub fn get_movement(&self) -> Vector3<f64> {
        self.entity.movement.load()
    }

    /// Vanilla `playSecondaryHurtSound`: thorns damage also plays the thorns hit.
    fn play_secondary_hurt_sound(&self, entity: &dyn EntityBase, damage_type: DamageType) {
        if damage_type == DamageType::THORNS && !self.entity.is_silent() {
            let category = if entity.get_player().is_some() {
                SoundCategory::Players
            } else {
                SoundCategory::Hostile
            };
            self.entity.world.load().play_sound(
                Sound::EnchantThornsHit,
                category,
                &self.entity.pos.load(),
            );
        }
    }

    fn death_sound(&self, entity: &dyn EntityBase) -> Sound {
        // Vanilla `Player.getDeathSound`.
        if entity.get_player().is_some() {
            return Sound::EntityPlayerDeath;
        }
        if let Some(sound_source) = entity.get_mob().and_then(|x| x.as_custom_sound())
            && let Some(audio) = sound_source.death_sound()
        {
            return audio;
        }

        Self::death_sound_for_entity(self.entity.entity_type)
    }

    fn hurt_sound(
        &self,
        entity: &dyn EntityBase,
        damage_type: &pumpkin_data::damage::DamageType,
    ) -> Sound {
        // Vanilla Player.getHurtSound: source.type().effects().sound()
        if entity.get_player().is_some() {
            use pumpkin_data::damage::DamageEffects;
            return match damage_type.effects.unwrap_or(DamageEffects::Hurt) {
                DamageEffects::Hurt => Sound::EntityPlayerHurt,
                DamageEffects::Thorns => Sound::EnchantThornsHit,
                DamageEffects::Drowning => Sound::EntityPlayerHurtDrown,
                DamageEffects::Burning => Sound::EntityPlayerHurtOnFire,
                DamageEffects::Poking => Sound::EntityPlayerHurtSweetBerryBush,
                DamageEffects::Freezing => Sound::EntityPlayerHurtFreeze,
            };
        }
        if let Some(sound_source) = entity.get_mob().and_then(|x| x.as_custom_sound())
            && let Some(audio) = sound_source.hurt_sound_for(damage_type)
        {
            return audio;
        }

        Self::hurt_sound_for_entity(self.entity.entity_type)
    }
}

impl LivingEntity {
    #[allow(clippy::too_many_lines)]
    pub fn write_living_nbt(&self, nbt: &mut NbtCompound) {
        // Avoid persisting a lethal fall distance when the entity is dead to prevent death loops
        let fall_distance = if self.dead.load(Relaxed) {
            0.0
        } else {
            self.fall_distance.load()
        };
        nbt.put_double("fall_distance", f64::from(fall_distance));
        nbt.put("Health", NbtTag::Float(self.health.load()));
        nbt.put_short("HurtTime", self.hurt_time.load(Relaxed) as i16);
        nbt.put_short("DeathTime", i16::from(self.death_time.load(Relaxed)));
        nbt.put("AbsorptionAmount", NbtTag::Float(self.absorption.load()));
        nbt.put_list("attributes", pack_attributes(self));
        {
            let icon = self
                .locator_bar_icon
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if icon.has_data() {
                nbt.put("locator_bar_icon", NbtTag::Compound(icon.to_nbt()));
            }
        }
        {
            let effects_vec: Vec<pumpkin_data::potion::Effect> = {
                let effects = self
                    .active_effects
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                effects.values().cloned().collect()
            };
            if !effects_vec.is_empty() {
                // Iterate effects and create Box<[NbtTag]>
                let mut effects_list = Vec::with_capacity(effects_vec.len());
                let hidden_effects = self
                    .hidden_effects
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                for effect in effects_vec {
                    let mut effect_nbt = pumpkin_nbt::compound::NbtCompound::new();
                    effect.write_nbt(&mut effect_nbt);
                    // Vanilla nests the hidden chain: each instance holds the next in
                    // `hidden_effect`, the furthest one innermost.
                    if let Some(chain) = hidden_effects.get(effect.effect_type) {
                        let mut nested: Option<NbtCompound> = None;
                        for hidden in chain.iter().rev() {
                            let mut hidden_nbt = NbtCompound::new();
                            hidden.write_nbt(&mut hidden_nbt);
                            if let Some(inner) = nested.take() {
                                hidden_nbt.put("hidden_effect", NbtTag::Compound(inner));
                            }
                            nested = Some(hidden_nbt);
                        }
                        if let Some(nested) = nested {
                            effect_nbt.put("hidden_effect", NbtTag::Compound(nested));
                        }
                    }
                    effects_list.push(NbtTag::Compound(effect_nbt));
                }
                nbt.put("active_effects", NbtTag::List(effects_list));
            }
        }
        nbt.put_bool("FallFlying", self.entity.is_fall_flying());
        nbt.put_int(
            "current_impulse_context_reset_grace_time",
            self.current_impulse_context_reset_grace_time.load(Relaxed),
        );
        if let Some(impact_pos) = self.current_impulse_impact_pos.load() {
            nbt.put(
                "current_explosion_impact_pos",
                NbtTag::List(vec![
                    impact_pos.x.into(),
                    impact_pos.y.into(),
                    impact_pos.z.into(),
                ]),
            );
        }
        if let Some(player) = self.last_hurt_by_player.load() {
            nbt.put_uuid("last_hurt_by_player", player);
            nbt.put_int(
                "last_hurt_by_player_memory_time",
                self.last_hurt_by_player_memory_time.load(Relaxed),
            );
        }
        if let Some(reference) = self.last_hurt_by_mob.load() {
            nbt.put_uuid("last_hurt_by_mob", reference.uuid);
            nbt.put_int(
                "ticks_since_last_hurt_by_mob",
                self.entity.tick_count.load(Relaxed) - self.get_last_hurt_by_mob_timestamp(),
            );
        }
        let equipment = {
            let guard = self
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut compound = NbtCompound::new();
            for (slot, stack) in &guard.equipment {
                if let Some(item_nbt) = stack.to_nbt() {
                    compound.put(slot.to_name(), NbtTag::Compound(item_nbt));
                }
            }
            compound
        };
        if !equipment.child_tags.is_empty() {
            nbt.put("equipment", NbtTag::Compound(equipment));
        }
    }

    #[expect(clippy::too_many_lines)]
    pub fn read_living_nbt_non_mut(&self, nbt: &NbtCompound) {
        // Load fall distance, but if this entity is currently marked dead ensure we don't restore
        // a lethal fall distance that would immediately re-kill on spawn.
        let fall_distance = nbt
            .get_float("fall_distance")
            .or_else(|| nbt.get_float("FallDistance"))
            .unwrap_or(0.0);
        if self.dead.load(Relaxed) {
            self.fall_distance.store(0.0);
        } else {
            self.fall_distance.store(fall_distance);
        }
        self.hurt_time
            .store(i32::from(nbt.get_short("HurtTime").unwrap_or(0)), Relaxed);

        self.absorption
            .store(nbt.get_float("AbsorptionAmount").unwrap_or(0.0));

        if let Some(icon) = nbt.get_compound("locator_bar_icon") {
            *self
                .locator_bar_icon
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                crate::world::waypoints::LocatorBarIcon::from_nbt(icon);
        }
        if let Some(packed) = nbt.get_list("attributes") {
            apply_attributes(self, packed);
        }

        let mut read_effects = Vec::new();
        let mut read_hidden = FxHashMap::default();
        for effect in nbt.get_list("active_effects").unwrap_or_default() {
            if let NbtTag::Compound(effect_nbt) = effect {
                if let Some(mut effect) = Effect::create_from_nbt(&mut effect_nbt.clone()) {
                    // Vanilla sends saved effects without blending (`placeNewPlayer`).
                    effect.blend = false;
                    let mut chain = Vec::new();
                    let mut nested = effect_nbt.get_compound("hidden_effect").cloned();
                    while let Some(mut hidden_nbt) = nested {
                        nested = hidden_nbt.get_compound("hidden_effect").cloned();
                        match Effect::create_from_nbt(&mut hidden_nbt) {
                            Some(hidden) => chain.push(hidden),
                            None => break,
                        }
                    }
                    if !chain.is_empty() {
                        read_hidden.insert(effect.effect_type, chain);
                    }
                    read_effects.push(effect);
                } else {
                    warn!("Unable to read effect from nbt");
                }
            }
        }
        let mut active_effects = self
            .active_effects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        active_effects.clear();
        for effect in read_effects {
            active_effects.insert(effect.effect_type, effect);
        }
        *self
            .hidden_effects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = read_hidden;
        self.entity
            .set_glowing_from_effect(active_effects.contains_key(&StatusEffect::GLOWING));

        // Vanilla LivingEntity.readAdditionalSaveData defaults to the mob's own max health,
        // not a flat 20; a hoglin (40 max) or iron golem (100 max) with no saved Health would
        // otherwise be silently reset to 20 here.
        self.health.store(
            nbt.get_float("Health")
                .unwrap_or_else(|| self.get_max_health()),
        );
        if let Some(death_time) = nbt.get_short("DeathTime") {
            self.death_time.store(death_time as u8, Relaxed);
        }
        self.entity
            .fall_flying
            .store(nbt.get_bool("FallFlying").unwrap_or(false), Relaxed);
        self.current_impulse_context_reset_grace_time.store(
            nbt.get_int("current_impulse_context_reset_grace_time")
                .unwrap_or(0)
                .max(0),
            Relaxed,
        );
        let impact_pos = nbt
            .get_list("current_explosion_impact_pos")
            .and_then(|list| {
                if list.len() != 3 {
                    return None;
                }
                let x = list[0].extract_double()?;
                let y = list[1].extract_double()?;
                let z = list[2].extract_double()?;
                (x.is_finite() && y.is_finite() && z.is_finite()).then_some(Vector3::new(x, y, z))
            });
        self.current_impulse_impact_pos.store(impact_pos);
        self.last_hurt_by_player
            .store(nbt.get_uuid("last_hurt_by_player"));
        self.last_hurt_by_player_memory_time.store(
            nbt.get_int("last_hurt_by_player_memory_time").unwrap_or(0),
            Relaxed,
        );
        self.last_hurt_by_mob.store(
            nbt.get_uuid("last_hurt_by_mob")
                .map(|uuid| LastHurtByMob { uuid, entity_id: 0 }),
        );
        self.last_hurt_by_mob_timestamp.store(
            self.entity.tick_count.load(Relaxed)
                - nbt.get_int("ticks_since_last_hurt_by_mob").unwrap_or(0),
            Relaxed,
        );

        let mut equipment = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        equipment.clear();
        for (name, tag) in nbt
            .get_compound("equipment")
            .map_or_else(Default::default, |equipment| equipment.child_tags.iter())
        {
            if let Some(slot) = EquipmentSlot::get_from_name(name)
                && let Some(compound) = tag.extract_compound()
                && let Some(stack) = ItemStack::read_item_stack(compound)
            {
                equipment.put(slot, stack);
            }
        }
    }

    /// Calculates damage after armor reduction, mirroring vanilla `LivingEntity.getDamageAfterArmorAbsorb`.
    pub fn get_damage_after_armor_absorb(
        &self,
        caller: &dyn EntityBase,
        damage: f32,
        damage_type: &DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> f32 {
        if damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_ARMOR) {
            return damage;
        }

        self.do_hurt_equipment(
            *damage_type,
            damage,
            caller.hurt_gear_slots(GearDamage::Armor),
        );
        let armor = self.get_attribute_value(&Attributes::ARMOR).floor() as f32;
        let toughness = self.get_attribute_value(&Attributes::ARMOR_TOUGHNESS) as f32;

        // Vanilla `CombatRules.getDamageAfterAbsorb`: the damage source's weapon (the direct
        // attacker's) changes the armor fraction (Breach).
        let weapon = source.and_then(EntityBase::weapon_item);
        let modify = weapon.as_ref().map(|weapon| {
            move |fraction: f32| {
                crate::enchantment::EnchantmentHelper::modify_armor_effectiveness(
                    weapon,
                    fraction,
                    caller,
                    *damage_type,
                    source,
                    cause,
                )
            }
        });
        CombatRules::get_damage_after_absorb(
            damage,
            armor,
            toughness,
            modify.as_ref().map(|modify| modify as &dyn Fn(f32) -> f32),
        )
    }

    /// Calculates damage after magic/resistance/enchantment reduction, mirroring vanilla `LivingEntity.getDamageAfterMagicAbsorb`.
    pub fn get_damage_after_magic_absorb(
        &self,
        mut damage: f32,
        damage_type: &DamageType,
        caller: &dyn EntityBase,
        cause: Option<&dyn EntityBase>,
    ) -> f32 {
        if damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_EFFECTS) {
            return damage;
        }

        // 1. Resistance Effect (evaluated before enchantments)
        if !damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_RESISTANCE)
            && let Some(effect) = self.get_effect(&StatusEffect::RESISTANCE)
        {
            let absorb_value = (i32::from(effect.amplifier) + 1) * 5;
            let absorb = 25 - absorb_value;
            let v = damage * absorb as f32;
            let old_damage = damage;
            damage = (v / 25.0).max(0.0);
            let damage_resisted = old_damage - damage;
            if damage_resisted > 0.0 {
                if let Some(victim_player) = caller.get_player() {
                    victim_player.increment_stat(
                        StatisticCategory::Custom,
                        CustomStatistic::DamageResisted as i32,
                        (damage_resisted * 10.0).round() as i32,
                    );
                } else if let Some(attacker_player) = cause.and_then(|c| c.get_player()) {
                    attacker_player.increment_stat(
                        StatisticCategory::Custom,
                        CustomStatistic::DamageDealtResisted as i32,
                        (damage_resisted * 10.0).round() as i32,
                    );
                }
            }
        }

        if damage <= 0.0 {
            return 0.0;
        }

        // 2. Enchantment Protection
        if damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_ENCHANTMENTS) {
            return damage;
        }

        let epf = crate::enchantment::EnchantmentHelper::damage_protection(
            self,
            caller,
            *damage_type,
            None,
            cause,
        );

        if epf > 0.0 {
            damage = CombatRules::get_damage_after_magic_absorb(damage, epf);
        }

        damage
    }

    #[allow(clippy::too_many_lines)]
    pub fn damage_with_context(
        &self,
        caller: &dyn EntityBase,
        amount: f32,
        damage_type: DamageType,
        position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        let mut amount = amount;

        // Check invulnerability before applying damage
        if self.entity.is_invulnerable_to(&damage_type, cause)
            || crate::enchantment::EnchantmentHelper::is_immune_to_damage(
                self,
                caller,
                damage_type,
                source,
                cause,
            )
        {
            return false;
        }

        if self.health.load() <= 0.0 || self.dead.load(Relaxed) {
            return false; // Dying or dead
        }

        // Like vanilla, negative damage is still a hit, just of zero.
        amount = amount.max(0.0);

        let mut damage_event =
            crate::plugin::api::events::entity::entity_damage::EntityDamageEvent::new(
                self.entity.entity_id,
                damage_type,
                amount,
            )
            .with_source(&self.entity.world.load(), source, cause);
        if let Some(server) = self.entity.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut damage_event);
        }
        if damage_event.cancelled {
            return false;
        }
        amount = damage_event.damage;

        if let Some(damager) = source.or(cause) {
            let mut by_entity_event =
                crate::plugin::api::events::entity::entity_damage_by_entity::EntityDamageByEntityEvent::new(
                    self.entity.entity_id,
                    damager,
                    cause,
                    amount,
                    damage_type,
                )
                .with_entity(&self.entity.world.load());
            if let Some(server) = self.entity.world.load().server.upgrade() {
                server
                    .plugin_manager
                    .fire_blocking(&server, &mut by_entity_event);
            }
            if by_entity_event.cancelled {
                return false;
            }
            amount = by_entity_event.damage;
        } else if position.is_some()
            || matches!(
                damage_type,
                DamageType::CACTUS
                    | DamageType::SWEET_BERRY_BUSH
                    | DamageType::CAMPFIRE
                    | DamageType::HOT_FLOOR
                    | DamageType::STALAGMITE
            )
        {
            let damager_pos = position.map(|p| {
                BlockPos(Vector3::new(
                    p.x.floor() as i32,
                    p.y.floor() as i32,
                    p.z.floor() as i32,
                ))
            });
            let mut by_block_event =
                crate::plugin::api::events::entity::entity_damage_by_block::EntityDamageByBlockEvent {
                    entity_id: self.entity.entity_id,
                    damager_pos,
                    damage: amount,
                    cause: format!("{damage_type:?}"),
                    cancelled: false,
                };
            if let Some(server) = self.entity.world.load().server.upgrade() {
                server
                    .plugin_manager
                    .fire_blocking(&server, &mut by_block_event);
            }
            if by_block_event.cancelled {
                return false;
            }
            amount = by_block_event.damage;
        }

        let world = self.entity.world.load();
        let is_fire_damage = damage_type.has_tag(&tag::DamageType::MINECRAFT_IS_FIRE);

        // Fire damage can be prevented by either game rules or fire resistance
        if is_fire_damage {
            // Check game rule for fire damage (only for players)
            if self.entity.entity_type == &EntityType::PLAYER
                && !world.level_info.load().game_rules.fire_damage
            {
                return false;
            }

            // Check for fire resistance effect
            if self.has_effect(&StatusEffect::FIRE_RESISTANCE)
                && !damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_EFFECTS)
            {
                return false;
            }
        }

        // Vanilla `hurtServer`: a hit wakes a sleeping player (villagers wake in
        // `on_damage_with_context`).
        if let Some(player) = caller.get_player()
            && player.is_sleeping()
        {
            player.wake_up();
        }
        let original_amount = amount;

        // Vanilla `applyItemBlocking`: a raised shield takes its share off before anything else
        let used_item = self
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let blocked_damage =
            self.apply_item_blocking(caller, &world, amount, damage_type, position, source, cause);
        let blocked = blocked_damage.is_some();
        let blocked_damage = blocked_damage.unwrap_or(0.0);
        amount -= blocked_damage;

        // Vanilla parity: entities in FREEZE_HURTS_EXTRA_TYPES take 5x freezing damage.
        if damage_type == DamageType::FREEZE
            && self
                .entity
                .entity_type
                .has_tag(&tag::EntityType::MINECRAFT_FREEZE_HURTS_EXTRA_TYPES)
        {
            amount *= 5.0;
        }

        if damage_type.has_tag(&tag::DamageType::MINECRAFT_DAMAGES_HELMET)
            && !self
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&EquipmentSlot::HEAD)
                .is_empty()
        {
            self.do_hurt_equipment(
                damage_type,
                amount,
                caller.hurt_gear_slots(GearDamage::Helmet),
            );
            amount *= 0.75;
        }
        if amount.is_nan() || amount.is_infinite() {
            amount = f32::MAX;
        }

        // Vanilla `hurtServer` damage cooldown, on the damage before armor: within it only
        // the part above the last hit lands
        let last_damage = self.last_damage_taken.load();
        let max_hurt_cooldown = self.max_hurt_cooldown.load(Relaxed);
        let (incoming, took_full_damage) = if self.hurt_cooldown.load(Relaxed) as f32
            > max_hurt_cooldown as f32 / 2.0
            && !damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_COOLDOWN)
        {
            if amount <= last_damage {
                return false;
            }
            (amount - last_damage, false)
        } else {
            self.hurt_cooldown.store(max_hurt_cooldown, Relaxed);
            // `hurtDuration = 10; hurtTime = hurtDuration`.
            self.hurt_time.store(HURT_DURATION, Relaxed);
            (amount, true)
        };
        self.last_damage_taken.store(amount);

        // Vanilla `actuallyHurt`: armor, then enchantments and effects
        let damage_after_armor =
            self.get_damage_after_armor_absorb(caller, incoming, &damage_type, source, cause);
        let effective_amount = self.get_damage_after_magic_absorb(
            damage_after_armor,
            &damage_type,
            caller,
            cause.or(source),
        );
        // Vanilla `hurtServer`: the hurt sound unless this hit kills (then the death sound)
        let play_sound = took_full_damage;
        let damage_amount = effective_amount.max(0.0);

        // Vanilla: a hit the shield fully took does not count as landed
        let landed = !blocked || amount > 0.0;
        // Record the source once the hit is confirmed.
        if landed {
            *self
                .last_damage_type
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(damage_type);
            self.last_damage_attacker.store(
                cause
                    .or(source)
                    .map_or(0, |attacker| attacker.get_entity().entity_id),
                Relaxed,
            );
            self.last_damage_direct.store(
                source
                    .or(cause)
                    .map_or(0, |direct| direct.get_entity().entity_id),
                Relaxed,
            );
            self.last_damage_stamp.store(world.get_world_age(), Relaxed);
        }

        let Some(server) = world.server.upgrade() else {
            return false;
        };
        if let Some(attacker) = cause.or(source)
            && attacker.get_living_entity().is_some()
            && !damage_type.has_tag(&tag::DamageType::MINECRAFT_NO_ANGER)
            && (damage_type != DamageType::WIND_CHARGE
                || !self
                    .entity
                    .entity_type
                    .has_tag(&tag::EntityType::MINECRAFT_NO_ANGER_FROM_WIND_CHARGE))
        {
            self.set_last_hurt_by_mob(Some(attacker));
        }
        // Vanilla `resolvePlayerResponsibleForDamage`: every accepted hit, even one the
        // absorption or a shield takes; a tame wolf credits its owner.
        if let Some(attacker) = cause.or(source) {
            self.resolve_player_responsible_for_damage(attacker);
        }
        let config = &server.advanced_config.pvp;

        let block_component = if blocked {
            used_item
                .as_ref()
                .and_then(|stack| stack.get_data_component::<BlocksAttacksImpl>())
        } else {
            None
        };
        if took_full_damage {
            if let Some(blocks_attacks) = block_component {
                // `BlocksAttacks.onBlocked` replaces the damage event
                let pos = self.entity.pos.load();
                if let Some(sound) = &blocks_attacks.block_sound {
                    world.play_sound_event_fine(
                        sound,
                        caller.sound_source(),
                        &pos,
                        1.0,
                        0.8 + rand::random::<f32>() * 0.4,
                    );
                }
                world.play_bedrock_level_sound("item.shield.block", &pos, 0);
            } else {
                // Vanilla flashes only for a full hit, not the rest landing within the cooldown
                if config.hurt_animation {
                    let entity_id = self.entity.entity_id;
                    let hurt_yaw = source.map_or(0.0, |source| {
                        let src = source.get_entity().pos.load();
                        let tgt = self.entity.pos.load();
                        (src.z - tgt.z).atan2(src.x - tgt.x).to_degrees() as f32
                            - self.entity.yaw.load()
                    });
                    let hurt_event = SActorEvent {
                        target_runtime_id: VarULong(entity_id as u64),
                        event_id: ActorEventID::Hurt,
                        data: VarInt(0),
                        fire_at_position: None,
                    };
                    let hurt_animation = CHurtAnimation::new(entity_id.into(), hurt_yaw);
                    world.send_to_tracking_players_and_self_editioned(
                        &self.entity,
                        &hurt_animation,
                        &hurt_event,
                    );
                }
                world.broadcast_damage_event(
                    &self.entity,
                    i32::from(damage_type.id),
                    source.map(|e| e.get_entity().entity_id),
                    cause.map(|e| e.get_entity().entity_id),
                    position,
                );
            }
        }

        self.no_action_time.store(0, Relaxed);

        if took_full_damage {
            if !damage_type.has_tag(&tag::DamageType::MINECRAFT_NO_IMPACT) && landed {
                self.entity.mark_hurt();
            }
            // Vanilla knocks back lethal hits too -> `pvp.knockback` turns it off for player hits
            let knockback_allowed =
                config.knockback || cause.or(source).and_then(EntityBase::get_player).is_none();
            if knockback_allowed
                && !damage_type.has_tag(&tag::DamageType::MINECRAFT_NO_KNOCKBACK)
                && landed
            {
                self.deal_default_knockback(caller, position, source, cause, amount);
            }
        }

        if blocked_damage > 0.0
            && blocked_damage < 3.402_823_5e37
            && let Some(player) = caller.get_player()
        {
            player.increment_stat(
                StatisticCategory::Custom,
                CustomStatistic::DamageBlockedByShield as i32,
                (blocked_damage * 10.0).round() as i32,
            );
        }

        // Vanilla parity: actuallyHurt. A mob overriding it (`Wolf` armor) takes the hit before
        // armor and absorption, leaving health and the combat tracker alone.
        let taken_by_mob = caller
            .get_mob()
            .is_some_and(|mob| mob.mob_actually_hurt(damage_type, incoming));
        let original_damage = if taken_by_mob { 0.0 } else { damage_amount };
        let current_abs = self.absorption.load();
        let dmg_to_health = (original_damage - current_abs).max(0.0);
        let absorbed_damage = original_damage - dmg_to_health;

        if absorbed_damage > 0.0 {
            let new_abs = (current_abs - absorbed_damage).max(0.0);
            self.set_absorption(new_abs);

            if absorbed_damage < 3.402_823_5e37
                && let Some(player) = caller.get_player()
            {
                player.increment_stat(
                    StatisticCategory::Custom,
                    CustomStatistic::DamageAbsorbed as i32,
                    (absorbed_damage * 10.0).round() as i32,
                );
            }

            // `Player.actuallyHurt` credits no `DAMAGE_DEALT_ABSORBED` to the attacker.
            if absorbed_damage < 3.402_823_5e37
                && caller.get_player().is_none()
                && let Some(attacker_player) = cause.or(source).and_then(|c| c.get_player())
            {
                attacker_player.increment_stat(
                    StatisticCategory::Custom,
                    CustomStatistic::DamageDealtAbsorbed as i32,
                    (absorbed_damage * 10.0).round() as i32,
                );
            }
        }

        let max_h = self.get_max_health();
        let was_alive = self.health.load() > 0.0 && !self.dead.load(Relaxed);
        let new_health = (self.health.load() - dmg_to_health).clamp(0.0, max_h);

        if dmg_to_health > 0.0 {
            if let Some(player) = caller.get_player() {
                if damage_type.exhaustion > 0.0 {
                    player.add_exhaustion(damage_type.exhaustion);
                }
                if dmg_to_health < 3.402_823_5e37 {
                    player.increment_stat(
                        StatisticCategory::Custom,
                        CustomStatistic::DamageTaken as i32,
                        (dmg_to_health * 10.0).round() as i32,
                    );
                }
            }

            if new_health > 0.0 {
                self.set_health(new_health);
            } else {
                // Defer network sync of `0.0` until `check_totem_death_protection` runs, so a
                // Totem rescue sends `1.0` directly without a spurious `0.0` death packet.
                self.health.store(0.0);
            }
            // Vanilla `LivingEntity.actuallyHurt` / `Player.actuallyHurt`: a hit that reached
            // the health is heard
            world.emit_game_event_with_context(
                pumpkin_data::game_event::GameEvent::EntityDamage.name(),
                self.entity.pos.load(),
                &crate::world::game_event::GameEventContext {
                    source_entity: Some(caller),
                },
            );
        }

        // Vanilla `actuallyHurt`: a hit fully taken by the absorption is not recorded.
        if dmg_to_health > 0.0 {
            let current_tick = world.get_world_age();
            let fall_location = FallLocation::get_current_fall_location(self, &world);
            let fall_distance = self.fall_distance.load();

            {
                let mut tracker = self
                    .combat_tracker
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                tracker.record_damage(
                    current_tick,
                    was_alive,
                    fall_distance,
                    fall_location,
                    damage_type,
                    dmg_to_health,
                    source,
                    cause,
                );
            }
        }

        if new_health <= 0.0 {
            if !self.check_totem_death_protection(caller, damage_type) {
                // The death sound only for a full hit, like the hurt sound.
                if play_sound {
                    self.play_secondary_hurt_sound(caller, damage_type);
                }
                self.on_death(damage_type, source, cause, play_sound);
            }
        } else if play_sound {
            if let Some(mob) = caller.get_mob() {
                mob.reset_ambient_sound_time();
            }
            if !damage_type.has_tag(&tag::DamageType::MINECRAFT_NO_HURT_SOUND) {
                self.make_voice_sound(caller, self.hurt_sound(caller, &damage_type));
            }
            self.play_secondary_hurt_sound(caller, damage_type);
        }

        // Vanilla `MobEffectInstance.onMobHurt` (Infested) for a landed hit.
        if landed {
            let active_effects: Vec<_> = self
                .active_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .values()
                .map(|e| (e.effect_type, e.amplifier))
                .collect();
            for (effect_type, amplifier) in active_effects {
                if let Some(mob_effect) = crate::entity::effect::get_mob_effect(effect_type) {
                    mob_effect.on_mob_hurt(self, amplifier, &damage_type, amount);
                }
            }
        }

        // Vanilla `hurtServer`: `ENTITY_HURT_PLAYER` for a hurt player, then
        // `PLAYER_HURT_ENTITY` for the player behind the damage.
        let attacker_player = cause.or(source).and_then(EntityBase::get_player);
        if caller.get_player().is_some() || attacker_player.is_some() {
            use crate::entity::player::advancement::trigger::{
                AdvancementTrigger, EntityRef, HurtInfo,
            };
            let hurt = HurtInfo {
                damage_type,
                direct: source.and_then(EntityRef::of),
                attacker: cause.or(source).and_then(EntityRef::of),
                dealt: original_amount,
                taken: amount,
                blocked,
            };
            if let Some(player) = caller.get_player() {
                player.trigger_advancement(AdvancementTrigger::EntityHurtPlayer {
                    damage: hurt.clone(),
                });
            }
            if let Some(attacker_player) = attacker_player
                && let Some(entity) = EntityRef::of(caller)
            {
                attacker_player.trigger_advancement(AdvancementTrigger::PlayerHurtEntity {
                    entity,
                    damage: hurt,
                });
            }
        }

        landed
    }

    pub fn damage(&self, caller: &dyn EntityBase, amount: f32, damage_type: DamageType) -> bool {
        self.damage_with_context(caller, amount, damage_type, None, None, None)
    }

    /// Vanilla `LivingEntity.dealDefaultKnockback`.
    // Callers pass the hit point as `position` for projectiles, so the source entity goes first.
    /// Vanilla `applyItemBlocking`: how much of `damage` the raised blocking item takes, `None`
    /// when it doesn't block. A hit without damage can still be blocked (its knockback) when it
    /// comes from a weapon that knocks players back anyway.
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn apply_item_blocking(
        &self,
        caller: &dyn EntityBase,
        world: &crate::world::World,
        damage: f32,
        damage_type: DamageType,
        position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> Option<f32> {
        let stack = self.item_blocking_with()?;
        let blocks_attacks = stack.get_data_component::<BlocksAttacksImpl>()?;
        if blocks_attacks
            .bypassed_by
            .as_ref()
            .is_some_and(|set| set.contains(&damage_type))
        {
            return None;
        }
        if source
            .and_then(|s| {
                s.cast_any()
                    .downcast_ref::<crate::entity::projectile::arrow::ArrowEntity>()
            })
            .is_some_and(|arrow| arrow.pierce_level.load(Relaxed) > 0)
        {
            return None;
        }

        // `getSourcePosition`: the explicit position, else the direct entity's
        let source_pos = position.or_else(|| source.map(|s| s.get_entity().pos.load()));
        let angle = source_pos.map_or(std::f64::consts::PI as f32 as f64, |source_pos| {
            let view = Vector3::rotation_vector(0.0, f64::from(self.entity.head_yaw.load()));
            let to_source = source_pos - self.entity.pos.load();
            let to_source = Vector3::new(to_source.x, 0.0, to_source.z).normalize();
            to_source.dot(&view).acos()
        });
        if damage <= 0.0 {
            return (source
                .and_then(EntityBase::weapon_item)
                .is_some_and(|weapon| {
                    weapon
                        .get_item()
                        .has_tag(&tag::Item::MINECRAFT_KNOCKS_BACK_PLAYERS_EVEN_WITH_ZERO_DAMAGE)
                })
                && blocks_attacks.resolve_blocked_damage(&damage_type, 1.0, angle) > 0.0)
                .then_some(0.0);
        }
        let damage_blocked = blocks_attacks.resolve_blocked_damage(&damage_type, damage, angle);

        // `hurtBlockingItem`: only players wear their shield down
        if let Some(player) = caller.get_player() {
            player.increment_stat(StatisticCategory::Used, i32::from(stack.item.id), 1);
            let item_damage = blocks_attacks.item_damage.apply(damage_blocked);
            if item_damage > 0
                && let Some(hand) = *self
                    .active_hand
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
            {
                let slot = if hand == Hand::Left {
                    EquipmentSlot::OFF_HAND
                } else {
                    EquipmentSlot::MAIN_HAND
                };
                if player.damage_item_in_slot(&slot, item_damage)
                    && player.inventory.get_stack_in_hand(hand).is_empty()
                {
                    self.clear_active_hand();
                }
            }
        }

        if damage_blocked > 0.0
            && !damage_type.has_tag(&tag::DamageType::MINECRAFT_IS_PROJECTILE)
            && let Some(attacker) = source
            && attacker.get_living_entity().is_some()
        {
            self.block_using_item(
                caller,
                world,
                attacker,
                cause,
                damage,
                damage_blocked >= damage,
                &stack,
                blocks_attacks,
            );
        }
        (damage_blocked > 0.0).then_some(damage_blocked)
    }

    /// Vanilla `blockUsingItem`: the attacker reacts, then a player's shield may be disabled.
    #[expect(clippy::too_many_arguments)]
    fn block_using_item(
        &self,
        caller: &dyn EntityBase,
        world: &crate::world::World,
        attacker: &dyn EntityBase,
        cause: Option<&dyn EntityBase>,
        damage: f32,
        fully_blocked: bool,
        stack: &ItemStack,
        blocks_attacks: &BlocksAttacksImpl,
    ) {
        // `blockedByItem`
        let handled = attacker
            .get_mob()
            .is_some_and(|mob| mob.blocked_by_item(caller, fully_blocked));
        if !handled && !fully_blocked {
            // Vanilla `blockedByItem`: `defender.knockback(0.5, defender - attacker)`.
            let attacker_pos = attacker.get_entity().pos.load();
            let pos = self.entity.pos.load();
            self.knockback(
                caller,
                0.5,
                pos.x - attacker_pos.x,
                pos.z - attacker_pos.z,
                Some(attacker),
                cause,
                damage,
            );
        }

        let Some(player) = caller.get_player() else {
            return;
        };
        let disable_seconds = seconds_to_disable_blocking(attacker);
        if disable_seconds <= 0.0 {
            return;
        }
        // `BlocksAttacks.disable`
        let ticks = blocks_attacks.disable_blocking_for_ticks(disable_seconds);
        // Paper `PlayerShieldDisableEvent`
        let ticks = match player.plugin_event(|p| {
            crate::plugin::api::events::player::player_shield_disable::PlayerShieldDisableEvent {
                player: p,
                damager: world.get_entity_by_id(attacker.get_entity().entity_id),
                cooldown: ticks,
                cancelled: false,
            }
        }) {
            Some(event) if event.cancelled => return,
            Some(event) => event.cooldown,
            None => ticks,
        };
        if ticks > 0 {
            player.start_item_cooldown(
                stack,
                crate::entity::player::Player::cooldown_group(stack),
                ticks,
            );
            self.clear_active_hand();
            if let Some(sound) = &blocks_attacks.disabled_sound {
                let pos = self.entity.pos.load();
                world.play_sound_event_fine(
                    sound,
                    caller.sound_source(),
                    &pos,
                    0.8,
                    0.8 + rand::random::<f32>() * 0.4,
                );
                world.play_bedrock_level_sound("item.shield.break", &pos, 0);
            }
        }
    }

    /// Vanilla `LivingEntity.knockback` with the mob override hook.
    #[expect(clippy::too_many_arguments)]
    fn knockback(
        &self,
        caller: &dyn EntityBase,
        strength: f64,
        dx: f64,
        dz: f64,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
        damage: f32,
    ) {
        if caller.get_mob().is_some_and(|mob| {
            mob.mob_knockback(
                strength,
                dx,
                dz,
                cause.or(source).map(EntityBase::get_entity),
                damage,
                false,
            )
        }) {
            return;
        }
        let resistance = self.get_attribute_value(&Attributes::KNOCKBACK_RESISTANCE);
        self.entity.apply_knockback(
            knockback_after_resistance(strength, resistance),
            dx,
            dz,
            source.map(EntityBase::get_entity),
        );
    }

    pub(crate) fn deal_default_knockback(
        &self,
        caller: &dyn EntityBase,
        position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
        damage: f32,
    ) {
        let target_pos = self.entity.pos.load();
        // A projectile pushes along its own flight (`getKnockback` direction)
        let (dx, dz) = if let Some((x, z)) =
            source.and_then(|source| source.hurt_knockback_direction(&self.entity))
        {
            (-x, -z)
        } else {
            source
                .map(|source| source.get_entity().pos.load())
                .or(position)
                .map_or((0.0, 0.0), |pos| {
                    (pos.x - target_pos.x, pos.z - target_pos.z)
                })
        };
        self.knockback(caller, 0.4, dx, dz, source, cause, damage);
    }
}

/// Vanilla `getSecondsToDisableBlocking`: wardens always disable shields, others by weapon.
fn seconds_to_disable_blocking(attacker: &dyn EntityBase) -> f32 {
    if attacker.get_entity().entity_type == &EntityType::WARDEN {
        return 5.0;
    }
    let Some(living) = attacker.get_living_entity() else {
        return 0.0;
    };
    // `getWeaponItem() == getActiveItem()`: spectators have none, a user its item in use.
    let weapon = living.held_item(attacker);
    let spectator = attacker
        .get_player()
        .is_some_and(crate::entity::player::Player::is_spectator);
    let using_other = living
        .item_in_use
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .is_some_and(|used| !used.are_equal(&weapon));
    if spectator || using_other {
        return 0.0;
    }
    weapon
        .get_data_component::<pumpkin_data::data_component_impl::WeaponImpl>()
        .map_or(0.0, |w| w.disable_blocking_for_seconds)
}

impl EntityBase for LivingEntity {
    fn damage_with_context(
        &self,
        caller: &dyn EntityBase,
        amount: f32,
        damage_type: DamageType,
        position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        self.damage_with_context(caller, amount, damage_type, position, source, cause)
    }

    fn tick_in_void(&self, dyn_self: &dyn EntityBase) {
        dyn_self.damage(dyn_self, 4.0, DamageType::OUT_OF_WORLD);
    }

    fn get_gravity(&self) -> f64 {
        self.get_attribute_value(&Attributes::GRAVITY)
    }

    /// Advances the living entity by one tick: base entity tick, movement and
    /// physics while alive (still applied during the 20-tick death animation so
    /// knockback lands), velocity coalescing, status effects, void damage, and
    /// death-animation completion.
    #[allow(clippy::too_many_lines)]
    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        let is_player = self.entity.entity_type == &EntityType::PLAYER;
        // Vanilla `ServerEntity.sendChanges` runs after this tick's travel. Leave
        // `velocity_dirty` / `sync_velocity` for the tracker so knockback sends
        // post-friction motion together with the new position.

        // Vanilla `LivingEntity.onAttributeUpdated(SCALE)`: resize when the attribute moves.
        // Vanilla `sanitizeScale`.
        let max_scale = match self.entity.entity_type {
            entity_type
                if entity_type == &EntityType::HAPPY_GHAST
                    || entity_type == &EntityType::ENDER_DRAGON =>
            {
                1.0
            }
            entity_type if entity_type == &EntityType::SHULKER => 3.0,
            _ => f32::MAX,
        };
        let scale = (self.get_attribute_value(&Attributes::SCALE) as f32).min(max_scale);
        if (self.entity.scale.load() - scale).abs() > f32::EPSILON {
            self.entity.scale.store(scale);
            self.entity.refresh_dimensions();
        }

        let pre_tick_pos = self.entity.last_pos.load();
        // Paper `EntityMoveEvent` compares against the old position and rotation
        let move_from = (!is_player).then(|| {
            (
                self.entity.pos.load(),
                self.entity.yaw.load(),
                self.entity.pitch.load(),
            )
        });
        // Vanilla `LivingEntity.baseTick` starts with `swingState.tick()`.
        self.swing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .tick();
        crate::enchantment::EnchantmentHelper::tick_effects(caller, self);
        self.entity.tick(caller, server);
        self.tick_last_hurt_by_mob();
        if let Some(mob) = caller.get_mob() {
            mob.tick_ambient_sound();
            mob.base_tick();
        } else {
            self.tick_air_supply(caller);
        }
        let arrow_count = self.get_arrow_count();
        if Self::tick_stuck_count(arrow_count, &self.remove_arrow_time) {
            self.set_arrow_count(arrow_count - 1);
        }
        let stinger_count = self.get_stinger_count();
        if Self::tick_stuck_count(stinger_count, &self.remove_stinger_time) {
            self.set_stinger_count(stinger_count - 1);
        }

        self.tick_equipment();

        // Only tick movement if the entity is alive. This prevents a dead "corpse"
        // from continuing to be simulated (accumulating fall_distance/velocity).
        // We allow movement during death animation (20 ticks) so knockback is applied.
        let is_alive = !self.dead.load(Relaxed) && self.health.load() > 0.0;
        let in_death_animation = self.health.load() <= 0.0 && self.death_time.load(Relaxed) < 20;
        if is_alive || in_death_animation {
            let _ = self.current_impulse_context_reset_grace_time.fetch_update(
                Relaxed,
                Relaxed,
                |grace_time| (grace_time > 0).then_some(grace_time - 1),
            );
        }
        if (is_alive || in_death_animation) && !is_player {
            let before_travel_box = self.entity.bounding_box.load();
            if caller.get_mob().is_none_or(|mob| !mob.has_own_ai_step()) {
                self.tick_movement(caller);
            }
            // Vanilla-like order: freeze logic runs after movement/collisions.
            self.entity.tick_frozen(caller);
            if self.auto_spin_attack_ticks.load(Relaxed) > 0 {
                self.auto_spin_attack_ticks.fetch_sub(1, Relaxed);
                self.check_auto_spin_attack(
                    caller,
                    before_travel_box,
                    self.entity.bounding_box.load(),
                );
            }
        } else if is_alive {
            // Vanilla `aiStep`: tiny leftovers stop before travel
            self.entity.check_zero_velo();
            // Vanilla server `travel` for a player, which has no input. Unsent knockback
            // goes out undecayed.
            if !self.entity.sync_velocity.load(Ordering::SeqCst) {
                let old_y = self.entity.velocity.load().y;
                let friction = self.travel(caller);
                let player = caller.get_player();
                if let Some(player) = player {
                    player.tick_push_residual(friction);
                }
                // Vanilla `Player.travel` while flying keeps 0.6 of the old vertical speed
                if player.is_some_and(super::player::Player::is_flying) {
                    let velo = self.entity.velocity.load();
                    self.entity
                        .velocity
                        .store(Vector3::new(velo.x, old_y * 0.6, velo.z));
                }
            }

            let suffocating = self.entity.tick_block_collisions(caller);
            // Vanilla `LivingEntity.isInWall`: sleeping entities are never in a wall.
            if suffocating
                && !caller
                    .get_player()
                    .is_some_and(super::player::Player::is_sleeping)
            {
                caller.damage(caller, 1.0, DamageType::IN_WALL);
            } else {
                self.hurt_outside_border(caller);
            }

            // Players push from `World::tick` once all players ticked
            self.entity.tick_frozen(caller);
            if self.auto_spin_attack_ticks.load(Relaxed) > 0 {
                self.auto_spin_attack_ticks.fetch_sub(1, Relaxed);
                let before_travel_box = BoundingBox::new_from_pos(
                    pre_tick_pos.x,
                    pre_tick_pos.y,
                    pre_tick_pos.z,
                    &self.entity.entity_dimension.load(),
                );
                self.check_auto_spin_attack(
                    caller,
                    before_travel_box,
                    self.entity.bounding_box.load(),
                );
            }
        } else if self.is_auto_spin_attack() {
            self.stop_auto_spin_attack();
        }
        // End of vanilla `aiStep`.
        if let Some(from) = move_from {
            self.fire_entity_move(from);
        }
        let grace = self.current_impulse_context_reset_grace_time.load(Relaxed);
        if grace > 0 {
            self.current_impulse_context_reset_grace_time
                .store(grace - 1, Relaxed);
        }

        // Fetch supporting blocks for players or other entities
        let supporting_pos = caller.get_player().map_or_else(
            || self.entity.get_supporting_block_pos(),
            super::player::Player::get_supporting_block_pos,
        );

        // Vanilla `applyEffectsFromBlocks`: on the ground, `stepOn` of the block at
        // `getOnPosLegacy` (0.2 below, the supporting block for fences, walls and gates).
        if self.entity.is_affected_by_blocks() && self.entity.on_ground.load(Relaxed) {
            let world = self.entity.world.load_full();
            let (pos, ..) = self.entity.get_pos_with_y_offset_from(supporting_pos, 0.2);
            let (block, state) = world.get_block_and_state(&pos);
            world
                .block_registry
                .on_entity_step(block, &world, caller, &pos, state, false);
        }

        let current_block_pos = self.entity.block_pos.load();
        if is_alive && self.last_block_pos.load() != Some(current_block_pos) {
            self.last_block_pos.store(Some(current_block_pos));
            self.on_changed_block(caller, current_block_pos);
        }

        self.tick_effects();

        let remaining_use_ticks = self.item_use_time.load(Ordering::Relaxed);
        if remaining_use_ticks > 0 {
            let item_in_use = self
                .item_in_use
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            if let Some(item) = item_in_use.as_ref() {
                // Vanilla `ServerPlayer.updateUsingItem`: `USING_ITEM` every tick of the use.
                if let Some(player) = caller.get_player() {
                    player.trigger_advancement(
                        crate::entity::player::advancement::trigger::AdvancementTrigger::UsingItem {
                            item: crate::entity::player::advancement::trigger::TriggerStack(
                                item.clone(),
                            ),
                        },
                    );
                }
                server
                    .item_registry
                    .on_use_tick(item, caller, remaining_use_ticks);
            }
        }

        // Vanilla `LivingEntity.updateUsingItem` -> `Consumable.emitParticlesAndSounds`:
        // for players `Player.playSound` skips the eater (its client predicted it).
        {
            let remaining_use_ticks = self.item_use_time.load(Ordering::Relaxed);
            if remaining_use_ticks > 0 {
                let item_in_use = self
                    .item_in_use
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                if let Some(item) = item_in_use
                    && item
                        .get_data_component::<ConsumableImpl>()
                        .is_some_and(|consumable| {
                            consumable.should_emit_particles_and_sounds(remaining_use_ticks)
                        })
                {
                    self.play_consume_sound(caller, &item);
                }
            }
        }

        // Current active item
        if self.item_use_time.load(Ordering::Relaxed) > 0
            && self.item_use_time.fetch_sub(1, Ordering::Relaxed) <= 1
        {
            let item_in_use = self
                .item_in_use
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            if let Some(item) = item_in_use.as_ref() {
                // Vanilla `ServerPlayer.completeUsingItem`: tells the player's client the use
                // finished (entity event 9) before the item is consumed.
                if let Some(player) = caller.get_player() {
                    player.try_send_client_packet(
                        &pumpkin_protocol::java::client::play::CEntityStatus::new(
                            self.entity.entity_id,
                            pumpkin_data::entity::EntityStatus::UseItemComplete as i8,
                        ),
                    );
                }
                // Consume item
                self.on_consume_food(caller, item);

                // Vanilla `Consumable.onConsume`: `emitParticlesAndSounds` (16 particles),
                // then `FoodProperties.onConsume` sounds for food.
                if item.get_data_component::<ConsumableImpl>().is_some() {
                    self.play_consume_sound(caller, item);
                    self.play_food_consume_sounds(caller, item);
                }
                // Vanilla `Consumable.onConsume`
                if let Some(player) = caller.get_player()
                    && item.get_data_component::<ConsumableImpl>().is_some()
                {
                    player.increment_stat(StatisticCategory::Used, i32::from(item.item.id), 1);
                }
                self.apply_consumable_effects(caller, item);

                // Handle potion consumption
                if item
                    .get_data_component::<pumpkin_data::data_component_impl::PotionContentsImpl>()
                    .is_some()
                {
                    let scale = item
                        .get_data_component::<pumpkin_data::data_component_impl::PotionDurationScaleImpl>()
                        .map_or(1.0, |component| component.scale);
                    let effects = crate::item::potion::PotionContents::read_potion_effects(item);
                    crate::item::potion::PotionContents::apply_effects_to(
                        self,
                        effects,
                        scale,
                        crate::item::potion::PotionApplicationSource::Normal,
                        None,
                        None,
                    );
                }

                if let Some(ominous) = item
                    .get_data_component::<pumpkin_data::data_component_impl::OminousBottleAmplifierImpl>()
                {
                    self.add_effect(Effect {
                        effect_type: &StatusEffect::BAD_OMEN,
                        duration: 120_000,
                        amplifier: ominous.amplifier.clamp(0, 4) as u8,
                        ambient: false,
                        show_particles: false,
                        show_icon: true,
                        blend: false,
                    });
                }

                if let Some(stew) = item
                    .get_data_component::<pumpkin_data::data_component_impl::SuspiciousStewEffectsImpl>()
                {
                    for entry in stew.effects.iter() {
                        if let Some(effect_type) = StatusEffect::from_minecraft_name(&entry.effect)
                        {
                            self.add_effect(Effect {
                                effect_type,
                                duration: entry.duration,
                                amplifier: 0,
                                ambient: false,
                                show_particles: true,
                                show_icon: true,
                                blend: false,
                            });
                        }
                    }
                }

                if let Some(player) = caller.get_player() {
                    player.trigger_advancement(
                        crate::entity::player::advancement::trigger::AdvancementTrigger::ConsumeItem {
                            item: crate::entity::player::advancement::trigger::TriggerStack(
                                item.clone(),
                            ),
                        },
                    );

                    // Vanilla `ItemStack.finishUsingItem`: consume one, then apply `use_remainder`.
                    let finish_using = |mut stack: ItemStack| {
                        let stack_count_before_using = stack.item_count;
                        let gamemode = player.gamemode.load();
                        stack.decrement_unless_creative(gamemode, 1);
                        match item.get_data_component::<UseRemainderImpl>() {
                            Some(use_remainder) => use_remainder.convert_into_remainder(
                                stack,
                                stack_count_before_using,
                                gamemode == GameMode::Creative,
                                |mut extra| {
                                    if !player.add_item(&mut extra) && !extra.is_empty() {
                                        player.drop_item(extra);
                                    }
                                },
                            ),
                            None => stack,
                        }
                    };

                    // Prefer modifying the exact stack that matches the consumed item:
                    // 1) selected hotbar (held_item)
                    // 2) off-hand
                    // 3) fallback to active_hand if the above didn't match
                    let mut handled = false;

                    // Check main hand (hotbar selected)
                    let held = player.inventory.held_item();
                    if held.are_items_and_components_equal(item) {
                        player.inventory.set_held_item(finish_using(held));
                        handled = true;
                    }

                    if !handled {
                        // Check off-hand
                        let off_hand = player.inventory.off_hand_item();
                        if off_hand.are_items_and_components_equal(item) {
                            player
                                .inventory
                                .set_stack_in_hand(Hand::Left, finish_using(off_hand));
                            handled = true;
                        }
                    }

                    if !handled {
                        // Use stored active_hand (as a fallback)
                        let active_hand = *self
                            .active_hand
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let hand_to_modify = active_hand.unwrap_or(Hand::Right);
                        let item_stack = self.get_stack_in_hand(caller, hand_to_modify);
                        player
                            .inventory
                            .set_stack_in_hand(hand_to_modify, finish_using(item_stack));
                    }

                    if let Some(cooldown) = item.get_use_cooldown() {
                        let group = cooldown
                            .cooldown_group
                            .clone()
                            .unwrap_or_else(|| item.item.registry_key.to_string());
                        player.start_item_cooldown(item, group, (cooldown.seconds * 20.0) as i32);
                    }
                }

                self.clear_active_hand();
            }
        }

        if self.hurt_time.load(Relaxed) > 0 {
            self.hurt_time.fetch_sub(1, Relaxed);
        }

        // Players count theirs down in `ServerPlayer.tick` (`Player::tick`).
        if caller.get_player().is_none() && self.hurt_cooldown.load(Relaxed) > 0 {
            self.hurt_cooldown.fetch_sub(1, Relaxed);
        }

        if self.last_hurt_by_player_memory_time.load(Relaxed) > 0 {
            self.last_hurt_by_player_memory_time.fetch_sub(1, Relaxed);
        } else {
            self.last_hurt_by_player.store(None);
        }

        self.refresh_dirty_attributes(caller);

        if self.health.load() <= 0.0 {
            if caller
                .get_mob()
                .is_some_and(crate::entity::mob::Mob::mob_tick_death)
            {
                return;
            }
            let time = self
                .death_time
                .fetch_update(Relaxed, Relaxed, |time| Some(time.saturating_add(1)))
                .unwrap_or_else(|time| time)
                .saturating_add(1);
            if self.entity.entity_type == &EntityType::PLAYER {
                // Bedrock keeps a dead remote player actor in its death pose.
                // Remove Java players after the animation so respawn can
                // recreate a live, interactable actor with the same identity.
                if time == 10 {
                    self.entity
                        .world
                        .load()
                        .despawn_dead_java_player_for_bedrock(&self.entity);
                }
                // Players remain part of the world until their client requests a
                // respawn. Removing one here breaks reconnecting while dead.
                return;
            }
            // Vanilla `LivingEntity.tickDeath` sends the POOF (60) particle event
            // once the death animation finished; the death event (3) was already
            // broadcast in `on_death`. Sending it again here would restart the
            // client-side death animation.
            if time >= 20 && !self.entity.removed.swap(true, Ordering::Relaxed) {
                self.entity.world.load().send_entity_status(
                    &self.entity,
                    EntityStatus::Poof,
                    ActorEventID::GroundDust,
                );
                self.trigger_on_death_mob_effects();
                self.entity.remove();
            }
        }
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        Some(self)
    }

    fn is_pushable(&self) -> bool {
        self.can_be_pushed(EntityBase::on_climbable(self))
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}

const LAST_HURT_BY_PLAYER_MEMORY_TIME: i32 = 100;
/// Vanilla grace time `setIgnoreFallDamageFromCurrentImpulse` grants.
const POST_IMPULSE_GRACE_TIME: i32 = 40;
/// Ticks of the hurt animation; the damage cooldown runs twice as long.
const HURT_DURATION: i32 = 10;

pub const SPEED_MODIFIER_SPRINTING_ID: &str = "minecraft:sprinting";
pub const SPEED_MODIFIER_SPRINTING_AMOUNT: f64 = 0.300_000_011_920_928_96;

impl LivingEntity {
    pub fn set_sprinting(&self, is_sprinting: bool) {
        self.entity.set_sprinting(is_sprinting);
        self.update_attribute(&Attributes::MOVEMENT_SPEED, |speed| {
            speed.remove_modifier(SPEED_MODIFIER_SPRINTING_ID);
            if is_sprinting {
                speed.add_or_replace_modifier(Modifier {
                    id: SPEED_MODIFIER_SPRINTING_ID.to_string(),
                    amount: SPEED_MODIFIER_SPRINTING_AMOUNT,
                    operation: ModifierOperation::MultiplyTotal,
                });
            }
        });
        crate::entity::attributes::send_attribute_updates_for_living(
            self,
            vec![Attributes::MOVEMENT_SPEED],
        );
    }

    #[must_use]
    pub fn get_block_speed_factor(&self) -> f32 {
        let efficiency = self.get_attribute_value(&Attributes::MOVEMENT_EFFICIENCY) as f32;
        let super_factor = self.entity.get_block_speed_factor();
        super_factor + efficiency * (1.0 - super_factor)
    }

    /// Vanilla `ItemStack.finishUsingItem` for a mob eating `stack`: the consume sound and
    /// effects, one item used up, and the use remainder once the stack runs out.
    pub(crate) fn mob_finish_using_item(&self, caller: &dyn EntityBase, stack: &mut ItemStack) {
        if stack.get_data_component::<ConsumableImpl>().is_some() {
            self.play_consume_sound(caller, stack);
            self.play_food_consume_sounds(caller, stack);
        }
        self.apply_consumable_effects(caller, stack);
        let remainder = stack
            .get_data_component::<UseRemainderImpl>()
            .and_then(|remainder| remainder.remainder.clone());
        stack.item_count = stack.item_count.saturating_sub(1);
        if stack.is_empty()
            && let Some(remainder) = remainder
        {
            *stack = remainder;
        }
    }

    fn play_consume_sound(&self, caller: &dyn EntityBase, item: &ItemStack) {
        let Some(consumable) = item.get_data_component::<ConsumableImpl>() else {
            return;
        };
        if self.entity.is_silent() {
            return;
        }
        let mut rng = rand::rng();
        let (volume, pitch) = if consumable.animation == ConsumeAnimation::Drink {
            (0.5, 0.9 + rng.random::<f32>() * 0.1)
        } else {
            (
                if rng.random::<bool>() { 0.5 } else { 1.0 },
                0.2f32.mul_add(rng.random::<f32>() - rng.random::<f32>(), 1.0),
            )
        };
        // 26.4 `Consumable.getConsumingSound`: the mob override, else the optional sound.
        match caller.get_mob().and_then(|mob| mob.mob_consume_sound(item)) {
            Some(sound) => caller.play_entity_sound(sound, volume, pitch),
            None => {
                if let Some(sound_event) = &consumable.sound_event {
                    self.play_entity_sound_event(caller, sound_event, volume, pitch);
                }
            }
        }
    }

    /// Vanilla `Entity.playSound`; `Player.playSound` skips the player itself, whose client plays
    /// the sound already.
    fn play_entity_sound_event(
        &self,
        caller: &dyn EntityBase,
        sound: &pumpkin_data::data_component_impl::IdOr<
            pumpkin_data::data_component_impl::SoundEvent,
        >,
        volume: f32,
        pitch: f32,
    ) {
        if self.entity.is_silent() {
            return;
        }
        let world = self.entity.world.load();
        let pos = self.entity.pos.load();
        let category = caller.sound_source();
        if let Some(player) = caller.get_player() {
            let packet = pumpkin_protocol::java::client::play::CSoundEffect::new(
                pumpkin_protocol::codec::data_component::data_to_proto_sound(sound),
                category,
                &pos,
                volume,
                pitch,
                rand::rng().random::<i64>(),
            );
            world.broadcast_packet_except(&[player.gameprofile.id], &packet);
        } else {
            world.play_sound_event_fine(sound, category, &pos, volume, pitch);
        }
    }

    /// Vanilla `FoodProperties.onConsume`: the consume sound again (pitch
    /// `triangle(1.0, 0.4)`) and, for players, the burp.
    fn play_food_consume_sounds(&self, caller: &dyn EntityBase, item: &ItemStack) {
        let Some(consumable) = item.get_data_component::<ConsumableImpl>() else {
            return;
        };
        if item.get_data_component::<FoodImpl>().is_none() {
            return;
        }
        let mut rng = rand::rng();
        if let Some(sound_event) = &consumable.sound_event {
            let pitch = 0.4f32.mul_add(rng.random::<f32>() - rng.random::<f32>(), 1.0);
            self.play_entity_sound_event(caller, sound_event, 1.0, pitch);
        }
        if caller.get_player().is_some() {
            let pitch = 0.9 + rng.random::<f32>() * 0.1;
            caller.play_entity_sound(Sound::EntityPlayerBurp, 0.5, pitch);
        }
    }

    /// Vanilla `FoodProperties.onConsume` for a player: the food is eaten. The eat and burp
    /// sounds are played with the other consume sounds (`play_food_consume_sounds`).
    fn on_consume_food(&self, caller: &dyn EntityBase, item: &ItemStack) {
        let Some(food) = item.get_data_component::<FoodImpl>() else {
            return;
        };
        if let Some(player) = caller.get_player() {
            player
                .hunger_manager
                .eat(player, food.nutrition as u8, food.saturation);
            self.entity
                .world
                .load()
                .play_bedrock_level_sound("burp", &self.entity.pos.load(), -1);
        }
    }

    /// Applies data-driven `apply_effects` consume effects after an item completes use.
    /// Vanilla: `Consumable.onConsume` invokes every configured effect server-side.
    fn apply_consumable_effects(&self, caller: &dyn EntityBase, item: &ItemStack) {
        let Some(consumable) = item.get_data_component::<ConsumableImpl>() else {
            return;
        };
        self.apply_consume_effects(caller, &consumable.effects);
        // Vanilla `Consumable.onConsume`: drinking or eating is heard
        let event = if consumable.animation == ConsumeAnimation::Drink {
            pumpkin_data::game_event::GameEvent::Drink
        } else {
            pumpkin_data::game_event::GameEvent::Eat
        };
        self.entity.world.load().emit_game_event_with_context(
            event.name(),
            self.entity.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(caller),
            },
        );
    }

    /// Vanilla `ConsumeEffect.apply` for each effect, from a consumable or death protection.
    fn apply_consume_effects(&self, caller: &dyn EntityBase, effects: &[ConsumeEffect]) {
        for consume_effect in effects {
            match consume_effect {
                ConsumeEffect::ApplyEffects((effects, probability)) => {
                    if !consume_effect_probability_applies(*probability, rand::random()) {
                        continue;
                    }

                    for effect in effects.iter() {
                        let Some(effect_type) =
                            StatusEffect::from_minecraft_name(&effect.effect_id)
                        else {
                            continue;
                        };
                        let Ok(amplifier) = u8::try_from(effect.amplifier) else {
                            continue;
                        };

                        self.add_effect(Effect {
                            effect_type,
                            duration: effect.duration,
                            amplifier,
                            ambient: effect.ambient,
                            show_particles: effect.show_particles,
                            show_icon: effect.show_icon,
                            blend: false,
                        });
                    }
                }
                ConsumeEffect::ClearAllEffects => {
                    self.reset_effects_and_attributes();
                }
                ConsumeEffect::RemoveEffects(idset) => {
                    if let pumpkin_data::data_component_impl::IDSet::IDs(ids) = idset {
                        for effect_type in ids.iter() {
                            self.remove_effect(effect_type);
                        }
                    }
                }
                ConsumeEffect::TeleportRandomly(diameter, directional_particles) => {
                    // Java Edition dismounts the consumer before random teleport attempts.
                    if let Some(vehicle) = caller.get_entity().get_vehicle() {
                        vehicle
                            .get_entity()
                            .remove_passenger_sync(caller.get_entity().entity_id);
                        if caller.get_entity().has_vehicle() {
                            continue;
                        }
                    }

                    let center = self.entity.pos.load();
                    let Some(pos) = self.find_random_teleport_target(*diameter) else {
                        continue;
                    };
                    let (yaw, pitch) = (self.entity.yaw.load(), self.entity.pitch.load());
                    let world = self.entity.world.load_full();
                    caller.teleport(pos, Some(yaw), Some(pitch), world.clone());

                    let destination = self.entity.pos.load();
                    if destination != center {
                        // Vanilla broadcasts entity event 46 (teleport particles) on success.
                        world.send_entity_status(
                            &self.entity,
                            EntityStatus::Teleport,
                            ActorEventID::None,
                        );
                        world.emit_game_event_by(caller, "teleport", center);
                        // `TeleportRandomlyConsumeEffect.apply`: foxes have their own sound.
                        let (sound, category) = if self.entity.entity_type == &EntityType::FOX {
                            (Sound::EntityFoxTeleport, SoundCategory::Neutral)
                        } else {
                            (Sound::ItemChorusFruitTeleport, SoundCategory::Players)
                        };
                        if !self.entity.is_silent() {
                            world.play_sound(sound, category, &destination);
                        }
                        if *directional_particles {
                            // Level event 2017 from the old block toward the new one,
                            // `BlockUtil.clampedPackDifferenceInPosition(from, to, 127, 127, 127)`.
                            let from = center.to_block_pos();
                            let to = destination.to_block_pos();
                            let pack = |a: i32, b: i32| ((b - a).clamp(-127, 127) + 127) & 255;
                            let data = (pack(from.0.x, to.0.x) << 16)
                                | (pack(from.0.y, to.0.y) << 8)
                                | pack(from.0.z, to.0.z);
                            world.sync_world_event(
                                pumpkin_data::world::WorldEvent::ParticlesConsumeEffectTeleport,
                                from,
                                data,
                            );
                        }
                        self.fall_distance.store(0.0);
                        self.reset_current_impulse_context();
                    }
                }
                ConsumeEffect::PlaySound(sound) => {
                    if let pumpkin_data::data_component_impl::IdOr::Id(sound) = sound {
                        self.entity.world.load().play_sound(
                            *sound,
                            SoundCategory::Neutral,
                            &self.entity.pos.load(),
                        );
                    }
                }
            }
        }
    }

    /// Teleports to the first standable block at or below the target, when the spot is free.
    pub fn random_teleport(
        &self,
        caller: &dyn EntityBase,
        target: Vector3<f64>,
        show_particles: bool,
        is_invalid: impl Fn(&pumpkin_data::Block) -> bool,
    ) -> bool {
        let entity = &self.entity;
        let world = entity.world.load_full();
        let (x, z) = world
            .worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clamp_to_bound(target.x, target.z);
        let block_x = x.floor() as i32;
        let block_z = z.floor() as i32;
        let min_y = world.dimension.min_y;
        let mut block_y = target.y.floor() as i32;
        let column_pos = BlockPos::new(
            block_x,
            block_y.clamp(min_y, min_y + world.dimension.height - 1),
            block_z,
        );
        if !world.is_loaded(&column_pos) {
            return false;
        }

        // Walks down to the first block an entity can stand on, keeping the fractional Y.
        let mut y = target.y;
        let ground = loop {
            if block_y <= min_y {
                return false;
            }
            block_y -= 1;
            let block = world.get_block(&BlockPos::new(block_x, block_y, block_z));
            if block.has_tag(&tag::Block::MINECRAFT_ENTITIES_CAN_TELEPORT_TO) {
                break block;
            }
            y -= 1.0;
        };
        if is_invalid(ground) {
            return false;
        }
        let bounding_box = BoundingBox::new_from_pos(x, y, z, &entity.entity_dimension.load());
        if !world.no_collision_at(x, z, bounding_box)
            || world.contains_any_liquid(bounding_box)
            || BlockPos::iterate(bounding_box.min_block_pos(), bounding_box.max_block_pos())
                .any(|pos| is_invalid(world.get_block(&pos)))
        {
            return false;
        }
        if caller
            .get_mob()
            .is_some_and(|mob| !mob.can_randomly_teleport_to(x, y, z))
        {
            return false;
        }

        let new_pos = Vector3::new(x, y, z);
        if let Some(server) = world.server.upgrade() {
            let mut event =
                crate::plugin::api::events::entity::entity_teleport::EntityTeleportEvent::new(
                    entity.entity_id,
                    entity.pos.load(),
                    new_pos,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return false;
            }
        }
        entity.teleport(new_pos, None, None, &world);
        if show_particles {
            world.send_entity_status(entity, EntityStatus::Teleport, ActorEventID::None);
        }
        if let Some(mob) = caller.get_mob() {
            mob.get_mob_entity().steered().navigator().stop();
        }
        true
    }

    fn find_random_teleport_target(&self, diameter: f32) -> Option<Vector3<f64>> {
        let center = self.entity.pos.load();
        let world = self.entity.world.load();
        let bottom_y = world.get_bottom_y();
        let top_y = world.get_top_y();
        let dimensions = self.entity.entity_dimension.load();
        let mut rng = rand::rng();

        'attempts: for _ in 0..Self::RANDOM_TELEPORT_ATTEMPTS {
            let target_x = random_teleport_coordinate(center.x, diameter, rng.random());
            let target_z = random_teleport_coordinate(center.z, diameter, rng.random());
            let sampled_y = random_teleport_coordinate(center.y, diameter, rng.random())
                .clamp(f64::from(bottom_y + 1), f64::from(top_y));
            let mut block_y = sampled_y.floor() as i32;
            let block_x = target_x.floor() as i32;
            let block_z = target_z.floor() as i32;

            loop {
                if block_y <= bottom_y {
                    continue 'attempts;
                }

                let below = BlockPos::new(block_x, block_y - 1, block_z);
                let Some(below_state) = world.get_block_state_if_loaded(&below) else {
                    continue 'attempts;
                };
                if below_state.is_solid() {
                    break;
                }
                block_y -= 1;
            }

            let target = Vector3::new(target_x, f64::from(block_y), target_z);
            let bounding_box = BoundingBox::new_from_pos(target.x, target.y, target.z, &dimensions);

            for block_pos in
                BlockPos::iterate(bounding_box.min_block_pos(), bounding_box.max_block_pos())
            {
                if world.get_block_state_if_loaded(&block_pos).is_none()
                    || world.get_fluid(&block_pos).id != Fluid::EMPTY.id
                {
                    continue 'attempts;
                }
            }

            if world.is_space_empty(bounding_box) {
                return Some(target);
            }
        }

        None
    }

    /// Mirrors vanilla `LivingEntity.getVisibilityPercent`.
    #[must_use]
    pub fn visibility_percent(&self, targeting_entity_type: Option<&'static EntityType>) -> f64 {
        use pumpkin_data::data_component_impl::{IDSet, MobVisibilityImpl};

        let mut percent = 1.0;
        if self.entity.is_sneaking() {
            percent *= 0.8;
        }
        let equipment = self
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self
            .entity
            .invisible
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            let worn = [
                EquipmentSlot::HEAD,
                EquipmentSlot::CHEST,
                EquipmentSlot::LEGS,
                EquipmentSlot::FEET,
            ]
            .iter()
            .filter(|slot| !equipment.get(slot).is_empty())
            .count();
            // Clamped in f32 like vanilla's `0.1F`.
            let cover = (worn as f32 / 4.0).max(0.1);
            percent *= 0.7 * f64::from(cover);
        }
        if let Some(target_type) = targeting_entity_type {
            for slot in [
                EquipmentSlot::MAIN_HAND,
                EquipmentSlot::OFF_HAND,
                EquipmentSlot::FEET,
                EquipmentSlot::LEGS,
                EquipmentSlot::CHEST,
                EquipmentSlot::HEAD,
                EquipmentSlot::BODY,
                EquipmentSlot::SADDLE,
            ] {
                let stack = equipment.get(&slot);
                if let Some(mob_visibility) = stack.get_data_component::<MobVisibilityImpl>()
                    && let Some(equippable) = stack.get_data_component::<EquippableImpl>()
                    && *equippable.slot == slot
                {
                    let matches_target = match &mob_visibility.targeting_entity_types {
                        IDSet::Tag(tag) => target_type.is_tagged_with(tag).unwrap_or(false),
                        IDSet::IDs(ids) => ids.iter().any(|id| id.id == target_type.id),
                    };
                    if matches_target {
                        percent *= f64::from(mob_visibility.visibility);
                    }
                }
            }
        }
        percent.clamp(0.0, 10.0)
    }
}

fn random_teleport_coordinate(center: f64, diameter: f32, random: f64) -> f64 {
    center + (random - 0.5) * f64::from(diameter)
}

pub(crate) fn attributes_by_id(id: u8) -> Option<&'static Attributes> {
    Attributes::ALL.iter().find(|attr| attr.id == id)
}

fn push_unique_attribute(touched: &mut Vec<Attributes>, attr: &Attributes) {
    if !touched.iter().any(|existing| existing.id == attr.id) {
        touched.push(attr.clone());
    }
}

/// Vanilla `EquipmentSlot.getSerializedName`.
pub(crate) fn equipment_slot_name(slot: &EquipmentSlot) -> &str {
    match slot {
        EquipmentSlot::MainHand(d)
        | EquipmentSlot::OffHand(d)
        | EquipmentSlot::Feet(d)
        | EquipmentSlot::Legs(d)
        | EquipmentSlot::Chest(d)
        | EquipmentSlot::Head(d)
        | EquipmentSlot::Body(d)
        | EquipmentSlot::Saddle(d) => &d.name,
    }
}

pub(crate) const fn attribute_modifier_slot_matches(
    modifier_slot: &AttributeModifierSlot,
    equipment_slot: &EquipmentSlot,
) -> bool {
    match modifier_slot {
        AttributeModifierSlot::Any => true,
        AttributeModifierSlot::MainHand => matches!(equipment_slot, EquipmentSlot::MainHand(_)),
        AttributeModifierSlot::OffHand => matches!(equipment_slot, EquipmentSlot::OffHand(_)),
        AttributeModifierSlot::Hand => {
            matches!(
                equipment_slot,
                EquipmentSlot::MainHand(_) | EquipmentSlot::OffHand(_)
            )
        }
        AttributeModifierSlot::Feet => matches!(equipment_slot, EquipmentSlot::Feet(_)),
        AttributeModifierSlot::Legs => matches!(equipment_slot, EquipmentSlot::Legs(_)),
        AttributeModifierSlot::Chest => matches!(equipment_slot, EquipmentSlot::Chest(_)),
        AttributeModifierSlot::Head => matches!(equipment_slot, EquipmentSlot::Head(_)),
        AttributeModifierSlot::Armor => matches!(
            equipment_slot,
            EquipmentSlot::Feet(_)
                | EquipmentSlot::Legs(_)
                | EquipmentSlot::Chest(_)
                | EquipmentSlot::Head(_)
        ),
        AttributeModifierSlot::Body => matches!(equipment_slot, EquipmentSlot::Body(_)),
        AttributeModifierSlot::Saddle => matches!(equipment_slot, EquipmentSlot::Saddle(_)),
    }
}

/// Mirrors vanilla's strict `random < probability` consume-effect gate.
const fn consume_effect_probability_applies(probability: f32, random: f32) -> bool {
    random < probability
}

/// Vanilla `MobEffectInstance.isShorterDurationThan`: -1 is infinite.
const fn effect_is_shorter(effect: &Effect, other: &Effect) -> bool {
    effect.duration != -1 && (effect.duration < other.duration || other.duration == -1)
}

/// Vanilla `MobEffectInstance.update` on `chain[index]`, whose hidden chain is the entries
/// after it (nearest first). Returns whether `chain[index]` changed.
fn update_effect_chain(chain: &mut Vec<Effect>, index: usize, other: &Effect) -> bool {
    let mut changed = false;
    if other.amplifier > chain[index].amplifier {
        if effect_is_shorter(other, &chain[index]) {
            // The weaker but longer instance is kept as the nearest hidden one.
            let taken_over = chain[index].clone();
            chain.insert(index + 1, taken_over);
        }
        chain[index].amplifier = other.amplifier;
        chain[index].duration = other.duration;
        changed = true;
    } else if effect_is_shorter(&chain[index], other) {
        if other.amplifier == chain[index].amplifier {
            chain[index].duration = other.duration;
            changed = true;
        } else if index + 1 == chain.len() {
            chain.push(other.clone());
        } else {
            update_effect_chain(chain, index + 1, other);
        }
    }
    if (!other.ambient && chain[index].ambient) || changed {
        chain[index].ambient = other.ambient;
        changed = true;
    }
    if other.show_particles != chain[index].show_particles {
        chain[index].show_particles = other.show_particles;
        changed = true;
    }
    if other.show_icon != chain[index].show_icon {
        chain[index].show_icon = other.show_icon;
        changed = true;
    }
    changed
}

#[cfg(test)]
mod consumable_effect_tests {
    use super::{consume_effect_probability_applies, random_teleport_coordinate};

    #[test]
    fn consumable_effect_probability_matches_vanilla_strict_threshold() {
        assert!(!consume_effect_probability_applies(0.0, 0.0));
        assert!(consume_effect_probability_applies(1.0, 0.999));
        assert!(consume_effect_probability_applies(0.5, 0.499));
        assert!(!consume_effect_probability_applies(0.5, 0.5));
    }

    #[test]
    fn random_teleport_coordinate_uses_full_diameter() {
        assert_eq!(random_teleport_coordinate(10.0, 16.0, 0.0), 2.0);
        assert_eq!(random_teleport_coordinate(10.0, 16.0, 0.5), 10.0);
        assert_eq!(random_teleport_coordinate(10.0, 16.0, 1.0), 18.0);
    }
}
pub(crate) fn prevents_armor_change(stack: &ItemStack) -> bool {
    stack
        .get_data_component::<EnchantmentsImpl>()
        .is_some_and(|enchantments| {
            enchantments
                .enchantment
                .iter()
                .any(|(enchantment, level)| *level > 0 && enchantment.effects.prevent_armor_change)
        })
}

pub(crate) fn prevents_equipment_drop(stack: &ItemStack) -> bool {
    stack
        .get_data_component::<EnchantmentsImpl>()
        .is_some_and(|enchantments| {
            enchantments.enchantment.iter().any(|(enchantment, level)| {
                *level > 0 && enchantment.effects.prevent_equipment_drop
            })
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn effect_update_hides_the_longer_weaker_instance() {
        use super::update_effect_chain;
        use pumpkin_data::effect::StatusEffect;
        use pumpkin_data::potion::Effect;
        let make = |amplifier: u8, duration: i32| Effect {
            effect_type: &StatusEffect::SPEED,
            duration,
            amplifier,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: false,
        };
        // Speed I for 600, then Speed II for 200: II runs, I waits underneath.
        let mut chain = vec![make(0, 600)];
        assert!(update_effect_chain(&mut chain, 0, &make(1, 200)));
        assert_eq!((chain[0].amplifier, chain[0].duration), (1, 200));
        assert_eq!((chain[1].amplifier, chain[1].duration), (0, 600));
        // A weaker, longer one is filed further down without changing the running one.
        assert!(!update_effect_chain(&mut chain, 0, &make(0, 900)));
        assert_eq!(chain.len(), 2);
        assert_eq!(chain[1].duration, 900);
        // A weaker, shorter one does nothing.
        assert!(!update_effect_chain(&mut chain, 0, &make(0, 10)));
        assert_eq!(chain.len(), 2);
    }

    use super::*;

    // ── bypasses_armor_durability ─────────────────────────────────────

    /// Every member of `minecraft:bypasses_armor` (1.21.11) must return `true`.
    #[test]
    fn bypasses_armor_durability_returns_true_for_tag_members() {
        // Exact contents of the minecraft:bypasses_armor tag in 1.21.11.
        let bypassing: &[DamageType] = &[
            DamageType::ON_FIRE,
            DamageType::IN_WALL,
            DamageType::CRAMMING,
            DamageType::DROWN,
            DamageType::FLY_INTO_WALL,
            DamageType::GENERIC,
            DamageType::WITHER,
            DamageType::DRAGON_BREATH,
            DamageType::STARVE,
            DamageType::FALL,
            DamageType::ENDER_PEARL,
            DamageType::FREEZE,
            DamageType::STALAGMITE,
            DamageType::MAGIC,
            DamageType::INDIRECT_MAGIC,
            DamageType::OUT_OF_WORLD,
            DamageType::GENERIC_KILL,
            DamageType::SONIC_BOOM,
            DamageType::OUTSIDE_BORDER,
        ];
        for dt in bypassing {
            assert!(
                dt.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_ARMOR),
                "{} should bypass armor durability",
                dt.message_id
            );
        }
    }

    /// Physical/combat damage types must NOT bypass armor durability.
    #[test]
    fn bypasses_armor_durability_returns_false_for_physical_sources() {
        let physical: &[DamageType] = &[
            DamageType::MOB_ATTACK,
            DamageType::PLAYER_ATTACK,
            DamageType::ARROW,
            DamageType::CACTUS,
            DamageType::SWEET_BERRY_BUSH,
            DamageType::LAVA,
            DamageType::EXPLOSION,
            DamageType::PLAYER_EXPLOSION,
            DamageType::LIGHTNING_BOLT,
            DamageType::FIREBALL,
            DamageType::THORNS,
            DamageType::TRIDENT,
        ];
        for dt in physical {
            assert!(
                !dt.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_ARMOR),
                "{} should NOT bypass armor durability",
                dt.message_id
            );
        }
    }

    #[test]
    fn hurt_sound_for_entity_uses_zombie_family_sounds() {
        let cases = [
            (&EntityType::ZOMBIE, Sound::EntityZombieHurt),
            (&EntityType::DROWNED, Sound::EntityDrownedHurt),
            (&EntityType::HUSK, Sound::EntityHuskHurt),
            (
                &EntityType::ZOMBIE_VILLAGER,
                Sound::EntityZombieVillagerHurt,
            ),
        ];

        for (entity_type, expected) in cases {
            assert_eq!(LivingEntity::hurt_sound_for_entity(entity_type), expected);
        }
    }

    #[test]
    fn hurt_sound_for_entity_uses_enderman_hurt_sound() {
        assert_eq!(
            LivingEntity::hurt_sound_for_entity(&EntityType::ENDERMAN),
            Sound::EntityEndermanHurt
        );
    }

    #[test]
    fn hurt_sound_for_entity_uses_skeleton_family_sounds() {
        let cases = [
            (&EntityType::SKELETON, Sound::EntitySkeletonHurt),
            (&EntityType::BOGGED, Sound::EntityBoggedHurt),
            (&EntityType::PARCHED, Sound::EntityParchedHurt),
            (
                &EntityType::WITHER_SKELETON,
                Sound::EntityWitherSkeletonHurt,
            ),
            (&EntityType::STRAY, Sound::EntityStrayHurt),
        ];

        for (entity_type, expected) in cases {
            assert_eq!(LivingEntity::hurt_sound_for_entity(entity_type), expected);
        }
    }

    #[test]
    fn hurt_sound_for_entity_defaults_to_generic_hurt() {
        assert_eq!(
            LivingEntity::hurt_sound_for_entity(&EntityType::ITEM),
            Sound::EntityGenericHurt
        );
    }

    #[test]
    fn regeneration_particle_metadata_uses_vanilla_argb_color() {
        let effect = Effect {
            effect_type: &StatusEffect::REGENERATION,
            duration: 200,
            amplifier: 0,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: false,
        };
        let metadata = pumpkin_protocol::java::client::play::Metadata::new(
            tracked_data::living_entity::EFFECT_PARTICLES,
            EffectParticles(vec![EffectParticle::from_effect(&effect)]),
        );
        let mut bytes = Vec::new();

        metadata
            .write(
                &mut bytes,
                &pumpkin_util::version::JavaMinecraftVersion::V_26_3,
            )
            .unwrap();

        assert_eq!(bytes, [10, 17, 1, 28, 0xff, 0xcd, 0x5c, 0xab]);
    }

    #[test]
    fn effects_with_their_own_particle_send_it_without_a_color() {
        for (effect_type, particle) in [
            (&StatusEffect::INFESTED, Particle::Infested),
            (&StatusEffect::WIND_CHARGED, Particle::SmallGust),
            (&StatusEffect::RAID_OMEN, Particle::RaidOmen),
        ] {
            let particle_options = EffectParticle::from_effect(&Effect {
                effect_type,
                duration: 200,
                amplifier: 0,
                ambient: true,
                show_particles: true,
                show_icon: true,
                blend: false,
            });
            assert_eq!(particle_options.particle_id.0, particle as i32);
            assert_eq!(particle_options.color, None);
        }
    }
}

#[cfg(test)]
mod ai_step_tests {
    use std::error::Error;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use crate::entity::ai::control::move_control::MoveControl;
    use crate::entity::ai::control::{Control, MoveControlTrait};
    use crate::entity::ai::goal::Goal;
    use crate::entity::ai::pathfinder::node::Node;
    use crate::entity::ai::pathfinder::path::Path;
    use crate::entity::ai::pathfinder::{NavigationTarget, Navigator, NavigatorGoal};
    use crate::entity::ai::test_support::world;
    use crate::entity::mob::{Mob, MobEntity};
    use crate::entity::{Entity, EntityBase};
    use crate::world::World;
    use pumpkin_data::{attributes::Attributes, entity::EntityType};
    use pumpkin_util::math::position::BlockPos;
    use pumpkin_util::math::vector3::Vector3;

    type TestResult = Result<(), Box<dyn Error>>;

    struct ProbeMob {
        mob: MobEntity,
        immobile: bool,
    }

    impl Mob for ProbeMob {
        fn get_mob_entity(&self) -> &MobEntity {
            &self.mob
        }

        fn is_mob_immobile(&self) -> bool {
            self.immobile || self.mob.living_entity.is_dead_or_dying()
        }
    }

    #[tokio::test]
    async fn water_sensitive_mobs_take_damage_in_the_shared_ai_step() -> TestResult {
        struct SensitiveMob(MobEntity);
        impl Mob for SensitiveMob {
            fn get_mob_entity(&self) -> &MobEntity {
                &self.0
            }
            fn is_sensitive_to_water(&self) -> bool {
                true
            }
        }
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        world.level.loaded_chunks.insert(
            pumpkin_util::math::vector2::Vector2::new(0, 0),
            pumpkin_world::chunk::ChunkData::empty_sync(0, 0),
        );
        for y in 63..=65 {
            world.set_block_state(
                &BlockPos::new(0, y, 0),
                pumpkin_data::Block::WATER.default_state.id,
                pumpkin_world::world::BlockFlags::SKIP_BLOCK_ADDED_CALLBACK
                    | pumpkin_world::world::BlockFlags::UPDATE_KNOWN_SHAPE,
            );
        }
        let mob = SensitiveMob(MobEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::COW,
        )));
        let living = &mob.0.living_entity;
        living.entity.touching_water.store(true, Ordering::Relaxed);
        living.tick_movement(&mob);
        assert_eq!(living.last_damage_taken.load(), 1.0);
        assert_eq!(
            living.get_last_damage_source().map(|(kind, _)| kind),
            Some(pumpkin_data::damage::DamageType::DROWN)
        );
        world.level.shutdown().await;
        Ok(())
    }

    #[derive(Default)]
    struct Observation {
        velocity: Vector3<f64>,
        input: Vector3<f64>,
    }

    struct ObserveGoal(Arc<Mutex<Observation>>);

    impl Goal for ObserveGoal {
        fn can_start(&mut self, mob: &dyn Mob) -> bool {
            let living = &mob.get_mob_entity().living_entity;
            *self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Observation {
                velocity: living.entity.velocity.load(),
                input: living.movement_input.load(),
            };
            false
        }
    }

    struct ProbeControl(Arc<AtomicUsize>);

    struct TargetControl(Arc<Mutex<Option<NavigationTarget>>>);

    impl Control for TargetControl {}

    impl MoveControlTrait for TargetControl {
        fn tick(&mut self, _mob: &dyn Mob) {}

        fn set_wanted_position(&mut self, x: f64, y: f64, z: f64, speed_modifier: f64) {
            *self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(NavigationTarget {
                position: Vector3::new(x, y, z),
                speed_modifier,
            });
        }
    }

    struct JumpOnceGoal(bool);

    impl Goal for JumpOnceGoal {
        fn can_start(&mut self, _mob: &dyn Mob) -> bool {
            self.0
        }

        fn start(&mut self, mob: &dyn Mob) {
            self.0 = false;
            mob.get_mob_entity()
                .jump_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .jump();
        }
    }

    impl Control for ProbeControl {}

    impl MoveControlTrait for ProbeControl {
        fn tick(&mut self, mob: &dyn Mob) {
            self.0.fetch_add(1, Ordering::Relaxed);
            let living = &mob.get_mob_entity().living_entity;
            living.entity.velocity.store(Vector3::new(0.002, 0.0, 0.0));
            living.movement_input.store(Vector3::new(0.0, 0.0, 0.5));
        }
    }

    fn probe(world: Arc<World>, calls: Arc<AtomicUsize>) -> ProbeMob {
        let mob = MobEntity::new(Entity::new(
            world,
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::COW,
        ));
        *mob.move_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Box::new(ProbeControl(calls));
        ProbeMob {
            mob,
            immobile: false,
        }
    }

    #[tokio::test]
    async fn bat_does_not_push_overlapping_mobs() -> TestResult {
        use crate::entity::mob::bat::BatEntity;

        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let bat = BatEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::BAT,
        ));
        let other = Arc::new(probe(world.clone(), Arc::new(AtomicUsize::new(0))));
        other.get_entity().set_pos(Vector3::new(0.1, 64.0, 0.0));
        world.add_entity_silent(bat.clone());
        world.add_entity_silent(other.clone());

        bat.mob_entity.living_entity.push_entities(bat.as_ref());
        let other_velocity = other.get_entity().velocity.load();
        other.mob.living_entity.push_entities(other.as_ref());
        let bat_velocity = bat.get_entity().velocity.load();
        world.level.shutdown().await;

        assert!(!bat.is_pushable());
        assert_eq!(other_velocity, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(bat_velocity, Vector3::new(0.0, 0.0, 0.0));
        Ok(())
    }

    #[tokio::test]
    async fn follow_range_updates_resize_the_search_budget_even_when_reverted() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let living = &mob.mob.living_entity;
        *mob.mob
            .navigator
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Navigator::flying();
        let reaches_target = || {
            mob.mob
                .navigator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .create_path(living, Vector3::new(8.0, 64.0, 0.0), 0)
                .is_some_and(|path| path.can_reach())
        };
        living.set_attribute_base(&Attributes::FOLLOW_RANGE, 0.0);
        let initial = reaches_target();
        living.set_attribute_base(&Attributes::FOLLOW_RANGE, 16.0);
        living.set_attribute_base(&Attributes::FOLLOW_RANGE, 0.0);
        living.refresh_dirty_attributes(&mob);
        let updated = reaches_target();
        world.level.shutdown().await;
        assert!(!initial);
        assert!(updated);
        Ok(())
    }

    #[tokio::test]
    async fn ai_step_preserves_controller_motion_after_input_preparation() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let calls = Arc::new(AtomicUsize::new(0));
        let mob = probe(world.clone(), calls.clone());
        let observation = Arc::new(Mutex::new(Observation::default()));
        mob.mob
            .goals_selector
            .add_goal(0, Box::new(ObserveGoal(observation.clone())));
        let living = &mob.mob.living_entity;
        living.entity.velocity.store(Vector3::new(0.001, 0.0, 0.0));
        living.movement_input.store(Vector3::new(0.0, 0.25, 0.5));

        living.tick_movement(&mob);
        world.level.shutdown().await;

        assert_eq!(calls.load(Ordering::Relaxed), 1);
        let observed = observation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(observed.velocity.x, 0.0);
        assert_eq!(observed.input.y, 0.25);
        assert!((observed.input.z - 0.49).abs() < f64::EPSILON);
        assert!((living.entity.pos.load().x - 0.002).abs() < f64::EPSILON);
        assert_eq!(living.movement_input.load().z, 0.5);
        Ok(())
    }

    #[tokio::test]
    async fn no_ai_skips_controller_and_travel() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let calls = Arc::new(AtomicUsize::new(0));
        let mob = probe(world.clone(), calls.clone());
        mob.mob.set_no_ai(true);
        let living = &mob.mob.living_entity;
        let position = living.entity.pos.load();
        living.entity.velocity.store(Vector3::new(0.1, 0.0, 0.0));

        living.tick_movement(&mob);
        world.level.shutdown().await;

        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert_eq!(living.entity.pos.load(), position);
        Ok(())
    }

    #[tokio::test]
    async fn goal_jump_survives_navigation_finish_and_expires_next_step() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        mob.mob
            .goals_selector
            .add_goal(0, Box::new(JumpOnceGoal(true)));
        let living = &mob.mob.living_entity;
        let position = living.entity.pos.load();
        mob.mob
            .navigator
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .set_progress(NavigatorGoal::new(position, position, 1.0));
        living.entity.on_ground.store(true, Ordering::Relaxed);

        living.tick_movement(&mob);
        let first_jumping = living.jumping.load(Ordering::Relaxed);
        let first_position = living.entity.pos.load();
        living.tick_movement(&mob);
        world.level.shutdown().await;

        assert!(first_jumping);
        assert!(first_position.y > position.y);
        assert!(!living.jumping.load(Ordering::Relaxed));
        assert_eq!(living.jumping_cooldown.load(Ordering::Relaxed), 0);
        Ok(())
    }

    #[tokio::test]
    async fn move_control_jump_is_applied_in_the_same_step() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let living = &mob.mob.living_entity;
        let position = living.entity.pos.load();
        let mut control = MoveControl::default();
        control.set_wanted_position(position.x, position.y + 2.0, position.z, 1.0);
        *mob.mob
            .move_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Box::new(control);
        living.entity.on_ground.store(true, Ordering::Relaxed);

        living.tick_movement(&mob);
        let first_jumping = living.jumping.load(Ordering::Relaxed);
        let first_position = living.entity.pos.load();
        living.tick_movement(&mob);
        world.level.shutdown().await;

        assert!(first_jumping);
        assert!(first_position.y > position.y);
        assert!(!living.jumping.load(Ordering::Relaxed));
        Ok(())
    }

    #[tokio::test]
    async fn navigation_hands_the_next_waypoint_to_the_installed_control() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let target = Arc::new(Mutex::new(None));
        *mob.mob
            .move_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Box::new(TargetControl(target.clone()));
        let living = &mob.mob.living_entity;
        living.entity.pos.store(Vector3::new(0.5, 64.0, 0.5));
        living.entity.last_pos.store(living.entity.pos.load());
        living.entity.on_ground.store(true, Ordering::Relaxed);
        let destination = Vector3::new(2.5, 64.0, 0.5);
        {
            let mut navigator = mob
                .mob
                .navigator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            navigator.set_progress(NavigatorGoal::new(
                living.entity.pos.load(),
                destination,
                1.5,
            ));
            navigator.move_to_path(
                Some(Path::new(
                    vec![
                        Node::new(BlockPos::new(0, 64, 0)),
                        Node::new(BlockPos::new(2, 64, 0)),
                    ],
                    BlockPos::new(2, 64, 0),
                    true,
                )),
                1.5,
                living,
            );
        };

        living.tick_movement(&mob);
        world.level.shutdown().await;

        assert_eq!(
            target
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
                .map(|target| (target.position, target.speed_modifier)),
            Some((destination, 1.5))
        );
        assert_eq!(living.entity.yaw.load(), 0.0);
        assert_eq!(living.movement_input.load().z, 0.0);
        Ok(())
    }

    #[tokio::test]
    async fn finishing_navigation_stops_the_default_controller() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        *mob.mob
            .move_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Box::new(MoveControl::default());
        let living = &mob.mob.living_entity;
        living.entity.pos.store(Vector3::new(0.5, 64.0, 0.5));
        living.entity.last_pos.store(living.entity.pos.load());
        living.entity.on_ground.store(true, Ordering::Relaxed);
        {
            let mut navigator = mob
                .mob
                .navigator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            navigator.set_progress(NavigatorGoal::new(
                living.entity.pos.load(),
                Vector3::new(2.5, 64.0, 0.5),
                1.0,
            ));
            navigator.move_to_path(
                Some(Path::new(
                    vec![Node::new(BlockPos::new(2, 64, 0))],
                    BlockPos::new(2, 64, 0),
                    true,
                )),
                1.0,
                living,
            );
        };

        living.tick_movement(&mob);
        let moving_input = living.movement_input.load().z;
        mob.mob
            .navigator
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .stop();
        living.tick_movement(&mob);
        world.level.shutdown().await;

        assert!(moving_input > 0.0);
        assert_eq!(living.movement_input.load().z, 0.0);
        Ok(())
    }

    /// A wind charge or mace impulse only counts the drop below where it started: a 20 block fall
    /// that ends 2 blocks under the impact does no damage, and the same fall hurts once reset.
    #[tokio::test]
    async fn impulse_impact_caps_the_fall_distance() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let living = &mob.mob.living_entity;
        let start_health = living.health.load();
        let pos = living.entity.pos.load();
        living.set_ignore_fall_damage_from_current_impulse(true, pos + Vector3::new(0.0, 2.0, 0.0));
        let spared =
            !living.cause_fall_damage(&mob, 20.0, 1.0, pumpkin_data::damage::DamageType::FALL);
        let health_after_spared = living.health.load();
        let still_ignoring = living.is_ignoring_fall_damage_from_current_impulse();
        living.reset_current_impulse_context();
        let hurt =
            living.cause_fall_damage(&mob, 20.0, 1.0, pumpkin_data::damage::DamageType::FALL);
        world.level.shutdown().await;
        assert!(spared);
        assert_eq!(health_after_spared, start_health);
        // Inside the grace time the context survives a harmless landing.
        assert!(still_ignoring);
        assert!(hurt);
        Ok(())
    }

    #[tokio::test]
    async fn dead_ai_step_clears_input_without_discarding_knockback() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mut results = Vec::new();
        for dead_flag in [false, true] {
            let calls = Arc::new(AtomicUsize::new(0));
            let mob = probe(world.clone(), calls.clone());
            let living = &mob.mob.living_entity;
            if dead_flag {
                living.dead.store(true, Ordering::Relaxed);
            } else {
                living.health.store(0.0);
            }
            living.entity.velocity.store(Vector3::new(0.1, 0.0, 0.0));
            living.movement_input.store(Vector3::new(0.5, 0.25, 0.5));
            living.jumping.store(true, Ordering::Relaxed);

            living.tick_movement(&mob);
            results.push((
                calls.load(Ordering::Relaxed),
                living.movement_input.load(),
                living.jumping.load(Ordering::Relaxed),
                living.entity.pos.load().x,
            ));
        }
        world.level.shutdown().await;

        for (calls, input, jumping, position_x) in results {
            assert_eq!(calls, 0);
            assert_eq!(input, Vector3::new(0.0, 0.25, 0.0));
            assert!(!jumping);
            assert!(position_x > 0.05);
        }
        Ok(())
    }

    #[tokio::test]
    async fn flying_applies_air_physics_before_bat_vertical_damping() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        world.level.loaded_chunks.insert(
            pumpkin_util::math::vector2::Vector2::new(0, 0),
            pumpkin_world::chunk::ChunkData::empty_sync(0, 0),
        );
        let bat = crate::entity::mob::bat::BatEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::BAT,
        ));
        bat.set_roosting(false);
        let entity = bat.get_entity();
        entity.velocity.store(Vector3::new(0.0, 0.5, 0.0));
        bat.mob_entity.living_entity.travel_in_air(bat.as_ref());
        let moved_y = entity.pos.load().y;
        bat.post_tick();
        let velocity_y = entity.velocity.load().y;
        world.level.shutdown().await;

        assert!((moved_y - 64.5).abs() < 1.0e-7);
        assert!((velocity_y - 0.24696).abs() < 1.0e-7);
        Ok(())
    }

    #[tokio::test]
    async fn ground_control_speed_reaches_travel_without_losing_its_modifier() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let living = &mob.mob.living_entity;
        living.set_attribute_base(&Attributes::MOVEMENT_SPEED, 0.4);
        living.entity.on_ground.store(true, Ordering::Relaxed);
        living.entity.set_has_no_gravity(true);
        living.movement_input.store(Vector3::new(0.3, 0.25, 0.0));
        let mut control = MoveControl::default();
        control.set_wanted_position(0.0, 64.0, 8.0, 0.5);
        control.tick(&mob);
        assert_eq!(living.movement_input.load().x, 0.3);
        assert_eq!(living.movement_input.load().y, 0.25);
        living
            .movement_input
            .store(Vector3::new(0.0, 0.0, living.movement_input.load().z));
        living.travel_in_air(&mob);
        let moved = living.entity.pos.load().z;
        world.level.shutdown().await;
        assert!((moved - 0.04).abs() < 1.0e-8);
        Ok(())
    }

    #[tokio::test]
    async fn strafe_checks_live_collision_before_publishing_original_inputs() -> TestResult {
        use pumpkin_data::Block;
        use pumpkin_util::math::vector2::Vector2;
        use pumpkin_world::{chunk::ChunkData, world::BlockFlags};
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        world
            .level
            .loaded_chunks
            .insert(Vector2::new(0, 0), ChunkData::empty_sync(0, 0));
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let living = &mob.mob.living_entity;
        living.entity.set_pos(Vector3::new(0.5, 64.0, 0.5));
        living.set_attribute_base(&Attributes::MOVEMENT_SPEED, 1.0);
        living.movement_input.store(Vector3::new(0.0, 0.25, 0.0));
        let flags = BlockFlags::SKIP_BLOCK_ADDED_CALLBACK | BlockFlags::UPDATE_KNOWN_SHAPE;
        world.set_block_state(
            &BlockPos::new(0, 63, 0),
            Block::STONE.default_state.id,
            flags,
        );
        let mut control = MoveControl::default();
        control.strafe(0.5, 0.5);
        control.tick(&mob);
        assert_eq!(living.movement_input.load(), Vector3::new(0.5, 0.25, 0.5));
        world.set_block_state(
            &BlockPos::new(0, 64, 0),
            Block::STONE.default_state.id,
            flags,
        );
        control.strafe(0.5, 0.5);
        control.tick(&mob);
        let input = living.movement_input.load();
        world.level.shutdown().await;
        assert_eq!(input, Vector3::new(0.0, 0.25, 1.0));
        Ok(())
    }

    #[tokio::test]
    async fn flying_control_preserves_strafe_and_clears_only_its_owned_axes() -> TestResult {
        use crate::entity::ai::control::flying_move_control::FlyingMoveControl;
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let living = &mob.mob.living_entity;
        // Bats have no flying speed.
        living
            .attributes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                Attributes::FLYING_SPEED.id,
                crate::entity::attributes::AttributeInstance::new(0.8),
            );
        living.movement_input.store(Vector3::new(0.3, 0.25, 0.0));
        let mut control = FlyingMoveControl::new(20, true);
        control.set_wanted_position(0.0, 65.0, 8.0, 0.5);
        control.tick(&mob);
        let moving = living.movement_input.load();
        assert_eq!(moving.x, 0.3);
        assert!((moving.y - 0.4).abs() < 1.0e-7);
        assert_eq!(moving.y, moving.z);
        control.tick(&mob);
        let idle = living.movement_input.load();
        world.level.shutdown().await;
        assert_eq!(idle, Vector3::new(0.3, 0.0, 0.0));
        Ok(())
    }

    #[tokio::test]
    async fn dolphin_water_travel_consumes_control_speed_and_unscaled_direction() -> TestResult {
        use crate::entity::passive::dolphin::DolphinEntity;
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let dolphin = DolphinEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::DOLPHIN,
        ));
        let living = &dolphin.mob_entity.living_entity;
        living.set_attribute_base(&Attributes::MOVEMENT_SPEED, 0.4);
        living.entity.touching_water.store(true, Ordering::Relaxed);
        {
            let mut navigator = dolphin
                .mob_entity
                .navigator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            navigator.move_to_path(
                Some(Path::new(
                    vec![Node::new(BlockPos::new(0, 64, 8))],
                    BlockPos::new(0, 64, 8),
                    true,
                )),
                0.5,
                living,
            )
        };
        let input = {
            let mut control = dolphin
                .mob_entity
                .move_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            control.set_wanted_position(0.0, 64.0, 8.0, 0.5);
            control.tick(&*dolphin);
            living.movement_input.load()
        };
        living.travel_in_fluid(&*dolphin, true);
        let position = living.entity.pos.load();
        let velocity = living.entity.velocity.load();
        world.level.loaded_chunks.insert(
            pumpkin_util::math::vector2::Vector2::new(0, 0),
            pumpkin_world::chunk::ChunkData::empty_sync(0, 0),
        );
        world.set_block_state(
            &BlockPos::new(0, 64, 1),
            pumpkin_data::Block::STONE.default_state.id,
            pumpkin_world::world::BlockFlags::SKIP_BLOCK_ADDED_CALLBACK
                | pumpkin_world::world::BlockFlags::UPDATE_KNOWN_SHAPE,
        );
        living.entity.set_pos(Vector3::new(0.5, 64.0, 0.5));
        living.entity.velocity.store(Vector3::new(0.0, 0.0, 1.0));
        living.travel_in_fluid(&*dolphin, true);
        let wall_velocity = living.entity.velocity.load();
        let wall_collision = living.entity.horizontal_collision.load(Ordering::Relaxed);
        world.level.shutdown().await;
        assert!(wall_collision);
        assert!(wall_velocity.y < 0.0);
        assert!((input.z - 0.2).abs() < 1.0e-7);
        assert!((position.z - 0.0008).abs() < 1.0e-9);
        assert!((velocity.z - 0.00072).abs() < 1.0e-9);
        assert!((velocity.y + 0.0005).abs() < 1.0e-9);
        Ok(())
    }
    #[tokio::test]
    async fn zero_air_drag_preserves_controller_velocity_in_travel() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let mob = probe(world.clone(), Arc::new(AtomicUsize::new(0)));
        let living = &mob.mob.living_entity;
        living.set_attribute_base(&Attributes::AIR_DRAG_MODIFIER, 0.0);
        living.entity.set_has_no_gravity(true);
        living.entity.velocity.store(Vector3::new(1.0, 1.0, 1.0));
        living.travel_in_air(&mob);
        let velocity = living.entity.velocity.load();
        world.level.shutdown().await;
        assert_eq!(velocity, Vector3::new(1.0, 1.0, 1.0));
        Ok(())
    }

    #[tokio::test]
    async fn installed_bee_look_control_pauses_while_angry() -> TestResult {
        use crate::entity::passive::bee::BeeEntity;
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let bee = BeeEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::BEE,
        ));
        let entity = &bee.mob_entity.living_entity.entity;
        entity.pitch.store(30.0);
        bee.neutral_data
            .anger_end_time
            .store(100, Ordering::Relaxed);
        let angry_pitch = {
            let mut look = bee
                .mob_entity
                .look_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            look.tick(&*bee);
            entity.pitch.load()
        };
        assert_eq!(angry_pitch, 30.0);
        bee.neutral_data.anger_end_time.store(-1, Ordering::Relaxed);
        let pitch = {
            let mut look = bee
                .mob_entity
                .look_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            look.tick(&*bee);
            entity.pitch.load()
        };
        world.level.shutdown().await;
        assert_eq!(pitch, 0.0);
        Ok(())
    }
    #[tokio::test]
    async fn immobile_living_mobs_skip_ai_without_discarding_knockback() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let calls = Arc::new(AtomicUsize::new(0));
        let mut mob = probe(world.clone(), calls.clone());
        mob.immobile = true;
        let living = &mob.mob.living_entity;
        living.movement_input.store(Vector3::new(0.5, 0.25, 0.5));
        living.jumping.store(true, Ordering::Relaxed);
        living.entity.velocity.store(Vector3::new(0.1, 0.0, 0.0));
        living.tick_movement(&mob);
        world.level.shutdown().await;
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert!(!living.is_dead_or_dying());
        assert!(!living.jumping.load(Ordering::Relaxed));
        assert_eq!(living.movement_input.load(), Vector3::new(0.0, 0.25, 0.0));
        assert!(living.entity.pos.load().x > 0.05);
        Ok(())
    }

    #[tokio::test]
    async fn no_ai_pauses_species_decisions_while_age_still_advances() -> TestResult {
        use crate::entity::{ageable::AgeableMob, passive::bee::BeeEntity};
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let bee = BeeEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::BEE,
        ));
        bee.set_age(-20);
        bee.set_has_stung(true);
        bee.time_since_sting.store(100, Ordering::Relaxed);
        bee.mob_entity.set_no_ai(true);
        bee.mob_tick(&*bee);
        bee.mob_entity.living_entity.tick_movement(&*bee);
        assert_eq!(bee.get_age(), -19);
        assert_eq!(bee.time_since_sting.load(Ordering::Relaxed), 100);
        bee.mob_entity.set_no_ai(false);
        bee.mob_tick(&*bee);
        bee.mob_entity.living_entity.tick_movement(&*bee);
        let age = bee.get_age();
        let sting = bee.time_since_sting.load(Ordering::Relaxed);
        world.level.shutdown().await;
        assert_eq!(age, -18);
        assert_eq!(sting, 101);
        Ok(())
    }

    #[tokio::test]
    async fn ageable_mobs_grow_once_per_ai_step_without_tick_count() -> TestResult {
        use crate::entity::{ageable::AgeableMob, passive::cow::CowEntity};
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let cow = CowEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::COW,
        ));
        cow.set_age(-20);
        let entity = &cow.mob_entity.living_entity.entity;
        entity.tick_count.store(7, Ordering::Relaxed);
        cow.mob_entity.living_entity.tick_movement(&*cow);
        let age = cow.get_age();
        let tick_count = entity.tick_count.load(Ordering::Relaxed);
        world.level.shutdown().await;
        assert_eq!(age, -19);
        assert_eq!(tick_count, 7);
        Ok(())
    }
}

#[cfg(test)]
mod player_wall_tests {
    use pumpkin_data::attributes::Attributes;
    use pumpkin_data::entity::EntityType;
    use pumpkin_util::math::position::BlockPos;
    use pumpkin_util::math::vector3::Vector3;
    use pumpkin_world::world::BlockFlags;

    use super::LivingEntity;
    use crate::entity::Entity;
    use crate::entity::ai::test_support::world;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[tokio::test]
    async fn pushed_player_stops_at_a_wall() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        world.level.loaded_chunks.insert(
            pumpkin_util::math::vector2::Vector2::new(0, 0),
            pumpkin_world::chunk::ChunkData::empty_sync(0, 0),
        );
        world.set_block_state(
            &BlockPos::new(1, 64, 0),
            pumpkin_data::Block::STONE.default_state.id,
            BlockFlags::SKIP_BLOCK_ADDED_CALLBACK | BlockFlags::UPDATE_KNOWN_SHAPE,
        );
        let living = LivingEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::PLAYER,
        ));
        let position = living.entity.pos.load();

        // Into the wall on x: that axis stops, z keeps going, the position stays the client's
        living.entity.velocity.store(Vector3::new(0.5, 0.0, 0.1));
        living.make_move(&living);
        assert_eq!(living.entity.velocity.load(), Vector3::new(0.0, 0.0, 0.1));
        assert_eq!(living.entity.pos.load(), position);

        // Bounciness 0.5 sends half of it back, sneaking suppresses that
        living.set_attribute_base(&Attributes::BOUNCINESS, 0.5);
        living.entity.velocity.store(Vector3::new(0.5, 0.0, 0.0));
        living.make_move(&living);
        assert_eq!(living.entity.velocity.load().x, -0.25);
        living
            .entity
            .sneaking
            .store(true, std::sync::atomic::Ordering::Relaxed);
        living.entity.velocity.store(Vector3::new(0.5, 0.0, 0.0));
        living.make_move(&living);
        assert_eq!(living.entity.velocity.load().x, 0.0);

        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn impulse_context_ignores_fall_damage_above_impact_and_persists_nbt() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let living = LivingEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::ZOMBIE,
        ));

        let initial_impact = living.calculate_impact_position();
        assert_eq!(initial_impact, Vector3::new(0.5, 64.0, 0.5));
        living.set_ignore_fall_damage_from_current_impulse(true, initial_impact);
        assert!(living.is_ignoring_fall_damage_from_current_impulse());
        assert!(living.is_in_post_impulse_grace_time());

        // Chaining a smash higher up preserves the original lower impact position.
        living.entity.set_pos(Vector3::new(0.5, 70.0, 0.5));
        assert_eq!(
            living.calculate_impact_position(),
            Vector3::new(0.5, 64.0, 0.5)
        );

        let mut nbt = pumpkin_nbt::compound::NbtCompound::new();
        living.write_living_nbt(&mut nbt);
        let restored = LivingEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::ZOMBIE,
        ));
        restored.read_living_nbt_non_mut(&nbt);
        assert_eq!(
            restored.current_impulse_impact_pos.load(),
            Some(Vector3::new(0.5, 64.0, 0.5))
        );
        assert_eq!(
            restored
                .current_impulse_context_reset_grace_time
                .load(std::sync::atomic::Ordering::Relaxed),
            40
        );

        // Landing at the impact height deals no fall damage and clears the impulse context.
        assert!(!restored.cause_fall_damage(
            &restored,
            12.0,
            1.0,
            pumpkin_data::damage::DamageType::FALL
        ));
        assert!(!restored.is_ignoring_fall_damage_from_current_impulse());
        assert!(!restored.is_in_post_impulse_grace_time());

        // Landing 6 blocks below the impact height only counts the 6 blocks below impact (3 damage).
        restored.set_ignore_fall_damage_from_current_impulse(true, Vector3::new(0.5, 64.0, 0.5));
        restored.entity.set_pos(Vector3::new(0.5, 58.0, 0.5));
        assert!(restored.cause_fall_damage(
            &restored,
            20.0,
            1.0,
            pumpkin_data::damage::DamageType::FALL
        ));
        assert!(!restored.is_ignoring_fall_damage_from_current_impulse());
        assert_eq!(restored.last_damage_taken.load(), 3.0);

        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn resistance_caps_at_level_five_instead_of_overflowing() -> TestResult {
        use crate::entity::mob::bat::BatEntity;
        use pumpkin_data::{damage::DamageType, effect::StatusEffect, potion::Effect};

        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let bat = BatEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::BAT,
        ));
        let living = &bat.mob_entity.living_entity;

        // Each level is stronger than the last, so every `add_effect` replaces the previous one.
        let mut after_resistance = Vec::new();
        for amplifier in [0, 1, 3, 4, 5, 50, 255] {
            living.add_effect(Effect {
                effect_type: &StatusEffect::RESISTANCE,
                duration: 600,
                amplifier,
                ambient: false,
                show_particles: false,
                show_icon: false,
                blend: false,
            });
            after_resistance.push(living.get_damage_after_magic_absorb(
                10.0,
                &DamageType::MOB_ATTACK,
                bat.as_ref(),
                None,
            ));
        }
        world.level.shutdown().await;

        assert_eq!(after_resistance, [8.0, 6.0, 2.0, 0.0, 0.0, 0.0, 0.0]);
        Ok(())
    }
}

/// Vanilla `LivingEntity.SwingState`, without the client-side animation progress.
#[derive(Default)]
struct SwingState {
    /// Vanilla `SwingDescription`: hand, animation and the duration after effects.
    current: Option<(Hand, SwingAnimationImpl, i32)>,
    ticks: i32,
}

impl SwingState {
    const fn start_if_able(
        &mut self,
        hand: Hand,
        animation: SwingAnimationImpl,
        duration: i32,
    ) -> bool {
        if let Some((_, _, current_duration)) = self.current
            && self.ticks < current_duration / 2
            && self.ticks > 0
        {
            return false;
        }
        self.current = Some((hand, animation, duration));
        self.ticks = 0;
        true
    }

    const fn tick(&mut self) {
        let Some((_, _, duration)) = self.current else {
            return;
        };
        self.ticks += 1;
        if self.ticks > duration {
            self.current = None;
        }
    }
}
