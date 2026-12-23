use crate::block::blocks::bubble_column;
use crate::plugin::api::events::entity::entity_combust::CombustCause;
use crate::{
    entity::{
        ai::brain::memory::codec::{block_pos_from_tag, block_pos_to_tag},
        decoration::leash_knot::LeashKnotEntity,
        item::ItemEntity,
    },
    net::{ClientPlatform, bedrock::BedrockClient, java::JavaClient},
    server::Server,
    world::{
        World,
        portal::{NetherPortal, PortalProcessor, PortalType, SourcePortalInfo},
    },
};
use arc_swap::ArcSwap;
use bytes::BufMut;
use crossbeam::atomic::AtomicCell;
use living::LivingEntity;
use player::Player;
use projectile_deflection::ProjectileDeflection;
use pumpkin_data::BlockState;
use pumpkin_data::biome::Biome;
use pumpkin_data::block_properties::blocks_movement;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::dimension::Dimension;
use pumpkin_data::entity::{EntityAttachments, EntityStatus};
use pumpkin_data::fluid::Fluid;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::tracked_data;
use pumpkin_data::{Block, BlockDirection};
use pumpkin_data::{
    block_properties::{Facing, HorizontalFacing},
    damage::DamageType,
    entity::{EntityPose, EntityType, MovementEmission},
    game_event::GameEvent,
    sound::{Sound, SoundCategory},
};
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_protocol::bedrock::client::{CAddActor, CSetActorMotion};
use pumpkin_protocol::codec::var_long::VarLong;
use pumpkin_protocol::{
    PositionFlag,
    bedrock::client::set_actor_data::{
        CSetActorData, MetadataValue, PropertySyncData, SyncedActorDataList, entity_data_flag,
        entity_data_key,
    },
    codec::var_int::VarInt,
    codec::var_ulong::VarULong,
    java::client::play::{
        CEntityPositionSync, CEntityVelocity, CPlayerPosition, CSetEntityMetadata, CSetPassengers,
        CSpawnEntity, Metadata, MetadataSerializer,
    },
};
use pumpkin_util::math::vector3::Axis;
use pumpkin_util::math::{
    boundingbox::{BoundingBox, EntityDimensions},
    get_section_cord, pack_degrees,
    position::BlockPos,
    vector2::Vector2,
    vector3::Vector3,
    wrap_degrees,
};
use pumpkin_util::random::legacy_rand::LegacyRand;
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::hover::HoverEvent;
use pumpkin_util::version::JavaMinecraftVersion;
use std::collections::{BTreeMap, HashSet};
use std::sync::{
    Arc, Weak,
    atomic::{
        AtomicBool, AtomicI32, AtomicU8, AtomicU32,
        Ordering::{self, Relaxed},
    },
};
use uuid::Uuid;

pub mod ageable;
pub mod ai;
pub mod area_effect_cloud;
pub mod attributes;
pub mod boss;
pub mod breath;
pub mod bucketable;
pub mod crackiness;
pub mod custom_sound;
pub mod decoration;
pub mod dismount_helper;
pub mod effect;
pub mod experience_orb;
pub mod falling;
pub mod hunger;
pub mod interaction;
pub mod item;
pub mod item_steerable;
pub mod lightning;
pub mod living;
pub mod marker;
pub mod mob;
pub mod ominous_item_spawner;
pub mod passive;
pub mod player;
pub mod projectile;
pub mod projectile_deflection;
pub mod shearable;
pub mod spawn_util;
pub mod synched_entity_data;
pub mod tnt;
pub mod r#type;
pub mod vehicle;
pub mod vibration;
pub mod weak_slot;

pub use lightning::LightningBoltEntity;

pub(crate) mod combat;
pub mod predicate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayedLeash {
    Entity(Uuid),
    Knot(BlockPos),
}

struct SavedLeashHolder {
    holder: Weak<dyn EntityBase>,
    uuid: Uuid,
}

const LEASH_RESTORE_TIMEOUT: i32 = 100;

/// The maximum number of scoreboard tags an entity can carry, matching Vanilla.
pub const MAX_SCOREBOARD_TAGS: usize = 1024;

/// Push strength per axis in `Entity.push`.
pub(crate) const PUSH_STRENGTH: f64 = 0.05f32 as f64;

const MAX_LOADED_MOTION: f64 = 10.0;
const MAX_HORIZONTAL_POSITION: f64 = 3.000_051_2E7;
const MAX_VERTICAL_POSITION: f64 = 2.0E7;

/// Fluid current speeds of `updateFluidHeightAndDoFluidPushing`.
const WATER_PUSH_SPEED: f64 = 0.014;
const FAST_LAVA_PUSH_SPEED: f64 = 0.007;
const LAVA_PUSH_SPEED: f64 = 0.002_333_333_333_333_333_5;

/// Speed range of `moveTowardsClosestSpace`.
const PUSH_OUT_MIN_SPEED: f64 = 0.1;
const PUSH_OUT_RANDOM_SPEED: f64 = 0.2;
pub(crate) const MAX_PUSH_OUT_SPEED: f64 = PUSH_OUT_MIN_SPEED + PUSH_OUT_RANDOM_SPEED;

#[must_use]
pub(crate) const fn lava_push_speed(fast_lava: bool) -> f64 {
    if fast_lava {
        FAST_LAVA_PUSH_SPEED
    } else {
        LAVA_PUSH_SPEED
    }
}

/// Speed water and lava currents can add together in one tick.
#[must_use]
pub(crate) const fn max_fluid_push_speed(fast_lava: bool) -> f64 {
    WATER_PUSH_SPEED + lava_push_speed(fast_lava)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GearDamage {
    Armor,
    Helmet,
}

/// Returns the [`EntityStatus`] that should be broadcast when the given
/// equipment slot breaks.
#[must_use]
pub const fn hand_equipment_slot(hand: pumpkin_util::Hand) -> EquipmentSlot {
    match hand {
        pumpkin_util::Hand::Right => EquipmentSlot::MAIN_HAND,
        pumpkin_util::Hand::Left => EquipmentSlot::OFF_HAND,
    }
}

#[must_use]
pub const fn equipment_break_status(slot: &EquipmentSlot) -> EntityStatus {
    match slot {
        EquipmentSlot::MainHand(_) => EntityStatus::MainhandBreak,
        EquipmentSlot::OffHand(_) => EntityStatus::OffhandBreak,
        EquipmentSlot::Head(_) => EntityStatus::HeadBreak,
        EquipmentSlot::Chest(_) => EntityStatus::ChestBreak,
        EquipmentSlot::Legs(_) => EntityStatus::LegsBreak,
        EquipmentSlot::Feet(_) => EntityStatus::FeetBreak,
        EquipmentSlot::Body(_) => EntityStatus::BodyBreak,
        EquipmentSlot::Saddle(_) => EntityStatus::SaddleBreak,
    }
}

impl dyn EntityBase + '_ {
    /// Inherent on the trait object so both sides can be `&dyn EntityBase`.
    #[must_use]
    pub fn is_allied_to(&self, other: &dyn EntityBase) -> bool {
        self.get_entity().entity_id == other.get_entity().entity_id
            || self.considers_entity_as_ally(other)
            || other.considers_entity_as_ally(self)
    }

    /// Vanilla `getPassengerRidingPosition`: where this vehicle seats the passenger.
    #[must_use]
    pub fn passenger_riding_position(&self, passenger: &Entity) -> Option<Vector3<f64>> {
        let (index, rider) = self
            .get_entity()
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .enumerate()
            .find(|(_, rider)| rider.get_entity().entity_id == passenger.entity_id)
            .map(|(index, rider)| (index, rider.clone()))?;
        let seat = self
            .passenger_attachment_point(rider.as_ref(), index)
            .or_else(|| default_passenger_attachment_point(self, index))?;
        Some(self.get_entity().pos.load() + seat)
    }

    #[must_use]
    pub fn do_teams_allow_damage(&self, other: &dyn EntityBase) -> bool {
        let Some(team) = self.get_team_name() else {
            return true;
        };
        other.get_team_name().as_ref() != Some(&team)
            || self
                .get_team()
                .is_some_and(|team| team.is_allow_friendly_fire())
    }
}

/// Maps Java entity types to Bedrock runtime entity identifiers where the naming differs.
#[must_use]
pub const fn entity_type_to_bedrock_identifier(entity_type: &EntityType) -> &'static str {
    if entity_type.id == EntityType::EXPERIENCE_ORB.id {
        "minecraft:xp_orb"
    } else if entity_type.id == EntityType::FISHING_BOBBER.id {
        "minecraft:fishing_hook"
    } else if entity_type.id == EntityType::EVOKER_FANGS.id {
        "minecraft:evocation_fang"
    } else if entity_type.id == EntityType::TRIDENT.id {
        "minecraft:thrown_trident"
    } else if entity_type.id == EntityType::FIREWORK_ROCKET.id {
        "minecraft:fireworks_rocket"
    } else if entity_type.id == EntityType::EYE_OF_ENDER.id {
        "minecraft:eye_of_ender_signal"
    } else if entity_type.id == EntityType::ZOMBIE_VILLAGER.id {
        "minecraft:zombie_villager_v2"
    } else {
        entity_type.resource_name
    }
}

pub trait EntityBase: Send + Sync + std::any::Any {
    fn write_nbt(&self, nbt: &mut NbtCompound) {
        self.get_entity().write_nbt(nbt);
        if let Some(living) = self.get_living_entity() {
            living.write_living_nbt(nbt);
        } else if let Some(fall_distance) = self.own_fall_distance() {
            nbt.put_double("fall_distance", fall_distance.load());
        }
        if let Some(owner) = self.get_projectile_owner() {
            owner.write_nbt(nbt);
        }
        self.write_custom_nbt(nbt);
        self.get_entity().write_passengers(nbt);
    }

    fn write_custom_nbt(&self, _nbt: &mut NbtCompound) {}

    fn get_max_air_supply(&self) -> i32 {
        self.get_mob()
            .map_or(breath::MAX_AIR, mob::Mob::mob_max_air_supply)
    }

    fn increase_air_supply(&self, current: i32) -> i32 {
        self.get_mob().map_or_else(
            || {
                current
                    .wrapping_add(breath::AIR_RECOVERY_RATE)
                    .min(self.get_max_air_supply())
            },
            |mob| mob.mob_increase_air_supply(current),
        )
    }

    fn read_nbt_non_mut(&self, nbt: &NbtCompound) {
        self.get_entity()
            .read_nbt_with_max_air_supply(nbt, self.get_max_air_supply());
        if let Some(living) = self.get_living_entity() {
            living.read_living_nbt_non_mut(nbt);
        } else if let Some(fall_distance) = self.own_fall_distance() {
            fall_distance.store(nbt.get_double("fall_distance").unwrap_or(0.0));
        }
        if let Some(owner) = self.get_projectile_owner() {
            owner.read_nbt(nbt);
        }
        self.read_custom_nbt(nbt);
    }

    fn read_custom_nbt(&self, _nbt: &NbtCompound) {}

    /// Explicit removal of top-level keys, since a missing key on read keeps the field.
    fn remove_nbt(&self, removed: &[Box<str>]) {
        if let Some(owner) = self.get_projectile_owner() {
            owner.remove_nbt(removed);
        }
        self.remove_custom_nbt(removed);
    }

    fn remove_custom_nbt(&self, _removed: &[Box<str>]) {}
    /// Called every tick for this entity.
    ///
    /// The `caller` parameter is a reference to the entity that initiated the tick.
    /// This can be the same entity the method is being called on (`self`),
    /// but in some scenarios (e.g., interactions or events), it might be a different entity.
    ///
    /// The `server` parameter provides access to the game server instance.
    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        if let Some(living) = self.get_living_entity() {
            living.tick(caller, server);
        } else {
            self.get_entity().tick(caller, server);
        }
    }

    #[must_use]
    fn resolve_dynamic_raw_id(
        &self,
        registry: &str,
        name: &str,
        static_fallback: impl FnOnce(&str) -> Option<u32>,
    ) -> Option<u32>
    where
        Self: Sized,
    {
        self.get_entity()
            .resolve_dynamic_raw_id(registry, name, static_fallback)
    }

    #[must_use]
    fn resolve_dynamic_entry_id(
        &self,
        registry: &str,
        raw_id: u32,
        static_fallback: impl FnOnce(u32) -> String,
    ) -> String
    where
        Self: Sized,
    {
        self.get_entity()
            .resolve_dynamic_entry_id(registry, raw_id, static_fallback)
    }

    fn as_any(&self) -> &dyn std::any::Any
    where
        Self: Sized,
    {
        self
    }

    fn get_item_steerable(&self) -> Option<&dyn crate::entity::item_steerable::ItemSteerable> {
        None
    }

    /// Who shot or threw this, for projectiles.
    fn get_projectile_owner(&self) -> Option<&projectile::owner::ProjectileOwner> {
        None
    }

    /// Vanilla `PrimedTnt.getOwner`, for primed TNT.
    fn get_tnt_owner(&self) -> Option<Arc<dyn EntityBase>> {
        None
    }

    /// Vanilla `Projectile.getOwner`.
    fn get_owner_entity(&self) -> Option<Arc<dyn EntityBase>> {
        self.get_projectile_owner()?
            .get(&self.get_entity().world.load())
    }

    fn get_eye_pos(&self) -> Vector3<f64> {
        self.get_entity().get_eye_pos()
    }

    fn get_looking_vector(&self) -> Vector3<f64> {
        let entity = self.get_entity();
        Vector3::from_yaw_pitch(entity.yaw.load(), entity.pitch.load())
    }

    fn get_component(
        &self,
        _component: pumpkin_data::data_component::DataComponent,
    ) -> Option<Box<dyn pumpkin_data::data_component_impl::DataComponentImpl>> {
        None
    }

    fn init_data_tracker(&self) {
        let entity = self.get_entity();

        // If the internal age is negative, it's a baby
        let is_baby = entity.age.load(Ordering::Relaxed) < 0;

        if is_baby {
            let mut bedrock_meta = SyncedActorDataList::new();
            bedrock_meta.set_flag(entity_data_key::FLAGS, entity_data_flag::BABY as u8, true);
            entity.set_synced_data(tracked_data::ageable_mob::DATA_BABY_ID, true);
            entity.send_bedrock_actor_data(&bedrock_meta);
        }
    }
    fn set_variant_name(&self, _name: &str) {}
    fn apply_implicit_component(
        &self,
        _component: pumpkin_data::data_component::DataComponent,
        _value: &str,
    ) {
    }
    fn set_sound_variant_name(&self, _name: &str) {}

    fn teleport(
        &self,
        position: Vector3<f64>,
        yaw: Option<f32>,
        pitch: Option<f32>,
        world: Arc<World>,
    ) {
        self.get_entity()
            .teleport_to_world(position, yaw, pitch, &world);
    }

    /// Vanilla `Entity.canUsePortal(false)`: not riding and alive (`LivingEntity` adds
    /// "not sleeping").
    fn can_use_portal(&self) -> bool {
        let entity = self.get_entity();
        if entity.is_removed() || entity.has_vehicle() {
            return false;
        }
        self.get_living_entity().is_none_or(|living| {
            !living.dead.load(Ordering::Relaxed) && entity.pose.load() != EntityPose::Sleeping
        })
    }

    /// Vanilla `Entity.canTeleport`: out of the End into the Overworld only when no player
    /// riding it still has the credits to see.
    fn can_teleport(&self, from: &World, to: &World) -> bool {
        if from.dimension != pumpkin_data::dimension::Dimension::THE_END
            || to.dimension != pumpkin_data::dimension::Dimension::OVERWORLD
        {
            return true;
        }
        self.get_entity()
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .all(|passenger| {
                passenger
                    .get_player()
                    .is_none_or(|player| player.seen_credits.load(Ordering::Relaxed))
            })
    }

    /// Called after a portal moved this entity (vanilla `teleport(TeleportTransition)`
    /// overrides, such as `PrimedTnt.setUsedPortal`).
    fn on_portal_teleport(&self) {}

    fn is_pushed_by_fluids(&self) -> bool {
        true
    }

    /// Whether the entity is immune from explosion knockback and damage
    fn is_immune_to_explosion(&self) -> bool {
        false
    }

    fn get_gravity(&self) -> f64 {
        0.0
    }

    /// Extra metadata to accompany this entity when spawned for Bedrock clients (e.g. falling block variant, TNT fuse).
    fn entity_bedrock_spawn_metadata(&self) -> Option<SyncedActorDataList> {
        None
    }

    /// Bedrock network Y above the feet. Endstone `getBaseOffset`.
    fn bedrock_y_offset(&self) -> f64 {
        0.0
    }

    fn bedrock_pos(&self) -> Vector3<f64> {
        self.get_entity()
            .pos
            .load()
            .add_raw(0.0, self.bedrock_y_offset(), 0.0)
    }

    /// Feet position of a Bedrock network position
    fn feet_from_bedrock_pos(&self, bedrock_pos: Vector3<f64>) -> Vector3<f64> {
        bedrock_pos.add_raw(0.0, -self.bedrock_y_offset(), 0.0)
    }

    /// What this entity can touch next tick; `None` means a conservative reach.
    fn audited_reach(&self) -> Option<crate::world::entity_islands::AuditedReach> {
        self.get_mob()
            .and_then(|mob| mob.get_mob_entity().audited_reach(mob))
    }

    fn get_mob(&self) -> Option<&dyn mob::Mob> {
        None
    }

    /// Called when the entity is removed for good (killed or discarded, not unloaded): chest and
    /// hopper vehicles spill what they carry (vanilla `ContainerEntity.chestVehicleRemoved`).
    fn drop_contents_on_removal(&self) {}

    fn has_container_inventory(&self) -> bool {
        false
    }

    fn get_container_inventory(&self) -> Option<Arc<dyn pumpkin_inventory::Inventory>> {
        None
    }

    /// Players are tracked by profile name, every other entity by its UUID.
    fn get_scoreboard_name(&self) -> String {
        self.get_player().map_or_else(
            || self.get_entity().entity_uuid.to_string(),
            |player| player.gameprofile.name.clone(),
        )
    }

    fn get_team(&self) -> Option<crate::world::scoreboard::Team> {
        if let Some(player) = self.get_player() {
            return player.get_team();
        }
        let world = self.get_entity().world.load();
        let scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if scoreboard.get_teams().is_empty() {
            return None;
        }
        scoreboard
            .get_entity_team(&self.get_scoreboard_name())
            .cloned()
    }

    /// The team name alone, which is all the ally checks need. Worth having because
    /// they run once per candidate of every target search, and a `Team` is expensive
    /// to clone.
    fn get_team_name(&self) -> Option<String> {
        if let Some(player) = self.get_player() {
            return player.get_team_name();
        }
        let world = self.get_entity().world.load();
        let scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if scoreboard.get_teams().is_empty() {
            return None;
        }
        scoreboard
            .get_entity_team(&self.get_scoreboard_name())
            .map(|team| team.name.clone())
    }

    fn considers_entity_as_ally(&self, other: &dyn EntityBase) -> bool {
        if let Some(considered) = self
            .get_mob()
            .and_then(|mob| mob.mob_considers_entity_as_ally(other, None))
        {
            return considered;
        }
        if let Some(tamable) = self.get_mob().and_then(mob::Mob::as_tamable)
            && let Some(considered) = tamable.tamable_considers_entity_as_ally(other)
        {
            return considered;
        }
        self.is_on_same_team(other)
    }

    fn is_on_same_team(&self, other: &dyn EntityBase) -> bool {
        let Some(team) = self.get_team_name() else {
            return false;
        };
        other.get_team_name().is_some_and(|other| other == team)
    }

    fn tick_in_void(&self, _dyn_self: &dyn EntityBase) {
        self.get_entity().remove();
    }

    /// Returns if damage was successful or not
    fn damage(&self, caller: &dyn EntityBase, amount: f32, damage_type: DamageType) -> bool {
        caller.damage_with_context(caller, amount, damage_type, None, None, None)
    }

    fn on_lightning_strike(
        &self,
        caller: &dyn EntityBase,
        lightning: &lightning::LightningBoltEntity,
    ) {
        // Vanilla `Entity.thunderHit`, every tick the bolt lives: one more fire tick, 8 seconds
        // of fire when that lit it (it was at -1), and 5 damage.
        let fire_ticks = &self.get_entity().fire_ticks;
        let remaining = fire_ticks.load(Ordering::Relaxed) + 1;
        fire_ticks.store(remaining, Ordering::Relaxed);
        if remaining == 0 {
            self.set_on_fire_for_cause(8.0, CombustCause::Lightning);
        }
        let cause = lightning.get_cause();
        self.damage_with_context(
            caller,
            5.0,
            DamageType::LIGHTNING_BOLT,
            None,
            Some(lightning),
            cause.as_deref().map(|p| p as &dyn EntityBase),
        );
    }

    /// Leashed by four points when the holder supports it (horses, sniffers).
    fn support_quad_leash(&self) -> bool {
        false
    }

    /// Holds a leash by four points (ghasts).
    fn support_quad_leash_as_holder(&self) -> bool {
        false
    }

    fn leash_snap_distance(&self) -> f64 {
        Entity::LEASH_SNAP_DISTANCE
    }

    fn leash_elastic_distance(&self) -> f64 {
        Entity::LEASH_ELASTIC_DISTANCE
    }

    fn is_spectator(&self) -> bool {
        false
    }

    /// Called on the old holder after an entity leashed to it was unleashed.
    fn notify_leashee_removed(&self) {}

    /// Vanilla `Entity.canInteractWithLevel`, using `LivingEntity.isAlive` for living entities.
    fn can_interact_with_level(&self) -> bool {
        self.get_living_entity()
            .map_or_else(|| self.get_entity().is_alive(), LivingEntity::is_alive)
            && !self.is_spectator()
    }

    fn can_be_seen_by_anyone(&self) -> bool {
        self.get_living_entity()
            .is_some_and(|living| !self.is_spectator() && living.is_alive())
    }

    fn is_visible_and_vulnerable(&self) -> bool {
        self.get_living_entity()
            .is_some_and(|living| !living.entity.is_invulnerable())
            && self.can_be_seen_by_anyone()
    }

    fn can_be_seen_as_enemy(&self) -> bool {
        self.is_visible_and_vulnerable()
    }

    fn is_stepping_carefully(&self) -> bool {
        self.get_entity().is_sneaking()
    }

    fn dampens_vibrations(&self) -> bool {
        false
    }

    fn is_collidable(&self, _entity: Option<Box<dyn EntityBase>>) -> bool {
        false
    }

    fn can_hit(&self) -> bool {
        false
    }

    /// Called while the entity is at the top of a bubble column. Projectiles get the uncapped push.
    fn on_above_bubble_column(&self, drag_down: bool, pos: &BlockPos) {
        let entity = self.get_entity();
        if self.get_projectile_owner().is_some() {
            bubble_column::push_projectile(entity, drag_down, true);
        } else {
            bubble_column::push_entity(entity, drag_down, true);
        }
        bubble_column::send_bubble_column_particles(&entity.world.load(), pos);
    }

    /// Called while the entity is inside a bubble column, below its top.
    fn on_inside_bubble_column(&self, drag_down: bool) {
        let entity = self.get_entity();
        if self.get_projectile_owner().is_some() {
            bubble_column::push_projectile(entity, drag_down, false);
        } else {
            bubble_column::push_entity(entity, drag_down, false);
        }
    }

    /// Whether a projectile bounces back off the world border instead of hitting it, like arrows and bobbers.
    fn should_bounce_on_world_border(&self) -> bool {
        false
    }

    /// Lets the exploding entity change how much a block resists its explosion.
    fn get_block_explosion_resistance(&self, _block: &Block, resistance: f32) -> f32 {
        resistance
    }

    fn can_be_hit_by_projectile(&self) -> bool {
        self.get_entity().is_alive() && self.can_hit()
    }

    /// Vanilla `Entity.fallDistance` of a non-living entity: [`Entity::fall_distance`] unless
    /// it keeps its own (falling blocks).
    fn own_fall_distance(&self) -> Option<&AtomicCell<f64>> {
        Some(&self.get_entity().fall_distance)
    }

    /// Vanilla `Entity.checkFallDamage` of a non-living entity, from `move`.
    fn check_fall_damage(&self, caller: &dyn EntityBase, on_ground: bool) {
        if let Some(living) = caller.get_living_entity() {
            living.check_fall_damage(caller, on_ground);
        } else {
            default_check_fall_damage(caller, on_ground);
        }
    }

    /// Vanilla `Entity.causeFallDamage` of a non-living entity: only its passengers take it.
    fn cause_non_living_fall_damage(
        &self,
        caller: &dyn EntityBase,
        fall_distance: f32,
        damage_modifier: f32,
        damage_type: pumpkin_data::damage::DamageType,
    ) -> bool {
        if caller
            .get_entity()
            .entity_type
            .has_tag(&tag::EntityType::MINECRAFT_FALL_DAMAGE_IMMUNE)
        {
            return false;
        }
        propagate_fall_to_passengers(
            caller.get_entity(),
            fall_distance,
            damage_modifier,
            damage_type,
        );
        false
    }

    /// What a projectile hitting this entity does instead of hitting it.
    fn deflection(&self, _projectile: &dyn EntityBase) -> ProjectileDeflection {
        projectile_deflection::default_deflection(self.get_entity())
    }

    /// Whether a projectile that hit this entity bounces off or stops, `was_hurt` telling if the
    /// hit did damage. Endermen let missed projectiles fly on.
    fn projectile_receives_side_effects_on_hit(&self, _was_hurt: bool) -> bool {
        true
    }

    /// Whether this projectile accepts a deflection right now.
    fn can_be_deflected(&self) -> bool {
        true
    }

    /// Runs after this projectile was deflected, `by_attack` when a player hit it.
    fn on_deflection(&self, _by_attack: bool) {}

    /// The horizontal direction a living entity hit by this projectile is pushed away from.
    /// `None` for anything that isn't a projectile.
    fn hurt_knockback_direction(&self, _hurt: &Entity) -> Option<(f64, f64)> {
        self.get_projectile_owner().map(|_| {
            let velocity = self.get_entity().velocity.load();
            (velocity.x, velocity.z)
        })
    }

    fn is_immobile(&self) -> bool {
        self.get_living_entity()
            .is_some_and(LivingEntity::is_dead_or_dying)
    }

    fn is_effective_ai(&self) -> bool {
        self.get_mob()
            .is_none_or(|mob| !mob.get_mob_entity().is_no_ai())
    }

    fn get_controlling_passenger(&self) -> Option<Arc<dyn EntityBase>> {
        None
    }

    /// The seat of `passenger` relative to this entity, when the extracted attachment points
    /// don't describe it.
    fn passenger_attachment_point(
        &self,
        _passenger: &dyn EntityBase,
        _index: usize,
    ) -> Option<Vector3<f64>> {
        None
    }

    fn vehicle_attachment_point(&self, _vehicle: &dyn EntityBase) -> Option<Vector3<f64>> {
        None
    }

    fn on_rider_positioned(&self, _passenger: &dyn EntityBase) {}

    /// Vanilla `addPassenger` override, run after `passenger` mounted this entity.
    fn on_passenger_added(&self, _passenger: &dyn EntityBase, _was_vehicle: bool) {}

    /// Vanilla `removePassenger` override, run after `passenger` left this entity.
    fn on_passenger_removed(&self, _passenger: &dyn EntityBase) {}

    /// Vanilla `getDismountLocationForPassenger`, when it skips the usual search.
    fn custom_dismount_location(&self, _passenger: &dyn EntityBase) -> Option<Vector3<f64>> {
        None
    }

    fn hurt_gear_slots(&self, _gear: GearDamage) -> &'static [EquipmentSlot] {
        &[]
    }

    fn can_control_vehicle(&self) -> bool {
        !self
            .get_entity()
            .entity_type
            .has_tag(&tag::EntityType::MINECRAFT_NON_CONTROLLING_RIDER)
    }

    fn is_flutterer(&self) -> bool {
        false
    }

    fn set_sprinting(&self, is_sprinting: bool) {
        if let Some(living) = self.get_living_entity() {
            living.set_sprinting(is_sprinting);
        } else {
            self.get_entity().set_sprinting(is_sprinting);
        }
    }

    fn get_block_speed_factor(&self) -> f32 {
        self.get_living_entity().map_or_else(
            || self.get_entity().get_block_speed_factor(),
            LivingEntity::get_block_speed_factor,
        )
    }

    /// Vanilla `getSoundSource`.
    /// Vanilla `Entity.getWeaponItem`: what this entity hits with, if it hits with an item.
    fn weapon_item(&self) -> Option<ItemStack> {
        if let Some(player) = self.get_player() {
            return Some(player.inventory.held_item());
        }
        let living = self.get_living_entity()?;
        Some(
            living
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&EquipmentSlot::MAIN_HAND),
        )
    }

    fn sound_source(&self) -> SoundCategory {
        self.get_entity().entity_type.sound_source
    }

    /// Vanilla `Entity.playSound`: at the entity, in its sound source, unless it is silent.
    /// Vanilla `Entity.shouldPlayLavaHurtSound`.
    fn should_play_lava_hurt_sound(&self) -> bool {
        true
    }

    fn play_entity_sound(&self, sound: Sound, volume: f32, pitch: f32) {
        let entity = self.get_entity();
        if !entity.is_silent() {
            entity.world.load().play_sound_fine(
                sound,
                self.sound_source(),
                &entity.pos.load(),
                volume,
                pitch,
            );
        }
    }

    /// Vanilla `getMovementEmission`.
    fn movement_emission(&self) -> MovementEmission {
        self.get_entity().entity_type.movement_emission
    }

    /// Vanilla `nextStep`: the `move_dist` at which the next step sound and event happen.
    fn next_step(&self) -> f32 {
        self.get_entity().default_next_step()
    }

    /// Vanilla `playStepSound`.
    fn play_step_sound(&self, _pos: &BlockPos, state: &BlockState) {
        self.play_block_step_sound(state);
    }

    /// The base `Entity.playStepSound`: the step sound of the block walked on.
    fn play_block_step_sound(&self, state: &BlockState) {
        let entity = self.get_entity();
        if state.id.is_custom()
            && !entity.is_silent()
            && crate::block::custom::play_custom_sound(
                &entity.world.load(),
                state.id,
                &entity.pos.load(),
                crate::block::custom::SoundKind::Step,
                0.15,
                1.0,
            )
        {
            return;
        }
        let sound_type = state.get_sound_type();
        if let Some(step_sound) = sound_type.step_sound {
            self.play_entity_sound(step_sound, sound_type.volume * 0.15, sound_type.pitch);
        }
    }

    /// Vanilla `getSwimSound`.
    fn get_swim_sound(&self) -> Option<Sound> {
        self.get_entity().entity_type.swim_sound
    }

    /// Vanilla `playSwimSound`.
    fn play_swim_sound(&self, volume: f32) {
        self.play_default_swim_sound(volume);
    }

    /// The base `Entity.playSwimSound`.
    fn play_default_swim_sound(&self, volume: f32) {
        if let Some(sound) = self.get_swim_sound() {
            let pitch = (rand::random::<f32>() - rand::random::<f32>()).mul_add(0.4, 1.0);
            self.play_entity_sound(sound, volume, pitch);
        }
    }

    /// Vanilla `getSwimSplashSound`.
    fn get_swim_splash_sound(&self) -> Option<Sound> {
        self.get_entity().entity_type.swim_splash_sound
    }

    /// Vanilla `getSwimHighSpeedSplashSound`.
    fn get_swim_high_speed_splash_sound(&self) -> Option<Sound> {
        self.get_entity().entity_type.swim_high_speed_splash_sound
    }

    /// Vanilla `doWaterSplashEffect`, run when the entity enters water.
    fn do_water_splash_effect(&self, caller: &dyn EntityBase) {
        self.get_entity().water_splash_effect(caller);
    }

    /// Vanilla `LivingEntity.getFallSounds`: the small and big fall damage sounds.
    fn get_fall_sounds(&self) -> (Sound, Sound) {
        let entity_type = self.get_entity().entity_type;
        (
            entity_type
                .small_fall_sound
                .unwrap_or(Sound::EntityGenericSmallFall),
            entity_type
                .big_fall_sound
                .unwrap_or(Sound::EntityGenericBigFall),
        )
    }

    /// Vanilla `isFlapping`: whether moving through the air plays `on_flap` and emits `FLAP`.
    fn is_flapping(&self) -> bool {
        false
    }

    /// Vanilla `onFlap`.
    fn on_flap(&self) {}

    /// Vanilla `isOnRails`: rail-riding entities step even when not on the ground.
    fn is_on_rails(&self) -> bool {
        false
    }

    /// Custom Y-axis velocity drag multiplier applied during `travel_in_air`.
    /// Bats return `Some(0.6)` to match vanilla's `travel()` override.
    fn get_y_velocity_drag(&self) -> Option<f64> {
        None
    }

    fn java_spawn_metadata(&self, version: JavaMinecraftVersion) -> Option<Box<[u8]>> {
        if version < JavaMinecraftVersion::V_1_9 {
            let entity = self.get_entity();
            let shared_flags = entity.flags.load(Ordering::Relaxed);
            return (shared_flags != 0).then(|| {
                // (0 << 5) | 0 = 0 (type: byte, index: 0 flags), value, 127 (terminator)
                Box::<[u8]>::from([0x00u8, shared_flags as u8, 127u8])
            });
        }
        self.get_mob().map_or_else(
            || {
                let entity = self.get_entity();
                let shared_flags = entity.flags.load(Ordering::Relaxed);
                (shared_flags != 0).then(|| {
                    let mut buf = Vec::new();
                    let _ = Metadata::new(
                        pumpkin_data::tracked_data::entity::DATA_SHARED_FLAGS_ID,
                        shared_flags,
                    )
                    .write(&mut buf, &version);
                    buf.put_u8(255);
                    buf.into_boxed_slice()
                })
            },
            |mob| mob.mob_java_spawn_metadata(version),
        )
    }

    fn send_bedrock_spawn_packet(&self, client: &BedrockClient) {
        let entity = self.get_entity();
        let runtime_id = entity.entity_id as u64;
        let identifier = self
            .get_mob()
            .and_then(mob::Mob::mob_bedrock_identifier)
            .unwrap_or_else(|| entity_type_to_bedrock_identifier(entity.entity_type));
        let mut metadata = entity.bedrock_metadata();
        if let Some(extra_meta) = self.entity_bedrock_spawn_metadata() {
            metadata.merge(extra_meta);
        }
        if let Some(mob) = self.get_mob()
            && let Some(mob_metadata) = mob.mob_bedrock_spawn_metadata()
        {
            metadata.merge(mob_metadata);
        }
        let packet = CAddActor {
            target_actor_id: VarLong(runtime_id as i64),
            target_runtime_id: VarULong(runtime_id),
            actor_type: identifier.to_string(),
            position: self.bedrock_pos().to_f32_lossy(),
            velocity: entity.velocity.load().to_f32_lossy(),
            rotation: Vector2::new(entity.pitch.load(), entity.yaw.load()),
            y_head_rotation: entity.head_yaw.load(),
            y_body_rotation: entity.body_yaw.load(),
            attributes_list: Vec::new(),
            actor_data: metadata,
            // Bedrock `climate_variant` (pig/cow/chicken) is a behaviour pack property indexed by the
            // client's property list; left empty the client picks the variant (FORK_TODO item 1).
            synced_properties: PropertySyncData {
                int_entries_list: std::collections::HashMap::new(),
                float_entries_list: std::collections::HashMap::new(),
            },
            actor_links: entity.bedrock_actor_links(),
            passenger_of_block: None,
        };
        if let Ok(data) = client.serialize_packet(&packet) {
            client.try_enqueue_packet(data);
        }
    }

    fn send_java_spawn_packet(&self, client: &JavaClient) {
        let entity = self.get_entity();
        let metadata = self.java_spawn_metadata(CURRENT_MC_VERSION);
        let spawn_packet = entity.create_spawn_packet();
        if let Ok(data) = client.serialize_packet(&spawn_packet) {
            client.try_enqueue_packet(data);
        }
        if let Some(meta) = metadata {
            let meta_packet = CSetEntityMetadata::new(entity.entity_id.into(), meta);
            if let Ok(meta_data) = client.serialize_packet(&meta_packet) {
                client.try_enqueue_packet(meta_data);
            }
        }
        let holder = entity
            .get_leash_holder()
            .map(|holder| holder.get_entity().entity_id);
        if let Some(holder_id) = holder {
            let link_packet = pumpkin_protocol::java::client::play::CSetEntityLink::new(
                entity.entity_id,
                holder_id,
                true,
            );
            if let Ok(link_data) = client.serialize_packet(&link_packet) {
                client.try_enqueue_packet(link_data);
            }
        }
    }

    fn damage_with_context(
        &self,
        caller: &dyn EntityBase,
        amount: f32,
        damage_type: DamageType,
        position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        if let Some(living) = caller.get_living_entity() {
            return living.damage_with_context(
                caller,
                amount,
                damage_type,
                position,
                source,
                cause,
            );
        }
        false
    }

    /// Called when a player right-clicks this entity with an item.
    /// Called when a player right-clicks this entity with an item.
    /// Returns true if the interaction was handled.
    fn interact(&self, _player: &Arc<Player>, _item_stack: &mut ItemStack) -> bool {
        false
    }

    fn interact_with_hand(
        &self,
        player: &Arc<Player>,
        item_stack: &mut ItemStack,
        hand: pumpkin_util::Hand,
    ) -> Option<bool> {
        interact_with_shears(self, player, item_stack, hand)
    }

    /// Vanilla `Entity.interact(Player, InteractionHand, Vec3)` for entities that use where
    /// they were clicked (`location` is relative to the entity). `None` falls through to
    /// `interact_with_hand`; `Some(false)` stops the interaction.
    fn interact_at_location(
        &self,
        _player: &Arc<Player>,
        _item_stack: &mut ItemStack,
        _hand: pumpkin_util::Hand,
        _location: Vector3<f64>,
    ) -> Option<bool> {
        None
    }

    fn set_on_fire_for(&self, seconds: f32) {
        self.set_on_fire_for_cause(seconds, CombustCause::Other);
    }

    /// `set_on_fire_for` with the reason plugins see in `EntityCombustEvent`.
    fn set_on_fire_for_cause(&self, seconds: f32, cause: CombustCause) {
        let entity = self.get_entity();
        // Exclude fire-immune entities (ex. certain items) from burn damage
        if !entity.is_fire_immune() {
            self.set_on_fire_for_ticks_cause((seconds * 20.0).floor() as u32, cause);
        }
    }

    fn set_on_fire_for_ticks(&self, ticks: u32) {
        self.set_on_fire_for_ticks_cause(ticks, CombustCause::Other);
    }

    fn set_on_fire_for_ticks_cause(&self, ticks: u32, cause: CombustCause) {
        let entity = self.get_entity();
        let mut event = crate::plugin::api::events::entity::entity_combust::EntityCombustEvent::new(
            entity.entity_id,
            ticks as f32 / 20.0,
            cause,
        );
        if let Some(server) = entity.world.load().server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }
        // Vanilla `LivingEntity.igniteForTicks`: scaled by `burning_time` (Fire Protection).
        let ticks = self.get_living_entity().map_or(ticks, |living| {
            (f64::from(ticks)
                * living.get_attribute_value(&pumpkin_data::attributes::Attributes::BURNING_TIME))
            .ceil() as u32
        });
        if entity.fire_ticks.load(Ordering::Relaxed) < ticks as i32 {
            entity.fire_ticks.store(ticks as i32, Ordering::Relaxed);
        }
        // Vanilla `igniteForTicks` -> `clearFreeze`.
        entity.set_frozen_ticks(0);
    }

    /// Called when a player collides with an entity
    fn on_player_collision(&self, _player: &Arc<Player>) {}

    /// When false, world tick skips the player-touch scan for this entity.
    fn receives_player_touch(&self) -> bool {
        false
    }

    fn is_passenger(&self) -> bool {
        self.get_entity().has_vehicle()
    }

    fn is_vehicle(&self) -> bool {
        self.get_entity().has_passengers()
    }

    fn has_passenger(&self, other: &dyn EntityBase) -> bool {
        self.get_entity()
            .has_passenger(other.get_entity().entity_id)
    }

    /// Vanilla `Entity.getRootVehicle`: walk up the ride chain.
    fn root_vehicle_id(&self) -> i32 {
        let mut current_id = self.get_entity().entity_id;
        let mut vehicle = self.get_entity().get_vehicle();
        while let Some(ridden) = vehicle {
            current_id = ridden.get_entity().entity_id;
            vehicle = ridden.get_entity().get_vehicle();
        }
        current_id
    }

    /// Vanilla `Entity.getGraphRoot`: the root vehicle, for a dragon part that of its dragon.
    fn graph_root_id(&self) -> i32 {
        self.root_vehicle_id()
    }

    /// Vanilla `Entity.isPartOfSameEntityGraph`.
    fn is_part_of_same_entity_graph(&self, other: &dyn EntityBase) -> bool {
        self.graph_root_id() == other.graph_root_id()
    }

    /// Vanilla `Entity.isPassengerOfSameVehicle`.
    fn is_passenger_of_same_vehicle(&self, other: &dyn EntityBase) -> bool {
        self.root_vehicle_id() == other.root_vehicle_id()
    }

    fn move_entity(&self, caller: &dyn EntityBase, motion: Vector3<f64>) {
        self.get_entity().move_entity(caller, motion);
    }

    fn is_pushable(&self) -> bool {
        false
    }

    /// Vanilla `Entity.canBeCollidedWith`: solid for other entities' movement (boats, shulkers).
    fn can_be_collided_with(&self, _other: &dyn EntityBase) -> bool {
        false
    }

    /// Blocks this entity passes through for now (vanilla `MinecartCollisionContext`).
    fn ignored_block_collisions(&self) -> [Option<BlockPos>; 2] {
        [None; 2]
    }

    /// The path since the last call of a cart with the new movement, `None` for anything else.
    fn take_minecart_steps(
        &self,
    ) -> Option<Vec<pumpkin_protocol::java::client::play::MinecartStep>> {
        None
    }

    /// Vanilla `AbstractBoat.canVehicleCollide` movers (boats, minecarts) are also stopped by
    /// pushable entities, not only by ones that can be collided with.
    fn collides_with_pushables(&self) -> bool {
        false
    }

    /// Vanilla `LivingEntity.onClimbable`.
    fn on_climbable(&self) -> bool {
        self.get_living_entity()
            .is_some_and(living::LivingEntity::on_climbable)
    }

    fn is_ignoring_block_triggers(&self) -> bool {
        self.get_mob().is_some_and(mob::Mob::ignores_block_triggers)
    }

    fn push(&self, entity: &dyn EntityBase) {
        entity_push(self, entity);
    }

    fn on_hit(&self, _hit: crate::entity::projectile::ProjectileHit) {}

    fn set_paddle_state(&self, _left: bool, _right: bool) {}

    fn is_in_love(&self) -> bool {
        false
    }

    fn is_breeding_ready(&self) -> bool {
        false
    }

    fn reset_love(&self) {}

    fn set_breeding_cooldown(&self, _ticks: i32) {}

    fn is_panicking(&self) -> bool {
        false
    }

    fn get_entity(&self) -> &Entity;

    fn get_living_entity(&self) -> Option<&LivingEntity>;

    /// Whether this entity takes damage from water.
    fn is_sensitive_to_water(&self) -> bool {
        self.get_mob().is_some_and(mob::Mob::is_sensitive_to_water)
    }

    fn cast_any(&self) -> &dyn std::any::Any;

    fn get_item_entity(&self) -> Option<&ItemEntity> {
        None
    }

    /// The stack a projectile was shot or thrown as (vanilla
    /// `AbstractArrow.getPickupItemStackOrigin`, `ItemSupplier.getItem`).
    fn projectile_item(&self) -> Option<ItemStack> {
        None
    }

    fn get_player(&self) -> Option<&Player> {
        None
    }

    /// Should return the name of the entity without click or hover events.
    fn get_name(&self) -> TextComponent {
        let entity = self.get_entity();
        entity
            .custom_name
            .load()
            .as_ref()
            .clone()
            .unwrap_or(TextComponent::translate_cross(
                format!("entity.minecraft.{}", entity.entity_type.resource_name),
                format!("entity.minecraft.{}", entity.entity_type.resource_name),
                [],
            ))
    }

    /// Vanilla `Entity.getDisplayName`: `formatNameForTeam`, with hover and insertion.
    fn get_display_name(&self) -> TextComponent {
        let entity = self.get_entity();
        let mut name =
            entity
                .custom_name
                .load()
                .as_ref()
                .clone()
                .unwrap_or(TextComponent::translate_cross(
                    format!("entity.minecraft.{}", entity.entity_type.resource_name),
                    format!("entity.minecraft.{}", entity.entity_type.resource_name),
                    [],
                ));
        let name_clone = name.clone();
        name = team_formatted_name(&entity.world.load(), &self.get_scoreboard_name(), name);
        name = name.hover_event(HoverEvent::show_entity(
            entity.entity_uuid.to_string(),
            entity.entity_type.resource_name.into(),
            Some(name_clone),
        ));
        name = name.insertion(entity.entity_uuid.to_string());
        name
    }

    /// Kills the Entity.
    fn kill(&self, caller: &dyn EntityBase) {
        if self.get_living_entity().is_some() {
            caller.damage(caller, f32::MAX, DamageType::GENERIC_KILL);
        } else {
            // Vanilla `Entity.kill`: `remove(KILLED)` and an `entity_die` game event.
            let entity = self.get_entity();
            entity.emit_die_event(caller);
            entity.remove();
        }
    }

    fn get_experience_reward(&self, _killer: Option<&dyn EntityBase>) -> u32 {
        0
    }

    fn should_drop_loot(&self) -> bool {
        self.get_living_entity()
            .is_none_or(LivingEntity::should_drop_loot)
    }

    fn should_drop_experience(&self) -> bool {
        self.get_living_entity()
            .is_none_or(LivingEntity::should_drop_experience)
    }

    fn get_base_experience_reward(&self) -> u32 {
        0
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum RemovalReason {
    Killed,
    Discarded,
    UnloadedToChunk,
    UnloadedWithPlayer,
    ChangedDimension,
}

impl RemovalReason {
    #[must_use]
    pub const fn should_destroy(&self) -> bool {
        match self {
            Self::Killed | Self::Discarded => true,
            Self::UnloadedToChunk | Self::UnloadedWithPlayer | Self::ChangedDimension => false,
        }
    }

    #[must_use]
    pub const fn should_save(&self) -> bool {
        match self {
            Self::Killed | Self::Discarded | Self::UnloadedWithPlayer | Self::ChangedDimension => {
                false
            }
            Self::UnloadedToChunk => true,
        }
    }
}

// IMPORTANT: have that 1 and not 0 because fetch_add returns previous value and 0 would be invalid
static CURRENT_ID: AtomicI32 = AtomicI32::new(1);

/// Position, motion and packed rotation for spawn packets.
struct SpawnState {
    pos: Vector3<f64>,
    velocity: Vector3<f64>,
    pitch: u8,
    yaw: u8,
    head_yaw: u8,
}

const LEASH_AXIS_ELASTICITY: Vector3<f64> = Vector3::new(0.8, 0.2, 0.8);
const LEASH_TORSIONAL_ELASTICITY: f64 = 10.0;
const LEASH_STIFFNESS: f64 = 0.11;
const ENTITY_ATTACHMENT_POINT: Vector3<f64> = Vector3::new(0.0, 0.5, 0.5);
const LEASHER_ATTACHMENT_POINT: Vector3<f64> = Vector3::new(0.0, 0.5, 0.0);
const SHARED_QUAD_ATTACHMENT_POINTS: [Vector3<f64>; 4] = [
    Vector3::new(-0.5, 0.5, 0.5),
    Vector3::new(-0.5, 0.5, -0.5),
    Vector3::new(0.5, 0.5, -0.5),
    Vector3::new(0.5, 0.5, 0.5),
];

const LEASHABLE_SCAN_SIZE: f64 = 32.0;

pub fn can_have_a_leash_attached_to(leashee: &dyn EntityBase, holder: &dyn EntityBase) -> bool {
    let entity = leashee.get_entity();
    let holder = holder.get_entity();
    entity.entity_id != holder.entity_id
        && entity.leash_distance_to(holder) <= leashee.leash_snap_distance()
        && leashee.get_mob().is_none_or(mob::Mob::can_be_leashed)
}

pub fn leashable_in_area(
    world: &World,
    center: Vector3<f64>,
    holder_id: i32,
) -> Vec<Arc<dyn EntityBase>> {
    let half = Vector3::new(
        LEASHABLE_SCAN_SIZE / 2.0,
        LEASHABLE_SCAN_SIZE / 2.0,
        LEASHABLE_SCAN_SIZE / 2.0,
    );
    world
        .get_entities_at_box(&BoundingBox::new(center - half, center + half))
        .into_iter()
        .filter(|other| {
            other
                .get_entity()
                .get_leash_holder()
                .is_some_and(|holder| holder.get_entity().entity_id == holder_id)
        })
        .collect()
}

/// Rotates `vector` around the Y axis.
fn y_rot(vector: Vector3<f64>, angle: f32) -> Vector3<f64> {
    let cos = f64::from(angle.cos());
    let sin = f64::from(angle.sin());
    Vector3::new(
        vector.x * cos + vector.z * sin,
        vector.y,
        vector.z * cos - vector.x * sin,
    )
}

/// Attachment points for the entity's current pose and age, and the scale they grow with.
fn attachments_of(entity: &(impl EntityBase + ?Sized)) -> (&'static EntityAttachments, f64) {
    let base = entity.get_entity();
    let entity_type = base.entity_type;
    let living = entity.get_living_entity();
    let baby = living.is_some_and(LivingEntity::is_baby);
    let attachments = entity_type
        .pose_dimensions(base.pose.load(), baby)
        .map(|pose| &pose.attachments)
        .or_else(|| entity_type.baby_attachments.as_ref().filter(|_| baby))
        .unwrap_or(&entity_type.attachments);
    // The scale the current dimensions were built with, like vanilla's scaled attachments
    (attachments, f64::from(base.scale.load()))
}

pub(crate) fn attachment_point(point: [f64; 3], scale: f64, yaw: f32) -> Vector3<f64> {
    let [x, y, z] = point;
    y_rot(Vector3::new(x, y, z) * scale, -yaw.to_radians())
}

pub(crate) fn average_passenger_attachment(entity: &(impl EntityBase + ?Sized)) -> Vector3<f64> {
    let (attachments, scale) = attachments_of(entity);
    let points = attachments.passenger;
    if points.is_empty() {
        return Vector3::default();
    }
    points.iter().fold(Vector3::default(), |sum, point| {
        sum + Vector3::new(point[0], point[1], point[2])
    }) * (scale / points.len() as f64)
}

pub fn default_passenger_attachment_point(
    vehicle: &dyn EntityBase,
    index: usize,
) -> Option<Vector3<f64>> {
    let (seats, scale) = attachments_of(vehicle);
    let seat = *seats.passenger.get(index).or(seats.passenger.last())?;
    Some(attachment_point(
        seat,
        scale,
        vehicle.get_entity().yaw.load(),
    ))
}

/// Moves `passenger` onto its seat on `vehicle`.
pub fn position_rider(vehicle: &dyn EntityBase, passenger: &dyn EntityBase) {
    let vehicle_entity = vehicle.get_entity();
    let passenger_entity = passenger.get_entity();
    let Some(index) = vehicle_entity
        .passengers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .position(|other| other.get_entity().entity_id == passenger_entity.entity_id)
    else {
        return;
    };
    let Some(seat) = vehicle
        .passenger_attachment_point(passenger, index)
        .or_else(|| default_passenger_attachment_point(vehicle, index))
    else {
        return;
    };
    let offset = passenger
        .vehicle_attachment_point(vehicle)
        .unwrap_or_else(|| {
            let (own, own_scale) = attachments_of(passenger);
            attachment_point(own.vehicle, own_scale, passenger_entity.yaw.load())
        });
    let seat_pos = vehicle_entity.pos.load() + seat - offset;
    // Players place themselves on the seat client-side, so they never keep a position.
    let kept = if passenger.get_player().is_some() {
        None
    } else {
        passenger_entity
            .riding_offset
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .map(|(kept, _)| kept)
    };
    if let Some(kept) = kept {
        let target = vehicle_entity.pos.load() + kept;
        passenger_entity.set_pos(target);
        // Clients still draw the rider on the seat; a display is moved back in its translation.
        if let Some(display) = crate::entity::decoration::display::display_of(passenger) {
            display.set_riding_compensation(world_to_display_local(
                target - seat_pos,
                passenger_entity.yaw.load(),
                passenger_entity.pitch.load(),
            ));
        }
    } else {
        passenger_entity.set_pos(seat_pos);
    }
    vehicle.on_rider_positioned(passenger);
}

/// A world-space offset in a display's own frame: displays draw their transformation after
/// rotating by `-yaw` around Y and then `pitch` around X (vanilla `Display` renderer, fixed
/// billboard), so this undoes that rotation.
fn world_to_display_local(offset: Vector3<f64>, yaw: f32, pitch: f32) -> Vector3<f32> {
    let (yaw_sin, yaw_cos) = f64::from(yaw).to_radians().sin_cos();
    // Undo rotY(-yaw): rotate by +yaw.
    let x = offset.x * yaw_cos + offset.z * yaw_sin;
    let z = -offset.x * yaw_sin + offset.z * yaw_cos;
    // Undo rotX(pitch): rotate by -pitch.
    let (pitch_sin, pitch_cos) = f64::from(-pitch).to_radians().sin_cos();
    let y = offset.y * pitch_cos - z * pitch_sin;
    let z = offset.y * pitch_sin + z * pitch_cos;
    Vector3::new(x as f32, y as f32, z as f32)
}

/// Places every rider of `vehicle`, and their riders, after the vehicle has moved.
pub fn position_riders(vehicle: &dyn EntityBase) {
    let passengers = vehicle
        .get_entity()
        .passengers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    for passenger in passengers {
        position_rider(vehicle, passenger.as_ref());
        position_riders(passenger.as_ref());
    }
}

/// Whether the segment passes a shape: vanilla `VoxelShape.clip`, which also hits from inside.
fn center_passes_through(shape: &BoundingBox, from: Vector3<f64>, to: Vector3<f64>) -> bool {
    let delta = to - from;
    delta.length_squared() >= 1.0e-7
        && (shape.contains(from + delta * 0.001)
            || pumpkin_util::math::block_traversal::clip(shape, from, to).is_some())
}

/// Vanilla `ServerPlayer.isFallDamageResettingPortal`.
fn is_fall_damage_resetting_portal(world: &World, block: &Block) -> bool {
    block == &Block::END_PORTAL
        || block == &Block::END_GATEWAY
        || (block == &Block::NETHER_PORTAL
            && world
                .level_info
                .load()
                .game_rules
                .players_nether_portal_default_delay
                == 0)
}

/// Vanilla `Entity.fallDistance` of any entity: the living one, a falling block's own, else 0.
#[must_use]
pub fn fall_distance(entity: &dyn EntityBase) -> f64 {
    entity.get_living_entity().map_or_else(
        || entity.own_fall_distance().map_or(0.0, AtomicCell::load),
        |living| f64::from(living.fall_distance.load()),
    )
}

/// Sets vanilla `Entity.fallDistance` on an entity that tracks one.
pub fn set_fall_distance(entity: &dyn EntityBase, distance: f64) {
    if let Some(living) = entity.get_living_entity() {
        living.fall_distance.store(distance as f32);
    } else if let Some(own) = entity.own_fall_distance() {
        own.store(distance);
    }
}

/// Vanilla `Entity.resetFallDistance`, with `ServerPlayer`'s override: a player that was
/// falling triggers `FALL_FROM_HEIGHT` from where the fall started first.
pub fn reset_fall_distance(entity: &dyn EntityBase) {
    if let Some(player) = entity.get_player() {
        player.on_reset_fall_distance();
    }
    set_fall_distance(entity, 0.0);
}

/// Vanilla `Entity.causeFallDamage` through the entity's own override, living or not.
pub fn cause_fall_damage(
    entity: &dyn EntityBase,
    fall_distance: f32,
    damage_modifier: f32,
    damage_type: pumpkin_data::damage::DamageType,
) -> bool {
    entity.get_living_entity().map_or_else(
        || entity.cause_non_living_fall_damage(entity, fall_distance, damage_modifier, damage_type),
        |living| living.handle_fall_damage(entity, fall_distance, damage_modifier, damage_type),
    )
}

/// Vanilla `propagateFallToPassengers`: every passenger, living or not, takes the fall.
pub fn propagate_fall_to_passengers(
    vehicle: &Entity,
    fall_distance: f32,
    damage_modifier: f32,
    damage_type: pumpkin_data::damage::DamageType,
) {
    let passengers = vehicle
        .passengers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    for passenger in passengers {
        cause_fall_damage(
            passenger.as_ref(),
            fall_distance,
            damage_modifier,
            damage_type,
        );
    }
}

/// Vanilla `Entity.checkFallDamage`: landing hands the fall to the block's `fallOn` and sends
/// `HIT_GROUND`.
/// Vanilla `Entity.lavaHurt`: 4 lava damage, and `GENERIC_BURN` when it lands.
pub fn lava_hurt(entity: &dyn EntityBase) {
    if entity.get_entity().is_fire_immune() {
        return;
    }
    if entity.damage(entity, 4.0, DamageType::LAVA) && entity.should_play_lava_hurt_sound() {
        entity.play_entity_sound(
            Sound::EntityGenericBurn,
            0.4,
            2.0 + rand::random::<f32>() * 0.4,
        );
    }
}

pub fn default_check_fall_damage(caller: &dyn EntityBase, on_ground: bool) {
    let Some(stored) = caller.own_fall_distance() else {
        return;
    };
    if !on_ground {
        return;
    }
    let entity = caller.get_entity();
    let fall_distance = stored.load();
    if fall_distance > 0.0 {
        let world = entity.world.load_full();
        let block = world.get_block(&entity.get_pos_with_y_offset(0.2).0);
        world
            .block_registry
            .on_landed_upon(block, &world, fall_distance as f32, caller);
        world.emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::HitGround.name(),
            entity.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(caller),
            },
        );
    }
    stored.store(0.0);
}

/// Vanilla `Entity.tick` with `commonTick` in front of it.
pub fn common_tick(entity: &dyn EntityBase, server: &Server) {
    let base = entity.get_entity();
    base.tick_count.fetch_add(1, Ordering::Relaxed);
    base.tick_invulnerable_time();
    entity.tick(entity, server);
}

/// Vanilla `ServerLevel.tickPassenger` for the riders of `vehicle`, right after its own tick.
///
/// Their own riders follow them. `ticks` is `entityTickList.contains`: a rider outside of it
/// neither ticks nor moves, and its riders don't either.
pub fn tick_passengers(
    vehicle: &dyn EntityBase,
    ticks: &(dyn Fn(&Entity) -> bool + Sync),
    server: &Server,
) {
    let vehicle_id = vehicle.get_entity().entity_id;
    let passengers = vehicle
        .get_entity()
        .passengers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    for passenger in passengers {
        let base = passenger.get_entity();
        // An earlier rider's tick can have removed or dismounted this one.
        if base.is_removed()
            || base
                .get_vehicle()
                .is_none_or(|current| current.get_entity().entity_id != vehicle_id)
        {
            base.stop_riding();
            continue;
        }
        if passenger.get_player().is_none() && !ticks(base) {
            continue;
        }
        ride_tick(passenger.as_ref(), server);
        tick_passengers(passenger.as_ref(), ticks, server);
    }
}

/// Vanilla `rideTick`: a rider ticks without motion and ends on its seat, without a fall.
pub fn ride_tick(entity: &dyn EntityBase, server: &Server) {
    let base = entity.get_entity();
    let before = base.pos.load();
    // Players already had their tick in the player phase.
    if entity.get_player().is_none() {
        base.velocity.store(Vector3::default());
        common_tick(entity, server);
    }
    if let Some(vehicle) = base.get_vehicle() {
        position_rider(vehicle.as_ref(), entity);
    }
    if entity.get_living_entity().is_some() {
        reset_fall_distance(entity);
    }
    if let Some(player) = entity.get_player() {
        player.check_riding_statistics(base.pos.load() - before);
    }
    if let Some(mob) = entity.get_mob() {
        mob.mob_ride_tick();
    }
}

/// The movement the server knows about: a player's last reported step, otherwise velocity.
fn known_movement(entity: &dyn EntityBase) -> Vector3<f64> {
    let base = entity.get_entity();
    if let Some(controller) = entity.get_controlling_passenger()
        && controller.get_player().is_some()
        && base.is_alive()
    {
        return controller.get_entity().movement.load();
    }
    if entity.get_player().is_some() {
        return base.movement.load();
    }
    base.velocity.load()
}

fn holder_movement(entity: &dyn EntityBase) -> Vector3<f64> {
    if entity
        .get_mob()
        .is_some_and(|mob| mob.get_mob_entity().is_no_ai())
    {
        Vector3::new(0.0, 0.0, 0.0)
    } else {
        known_movement(entity)
    }
}

/// What a leash did this tick, see [`Entity::tick_leash`].
pub enum LeashTick {
    NotLeashed,
    Snapped,
    Elastic(Arc<dyn EntityBase>),
    CloseRange(Arc<dyn EntityBase>),
}

/// Represents a non-living Entity (e.g. Item, Egg, Snowball...)
#[repr(C)]
pub struct Entity {
    /// A unique identifier for the entity
    pub entity_id: i32,
    /// A persistent, unique identifier for the entity
    pub entity_uuid: uuid::Uuid,
    /// The type of entity (e.g., player, zombie, item)
    pub entity_type: &'static EntityType,
    /// Paper `getEntitySpawnReason`: the reason of the last `finalize_spawn` (mobs only, not saved).
    pub spawn_reason: AtomicCell<Option<crate::entity::mob::spawn::EntitySpawnReason>>,
    /// Paper `getOrigin`: where the entity was first added to a world, with that world's UUID
    /// (saved as Paper's `Paper.Origin`/`Paper.OriginWorld`).
    pub origin: AtomicCell<Option<(Vector3<f64>, uuid::Uuid)>>,
    /// The world in which the entity exists.
    /// Uses `ArcSwap` to allow atomic updates when changing dimensions.
    pub world: ArcSwap<World>,
    /// The entity's current position in the world
    pub pos: AtomicCell<Vector3<f64>>,
    /// The last known position of the entity.
    pub last_pos: AtomicCell<Vector3<f64>>,
    /// The last movement vector
    pub movement: AtomicCell<Vector3<f64>>,
    /// The entity's position rounded to the nearest block coordinates
    pub block_pos: AtomicCell<BlockPos>,
    /// The block supporting the entity
    pub supporting_block_pos: AtomicCell<Option<BlockPos>>,
    /// The chunk coordinates of the entity's current position
    pub chunk_pos: AtomicCell<Vector2<i32>>,
    /// Indicates whether the entity is sneaking
    pub sneaking: AtomicBool,
    /// Indicates whether the entity is sprinting
    pub sprinting: AtomicBool,
    /// Indicates whether the entity is swimming
    pub swimming: AtomicBool,
    /// Indicates whether the entity is invisible
    pub invisible: AtomicBool,
    /// Indicates whether the entity is glowing
    pub glowing: AtomicBool,
    pub has_glowing_tag: AtomicBool,
    pub glowing_from_effect: AtomicBool,
    /// Indicates whether the entity is flying due to a fall
    pub fall_flying: AtomicBool,
    /// The entity's current velocity vector, aka knockback
    pub velocity: AtomicCell<Vector3<f64>>,
    /// Tracks a horizontal collision
    pub horizontal_collision: AtomicBool,
    pub vertical_collision: AtomicBool,
    /// Indicates whether the entity is on the ground (may not always be accurate).
    pub on_ground: AtomicBool,
    /// Indicates whether the entity is touching water
    pub touching_water: AtomicBool,
    /// Indicates the fluid height
    pub water_height: AtomicCell<f64>,
    /// Indicates whether the entity is touching lava
    pub touching_lava: AtomicBool,
    /// Indicates the fluid height
    pub lava_height: AtomicCell<f64>,
    /// The entity's yaw rotation (horizontal rotation) ← →
    pub yaw: AtomicCell<f32>,
    /// The entity's head yaw rotation (horizontal rotation of the head)
    pub head_yaw: AtomicCell<f32>,
    /// The entity's body yaw rotation (horizontal rotation of the body)
    pub body_yaw: AtomicCell<f32>,
    /// The entity's pitch rotation (vertical rotation) ↑ ↓
    pub pitch: AtomicCell<f32>,
    /// The entity's current pose (e.g., standing, sitting, swimming).
    pub pose: AtomicCell<EntityPose>,
    /// The bounding box of an entity (hitbox)
    pub bounding_box: EntityBoundingBox,
    ///The size (width and height) of the bounding box
    pub entity_dimension: AtomicCell<EntityDimensions>,
    /// Vanilla `getDefaultDimensions` when it differs from the type size (baby, slime, ...)
    default_dimensions: AtomicCell<Option<EntityDimensions>>,
    /// Vanilla `LivingEntity.getScale` (`Attributes.SCALE`). 1.0 for non-living.
    pub scale: AtomicCell<f32>,
    /// Whether this entity is invulnerable to all damage (vanilla `permanentlyInvulnerable`,
    /// saved as `Invulnerable`).
    pub invulnerable: AtomicBool,
    /// Vanilla `Entity.invulnerableTime`: ticks of temporary invulnerability (skeleton trap
    /// riders, an item dropped by a cushion struck by lightning), counted down in `commonTick`
    /// and saved as `invulnerable_time`.
    pub invulnerable_time: AtomicI32,
    /// List of damage types this entity is immune to
    pub damage_immunities: std::sync::Mutex<Vec<DamageType>>,
    // Whether the entity is immune to fire (to disable visual fire and fire damage)
    pub fire_immune: AtomicBool,
    pub fire_ticks: AtomicI32,
    pub has_visual_fire: AtomicBool,
    /// The number of ticks the entity has been frozen (in powder snow)
    /// Max is 140 ticks (7 seconds). Increases by 1/tick in powder snow, decreases by 2/tick outside.
    pub frozen_ticks: AtomicI32,
    /// Paper `lockFreezeTicks`: the game leaves `frozen_ticks` alone (saved as `Paper.FreezeLock`).
    pub freeze_locked: AtomicBool,
    /// Set during block-collision processing when the entity is touching powder snow.
    pub is_in_powder_snow: AtomicBool,
    /// True if the entity was in powder snow during the previous tick.
    pub was_in_powder_snow: AtomicBool,
    pub removal_reason: AtomicCell<Option<RemovalReason>>,
    // The passengers that entity has
    pub passengers: std::sync::Mutex<Vec<Arc<dyn EntityBase>>>,
    /// The vehicle that entity is in
    pub vehicle: std::sync::Mutex<Option<Weak<dyn EntityBase>>>,
    /// The entity this entity is attached/leashed to (if any)
    pub leashed_to: std::sync::Mutex<Option<Weak<dyn EntityBase>>>,
    // Saving can happen after the weak holder expires. Read this UUID under `leashed_to`.
    saved_leash_holder: std::sync::Mutex<Option<Box<SavedLeashHolder>>>,
    pub delayed_leash: std::sync::Mutex<Option<DelayedLeash>>,
    /// Spin a taut leash gives the leashed entity, applied to its yaw each tick.
    leash_angular_momentum: AtomicCell<f64>,
    leash_release_cancelled: AtomicBool,
    /// Cooldown before entity can mount again after dismounting
    pub riding_cooldown: AtomicI32,
    /// Vanilla `moveDist`, `flyDist` and `nextStep`, which pace step sounds and movement game events.
    pub move_dist: AtomicCell<f32>,
    pub fly_dist: AtomicCell<f32>,
    pub next_step: AtomicCell<f32>,
    crystal_sound_intensity: AtomicCell<f32>,
    last_crystal_sound_play_tick: AtomicI32,
    /// Vanilla `AgeableMob.age`: negative while a baby, counting up to 0.
    pub age: AtomicI32,
    /// Vanilla `tickCount`: ticks since the entity was created.
    pub tick_count: AtomicI32,
    /// Vanilla `lastDamageSource` of a killed armor stand or `BlockAttachedEntity`: the id of
    /// the attacker, if the damage had one.
    pub destroyed_by: AtomicCell<Option<Option<i32>>>,

    pub current_biome: ArcSwap<&'static Biome>,
    pub last_biome_update_pos: AtomicCell<BlockPos>,

    pub portal_cooldown: AtomicU32,

    pub portal_manager: std::sync::Mutex<Option<PortalProcessor>>,
    /// Custom name for the entity
    pub custom_name: ArcSwap<Option<TextComponent>>,
    /// Indicates whether the entity's custom name is visible
    pub custom_name_visible: AtomicBool,
    pub blocks_building: bool,
    pub silent: AtomicBool,
    pub air_supply: AtomicI32,
    pub has_no_gravity: AtomicBool,
    /// Scoreboard tags attached to this entity, managed with `/tag`.
    /// Vanilla allows at most [`MAX_SCOREBOARD_TAGS`] tags per entity.
    pub scoreboard_tags: std::sync::Mutex<HashSet<String>>,
    /// The data send in the Entity Spawn packet
    pub data: AtomicI32,
    /// Stores entity boolean flags (on fire, sneaking, invisible, glowing, etc.)
    pub flags: std::sync::atomic::AtomicI8,
    /// Stores Bedrock-specific entity boolean flags (bit 0-63)
    pub bedrock_flags: std::sync::atomic::AtomicI64,
    /// Stores more Bedrock-specific entity boolean flags (bit 0-63)
    pub bedrock_flags_two: std::sync::atomic::AtomicI64,
    /// If true, the entity bypasses physics, collisions, and block effects (e.g. spectator, markers, display entities)
    pub no_physics: AtomicBool,
    /// Paper `Entity.isVisibleByDefault`: when `false`, only players that were told to show it
    /// see the entity (packet-style models, per-player holograms).
    pub visible_by_default: AtomicBool,
    /// Paper `Entity#isPersistent`: `false` keeps this entity out of chunk saves (plugin
    /// holograms and NPCs). Not written to NBT itself, like Paper's flag.
    pub saves_to_disk: AtomicBool,
    /// While riding, stay at the offset from the vehicle taken when mounting instead of the
    /// seat, and stay there when dismounting (plugin models and holograms built from displays).
    pub keep_position_while_riding: AtomicBool,
    /// The offset from the vehicle used while riding: `(offset, set_by_plugin)`. A captured
    /// offset is dropped on dismount; one a plugin set stays until cleared.
    pub riding_offset: std::sync::Mutex<Option<(Vector3<f64>, bool)>>,
    /// Item drops collected instead of spawned while a death is being resolved (for
    /// `EntityDeathEvent.drops`).
    pub captured_drops: std::sync::Mutex<Option<Vec<ItemStack>>>,
    /// Vanilla `firstTick`: true until the first base tick has run.
    pub first_tick: AtomicBool,
    pub synched_data: synched_entity_data::SynchedEntityData,
    /// Multiplies movement for one tick before being reset
    pub movement_multiplier: AtomicCell<Vector3<f64>>,
    /// Vanilla `needsSync`: tracker resyncs position and velocity of entities
    pub velocity_dirty: AtomicBool,
    /// velocity goes to the own client
    pub sync_velocity: AtomicBool,
    /// Vanilla `syncPosition`: a bounce the tracker records as a path step.
    pub sync_position: AtomicBool,
    /// Vanilla `SteppedInterpolationTracker.predictedDelta`: movement the client simulates
    /// itself (piston pushes); the tracker shifts its recorded steps by it.
    pub predicted_delta: AtomicCell<Vector3<f64>>,
    /// Vanilla `pistonDeltas` and `pistonDeltasGameTime`: how far pistons moved this entity
    /// on each axis this game tick.
    piston_deltas: AtomicCell<([f64; 3], i64)>,
    /// Vanilla `requiresPrecisePosition`: moves go out as absolute position syncs.
    pub requires_precise_position: AtomicBool,
    /// Unsent entity pushes on a player. Bedrock clients don't predict them, so they stay
    /// pending at full size until `SetActorMotion` can layer them on the last client delta.
    pub push_impulse: AtomicCell<Vector3<f64>>,
    /// Set when an Entity is to be removed but could still be referenced
    pub removed: AtomicBool,
    /// The last sent yaw value (encoded as u8) for change detection
    pub last_sent_yaw: AtomicU8,
    /// The last sent pitch value (encoded as u8) for change detection
    pub last_sent_pitch: AtomicU8,
    /// Delta base of the move packets. Vanilla `ServerEntity.positionCodec`.
    pub last_sent_pos: AtomicCell<Vector3<f64>>,
    /// Cache for the last sent head yaw byte
    pub last_sent_head_yaw: AtomicU8,
    /// Velocity last put on the wire. Vanilla `ServerEntity.lastSentMovement`.
    pub last_sent_velocity: AtomicCell<Vector3<f64>>,
    /// Persistent custom data container for plugins
    pub custom_data: std::sync::Mutex<NbtCompound>,
    /// Vanilla `Entity.fallDistance` of an entity without a fall distance of its own (items,
    /// boats, minecarts, ...); living entities and falling blocks keep theirs.
    pub fall_distance: AtomicCell<f64>,
    /// Vanilla `EntityFluidInteraction.Tracker.touchedWhileMoving` of water.
    pub touched_water_while_moving: AtomicBool,
    /// Vanilla `Entity.movementThisTick`: each `move` of the tick, for the block effects.
    pub movement_this_tick: std::sync::Mutex<std::collections::VecDeque<BlockMovement>>,
    /// When the next fire extinguished sound may play. Vanilla `extinguishSoundCooldown`.
    pub next_extinguish_sound_tick: AtomicI32,
}

/// Entity bounds that keep the world's spatial queries current when written.
pub struct EntityBoundingBox {
    value: AtomicCell<BoundingBox>,
    index: std::sync::RwLock<std::sync::Weak<crate::world::EntityIndex>>,
    is_player: bool,
    entity_id: i32,
}

impl EntityBoundingBox {
    fn new(world: &World, entity_id: i32, entity_type: &EntityType, bounds: BoundingBox) -> Self {
        Self {
            value: AtomicCell::new(bounds),
            index: std::sync::RwLock::new(Arc::downgrade(&world.entity_index)),
            is_player: entity_type == &EntityType::PLAYER,
            entity_id,
        }
    }

    /// Returns the current bounds.
    #[must_use]
    pub fn load(&self) -> BoundingBox {
        self.value.load()
    }

    /// Publishes bounds and their spatial index membership together.
    pub fn store(&self, bounds: BoundingBox) {
        let index = self
            .index
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(index) = index.upgrade() {
            if self.is_player {
                index.set_player_bounds(self.entity_id, &self.value, bounds);
            } else {
                index.set_bounds(self.entity_id, &self.value, bounds);
            }
        } else {
            self.value.store(bounds);
        }
    }

    fn set_index(&self, index: &Arc<crate::world::EntityIndex>) {
        let mut owner = self
            .index
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *owner = Arc::downgrade(index);
        if self.is_player {
            index.set_player_bounds(self.entity_id, &self.value, self.value.load());
        } else {
            index.set_bounds(self.entity_id, &self.value, self.value.load());
        }
    }
}

/// Result of `Entity::collide`.
pub(crate) struct Collision {
    /// Movement left after the blocks.
    pub movement: Vector3<f64>,
    /// Block landed on.
    pub supporting: Option<BlockPos>,
    /// A wall stopped X or Z.
    pub horizontal: bool,
    /// A block stopped Y.
    pub vertical: bool,
}

impl Collision {
    const fn free(movement: Vector3<f64>) -> Self {
        Self {
            movement,
            supporting: None,
            horizontal: false,
            vertical: false,
        }
    }
}

impl Entity {
    #[must_use]
    pub fn get_server(&self) -> Option<std::sync::Arc<Server>> {
        self.world.load().server.upgrade()
    }

    #[must_use]
    pub fn resolve_dynamic_raw_id(
        &self,
        registry: &str,
        name: &str,
        static_fallback: impl FnOnce(&str) -> Option<u32>,
    ) -> Option<u32> {
        self.get_server()
            .and_then(|s| {
                s.datapack_manager
                    .get_dynamic_registry_raw_id(registry, name)
            })
            .or_else(|| static_fallback(name))
    }

    #[must_use]
    pub fn resolve_dynamic_entry_id(
        &self,
        registry: &str,
        raw_id: u32,
        static_fallback: impl FnOnce(u32) -> String,
    ) -> String {
        self.get_server()
            .and_then(|s| {
                s.datapack_manager
                    .get_dynamic_registry_entry_id(registry, raw_id)
            })
            .unwrap_or_else(|| static_fallback(raw_id))
    }

    pub fn new(
        world: Arc<World>,
        position: Vector3<f64>,
        entity_type: &'static EntityType,
    ) -> Self {
        Self::from_uuid(Uuid::new_v4(), world, position, entity_type)
    }

    pub fn reserve_ids(count: i32) -> i32 {
        CURRENT_ID.fetch_add(count, Relaxed)
    }

    pub fn from_uuid(
        entity_uuid: uuid::Uuid,
        world: Arc<World>,
        position: Vector3<f64>,
        entity_type: &'static EntityType,
    ) -> Self {
        Self::from_uuid_with_id(
            CURRENT_ID.fetch_add(1, Relaxed),
            entity_uuid,
            world,
            position,
            entity_type,
        )
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one line per field of the struct literal"
    )]
    pub fn from_uuid_with_id(
        entity_id: i32,
        entity_uuid: uuid::Uuid,
        world: Arc<World>,
        position: Vector3<f64>,
        entity_type: &'static EntityType,
    ) -> Self {
        let floor_x = position.x.floor() as i32;
        let floor_y = position.y.floor() as i32;
        let floor_z = position.z.floor() as i32;

        let bounding_box_size = Self::type_dimensions(entity_type);

        let current_biome = world.get_biome(&BlockPos::new(floor_x, floor_y, floor_z));

        let bounding_box = EntityBoundingBox::new(
            &world,
            entity_id,
            entity_type,
            Self::make_bounding_box(entity_type, position, &bounding_box_size),
        );

        Self {
            entity_id,
            entity_uuid,
            entity_type,
            spawn_reason: AtomicCell::new(None),
            origin: AtomicCell::new(None),
            on_ground: AtomicBool::new(false),
            touching_water: AtomicBool::new(false),
            water_height: AtomicCell::new(0.0),
            touching_lava: AtomicBool::new(false),
            lava_height: AtomicCell::new(0.0),
            horizontal_collision: AtomicBool::new(false),
            vertical_collision: AtomicBool::new(false),
            pos: AtomicCell::new(position),
            last_pos: AtomicCell::new(position),
            movement: AtomicCell::new(Vector3::default()),
            block_pos: AtomicCell::new(BlockPos(Vector3::new(floor_x, floor_y, floor_z))),
            supporting_block_pos: AtomicCell::new(None),
            chunk_pos: AtomicCell::new(Vector2::new(
                get_section_cord(floor_x),
                get_section_cord(floor_z),
            )),
            sneaking: AtomicBool::new(false),
            swimming: AtomicBool::new(false),
            invisible: AtomicBool::new(false),
            glowing: AtomicBool::new(false),
            has_glowing_tag: AtomicBool::new(false),
            glowing_from_effect: AtomicBool::new(false),
            world: ArcSwap::new(world),
            sprinting: AtomicBool::new(false),
            fall_flying: AtomicBool::new(false),
            yaw: AtomicCell::new(0.0),
            head_yaw: AtomicCell::new(0.0),
            body_yaw: AtomicCell::new(0.0),
            pitch: AtomicCell::new(0.0),
            velocity: AtomicCell::new(Vector3::new(0.0, 0.0, 0.0)),
            pose: AtomicCell::new(EntityPose::Standing),
            bounding_box,
            entity_dimension: AtomicCell::new(bounding_box_size),
            default_dimensions: AtomicCell::new(None),
            fall_distance: AtomicCell::new(0.0),
            touched_water_while_moving: AtomicBool::new(false),
            movement_this_tick: std::sync::Mutex::new(std::collections::VecDeque::new()),
            next_extinguish_sound_tick: AtomicI32::new(0),
            scale: AtomicCell::new(1.0),
            invulnerable: AtomicBool::new(false),
            invulnerable_time: AtomicI32::new(0),
            damage_immunities: std::sync::Mutex::new(Vec::new()),
            data: AtomicI32::new(0),
            flags: std::sync::atomic::AtomicI8::new(0),
            bedrock_flags: std::sync::atomic::AtomicI64::new(0),
            bedrock_flags_two: std::sync::atomic::AtomicI64::new(0),
            fire_immune: AtomicBool::new(false),
            fire_ticks: AtomicI32::new(-1),
            has_visual_fire: AtomicBool::new(false),
            frozen_ticks: AtomicI32::new(0),
            freeze_locked: AtomicBool::new(false),
            is_in_powder_snow: AtomicBool::new(false),
            was_in_powder_snow: AtomicBool::new(false),
            removal_reason: AtomicCell::new(None),
            passengers: std::sync::Mutex::new(Vec::new()),
            vehicle: std::sync::Mutex::new(None),
            leashed_to: std::sync::Mutex::new(None),
            saved_leash_holder: std::sync::Mutex::new(None),
            delayed_leash: std::sync::Mutex::new(None),
            leash_angular_momentum: AtomicCell::new(0.0),
            leash_release_cancelled: AtomicBool::new(false),

            riding_cooldown: AtomicI32::new(0),
            move_dist: AtomicCell::new(0.0),
            fly_dist: AtomicCell::new(0.0),
            next_step: AtomicCell::new(1.0),
            crystal_sound_intensity: AtomicCell::new(0.0),
            last_crystal_sound_play_tick: AtomicI32::new(0),
            age: AtomicI32::new(0),
            tick_count: AtomicI32::new(0),
            current_biome: ArcSwap::new(Arc::new(current_biome)),
            last_biome_update_pos: AtomicCell::new(BlockPos::new(floor_x, floor_y, floor_z)),
            portal_cooldown: AtomicU32::new(0),
            portal_manager: std::sync::Mutex::new(None),
            custom_name: ArcSwap::new(Arc::new(None)),
            custom_name_visible: AtomicBool::new(false),
            blocks_building: false,
            silent: AtomicBool::new(false),
            air_supply: AtomicI32::new(breath::MAX_AIR),
            destroyed_by: AtomicCell::new(None),
            has_no_gravity: AtomicBool::new(false),
            scoreboard_tags: std::sync::Mutex::new(HashSet::new()),
            no_physics: AtomicBool::new(false),
            visible_by_default: AtomicBool::new(true),
            saves_to_disk: AtomicBool::new(true),
            keep_position_while_riding: AtomicBool::new(false),
            riding_offset: std::sync::Mutex::new(None),
            captured_drops: std::sync::Mutex::new(None),
            first_tick: AtomicBool::new(true),
            synched_data: synched_entity_data::SynchedEntityData::new(),
            movement_multiplier: AtomicCell::new(Vector3::default()),
            velocity_dirty: AtomicBool::new(true),
            sync_velocity: AtomicBool::new(false),
            sync_position: AtomicBool::new(false),
            predicted_delta: AtomicCell::new(Vector3::default()),
            piston_deltas: AtomicCell::new(([0.0; 3], i64::MIN)),
            requires_precise_position: AtomicBool::new(false),
            push_impulse: AtomicCell::new(Vector3::default()),
            removed: AtomicBool::new(false),
            last_sent_yaw: AtomicU8::new(0),
            last_sent_pitch: AtomicU8::new(0),
            last_sent_head_yaw: AtomicU8::new(0),
            last_sent_pos: AtomicCell::new(position),
            last_sent_velocity: AtomicCell::new(Vector3::default()),
            custom_data: std::sync::Mutex::new(NbtCompound::new()),
        }
    }

    /// Vanilla `Entity.push(x, y, z)`: adds to the motion and sets `needsSync`, so the tracker
    /// sends it with this tick's changes (watchers only for players, who predict their pushes).
    pub fn add_velocity(&self, velocity: Vector3<f64>) {
        self.velocity.store(self.velocity.load() + velocity);
        self.velocity_dirty.store(true, Ordering::SeqCst);
    }

    /// Vanilla `Entity.setDeltaMovement`: no packet of its own. The tracker sends the motion
    /// for entities that track deltas; use [`Self::mark_hurt`] (vanilla `hurtMarked`) to force
    /// a send, as Bukkit `setVelocity` does.
    pub fn set_velocity(&self, velocity: Vector3<f64>) {
        self.velocity.store(velocity);
    }

    /// Updates the world reference for this entity.
    /// Called when the entity changes dimensions (e.g., through a nether portal).
    pub fn set_world(&self, world: Arc<World>) {
        let block_pos = self.block_pos.load();
        let biome = world.get_biome(&block_pos);
        self.current_biome.store(Arc::new(biome));
        self.last_biome_update_pos.store(block_pos);
        self.bounding_box.set_index(&world.entity_index);
        self.world.store(world);
    }

    fn init_bedrock_flags(&self) {
        if self.bedrock_flags.load(Ordering::Relaxed) == 0 {
            self.bedrock_flags.fetch_or(
                (1i64 << entity_data_flag::HAS_GRAVITY)
                    | (1i64 << entity_data_flag::CLIMB)
                    | (1i64 << entity_data_flag::HAS_COLLISION)
                    | (1i64 << entity_data_flag::BREATHING),
                Ordering::Relaxed,
            );
        }
    }

    pub fn bedrock_metadata(&self) -> SyncedActorDataList {
        self.init_bedrock_flags();

        let mut metadata = SyncedActorDataList::new();
        let dimension = self.entity_dimension.load();
        metadata.set(
            entity_data_key::WIDTH,
            MetadataValue::Float(dimension.width),
        );
        metadata.set(
            entity_data_key::HEIGHT,
            MetadataValue::Float(dimension.height),
        );
        let is_baby = self.age.load(Relaxed) < 0;
        metadata.set(
            entity_data_key::SCALE,
            MetadataValue::Float(if is_baby { 0.5 } else { 1.0 }),
        );
        metadata.set(
            entity_data_key::FLAGS,
            MetadataValue::Int64(self.bedrock_flags.load(Ordering::Relaxed)),
        );
        metadata.set(
            entity_data_key::FLAGS_TWO,
            MetadataValue::Int64(self.bedrock_flags_two.load(Ordering::Relaxed)),
        );
        if is_baby {
            metadata.set_flag(entity_data_key::FLAGS, entity_data_flag::BABY as u8, true);
        }
        if self.silent.load(Relaxed) {
            metadata.set_flag(entity_data_key::FLAGS, entity_data_flag::SILENT as u8, true);
        }
        if self.has_no_gravity.load(Relaxed) {
            metadata.set_flag(
                entity_data_key::FLAGS,
                entity_data_flag::HAS_GRAVITY as u8,
                false,
            );
        }
        if self.has_vehicle() {
            metadata.set_flag(entity_data_key::FLAGS, entity_data_flag::RIDING as u8, true);
        }
        if let Ok(leash_guard) = self.leashed_to.try_lock()
            && let Some(holder) = leash_guard.as_ref().and_then(Weak::upgrade)
        {
            metadata.set(
                entity_data_key::LEASH_HOLDER,
                MetadataValue::Int64(i64::from(holder.get_entity().entity_id)),
            );
            metadata.set_flag(
                entity_data_key::FLAGS,
                entity_data_flag::LEASHED as u8,
                true,
            );
        }

        if let Some(name) = &**self.custom_name.load() {
            metadata.set(
                entity_data_key::NAME,
                MetadataValue::String(name.clone().get_text()),
            );
            if self.custom_name_visible.load(Ordering::Relaxed) {
                metadata.set_flag(
                    entity_data_key::FLAGS,
                    entity_data_flag::SHOW_NAME as u8,
                    true,
                );
                metadata.set_flag(
                    entity_data_key::FLAGS,
                    entity_data_flag::ALWAYS_SHOW_NAME as u8,
                    true,
                );
            }
        }

        metadata
    }

    #[must_use]
    pub fn bedrock_actor_links(&self) -> Vec<pumpkin_protocol::bedrock::client::common::ActorLink> {
        let Ok(passengers) = self.passengers.try_lock() else {
            return Vec::new();
        };
        passengers
            .iter()
            .enumerate()
            .map(
                |(idx, p)| pumpkin_protocol::bedrock::client::common::ActorLink {
                    ridden_unique_id: VarLong(i64::from(self.entity_id)),
                    rider_unique_id: VarLong(i64::from(p.get_entity().entity_id)),
                    link_type: if idx == 0 { 1 } else { 2 },
                    immediate: true,
                    rider_initiated: false,
                    vehicle_angular_velocity: 0.0,
                },
            )
            .collect()
    }

    /// One block of walking past the current distance.
    #[must_use]
    pub fn default_next_step(&self) -> f32 {
        (self.move_dist.load() as i32 + 1) as f32
    }

    /// The type's baby size for babies, its adult size otherwise.
    #[must_use]
    pub fn age_dimensions(entity_type: &EntityType, baby: bool) -> EntityDimensions {
        entity_type
            .baby_dimensions
            .filter(|_| baby)
            .unwrap_or_else(|| Self::type_dimensions(entity_type))
    }

    /// The type's default size, vanilla `EntityType.getDimensions`.
    #[must_use]
    pub const fn type_dimensions(entity_type: &EntityType) -> EntityDimensions {
        EntityDimensions {
            width: entity_type.dimension[0],
            height: entity_type.dimension[1],
            eye_height: entity_type.eye_height,
        }
    }

    /// Vanilla `makeBoundingBox`: wind charges sit 0.15 below their position.
    #[must_use]
    pub fn make_bounding_box(
        entity_type: &EntityType,
        position: Vector3<f64>,
        dimensions: &EntityDimensions,
    ) -> BoundingBox {
        let offset = if entity_type == &EntityType::WIND_CHARGE
            || entity_type == &EntityType::BREEZE_WIND_CHARGE
        {
            f64::from(0.15f32)
        } else {
            0.0
        };
        BoundingBox::new_from_pos(position.x, position.y - offset, position.z, dimensions)
    }

    /// Sets the entity's growth age. Negative values indicate that the entity is a baby.
    pub fn set_age(&self, age: i32) {
        let old_age = self.age.swap(age, Relaxed);
        if (old_age < 0) != (age < 0) {
            self.refresh_dimensions();
        }
    }

    /// Adds a scoreboard tag to this entity.
    ///
    /// Returns `false` if the entity already has the tag or already carries
    /// [`MAX_SCOREBOARD_TAGS`] tags.
    pub fn add_scoreboard_tag(&self, tag: &str) -> bool {
        let mut tags = self
            .scoreboard_tags
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tags.len() < MAX_SCOREBOARD_TAGS && tags.insert(tag.to_owned())
    }

    /// Removes a scoreboard tag from this entity.
    ///
    /// Returns `false` if the entity did not have the tag.
    pub fn remove_scoreboard_tag(&self, tag: &str) -> bool {
        self.scoreboard_tags
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(tag)
    }

    /// Sets a custom name for the entity, typically used with nametags
    pub fn set_custom_name(&self, name: TextComponent) {
        self.custom_name.store(Arc::new(Some(name.clone())));
        let mut bedrock_meta = SyncedActorDataList::new();
        bedrock_meta.set(
            entity_data_key::NAME,
            MetadataValue::String(name.clone().get_text()),
        );
        let visible = self.custom_name_visible.load(Ordering::Relaxed);
        bedrock_meta.set_flag(
            entity_data_key::FLAGS,
            entity_data_flag::SHOW_NAME as u8,
            visible,
        );
        bedrock_meta.set_flag(
            entity_data_key::FLAGS,
            entity_data_flag::ALWAYS_SHOW_NAME as u8,
            visible,
        );
        self.set_synced_data(tracked_data::entity::DATA_CUSTOM_NAME, Some(name));
        self.send_bedrock_actor_data(&bedrock_meta);
    }

    pub fn clear_custom_name(&self) {
        if self.custom_name.load().is_none() {
            return;
        }
        self.custom_name.store(Arc::new(None));
        let mut bedrock_meta = SyncedActorDataList::new();
        bedrock_meta.set(entity_data_key::NAME, MetadataValue::String(String::new()));
        self.set_synced_data(
            tracked_data::entity::DATA_CUSTOM_NAME,
            None::<TextComponent>,
        );
        self.send_bedrock_actor_data(&bedrock_meta);
    }

    pub fn set_custom_name_visible(&self, visible: bool) {
        self.custom_name_visible.store(visible, Ordering::Relaxed);
        let mut bedrock_meta = SyncedActorDataList::new();
        if let Some(name) = &**self.custom_name.load() {
            bedrock_meta.set(
                entity_data_key::NAME,
                MetadataValue::String(name.clone().get_text()),
            );
        }
        bedrock_meta.set_flag(
            entity_data_key::FLAGS,
            entity_data_flag::SHOW_NAME as u8,
            visible,
        );
        bedrock_meta.set_flag(
            entity_data_key::FLAGS,
            entity_data_flag::ALWAYS_SHOW_NAME as u8,
            visible,
        );
        self.set_synced_data(tracked_data::entity::DATA_CUSTOM_NAME_VISIBLE, visible);
        self.send_bedrock_actor_data(&bedrock_meta);
    }

    pub fn set_air_supply(&self, mut air: i32) {
        if air == self.air_supply.load(Relaxed) {
            return;
        }
        if let Some(server) = self.world.load().server.upgrade() {
            let mut event =
                crate::plugin::api::events::entity::entity_air_change::EntityAirChangeEvent::new(
                    self.entity_id,
                    air,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
            air = event.amount;
        }
        self.air_supply.store(air, Relaxed);
        self.set_synced_data(tracked_data::entity::DATA_AIR_SUPPLY_ID, VarInt(air));
    }

    pub fn is_silent(&self) -> bool {
        self.silent.load(Ordering::Relaxed)
    }

    pub fn set_silent(&self, silent: bool) {
        self.silent.store(silent, Ordering::Relaxed);
        self.set_synced_data(tracked_data::entity::DATA_SILENT, silent);
    }

    pub fn has_no_gravity(&self) -> bool {
        self.has_no_gravity.load(Ordering::Relaxed)
    }

    pub fn set_has_no_gravity(&self, no_gravity: bool) {
        self.has_no_gravity.store(no_gravity, Ordering::Relaxed);
        self.set_synced_data(tracked_data::entity::DATA_NO_GRAVITY, no_gravity);
    }

    /// Vanilla `hurtMarked` path: immediate, to watchers and self. A player's goes through
    /// `PlayerVelocityEvent`.
    pub fn send_velocity(&self) {
        if self.entity_type == &EntityType::PLAYER
            && let Some(player) = self.world.load().get_player_by_id(self.entity_id)
        {
            player.send_hurt_velocity();
            return;
        }
        self.send_velocity_to_watchers();
    }

    /// watchers only: Own client predicts its pushes.
    pub fn send_velocity_to_watchers(&self) {
        let velocity = self.velocity.load();
        self.last_sent_velocity.store(velocity);
        self.world.load().send_to_tracking_players_editioned(
            self,
            &CEntityVelocity::new(self.entity_id.into(), velocity),
            &CSetActorMotion {
                target_runtime_id: VarULong(self.entity_id as u64),
                motion: velocity.to_f32_lossy(),
                tick: VarULong(0),
            },
        );
    }

    /// Vanilla `sendChanges`: motion moved by more than 1e-7 since the last send, or just stopped.
    #[must_use]
    pub fn velocity_changed_since_sent(&self) -> bool {
        let velocity = self.velocity.load();
        let diff = (velocity - self.last_sent_velocity.load()).length_squared();
        diff > 1.0e-7 || (diff > 0.0 && velocity.length_squared() == 0.0)
    }

    /// next fuse velocity send includes self
    pub fn mark_hurt(&self) {
        self.sync_velocity.store(true, Ordering::SeqCst);
    }

    /// Vanilla `LivingEntity.getDimensions`: the pose size from data, else the scaled default.
    #[must_use]
    pub fn get_dimensions(&self, pose: EntityPose) -> EntityDimensions {
        let baby = self.age.load(Relaxed) < 0;
        if let Some(pose_dimensions) = self.entity_type.pose_dimensions(pose, baby) {
            // Vanilla `SLEEPING_DIMENSIONS` is fixed, so it ignores the scale
            if pose == EntityPose::Sleeping {
                return pose_dimensions.dimensions;
            }
            return pose_dimensions.dimensions.scale(self.scale.load());
        }
        let default = self
            .default_dimensions
            .load()
            .unwrap_or_else(|| Self::age_dimensions(self.entity_type, baby));
        // Vanilla `Warden.getDefaultDimensions`: fixed 1 high while in the ground, unscaled
        if self.entity_type == &EntityType::WARDEN
            && matches!(pose, EntityPose::Digging | EntityPose::Emerging)
        {
            return EntityDimensions::new(default.width, 1.0, 0.85);
        }
        default.scale(self.scale.load())
    }

    /// Vanilla `getEyeHeight`: of the current size, which follows the pose
    pub fn get_eye_height(&self) -> f64 {
        f64::from(self.entity_dimension.load().eye_height)
    }

    /// Updates the entity's position, block position, and chunk position.
    ///
    /// This function calculates the new position, block position, and chunk position based on the provided coordinates. If any of these values change, the corresponding fields are updated.
    pub fn set_pos(&self, new_position: Vector3<f64>) {
        // Vanilla `Shulker.setPos`: a shulker sits on the block grid unless it rides something
        let new_position = if self.entity_type == &EntityType::SHULKER && !self.has_vehicle() {
            Vector3::new(
                new_position.x.floor() + 0.5,
                (new_position.y + 0.5).floor(),
                new_position.z.floor() + 0.5,
            )
        } else {
            new_position
        };
        let pos = self.pos.load();
        if pos != new_position {
            self.pos.store(new_position);
            self.bounding_box.store(Self::make_bounding_box(
                self.entity_type,
                new_position,
                &self.entity_dimension.load(),
            ));

            let floor_x = new_position.x.floor() as i32;
            let floor_y = new_position.y.floor() as i32;
            let floor_z = new_position.z.floor() as i32;

            let block_pos = self.block_pos.load();
            let block_pos_vec = block_pos.0;
            if floor_x != block_pos_vec.x
                || floor_y != block_pos_vec.y
                || floor_z != block_pos_vec.z
            {
                let new_block_pos = Vector3::new(floor_x, floor_y, floor_z);
                let new_bp = BlockPos(new_block_pos);
                self.block_pos.store(new_bp);

                let world = self.world.load();
                let biome = world.get_biome(&new_bp);
                self.current_biome.store(Arc::new(biome));
                self.last_biome_update_pos.store(new_bp);

                let chunk_pos = self.chunk_pos.load();
                if get_section_cord(floor_x) != chunk_pos.x
                    || get_section_cord(floor_z) != chunk_pos.y
                {
                    self.chunk_pos.store(Vector2::new(
                        get_section_cord(new_block_pos.x),
                        get_section_cord(new_block_pos.z),
                    ));
                }
            }
        }
    }

    /// Returns entity rotation as vector
    pub fn rotation(&self) -> Vector3<f32> {
        let pitch_rad = self.pitch.load().to_radians();
        let yaw_rad = -self.yaw.load().to_radians();

        let cos_yaw = yaw_rad.cos();
        let sin_yaw = yaw_rad.sin();
        let cos_pitch = pitch_rad.cos();
        let sin_pitch = pitch_rad.sin();

        Vector3::new(sin_yaw * cos_pitch, -sin_pitch, cos_yaw * cos_pitch)
    }

    /// Changes this entity's pitch and yaw to look at target
    pub fn look_at(&self, target: Vector3<f64>) {
        let position = self.pos.load();
        let delta = target.sub(&position);
        let root = delta.x.hypot(delta.z);
        let pitch = wrap_degrees((-delta.y.atan2(root) as f32).to_degrees());
        let yaw = wrap_degrees((delta.z.atan2(delta.x) as f32).to_degrees() - 90.0);
        self.pitch.store(pitch);
        self.yaw.store(yaw);
    }

    pub(crate) fn default_portal_cooldown(&self) -> u32 {
        if self.entity_type == &EntityType::PLAYER {
            10
        } else {
            300
        }
    }

    #[must_use]
    pub fn root_vehicle_id(&self) -> i32 {
        let mut id = self.entity_id;
        let mut vehicle = self.get_vehicle();
        while let Some(current) = vehicle {
            id = current.get_entity().entity_id;
            vehicle = current.get_entity().get_vehicle();
        }
        id
    }

    /// Returns the block position of the block the (non-player) entity is standing on, if any.
    pub fn get_supporting_block_pos(&self) -> Option<BlockPos> {
        // Check if the entity is on the ground
        if !self.on_ground.load(Ordering::Relaxed) {
            return None;
        }

        self.supporting_block_pos.load()
    }

    /// Block collisions, then stepping up onto what was hit.
    #[expect(clippy::float_cmp)]
    pub(crate) fn adjust_movement_for_collisions(
        &self,
        movement: Vector3<f64>,
        caller: &dyn EntityBase,
    ) -> Vector3<f64> {
        let was_on_ground = self.on_ground.load(Ordering::SeqCst);
        let bounding_box = self.bounding_box.load();
        let movement_step = self.collide_bounding_box(movement, caller);

        let max_up_step = Self::max_up_step(caller);
        let horizontal_collision = movement.x != movement_step.x || movement.z != movement_step.z;
        let on_ground_after_collision = movement.y != movement_step.y && movement.y < 0.0;
        if max_up_step <= 0.0
            || !(on_ground_after_collision || was_on_ground)
            || !horizontal_collision
        {
            return movement_step;
        }

        let grounded_box = if on_ground_after_collision {
            bounding_box.shift(Vector3::new(0.0, movement_step.y, 0.0))
        } else {
            bounding_box
        };
        let mut step_up_box =
            grounded_box.expand_towards(movement.x, f64::from(max_up_step), movement.z);
        if !on_ground_after_collision {
            step_up_box = step_up_box.expand_towards(0.0, f64::from(-1.0E-5f32), 0.0);
        }
        let (mut colliders, _) = self.world.load().get_block_collisions(step_up_box, caller);
        colliders.extend(self.entity_collisions(step_up_box, caller));

        for step_height in Self::candidate_step_up_heights(
            &grounded_box,
            &colliders,
            max_up_step,
            movement_step.y as f32,
        ) {
            let step_from_ground = Self::collide_with_boxes(
                Vector3::new(movement.x, f64::from(step_height), movement.z),
                grounded_box,
                &colliders,
            );
            if step_from_ground.horizontal_length_squared()
                > movement_step.horizontal_length_squared()
            {
                let distance_to_ground = bounding_box.min.y - grounded_box.min.y;
                let stepped = step_from_ground - Vector3::new(0.0, distance_to_ground, 0.0);
                let on_ground = movement.y != stepped.y && movement.y < 0.0;
                self.vertical_collision
                    .store(movement.y != stepped.y, Ordering::SeqCst);
                self.on_ground.store(on_ground, Ordering::SeqCst);
                // Vanilla checks support after the step, the pre-step support is stale.
                let supporting = on_ground
                    .then(|| {
                        let area = Self::support_test_area(&bounding_box.shift(stepped))
                            .expand_towards(-stepped.x, 0.0, -stepped.z);
                        let (collisions, block_positions) =
                            self.world.load().get_block_collisions(area, caller);
                        Self::supporting_block_after(
                            &collisions,
                            &block_positions,
                            &bounding_box,
                            stepped,
                            self.pos.load(),
                        )
                    })
                    .flatten();
                self.supporting_block_pos.store(supporting);
                self.horizontal_collision.store(
                    movement.x != stepped.x || movement.z != stepped.z,
                    Ordering::SeqCst,
                );
                return stepped;
            }
        }

        movement_step
    }

    /// Only living entities step up, and a player-ridden mob steps at least one block.
    fn max_up_step(caller: &dyn EntityBase) -> f32 {
        if let Some(mob) = caller.get_mob()
            && let Some(step) = mob.mob_max_up_step()
        {
            return step;
        }
        let Some(living) = caller.get_living_entity() else {
            return 0.0;
        };
        let step_height =
            living.get_attribute_value(&pumpkin_data::attributes::Attributes::STEP_HEIGHT) as f32;
        if caller
            .get_controlling_passenger()
            .is_some_and(|passenger| passenger.get_player().is_some())
        {
            step_height.max(1.0)
        } else {
            step_height
        }
    }

    fn candidate_step_up_heights(
        bounding_box: &BoundingBox,
        colliders: &[BoundingBox],
        max_step_height: f32,
        step_height_to_skip: f32,
    ) -> Vec<f32> {
        let mut candidates: Vec<f32> = Vec::with_capacity(4);
        for collider in colliders {
            for coord in [collider.min.y, collider.max.y] {
                let relative_coord = (coord - bounding_box.min.y) as f32;
                if relative_coord < 0.0 || relative_coord == step_height_to_skip {
                    continue;
                }
                if relative_coord > max_step_height {
                    break;
                }
                if !candidates.contains(&relative_coord) {
                    candidates.push(relative_coord);
                }
            }
        }
        candidates.sort_by(f32::total_cmp);
        candidates
    }

    /// Resolves Y first, then the larger horizontal axis last.
    fn collide_with_boxes(
        movement: Vector3<f64>,
        bounding_box: BoundingBox,
        colliders: &[BoundingBox],
    ) -> Vector3<f64> {
        let axes = if movement.x.abs() < movement.z.abs() {
            [Axis::Y, Axis::Z, Axis::X]
        } else {
            [Axis::Y, Axis::X, Axis::Z]
        };
        let mut resolved = Vector3::new(0.0, 0.0, 0.0);
        for axis in axes {
            let mut amount = movement.get_axis(axis);
            if amount == 0.0 {
                continue;
            }
            let moved = bounding_box.shift(resolved);
            for collider in colliders {
                amount = Self::collide_axis(&moved, collider, axis, amount);
            }
            resolved.set_axis(axis, amount);
        }
        resolved
    }

    /// How far `moving` can travel along `axis` before it hits `other`.
    fn collide_axis(moving: &BoundingBox, other: &BoundingBox, axis: Axis, amount: f64) -> f64 {
        const EPSILON: f64 = 1.0E-7;
        let overlaps = [Axis::X, Axis::Y, Axis::Z]
            .into_iter()
            .filter(|&other_axis| other_axis != axis)
            .all(|other_axis| {
                moving.max.get_axis(other_axis) - EPSILON > other.min.get_axis(other_axis)
                    && moving.min.get_axis(other_axis) + EPSILON < other.max.get_axis(other_axis)
            });
        if !overlaps {
            return amount;
        }
        if amount > 0.0 && other.min.get_axis(axis) >= moving.max.get_axis(axis) - EPSILON {
            amount.min(other.min.get_axis(axis) - moving.max.get_axis(axis))
        } else if amount < 0.0 && other.max.get_axis(axis) <= moving.min.get_axis(axis) + EPSILON {
            amount.max(other.max.get_axis(axis) - moving.min.get_axis(axis))
        } else {
            amount
        }
    }

    fn collide_bounding_box(
        &self,
        movement: Vector3<f64>,
        caller: &dyn EntityBase,
    ) -> Vector3<f64> {
        self.vertical_collision.store(false, Ordering::SeqCst);
        if movement.length_squared() == 0.0 {
            return movement;
        }
        let collision = self.collide(movement, caller);
        // Vanilla `onGround`: stopped while moving down, even with no supporting block found.
        self.on_ground
            .store(collision.vertical && movement.y < 0.0, Ordering::SeqCst);
        self.supporting_block_pos.store(collision.supporting);
        self.horizontal_collision
            .store(collision.horizontal, Ordering::SeqCst);
        self.vertical_collision
            .store(collision.vertical, Ordering::SeqCst);
        collision.movement
    }

    /// Vanilla `Level.getEntityCollisions`: bounding boxes of the entities `caller` cannot move
    /// through (`Entity.canCollideWith`).
    fn entity_collisions(&self, area: BoundingBox, caller: &dyn EntityBase) -> Vec<BoundingBox> {
        let size = area.max.sub(&area.min);
        if (size.x + size.y + size.z) / 3.0 < 1.0e-7 {
            return Vec::new();
        }
        let world = self.world.load();
        let area = area.expand(1.0e-7, 1.0e-7, 1.0e-7);
        let collides = |other: &dyn EntityBase| {
            other.get_entity().entity_id != self.entity_id
                && (other.can_be_collided_with(caller)
                    || (caller.collides_with_pushables() && other.is_pushable()))
                && !caller.is_passenger_of_same_vehicle(other)
        };
        let mut boxes: Vec<BoundingBox> = world
            .get_entities_at_box(&area)
            .into_iter()
            .filter(|other| collides(other.as_ref()))
            .map(|other| other.get_entity().bounding_box.load())
            .collect();
        if caller.collides_with_pushables() {
            boxes.extend(
                world
                    .get_players_at_box(&area)
                    .into_iter()
                    .filter(|player| collides(player.as_ref()))
                    .map(|player| player.get_entity().bounding_box.load()),
            );
        }
        boxes
    }

    /// Vanilla `collide` without writing state.
    #[expect(clippy::float_cmp)]
    pub(crate) fn collide(&self, movement: Vector3<f64>, caller: &dyn EntityBase) -> Collision {
        let bounding_box = self.bounding_box.load();

        let (mut collisions, block_positions) = self
            .world
            .load()
            .get_block_collisions(bounding_box.stretch(movement), caller);
        collisions.extend(self.entity_collisions(bounding_box.stretch(movement), caller));

        if collisions.is_empty() {
            return Collision::free(movement);
        }

        // Vanilla `collideWithShapes`: Y, then the larger horizontal axis, on the already moved box.
        let order = if movement.x.abs() < movement.z.abs() {
            [Axis::Y, Axis::Z, Axis::X]
        } else {
            [Axis::Y, Axis::X, Axis::Z]
        };
        let mut adjusted_movement = Vector3::new(0.0, 0.0, 0.0);
        for axis in order {
            let wanted = movement.get_axis(axis);
            if wanted == 0.0 {
                continue;
            }
            let (allowed, _) =
                bounding_box
                    .shift(adjusted_movement)
                    .collide_along(axis, &collisions, wanted);
            adjusted_movement.set_axis(axis, allowed);
        }

        // Vanilla `Mth.equal`: sideways cuts under 1e-5 are not a collision.
        let horizontal = (movement.x - adjusted_movement.x).abs() >= 1.0e-5
            || (movement.z - adjusted_movement.z).abs() >= 1.0e-5;
        let vertical = adjusted_movement.y != movement.y;

        let supporting = if vertical && movement.y < 0.0 {
            Self::supporting_block_after(
                &collisions,
                &block_positions,
                &bounding_box,
                adjusted_movement,
                self.pos.load(),
            )
        } else {
            None
        };

        Collision {
            movement: adjusted_movement,
            supporting,
            horizontal,
            vertical,
        }
    }

    /// Vanilla `checkSupportingBlock`: a thin box under the final position, else under the start X/Z.
    fn supporting_block_after(
        collisions: &[BoundingBox],
        block_positions: &[(usize, BlockPos)],
        start_box: &BoundingBox,
        movement: Vector3<f64>,
        start_pos: Vector3<f64>,
    ) -> Option<BlockPos> {
        let test_area = Self::support_test_area(&start_box.shift(movement));
        let position = start_pos + movement;
        Self::find_supporting_block(collisions, block_positions, &test_area, &position).or_else(
            || {
                Self::find_supporting_block(
                    collisions,
                    block_positions,
                    &test_area.shift(Vector3::new(-movement.x, 0.0, -movement.z)),
                    &position,
                )
            },
        )
    }

    fn support_test_area(final_box: &BoundingBox) -> BoundingBox {
        BoundingBox::new(
            Vector3::new(final_box.min.x, final_box.min.y - 1.0e-6, final_box.min.z),
            Vector3::new(final_box.max.x, final_box.min.y, final_box.max.z),
        )
    }

    /// Vanilla `CollisionGetter.findSupportingBlock`: the colliding block closest to `position`.
    fn find_supporting_block(
        collisions: &[BoundingBox],
        block_positions: &[(usize, BlockPos)],
        area: &BoundingBox,
        position: &Vector3<f64>,
    ) -> Option<BlockPos> {
        let mut best: Option<(f64, BlockPos)> = None;
        let mut start = 0;
        for &(end, pos) in block_positions {
            if collisions[start..end].iter().any(|s| s.intersects(area)) {
                let distance = pos.to_centered_f64().squared_distance_to_vec(position);
                // Ties go to the larger position in vanilla `Vec3i.compareTo` order (y, z, x).
                let better = best.is_none_or(|(best_distance, best_pos)| {
                    distance < best_distance
                        || (distance == best_distance
                            && (best_pos.0.y, best_pos.0.z, best_pos.0.x)
                                < (pos.0.y, pos.0.z, pos.0.x))
                });
                if better {
                    best = Some((distance, pos));
                }
            }
            start = end;
        }
        best.map(|(_, pos)| pos)
    }

    /// Applies knockback to the entity, following vanilla Minecraft's mechanics.
    /// `LivingEntity.takeKnockback()`
    /// This function calculates the entity's new velocity based on the specified knockback strength and direction.
    ///
    /// Knockback resistance is not applied here, because it is a `LivingEntity`
    /// attribute and this is an `Entity` method. Callers modelling vanilla's
    /// `LivingEntity.knockback` scale `strength` with
    /// `combat::knockback_after_resistance` first; callers modelling vanilla's raw
    /// `Entity.push` (such as the ender dragon) pass `strength` unscaled.
    pub fn apply_knockback(&self, strength: f64, mut x: f64, mut z: f64, attacker: Option<&Self>) {
        if strength <= 0.0 {
            // No vanilla knockback, but plugins can still add one
            if let Some(knockback) =
                self.fire_knockback_events(strength, Vector3::default(), attacker)
                && knockback != Vector3::default()
            {
                self.velocity_dirty.store(true, Ordering::SeqCst);
                self.velocity.store(self.velocity.load() + knockback);
            }
            return;
        }

        // This has some vanilla magic

        while x.mul_add(x, z * z) < 1.0E-5 {
            x = (rand::random::<f64>() - rand::random::<f64>()) * 0.01;

            z = (rand::random::<f64>() - rand::random::<f64>()) * 0.01;
        }

        let var8 = Vector3::new(x, 0.0, z).normalize() * strength;

        let velocity = self.velocity.load();
        let target = Vector3::new(
            velocity.x / 2.0 - var8.x,
            if self.on_ground.load(Relaxed) {
                (velocity.y / 2.0 + strength).min(0.4)
            } else {
                velocity.y
            },
            velocity.z / 2.0 - var8.z,
        );
        let Some(knockback) = self.fire_knockback_events(strength, target - velocity, attacker)
        else {
            return;
        };
        self.velocity_dirty.store(true, Ordering::SeqCst);
        self.velocity.store(velocity + knockback);
    }

    /// Fires `EntityKnockbackEvent`, then `EntityKnockbackByEntityEvent` with an attacker
    /// -> `None` if cancelled, else the velocity change
    pub fn fire_knockback_events(
        &self,
        strength: f64,
        knockback: Vector3<f64>,
        attacker: Option<&Self>,
    ) -> Option<Vector3<f64>> {
        let Some(server) = self.world.load().server.upgrade() else {
            return Some(knockback);
        };
        let mut event =
            crate::plugin::api::events::entity::entity_knockback::EntityKnockbackEvent {
                entity_id: self.entity_id,
                hit_by_id: attacker.map(|attacker| attacker.entity_id),
                knockback,
                cancelled: false,
            };
        server.plugin_manager.fire_blocking(&server, &mut event);
        let mut knockback = event.knockback;
        let mut cancelled = event.cancelled;
        if let Some(attacker) = attacker {
            let mut event = crate::plugin::api::events::entity::entity_knockback_by_entity::EntityKnockbackByEntityEvent::new(
                self.entity_id,
                attacker.entity_id,
                strength,
                knockback.x,
                knockback.y,
                knockback.z,
            );
            event.cancelled = cancelled;
            server.plugin_manager.fire_blocking(&server, &mut event);
            knockback = Vector3::new(event.x, event.y, event.z);
            cancelled = event.cancelled;
        }
        (!cancelled).then_some(knockback)
    }

    // Part of LivingEntity.tickMovement() in yarn

    pub fn check_zero_velo(&self) {
        let mut motion = self.velocity.load();

        if self.entity_type == &EntityType::PLAYER {
            if motion.horizontal_length_squared() < 9.0E-6 {
                motion.x = 0.0;

                motion.z = 0.0;
            }
        } else {
            if motion.x.abs() < 0.003 {
                motion.x = 0.0;
            }

            if motion.z.abs() < 0.003 {
                motion.z = 0.0;
            }
        }

        if motion.y.abs() < 0.003 {
            motion.y = 0.0;
        }

        self.velocity.store(motion);
    }

    /// Vanilla `applyEffectsFromBlocks()`: the block effects of every `move` of this tick, then
    /// of what is left to the current position.
    pub fn tick_block_collisions(&self, caller: &dyn EntityBase) -> bool {
        let to = self.pos.load();
        let mut movements: Vec<BlockMovement> = self
            .movement_this_tick
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .drain(..)
            .collect();
        match movements.last() {
            None => {
                let mut from = self.last_pos.load();
                // A teleport is not a movement (vanilla resets the old position on teleporting)
                if (to - from).length_squared() > 16.0 * 16.0 {
                    from = to;
                }
                movements.push(BlockMovement::straight(from, to));
            }
            Some(last) if (last.to - to).length_squared() > f64::from(9.999_999_4e-11f32) => {
                movements.push(BlockMovement::straight(last.to, to));
            }
            Some(_) => {}
        }
        self.tick_block_collisions_along(caller, &movements, true)
    }

    /// Vanilla `applyEffectsFromBlocks(from, to)`: the block effects of one straight movement
    /// from `from` to here; the fall only counts with `accumulate_fall_distance`.
    pub fn tick_block_collisions_from(
        &self,
        caller: &dyn EntityBase,
        from: Vector3<f64>,
        accumulate_fall_distance: bool,
    ) -> bool {
        let to = self.pos.load();
        self.tick_block_collisions_along(
            caller,
            &[BlockMovement::straight(from, to)],
            accumulate_fall_distance,
        )
    }

    /// Vanilla `addMovementThisTick`: past 100 movements the first two merge.
    fn add_movement_this_tick(&self, movement: BlockMovement) {
        let mut movements = self
            .movement_this_tick
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if movements.len() >= 100
            && let (Some(first), Some(second)) = (movements.pop_front(), movements.pop_front())
        {
            movements.push_front(BlockMovement::straight(first.from, second.to));
        }
        movements.push_back(movement);
    }

    fn tick_block_collisions_along(
        &self,
        caller: &dyn EntityBase,
        movements: &[BlockMovement],
        accumulate_fall_distance: bool,
    ) -> bool {
        if !self.is_affected_by_blocks() {
            return false;
        }

        let bounding_box = self.bounding_box.load();
        let aabb = bounding_box.expand(-1.0e-7, -1.0e-7, -1.0e-7);

        let min = aabb.min_block_pos();
        let max = aabb.max_block_pos();

        let eye_height = self.get_eye_height();
        let eye_width = f64::from(self.width()) * 0.8;
        let mut eye_level_box = aabb;
        let shrink_x = (aabb.max.x - aabb.min.x - eye_width) / 2.0;
        let shrink_z = (aabb.max.z - aabb.min.z - eye_width) / 2.0;
        eye_level_box.min.x += shrink_x;
        eye_level_box.max.x -= shrink_x;
        eye_level_box.min.z += shrink_z;
        eye_level_box.max.z -= shrink_z;
        eye_level_box.min.y += eye_height;
        eye_level_box.max.y = eye_level_box.min.y;

        let mut suffocating = false;
        let world = self.world.load();

        for pos in BlockPos::iterate(min, max) {
            let state = world.get_block_state(&pos);
            if state.is_air() {
                continue;
            }

            let check_suffocation = !suffocating && state.is_suffocating();

            World::check_collision(
                &bounding_box,
                pos,
                state,
                check_suffocation,
                |collision_shape: &BoundingBox| {
                    if collision_shape.intersects(&eye_level_box) {
                        suffocating = true;
                    }
                },
            );
        }

        self.apply_effects_from_blocks(caller, &world, movements, accumulate_fall_distance);
        suffocating
    }

    /// Vanilla `checkInsideBlocks(from, to, ...)` for one straight part of a movement: the
    /// blocks met on the way, at most `max_iterations` traversal steps. Returns the steps used.
    #[expect(clippy::too_many_arguments)]
    fn check_inside_blocks(
        &self,
        caller: &dyn EntityBase,
        world: &Arc<World>,
        server: &Arc<crate::server::Server>,
        from: Vector3<f64>,
        to: Vector3<f64>,
        visited: &mut std::collections::HashSet<BlockPos>,
        max_iterations: i32,
    ) -> i32 {
        let delta = to - from;
        // The box at `to` (vanilla `makeBoundingBox(to)`), and where it started from.
        let target_box = self.bounding_box.load().shift(to - self.pos.load());
        let start_box = target_box.shift(delta * -1.0);
        let deflated = target_box.expand(-1.0e-5, -1.0e-5, -1.0e-5);
        let mut iterations = 0;
        pumpkin_util::math::block_traversal::for_each_block_intersected_between(
            from,
            to,
            &deflated,
            |pos, step| {
                if !self.is_alive() {
                    return false;
                }
                if step >= max_iterations {
                    return false;
                }
                iterations = step;
                let (block, state) = world.get_block_and_state(&pos);
                if state.is_air() {
                    return true;
                }
                let collision_shape = if block == &Block::POWDER_SNOW {
                    crate::block::blocks::powder_snow::inside_collision_shape_for_entity(
                        caller, &pos,
                    )
                } else {
                    world
                        .block_registry
                        .get_inside_collision_shape(block, world, state, &pos)
                };
                // `Shapes.block()` always counts; other shapes when swept into
                let full_block = BoundingBox::full_block();
                let full =
                    collision_shape.min == full_block.min && collision_shape.max == full_block.max;
                let collides = full
                    || pumpkin_util::math::block_traversal::collided_along_vector(
                        &start_box,
                        delta,
                        std::iter::once(collision_shape.at_pos(pos)),
                    );
                self.visit_water_while_moving(world, &pos, &start_box, delta);
                if !collides || !visited.insert(pos) {
                    return true;
                }
                // Paper `EntityInsideBlockEvent`
                if let Some(entity) = server
                    .plugin_manager
                    .has_handlers::<crate::plugin::api::events::entity::entity_inside_block::EntityInsideBlockEvent>()
                    .then(|| world.get_entity_by_id(self.entity_id))
                    .flatten()
                {
                    let mut event =
                        crate::plugin::api::events::entity::entity_inside_block::EntityInsideBlockEvent {
                            entity,
                            block: pos,
                            cancelled: false,
                        };
                    server.plugin_manager.fire_blocking(server, &mut event);
                    if event.cancelled {
                        return true;
                    }
                }
                if block == &Block::POWDER_SNOW {
                    self.is_in_powder_snow.store(true, Relaxed);
                }
                world
                    .block_registry
                    .on_entity_collision(block, world, caller, &pos, state, server);
                // Vanilla `Entity.onInsideBlock` (`ServerPlayer`: `ENTER_BLOCK`).
                if (block.has_tag(&tag::Block::MINECRAFT_FALL_DAMAGE_RESETTING)
                    && center_passes_through(&collision_shape.at_pos(pos), from, to))
                    || (caller.get_player().is_some()
                        && is_fall_damage_resetting_portal(world, block))
                {
                    reset_fall_distance(caller);
                }
                if let Some(player) = caller.get_player() {
                    player.trigger_advancement(
                        crate::entity::player::advancement::trigger::AdvancementTrigger::EnterBlock {
                            state,
                        },
                    );
                }
                true
            },
        );
        iterations + 1
    }

    /// Vanilla `checkInsideBlocks` for this tick's movements: every block the box passed
    /// through acts on the entity once, not only those it ends in.
    fn apply_effects_from_blocks(
        &self,
        caller: &dyn EntityBase,
        world: &Arc<World>,
        movements: &[BlockMovement],
        accumulate_fall_distance: bool,
    ) {
        let previous_fire_ticks = self.fire_ticks.load(Ordering::Relaxed);
        let was_on_fire = previous_fire_ticks > 0;
        // Vanilla `applyEffectsFromBlocks` starts with `stepOn` (living entities do this in
        // their own tick, with the player's client supporting block).
        if caller.get_living_entity().is_none() && self.on_ground.load(Ordering::Relaxed) {
            let (pos, block, state) = self.get_block_with_y_offset(0.2);
            world
                .block_registry
                .on_entity_step(block, world, caller, &pos, state, false);
        }
        let Some(server) = world.server.upgrade() else {
            return;
        };
        let mut visited = std::collections::HashSet::new();
        for movement in movements {
            let mut max_iterations = 16;
            let delta = movement.to - movement.from;
            match movement.axis_dependent {
                Some(original) if delta.length_squared() > 0.0 => {
                    // Vanilla `Direction.axisStepOrder`: Y, then the larger horizontal axis,
                    // then the smaller one.
                    let order: [usize; 3] = if original.x.abs() < original.z.abs() {
                        [1, 2, 0]
                    } else {
                        [1, 0, 2]
                    };
                    let mut pos = movement.from;
                    for axis in order {
                        let axis_move = [delta.x, delta.y, delta.z][axis];
                        if axis_move != 0.0 {
                            let mut to = pos;
                            match axis {
                                0 => to.x += axis_move,
                                1 => to.y += axis_move,
                                _ => to.z += axis_move,
                            }
                            max_iterations -= self.check_inside_blocks(
                                caller,
                                world,
                                &server,
                                pos,
                                to,
                                &mut visited,
                                max_iterations,
                            );
                            pos = to;
                        }
                    }
                }
                _ => {
                    max_iterations -= self.check_inside_blocks(
                        caller,
                        world,
                        &server,
                        movement.from,
                        movement.to,
                        &mut visited,
                        16,
                    );
                }
            }
            if max_iterations <= 0 {
                self.check_inside_blocks(
                    caller,
                    world,
                    &server,
                    movement.to,
                    movement.to,
                    &mut visited,
                    1,
                );
            }
        }
        if self.is_removed() {
            return;
        }
        // `isLocalInstanceAuthoritative`: a client checks the falls of what it moves itself
        if accumulate_fall_distance
            && caller.get_player().is_none()
            && caller
                .get_controlling_passenger()
                .is_none_or(|rider| rider.get_player().is_none())
        {
            self.update_fall_distance_and_check_fall_damage(
                caller,
                movements
                    .iter()
                    .map(|movement| movement.to.y - movement.from.y)
                    .sum(),
                self.on_ground.load(Ordering::SeqCst),
            );
        }
        if self.fire_ticks.load(Ordering::Relaxed) > 0 && self.is_in_rain() {
            self.extinguish();
        }
        let fire_ticks = self.fire_ticks.load(Ordering::Relaxed);
        if was_on_fire && fire_ticks <= 0 {
            self.play_on_fire_extinguished_sound(caller);
        }
        self.reset_fire_wait(fire_ticks, previous_fire_ticks);
    }

    /// Vanilla `applyEffectsFromBlocks`: an entity not burning (nor lit this tick) waits
    /// `getFireImmuneTicks` in fire before it catches: 20 ticks for players, none for
    /// anything else.
    fn reset_fire_wait(&self, fire_ticks: i32, previous_fire_ticks: i32) {
        let on_fire = fire_ticks > 0 && !self.is_fire_immune();
        if !on_fire && fire_ticks <= previous_fire_ticks {
            let immune_ticks = if self.entity_type == &EntityType::PLAYER {
                20
            } else {
                0
            };
            self.fire_ticks.store(-immune_ticks, Ordering::Relaxed);
        }
    }

    pub fn update_last_pos(&self) -> Vector3<f64> {
        let pos = self.pos.load();
        let old = self.last_pos.load();
        // A player's movement is its last client move, set by the move handlers
        if self.entity_type != &EntityType::PLAYER {
            self.movement.store(pos - old);
        }
        self.last_pos.store(pos);
        old
    }

    /// Vanilla `Entity.push(Vec3)`. A player's pushes are also kept apart for Bedrock,
    /// whose client doesn't predict them.
    pub fn push_by(&self, impulse: Vector3<f64>) {
        self.velocity.store(self.velocity.load() + impulse);
        self.velocity_dirty.store(true, Ordering::SeqCst);
        if self.entity_type == &EntityType::PLAYER {
            self.push_impulse.store(self.push_impulse.load() + impulse);
        }
    }

    /// `push_by` on the pusher in its own `pushEntities`, which stays off the Bedrock impulse.
    pub fn push_back_by(&self, impulse: Vector3<f64>) {
        self.velocity.store(self.velocity.load() + impulse);
        self.velocity_dirty.store(true, Ordering::SeqCst);
    }

    /// Vanilla `getKnownMovement`: a player's own client motion, otherwise the velocity.
    pub fn known_movement(&self) -> Vector3<f64> {
        if self.entity_type == &EntityType::PLAYER {
            self.movement.load()
        } else {
            self.velocity.load()
        }
    }

    // updateWaterState() in yarn

    pub(crate) fn update_fluid_state(&self, caller: &dyn EntityBase) {
        let world = self.world.load();
        let was_on_fire = self.fire_ticks.load(Ordering::Relaxed) > 0;
        for fluid in self.update_fluid_interaction(caller) {
            world
                .block_registry
                .on_entity_collision_fluid(fluid, caller);
        }
        if was_on_fire && self.fire_ticks.load(Ordering::Relaxed) <= 0 {
            self.play_on_fire_extinguished_sound(caller);
        }
    }

    /// Vanilla `Entity.updateFluidInteraction`: fluid flags and current push only, without the
    /// fluid's `entityInside` effects. Returns the fluids the entity is in.
    fn update_fluid_interaction(&self, caller: &dyn EntityBase) -> Vec<&'static Fluid> {
        let is_pushed = caller.is_pushed_by_fluids();
        self.touched_water_while_moving
            .store(false, Ordering::Relaxed);
        let mut fluids = BTreeMap::new();

        let water_push = Vector3::default();

        let water_n = 0;

        let lava_push = Vector3::default();

        let lava_n = 0;

        let mut fluid_push = [water_push, lava_push];

        let mut fluid_n = [water_n, lava_n];

        let mut in_fluid = [false, false];

        // The maximum fluid height found

        let mut fluid_height: [f64; 2] = [0.0, 0.0];

        let entity_box = self.bounding_box.load();
        let bounding_box = entity_box.expand(-0.001, -0.001, -0.001);

        let min = bounding_box.min_block_pos();

        let max = bounding_box.max_block_pos();

        let world = self.world.load();

        for x in min.0.x..=max.0.x {
            for y in min.0.y..=max.0.y {
                for z in min.0.z..=max.0.z {
                    let pos = BlockPos::new(x, y, z);

                    let (fluid, state) = world.get_fluid_and_fluid_state(&pos);

                    if fluid.id != Fluid::EMPTY.id {
                        let surface_y =
                            f64::from(world.get_fluid_height(&pos, fluid, &state)) + f64::from(y);

                        if surface_y >= bounding_box.min.y {
                            let marginal_height = surface_y - entity_box.min.y;
                            let i = usize::from(fluid.matches_type(&Fluid::LAVA));

                            fluid_height[i] = fluid_height[i].max(marginal_height);

                            in_fluid[i] = true;

                            if !is_pushed {
                                fluids.insert(fluid.id, fluid);

                                continue;
                            }

                            let mut fluid_velo = world.get_fluid_velocity(pos, fluid, &state);

                            if fluid_height[i] < 0.4 {
                                fluid_velo = fluid_velo * fluid_height[i];
                            }

                            fluid_push[i] += fluid_velo;

                            fluid_n[i] += 1;

                            fluids.insert(fluid.id, fluid);
                        }
                    }
                }
            }
        }

        let lava_speed = lava_push_speed(world.dimension.fast_lava);

        self.push_by_fluids([
            (WATER_PUSH_SPEED, fluid_push[0], fluid_n[0]),
            (lava_speed, fluid_push[1], fluid_n[1]),
        ]);

        let water_height = fluid_height[0];

        let in_water = in_fluid[0];

        if in_water
            && !self.touching_water.load(Ordering::SeqCst)
            && !self.first_tick.load(Ordering::Relaxed)
        {
            caller.do_water_splash_effect(caller);
        }

        self.water_height.store(water_height);

        self.touching_water.store(in_water, Ordering::SeqCst);

        let lava_height = fluid_height[1];

        let in_lava = in_fluid[1];

        self.lava_height.store(lava_height);

        self.touching_lava.store(in_lava, Ordering::SeqCst);

        // BTreeMap auto-sorts water before lava as in vanilla
        fluids.into_values().collect()
    }

    /// 26.4 `EntityFluidInteraction.applyCurrentsTo`: the currents of all fluids add up to one
    /// push, each given as its speed, summed flow and number of blocks.
    fn push_by_fluids(&self, currents: [(f64, Vector3<f64>, usize); 2]) {
        let mut impulse = Vector3::default();
        for (speed, flow, blocks) in currents {
            // `CurrentAccumulator.getImpulse`
            if blocks == 0 || flow.length_squared() < f64::from(1.0e-5f32) {
                continue;
            }
            let flow = if self.entity_type == &EntityType::PLAYER {
                flow * (1.0 / (blocks as f64))
            } else {
                flow.normalize()
            };
            impulse += flow * speed;
        }
        let velocity = self.velocity.load();
        let after = velocity + impulse;
        let length = impulse.length();
        // A push that would leave the entity almost still gets the minimum strength.
        if after.x.mul_add(after.x, after.z * after.z) < 9.0e-6
            && length > f64::from(1.0e-5f32)
            && length < 0.0045
        {
            impulse = impulse.normalize() * 0.0045;
        }
        self.velocity.store(velocity + impulse);
    }

    pub(crate) fn get_pos_with_y_offset(
        &self,
        offset: f64,
    ) -> (
        BlockPos,
        Option<&'static Block>,
        Option<&'static BlockState>,
    ) {
        self.get_pos_with_y_offset_from(self.supporting_block_pos.load(), offset)
    }

    /// Vanilla `getOnPos(offset)` with the given main supporting block.
    pub(crate) fn get_pos_with_y_offset_from(
        &self,
        supporting: Option<BlockPos>,
        offset: f64,
    ) -> (
        BlockPos,
        Option<&'static Block>,
        Option<&'static BlockState>,
    ) {
        if let Some(mut supporting_block) = supporting {
            let (block, state) = self.world.load().get_block_and_state(&supporting_block);
            // Vanilla `getOnPos`: fences (for small offsets), walls and fence gates are the
            // block itself, anything else is the block at the offset height.
            let keeps_supporting = offset <= 1.0e-5
                || (offset <= 0.5 && block.has_tag(&tag::Block::MINECRAFT_FENCES))
                || block.has_tag(&tag::Block::MINECRAFT_WALLS)
                || block.has_tag(&tag::Block::MINECRAFT_FENCE_GATES);
            if keeps_supporting {
                return (supporting_block, Some(block), Some(state));
            }
            supporting_block.0.y = (self.pos.load().y - offset).floor() as i32;
            return (supporting_block, None, None);
        }

        let mut block_pos = self.block_pos.load();

        block_pos.0.y = (self.pos.load().y - offset).floor() as i32;

        (block_pos, None, None)
    }

    fn get_block_with_y_offset(
        &self,
        offset: f64,
    ) -> (BlockPos, &'static Block, &'static BlockState) {
        let (pos, block, state) = self.get_pos_with_y_offset(offset);

        if let (Some(b), Some(s)) = (block, state) {
            (pos, b, s)
        } else {
            let (b, s) = self.world.load().get_block_and_state(&pos);

            (pos, b, s)
        }
    }

    // Entity.updateVelocity in yarn

    fn update_velocity_from_input(&self, movement_input: Vector3<f64>, speed: f64) {
        let final_input = self.movement_input_to_velocity(movement_input, speed);

        self.velocity.store(self.velocity.load() + final_input);
    }

    // Entity.movementInputToVelocity in yarn

    fn movement_input_to_velocity(&self, movement_input: Vector3<f64>, speed: f64) -> Vector3<f64> {
        let yaw = f64::from(self.yaw.load()).to_radians();

        let dist = movement_input.length_squared();

        if dist < 1.0e-7 {
            return Vector3::default();
        }

        let input = if dist > 1.0 {
            movement_input.normalize() * speed
        } else {
            movement_input * speed
        };

        let sin = yaw.sin();

        let cos = yaw.cos();

        Vector3::new(
            input.x.mul_add(cos, -(input.z * sin)),
            input.y,
            input.z.mul_add(cos, input.x * sin),
        )
    }

    /// Vanilla `Entity.getOnPos()`: the block this entity stands on.
    #[must_use]
    pub fn get_on_pos(&self) -> BlockPos {
        self.get_pos_with_y_offset(1.0e-5).0
    }

    #[must_use]
    pub fn get_block_pos_below_that_affects_my_movement(&self) -> BlockPos {
        self.get_pos_with_y_offset(0.500_001).0
    }

    #[must_use]
    #[expect(clippy::float_cmp)]
    pub fn get_block_speed_factor(&self) -> f32 {
        let world = self.world.load();
        let (block, _state) = world.get_block_and_state(&self.block_pos.load());
        let speed_factor_here = block.get_speed_factor();
        if block != &Block::WATER && block != &Block::BUBBLE_COLUMN {
            if speed_factor_here == 1.0 {
                let below_pos = self.get_block_pos_below_that_affects_my_movement();
                let (below_block, _below_state) = world.get_block_and_state(&below_pos);
                below_block.get_speed_factor()
            } else {
                speed_factor_here
            }
        } else {
            speed_factor_here
        }
    }

    #[expect(clippy::float_cmp)]
    fn get_jump_velocity_multiplier(&self) -> f32 {
        let f = self
            .world
            .load()
            .get_block(&self.block_pos.load())
            .jump_velocity_multiplier;

        let g = self
            .get_block_with_y_offset(0.500_001)
            .1
            .jump_velocity_multiplier;

        if f == 1f32 { g } else { f }
    }

    pub fn move_pos(&self, delta: Vector3<f64>) {
        self.set_pos(self.pos.load() + delta);
    }

    // Move by a delta, adjust for collisions, and send

    // Does not send movement. That must be done separately
    pub fn move_entity(&self, caller: &dyn EntityBase, mut motion: Vector3<f64>) {
        if caller.get_player().is_some() {
            return;
        }

        if self.no_physics.load(Ordering::Relaxed) {
            self.move_pos(motion);
            self.horizontal_collision.store(false, Ordering::Relaxed);
            self.vertical_collision.store(false, Ordering::Relaxed);
            self.on_ground.store(false, Ordering::Relaxed);

            return;
        }

        let movement_multiplier = self.movement_multiplier.swap(Vector3::default());

        if movement_multiplier.length_squared() > 1.0e-7 {
            motion = motion.multiply(
                movement_multiplier.x,
                movement_multiplier.y,
                movement_multiplier.z,
            );

            self.velocity.store(Vector3::default());
        }

        let final_move = self.adjust_movement_for_collisions(motion, caller);

        // Vanilla `Entity.move`: `addMovementThisTick` for a movement that went somewhere (or
        // was not cut short).
        let moved = final_move.length_squared();
        if moved > 1.0e-7 || motion.length_squared() - moved < 1.0e-7 {
            let from = self.pos.load();
            self.add_movement_this_tick(BlockMovement {
                from,
                to: from + final_move,
                axis_dependent: Some(motion),
            });
        }
        self.move_pos(final_move);

        let (effect_pos, effect_block, effect_state) = self.get_block_with_y_offset(0.2);
        self.restitute_movement_after_collisions(caller, effect_block, motion, final_move);
        // Vanilla `Entity.move`: the speed factor only slows X/Z.
        let speed_factor = f64::from(caller.get_block_speed_factor());
        self.velocity.store(
            self.velocity
                .load()
                .multiply(speed_factor, 1.0, speed_factor),
        );
        self.emit_movement(caller, final_move, &effect_pos, effect_state);
    }

    /// Vanilla `restituteMovementAfterCollisions`: a blocked axis reverses its velocity scaled by
    /// the entity's bounciness (the `bounciness` attribute, 0 while sneaking); landing also takes
    /// the block's `bounce_restitution` (x0.8 for non-living entities) unless the fall is under a
    /// tick of gravity or the block suppresses bounce. The vertical rebound compensates for the
    /// gravity and drag of the part of the tick spent moving. A bounce calls `bounceOn` on the
    /// block below and emits `BOUNCE`.
    fn restitute_movement_after_collisions(
        &self,
        caller: &dyn EntityBase,
        on_block: &'static Block,
        movement: Vector3<f64>,
        collided: Vector3<f64>,
    ) {
        let collided_x = (movement.x - collided.x).abs() >= 1.0e-5;
        let collided_z = (movement.z - collided.z).abs() >= 1.0e-5;
        let vertical = movement.y != collided.y;
        if !collided_x && !collided_z && !vertical {
            return;
        }
        let living = caller.get_living_entity();
        let suppressing = self.is_sneaking();
        let mut bounciness = if suppressing {
            0.0
        } else {
            living.map_or(0.0, |living| {
                living.get_attribute_value(&pumpkin_data::attributes::Attributes::BOUNCINESS)
            })
        };
        let velocity = self.velocity.load();
        let mut result = velocity;
        if collided_x {
            result.x = -velocity.x * bounciness;
        }
        if collided_z {
            result.z = -velocity.z * bounciness;
        }
        let mut bounced = bounciness > 0.0 && (collided_x || collided_z);
        if vertical {
            let gravity = living.map_or_else(
                || caller.get_gravity(),
                |living| living.get_effective_gravity(caller),
            );
            if movement.y < 0.0 {
                bounciness = if -velocity.y <= gravity
                    || suppressing
                    || on_block.has_tag(&tag::Block::MINECRAFT_SUPPRESSES_BOUNCE)
                {
                    0.0
                } else {
                    let block_bounciness = f64::from(if living.is_some() {
                        on_block.bounce_restitution
                    } else {
                        on_block.bounce_restitution * 0.8
                    });
                    bounciness.max(block_bounciness)
                };
            }
            let (gravity_part, drag) = if bounciness > 0.0 {
                bounced = true;
                let fraction = collided.y / velocity.y;
                let air_drag = living.map_or(0.98, |living| living.get_air_drag(caller));
                (fraction * gravity, 1.0 + fraction * (air_drag - 1.0))
            } else {
                (0.0, 1.0)
            };
            result.y = (gravity_part - velocity.y) * drag * bounciness;
        }
        if bounced {
            let world = self.world.load_full();
            let below = self.get_block_pos_below_that_affects_my_movement();
            let fall_distance = fall_distance(caller);
            world
                .block_registry
                .bounce_on(&world, on_block, &below, caller, fall_distance);
            world.emit_game_event_with_context(
                pumpkin_data::game_event::GameEvent::Bounce.name(),
                self.pos.load(),
                &crate::world::game_event::GameEventContext {
                    source_entity: Some(caller),
                },
            );
            self.sync_position.store(true, Ordering::Relaxed);
        }
        self.velocity.store(result);
    }

    /// 26.4 `Entity.updateFallDistanceAndCheckFallDamage`: a drop adds up, then the fluids the
    /// entity is in (or went through) scale it, then it may land.
    pub fn update_fall_distance_and_check_fall_damage(
        &self,
        caller: &dyn EntityBase,
        moved_y: f64,
        on_ground: bool,
    ) {
        let old = fall_distance(caller);
        let mut distance = old;
        if moved_y < 0.0 {
            distance -= moved_y;
        }
        distance *= self.fall_distance_multiplier();
        if distance != old {
            set_fall_distance(caller, distance);
        }
        caller.check_fall_damage(caller, on_ground);
    }

    /// Vanilla `EntityFluidInteraction.getFallDistanceMultiplier`: water stops a fall, even when
    /// the entity only passed it, and lava halves it.
    fn fall_distance_multiplier(&self) -> f64 {
        if self.touching_water.load(Ordering::Relaxed)
            || self.touched_water_while_moving.load(Ordering::Relaxed)
        {
            0.0
        } else if self.touching_lava.load(Ordering::Relaxed) {
            0.5
        } else {
            1.0
        }
    }

    /// Vanilla `ServerPlayer.fallDamageResettingHack`: the blocks of a client move that stop a
    /// fall do so before its landing is checked.
    pub fn fall_damage_resetting_hack(&self, player: &Player, from: Vector3<f64>) {
        let to = self.pos.load();
        let world = self.world.load();
        let bounding_box = self.bounding_box.load();
        let start_box = bounding_box.shift(from - to);
        pumpkin_util::math::block_traversal::for_each_block_intersected_between(
            from,
            to,
            &bounding_box,
            |pos, _step| {
                let (block, state) = world.get_block_and_state(&pos);
                if state.is_air() {
                    return true;
                }
                if is_fall_damage_resetting_portal(&world, block)
                    || (block.has_tag(&tag::Block::MINECRAFT_FALL_DAMAGE_RESETTING)
                        && center_passes_through(
                            &world
                                .block_registry
                                .get_inside_collision_shape(block, &world, state, &pos)
                                .at_pos(pos),
                            from,
                            to,
                        ))
                {
                    reset_fall_distance(player);
                }
                self.visit_water_while_moving(&world, &pos, &start_box, to - from);
                true
            },
        );
    }

    /// Vanilla `EntityFluidInteraction.visitedFluidDuringMovement`, which only matters for water.
    fn visit_water_while_moving(
        &self,
        world: &World,
        pos: &BlockPos,
        start_box: &BoundingBox,
        delta: Vector3<f64>,
    ) {
        if self.touched_water_while_moving.load(Ordering::Relaxed) {
            return;
        }
        let (fluid, state) = world.get_fluid_and_fluid_state(pos);
        if !fluid.has_tag(&tag::Fluid::MINECRAFT_WATER) {
            return;
        }
        let mut surface = BoundingBox::full_block().at_pos(*pos);
        surface.max.y = f64::from(pos.0.y) + f64::from(world.get_fluid_height(pos, fluid, &state));
        if pumpkin_util::math::block_traversal::collided_along_vector(
            start_box,
            delta,
            std::iter::once(surface),
        ) {
            self.touched_water_while_moving
                .store(true, Ordering::Relaxed);
        }
    }

    /// Vanilla `playEntityOnFireExtinguishedSound`, at most once a second.
    pub fn play_on_fire_extinguished_sound(&self, caller: &dyn EntityBase) {
        let tick = self.tick_count.load(Ordering::Relaxed);
        if tick < self.next_extinguish_sound_tick.load(Ordering::Relaxed) {
            return;
        }
        self.next_extinguish_sound_tick
            .store(tick + 20, Ordering::Relaxed);
        if !self.is_silent() {
            self.world.load().play_sound_fine(
                Sound::EntityGenericExtinguishFire,
                caller.sound_source(),
                &self.pos.load(),
                0.7,
                (rand::random::<f32>() - rand::random::<f32>()).mul_add(0.4, 1.6),
            );
        }
    }

    /// Vanilla `limitPistonMovement`: pistons move an entity at most 0.51 per axis per game
    /// tick, one axis per call.
    fn limit_piston_movement(&self, movement: Vector3<f64>) -> Vector3<f64> {
        if movement.length_squared() <= 1.0E-7 {
            return movement;
        }
        let game_time = self.world.load().get_world_age();
        let (mut deltas, time) = self.piston_deltas.load();
        if time != game_time {
            deltas = [0.0; 3];
        }
        let mut restrict = |axis: usize, amount: f64| {
            let total = (amount + deltas[axis]).clamp(-0.51, 0.51);
            let amount = total - deltas[axis];
            deltas[axis] = total;
            amount
        };
        let limited = if movement.x != 0.0 {
            let d = restrict(0, movement.x);
            Vector3::new(d, 0.0, 0.0)
        } else if movement.y != 0.0 {
            let d = restrict(1, movement.y);
            Vector3::new(0.0, d, 0.0)
        } else if movement.z != 0.0 {
            let d = restrict(2, movement.z);
            Vector3::new(0.0, 0.0, d)
        } else {
            Vector3::default()
        };
        self.piston_deltas.store((deltas, game_time));
        if limited.length_squared() == 0.0
            || limited.x.abs().max(limited.y.abs()).max(limited.z.abs()) <= 1.0E-5
        {
            Vector3::default()
        } else {
            limited
        }
    }

    /// Vanilla `recordMovement`: movement both sides simulate (`MoverType.PISTON` and friends)
    /// goes to the interpolation tracker as a predicted delta.
    pub fn record_predicted_movement(&self, movement: Vector3<f64>) {
        self.predicted_delta
            .store(self.predicted_delta.load() + movement);
    }

    /// Vanilla `Entity.move(MoverType.PISTON, movement)`: collides with blocks, keeps the
    /// entity's own motion except on the axes it hit, and applies the block speed factor.
    pub fn move_by_piston(&self, caller: &dyn EntityBase, movement: Vector3<f64>) {
        self.move_pushed(caller, movement, true);
    }

    /// `Entity.move` for `MoverType.PISTON` (`limit_like_piston`) or `MoverType.SHULKER_BOX`.
    pub fn move_pushed(
        &self,
        caller: &dyn EntityBase,
        movement: Vector3<f64>,
        limit_like_piston: bool,
    ) {
        if self.no_physics.load(Ordering::Relaxed) {
            self.move_pos(movement);
            self.record_predicted_movement(movement);
            self.horizontal_collision.store(false, Ordering::Relaxed);
            self.vertical_collision.store(false, Ordering::Relaxed);
            return;
        }
        let movement = if limit_like_piston {
            let movement = self.limit_piston_movement(movement);
            if movement.length_squared() == 0.0 {
                return;
            }
            movement
        } else {
            movement
        };
        // A pending stuck multiplier (cobweb, berry bush) is consumed but not applied
        if self
            .movement_multiplier
            .swap(Vector3::default())
            .length_squared()
            > 1.0e-7
        {
            self.velocity.store(Vector3::default());
        }
        let collided = self.adjust_movement_for_collisions(movement, caller);
        let moved = collided.length_squared();
        if moved > 1.0e-7 || movement.length_squared() - moved < 1.0e-7 {
            let from = self.pos.load();
            self.add_movement_this_tick(BlockMovement {
                from,
                to: from + collided,
                axis_dependent: Some(movement),
            });
        }
        if collided.length_squared() > 1.0e-7 {
            self.move_pos(collided);
            self.record_predicted_movement(collided);
        }

        let (_, block, _) = self.get_block_with_y_offset(0.2);
        self.restitute_movement_after_collisions(caller, block, movement, collided);
        let factor = f64::from(caller.get_block_speed_factor());
        let velocity = self.velocity.load();
        self.velocity.store(Vector3::new(
            velocity.x * factor,
            velocity.y,
            velocity.z * factor,
        ));
    }

    /// The emission part of vanilla `Entity.move` for movement the client already resolved,
    /// which is how players move.
    pub fn emit_client_movement(&self, caller: &dyn EntityBase, movement: Vector3<f64>) {
        let (effect_pos, _, effect_state) = self.get_block_with_y_offset(0.2);
        self.emit_movement(caller, movement, &effect_pos, effect_state);
    }

    fn emit_movement(
        &self,
        caller: &dyn EntityBase,
        movement: Vector3<f64>,
        effect_pos: &BlockPos,
        effect_state: &'static BlockState,
    ) {
        let emission = caller.movement_emission();
        if emission.emits_anything() && !caller.is_passenger() {
            self.apply_movement_emission(caller, emission, movement, effect_pos, effect_state);
        }
    }

    /// Vanilla `applyMovementEmissionAndPlaySound`.
    fn apply_movement_emission(
        &self,
        caller: &dyn EntityBase,
        emission: MovementEmission,
        movement: Vector3<f64>,
        effect_pos: &BlockPos,
        effect_state: &'static BlockState,
    ) {
        let moved_distance = (movement.length() * 0.6) as f32;
        let horizontal_moved_distance = (movement.horizontal_length() * 0.6) as f32;
        let supporting_pos = self.get_pos_with_y_offset(1.0e-5).0;
        let (supporting_block, supporting_state) =
            self.world.load().get_block_and_state(&supporting_pos);
        let climbing = Self::is_state_climbable(supporting_block);
        self.move_dist.store(
            self.move_dist.load()
                + if climbing {
                    moved_distance
                } else {
                    horizontal_moved_distance
                },
        );
        self.fly_dist.store(self.fly_dist.load() + moved_distance);

        if self.move_dist.load() > self.next_step.load() && !supporting_state.is_air() {
            let only_effect_state = supporting_pos == *effect_pos;
            let mut produced_side_effects = self.vibration_and_sound_effects_from_block(
                caller,
                effect_pos,
                effect_state,
                emission.emits_sounds(),
                only_effect_state,
                movement,
            );
            if !only_effect_state {
                produced_side_effects |= self.vibration_and_sound_effects_from_block(
                    caller,
                    &supporting_pos,
                    supporting_state,
                    false,
                    emission.emits_events(),
                    movement,
                );
            }

            if produced_side_effects {
                self.next_step.store(caller.next_step());
            } else if self.is_in_water() {
                self.next_step.store(caller.next_step());
                if emission.emits_sounds() {
                    self.water_swim_sound(caller);
                }
                if emission.emits_events() {
                    self.emit_own_game_event(caller, GameEvent::Swim);
                }
            }
        } else if supporting_state.is_air() && caller.is_flapping() {
            // Vanilla `processFlappingMovement`.
            caller.on_flap();
            if emission.emits_events() {
                self.emit_own_game_event(caller, GameEvent::Flap);
            }
        }
    }

    /// Vanilla `isStateClimbable`.
    fn is_state_climbable(block: &Block) -> bool {
        block.has_tag(&tag::Block::MINECRAFT_CLIMBABLE) || block == &Block::POWDER_SNOW
    }

    /// Vanilla `vibrationAndSoundEffectsFromBlock`.
    fn vibration_and_sound_effects_from_block(
        &self,
        caller: &dyn EntityBase,
        pos: &BlockPos,
        state: &'static BlockState,
        should_sound: bool,
        should_vibrate: bool,
        movement: Vector3<f64>,
    ) -> bool {
        if state.is_air() {
            return false;
        }
        let climbable = Self::is_state_climbable(state.id.to_block());
        let crouching = self.pose.load() == EntityPose::Crouching;
        if !(self.on_ground.load(Ordering::Relaxed)
            || climbable
            || crouching && movement.y == 0.0
            || caller.is_on_rails())
            || self.is_swimming()
        {
            return false;
        }
        if should_sound {
            caller.play_step_sound(pos, state);
            if self.should_play_amethyst_step_sound(state) {
                self.play_amethyst_step_sound(caller);
            }
        }
        if should_vibrate {
            self.emit_own_game_event(caller, GameEvent::Step);
        }
        true
    }

    fn should_play_amethyst_step_sound(&self, state: &BlockState) -> bool {
        state
            .id
            .to_block()
            .has_tag(&tag::Block::MINECRAFT_CRYSTAL_SOUND_BLOCKS)
            && self.tick_count.load(Ordering::Relaxed)
                >= self.last_crystal_sound_play_tick.load(Ordering::Relaxed) + 20
    }

    /// Vanilla `playAmethystStepSound`.
    fn play_amethyst_step_sound(&self, caller: &dyn EntityBase) {
        let tick_count = self.tick_count.load(Ordering::Relaxed);
        let ticks_since = tick_count - self.last_crystal_sound_play_tick.load(Ordering::Relaxed);
        let intensity = (self.crystal_sound_intensity.load() * 0.997f64.powi(ticks_since) as f32
            + 0.07)
            .min(1.0);
        self.crystal_sound_intensity.store(intensity);
        let pitch = (intensity * rand::random::<f32>()).mul_add(1.2, 0.5);
        let volume = intensity.mul_add(1.2, 0.1);
        caller.play_entity_sound(Sound::BlockAmethystBlockChime, volume, pitch);
        self.last_crystal_sound_play_tick
            .store(tick_count, Ordering::Relaxed);
    }

    /// Vanilla `getPrimaryStepSoundBlockPos`: the block above when it sounds from inside, like snow.
    pub fn get_primary_step_sound_block_pos(&self, affecting_pos: &BlockPos) -> BlockPos {
        let above_pos = affecting_pos.up();
        let above = self.world.load().get_block_state(&above_pos).id.to_block();
        if above.has_tag(&tag::Block::MINECRAFT_INSIDE_STEP_SOUND_BLOCKS)
            || above.has_tag(&tag::Block::MINECRAFT_COMBINATION_STEP_SOUND_BLOCKS)
        {
            above_pos
        } else {
            *affecting_pos
        }
    }

    /// Vanilla `waterSwimSound`: louder the faster the entity, or its controlling rider, swims.
    pub fn water_swim_sound(&self, caller: &dyn EntityBase) {
        let rider = caller.get_controlling_passenger();
        let (velocity, volume_modifier) = rider.as_ref().map_or_else(
            || (self.velocity.load(), 0.35),
            |rider| (rider.get_entity().velocity.load(), 0.4),
        );
        let speed = (velocity.x * velocity.x * 0.2
            + velocity.y * velocity.y
            + velocity.z * velocity.z * 0.2)
            .sqrt() as f32;
        caller.play_swim_sound((speed * volume_modifier).min(1.0));
    }

    /// The base `Entity.doWaterSplashEffect`. Clients spawn the bubble and splash particles
    /// themselves.
    pub fn water_splash_effect(&self, caller: &dyn EntityBase) {
        let rider = caller.get_controlling_passenger();
        let (velocity, volume_modifier) = rider.as_ref().map_or_else(
            || (self.velocity.load(), 0.2),
            |rider| (rider.get_entity().velocity.load(), 0.9),
        );
        let speed = ((velocity.x * velocity.x * 0.2
            + velocity.y * velocity.y
            + velocity.z * velocity.z * 0.2)
            .sqrt() as f32
            * volume_modifier)
            .min(1.0);
        let sound = if speed < 0.25 {
            caller.get_swim_splash_sound()
        } else {
            caller.get_swim_high_speed_splash_sound()
        };
        if let Some(sound) = sound {
            let pitch = (rand::random::<f32>() - rand::random::<f32>()).mul_add(0.4, 1.0);
            caller.play_entity_sound(sound, speed, pitch);
        }
        self.emit_own_game_event(caller, GameEvent::Splash);
    }

    /// Vanilla `gameEvent(event)`: at the entity, with itself as the source.
    pub(crate) fn emit_own_game_event(&self, caller: &dyn EntityBase, event: GameEvent) {
        self.world.load().emit_game_event_with_context(
            event.name(),
            self.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(caller),
            },
        );
    }

    pub fn push_out_of_blocks(&self, center_pos: Vector3<f64>) {
        let block_pos = BlockPos::floored_v(center_pos);

        let delta = center_pos.sub(&block_pos.0.to_f64());

        let mut min_dist = f64::MAX;

        let mut direction = BlockDirection::Up;

        for dir in BlockDirection::all() {
            if dir == BlockDirection::Down {
                continue;
            }

            let offset = dir.to_offset();

            if self
                .world
                .load()
                .get_block_state(&block_pos.offset(offset))
                .is_full_cube()
            {
                continue;
            }

            let component = delta.get_axis(dir.to_axis().into());

            let dist = if dir.positive() {
                1.0 - component
            } else {
                component
            };

            if dist < min_dist {
                min_dist = dist;

                direction = dir;
            }
        }

        // Note (RNG source, FORK_TODO): vanilla rolls from the entity `random`; same odds, not seed-reproducible.
        let amplitude = rand::random::<f64>().mul_add(PUSH_OUT_RANDOM_SPEED, PUSH_OUT_MIN_SPEED);

        let axis = direction.to_axis().into();

        let sign = if direction.positive() { 1.0 } else { -1.0 };

        let mut velo = self.velocity.load();

        velo = velo * 0.75;

        velo.set_axis(axis, sign * amplitude);

        self.velocity.store(velo);
    }

    /// Vanilla `Entity.handlePortal`. Returns the portal type when a teleport was started this
    /// tick (it finishes in a task, so the entity is still in its old world on return).
    #[expect(clippy::too_many_lines)]
    pub(crate) fn tick_portal(
        &self,
        caller: &dyn EntityBase,
    ) -> Option<crate::world::portal::PortalType> {
        // Vanilla `ServerPlayer.processPortalCooldown`: the countdown pauses while a dimension
        // change waits for its teleport confirmation.
        let changing_dimension = caller
            .get_player()
            .is_some_and(|player| player.is_changing_dimension.load(Ordering::Relaxed));
        if !changing_dimension && self.portal_cooldown.load(Ordering::Relaxed) > 0 {
            self.portal_cooldown.fetch_sub(1, Ordering::Relaxed);
        }
        let Ok(mut manager_guard) = self.portal_manager.try_lock() else {
            return None;
        };
        let mut should_remove = false;
        let mut started = None;
        if let Some(portal_processor) = manager_guard.as_mut() {
            if portal_processor.process_portal_teleportation(
                &self.world.load(),
                caller,
                caller.can_use_portal(),
            )
                && !(portal_processor.portal_type == crate::world::portal::PortalType::Nether
                    && self
                        .world
                        .load()
                        .entity_event(self.entity_id, |entity| {
                            // Paper `EntityPortalReadyEvent` (nether portals only, like Paper)
                            crate::plugin::api::events::entity::entity_portal_ready::EntityPortalReadyEvent {
                                entity,
                                portal_type: "NETHER".to_string(),
                                target_world: portal_processor.destination_world.clone(),
                                cancelled: false,
                            }
                        })
                        .is_some_and(|event| event.cancelled)
                    && {
                        portal_processor.portal_time = 0;
                        true
                    })
            {
                self.portal_cooldown
                    .store(self.default_portal_cooldown(), Ordering::Relaxed);

                let world_clone = self.world.load_full();
                let portal_type = portal_processor.portal_type;
                let dest_world_opt = portal_processor.destination_world.clone();
                let src_portal = portal_processor.source_portal.clone();
                let entity_id = self.entity_id;
                let yaw = self.yaw.load();

                if let Some(server) = world_clone.server.upgrade() {
                    started = Some(portal_type);
                    let task_server = server.clone();
                    task_server.spawn_task(async move {
                        let Some(entity_arc) = world_clone.get_entity_by_id(entity_id) else {
                            return;
                        };
                        if !entity_arc.can_use_portal() {
                            return;
                        }
                        let transition = portal_type
                            .get_portal_destination(
                                &world_clone,
                                dest_world_opt,
                                entity_arc.as_ref(),
                                src_portal.as_ref(),
                            )
                            .await;

                        if let Some(transition) = transition {
                            let dest_world = transition.new_world.clone();
                            // Vanilla `Entity.teleportToPortalDestination` ->
                            // `ServerLevel.isAllowedToEnterPortal`: the current level's
                            // `allow_entering_nether_using_portals` gates travel into the Nether.
                            if dest_world.dimension == pumpkin_data::dimension::Dimension::THE_NETHER
                                && !world_clone
                                    .level_info
                                    .load()
                                    .game_rules
                                    .allow_entering_nether_using_portals
                            {
                                return;
                            }
                            // `canTeleport` for a change of dimension.
                            if !Arc::ptr_eq(&world_clone, &dest_world)
                                && !entity_arc.can_teleport(&world_clone, &dest_world)
                            {
                                return;
                            }
                            let yaw_val = transition.yaw;
                            let pitch = transition.pitch;
                            let teleport_pos = transition.position;
                            let from_pos = entity_arc.get_entity().block_pos.load();
                            let to_pos = BlockPos::floored_v(teleport_pos);

                            // Bukkit `PlayerPortalEvent` before a player travels.
                            if let Some(player) = world_clone.get_player_by_id(entity_id) {
                                let mut event = crate::plugin::api::events::player::player_portal::PlayerPortalEvent {
                                    player,
                                    from_pos,
                                    to_pos: Some(to_pos),
                                    cancelled: false,
                                };
                                server.plugin_manager.fire(&server, &mut event).await;
                                if event.cancelled {
                                    return;
                                }
                            }

                            // Teleport the main entity (a player's dimension change is awaited
                            // here, so the portal sound below follows its respawn packet).
                            let player = world_clone.get_player_by_id(entity_id);
                            if let Some(player) = &player
                                && !Arc::ptr_eq(&world_clone, &dest_world)
                            {
                                player
                                    .teleport_world(dest_world.clone(), teleport_pos, yaw_val, pitch)
                                    .await;
                            } else {
                                entity_arc.teleport(teleport_pos, yaw_val, pitch, dest_world.clone());
                            }
                            // Another world holds a copy now (vanilla `teleportCrossDimension`
                            // returns it), which took the non-player passengers along.
                            let changed_world = !Arc::ptr_eq(&world_clone, &dest_world);
                            let arrived = if changed_world && player.is_none() {
                                dest_world.get_entity_by_uuid(entity_arc.get_entity().entity_uuid)
                            } else {
                                Some(entity_arc.clone())
                            };
                            if let Some(arrived) = &arrived {
                                arrived.on_portal_teleport();
                            }
                            // Vanilla `TeleportTransition.PLAY_PORTAL_SOUND` (nether portals, and end
                            // portals into the End): level event 1032 to the player alone.
                            if let Some(player) = &player
                                && (portal_type == crate::world::portal::PortalType::Nether
                                    || dest_world.dimension
                                        == pumpkin_data::dimension::Dimension::THE_END)
                            {
                                player.try_send_client_packet(
                                    &pumpkin_protocol::java::client::play::CWorldEvent::new(
                                        pumpkin_data::world::WorldEvent::SoundPortalTravel as i32,
                                        BlockPos::new(0, 0, 0),
                                        0,
                                        false,
                                    ),
                                );
                            }

                            // Teleport all passengers recursively along with the vehicle
                            if player.is_some() || !changed_world {
                                let yaw_delta = yaw_val.map(|y| y - yaw);
                                Self::teleport_passengers_recursive(
                                    entity_arc.get_entity(),
                                    teleport_pos,
                                    yaw_delta,
                                    &dest_world,
                                );
                            }

                            // Bukkit `EntityPortalExitEvent` once it came out.
                            let mut exit = crate::plugin::api::events::entity::entity_portal_exit::EntityPortalExitEvent {
                                entity_id,
                                from_pos,
                                to_pos: Some(to_pos),
                                cancelled: false,
                            };
                            server.plugin_manager.fire(&server, &mut exit).await;
                        }
                    });
                }
            } else if portal_processor.portal_time == 0 {
                should_remove = true;
            }
        }
        if should_remove {
            *manager_guard = None;
        }
        started
    }

    /// Recursively teleports all passengers (and their passengers) to the destination
    fn teleport_passengers_recursive(
        entity: &Self,
        position: Vector3<f64>,
        yaw_delta: Option<f32>,
        dest_world: &Arc<World>,
    ) {
        let passengers = entity
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for passenger in passengers {
            let passenger_entity = passenger.get_entity();
            let passenger_yaw = yaw_delta.map(|delta| passenger_entity.yaw.load() + delta);
            passenger_entity.portal_cooldown.store(
                passenger_entity.default_portal_cooldown(),
                Ordering::Relaxed,
            );

            // Get nested passengers before teleporting
            let nested_passengers = passenger_entity
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();

            passenger.teleport(position, passenger_yaw, None, dest_world.clone());

            // Recursively teleport nested passengers
            for nested in nested_passengers {
                let nested_entity = nested.get_entity();
                Self::teleport_passengers_recursive(nested_entity, position, yaw_delta, dest_world);
            }
        }
    }

    pub fn try_use_portal(&self, caller: &dyn EntityBase, portal_world: Arc<World>, pos: BlockPos) {
        // Vanilla `setAsInsidePortal` only for an entity that `canUsePortal(false)`.
        if !caller.can_use_portal() {
            return;
        }
        // Bukkit `EntityPortalEnterEvent`: the entity touches a portal block.
        let mut enter =
            crate::plugin::api::events::entity::entity_portal_enter::EntityPortalEnterEvent {
                entity_id: self.entity_id,
                location: pos,
                cancelled: false,
            };
        if self.world.load().fire_plugin_event(&mut enter) {
            return;
        }
        let mut portal_event =
            crate::plugin::api::events::entity::entity_portal::EntityPortalEvent::new(
                self.entity_id,
                pos,
            );
        if let Some(server) = self.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut portal_event);
        }
        if portal_event.cancelled {
            return;
        }

        // Passengers don't teleport independently - they wait for their vehicle
        if self.has_vehicle() {
            return;
        }

        if self.portal_cooldown.load(Ordering::Relaxed) > 0 {
            self.portal_cooldown
                .store(self.default_portal_cooldown(), Ordering::Relaxed);
            return;
        }

        let Some(server) = portal_world.server.upgrade() else {
            return;
        };

        if (portal_world.dimension == Dimension::THE_NETHER && !server.basic_config.allow_nether)
            || (portal_world.dimension == Dimension::THE_END && !server.basic_config.allow_end)
        {
            return;
        }

        let mut manager = self
            .portal_manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let world = self.world.load();
        if manager.is_none() {
            let portal_type = if portal_world.dimension == Dimension::THE_END
                || self.world.load().dimension == Dimension::THE_END
            {
                PortalType::End
            } else {
                PortalType::Nether
            };

            let mut new_manager = PortalProcessor::new(portal_type, pos, portal_world);

            let (block, state) = world.get_block_and_state(&pos);
            let source_axis = (block == &pumpkin_data::Block::NETHER_PORTAL).then(|| {
                let props = <pumpkin_data::block_properties::NetherPortalLikeProperties as pumpkin_data::block_properties::BlockProperties>::from_state_id(state.id, block);
                props.axis
            });

            if let Some(axis) = source_axis
                && let Some(portal) = NetherPortal::get_on_axis(&world, &pos, axis)
                && portal.was_already_valid()
            {
                new_manager.set_source_portal(SourcePortalInfo {
                    lower_corner: portal.lower_corner(),
                    axis: portal.axis(),
                    width: portal.width(),
                    height: portal.height(),
                });
            }

            *manager = Some(new_manager);
        } else if let Some(manager) = manager.as_mut() {
            manager.entry_position = pos;
            manager.inside_portal_this_tick = true;
            if manager.source_portal.is_none() {
                let (block, state) = world.get_block_and_state(&pos);
                if block == &pumpkin_data::Block::NETHER_PORTAL {
                    let props = <pumpkin_data::block_properties::NetherPortalLikeProperties as pumpkin_data::block_properties::BlockProperties>::from_state_id(state.id, block);
                    if let Some(portal) = NetherPortal::get_on_axis(&world, &pos, props.axis)
                        && portal.was_already_valid()
                    {
                        manager.set_source_portal(SourcePortalInfo {
                            lower_corner: portal.lower_corner(),
                            axis: portal.axis(),
                            width: portal.width(),
                            height: portal.height(),
                        });
                    }
                }
            }
        }
    }

    /// Extinguishes this entity.
    /// Vanilla `clearFire`: a waiting (negative) fire count is kept.
    pub fn extinguish(&self) {
        let _ = self
            .fire_ticks
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |ticks| {
                Some(ticks.min(0))
            });
    }

    /// Maximum freeze ticks (7 seconds at 20 tps)
    pub const MAX_FROZEN_TICKS: i32 = 140;

    /// Freeze damage is dealt every 40 ticks when fully frozen
    const FREEZE_DAMAGE_INTERVAL: i32 = 40;

    /// Check if the entity is currently in powder snow.
    ///
    /// The flag is reset at the start of each tick and set while processing
    /// block collisions for the current tick.
    pub fn is_in_powder_snow(&self) -> bool {
        self.is_in_powder_snow.load(Ordering::Relaxed)
    }

    /// Check if this entity type is immune to freezing
    pub fn is_freeze_immune(&self) -> bool {
        self.entity_type
            .has_tag(&tag::EntityType::MINECRAFT_IMMUNE_TO_FREEZING)
    }

    /// Vanilla `Entity.freezeForTicks`.
    pub fn freeze_for_ticks(&self, caller: &dyn EntityBase, ticks: i32) {
        if self.can_freeze(caller) && !self.freeze_locked.load(Ordering::Relaxed) {
            let current = self.frozen_ticks.load(Ordering::Relaxed);
            self.set_frozen_ticks((current + ticks).min(Self::MAX_FROZEN_TICKS));
        }
    }

    /// Mirrors vanilla `LivingEntity#canFreeze`: spectators, burning entities and entities
    /// wearing freeze-immune wearables (e.g. leather armor) cannot freeze.
    fn can_freeze(&self, caller: &dyn EntityBase) -> bool {
        if caller.get_mob().is_some_and(|mob| !mob.mob_can_freeze()) {
            return false;
        }

        if caller.is_spectator() || self.is_freeze_immune() {
            return false;
        }
        // `isOnFire`
        if self.fire_ticks.load(Ordering::Relaxed) > 0 && !self.is_fire_immune() {
            return false;
        }

        caller
            .get_living_entity()
            .is_none_or(|living| !living.is_wearing_freeze_immune_wearables())
    }

    /// Ticks the frozen state of the entity.
    /// In powder snow and freezeable: `frozen_ticks` increases by 1 (up to `MAX_FROZEN_TICKS`)
    /// Otherwise: `frozen_ticks` decreases by 2 (down to 0)
    /// When fully frozen, deals 1 damage every 40 ticks
    pub fn tick_frozen(&self, caller: &dyn EntityBase) {
        let can_freeze = self.can_freeze(caller);
        let in_powder_snow = self.is_in_powder_snow();
        let old_frozen_ticks = self.frozen_ticks.load(Ordering::Relaxed);
        // 26.4 `LivingEntity.aiStep`: the freezing effect also stops thawing (its tick adds
        // the frozen ticks) and raises the full-freeze damage to 1.5.
        let has_freezing_effect = caller
            .get_living_entity()
            .is_some_and(|living| living.has_effect(&pumpkin_data::effect::StatusEffect::FREEZING));

        let new_frozen_ticks = if self.freeze_locked.load(Ordering::Relaxed) {
            old_frozen_ticks
        } else if in_powder_snow && can_freeze {
            // Increase frozen ticks when in powder snow
            (old_frozen_ticks + 1).min(Self::MAX_FROZEN_TICKS)
        } else if can_freeze && has_freezing_effect {
            old_frozen_ticks
        } else {
            // Vanilla: thaw whenever not in powder snow OR when freezing is prevented
            (old_frozen_ticks - 2).max(0)
        };

        // Only update and send metadata if the value changed
        if new_frozen_ticks != old_frozen_ticks {
            self.frozen_ticks.store(new_frozen_ticks, Ordering::Relaxed);
            let mut bedrock_meta = SyncedActorDataList::new();
            bedrock_meta.set(
                entity_data_key::FREEZING_EFFECT_STRENGTH,
                MetadataValue::Float(new_frozen_ticks as f32),
            );
            self.set_synced_data(
                tracked_data::entity::DATA_TICKS_FROZEN,
                VarInt(new_frozen_ticks),
            );
            self.send_bedrock_actor_data(&bedrock_meta);
        }

        // Vanilla parity: full-freeze damage is tick-phase based.
        if can_freeze
            && new_frozen_ticks >= Self::MAX_FROZEN_TICKS
            && self.tick_count.load(Ordering::Relaxed) % Self::FREEZE_DAMAGE_INTERVAL == 0
        {
            let world = self.world.load_full();
            if world.level_info.load().game_rules.freeze_damage
                && let Some(entity) = world.get_entity_by_id(self.entity_id)
            {
                let damage = if has_freezing_effect { 1.5 } else { 1.0 };
                entity.damage(entity.as_ref(), damage, DamageType::FREEZE);
            }
        }
    }

    /// Sets the number of ticks the entity has been frozen.
    pub fn set_frozen_ticks(&self, ticks: i32) {
        let new_frozen_ticks = ticks.clamp(0, Self::MAX_FROZEN_TICKS);
        self.frozen_ticks.store(new_frozen_ticks, Ordering::Relaxed);
        let mut bedrock_meta = SyncedActorDataList::new();
        bedrock_meta.set(
            entity_data_key::FREEZING_EFFECT_STRENGTH,
            MetadataValue::Float(new_frozen_ticks as f32),
        );
        self.set_synced_data(
            tracked_data::entity::DATA_TICKS_FROZEN,
            VarInt(new_frozen_ticks),
        );
        self.send_bedrock_actor_data(&bedrock_meta);
    }

    /// Returns the number of ticks the entity has been frozen.
    pub fn get_frozen_ticks(&self) -> i32 {
        self.frozen_ticks.load(Ordering::Relaxed)
    }

    /// Sets the `Entity` yaw & pitch rotation
    pub fn set_rotation(&self, yaw: f32, pitch: f32) {
        self.yaw.store(yaw);
        // Java players have no separate head-yaw packet from the client- look yaw is also head yaw.
        // Bedrock `MovePlayer` / `MoveActorDelta` need this field, not only `yaw`.
        self.head_yaw.store(yaw);
        self.set_pitch(pitch);
    }

    pub fn set_pitch(&self, pitch: f32) {
        self.pitch.store(pitch.clamp(-90.0, 90.0) % 360.0);
    }

    /// Removes the `Entity` from their current `World`
    pub fn remove(&self) {
        self.world.load().remove_entity(self);
    }

    /// Vanilla `setSynchronizedRandomSeed`: the client rolls the same numbers this tick.
    pub fn synchronized_random(&self) -> LegacyRand {
        let seed = self.entity_uuid.as_u64_pair().1 ^ self.world.load().get_world_age() as u64;
        LegacyRand::from_seed(seed)
    }

    /// The `entity_die` game event of vanilla `Entity.kill`, sent while `caller` can still be
    /// found in the world.
    pub fn emit_die_event(&self, caller: &dyn EntityBase) {
        self.world.load().emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::EntityDie.name(),
            self.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(caller),
            },
        );
    }

    /// Vanilla `kill(ServerLevel, DamageSource)`: remembers who did it for the sculk listeners,
    /// then dies.
    pub fn kill_by(&self, caller: &dyn EntityBase, attacker: Option<&dyn EntityBase>) {
        self.destroyed_by.store(Some(
            attacker.map(|attacker| attacker.get_entity().entity_id),
        ));
        self.emit_die_event(caller);
        self.remove();
    }

    /// Vanilla `ClientboundAddEntityPacket(entity, serverEntity)`: tracker, not live.
    /// Players live: tracker skips `send_changes` for them.
    fn spawn_state(&self) -> SpawnState {
        if self.entity_type == &EntityType::PLAYER {
            SpawnState {
                pos: self.pos.load(),
                velocity: self.velocity.load(),
                pitch: pack_degrees(self.pitch.load()),
                yaw: pack_degrees(self.yaw.load()),
                head_yaw: pack_degrees(self.head_yaw.load()),
            }
        } else {
            SpawnState {
                pos: self.last_sent_pos.load(),
                velocity: self.last_sent_velocity.load(),
                pitch: self.last_sent_pitch.load(Relaxed),
                yaw: self.last_sent_yaw.load(Relaxed),
                head_yaw: self.last_sent_head_yaw.load(Relaxed),
            }
        }
    }

    pub fn create_spawn_packet(&self) -> CSpawnEntity {
        let spawn = self.spawn_state();
        CSpawnEntity::new_packed(
            VarInt(self.entity_id),
            self.entity_uuid,
            VarInt(i32::from(self.entity_type.id)),
            spawn.pos,
            spawn.pitch,
            spawn.yaw,
            spawn.head_yaw, // todo: head_yaw and yaw are swapped, find out why
            self.data.load(Relaxed).into(),
            spawn.velocity,
        )
    }

    pub fn width(&self) -> f32 {
        self.entity_dimension.load().width
    }

    pub fn height(&self) -> f32 {
        self.entity_dimension.load().height
    }

    pub fn set_sneaking(&self, sneaking: bool) {
        //assert!(self.sneaking.load(Relaxed) != sneaking);
        self.sneaking.store(sneaking, Relaxed);
        self.set_flag(Flag::Sneaking, sneaking);
    }
    pub fn is_sneaking(&self) -> bool {
        self.sneaking.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn is_swimming(&self) -> bool {
        self.swimming.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn is_visually_swimming(&self) -> bool {
        self.pose.load() == EntityPose::Swimming
    }

    #[must_use]
    pub fn is_in_water(&self) -> bool {
        self.touching_water.load(Ordering::Relaxed)
    }

    /// Vanilla `isInLiquid`
    #[must_use]
    pub fn is_in_liquid(&self) -> bool {
        self.is_in_water() || self.touching_lava.load(Ordering::Relaxed)
    }

    pub fn is_in_water_or_rain(&self) -> bool {
        self.is_in_water() || self.is_in_rain()
    }

    /// Vanilla `Entity.isInRain`: rain falls at the feet or at the top of the box.
    #[must_use]
    pub fn is_in_rain(&self) -> bool {
        let world = self.world.load();
        let pos = self.block_pos.load();
        world.is_raining_at(&pos)
            || world.is_raining_at(&BlockPos::new(
                pos.0.x,
                self.bounding_box.load().max.y.floor() as i32,
                pos.0.z,
            ))
    }

    /// Vanilla `Entity.isInBubbleColumn`: the block at the entity's position is a bubble column.
    #[must_use]
    pub fn is_in_bubble_column(&self) -> bool {
        self.world.load().get_block(&self.block_pos.load()) == &Block::BUBBLE_COLUMN
    }

    /// Vanilla `Entity.isInClouds`: the body reaches the visible cloud layer (up to 4 blocks
    /// above its height). Only dimensions with clouds have one.
    #[must_use]
    pub fn is_in_clouds(&self) -> bool {
        let world = self.world.load();
        let dimension = &world.dimension;
        let (Some(color), Some(height)) = (dimension.cloud_color, dimension.cloud_height) else {
            return false;
        };
        // ARGB: an alpha of 0 hides the clouds.
        if color.to_be_bytes()[0] == 0 {
            return false;
        }
        let y = self.pos.load().y;
        let body_height = f64::from(self.entity_dimension.load().height);
        y + body_height >= f64::from(height) && y <= f64::from(height + 4.0)
    }

    #[must_use]
    pub fn is_submerged_in_water(&self) -> bool {
        self.is_eye_in_fluid(&Fluid::WATER)
    }

    /// Vanilla `isEyeInFluid(FluidTags.LAVA)`.
    #[must_use]
    pub fn is_eye_in_lava(&self) -> bool {
        self.is_eye_in_fluid(&Fluid::LAVA)
    }

    fn is_eye_in_fluid(&self, kind: &Fluid) -> bool {
        let pos = self.pos.load();
        let eye_y = pos.y + self.get_eye_height();
        let eye_pos = BlockPos::floored(pos.x, eye_y, pos.z);
        let world = self.world.load();
        let (fluid, state) = world.get_fluid_and_fluid_state(&eye_pos);
        if !fluid.matches_type(kind) {
            return false;
        }
        // Vanilla 26.3 `EntityFluidInteraction.update`: eyes inside when
        // `eyeY <= y + FluidState.getHeightForCamera`, which is a full block for a source under
        // a block with a sturdy bottom face.
        let camera_height = if state.is_source
            && world
                .get_block_state(&eye_pos.up())
                .is_side_solid(pumpkin_data::BlockDirection::Down)
        {
            1.0
        } else {
            world.get_fluid_height(&eye_pos, fluid, &state)
        };
        eye_y <= f64::from(eye_pos.0.y) + f64::from(camera_height)
    }

    #[must_use]
    pub fn is_under_water(&self) -> bool {
        self.is_in_water() && self.is_submerged_in_water()
    }

    #[must_use]
    pub fn is_visually_crawling(&self) -> bool {
        self.is_visually_swimming() && !self.is_in_water()
    }

    pub fn set_swimming(&self, swimming: bool) {
        if self.swimming.load(Ordering::Relaxed) != swimming {
            let mut event =
                crate::plugin::api::events::entity::entity_toggle_swim::EntityToggleSwimEvent::new(
                    self.entity_id,
                    swimming,
                );
            if let Some(server) = self.world.load().server.upgrade() {
                server.plugin_manager.fire_blocking(&server, &mut event);
            }
            if event.cancelled {
                return;
            }
            self.swimming.store(event.is_swimming, Relaxed);
            self.set_flag(Flag::Swimming, event.is_swimming);
        }
    }

    /// Sets whether the entity is invisible and sends updated metadata.
    pub fn set_invisible(&self, invisible: bool) {
        if self.invisible.load(Ordering::Relaxed) != invisible {
            self.invisible.store(invisible, Relaxed);
            self.set_flag(Flag::Invisible, invisible);
        }
    }

    pub fn set_glowing(&self, glowing: bool) {
        self.has_glowing_tag.store(glowing, Ordering::Relaxed);
        self.update_glowing_flag();
    }

    pub fn set_glowing_from_effect(&self, glowing: bool) {
        self.glowing_from_effect.store(glowing, Ordering::Relaxed);
        self.update_glowing_flag();
    }

    fn update_glowing_flag(&self) {
        let glowing = self.has_glowing_tag.load(Ordering::Relaxed)
            || self.glowing_from_effect.load(Ordering::Relaxed);
        if self.glowing.load(Ordering::Relaxed) != glowing {
            self.glowing.store(glowing, Ordering::Relaxed);
            self.set_flag(Flag::Glowing, glowing);
        }
    }

    /// Sets whether the entity is on fire for visual and damage purposes. This is separate from `fire_ticks` which tracks the damage aspect of being on fire.
    pub fn set_on_fire(&self, on_fire: bool) {
        if self.has_visual_fire.load(Ordering::Relaxed) != on_fire {
            self.has_visual_fire.store(on_fire, Ordering::Relaxed);
            self.set_flag(Flag::OnFire, on_fire);
        }
    }

    #[must_use]
    pub fn get_y(&self, height_fraction: f64) -> f64 {
        f64::from(self.entity_dimension.load().height).mul_add(height_fraction, self.pos.load().y)
    }

    #[must_use]
    pub fn is_on_fire(&self) -> bool {
        self.fire_ticks.load(Ordering::Relaxed) > 0 || self.has_visual_fire.load(Ordering::Relaxed)
    }

    pub fn get_horizontal_facing(&self) -> HorizontalFacing {
        let yaw = self.yaw.load();
        // Use vanilla's formula: floor(angle / 90.0 + 0.5) & 3
        let quarter_turns = ((yaw / 90.0) + 0.5).floor() as i32 & 3;
        match quarter_turns {
            0 => HorizontalFacing::South,
            1 => HorizontalFacing::West,
            2 => HorizontalFacing::North,
            _ => HorizontalFacing::East,
        }
    }

    pub fn get_rotation_16(&self) -> u8 {
        let adjusted_yaw = self.yaw.load().rem_euclid(360.0);

        ((adjusted_yaw / 22.5).round() as u8) % 16
    }

    pub fn get_flipped_rotation_16(&self) -> u8 {
        (self.get_rotation_16() + 8) % 16
    }

    pub fn get_facing(&self) -> Facing {
        let pitch = self.pitch.load().to_radians();
        let yaw = -self.yaw.load().to_radians();

        let (sin_p, cos_p) = pitch.sin_cos();
        let (sin_y, cos_y) = yaw.sin_cos();

        let x = sin_y * cos_p;
        let y = -sin_p;
        let z = cos_y * cos_p;

        let ax = x.abs();
        let ay = y.abs();
        let az = z.abs();

        if ax > ay && ax > az {
            if x > 0.0 { Facing::East } else { Facing::West }
        } else if ay > ax && ay > az {
            if y > 0.0 { Facing::Up } else { Facing::Down }
        } else if z > 0.0 {
            Facing::South
        } else {
            Facing::North
        }
    }

    pub fn get_entity_facing_order(&self) -> [Facing; 6] {
        let pitch = self.pitch.load().to_radians();
        let yaw = -self.yaw.load().to_radians();

        let sin_p = pitch.sin();
        let cos_p = pitch.cos();
        let sin_y = yaw.sin();
        let cos_y = yaw.cos();

        let east_west = if sin_y > 0.0 {
            Facing::East
        } else {
            Facing::West
        };
        let up_down = if sin_p < 0.0 {
            Facing::Up
        } else {
            Facing::Down
        };
        let south_north = if cos_y > 0.0 {
            Facing::South
        } else {
            Facing::North
        };

        let x_axis = sin_y.abs();
        let y_axis = sin_p.abs();
        let z_axis = cos_y.abs();
        let x_weight = x_axis * cos_p;
        let z_weight = z_axis * cos_p;

        let (first, second, third) = if x_axis > z_axis {
            if y_axis > x_weight {
                (up_down, east_west, south_north)
            } else if z_weight > y_axis {
                (east_west, south_north, up_down)
            } else {
                (east_west, up_down, south_north)
            }
        } else if y_axis > z_weight {
            (up_down, south_north, east_west)
        } else if x_weight > y_axis {
            (south_north, east_west, up_down)
        } else {
            (south_north, up_down, east_west)
        };

        [
            first,
            second,
            third,
            third.opposite(),
            second.opposite(),
            first.opposite(),
        ]
    }

    pub fn set_sprinting(&self, sprinting: bool) {
        //assert!(self.sprinting.load(Relaxed) != sprinting);
        self.sprinting.store(sprinting, Relaxed);
        self.set_flag(Flag::Sprinting, sprinting);
    }

    pub fn is_sprinting(&self) -> bool {
        self.sprinting.load(Ordering::Relaxed)
    }
    pub fn set_fall_flying(&self, fall_flying: bool) {
        self.fall_flying.store(fall_flying, Relaxed);
        self.set_flag(Flag::FallFlying, fall_flying);
    }

    /// Vanilla `stopFallFlying`: always resends the flag, so a client that predicted gliding is corrected
    pub fn stop_fall_flying(&self) {
        let mask = 1i8 << Flag::FallFlying as u8;
        self.set_synced_data(
            tracked_data::entity::DATA_SHARED_FLAGS_ID,
            self.flags.load(Relaxed) | mask,
        );
        self.set_fall_flying(false);
    }
    pub fn is_fall_flying(&self) -> bool {
        self.fall_flying.load(Ordering::Relaxed)
    }

    fn set_flag(&self, flag: Flag, value: bool) {
        let index = flag as u8;
        let mask = (1i8).wrapping_shl(index as u32);
        let new_je_flags = if value {
            self.flags.fetch_or(mask, Ordering::Relaxed) | mask
        } else {
            self.flags.fetch_and(!mask, Ordering::Relaxed) & !mask
        };

        self.set_synced_data(tracked_data::entity::DATA_SHARED_FLAGS_ID, new_je_flags);

        if let Some(bedrock_flag) = flag.to_bedrock() {
            self.set_bedrock_flag(bedrock_flag, value);
        }
    }

    /// Sets an actor flag only Bedrock has and sends the flag words to Bedrock viewers.
    pub fn set_bedrock_flag(&self, bedrock_flag: u32, value: bool) {
        self.init_bedrock_flags();
        let (key, index) = if bedrock_flag >= 64 {
            (entity_data_key::FLAGS_TWO, (bedrock_flag - 64) as u8)
        } else {
            (entity_data_key::FLAGS, bedrock_flag as u8)
        };

        if value {
            let mask = 1i64 << index;
            if key == entity_data_key::FLAGS {
                self.bedrock_flags.fetch_or(mask, Ordering::Relaxed);
            } else {
                self.bedrock_flags_two.fetch_or(mask, Ordering::Relaxed);
            }
        } else {
            let mask = !(1i64 << index);
            if key == entity_data_key::FLAGS {
                self.bedrock_flags.fetch_and(mask, Ordering::Relaxed);
            } else {
                self.bedrock_flags_two.fetch_and(mask, Ordering::Relaxed);
            }
        }

        let world = self.world.load();
        let chunk_pos = self.chunk_pos.load();
        let mut metadata = SyncedActorDataList(std::collections::HashMap::new());
        metadata.set(
            entity_data_key::FLAGS,
            MetadataValue::Int64(self.bedrock_flags.load(Ordering::Relaxed)),
        );
        metadata.set(
            entity_data_key::FLAGS_TWO,
            MetadataValue::Int64(self.bedrock_flags_two.load(Ordering::Relaxed)),
        );
        let packet = CSetActorData {
            target_runtime_id: VarULong(self.entity_id as u64),
            actor_data: metadata,
            synced_properties: PropertySyncData {
                int_entries_list: std::collections::HashMap::new(),
                float_entries_list: std::collections::HashMap::new(),
            },
            tick: VarULong(0),
        };
        world.broadcast_to_chunk_bedrock(chunk_pos, &packet);
    }

    /// Plays sound at this entity's position with the entity's sound category
    pub fn play_sound(&self, sound: Sound) {
        self.world
            .load()
            .play_sound(sound, SoundCategory::Neutral, &self.pos.load());
    }

    pub fn set_synced_data<T: MetadataSerializer + Clone + Send + Sync + 'static>(
        &self,
        tracked: pumpkin_data::tracked_data::TrackedData,
        value: T,
    ) -> bool {
        // Sent by the tracker at end of tick, vanilla `sendDirtyEntityData`.
        self.synched_data.set(tracked, value)
    }

    /// Like [`Self::set_synced_data`], but sends the value again even when it is unchanged.
    pub fn set_synced_data_forced<T: MetadataSerializer + Clone + Send + Sync + 'static>(
        &self,
        tracked: pumpkin_data::tracked_data::TrackedData,
        value: T,
    ) {
        self.synched_data.set_forced(tracked, value);
    }

    pub fn send_bedrock_actor_data(&self, bedrock_meta: &SyncedActorDataList) {
        let world = self.world.load();

        if let Some(tracked) = world.entity_tracker.get_tracked_entity(self.entity_id) {
            let self_bedrock = tracked
                .entity
                .get_player()
                .and_then(|p| match p.client.as_ref() {
                    ClientPlatform::Bedrock(client) => Some(client),
                    ClientPlatform::Java(_) => None,
                });
            if !tracked.has_bedrock_watchers() && self_bedrock.is_none() {
                return;
            }
            let packet = CSetActorData {
                target_runtime_id: VarULong(self.entity_id as u64),
                actor_data: SyncedActorDataList(bedrock_meta.0.clone()),
                synced_properties: PropertySyncData {
                    int_entries_list: std::collections::HashMap::new(),
                    float_entries_list: std::collections::HashMap::new(),
                },
                tick: VarULong(0),
            };
            tracked.send_to_tracking_players_bedrock(&packet, &world);
            if let Some(client) = self_bedrock
                && let Ok(packet_data) = client.serialize_packet(&packet)
            {
                client.try_enqueue_packet(packet_data);
            }
            return;
        }

        let players = world.players.load();
        let chunk_pos = self.chunk_pos.load();
        let mut bedrock_recipients = Vec::new();
        for player in players.iter() {
            if player
                .watched_section
                .load()
                .is_within_distance(chunk_pos.x, chunk_pos.y)
                && let ClientPlatform::Bedrock(client) = player.client.as_ref()
            {
                bedrock_recipients.push(client);
            }
        }
        if bedrock_recipients.is_empty() {
            return;
        }

        let packet = CSetActorData {
            target_runtime_id: VarULong(self.entity_id as u64),
            actor_data: SyncedActorDataList(bedrock_meta.0.clone()),
            synced_properties: PropertySyncData {
                int_entries_list: std::collections::HashMap::new(),
                float_entries_list: std::collections::HashMap::new(),
            },
            tick: VarULong(0),
        };
        for recipient in bedrock_recipients {
            if let Ok(packet_data) = recipient.serialize_packet(&packet) {
                recipient.try_enqueue_packet(packet_data);
            }
        }
    }

    fn send_java_metadata_packet(&self, world: &World, packet: &CSetEntityMetadata) {
        if let Some(tracked) = world.entity_tracker.get_tracked_entity(self.entity_id) {
            tracked.send_to_tracking_players(packet, world);
            if let Some(player) = tracked.entity.get_player() {
                player.try_send_client_packet(packet);
            } else if self.entity_type == &EntityType::PLAYER
                && let Some(player) = world.get_player_by_id(self.entity_id)
            {
                player.try_send_client_packet(packet);
            }
        } else {
            let players = world.players.load();
            let chunk_pos = self.chunk_pos.load();
            World::broadcast_java_players(
                packet,
                players.iter().filter(|player| {
                    player.entity_id() == self.entity_id
                        || player
                            .watched_section
                            .load()
                            .is_within_distance(chunk_pos.x, chunk_pos.y)
                }),
            );
        }
    }

    /// Sends the given metadata entries to this entity's viewers, and the matching
    /// actor data to the Bedrock ones when `bedrock_meta` is given.
    pub fn send_meta_data<T: MetadataSerializer>(
        &self,
        meta: &[Metadata<T>],
        bedrock_meta: Option<&SyncedActorDataList>,
    ) {
        let world = self.world.load();
        let version = CURRENT_MC_VERSION;
        let mut buf = Vec::new();
        for m in meta {
            let _ = m.write(&mut buf, &version);
        }
        if !buf.is_empty() {
            buf.put_u8(255);
            let packet = CSetEntityMetadata::new(self.entity_id.into(), buf.into());
            self.send_java_metadata_packet(&world, &packet);
        }

        if let Some(bedrock_meta) = bedrock_meta {
            self.send_bedrock_actor_data(bedrock_meta);
        }
    }

    /// Sends the synced values that changed since the last call to this entity's
    /// viewers, and does nothing when none did.
    pub fn send_dirty_entity_data(&self) {
        if !self.synched_data.is_dirty() {
            return;
        }

        let world = self.world.load();

        // Unwatched, skip the player scan.
        if self.entity_type != &EntityType::PLAYER
            && world
                .entity_tracker
                .get_tracked_entity(self.entity_id)
                .is_some_and(|tracked| !tracked.has_viewers())
        {
            self.synched_data.clear_dirty();
            return;
        }

        let version = CURRENT_MC_VERSION;
        if let Some(buf) = self.synched_data.pack_dirty_for_version(&version) {
            let packet = CSetEntityMetadata::new(self.entity_id.into(), buf);
            self.send_java_metadata_packet(&world, &packet);
        }
        self.synched_data.clear_dirty();
    }

    /// Resends every non-default synced value of this entity to its viewers, the entity
    /// itself included when it is a player.
    ///
    /// Clients discard the entity data they cached whenever the entity is re-created on
    /// their side (a respawn or a dimension change re-creates the local player, and a
    /// spawn packet resets the entity for everyone else), so the values have to be pushed
    /// again even though nothing became dirty on our side.
    pub fn refresh_synced_data(&self) {
        let world = self.world.load();
        let version = CURRENT_MC_VERSION;
        if let Some(buf) = self
            .synched_data
            .get_non_default_values_for_version(&version)
        {
            let packet = CSetEntityMetadata::new(self.entity_id.into(), buf);
            self.send_java_metadata_packet(&world, &packet);
        }
        self.synched_data.clear_dirty();
    }

    pub fn set_pose(&self, pose: EntityPose) {
        if self.pose.load() == pose {
            return;
        }

        let mut pose_event =
            crate::plugin::api::events::entity::entity_pose_change::EntityPoseChangeEvent::new(
                self.entity_id,
                (pose as u8).to_string(),
            );
        if let Some(server) = self.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut pose_event);
            if pose_event.cancelled {
                return;
            }
        }

        self.pose.store(pose);
        let pose = pose as i32;
        let mut bedrock_meta = SyncedActorDataList::new();
        bedrock_meta.set(entity_data_key::POSE_INDEX, MetadataValue::Int(pose));
        self.refresh_dimensions_into(&mut bedrock_meta);
        self.set_synced_data(tracked_data::entity::DATA_POSE, VarInt(pose));
        self.send_bedrock_actor_data(&bedrock_meta);
    }

    /// Vanilla `getDefaultDimensions` changed, e.g. a baby growing up.
    pub fn set_default_dimensions(&self, dimensions: EntityDimensions) {
        self.default_dimensions.store(Some(dimensions));
        self.refresh_dimensions();
    }

    /// Vanilla `LivingEntity.getHitbox`: the bounding box, with the bottom clipped
    /// to the vehicle seat when riding.
    #[must_use]
    pub fn get_hitbox(&self) -> BoundingBox {
        let aabb = self.bounding_box.load();
        let Some(vehicle) = self.get_vehicle() else {
            return aabb;
        };
        vehicle
            .passenger_riding_position(self)
            .map_or(aabb, |seat| aabb.with_min_y(seat.y.max(aabb.min.y)))
    }

    /// Vanilla `refreshDimensions`: size and bounding box for the current pose.
    pub fn refresh_dimensions(&self) {
        let mut metadata = SyncedActorDataList::new();
        self.refresh_dimensions_into(&mut metadata);
        self.send_bedrock_actor_data(&metadata);
    }

    fn refresh_dimensions_into(&self, metadata: &mut SyncedActorDataList) {
        let dimensions = self.get_dimensions(self.pose.load());
        let old = self.entity_dimension.swap(dimensions);
        // Vanilla `reapplyPosition`: the box is rebuilt even at the same size
        self.bounding_box.store(Self::make_bounding_box(
            self.entity_type,
            self.pos.load(),
            &dimensions,
        ));
        metadata.set(
            entity_data_key::WIDTH,
            MetadataValue::Float(dimensions.width),
        );
        metadata.set(
            entity_data_key::HEIGHT,
            MetadataValue::Float(dimensions.height),
        );
        if !self.first_tick.load(Ordering::Relaxed)
            && !self.no_physics.load(Ordering::Relaxed)
            && dimensions.width <= 4.0
            && dimensions.height <= 4.0
            && (dimensions.width > old.width || dimensions.height > old.height)
            && self.entity_type != &EntityType::PLAYER
        {
            self.fudge_position_after_size_change(old);
        }
    }

    /// Vanilla `fudgePositionAfterSizeChange`: a grown entity moves to the closest free spot.
    pub fn fudge_position_after_size_change(&self, previous: EntityDimensions) -> bool {
        // The full entity, so block collisions see its context (powder snow, ...)
        let Some(this) = self.world.load().get_entity_by_id(self.entity_id) else {
            return false;
        };
        self.fudge_position_after_size_change_of(this.as_ref(), previous)
    }

    /// `fudge_position_after_size_change` for a caller that already holds the full entity.
    pub fn fudge_position_after_size_change_of(
        &self,
        this: &dyn EntityBase,
        previous: EntityDimensions,
    ) -> bool {
        let world = self.world.load();
        let new = self.get_dimensions(self.pose.load());
        let previous_height = f64::from(previous.height);
        let (new_width, new_height) = (f64::from(new.width), f64::from(new.height));
        let old_center = self.pos.load().add_raw(0.0, previous_height / 2.0, 0.0);
        let width_delta = f64::from((new.width - previous.width).max(0.0)) + 1.0E-6;
        let height_delta = f64::from((new.height - previous.height).max(0.0)) + 1.0E-6;
        if let Some(free) = world.find_free_position(
            this,
            &BoundingBox::of_size(old_center, width_delta, height_delta, width_delta),
            old_center,
            Vector3::new(new_width, new_height, new_width),
        ) {
            self.set_pos(free.add_raw(0.0, -new_height / 2.0, 0.0));
            return true;
        }
        // Grown both ways: free space for the new width at the old height
        if new.width > previous.width
            && new.height > previous.height
            && let Some(free) = world.find_free_position(
                this,
                &BoundingBox::of_size(old_center, width_delta, 1.0E-6, width_delta),
                old_center,
                Vector3::new(new_width, previous_height, new_width),
            )
        {
            self.set_pos(free.add_raw(0.0, -previous_height / 2.0 + 1.0E-6, 0.0));
            return true;
        }
        false
    }

    /// Vanilla `Entity.fireImmune`: the entity type.
    pub fn is_fire_immune(&self) -> bool {
        self.entity_type.fire_immune || self.fire_immune.load(Ordering::Relaxed)
    }

    /// Vanilla `Entity.isInvulnerableToBase`. Driven by the damage type tags, so datapacks
    /// decide what bypasses invulnerability or counts as fire and fall damage.
    /// `cause` is the attacker (vanilla `DamageSource.getEntity`).
    pub fn is_invulnerable_to(
        &self,
        damage_type: &DamageType,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        let bypasses = damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_INVULNERABILITY);
        let creative_cause = cause
            .and_then(EntityBase::get_player)
            .is_some_and(Player::is_creative);

        self.removed.load(Ordering::SeqCst)
            || (self.is_invulnerable() && !bypasses && !creative_cause)
            || (damage_type.has_tag(&tag::DamageType::MINECRAFT_IS_FIRE) && self.is_fire_immune())
            || (damage_type.has_tag(&tag::DamageType::MINECRAFT_IS_FALL)
                && self
                    .entity_type
                    .has_tag(&tag::EntityType::MINECRAFT_FALL_DAMAGE_IMMUNE))
            // Plugin immunities, which never block damage that bypasses invulnerability.
            || (!bypasses
                && self
                    .damage_immunities
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .contains(damage_type))
    }

    /// Sets if the entity is invulnerable to a specific damage type
    pub fn set_damage_immunity(&self, damage_type: DamageType, immune: bool) {
        let mut immunities = self
            .damage_immunities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if immune {
            if !immunities.contains(&damage_type) {
                immunities.push(damage_type);
            }
        } else {
            // retain is cleaner than finding index and removing
            immunities.retain(|dt| dt != &damage_type);
        }
    }

    /// Sets if the entity is invulnerable to all damage types (except `GENERIC_KILL` and `OUT_OF_WORLD`)
    pub fn set_invulnerable(&self, invulnerable: bool) {
        self.invulnerable.store(invulnerable, Relaxed);
    }

    /// Vanilla `Entity.isInvulnerable`: permanently or temporarily (`invulnerableTime`).
    #[must_use]
    pub fn is_invulnerable(&self) -> bool {
        self.invulnerable.load(Relaxed) || self.invulnerable_time.load(Relaxed) > 0
    }

    /// The `invulnerableTime` countdown of vanilla `Entity.commonTick`.
    pub fn tick_invulnerable_time(&self) {
        if self.invulnerable_time.load(Relaxed) > 0 {
            self.invulnerable_time.fetch_sub(1, Relaxed);
        }
    }

    pub fn check_block_collision(entity: &dyn EntityBase, server: &Server) {
        let aabb = entity.get_entity().bounding_box.load();
        let blockpos = BlockPos::new(
            (aabb.min.x + 0.001).floor() as i32,
            (aabb.min.y + 0.001).floor() as i32,
            (aabb.min.z + 0.001).floor() as i32,
        );
        let blockpos1 = BlockPos::new(
            (aabb.max.x - 0.001).floor() as i32,
            (aabb.max.y - 0.001).floor() as i32,
            (aabb.max.z - 0.001).floor() as i32,
        );
        let world = entity.get_entity().world.load();

        for x in blockpos.0.x..=blockpos1.0.x {
            for y in blockpos.0.y..=blockpos1.0.y {
                for z in blockpos.0.z..=blockpos1.0.z {
                    let pos = BlockPos::new(x, y, z);
                    let (block, state) = world.get_block_and_state(&pos);
                    let block_outlines = state.get_block_outline_shapes_at(&pos);

                    if state.outline_shapes.is_empty() {
                        world
                            .block_registry
                            .on_entity_collision(block, &world, entity, &pos, state, server);
                        let fluid = world.get_fluid(&pos);
                        world
                            .block_registry
                            .on_entity_collision_fluid(fluid, entity);
                        continue;
                    }
                    for outline in block_outlines {
                        let outline_aabb = outline.at_pos(pos);
                        if outline_aabb.intersects(&aabb) {
                            world
                                .block_registry
                                .on_entity_collision(block, &world, entity, &pos, state, server);
                            let fluid = world.get_fluid(&pos);
                            world
                                .block_registry
                                .on_entity_collision_fluid(fluid, entity);
                            break;
                        }
                    }
                }
            }
        }
    }

    /// Vanilla `Entity.teleport(TeleportTransition)`: into another world through
    /// `teleportCrossDimension`, else a move inside this one. Players have their own.
    pub fn teleport_to_world(
        &self,
        position: Vector3<f64>,
        yaw: Option<f32>,
        pitch: Option<f32>,
        world: &Arc<World>,
    ) {
        let current = self.world.load_full();
        if !Arc::ptr_eq(&current, world) && self.entity_type != &EntityType::PLAYER {
            self.teleport_cross_dimension(&current, world, position, yaw, pitch);
            return;
        }
        self.teleport(position, yaw, pitch, world);
    }

    /// Vanilla `Entity.teleportCrossDimension`: a copy made from this entity's saved data
    /// (`restoreFrom`, non-player passengers included) is added to `dest`, and this one leaves
    /// `source` with `RemovalReason::ChangedDimension`. Players riding in the stack travel on
    /// their own and mount the copy again. The copy keeps the UUID, so look it up by UUID.
    fn teleport_cross_dimension(
        &self,
        source: &Arc<World>,
        dest: &Arc<World>,
        position: Vector3<f64>,
        yaw: Option<f32>,
        pitch: Option<f32>,
    ) {
        if self.is_removed() {
            return;
        }
        let Some(old) = source.get_entity_by_id(self.entity_id) else {
            return;
        };
        // Vanilla `stopRiding` (the transition is not a passenger's); a plugin that cancels
        // the dismount keeps the entity here.
        if let Some(vehicle) = self.get_vehicle() {
            vehicle
                .get_entity()
                .remove_passenger_before_teleport(self.entity_id);
            if self.has_vehicle() {
                return;
            }
        }

        let stack = crate::entity::r#type::self_and_passengers(&old);
        let mut riders = Vec::new();
        for entity in &stack {
            if let Some(player) = entity.get_player()
                && let Some(vehicle) = entity.get_entity().get_vehicle()
                && let Some(player) = source.get_player_by_id(player.entity_id())
            {
                vehicle
                    .get_entity()
                    .remove_passenger_on_disconnect(player.entity_id());
                riders.push((player, vehicle.get_entity().entity_uuid));
            }
        }

        let mut nbt = NbtCompound::new();
        old.write_nbt(&mut nbt);
        let portal_process = self
            .portal_manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        for entity in stack.iter().filter(|entity| entity.get_player().is_none()) {
            source.remove_entity_changed_dimension(entity.as_ref());
        }
        // Vanilla `removeAfterChangingDimensions`: the lead comes off without an item. The
        // copy reads `leash` back and drops the lead once the holder never turns up.
        self.remove_leash();

        let Some(new) = crate::entity::r#type::load_entity_from_nbt(&nbt, position, dest) else {
            return;
        };
        // Vanilla `calculatePassengerTransition`: passengers keep their turn relative to the
        // vehicle; the vehicle's next tick puts them on their seats.
        let yaw_delta = yaw.map(|yaw| yaw - self.yaw.load());
        let pitch_delta = pitch.map(|pitch| pitch - self.pitch.load());
        let new_stack = crate::entity::r#type::self_and_passengers(&new);
        for entity in &new_stack {
            let base = entity.get_entity();
            if Arc::ptr_eq(entity, &new) {
                base.set_teleport_position(position, yaw, pitch);
            } else {
                base.set_teleport_position(
                    position,
                    yaw_delta.map(|delta| base.yaw.load() + delta),
                    pitch_delta.map(|delta| base.pitch.load() + delta),
                );
            }
        }
        *new.get_entity()
            .portal_manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = portal_process;
        for entity in &new_stack {
            match entity.get_mob() {
                Some(mob) => mob.mob_init_data_tracker(),
                None => entity.init_data_tracker(),
            }
        }
        let Some(first_rider) = riders.first().map(|(player, _)| player.clone()) else {
            for entity in new_stack {
                dest.add_entity_silent(entity);
            }
            self.teleport_spectators(source, dest, position, yaw, pitch);
            return;
        };

        // Vanilla moves the riding players within the same tick and mounts them before anyone
        // sees the copy. A player's own world change runs as a task here, so the copy joins
        // `dest` once its players stand there, and they are seated before its first tick:
        // others never see it empty.
        let task_dest = dest.clone();
        let _ = first_rider.spawn_task(async move {
            let dest = task_dest;
            let mut arrived = Vec::new();
            for (player, vehicle_uuid) in riders {
                let player_yaw = yaw_delta.map(|delta| player.get_entity().yaw.load() + delta);
                player
                    .teleport_world(dest.clone(), position, player_yaw, None)
                    .await;
                if Arc::ptr_eq(&player.world(), &dest) {
                    arrived.push((player, vehicle_uuid));
                }
            }
            for entity in &new_stack {
                dest.add_entity_silent(entity.clone());
            }
            for (player, vehicle_uuid) in arrived {
                if let Some(vehicle) = new_stack
                    .iter()
                    .find(|entity| entity.get_entity().entity_uuid == vehicle_uuid)
                {
                    vehicle.get_entity().add_passenger(vehicle.clone(), player);
                }
            }
        });

        self.teleport_spectators(source, dest, position, yaw, pitch);
    }

    /// Vanilla `teleportSpectators`: players watching through this entity go to the same place
    /// and get their own view back.
    fn teleport_spectators(
        &self,
        source: &Arc<World>,
        dest: &Arc<World>,
        position: Vector3<f64>,
        yaw: Option<f32>,
        pitch: Option<f32>,
    ) {
        let watchers: Vec<_> = source
            .players
            .load()
            .iter()
            .filter(|player| player.get_camera_entity_id() == self.entity_id)
            .cloned()
            .collect();
        for watcher in watchers {
            let dest = dest.clone();
            let task_player = watcher.clone();
            let _ = watcher.spawn_task(async move {
                task_player.teleport_world(dest, position, yaw, pitch).await;
                task_player.reset_camera();
            });
        }
    }

    /// The position and rotation part of a teleport, without telling anyone.
    fn set_teleport_position(&self, position: Vector3<f64>, yaw: Option<f32>, pitch: Option<f32>) {
        self.set_pos(position);
        self.last_pos.store(position);
        // Vanilla `teleportSetPosition`: `clearMovementThisTick`.
        self.movement_this_tick
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        if let Some(yaw) = yaw {
            self.yaw.store(yaw);
            self.head_yaw.store(yaw);
        }
        if let Some(pitch) = pitch {
            self.set_pitch(pitch);
        }
    }

    pub fn teleport(
        &self,
        position: Vector3<f64>,
        yaw: Option<f32>,
        pitch: Option<f32>,
        world: &World,
    ) {
        // Update server-side position and bounding box
        self.set_pos(position);
        if let Some(yaw) = yaw {
            self.yaw.store(yaw);
        }
        if let Some(pitch) = pitch {
            self.set_pitch(pitch);
        }
        // Update cache so we don't send rubberbanding deltas
        self.last_sent_pos.store(position);
        if let Some(yaw) = yaw {
            self.last_sent_yaw
                .store(pumpkin_util::math::pack_degrees(yaw), Relaxed);
            self.last_sent_head_yaw
                .store(pumpkin_util::math::pack_degrees(yaw), Relaxed);
        }
        if let Some(pitch) = pitch {
            self.last_sent_pitch
                .store(pumpkin_util::math::pack_degrees(pitch), Relaxed);
        }
        let chunk_pos = self.chunk_pos.load();
        world.broadcast_to_chunk(
            chunk_pos,
            &CEntityPositionSync::new(
                self.entity_id.into(),
                position,
                self.velocity.load(),
                yaw.unwrap_or(self.yaw.load()),
                pitch.unwrap_or(self.pitch.load()),
                yaw.unwrap_or(self.head_yaw.load()),
                self.on_ground.load(Ordering::SeqCst),
            ),
        );
    }

    pub fn get_eye_pos(&self) -> Vector3<f64> {
        let pos = self.pos.load();
        Vector3::new(pos.x, pos.y + self.get_eye_height(), pos.z)
    }

    /// Vanilla `LivingEntity.hasLineOfSight`: no colliding block between the two eye
    /// positions (`ClipContext.Block.COLLIDER`), so glass blocks the view.
    #[must_use]
    pub fn has_line_of_sight(&self, other: &Self) -> bool {
        let from = self.get_eye_pos();
        let to = other.get_eye_pos();
        let distance_sq = from.squared_distance_to_vec(&to);
        if distance_sq.is_nan() || distance_sq > 128.0 * 128.0 {
            return false;
        }
        self.world
            .load_full()
            .clip(&pumpkin_world::clip::ClipContext::new(
                from,
                to,
                pumpkin_world::clip::ClipBlock::Collider,
                pumpkin_world::clip::ClipFluid::None,
            ))
            .is_miss
    }

    pub fn get_eye_y(&self) -> f64 {
        self.pos.load().y + f64::from(self.entity_dimension.load().eye_height)
    }

    pub fn is_removed(&self) -> bool {
        self.removal_reason.load().is_some()
    }

    pub fn is_alive(&self) -> bool {
        !self.is_removed()
    }

    /// Vanilla `isAffectedByBlocks`; `Vex` and `ShulkerBullet` stay affected by the blocks they
    /// fly through.
    #[must_use]
    pub fn is_affected_by_blocks(&self) -> bool {
        !self.is_removed()
            && (!self.no_physics.load(Ordering::Relaxed)
                || self.entity_type == &EntityType::VEX
                || self.entity_type == &EntityType::SHULKER_BULLET)
    }

    #[must_use]
    pub fn is_in_wall(&self) -> bool {
        if self.no_physics.load(Ordering::Relaxed) {
            return false;
        }

        let eye_pos = self.get_eye_pos();
        let half_width = (f64::from(self.entity_dimension.load().width) * 0.8) / 2.0;
        let eye_bb = BoundingBox::new(
            Vector3::new(eye_pos.x - half_width, eye_pos.y, eye_pos.z - half_width),
            Vector3::new(
                eye_pos.x + half_width,
                eye_pos.y + 1.0e-6,
                eye_pos.z + half_width,
            ),
        );
        let min = eye_bb.min_block_pos();
        let max = eye_bb.max_block_pos();
        let world = self.world.load();

        for pos in BlockPos::iterate(min, max) {
            let (block, state) = world.get_block_and_state(&pos);
            if state.is_air() {
                continue;
            }

            if blocks_movement(state, block.id) && state.is_full_cube() {
                return true;
            }
        }

        false
    }

    pub const LEASH_SNAP_DISTANCE: f64 = 12.0;
    pub const LEASH_ELASTIC_DISTANCE: f64 = 6.0;

    #[expect(
        clippy::needless_pass_by_value,
        reason = "callers pass owned or cast Arc<dyn EntityBase>"
    )]
    /// Returns false if a plugin cancelled the leash event.
    pub fn leash_to(&self, holder: Arc<dyn EntityBase>) -> bool {
        self.fire_leash_event(&holder) && self.attach_leash(&holder)
    }

    /// Moves the leash to `holder` only while `expected_holder_id` still holds it. The check and
    /// the swap happen under one lock, so concurrent transfers (players' packets are handled in
    /// parallel) cannot both win. Returns whether the leash moved.
    pub fn leash_to_if_held_by(
        &self,
        expected_holder_id: i32,
        holder: &Arc<dyn EntityBase>,
    ) -> bool {
        let held_by = |leashed_to: &Option<Weak<dyn EntityBase>>| {
            leashed_to
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|current| current.get_entity().entity_id == expected_holder_id)
        };
        // Cheap check first so the plugin event only fires for entities that will move. Each lock
        // is released before the next call: the event and `attach_leash` may lock it again.
        let held = held_by(
            &self
                .leashed_to
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        if !held || !self.fire_leash_event(holder) || !self.leave_vehicle_for_leash() {
            return false;
        }
        let mut leashed_to = self
            .leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !held_by(&leashed_to) {
            return false;
        }
        let old_holder = self.replace_leash_holder(&mut leashed_to, Some(holder));
        drop(leashed_to);
        self.send_leash_attached(holder);
        if let Some(old_holder) = old_holder.as_ref().and_then(Weak::upgrade) {
            old_holder.notify_leashee_removed();
        }
        true
    }

    pub(crate) fn attach_leash_if_free(&self, holder: &Arc<dyn EntityBase>) -> bool {
        if !self.leave_vehicle_for_leash() {
            return false;
        }
        let mut leashed_to = self
            .leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if leashed_to.is_some() {
            return false;
        }
        self.replace_leash_holder(&mut leashed_to, Some(holder));
        drop(leashed_to);
        self.send_leash_attached(holder);
        true
    }

    /// Fires `PlayerLeashEntityEvent` when a player becomes the holder. Returns false if a plugin
    /// cancelled it.
    pub(crate) fn fire_leash_event(&self, holder: &Arc<dyn EntityBase>) -> bool {
        let world = self.world.load();
        if let Some(server) = world.server.upgrade()
            && let Some(player) = holder.get_player()
            && let Some(player_arc) = world.get_player_by_uuid(player.gameprofile.id)
        {
            let mut event =
                crate::plugin::api::events::player::player_leash_entity::PlayerLeashEntityEvent {
                    player: player_arc,
                    entity_id: self.entity_id,
                    holder_id: holder.get_entity().entity_id,
                    cancelled: false,
                };
            server.plugin_manager.fire_blocking(&server, &mut event);
            return !event.cancelled;
        }
        true
    }

    pub fn attach_leash(&self, holder: &Arc<dyn EntityBase>) -> bool {
        if !self.leave_vehicle_for_leash() {
            return false;
        }
        let mut leashed_to = self
            .leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let old_holder = self.replace_leash_holder(&mut leashed_to, Some(holder));
        drop(leashed_to);
        self.send_leash_attached(holder);
        if let Some(old_holder) = old_holder.as_ref().and_then(Weak::upgrade)
            && old_holder.get_entity().entity_id != holder.get_entity().entity_id
        {
            old_holder.notify_leashee_removed();
        }
        true
    }

    fn replace_leash_holder(
        &self,
        leashed_to: &mut std::sync::MutexGuard<'_, Option<Weak<dyn EntityBase>>>,
        holder: Option<&Arc<dyn EntityBase>>,
    ) -> Option<Weak<dyn EntityBase>> {
        let saved_holder = holder.and_then(|holder| {
            let entity = holder.get_entity();
            // A knot's save key is its current position, which can move after attachment.
            (entity.entity_type != &EntityType::LEASH_KNOT).then(|| {
                Box::new(SavedLeashHolder {
                    holder: Arc::downgrade(holder),
                    uuid: entity.entity_uuid,
                })
            })
        });
        *self
            .saved_leash_holder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = saved_holder;
        std::mem::replace(&mut **leashed_to, holder.map(Arc::downgrade))
    }

    fn leave_vehicle_for_leash(&self) -> bool {
        if let Some(vehicle) = self.get_vehicle() {
            vehicle.get_entity().remove_passenger(self.entity_id);
        }
        self.get_vehicle().is_none()
    }

    /// Resets the leash motion and tells clients about the new holder. Call it without holding
    /// `leashed_to`: sending the packet runs plugin handlers that may lock it again.
    fn send_leash_attached(&self, holder: &Arc<dyn EntityBase>) {
        let holder_entity_id = holder.get_entity().entity_id;
        self.leash_angular_momentum.store(0.0);
        *self
            .delayed_leash
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;

        let je_packet = pumpkin_protocol::java::client::play::CSetEntityLink::new(
            self.entity_id,
            holder_entity_id,
            true,
        );
        self.bedrock_flags
            .fetch_or(1i64 << entity_data_flag::LEASHED, Ordering::Relaxed);
        let mut bedrock_meta = SyncedActorDataList::new();
        bedrock_meta.set(
            entity_data_key::LEASH_HOLDER,
            MetadataValue::Int64(i64::from(holder_entity_id)),
        );
        bedrock_meta.set(
            entity_data_key::FLAGS,
            MetadataValue::Int64(self.bedrock_flags.load(Ordering::Relaxed)),
        );
        let be_packet = CSetActorData {
            target_runtime_id: VarULong(self.entity_id as u64),
            actor_data: bedrock_meta,
            synced_properties: PropertySyncData::default(),
            tick: VarULong(0),
        };

        self.leash_release_cancelled.store(false, Ordering::Relaxed);
        self.world.load().broadcast_to_chunk_editioned(
            self.chunk_pos.load(),
            &je_packet,
            &be_packet,
        );
    }

    /// Removes the leash unless plugins cancel, returning whether this call removed it.
    pub fn unleash(&self) -> bool {
        self.unleash_held_by(None)
    }

    fn unleash_held_by(&self, held_by: Option<i32>) -> bool {
        let Some(holder) = self.get_leash_holder() else {
            return false;
        };
        let holder_id = holder.get_entity().entity_id;
        if held_by.is_some_and(|expected| expected != holder_id) {
            return false;
        }
        self.fire_unleash_events(Some(&holder)) && self.take_leash(Some(holder_id))
    }

    fn fire_unleash_events(&self, holder: Option<&Arc<dyn EntityBase>>) -> bool {
        let world = self.world.load();
        let Some(server) = world.server.upgrade() else {
            return true;
        };
        let mut event = crate::plugin::api::events::entity::entity_unleash::EntityUnleashEvent::new(
            self.entity_id,
            "unleashed".to_string(),
        );
        server.plugin_manager.fire_blocking(&server, &mut event);
        if event.cancelled {
            return false;
        }
        if let Some(player) = holder.and_then(|holder| holder.get_player())
            && let Some(player_arc) = world.get_player_by_uuid(player.gameprofile.id)
        {
            let mut event = crate::plugin::api::events::player::player_unleash_entity::PlayerUnleashEntityEvent {
                player: player_arc,
                entity_id: self.entity_id,
                cancelled: false,
            };
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return false;
            }
        }
        true
    }

    fn release_leash_on_tick(&self, holder: Option<&Arc<dyn EntityBase>>, drop_lead: bool) {
        if self.leash_release_cancelled.load(Ordering::Relaxed) {
            return;
        }
        if !self.fire_unleash_events(holder) {
            self.leash_release_cancelled.store(true, Ordering::Relaxed);
            return;
        }
        let released = holder.map_or_else(
            || self.take_expired_leash(),
            |holder| self.take_leash(Some(holder.get_entity().entity_id)),
        );
        if released && drop_lead {
            self.spawn_at_location(ItemStack::new(1, &pumpkin_data::item::Item::LEAD));
        }
    }

    /// Cuts leash connections, returning `None` when there are none to cut.
    /// `Some(false)` means no cut succeeded; callers must not fall through to shearing.
    pub fn shear_off_all_leash_connections(
        &self,
        caller: &(impl EntityBase + ?Sized),
        player: Option<&Arc<Player>>,
    ) -> Option<bool> {
        let world = self.world.load();
        let area = BoundingBox::of_size(self.bounding_box.load().get_center(), 32.0, 32.0, 32.0);
        let connections = world
            .get_entities_at_box(&area)
            .into_iter()
            .filter(|entity| {
                entity
                    .get_entity()
                    .get_leash_holder()
                    .is_some_and(|holder| holder.get_entity().entity_id == self.entity_id)
            })
            .collect::<Vec<_>>();
        if self.get_leash_holder().is_none() && connections.is_empty() {
            return None;
        }
        let mut dropped = self.drop_leash_from_shearing(player, None);
        for entity in connections {
            dropped |= entity
                .get_entity()
                .drop_leash_from_shearing(player, Some(self.entity_id));
        }
        if dropped {
            world.emit_game_event_with_context(
                GameEvent::Shear.name(),
                self.pos.load(),
                &crate::world::game_event::GameEventContext {
                    source_entity: player.map(|player| player.as_ref() as &dyn EntityBase),
                },
            );
            world.play_sound(
                Sound::ItemShearsSnip,
                player.map_or_else(|| caller.sound_source(), |player| player.sound_source()),
                &self.block_pos.load().to_centered_f64(),
            );
        }
        Some(dropped)
    }

    fn drop_leash_from_shearing(&self, player: Option<&Arc<Player>>, held_by: Option<i32>) -> bool {
        let Some(holder) = self.get_leash_holder() else {
            return false;
        };
        if held_by.is_some_and(|holder_id| holder.get_entity().entity_id != holder_id) {
            return false;
        }
        if let Some(server) = self.world.load().server.upgrade() {
            let mut event =
                crate::plugin::api::events::entity::entity_unleash::EntityUnleashEvent::new(
                    self.entity_id,
                    "unleashed".to_string(),
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return false;
            }
            if let Some(player) = player {
                let mut event = crate::plugin::api::events::player::player_unleash_entity::PlayerUnleashEntityEvent {
                    player: player.clone(),
                    entity_id: self.entity_id,
                    cancelled: false,
                };
                server.plugin_manager.fire_blocking(&server, &mut event);
                if event.cancelled {
                    return false;
                }
            }
        }
        if !self.take_leash(held_by) {
            return false;
        }
        self.spawn_at_location(ItemStack::new(1, &pumpkin_data::item::Item::LEAD));
        true
    }

    /// Removes the leash, returning whether this call took the connection.
    pub fn remove_leash(&self) -> bool {
        self.take_leash(None)
    }

    fn take_leash(&self, held_by: Option<i32>) -> bool {
        let mut leashed_to = self
            .leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(holder_id) = held_by
            && leashed_to
                .as_ref()
                .and_then(Weak::upgrade)
                .is_none_or(|holder| holder.get_entity().entity_id != holder_id)
        {
            return false;
        }
        let old_holder = self.replace_leash_holder(&mut leashed_to, None);
        drop(leashed_to);
        if let Some(old_holder) = &old_holder {
            self.send_leash_removed();
            self.leash_release_cancelled.store(false, Ordering::Relaxed);
            if let Some(holder) = old_holder.upgrade() {
                holder.notify_leashee_removed();
            }
        }
        old_holder.is_some()
    }

    pub fn drop_leash(&self) -> bool {
        if !self.has_leash_data() {
            return false;
        }
        let removed = if self.is_leashed() {
            self.unleash()
        } else {
            self.fire_unleash_events(None) && self.take_expired_leash()
        };
        if !removed {
            return false;
        }
        self.spawn_at_location(ItemStack::new(1, &pumpkin_data::item::Item::LEAD));
        true
    }

    fn take_expired_leash(&self) -> bool {
        let mut leashed_to = self
            .leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if leashed_to
            .as_ref()
            .is_none_or(|holder| holder.strong_count() > 0)
        {
            return false;
        }
        self.replace_leash_holder(&mut leashed_to, None);
        drop(leashed_to);
        self.send_leash_removed();
        self.leash_release_cancelled.store(false, Ordering::Relaxed);
        true
    }

    pub fn has_leash_data(&self) -> bool {
        self.leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    /// Vanilla `Leashable.leashableLeashedTo`: entities in the 32 block box around this one
    /// that are leashed to it.
    pub fn leashable_leashed_to(&self) -> Vec<Arc<dyn EntityBase>> {
        leashable_in_area(
            &self.world.load(),
            self.bounding_box.load().get_center(),
            self.entity_id,
        )
    }

    pub fn drop_all_leash_connections(&self) -> bool {
        let world = self.world.load();
        let mut dropped = self.drop_leash();
        for other in self.leashable_leashed_to() {
            let other = other.get_entity();
            // Another player may have moved this leash since the scan.
            let still_held = other
                .get_leash_holder()
                .is_some_and(|holder| holder.get_entity().entity_id == self.entity_id);
            if still_held && other.drop_leash() {
                dropped = true;
            }
        }

        if dropped {
            if self.entity_type == &EntityType::LEASH_KNOT {
                self.remove();
            }
            world.emit_game_event(
                pumpkin_data::game_event::GameEvent::Shear.name(),
                self.pos.load(),
            );
        }
        dropped
    }

    fn send_leash_removed(&self) {
        let je_packet =
            pumpkin_protocol::java::client::play::CSetEntityLink::new(self.entity_id, -1, true);
        self.bedrock_flags
            .fetch_and(!(1i64 << entity_data_flag::LEASHED), Ordering::Relaxed);
        let mut bedrock_meta = SyncedActorDataList::new();
        bedrock_meta.set(entity_data_key::LEASH_HOLDER, MetadataValue::Int64(-1));
        bedrock_meta.set(
            entity_data_key::FLAGS,
            MetadataValue::Int64(self.bedrock_flags.load(Ordering::Relaxed)),
        );
        let be_packet = CSetActorData {
            target_runtime_id: VarULong(self.entity_id as u64),
            actor_data: bedrock_meta,
            synced_properties: PropertySyncData::default(),
            tick: VarULong(0),
        };

        self.world.load().broadcast_to_chunk_editioned(
            self.chunk_pos.load(),
            &je_packet,
            &be_packet,
        );
    }

    pub fn write_leash_data(&self, nbt: &mut NbtCompound) {
        let attachment = self
            .leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .and_then(|weak| {
                if let Some(holder) = weak.upgrade() {
                    let entity = holder.get_entity();
                    return Some(if entity.entity_type == &EntityType::LEASH_KNOT {
                        DelayedLeash::Knot(entity.block_pos.load())
                    } else {
                        DelayedLeash::Entity(entity.entity_uuid)
                    });
                }
                self.saved_leash_holder
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                    .filter(|saved| Weak::ptr_eq(&saved.holder, weak))
                    .map(|saved| DelayedLeash::Entity(saved.uuid))
            });
        let leash = attachment.or_else(|| {
            *self
                .delayed_leash
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        });
        match leash {
            Some(DelayedLeash::Entity(uuid)) => {
                let mut tag = NbtCompound::new();
                tag.put_uuid("UUID", uuid);
                nbt.put_compound("leash", tag);
            }
            Some(DelayedLeash::Knot(pos)) => nbt.put("leash", block_pos_to_tag(pos)),
            None => {}
        }
    }

    pub fn read_leash_data(&self, nbt: &NbtCompound) {
        let leash = match nbt.get("leash") {
            Some(NbtTag::Compound(tag)) => tag.get_uuid("UUID").map(DelayedLeash::Entity),
            Some(pos @ NbtTag::IntArray(_)) => block_pos_from_tag(pos).map(DelayedLeash::Knot),
            _ => None,
        };
        if leash.is_none() {
            self.remove_leash();
        }
        let mut leashed_to = self
            .leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.replace_leash_holder(&mut leashed_to, None);
        drop(leashed_to);
        *self
            .delayed_leash
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = leash;
    }

    fn restore_leash_from_save(&self, delayed: DelayedLeash) {
        let world = self.world.load();
        let holder = match delayed {
            DelayedLeash::Entity(uuid) => world.get_entity_by_uuid(uuid).or_else(|| {
                world
                    .get_player_by_uuid(uuid)
                    .map(|p| p as Arc<dyn EntityBase>)
            }),
            DelayedLeash::Knot(pos) => Some(LeashKnotEntity::get_or_create(&world, pos)),
        };
        if let Some(holder) = holder {
            self.attach_leash(&holder);
        } else if self.tick_count.load(Relaxed) > LEASH_RESTORE_TIMEOUT {
            self.spawn_at_location(ItemStack::new(1, &pumpkin_data::item::Item::LEAD));
            *self
                .delayed_leash
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
    }

    /// Applies leash snapping and the elastic pull. Mobs handle the other outcomes.
    pub fn tick_leash(&self, caller: &dyn EntityBase) -> LeashTick {
        let delayed = *self
            .delayed_leash
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(delayed) = delayed {
            self.restore_leash_from_save(delayed);
        }

        let holder = {
            let Ok(guard) = self.leashed_to.try_lock() else {
                return LeashTick::NotLeashed;
            };
            let Some(holder) = guard.as_ref() else {
                return LeashTick::NotLeashed;
            };
            holder.upgrade()
        };

        let world = self.world.load();
        let stale_holder = holder.clone();
        let Some(holder) = holder
            .filter(|holder| caller.can_interact_with_level() && holder.can_interact_with_level())
        else {
            self.release_leash_on_tick(
                stale_holder.as_ref(),
                world.level_info.load().game_rules.entity_drops,
            );
            return LeashTick::NotLeashed;
        };
        let holder_entity = holder.get_entity();
        if !Arc::ptr_eq(&holder_entity.world.load(), &world) {
            return LeashTick::NotLeashed;
        }

        let distance = self.leash_distance_to(holder_entity);
        if distance > caller.leash_snap_distance() {
            // Vanilla `leashTooFarBehaviour`; a plugin cancelling the unleash keeps the leash.
            if !self.drop_leash() {
                return LeashTick::NotLeashed;
            }
            let holder_pos = holder_entity.pos.load();
            self.world
                .load()
                .play_sound(Sound::ItemLeadBreak, SoundCategory::Neutral, &holder_pos);
            return LeashTick::Snapped;
        }
        let elastic_threshold = caller.leash_elastic_distance()
            - f64::from(holder_entity.width())
            - f64::from(self.width());
        let result = if distance > elastic_threshold
            && self.check_elastic_interactions(caller, holder.as_ref())
        {
            LeashTick::Elastic(holder)
        } else {
            LeashTick::CloseRange(holder)
        };

        let momentum = self.leash_angular_momentum.load();
        self.yaw.store(self.yaw.load() - momentum as f32);
        self.leash_angular_momentum
            .store(momentum * f64::from(self.leash_angular_friction()));
        result
    }

    /// Pulls the entity back with a damped spring on each attachment point beyond the slack.
    fn check_elastic_interactions(&self, caller: &dyn EntityBase, holder: &dyn EntityBase) -> bool {
        let quad_connection = holder.support_quad_leash_as_holder() && caller.support_quad_leash();
        let slack_distance = caller.leash_elastic_distance();
        let (entity_points, holder_points): (&[Vector3<f64>], &[Vector3<f64>]) = if quad_connection
        {
            (
                &SHARED_QUAD_ATTACHMENT_POINTS,
                &SHARED_QUAD_ATTACHMENT_POINTS,
            )
        } else {
            (&[ENTITY_ATTACHMENT_POINT], &[LEASHER_ATTACHMENT_POINT])
        };

        let holder_entity = holder.get_entity();
        let entity_movement = holder_movement(caller);
        let entity_dimensions = Vector3::new(
            f64::from(self.width()),
            f64::from(self.height()),
            f64::from(self.width()),
        );
        let holder_dimensions = Vector3::new(
            f64::from(holder_entity.width()),
            f64::from(holder_entity.height()),
            f64::from(holder_entity.width()),
        );
        let entity_yaw = self.yaw.load().to_radians();
        let holder_yaw = holder_entity.yaw.load().to_radians();
        let entity_pos = self.pos.load();
        let holder_pos = holder_entity.pos.load();

        let mut force = Vector3::new(0.0, 0.0, 0.0);
        let mut torque = 0.0;
        let mut pulled = false;
        for (entity_point, holder_point) in entity_points.iter().zip(holder_points) {
            let lever_arm = y_rot(
                entity_point.multiply(
                    entity_dimensions.x,
                    entity_dimensions.y,
                    entity_dimensions.z,
                ),
                -entity_yaw,
            );
            let entity_attach = entity_pos + lever_arm;
            let holder_attach = holder_pos
                + y_rot(
                    holder_point.multiply(
                        holder_dimensions.x,
                        holder_dimensions.y,
                        holder_dimensions.z,
                    ),
                    -holder_yaw,
                );
            let attach_distance = (holder_attach - entity_attach).length();
            if attach_distance < slack_distance {
                continue;
            }
            let mut displacement =
                (holder_attach - entity_attach).normalize() * (attach_distance - slack_distance);
            torque += lever_arm.z * displacement.x - lever_arm.x * displacement.z;
            if entity_movement.dot(&displacement) >= 0.0 {
                displacement = displacement * f64::from(0.3f32);
            }
            force += displacement;
            pulled = true;
        }
        if !pulled {
            return false;
        }

        let scale = if quad_connection { 0.25 } else { 1.0 };
        self.leash_angular_momentum.store(
            self.leash_angular_momentum.load() + LEASH_TORSIONAL_ELASTICITY * torque * scale,
        );
        let relative_velocity = holder_movement(holder) - known_movement(caller);
        let pull = (force * scale).multiply(
            LEASH_AXIS_ELASTICITY.x,
            LEASH_AXIS_ELASTICITY.y,
            LEASH_AXIS_ELASTICITY.z,
        ) + relative_velocity * LEASH_STIFFNESS;
        self.velocity.store(self.velocity.load() + pull);
        self.velocity_dirty.store(true, Relaxed);
        true
    }

    fn leash_angular_friction(&self) -> f32 {
        if self.on_ground.load(Ordering::Relaxed) {
            let below = self.get_block_pos_below_that_affects_my_movement();
            self.world.load().get_block(&below).slipperiness * 0.91
        } else if self.touching_water.load(Ordering::Relaxed)
            || self.touching_lava.load(Ordering::Relaxed)
        {
            0.8
        } else {
            0.91
        }
    }

    /// Caps a fall a taut leash has caught.
    pub fn check_fall_distance_accumulation(&self, living: &LivingEntity) {
        if self.velocity.load().y > -0.5 && living.fall_distance.load() > 1.0 {
            living.fall_distance.store(1.0);
        }
    }

    fn leash_distance_to(&self, other: &Self) -> f64 {
        let center = |entity: &Self| {
            let bounding_box = entity.bounding_box.load();
            (bounding_box.min + bounding_box.max) * 0.5
        };
        (center(other) - center(self)).length()
    }

    pub fn spawn_at_location(&self, stack: ItemStack) {
        self.spawn_at_location_with_offset(stack, Vector3::default());
    }

    pub fn spawn_at_location_with_offset(&self, stack: ItemStack, offset: Vector3<f64>) {
        self.spawn_at_location_invulnerable(stack, offset, 0);
    }

    /// `spawnAtLocation`, then `setInvulnerableTime(invulnerable_time)` on the dropped item.
    pub fn spawn_at_location_invulnerable(
        &self,
        stack: ItemStack,
        offset: Vector3<f64>,
        invulnerable_time: i32,
    ) {
        if stack.is_empty() || stack.is_broken() {
            return;
        }
        if let Some(captured) = self
            .captured_drops
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            captured.push(stack);
            return;
        }
        let world = self.world.load();
        let pos = self.pos.load() + offset;
        let entity = Self::new(world.clone(), pos, &EntityType::ITEM);
        if !world.fire_item_spawn_event(&entity, &stack) {
            return;
        }
        entity.invulnerable_time.store(invulnerable_time, Relaxed);
        let item_entity = ItemEntity::new(entity, stack);
        world.spawn_entity(Arc::new(item_entity));
    }

    pub fn has_passengers(&self) -> bool {
        !self
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
    }

    pub fn has_passenger(&self, id: i32) -> bool {
        self.passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|passenger| passenger.get_entity().entity_id == id)
    }

    pub fn has_vehicle(&self) -> bool {
        self.vehicle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(|v| v.strong_count() > 0)
    }

    pub fn get_vehicle(&self) -> Option<Arc<dyn EntityBase>> {
        self.vehicle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// Vanilla `getRootVehicle`, `None` when not riding.
    pub fn get_root_vehicle(&self) -> Option<Arc<dyn EntityBase>> {
        let mut root = self.get_vehicle()?;
        while let Some(vehicle) = root.get_entity().get_vehicle() {
            root = vehicle;
        }
        Some(root)
    }

    /// Vanilla `isPassengerOfSameVehicle`: same root vehicle, or the same entity.
    #[must_use]
    pub fn is_passenger_of_same_vehicle(&self, other: &Self) -> bool {
        self.root_vehicle_id() == other.root_vehicle_id()
    }

    pub fn is_leashed(&self) -> bool {
        self.leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(|h| h.strong_count() > 0)
    }

    pub fn get_leash_holder(&self) -> Option<Arc<dyn EntityBase>> {
        self.leashed_to
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .and_then(Weak::upgrade)
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "callers pass owned Arc for vehicle and passenger"
    )]
    pub fn add_passenger(&self, vehicle: Arc<dyn EntityBase>, passenger: Arc<dyn EntityBase>) {
        let mut mount_event =
            crate::plugin::api::events::entity::entity_mount::EntityMountEvent::new(
                passenger.get_entity().entity_id,
                self.entity_id,
            );
        let mut vehicle_enter =
            crate::plugin::api::events::vehicle::vehicle_enter::VehicleEnterEvent::new(
                self.entity_id,
                passenger.get_entity().entity_id,
            );
        if let Some(server) = self.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut mount_event);
            server
                .plugin_manager
                .fire_blocking(&server, &mut vehicle_enter);
        }
        if mount_event.cancelled || vehicle_enter.cancelled {
            return;
        }

        let passenger_entity = passenger.get_entity();
        if passenger.get_mob().is_some()
            && passenger_entity.has_leash_data()
            && !passenger_entity.drop_leash()
        {
            return;
        }
        *passenger_entity
            .vehicle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::downgrade(&vehicle));
        self.capture_riding_offset(passenger.as_ref());

        let mut passengers = self
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let passenger_entity_id = passenger_entity.entity_id;
        passenger_entity
            .bedrock_flags
            .fetch_or(1i64 << entity_data_flag::RIDING, Ordering::Relaxed);
        let mut rider_meta = SyncedActorDataList::new();
        rider_meta.set(
            entity_data_key::FLAGS,
            MetadataValue::Int64(passenger_entity.bedrock_flags.load(Ordering::Relaxed)),
        );
        passenger_entity.send_bedrock_actor_data(&rider_meta);

        let added_passenger = passenger.clone();
        passengers.push(passenger);
        let link_type = if passengers.len() == 1 { 1 } else { 2 };

        let passenger_ids: Vec<VarInt> = passengers
            .iter()
            .map(|p| VarInt(p.get_entity().entity_id))
            .collect();
        let was_vehicle = passengers.len() > 1;
        drop(passengers);
        if let Some(vehicle) = self.world.load().get_entity_by_id(self.entity_id) {
            vehicle.on_passenger_added(added_passenger.as_ref(), was_vehicle);
        }
        // Vanilla `Entity.startRiding`: the rider is heard mounting at the vehicle
        self.world.load().emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::EntityMount.name(),
            self.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(added_passenger.as_ref()),
            },
        );

        self.trigger_started_riding();

        let be_link = pumpkin_protocol::bedrock::client::CSetActorLink {
            link: pumpkin_protocol::bedrock::client::common::ActorLink {
                ridden_unique_id: VarLong(i64::from(self.entity_id)),
                rider_unique_id: VarLong(i64::from(passenger_entity_id)),
                link_type,
                immediate: true,
                rider_initiated: true,
                vehicle_angular_velocity: 0.0,
            },
        };

        let world = self.world.load();
        let chunk_pos = self.chunk_pos.load();
        world.broadcast_to_chunk_editioned(
            chunk_pos,
            &CSetPassengers::new(VarInt(self.entity_id), &passenger_ids),
            &be_link,
        );
    }

    /// The end of vanilla `startRiding`: every player on the vehicle triggers
    /// `START_RIDING_TRIGGER`. Its predicates read the passengers, so their lock must be free.
    fn trigger_started_riding(&self) {
        let passengers = self
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for passenger in &passengers {
            let Some(player) = passenger.get_player() else {
                continue;
            };
            let other = passengers
                .iter()
                .find(|other| other.get_entity().entity_id != player.entity_id());
            player.trigger_advancement(
                crate::entity::player::advancement::trigger::AdvancementTrigger::StartedRiding {
                    vehicle_type: Some(format!("minecraft:{}", self.entity_type.resource_name)),
                    passenger_type: other.map(|other| {
                        format!("minecraft:{}", other.get_entity().entity_type.resource_name)
                    }),
                },
            );
        }
    }

    /// Remembers where a rider with `keep_position_while_riding` is relative to this vehicle.
    fn capture_riding_offset(&self, passenger: &dyn EntityBase) {
        let passenger_entity = passenger.get_entity();
        if passenger.get_player().is_some()
            || !passenger_entity
                .keep_position_while_riding
                .load(Ordering::Relaxed)
        {
            return;
        }
        let mut riding_offset = passenger_entity
            .riding_offset
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if riding_offset.is_none() {
            *riding_offset = Some((passenger_entity.pos.load() - self.pos.load(), false));
        }
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "callers pass owned Arc for vehicle and passenger"
    )]
    pub fn add_passenger_silently(
        &self,
        vehicle: Arc<dyn EntityBase>,
        passenger: Arc<dyn EntityBase>,
    ) {
        *passenger
            .get_entity()
            .vehicle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::downgrade(&vehicle));
        self.passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(passenger);
    }

    fn write_passengers(&self, nbt: &mut NbtCompound) {
        let passengers = self
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let passengers: Vec<NbtTag> = passengers
            .iter()
            .filter(|passenger| {
                passenger.get_player().is_none()
                    && !passenger.get_entity().is_removed()
                    && passenger.get_entity().saves_to_disk.load(Ordering::Relaxed)
            })
            .map(|passenger| {
                let mut tag = NbtCompound::new();
                passenger.write_nbt(&mut tag);
                NbtTag::Compound(tag)
            })
            .collect();
        if !passengers.is_empty() {
            nbt.put_list("Passengers", passengers);
        }
    }

    pub(crate) fn remove_passenger_on_disconnect(&self, passenger_id: i32) {
        let mut passengers = self
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(index) = passengers
            .iter()
            .position(|passenger| passenger.get_entity().entity_id == passenger_id)
        {
            let passenger = passengers.remove(index);
            *passenger
                .get_entity()
                .vehicle
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }

        let passenger_ids: Vec<VarInt> = passengers
            .iter()
            .map(|passenger| VarInt(passenger.get_entity().entity_id))
            .collect();
        drop(passengers);

        let be_unlink = pumpkin_protocol::bedrock::client::CSetActorLink {
            link: pumpkin_protocol::bedrock::client::common::ActorLink {
                ridden_unique_id: VarLong(i64::from(self.entity_id)),
                rider_unique_id: VarLong(i64::from(passenger_id)),
                link_type: 0,
                immediate: true,
                rider_initiated: false,
                vehicle_angular_velocity: 0.0,
            },
        };

        self.world.load().broadcast_to_chunk_editioned(
            self.chunk_pos.load(),
            &CSetPassengers::new(VarInt(self.entity_id), &passenger_ids),
            &be_unlink,
        );
    }

    /// Vanilla `stopRiding`, also for a link the vehicle no longer knows about.
    pub fn stop_riding(&self) {
        let Some(vehicle) = self.get_vehicle() else {
            return;
        };
        let vehicle = vehicle.get_entity();
        if vehicle.has_passenger(self.entity_id) {
            vehicle.remove_passenger(self.entity_id);
        } else {
            *self
                .vehicle
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
    }

    pub fn remove_passenger_sync(&self, passenger_id: i32) {
        self.remove_passenger_on_disconnect(passenger_id);
    }

    pub fn remove_passenger(&self, passenger_id: i32) {
        self.remove_passenger_internal(passenger_id, true);
    }

    pub fn remove_passenger_before_teleport(&self, passenger_id: i32) {
        self.remove_passenger_internal(passenger_id, false);
    }

    #[allow(clippy::too_many_lines)]
    fn remove_passenger_internal(&self, passenger_id: i32, reposition: bool) {
        let passenger_pos_before = self
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .find(|p| p.get_entity().entity_id == passenger_id)
            .map(|p| p.get_entity().pos.load());
        let mut dismount_event =
            crate::plugin::api::events::entity::entity_dismount::EntityDismountEvent::new(
                passenger_id,
                self.entity_id,
            );
        let mut vehicle_exit =
            crate::plugin::api::events::vehicle::vehicle_exit::VehicleExitEvent::new(
                self.entity_id,
                passenger_id,
            );
        if let Some(server) = self.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut dismount_event);
            server
                .plugin_manager
                .fire_blocking(&server, &mut vehicle_exit);
        }
        if dismount_event.cancelled || vehicle_exit.cancelled {
            // Paper: a cancelled dismount keeps the rider seated. Resend the passenger list so
            // a client that already let go (sneak) is put back on the seat instead of walking
            // around while the server still has it riding.
            let passengers = self
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let rider = passengers
                .iter()
                .find(|p| p.get_entity().entity_id == passenger_id)
                .cloned();
            let ids: Vec<VarInt> = passengers
                .iter()
                .map(|p| VarInt(p.get_entity().entity_id))
                .collect();
            drop(passengers);
            if let Some(player) = rider.as_ref().and_then(|rider| rider.get_player()) {
                player.try_send_client_packet(&CSetPassengers::new(VarInt(self.entity_id), &ids));
            }
            return;
        }
        // A handler that moved the rider (Paper seat plugins teleport it onto the seat block or
        // beside it) decides where it ends up: the vanilla dismount search must not override it.
        let moved_by_plugin = passenger_pos_before.is_some_and(|before| {
            self.passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .find(|p| p.get_entity().entity_id == passenger_id)
                .is_none_or(|p| p.get_entity().pos.load() != before)
        });
        let reposition = reposition && !moved_by_plugin;

        let (removed_passenger, passenger_ids) = {
            let mut passengers = self
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let removed_passenger = passengers
                .iter()
                .position(|p| p.get_entity().entity_id == passenger_id)
                .map(|idx| {
                    let passenger = passengers.remove(idx);
                    *passenger
                        .get_entity()
                        .vehicle
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    passenger
                });

            let passenger_ids: Vec<VarInt> = passengers
                .iter()
                .map(|p| VarInt(p.get_entity().entity_id))
                .collect();
            (removed_passenger, passenger_ids)
        };

        let chunk_pos = self.chunk_pos.load();

        if let Some(passenger) = removed_passenger {
            let vehicle_box = self.bounding_box.load();
            let passenger_entity = passenger.get_entity();
            let keeps_position = {
                let mut riding_offset = passenger_entity
                    .riding_offset
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let keeps = riding_offset.is_some() && passenger.get_player().is_none();
                if riding_offset.is_some_and(|(_, set_by_plugin)| !set_by_plugin) {
                    *riding_offset = None;
                }
                keeps
            };
            if keeps_position
                && let Some(display) =
                    crate::entity::decoration::display::display_of(passenger.as_ref())
            {
                display.set_riding_compensation(Vector3::new(0.0, 0.0, 0.0));
            }
            // A rider that keeps its position stays where it is instead of being placed beside
            // the vehicle.
            let reposition = reposition && !keeps_position;

            // Pre-allocate teleport ID and block movement packets BEFORE sending
            // CSetPassengers. This prevents a race condition where the client receives
            // the dismount packet, sends stale position packets from the old riding
            // position, and the server processes them before the teleport arrives.
            let teleport_id = if reposition && let Some(player) = passenger.get_player() {
                let id = player
                    .teleport_id_count
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    + 1;
                // Use fallback position as placeholder — updated below with real position
                let placeholder =
                    Vector3::new(self.pos.load().x, vehicle_box.max.y, self.pos.load().z);
                *player
                    .awaiting_teleport
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some((id.into(), placeholder));
                Some(id)
            } else {
                None
            };

            // Vanilla: ridingCooldown = 60 (prevents immediate re-mount)
            passenger_entity.riding_cooldown.store(60, Relaxed);
            let vehicle_base = self.world.load().get_entity_by_id(self.entity_id);
            if let Some(vehicle) = &vehicle_base {
                vehicle.on_passenger_removed(passenger.as_ref());
            }
            // Vanilla `removeVehicle`: heard unless the vehicle is being destroyed
            if !self.is_removed() {
                self.world.load().emit_game_event_with_context(
                    pumpkin_data::game_event::GameEvent::EntityDismount.name(),
                    self.pos.load(),
                    &crate::world::game_event::GameEventContext {
                        source_entity: Some(passenger.as_ref()),
                    },
                );
            }

            passenger_entity
                .bedrock_flags
                .fetch_and(!(1i64 << entity_data_flag::RIDING), Ordering::Relaxed);
            let mut rider_meta = SyncedActorDataList::new();
            rider_meta.set(
                entity_data_key::FLAGS,
                MetadataValue::Int64(passenger_entity.bedrock_flags.load(Ordering::Relaxed)),
            );
            passenger_entity.send_bedrock_actor_data(&rider_meta);

            // Send CSetPassengers directly to the dismounting player before broadcasting it.
            let world = self.world.load();
            let passengers_packet = CSetPassengers::new(VarInt(self.entity_id), &passenger_ids);
            let be_unlink = pumpkin_protocol::bedrock::client::CSetActorLink {
                link: pumpkin_protocol::bedrock::client::common::ActorLink {
                    ridden_unique_id: VarLong(i64::from(self.entity_id)),
                    rider_unique_id: VarLong(i64::from(passenger_id)),
                    link_type: 0,
                    immediate: true,
                    rider_initiated: false,
                    vehicle_angular_velocity: 0.0,
                },
            };
            if let Some(player) = passenger.get_player() {
                player.try_enqueue_packet_editioned(&passengers_packet, &be_unlink);
                world.broadcast_to_chunk_except_editioned(
                    chunk_pos,
                    &[player.get_entity().entity_uuid],
                    &passengers_packet,
                    &be_unlink,
                );
            } else {
                world.broadcast_to_chunk_editioned(chunk_pos, &passengers_packet, &be_unlink);
            }

            if moved_by_plugin && let Some(player) = passenger.get_player() {
                // The handler's teleport went out while the client was still seated, so the
                // client would stay on the seat once the passenger list clears it: send the
                // position again after it.
                let entity = player.get_entity();
                player.request_teleport(entity.pos.load(), entity.yaw.load(), entity.pitch.load());
            }
            if !reposition {
                return;
            }

            // Calculate dismount directions and offsets (vanilla DismountHelper)
            let vehicle_yaw = self.yaw.load();
            // Wrap yaw to 0..360 range
            let wrapped_yaw = (vehicle_yaw % 360.0 + 360.0) % 360.0;
            let forward_dir = if !(45.0..315.0).contains(&wrapped_yaw) {
                BlockDirection::South
            } else if (45.0..135.0).contains(&wrapped_yaw) {
                BlockDirection::West
            } else if (135.0..225.0).contains(&wrapped_yaw) {
                BlockDirection::North
            } else {
                BlockDirection::East
            };

            let get_step = |dir: BlockDirection| -> (i32, i32) {
                match dir {
                    BlockDirection::North => (0, -1),
                    BlockDirection::South => (0, 1),
                    BlockDirection::East => (1, 0),
                    BlockDirection::West => (-1, 0),
                    _ => (0, 0),
                }
            };

            let get_clockwise = |dir: BlockDirection| -> BlockDirection {
                match dir {
                    BlockDirection::North => BlockDirection::East,
                    BlockDirection::East => BlockDirection::South,
                    BlockDirection::South => BlockDirection::West,
                    BlockDirection::West => BlockDirection::North,
                    other => other,
                }
            };

            let get_opposite = |dir: BlockDirection| -> BlockDirection {
                match dir {
                    BlockDirection::North => BlockDirection::South,
                    BlockDirection::South => BlockDirection::North,
                    BlockDirection::East => BlockDirection::West,
                    BlockDirection::West => BlockDirection::East,
                    other => other,
                }
            };

            let right_dir = get_clockwise(forward_dir);
            let left_dir = get_opposite(right_dir);
            let back_dir = get_opposite(forward_dir);

            let (fx, fz) = get_step(forward_dir);
            let (rx, rz) = get_step(right_dir);
            let (lx, lz) = get_step(left_dir);
            let (bx, bz) = get_step(back_dir);

            let offsets = [
                (rx, rz),
                (lx, lz),
                (bx + rx, bz + rz),
                (bx + lx, bz + lz),
                (fx + rx, fz + rz),
                (fx + lx, fz + lz),
                (bx, bz),
                (fx, fz),
            ];

            let target_block_y = vehicle_box.max.y.floor() as i32;
            let below_pos = BlockPos(Vector3::new(
                self.pos.load().x.floor() as i32,
                target_block_y - 1,
                self.pos.load().z.floor() as i32,
            ));

            let below_state_id = world.get_block_state_id(&below_pos);
            // Vanilla: isWater checks specifically for water fluid, not any fluid
            let is_water =
                Fluid::from_state_id(below_state_id).is_some_and(|f| f.matches_type(&Fluid::WATER));

            let fallback_pos =
                Vector3::new(self.pos.load().x, vehicle_box.max.y, self.pos.load().z);

            let custom_dismount = vehicle_base
                .as_ref()
                .and_then(|vehicle| vehicle.custom_dismount_location(passenger.as_ref()));
            let dismount_pos = match custom_dismount {
                Some(custom) => custom,
                None if is_water => fallback_pos,
                None => {
                    // Vanilla checks Standing, Crouching, Swimming poses and their respective height checks
                    let poses_and_heights = [
                        (EntityPose::Standing, vec![0, 1, -1]),
                        (EntityPose::Crouching, vec![0, 1, -1]),
                        (EntityPose::Swimming, vec![0, 1]),
                    ];

                    let vehicle_block_pos = self.block_pos.load();
                    let mut found = None;

                    'search: for (pose, y_offsets) in poses_and_heights {
                        let dims = passenger_entity.get_dimensions(pose);

                        for y_offset in y_offsets {
                            for &(ox, oz) in &offsets {
                                let target_block_x = vehicle_block_pos.0.x + ox;
                                let target_block_y = vehicle_block_pos.0.y + y_offset;
                                let target_block_z = vehicle_block_pos.0.z + oz;

                                let target_pos = BlockPos(Vector3::new(
                                    target_block_x,
                                    target_block_y,
                                    target_block_z,
                                ));
                                let height = world.get_dismount_height(&target_pos);

                                if height.is_finite() && height < 1.0 {
                                    let location = Vector3::new(
                                        f64::from(target_block_x) + 0.5,
                                        f64::from(target_block_y) + height,
                                        f64::from(target_block_z) + 0.5,
                                    );

                                    let bbox = BoundingBox::new_from_pos(
                                        location.x, location.y, location.z, &dims,
                                    );
                                    if world.is_space_empty(bbox) {
                                        found = Some((location, pose));
                                        break 'search;
                                    }
                                }
                            }
                        }
                    }

                    if let Some((pos, pose)) = found {
                        if pose != EntityPose::Standing {
                            passenger_entity.set_pose(pose);
                        }
                        pos
                    } else {
                        // Try dismounting directly on top of the vehicle as fallback
                        let mut found_fallback = None;
                        let vehicle_top = vehicle_box.max.y;

                        let poses = [
                            EntityPose::Standing,
                            EntityPose::Crouching,
                            EntityPose::Swimming,
                        ];

                        for pose in poses {
                            let dims = passenger_entity.get_dimensions(pose);
                            let bbox = BoundingBox::new_from_pos(
                                self.pos.load().x,
                                vehicle_top,
                                self.pos.load().z,
                                &dims,
                            );
                            if world.is_space_empty(bbox) {
                                found_fallback = Some((
                                    Vector3::new(self.pos.load().x, vehicle_top, self.pos.load().z),
                                    pose,
                                ));
                                break;
                            }
                        }

                        if let Some((pos, pose)) = found_fallback {
                            if pose != EntityPose::Standing {
                                passenger_entity.set_pose(pose);
                            }
                            pos
                        } else {
                            fallback_pos
                        }
                    }
                }
            };

            // Clean up any remaining reference to the dismounted passenger.
            passenger_entity.set_pos(dismount_pos);

            // Phase 2: Teleport to safety (unblocks movement)
            if let Some(player) = passenger.get_player() {
                if let Some(id) = teleport_id {
                    player.get_entity().set_pos(dismount_pos);
                    // Update awaiting_teleport with the real dismount position
                    *player
                        .awaiting_teleport
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some((id.into(), dismount_pos));
                    // Use send_client_packet so the teleport goes through
                    // the same packet queue as CSetPassengers, preserving send order.
                    // Vanilla uses DELTA | ROT flags: position absolute, delta/rotation relative.
                    // With rotation relative and yaw/pitch=0, the client preserves its current look.
                    player.try_send_client_packet(&CPlayerPosition::new(
                        id.into(),
                        dismount_pos,
                        Vector3::new(0.0, 0.0, 0.0),
                        0.0,
                        0.0,
                        vec![
                            PositionFlag::DeltaX,
                            PositionFlag::DeltaY,
                            PositionFlag::DeltaZ,
                            PositionFlag::YRot,
                            PositionFlag::XRot,
                        ],
                    ));
                    if let Some(client) = player.client.bedrock() {
                        player.send_bedrock_teleport(client);
                    }
                }

                // Vanilla: setSneaking(false) after dismount via sneak input
                if passenger_entity.sneaking.load(Relaxed) {
                    passenger_entity.set_sneaking(false);
                }
            } else {
                passenger_entity.set_pos(dismount_pos);
            }
        } else {
            // No passenger was removed, still need to broadcast the passenger list
            let world = self.world.load();
            world.broadcast_to_chunk(
                chunk_pos,
                &CSetPassengers::new(VarInt(self.entity_id), &passenger_ids),
            );
        }
    }

    pub fn check_out_of_world(&self, dyn_self: &dyn EntityBase) {
        if self.pos.load().y < f64::from(self.world.load().dimension.min_y) - 64.0 {
            dyn_self.tick_in_void(dyn_self);
        }
    }

    pub fn reset_state(&self) {
        self.pose.store(EntityPose::Standing);
        self.refresh_dimensions();
        // Through the flag too, or both editions keep showing the glide after respawn
        if self.is_fall_flying() {
            self.set_fall_flying(false);
        }
        self.extinguish();
        self.set_on_fire(false);
    }

    /// Vanilla `Entity.makeStuckInBlock` (with the player and spider overrides); `caller` is
    /// the entity itself.
    pub fn slow_movement(
        &self,
        caller: &dyn EntityBase,
        state: &BlockState,
        multiplier: Vector3<f64>,
    ) {
        match self.entity_type.id {
            v if v == EntityType::PLAYER.id => {
                if let Some(player_entity) = caller.get_player() {
                    // Vanilla `Player.makeStuckInBlock` ends an impulse, flying or not.
                    player_entity
                        .living_entity
                        .try_reset_current_impulse_context();
                    if player_entity.is_flying() {
                        return;
                    }
                }
            }
            v if (v == EntityType::SPIDER.id || v == EntityType::CAVE_SPIDER.id)
                && Block::from_state_id(state.id).id == Block::COBWEB.id =>
            {
                return;
            }
            v if v == EntityType::WITHER.id => {
                return;
            }
            _ => {}
        }
        reset_fall_distance(caller);
        self.movement_multiplier.store(multiplier);
    }

    pub fn set_custom_data(&self, namespace: &str, key: &str, value: NbtTag) {
        let mut custom_data = self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let mut namespace_data = custom_data
            .child_tags
            .remove(namespace)
            .and_then(|tag| match tag {
                NbtTag::Compound(compound) => Some(compound),
                _ => None,
            })
            .unwrap_or_default();

        namespace_data.child_tags.insert(key.into(), value);
        custom_data
            .child_tags
            .insert(namespace.into(), NbtTag::Compound(namespace_data));
    }

    pub fn get_custom_data(&self, namespace: &str, key: &str) -> Option<NbtTag> {
        let custom_data = self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        custom_data
            .get(namespace)?
            .extract_compound()?
            .get(key)
            .cloned()
    }

    pub fn remove_custom_data(&self, namespace: &str, key: &str) {
        let mut custom_data = self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let Some(NbtTag::Compound(mut namespace_data)) = custom_data.child_tags.remove(namespace)
        else {
            return;
        };

        namespace_data.child_tags.remove(key);
        if !namespace_data.is_empty() {
            custom_data
                .child_tags
                .insert(namespace.into(), NbtTag::Compound(namespace_data));
        }
    }

    pub fn has_custom_data(&self, namespace: &str, key: &str) -> bool {
        self.get_custom_data(namespace, key).is_some()
    }
}

impl Entity {
    pub fn write_nbt(&self, nbt: &mut NbtCompound) {
        let position = self.pos.load();
        nbt.put_string(
            "id",
            format!("minecraft:{}", self.entity_type.resource_name),
        );
        nbt.put_uuid("UUID", self.entity_uuid);
        let (x, z) = self
            .get_vehicle()
            .map_or((position.x, position.z), |vehicle| {
                let vehicle_pos = vehicle.get_entity().pos.load();
                (vehicle_pos.x, vehicle_pos.z)
            });
        nbt.put(
            "Pos",
            NbtTag::List(vec![x.into(), position.y.into(), z.into()]),
        );
        let velocity = self.velocity.load();
        nbt.put(
            "Motion",
            NbtTag::List(vec![
                velocity.x.into(),
                velocity.y.into(),
                velocity.z.into(),
            ]),
        );
        nbt.put(
            "Rotation",
            NbtTag::List(vec![self.yaw.load().into(), self.pitch.load().into()]),
        );
        if self.entity_type != &EntityType::PLAYER {
            nbt.put_short("Air", self.air_supply.load(Relaxed) as i16);
        }
        nbt.put_short("Fire", self.fire_ticks.load(Relaxed) as i16);
        nbt.put_bool("OnGround", self.on_ground.load(Relaxed));
        nbt.put_bool("Invulnerable", self.invulnerable.load(Relaxed));
        let invulnerable_time = self.invulnerable_time.load(Relaxed);
        if invulnerable_time > 0 {
            nbt.put_int("invulnerable_time", invulnerable_time);
        }
        nbt.put_int("PortalCooldown", self.portal_cooldown.load(Relaxed) as i32);
        if let Some(custom_name) = &**self.custom_name.load() {
            let mut tag = custom_name
                .to_nbt_tag_for_version(&pumpkin_util::version::JavaMinecraftVersion::V_26_3);
            // A literal string starting with '{' would read back as legacy JSON, so keep it a compound.
            if let NbtTag::String(text) = &tag
                && text.starts_with('{')
            {
                let mut literal = NbtCompound::new();
                literal.put_string("text", text.to_string());
                tag = NbtTag::Compound(literal);
            }
            nbt.put("CustomName", tag);
        }
        if self.custom_name_visible.load(Relaxed) {
            nbt.put_bool("CustomNameVisible", true);
        }
        if self.is_silent() {
            nbt.put_bool("Silent", true);
        }
        if self.has_no_gravity() {
            nbt.put_bool("NoGravity", true);
        }
        if self.has_glowing_tag.load(Relaxed) {
            nbt.put_bool("Glowing", true);
        }
        let frozen_ticks = self.frozen_ticks.load(Relaxed);
        if frozen_ticks > 0 {
            nbt.put_int("TicksFrozen", frozen_ticks);
        }
        if self.has_visual_fire.load(Relaxed) {
            nbt.put_bool("HasVisualFire", true);
        }

        let tags = self
            .scoreboard_tags
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !tags.is_empty() {
            nbt.put(
                "Tags",
                NbtTag::List(
                    tags.iter()
                        .map(|tag| NbtTag::String(tag.as_str().into()))
                        .collect(),
                ),
            );
        }

        let custom_data = self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !custom_data.is_empty() {
            nbt.put_compound("data", custom_data.clone());
        }

        self.write_paper_data(nbt);
    }

    fn read_placement_nbt(&self, nbt: &NbtCompound) {
        if let Some(position) = nbt.get_list("Pos")
            && position.len() >= 3
        {
            let x = position[0].extract_double().unwrap_or(0.0);
            let y = position[1].extract_double().unwrap_or(0.0);
            let z = position[2].extract_double().unwrap_or(0.0);
            let pos = Vector3::new(
                x.clamp(-MAX_HORIZONTAL_POSITION, MAX_HORIZONTAL_POSITION),
                y.clamp(-MAX_VERTICAL_POSITION, MAX_VERTICAL_POSITION),
                z.clamp(-MAX_HORIZONTAL_POSITION, MAX_HORIZONTAL_POSITION),
            );
            if pos.x.is_finite() && pos.y.is_finite() && pos.z.is_finite() {
                self.set_pos(pos);
                self.last_sent_pos.store(pos);
            }
        }
        if let Some(velocity) = nbt.get_list("Motion")
            && velocity.len() >= 3
        {
            let [x, y, z] = [0, 1, 2].map(|axis| {
                let motion = velocity[axis].extract_double().unwrap_or(0.0);
                if motion.abs() > MAX_LOADED_MOTION {
                    0.0
                } else {
                    motion
                }
            });
            self.velocity.store(Vector3::new(x, y, z));
        }
        if let Some(rotation) = nbt.get_list("Rotation")
            && rotation.len() >= 2
        {
            let yaw = rotation[0].extract_float().unwrap_or(0.0);
            let pitch = rotation[1].extract_float().unwrap_or(0.0);
            if yaw.is_finite() && pitch.is_finite() {
                self.set_rotation(yaw, pitch);
                let yaw_byte = pumpkin_util::math::pack_degrees(yaw);
                let pitch_byte = pumpkin_util::math::pack_degrees(pitch);
                self.last_sent_yaw.store(yaw_byte, Relaxed);
                self.last_sent_pitch.store(pitch_byte, Relaxed);
                self.head_yaw.store(yaw);
                self.last_sent_head_yaw.store(yaw_byte, Relaxed);
            }
        }
    }

    pub fn read_nbt_non_mut(&self, nbt: &NbtCompound) {
        self.read_nbt_with_max_air_supply(nbt, breath::MAX_AIR);
    }

    fn read_nbt_with_max_air_supply(&self, nbt: &NbtCompound, max_air_supply: i32) {
        self.read_placement_nbt(nbt);
        self.fire_ticks
            .store(i32::from(nbt.get_short("Fire").unwrap_or(0)), Relaxed);
        self.on_ground
            .store(nbt.get_bool("OnGround").unwrap_or(false), Relaxed);
        if self.entity_type != &EntityType::PLAYER {
            let air = nbt.get_short("Air").map_or(max_air_supply, i32::from);
            self.air_supply.store(air, Relaxed);
            self.set_synced_data(tracked_data::entity::DATA_AIR_SUPPLY_ID, VarInt(air));
        }
        self.invulnerable
            .store(nbt.get_bool("Invulnerable").unwrap_or(false), Relaxed);
        self.invulnerable_time
            .store(nbt.get_int("invulnerable_time").unwrap_or(0), Relaxed);
        self.portal_cooldown
            .store(nbt.get_int("PortalCooldown").unwrap_or(0) as u32, Relaxed);
        if let Some(name) = nbt.get("CustomName") {
            // Vanilla stores a text component tag; a string is literal text. Older
            // Pumpkin saves hold a JSON string (same data version, so it can't be told
            // apart by version); the writer never emits a literal starting with '{'.
            let component = match name {
                NbtTag::String(json) if json.starts_with('{') => {
                    pumpkin_util::serde_json::from_str(json)
                        .unwrap_or_else(|_| TextComponent::from_nbt(name))
                }
                _ => TextComponent::from_nbt(name),
            };
            // set_custom_name also updates the synced tracked data
            self.set_custom_name(component);
        } else {
            self.clear_custom_name();
        }
        let custom_name_visible = nbt.get_bool("CustomNameVisible").unwrap_or(false);
        if self.custom_name_visible.load(Relaxed) != custom_name_visible {
            self.set_custom_name_visible(custom_name_visible);
        }
        self.set_silent(nbt.get_bool("Silent").unwrap_or(false));
        self.set_has_no_gravity(nbt.get_bool("NoGravity").unwrap_or(false));
        self.set_glowing(nbt.get_bool("Glowing").unwrap_or(false));
        self.frozen_ticks
            .store(nbt.get_int("TicksFrozen").unwrap_or(0), Relaxed);
        self.has_visual_fire
            .store(nbt.get_bool("HasVisualFire").unwrap_or(false), Relaxed);

        let custom_data = nbt
            .get_compound("data")
            .or_else(|| nbt.get_compound("PumpkinCustomData"))
            .or_else(|| nbt.get_compound("BukkitValues"));
        *self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            custom_data.cloned().unwrap_or_default();

        {
            let mut tags = self
                .scoreboard_tags
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            tags.clear();
            if let Some(tag_list) = nbt.get_list("Tags") {
                tags.extend(
                    tag_list
                        .iter()
                        .filter_map(|tag| tag.extract_string().map(str::to_owned))
                        .take(MAX_SCOREBOARD_TAGS),
                );
            }
        }

        if let Some(team_name) = nbt.get_string("Team") {
            self.join_team(team_name);
        }

        if let Some(origin) = nbt.get_list("Paper.Origin")
            && let [NbtTag::Double(x), NbtTag::Double(y), NbtTag::Double(z)] = origin
        {
            let world_uuid = nbt
                .get_uuid("Paper.OriginWorld")
                .unwrap_or_else(|| self.world.load().uuid);
            self.origin
                .store(Some((Vector3::new(*x, *y, *z), world_uuid)));
        }

        self.read_spawn_reason(nbt);
        if nbt.get_bool("Paper.FreezeLock").unwrap_or(false) {
            self.freeze_locked.store(true, Ordering::Relaxed);
        }
    }

    /// Paper `Entity.saveWithoutId` extras: origin and spawn reason, readable by Paper too.
    fn write_paper_data(&self, nbt: &mut NbtCompound) {
        if let Some((origin, world_uuid)) = self.origin.load() {
            nbt.put(
                "Paper.Origin",
                NbtTag::List(vec![
                    NbtTag::Double(origin.x),
                    NbtTag::Double(origin.y),
                    NbtTag::Double(origin.z),
                ]),
            );
            nbt.put_uuid("Paper.OriginWorld", world_uuid);
        }
        // Paper saves `Paper.SpawnReason` as a Bukkit `SpawnReason` name; the exact vanilla
        // reason goes next to it because the Bukkit names do not map back one to one.
        if let Some(reason) = self.spawn_reason.load() {
            nbt.put_string("Paper.SpawnReason", reason.bukkit_name().to_string());
            nbt.put_string("Pumpkin.SpawnReason", reason.name().to_string());
        }
        if self.freeze_locked.load(Ordering::Relaxed) {
            nbt.put_bool("Paper.FreezeLock", true);
        }
    }

    /// The exact vanilla reason first, then Paper's Bukkit name.
    fn read_spawn_reason(&self, nbt: &NbtCompound) {
        use crate::entity::mob::spawn::EntitySpawnReason;
        let spawn_reason = nbt
            .get_string("Pumpkin.SpawnReason")
            .and_then(EntitySpawnReason::from_name)
            .or_else(|| {
                nbt.get_string("Paper.SpawnReason")
                    .and_then(EntitySpawnReason::from_bukkit_name)
            });
        if spawn_reason.is_some() {
            self.spawn_reason.store(spawn_reason);
        }
    }

    pub(crate) fn join_team(&self, team_name: &str) {
        if self.entity_type == &EntityType::PLAYER {
            return;
        }
        let world = self.world.load();
        let scoreboard_name = self.entity_uuid.to_string();
        let mut scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if scoreboard.get_team(team_name).is_none() {
            tracing::warn!(
                "Unable to add entity to team \"{team_name}\" (that team probably doesn't exist)"
            );
            return;
        }
        scoreboard.add_player_to_team(&*world, team_name, scoreboard_name);
    }
}

/// Vanilla `Entity.push(Entity)` with `LivingEntity`'s sleeping check: the default
/// `EntityBase::push`, also called by overrides that only gate it (boats).
pub(crate) fn entity_push<T: EntityBase + ?Sized>(this: &T, entity: &dyn EntityBase) {
    // Vanilla `LivingEntity.push`: sleeping entities neither push nor get pushed here.
    if this.get_living_entity().is_some() && this.get_entity().pose.load() == EntityPose::Sleeping {
        return;
    }

    let self_entity = this.get_entity();
    let other_entity = entity.get_entity();

    if self_entity.no_physics.load(Ordering::Relaxed)
        || other_entity.no_physics.load(Ordering::Relaxed)
    {
        return;
    }

    if this.is_passenger_of_same_vehicle(entity) {
        return;
    }

    let mut dx = other_entity.pos.load().x - self_entity.pos.load().x;
    let mut dz = other_entity.pos.load().z - self_entity.pos.load().z;
    let mut d = dx.abs().max(dz.abs());
    if d >= 0.01 {
        d = d.sqrt();
        dx /= d;
        dz /= d;
        let mut d2 = 1.0 / d;
        if d2 > 1.0 {
            d2 = 1.0;
        }
        dx *= d2;
        dz *= d2;
        dx *= PUSH_STRENGTH;
        dz *= PUSH_STRENGTH;

        if !self_entity.has_passengers() && this.is_pushable() {
            self_entity.push_by(Vector3::new(-dx, 0.0, -dz));
        }

        // A Java client runs only the other side's `pushEntities` on its player, so
        // the pusher's own half stays off the Bedrock impulse
        if !other_entity.has_passengers() && entity.is_pushable() {
            other_entity.push_back_by(Vector3::new(dx, 0.0, dz));
        }
    }
}

/// Vanilla `EntitySelector.pushableBy(pusher)` tested on `other`, with the pusher's team
/// looked up once by the caller.
pub(crate) fn is_pushable_by(
    pusher_team: Option<&crate::world::scoreboard::Team>,
    other: &dyn EntityBase,
) -> bool {
    use crate::world::scoreboard::CollisionRule;

    if other.is_spectator() || !other.is_pushable() {
        return false;
    }
    let other_team = other.get_team();
    let own_rule = pusher_team.map_or(CollisionRule::Always, |team| team.collision_rule);
    let their_rule = other_team
        .as_ref()
        .map_or(CollisionRule::Always, |team| team.collision_rule);
    if own_rule == CollisionRule::Never || their_rule == CollisionRule::Never {
        return false;
    }
    let allied = pusher_team
        .zip(other_team.as_ref())
        .is_some_and(|(own, their)| own.name == their.name);
    if (own_rule == CollisionRule::PushOwnTeam || their_rule == CollisionRule::PushOwnTeam)
        && allied
    {
        return false;
    }
    !((own_rule == CollisionRule::PushOtherTeams || their_rule == CollisionRule::PushOtherTeams)
        && !allied)
}

/// Vanilla `Entity.startRiding(vehicle)` without force: `canRide` on the passenger and the
/// vehicle's `canAddPassenger` (given by the caller) decide. Returns whether it now rides.
pub(crate) fn start_riding(
    passenger: &Arc<dyn EntityBase>,
    vehicle: &Arc<dyn EntityBase>,
    can_add_passenger: bool,
) -> bool {
    let rider = passenger.get_entity();
    let mount = vehicle.get_entity();
    if rider
        .get_vehicle()
        .is_some_and(|current| current.get_entity().entity_id == mount.entity_id)
    {
        return false;
    }
    // No riding loops: the passenger may not be anywhere below the vehicle.
    let mut below = Some(Arc::clone(vehicle));
    while let Some(current) = below {
        if current.get_entity().entity_id == rider.entity_id {
            return false;
        }
        below = current.get_entity().get_vehicle();
    }
    // `canRide`: not sneaking and no boarding cooldown; withers, dragons and wardens never ride.
    let rider_type = rider.entity_type;
    if rider.is_sneaking()
        || rider.riding_cooldown.load(Ordering::Relaxed) > 0
        || rider_type == &EntityType::WITHER
        || rider_type == &EntityType::ENDER_DRAGON
        || rider_type == &EntityType::WARDEN
        || !can_add_passenger
    {
        return false;
    }
    if let Some(old_vehicle) = rider.get_vehicle() {
        old_vehicle.get_entity().remove_passenger(rider.entity_id);
    }
    rider.set_pose(EntityPose::Standing);
    mount.add_passenger(Arc::clone(vehicle), Arc::clone(passenger));
    mount.has_passenger(rider.entity_id)
}

impl Entity {
    pub(crate) fn base_tick(&self, caller: &dyn EntityBase) {
        // Recomputed during movement/block-collision handling in the same tick.
        let was_in_powder_snow = self.is_in_powder_snow.load(Ordering::Relaxed);
        self.was_in_powder_snow
            .store(was_in_powder_snow, Ordering::Relaxed);
        self.is_in_powder_snow.store(false, Ordering::Relaxed);

        self.tick_portal(caller);
        self.update_fluid_state(caller);
        self.check_out_of_world(caller);
        let fire_ticks = self.fire_ticks.load(Ordering::Relaxed);

        // Check for fire immunity (or if the specific entity is)
        let is_immune = self.is_fire_immune();
        if fire_ticks > 0 {
            if is_immune {
                // 26.4 `Entity.baseTick`: fire-immune entities stop burning at once.
                self.extinguish();
            } else {
                // lava deals its own damage.
                if fire_ticks % 20 == 0 && !self.touching_lava.load(Ordering::SeqCst) {
                    caller.damage(caller, 1.0, DamageType::ON_FIRE);
                }

                self.fire_ticks.store(fire_ticks - 1, Ordering::Relaxed);
            }
        }

        // Check if visual fire should be sent
        let should_render_fire = self.fire_ticks.load(Ordering::Relaxed) > 0 && !is_immune;
        self.set_on_fire(should_render_fire);

        let riding_cooldown = self.riding_cooldown.load(Ordering::Relaxed);
        if riding_cooldown > 0 {
            self.riding_cooldown
                .store(riding_cooldown - 1, Ordering::Relaxed);
        }
        self.first_tick.store(false, Ordering::Relaxed);
    }
}

impl EntityBase for Entity {
    fn tick(&self, caller: &dyn EntityBase, _server: &Server) {
        self.update_last_pos();
        self.base_tick(caller);
    }

    fn get_entity(&self) -> &Entity {
        self
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl<T: EntityBase + ?Sized> NBTStorage for T {
    fn write_nbt(&self, nbt: &mut NbtCompound) {
        EntityBase::write_nbt(self, nbt);
    }

    fn read_nbt_non_mut(&self, nbt: &NbtCompound) {
        EntityBase::read_nbt_non_mut(self, nbt);
    }
}

pub trait NBTStorage: Send + Sync {
    fn write_nbt(&self, _nbt: &mut NbtCompound) {}

    fn read_nbt(&mut self, nbt: &mut NbtCompound) {
        self.read_nbt_non_mut(nbt);
    }

    fn read_nbt_non_mut(&self, _nbt: &NbtCompound) {}
}

pub trait NBTStorageInit: Send + Sync + Sized {
    fn create_from_nbt(_nbt: &mut NbtCompound) -> Option<Self> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Represents various entity flags that are sent in entity metadata.
///
/// These flags are used by the client to modify the rendering of entities based on their current state.
///
/// **Purpose:**
///
/// This enum provides a more type-safe and readable way to represent entity flags compared to using raw integer values.
pub enum Flag {
    /// Indicates if the entity is on fire.
    OnFire = 0,
    /// Indicates if the entity is sneaking.
    Sneaking = 1,
    /// Indicates if the entity is sprinting.
    Sprinting = 3,
    /// Indicates if the entity is swimming.
    Swimming = 4,
    /// Indicates if the entity is invisible.
    Invisible = 5,
    /// Indicates if the entity is glowing.
    Glowing = 6,
    /// Indicates if the entity is flying due to a fall.
    FallFlying = 7,
}

impl Flag {
    #[must_use]
    pub const fn to_bedrock(&self) -> Option<u32> {
        match self {
            Self::OnFire => Some(entity_data_flag::ON_FIRE),
            Self::Sneaking => Some(entity_data_flag::SNEAKING),
            Self::Sprinting => Some(entity_data_flag::SPRINTING),
            Self::Swimming => Some(entity_data_flag::SWIMMING),
            Self::Invisible => Some(entity_data_flag::INVISIBLE),
            Self::FallFlying => Some(entity_data_flag::GLIDING),
            Self::Glowing => None,
        }
    }
}

/// [`crate::world::scoreboard::Scoreboard::format_name_for_team`] for `scoreboard_name`; the
/// plain name if the scoreboard is busy (a name asked for while it is being changed).
pub(crate) fn team_formatted_name(
    world: &World,
    scoreboard_name: &str,
    name: TextComponent,
) -> TextComponent {
    match world.scoreboard.try_lock() {
        Ok(scoreboard) => scoreboard.format_name_for_team(scoreboard_name, name),
        Err(_) => name,
    }
}

fn interact_with_shears(
    target: &(impl EntityBase + ?Sized),
    player: &Arc<Player>,
    stack: &mut ItemStack,
    hand: pumpkin_util::Hand,
) -> Option<bool> {
    if stack.item != &pumpkin_data::item::Item::SHEARS {
        return None;
    }
    if let Some(sheared) = target
        .get_entity()
        .shear_off_all_leash_connections(target, Some(player))
    {
        if sheared {
            let _ = player.damage_held_stack(stack, 1, hand);
        }
        return Some(sheared);
    }
    let mob = target.get_mob()?;
    if mob.can_shear_equipment(player) && !player.get_entity().is_sneaking() {
        mob.attempt_to_shear_equipment(player, stack, hand)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn concurrent_leash_shearing_drops_one_lead_per_connection()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::{ai::test_support::world, passive::snow_golem::SnowGolemEntity};
        use std::sync::{Barrier, atomic::AtomicUsize};

        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let golem = SnowGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::SNOW_GOLEM,
        ));
        let holder: Arc<dyn EntityBase> = SnowGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::new(4.5, 64.0, 0.5),
            &EntityType::SNOW_GOLEM,
        ));
        let removals = AtomicUsize::new(0);
        for _ in 0..16 {
            golem.get_entity().attach_leash(&holder);
            let barrier = Barrier::new(8);
            std::thread::scope(|scope| {
                for _ in 0..8 {
                    scope.spawn(|| {
                        barrier.wait();
                        if golem.get_entity().drop_leash_from_shearing(None, None) {
                            removals.fetch_add(1, Ordering::Relaxed);
                        }
                    });
                }
            });
        }
        assert_eq!(removals.load(Ordering::Relaxed), 16);
        let leads: usize = world
            .entities
            .load()
            .iter()
            .filter_map(|entity| entity.cast_any().downcast_ref::<item::ItemEntity>())
            .map(|item| {
                let stack = item
                    .get_item_stack()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if stack.item == &pumpkin_data::item::Item::LEAD {
                    usize::from(stack.item_count)
                } else {
                    0
                }
            })
            .sum();
        assert_eq!(leads, 16);
        world.level.shutdown().await;
        Ok(())
    }

    #[test]
    fn equipment_break_status_maps_all_slots() {
        // Status bytes from vanilla EntityEvent: mainhand=47, offhand=48,
        // head=49, chest=50, legs=51, feet=52, body=65, saddle=68.
        let cases: &[(&EquipmentSlot, u8)] = &[
            (&EquipmentSlot::MAIN_HAND, EntityStatus::MainhandBreak as u8),
            (&EquipmentSlot::OFF_HAND, EntityStatus::OffhandBreak as u8),
            (&EquipmentSlot::HEAD, EntityStatus::HeadBreak as u8),
            (&EquipmentSlot::CHEST, EntityStatus::ChestBreak as u8),
            (&EquipmentSlot::LEGS, EntityStatus::LegsBreak as u8),
            (&EquipmentSlot::FEET, EntityStatus::FeetBreak as u8),
            (&EquipmentSlot::BODY, EntityStatus::BodyBreak as u8),
            (&EquipmentSlot::SADDLE, EntityStatus::SaddleBreak as u8),
        ];
        for (i, (slot, expected)) in cases.iter().enumerate() {
            assert_eq!(
                equipment_break_status(slot) as u8,
                *expected,
                "status mismatch at index {i}"
            );
        }
    }

    #[test]
    fn entity_type_bedrock_identifier_mappings() {
        assert_eq!(
            entity_type_to_bedrock_identifier(&EntityType::EXPERIENCE_ORB),
            "minecraft:xp_orb"
        );
        assert_eq!(
            entity_type_to_bedrock_identifier(&EntityType::FISHING_BOBBER),
            "minecraft:fishing_hook"
        );
        assert_eq!(
            entity_type_to_bedrock_identifier(&EntityType::EVOKER_FANGS),
            "minecraft:evocation_fang"
        );
        assert_eq!(
            entity_type_to_bedrock_identifier(&EntityType::TRIDENT),
            "minecraft:thrown_trident"
        );
        assert_eq!(
            entity_type_to_bedrock_identifier(&EntityType::FIREWORK_ROCKET),
            "minecraft:fireworks_rocket"
        );
        assert_eq!(
            entity_type_to_bedrock_identifier(&EntityType::EYE_OF_ENDER),
            "minecraft:eye_of_ender_signal"
        );
        assert_eq!(
            entity_type_to_bedrock_identifier(&EntityType::ZOMBIE_VILLAGER),
            "minecraft:zombie_villager_v2"
        );
        assert_eq!(entity_type_to_bedrock_identifier(&EntityType::COW), "cow");
    }

    #[tokio::test]
    async fn drop_leash_drops_when_the_holder_is_gone() -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = crate::entity::ai::test_support::world(&folder);
        let pos = Vector3::new(0.0, 64.0, 0.0);
        let cow = Entity::new(world.clone(), pos, &EntityType::COW);
        let knot: Arc<dyn EntityBase> = Arc::new(LeashKnotEntity::new(Entity::new(
            world.clone(),
            pos,
            &EntityType::LEASH_KNOT,
        )));
        cow.attach_leash(&knot);
        drop(knot);
        assert!(cow.drop_leash());
        assert!(!cow.has_leash_data());
        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn save_keeps_expired_leash_holder_until_the_leashee_ticks()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::{
            ai::test_support::world, mob::ghast::GhastEntity, passive::cow::CowEntity,
        };
        use pumpkin_data::item::Item;

        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let pos = Vector3::new(0.5, 64.0, 0.5);
        let cow = CowEntity::new(Entity::new(world.clone(), pos, &EntityType::COW));
        let holder: Arc<dyn EntityBase> = GhastEntity::new(Entity::new(
            world.clone(),
            pos.add_raw(4.0, 0.0, 0.0),
            &EntityType::GHAST,
        ));
        let holder_uuid = holder.get_entity().entity_uuid;
        assert!(world.spawn_entity(holder.clone()));
        assert!(cow.get_entity().attach_leash(&holder));
        let save = |cow: &CowEntity| {
            let mut nbt = NbtCompound::new();
            EntityBase::write_nbt(cow, &mut nbt);
            nbt
        };
        let saved_holder = |nbt: &NbtCompound| nbt.get_compound("leash")?.get_uuid("UUID");
        let leads = || {
            world
                .entities
                .load()
                .iter()
                .filter_map(|entity| entity.cast_any().downcast_ref::<ItemEntity>())
                .map(|item| {
                    let stack = item
                        .get_item_stack()
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if stack.item == &Item::LEAD {
                        usize::from(stack.item_count)
                    } else {
                        0
                    }
                })
                .sum::<usize>()
        };
        assert_eq!(saved_holder(&save(&cow)), Some(holder_uuid));

        world.remove_entity(holder.as_ref());
        drop(holder);
        assert!(world.get_entity_by_uuid(holder_uuid).is_none());
        assert!(cow.get_entity().get_leash_holder().is_none());
        let saved = save(&cow);
        assert_eq!(saved_holder(&saved), Some(holder_uuid));
        assert_eq!(leads(), 0);

        cow.get_entity().tick_leash(cow.as_ref());
        assert!(!save(&cow).has("leash"));
        assert_eq!(leads(), 1);

        let reloaded = CowEntity::new(Entity::new(world.clone(), pos, &EntityType::COW));
        EntityBase::read_nbt_non_mut(reloaded.as_ref(), &saved);
        let reloaded_entity = reloaded.get_entity();
        reloaded_entity
            .tick_count
            .store(LEASH_RESTORE_TIMEOUT, Relaxed);
        reloaded_entity.tick_leash(reloaded.as_ref());
        assert_eq!(saved_holder(&save(&reloaded)), Some(holder_uuid));
        assert_eq!(leads(), 1);

        reloaded_entity.tick_count.fetch_add(1, Relaxed);
        reloaded_entity.tick_leash(reloaded.as_ref());
        assert!(!save(&reloaded).has("leash"));
        assert_eq!(leads(), 2);
        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn unleash_held_by_keeps_a_leash_moved_to_another_holder()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = crate::entity::ai::test_support::world(&folder);
        let pos = Vector3::new(0.0, 64.0, 0.0);
        let knot = |world: &Arc<crate::world::World>| -> Arc<dyn EntityBase> {
            Arc::new(LeashKnotEntity::new(Entity::new(
                world.clone(),
                pos,
                &EntityType::LEASH_KNOT,
            )))
        };
        let old_knot = knot(&world);
        let new_holder = knot(&world);
        let cow = Entity::new(world.clone(), pos, &EntityType::COW);
        cow.attach_leash(&old_knot);
        cow.attach_leash(&new_holder);
        assert!(!cow.unleash_held_by(Some(old_knot.get_entity().entity_id)));
        assert_eq!(
            cow.get_leash_holder()
                .map(|holder| holder.get_entity().entity_id),
            Some(new_holder.get_entity().entity_id)
        );
        world.level.shutdown().await;
        Ok(())
    }
}

#[cfg(test)]
mod dimension_tests {
    use pumpkin_data::entity::{EntityPose, EntityType};
    use pumpkin_util::math::vector3::Vector3;

    use super::{Entity, EntityBase};
    use crate::entity::ai::test_support::world;
    use crate::entity::decoration::armor_stand::ArmorStandEntity;
    use crate::entity::interaction::InteractionEntity;
    use crate::entity::mob::warden::WardenEntity;
    use crate::entity::passive::sniffer::{SnifferEntity, SnifferState};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[tokio::test]
    async fn display_keeps_its_position_while_riding() -> TestResult {
        use super::{default_passenger_attachment_point, position_rider};
        use crate::entity::decoration::display::{TextDisplayEntity, display_of};
        use std::sync::{Arc, atomic::Ordering};
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let vehicle: Arc<dyn EntityBase> = Arc::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::PIG,
        ));
        let text = TextDisplayEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 66.5, 0.0),
            &EntityType::TEXT_DISPLAY,
        ));
        let rider: Arc<dyn EntityBase> = text.clone();
        rider
            .get_entity()
            .keep_position_while_riding
            .store(true, Ordering::Relaxed);
        vehicle
            .get_entity()
            .add_passenger(vehicle.clone(), rider.clone());

        vehicle.get_entity().set_pos(Vector3::new(5.0, 64.0, 3.0));
        position_rider(vehicle.as_ref(), rider.as_ref());
        let pos = rider.get_entity().pos.load();
        assert!(close(pos.x, 5.0) && close(pos.y, 66.5) && close(pos.z, 3.0));
        // Clients draw the rider on the seat; the translation moves it back up.
        let display = display_of(rider.as_ref()).ok_or("not a display")?;
        let compensation = *display
            .riding_compensation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let seat = vehicle
            .passenger_attachment_point(rider.as_ref(), 0)
            .or_else(|| default_passenger_attachment_point(vehicle.as_ref(), 0))
            .ok_or("no seat")?;
        assert!((f64::from(compensation.y) - (2.5 - seat.y)).abs() < 1e-4);

        vehicle
            .get_entity()
            .remove_passenger(rider.get_entity().entity_id);
        let pos = rider.get_entity().pos.load();
        assert!(close(pos.x, 5.0) && close(pos.y, 66.5) && close(pos.z, 3.0));
        assert!(
            rider
                .get_entity()
                .riding_offset
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_none()
        );
        let compensation = *display
            .riding_compensation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(compensation.y.abs() < 1e-6);
        world.level.shutdown().await;
        Ok(())
    }

    #[test]
    fn display_local_offset_undoes_the_display_rotation() {
        // Rotating the local offset again by -yaw (what the client does) gives the world one.
        let local = super::world_to_display_local(Vector3::new(1.0, 2.0, 0.0), 90.0, 0.0);
        assert!((local.y - 2.0).abs() < 1e-5);
        let (sin, cos) = (-90.0f64).to_radians().sin_cos();
        let back_x = f64::from(local.x) * cos + f64::from(local.z) * sin;
        let back_z = -f64::from(local.x) * sin + f64::from(local.z) * cos;
        assert!((back_x - 1.0).abs() < 1e-5 && back_z.abs() < 1e-5);
    }

    #[tokio::test]
    async fn special_sizes_match_vanilla() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let at =
            |entity_type| Entity::new(world.clone(), Vector3::new(0.0, 64.0, 0.0), entity_type);

        // Interaction keeps its own size when moved
        let interaction = InteractionEntity::new(at(&EntityType::INTERACTION));
        interaction.set_width(2.0);
        interaction.set_height(3.0);
        interaction.entity.set_pos(Vector3::new(10.0, 70.0, 0.0));
        let aabb = interaction.entity.bounding_box.load();
        assert!(close(aabb.min.x, 9.0) && close(aabb.max.y, 73.0));

        // Small stand 0.25 x 0.9875, marker 0 x 0
        let stand = ArmorStandEntity::new(at(&EntityType::ARMOR_STAND));
        stand.set_small(true);
        let size = stand.get_entity().entity_dimension.load();
        assert!(close(f64::from(size.width), 0.25) && close(f64::from(size.height), 0.9875));
        stand.set_marker(true);
        let aabb = stand.get_entity().bounding_box.load();
        assert!(close(aabb.max.y, aabb.min.y) && close(aabb.max.x, aabb.min.x));

        // Warden 1 high while emerging, 2.9 again after
        let warden = WardenEntity::new(at(&EntityType::WARDEN));
        let entity = &warden.mob_entity.living_entity.entity;
        entity.set_pose(EntityPose::Emerging);
        assert!(close(f64::from(entity.entity_dimension.load().height), 1.0));
        entity.set_pose(EntityPose::Standing);
        assert!(close(f64::from(entity.entity_dimension.load().height), 2.9));

        // Sniffer 1.35 high while digging
        let sniffer = SnifferEntity::new(at(&EntityType::SNIFFER));
        sniffer.set_state(SnifferState::Digging);
        let entity = &sniffer.mob_entity.living_entity.entity;
        assert!(close(
            f64::from(entity.entity_dimension.load().height),
            1.35
        ));
        sniffer.set_state(SnifferState::Idling);
        assert!(close(
            f64::from(entity.entity_dimension.load().height),
            1.75
        ));

        // Wind charge box starts 0.15 below its position
        let charge = at(&EntityType::WIND_CHARGE);
        assert!(close(charge.bounding_box.load().min.y, 63.85));

        world.level.shutdown().await;
        Ok(())
    }
}

#[cfg(test)]
mod velocity_sync_tests {
    use pumpkin_data::entity::EntityType;
    use pumpkin_util::math::vector3::Vector3;

    use super::Entity;
    use crate::entity::ai::test_support::world;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[tokio::test]
    async fn player_motion_cutoff_and_send_filter_match_vanilla() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let player = Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::PLAYER,
        );

        // Horizontal speed squared under 9e-6 stops, 0.002 + 0.002 stays
        player.velocity.store(Vector3::new(0.002, 0.0, 0.002));
        player.check_zero_velo();
        assert_eq!(player.velocity.load(), Vector3::default());
        player.velocity.store(Vector3::new(0.0025, 0.0, 0.0025));
        player.check_zero_velo();
        assert_eq!(player.velocity.load().x, 0.0025);

        // Changes up to 1e-7 squared are not sent, stopping always is
        player.last_sent_velocity.store(Vector3::new(0.1, 0.0, 0.0));
        player.velocity.store(Vector3::new(0.1003, 0.0, 0.0));
        assert!(!player.velocity_changed_since_sent());
        player.velocity.store(Vector3::new(0.1004, 0.0, 0.0));
        assert!(player.velocity_changed_since_sent());
        player
            .last_sent_velocity
            .store(Vector3::new(0.0001, 0.0, 0.0));
        player.velocity.store(Vector3::default());
        assert!(player.velocity_changed_since_sent());

        world.level.shutdown().await;
        Ok(())
    }
}

/// Bukkit `EntityCombustByBlockEvent`: returns the seconds to burn, or `None` when a plugin
/// cancelled it. The plain `EntityCombustEvent` still follows in `set_on_fire_for_ticks`.
#[must_use]
pub fn combust_by_block(entity: &Entity, seconds: f32, block: BlockPos) -> Option<f32> {
    let mut event =
        crate::plugin::api::events::entity::entity_combust_by_block::EntityCombustByBlockEvent {
            entity_id: entity.entity_id,
            combuster: block,
            duration: seconds,
            cancelled: false,
        };
    (!entity.world.load().fire_plugin_event(&mut event)).then_some(event.duration)
}

/// Bukkit `EntityCombustByEntityEvent`, like [`combust_by_block`].
#[must_use]
pub fn combust_by_entity(entity: &Entity, seconds: f32, combuster_id: i32) -> Option<f32> {
    let mut event =
        crate::plugin::api::events::entity::entity_combust_by_entity::EntityCombustByEntityEvent {
            entity_id: entity.entity_id,
            combuster_id,
            duration: seconds,
            cancelled: false,
        };
    (!entity.world.load().fire_plugin_event(&mut event)).then_some(event.duration)
}

/// Vanilla `Entity.Movement`: one movement of a tick, with the movement asked of `move` when the
/// block effects follow its axes in order.
#[derive(Clone, Copy, Debug)]
pub struct BlockMovement {
    pub from: Vector3<f64>,
    pub to: Vector3<f64>,
    pub axis_dependent: Option<Vector3<f64>>,
}

impl BlockMovement {
    #[must_use]
    pub const fn straight(from: Vector3<f64>, to: Vector3<f64>) -> Self {
        Self {
            from,
            to,
            axis_dependent: None,
        }
    }
}
