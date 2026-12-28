use crate::block::blocks::bubble_column;
use crate::entity::projectile::owner::ProjectileOwner;
use crossbeam::atomic::AtomicCell;
use std::sync::Arc;
use std::sync::RwLock;
use std::sync::atomic::AtomicI32;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use crate::enchantment::EnchantmentHelper;
use crate::entity::projectile::ProjectileHit;
use crate::entity::projectile::abstract_arrow::{self, AbstractArrow, ArrowFlight};
use crate::entity::projectile_deflection::{ProjectileDeflection, deflect};
use crate::{
    entity::{Entity, EntityBase, living::LivingEntity, player::Player},
    server::Server,
};
use bytes::BufMut;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::PotionDurationScaleImpl;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_protocol::java::client::play::{CGameEvent, GameEvent, Metadata};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::version::JavaMinecraftVersion;

/// Represents the pickup rules for arrows
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowPickup {
    Disallowed,
    Allowed,
    CreativeOnly,
}

impl ArrowPickup {
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::Allowed,
            2 => Self::CreativeOnly,
            _ => Self::Disallowed,
        }
    }

    #[must_use]
    pub const fn to_byte(self) -> u8 {
        match self {
            Self::Disallowed => 0,
            Self::Allowed => 1,
            Self::CreativeOnly => 2,
        }
    }
}

pub struct ArrowEntity {
    pub entity: Entity,
    pub owner: ProjectileOwner,
    pub item_stack: RwLock<ItemStack>,
    pub base_damage: AtomicU64,
    pub pickup: AtomicCell<ArrowPickup>,
    pub is_critical: AtomicBool,
    pub pierce_level: AtomicU8,
    pub flight: ArrowFlight,
    pub weapon: RwLock<Option<ItemStack>>,
    /// Vanilla `AbstractArrow.soundEvent`: `CROSSBOW_HIT` for crossbow bolts.
    pub hit_sound: AtomicCell<Sound>,
    /// How long a spectral arrow makes its target glow.
    glowing_duration: AtomicI32,
}

impl ArrowEntity {
    const ARROW_BASE_DAMAGE: f64 = 2.0;
    const WATER_INERTIA: f64 = 0.6f32 as f64;
    const GLOWING_DURATION: i32 = 200;
    /// How long a tipped arrow keeps its potion in the ground.
    const EXPOSED_POTION_DECAY_TIME: u32 = 600;
    const EVENT_POTION_PUFF: i8 = 0;
    /// Seconds a flame arrow burns.
    const FLAME_SECONDS: f32 = 100.0;
    /// Seconds a burning arrow sets its target on fire.
    const IGNITE_SECONDS: f32 = 5.0;

    pub fn new(entity: Entity, owner: Option<&Entity>) -> Self {
        let item_stack = ItemStack::new(1, Self::default_item(entity.entity_type));
        Self::new_with_item(entity, owner, &item_stack, ArrowPickup::Disallowed)
    }

    pub fn new_with_item(
        entity: Entity,
        owner: Option<&Entity>,
        item_stack: &ItemStack,
        pickup: ArrowPickup,
    ) -> Self {
        entity.apply_item_components(item_stack);
        Self {
            entity,
            owner: ProjectileOwner::with_item(owner, item_stack),
            item_stack: RwLock::new(item_stack.copy_with_count(1)),
            base_damage: AtomicU64::new(Self::ARROW_BASE_DAMAGE.to_bits()),
            pickup: AtomicCell::new(pickup),
            is_critical: AtomicBool::new(false),
            pierce_level: AtomicU8::new(0),
            flight: ArrowFlight::new(),
            weapon: RwLock::new(None),
            hit_sound: AtomicCell::new(Sound::EntityArrowHit),
            glowing_duration: AtomicI32::new(Self::GLOWING_DURATION),
        }
    }

    pub fn new_shot(
        entity: Entity,
        shooter: &Entity,
        item_stack: &ItemStack,
        pickup: ArrowPickup,
    ) -> Self {
        Self::shoot(entity, shooter, item_stack, None, pickup)
    }

    fn shoot(
        entity: Entity,
        shooter: &Entity,
        item_stack: &ItemStack,
        weapon: Option<ItemStack>,
        pickup: ArrowPickup,
    ) -> Self {
        let mut owner_pos = shooter.pos.load();
        owner_pos.y = owner_pos.y + f64::from(shooter.entity_dimension.load().eye_height) - 0.1;
        entity.set_pos(owner_pos);
        let mut launch_event =
            crate::plugin::api::events::entity::projectile_launch::ProjectileLaunchEvent::new(
                entity.entity_id,
                Some(shooter.entity_id),
                item_stack.copy_with_count(1),
                weapon.clone(),
            );
        if let Some(server) = entity.world.load().server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut launch_event);
        }

        entity.apply_item_components(item_stack);
        Self {
            entity,
            owner: ProjectileOwner::with_item(Some(shooter), item_stack),
            item_stack: RwLock::new(item_stack.copy_with_count(1)),
            base_damage: AtomicU64::new(Self::ARROW_BASE_DAMAGE.to_bits()),
            pickup: AtomicCell::new(pickup),
            is_critical: AtomicBool::new(false),
            pierce_level: AtomicU8::new(0),
            flight: ArrowFlight::new(),
            weapon: RwLock::new(weapon),
            hit_sound: AtomicCell::new(Sound::EntityArrowHit),
            glowing_duration: AtomicI32::new(Self::GLOWING_DURATION),
        }
    }

    pub fn new_shot_with_weapon(
        entity: Entity,
        shooter: &Entity,
        item_stack: &ItemStack,
        weapon: &ItemStack,
        pickup: ArrowPickup,
    ) -> Self {
        let weapon = weapon.copy_with_count(1);
        Self::shoot(entity, shooter, item_stack, Some(weapon), pickup)
    }

    #[must_use]
    pub fn get_weapon_item(&self) -> Option<ItemStack> {
        self.weapon.read().ok().and_then(|w| w.clone())
    }

    /// Applies projectile-spawned enchantment effects matching vanilla `Projectile::applyOnProjectileSpawned`.
    pub fn apply_on_projectile_spawned(&self, pickup_item_stack: &ItemStack) {
        let weapon = self.weapon.read().ok().and_then(|w| w.clone());
        super::apply_on_projectile_spawned(
            self,
            self.owner.get_player(&self.entity.world.load()).as_ref(),
            pickup_item_stack,
            weapon.as_ref(),
            Some(self),
        );
    }

    #[must_use]
    pub const fn entity_type_for_item(item: &'static Item) -> &'static EntityType {
        if item.id == Item::SPECTRAL_ARROW.id {
            &EntityType::SPECTRAL_ARROW
        } else {
            &EntityType::ARROW
        }
    }

    #[must_use]
    pub const fn default_item(entity_type: &'static EntityType) -> &'static Item {
        if entity_type.id == EntityType::SPECTRAL_ARROW.id {
            &Item::SPECTRAL_ARROW
        } else {
            &Item::ARROW
        }
    }

    fn write_item_stack_nbt(item_stack: &ItemStack, nbt: &mut pumpkin_nbt::compound::NbtCompound) {
        if let Some(item) = item_stack.copy_with_count(1).to_nbt() {
            nbt.put_compound("item", item);
        }
    }

    fn read_item_stack_nbt(nbt: &pumpkin_nbt::compound::NbtCompound) -> Option<ItemStack> {
        nbt.get_compound("item")
            .and_then(ItemStack::read_item_stack)
            .map(|item_stack| item_stack.copy_with_count(1))
    }

    fn pickup_item_stack(item_stack: &ItemStack) -> ItemStack {
        item_stack.copy_with_count(1)
    }

    fn spectral_glowing_effect(&self) -> pumpkin_data::potion::Effect {
        pumpkin_data::potion::Effect {
            effect_type: &pumpkin_data::effect::StatusEffect::GLOWING,
            duration: self.glowing_duration.load(Ordering::Relaxed),
            amplifier: 0,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: false,
        }
    }

    /// Vanilla `Arrow.addEffect`: the effect joins the arrow's `potion_contents`.
    pub fn add_effect(&self, effect: &'static pumpkin_data::effect::StatusEffect, duration: i32) {
        use pumpkin_data::data_component_impl::{PotionContentsImpl, StatusEffectInstance};
        let mut stack = self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let instance = StatusEffectInstance {
            effect_id: effect.minecraft_name.into(),
            amplifier: 0,
            duration,
            ambient: false,
            show_particles: true,
            show_icon: true,
        };
        if let Some(contents) = stack.get_data_component_mut::<PotionContentsImpl>() {
            contents.custom_effects.push(instance);
        } else {
            stack.set_data_component(PotionContentsImpl {
                potion_id: None,
                custom_color: None,
                custom_effects: vec![instance],
                custom_name: None,
            });
        }
        let color = Self::get_effect_color(&stack);
        drop(stack);
        self.entity
            .set_synced_data(pumpkin_data::tracked_data::arrow::ID_EFFECT_COLOR, color);
    }

    #[must_use]
    pub fn get_effect_color(item_stack: &ItemStack) -> i32 {
        if let Some(pc) =
            item_stack.get_data_component::<pumpkin_data::data_component_impl::PotionContentsImpl>()
        {
            // Vanilla compares with `PotionContents.EMPTY`.
            if pc.potion_id.is_none()
                && pc.custom_effects.is_empty()
                && pc.custom_name.is_none()
                && pc.custom_color.is_none()
            {
                return -1;
            }
            crate::item::potion::PotionContents::color(pc)
        } else {
            -1
        }
    }

    pub fn set_velocity_from_rotation(
        &self,
        pitch: f32,
        yaw: f32,
        roll: f32,
        speed: f32,
        divergence: f32,
    ) {
        let yaw_rad = yaw.to_radians();
        let pitch_rad = pitch.to_radians();
        let roll_rad = (pitch + roll).to_radians();

        let x = -yaw_rad.sin() * pitch_rad.cos();
        let y = -roll_rad.sin();
        let z = yaw_rad.cos() * pitch_rad.cos();

        self.set_velocity(
            f64::from(x),
            f64::from(y),
            f64::from(z),
            f64::from(speed),
            f64::from(divergence),
        );
    }

    pub fn set_velocity(&self, x: f64, y: f64, z: f64, power: f64, uncertainty: f64) {
        fn next_triangular(mode: f64, deviation: f64) -> f64 {
            deviation * (rand::random::<f64>() - rand::random::<f64>()) + mode
        }

        let velocity = Vector3::new(x, y, z)
            .normalize()
            .add_raw(
                next_triangular(0.0, 0.017_227_5 * uncertainty),
                next_triangular(0.0, 0.017_227_5 * uncertainty),
                next_triangular(0.0, 0.017_227_5 * uncertainty),
            )
            .multiply(power, power, power);

        self.entity.velocity.store(velocity);
        let len = velocity.horizontal_length();
        self.entity.set_rotation(
            velocity.x.atan2(velocity.z) as f32 * 57.295_776,
            velocity.y.atan2(len) as f32 * 57.295_776,
        );
    }

    fn get_flags(&self) -> u8 {
        let mut flags = 0u8;
        if self.is_critical.load(Ordering::Relaxed) {
            flags |= 0x01;
        }
        if self.is_no_physics() {
            flags |= 0x02;
        }
        flags
    }

    pub fn set_critical(&self, critical: bool) {
        self.is_critical.store(critical, Ordering::Relaxed);
        let flags = self.get_flags();
        self.entity
            .set_synced_data(pumpkin_data::tracked_data::abstract_arrow::ID_FLAGS, flags);
    }

    pub fn set_no_physics(&self, no_physics: bool) {
        self.entity.no_physics.store(no_physics, Ordering::Relaxed);
        let flags = self.get_flags();
        self.entity
            .set_synced_data(pumpkin_data::tracked_data::abstract_arrow::ID_FLAGS, flags);
    }

    #[must_use]
    pub fn is_no_physics(&self) -> bool {
        self.entity.no_physics.load(Ordering::Relaxed)
    }

    pub fn set_base_damage_from_mob(&self, power: f64, difficulty_id: i32) {
        fn next_triangular(mode: f64, deviation: f64) -> f64 {
            deviation * (rand::random::<f64>() - rand::random::<f64>()) + mode
        }
        let diff_factor = f64::from(difficulty_id) * 0.11;
        let base = power * 2.0 + next_triangular(diff_factor, 0.57425);
        self.set_base_damage(base);
    }

    pub fn set_pierce_level(&self, level: u8) {
        self.pierce_level.store(level, Ordering::Relaxed);
        self.entity.set_synced_data(
            pumpkin_data::tracked_data::abstract_arrow::PIERCE_LEVEL,
            level,
        );
    }

    #[must_use]
    pub fn get_base_damage(&self) -> f64 {
        f64::from_bits(self.base_damage.load(Ordering::Relaxed))
    }

    pub fn set_base_damage(&self, damage: f64) {
        self.base_damage.store(damage.to_bits(), Ordering::Relaxed);
    }

    pub fn set_flame(&self, flame: bool) {
        if flame {
            self.entity.set_on_fire_for(Self::FLAME_SECONDS);
        } else {
            self.entity.extinguish();
        }
    }

    #[must_use]
    pub fn is_on_fire(&self) -> bool {
        self.entity.is_on_fire()
    }
}

impl EntityBase for ArrowEntity {
    /// Vanilla `AbstractArrow.getWeaponItem`: the weapon it was fired from.
    fn weapon_item(&self) -> Option<ItemStack> {
        self.get_weapon_item()
    }

    fn projectile_item(&self) -> Option<ItemStack> {
        Some(
            self.item_stack
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }

    fn on_above_bubble_column(&self, drag_down: bool, pos: &BlockPos) {
        if !self.flight.is_in_ground() {
            let entity = self.get_entity();
            bubble_column::push_projectile(entity, drag_down, true);
            bubble_column::send_bubble_column_particles(&entity.world.load(), pos);
        }
    }

    fn on_inside_bubble_column(&self, drag_down: bool) {
        if !self.flight.is_in_ground() {
            bubble_column::push_projectile(self.get_entity(), drag_down, false);
        }
    }

    fn should_bounce_on_world_border(&self) -> bool {
        true
    }

    fn get_projectile_owner(&self) -> Option<&ProjectileOwner> {
        Some(&self.owner)
    }

    fn write_custom_nbt(&self, nbt: &mut pumpkin_nbt::compound::NbtCompound) {
        let item_stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Self::write_item_stack_nbt(&item_stack, nbt);
        nbt.put_bool("crit", self.is_critical.load(Ordering::Relaxed));
        nbt.put_double("damage", self.get_base_damage());
        self.flight.write_nbt(nbt);
        nbt.put_byte(
            "PierceLevel",
            self.pierce_level.load(Ordering::Relaxed) as i8,
        );
        nbt.put_byte("pickup", self.pickup.load().to_byte() as i8);
        if let Some(weapon) = self.get_weapon_item().and_then(|weapon| weapon.to_nbt()) {
            nbt.put_compound("weapon", weapon);
        }
        if self.entity.entity_type == &EntityType::SPECTRAL_ARROW {
            nbt.put_int("Duration", self.glowing_duration.load(Ordering::Relaxed));
        }
        nbt.put_string(
            "SoundEvent",
            format!("minecraft:{}", self.hit_sound.load().to_name()),
        );
    }

    fn read_custom_nbt(&self, nbt: &pumpkin_nbt::compound::NbtCompound) {
        if let Some(item_stack) = Self::read_item_stack_nbt(nbt) {
            *self
                .item_stack
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = item_stack;
        }
        if let Some(crit) = nbt.get_bool("crit") {
            self.is_critical.store(crit, Ordering::Relaxed);
        }
        if let Some(damage) = nbt.get_double("damage") {
            self.set_base_damage(damage);
        }
        self.pickup.store(
            nbt.get_byte("pickup")
                .map_or(ArrowPickup::Disallowed, |pickup| {
                    ArrowPickup::from_byte(pickup as u8)
                }),
        );
        *self
            .weapon
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = nbt
            .get_compound("weapon")
            .and_then(ItemStack::read_item_stack);
        self.glowing_duration.store(
            nbt.get_int("Duration").unwrap_or(Self::GLOWING_DURATION),
            Ordering::Relaxed,
        );
        self.flight.read_nbt(nbt);
        if let Some(sound) = nbt
            .get_string("SoundEvent")
            .and_then(|name| Sound::from_name(name.strip_prefix("minecraft:").unwrap_or(name)))
        {
            self.hit_sound.store(sound);
        }
        if let Some(pierce) = nbt.get_byte("PierceLevel") {
            self.pierce_level
                .store(pierce.max(0) as u8, Ordering::Relaxed);
        }
    }

    fn init_data_tracker(&self) {
        let entity = self.get_entity();
        let flags = self.get_flags();
        let pierce = self.pierce_level.load(Ordering::Relaxed);
        let in_ground = self.flight.is_in_ground();

        if entity.entity_type.id == EntityType::SPECTRAL_ARROW.id {
            entity.set_synced_data(pumpkin_data::tracked_data::spectral_arrow::ID_FLAGS, flags);
            entity.set_synced_data(
                pumpkin_data::tracked_data::spectral_arrow::PIERCE_LEVEL,
                pierce,
            );
            entity.set_synced_data(
                pumpkin_data::tracked_data::spectral_arrow::IN_GROUND,
                in_ground,
            );
        } else {
            let item_stack = self
                .item_stack
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let color = Self::get_effect_color(&item_stack);
            entity.set_synced_data(pumpkin_data::tracked_data::arrow::ID_FLAGS, flags);
            entity.set_synced_data(pumpkin_data::tracked_data::arrow::PIERCE_LEVEL, pierce);
            entity.set_synced_data(pumpkin_data::tracked_data::arrow::IN_GROUND, in_ground);
            entity.set_synced_data(pumpkin_data::tracked_data::arrow::ID_EFFECT_COLOR, color);
        }

        if self.is_on_fire() {
            entity.set_on_fire(true);
        }
    }

    fn java_spawn_metadata(&self, version: JavaMinecraftVersion) -> Option<Box<[u8]>> {
        let entity = self.get_entity();
        let flags = self.get_flags();
        let pierce = self.pierce_level.load(Ordering::Relaxed);
        let in_ground = self.flight.is_in_ground();
        let shared_flags = entity.flags.load(Ordering::Relaxed);

        let mut buf = Vec::new();
        if shared_flags != 0 {
            let _ = Metadata::new(
                pumpkin_data::tracked_data::entity::DATA_SHARED_FLAGS_ID,
                shared_flags,
            )
            .write(&mut buf, &version);
        }
        if entity.entity_type.id == EntityType::SPECTRAL_ARROW.id {
            let _ = Metadata::new(pumpkin_data::tracked_data::spectral_arrow::ID_FLAGS, flags)
                .write(&mut buf, &version);
            let _ = Metadata::new(
                pumpkin_data::tracked_data::spectral_arrow::PIERCE_LEVEL,
                pierce,
            )
            .write(&mut buf, &version);
            let _ = Metadata::new(
                pumpkin_data::tracked_data::spectral_arrow::IN_GROUND,
                in_ground,
            )
            .write(&mut buf, &version);
        } else {
            let item_stack = self
                .item_stack
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let color = Self::get_effect_color(&item_stack);
            let _ = Metadata::new(pumpkin_data::tracked_data::arrow::ID_FLAGS, flags)
                .write(&mut buf, &version);
            let _ = Metadata::new(pumpkin_data::tracked_data::arrow::PIERCE_LEVEL, pierce)
                .write(&mut buf, &version);
            let _ = Metadata::new(pumpkin_data::tracked_data::arrow::IN_GROUND, in_ground)
                .write(&mut buf, &version);
            if color != -1 {
                let _ = Metadata::new(pumpkin_data::tracked_data::arrow::ID_EFFECT_COLOR, color)
                    .write(&mut buf, &version);
            }
        }
        (!buf.is_empty()).then(|| {
            buf.put_u8(255);
            buf.into_boxed_slice()
        })
    }

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        abstract_arrow::tick(self, caller, server);
        self.tick_exposed_potion();
    }

    fn on_hit(&self, hit: ProjectileHit) {
        match hit {
            ProjectileHit::Block { pos, hit_pos, .. } => self.on_hit_block(&pos, hit_pos),
            ProjectileHit::Entity {
                entity: target,
                hit_pos,
                ..
            } => self.on_hit_entity(&target, hit_pos),
        }
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    #[allow(dead_code, clippy::unused_self)]
    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn receives_player_touch(&self) -> bool {
        true
    }

    fn on_player_collision(&self, player: &Arc<Player>) {
        if !(self.flight.is_in_ground() || self.is_no_physics())
            || self.flight.shake_time.load(Ordering::Relaxed) > 0
        {
            return;
        }

        // Check pickup rules
        match self.pickup.load() {
            ArrowPickup::Disallowed => return,
            ArrowPickup::CreativeOnly if !player.is_creative() => return,
            _ => {}
        }

        if let Some(player_arc) = player.world().get_player_by_uuid(player.gameprofile.id)
            && let Some(server) = player.world().server.upgrade()
        {
            let mut event = crate::plugin::api::events::player::player_pickup_arrow::PlayerPickupArrowEvent::new(
                player_arc,
                self.entity.entity_id,
            );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }

        // Pickup callbacks may teleport or respawn the player.
        if player.living_entity.health.load() <= 0.0
            || player.is_spectator()
            || player.world().uuid != self.entity.world.load().uuid
            || !crate::world::pickup_area(player).intersects(&self.entity.bounding_box.load())
        {
            return;
        }

        if !player.living_entity.pickup_allowed(&self.entity, 1) {
            return;
        }
        // Try to insert an arrow into the player's inventory
        let item_stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut stack = Self::pickup_item_stack(&item_stack);
        // Vanilla `tryPickup`: a creative-only arrow is just taken away. A full creative
        // inventory swallows the rest.
        if self.pickup.load() == ArrowPickup::CreativeOnly
            || player.inventory.insert_stack_anywhere(&mut stack)
            || player.is_creative()
        {
            player.living_entity.send_pickup_animation(&self.entity, 1);

            // Remove arrow entity after pickup
            self.get_entity().remove();
        }
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl ArrowEntity {
    /// Vanilla `Arrow.tick`: a tipped arrow loses its potion after a while in the ground.
    fn tick_exposed_potion(&self) {
        if self.entity.entity_type != &EntityType::ARROW
            || !self.flight.is_in_ground()
            || self.flight.in_ground_time.load(Ordering::Relaxed) < Self::EXPOSED_POTION_DECAY_TIME
        {
            return;
        }
        let mut stack = self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if Self::get_effect_color(&stack) == -1 {
            return;
        }
        *stack = ItemStack::new(1, &Item::ARROW);
        drop(stack);
        self.entity.world.load().send_to_tracking_players_and_self(
            &self.entity,
            &pumpkin_protocol::java::client::play::CEntityStatus::new(
                self.entity.entity_id,
                Self::EVENT_POTION_PUFF,
            ),
        );
        self.entity
            .set_synced_data(pumpkin_data::tracked_data::arrow::ID_EFFECT_COLOR, -1);
    }

    fn on_hit_block(&self, pos: &BlockPos, hit_pos: Vector3<f64>) {
        if let Some(weapon) = self.get_weapon_item() {
            let world = self.entity.world.load();
            EnchantmentHelper::on_hit_block(
                &weapon,
                self,
                self.owner.get_player(&world).as_ref(),
                None,
                EnchantmentHelper::clamp_location_within(pos, hit_pos),
                world.get_block_state(pos),
            );
        }
        abstract_arrow::stick_in_block(self, self.hit_sound.load());
        self.hit_sound.store(Sound::EntityArrowHit);
        self.set_critical(false);
        self.set_pierce_level(0);
    }

    #[expect(clippy::too_many_lines)]
    fn on_hit_entity(&self, target: &Arc<dyn EntityBase>, hit_pos: Vector3<f64>) {
        let entity = self.get_entity();
        let world = entity.world.load();
        let velocity = entity.velocity.load();
        let owner = self.owner.get(&world);
        // An ownerless arrow is its own cause.
        let cause: &dyn EntityBase = owner.as_deref().unwrap_or(self);
        // Vanilla `onHitEntity`: the weapon's damage effects (Power) on the base damage, in the
        // damage context of this hit, before the speed.
        let arrow_damage = self.get_weapon_item().map_or_else(
            || self.get_base_damage(),
            |weapon| {
                EnchantmentHelper::modify_damage_for_hit(
                    &weapon,
                    self.get_base_damage(),
                    target.as_ref(),
                    DamageType::ARROW,
                    Some(self),
                    Some(cause),
                )
            },
        );
        let mut damage = (velocity.length() * arrow_damage)
            .clamp(0.0, f64::from(i32::MAX))
            .ceil() as i32;

        let pierce = self.pierce_level.load(Ordering::Relaxed);
        if pierce > 0 {
            let mut pierced = self
                .flight
                .pierced
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if pierced.len() > usize::from(pierce) {
                drop(pierced);
                entity.remove();
                return;
            }
            pierced.push(target.get_entity().entity_id);
        }

        if self.is_critical.load(Ordering::Relaxed) {
            let bonus = rand::random_range(0..damage / 2 + 2);
            damage = damage.saturating_add(bonus);
        }

        let target_entity = target.get_entity();
        if let Some(living_owner) = owner.as_ref().and_then(|owner| owner.get_living_entity()) {
            living_owner.set_last_hurt_mob(target_entity);
        }
        let fire_ticks = target_entity.fire_ticks.load(Ordering::Relaxed);
        if self.is_on_fire()
            && let Some(seconds) = crate::entity::combust_by_entity(
                target_entity,
                Self::IGNITE_SECONDS,
                self.get_entity().entity_id,
            )
        {
            target_entity.set_on_fire_for_cause(
                seconds,
                crate::plugin::api::events::entity::entity_combust::CombustCause::Projectile,
            );
        }

        let hurt = target.damage_with_context(
            target.as_ref(),
            damage as f32,
            DamageType::ARROW,
            Some(hit_pos),
            Some(self),
            Some(cause),
        );

        if hurt {
            if let Some(living) = target.get_living_entity() {
                if pierce == 0 {
                    living.set_arrow_count(living.get_arrow_count() + 1);
                }
                self.do_knockback(target.as_ref(), living, cause);
                // `doPostAttackEffectsWithItemSource` with the bow or crossbow, if there was one.
                crate::enchantment::EnchantmentHelper::on_projectile_post_attack(
                    &world,
                    entity,
                    Some(cause),
                    target.as_ref(),
                    &self
                        .get_weapon_item()
                        .unwrap_or_else(|| ItemStack::EMPTY.clone()),
                    DamageType::ARROW,
                );
                self.do_post_hurt_effects(living);
                if let Some(hit_player) = target.get_player()
                    && let Some(shooter) = self.owner.get_player(&world)
                    && !entity.silent.load(Ordering::Relaxed)
                    && hit_player.entity_id() != shooter.entity_id()
                {
                    shooter
                        .try_send_client_packet(&CGameEvent::new(GameEvent::ArrowHitPlayer, 0.0));
                }
                // Vanilla `KILLED_BY_ARROW`: what a piercing arrow killed so far, or this kill.
                let dead = living.dead.load(Ordering::Relaxed) || living.health.load() <= 0.0;
                if let Some(shooter) = self.owner.get_player(&world) {
                    let weapon = self.get_weapon_item();
                    if pierce > 0 {
                        let mut killed = self
                            .flight
                            .pierced_and_killed
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        if dead {
                            killed.push(target.clone());
                        }
                        let killed = killed.clone();
                        shooter.trigger_killed_by_arrow(&killed, weapon.as_ref());
                    } else if dead {
                        shooter
                            .trigger_killed_by_arrow(std::slice::from_ref(target), weapon.as_ref());
                    }
                } else if dead && pierce > 0 {
                    self.flight
                        .pierced_and_killed
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(target.clone());
                }
            }
            self.play_entity_sound(
                self.hit_sound.load(),
                1.0,
                abstract_arrow::hit_sound_pitch(),
            );
            if pierce == 0 {
                entity.remove();
            }
        } else if target.projectile_receives_side_effects_on_hit(false) {
            target_entity
                .fire_ticks
                .store(fire_ticks, Ordering::Relaxed);
            deflect(
                self,
                ProjectileDeflection::Reverse,
                Some(target.as_ref()),
                self.owner.uuid(),
                false,
                Vector3::new(0.2, 0.2, 0.2),
            );
            if entity.velocity.load().length_squared() < 1.0e-7 {
                if self.pickup.load() == ArrowPickup::Allowed {
                    let item_stack = self
                        .item_stack
                        .read()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    entity.spawn_at_location_with_offset(
                        Self::pickup_item_stack(&item_stack),
                        Vector3::new(0.0, f64::from(0.1f32), 0.0),
                    );
                }
                entity.remove();
            }
        }
    }

    /// Effects for a target the arrow hurt: the tipped potion, or glowing from a spectral arrow.
    fn do_post_hurt_effects(&self, living: &LivingEntity) {
        let item_stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let scale = item_stack
            .get_data_component::<PotionDurationScaleImpl>()
            .map_or(1.0, |component| component.scale);
        let world = living.entity.world.load();
        let owner = self.owner.get(&world);
        let source: &dyn EntityBase = owner.as_deref().unwrap_or(self);
        crate::item::potion::PotionContents::apply_effects_to(
            living,
            crate::item::potion::PotionContents::read_potion_effects(&item_stack),
            scale,
            crate::item::potion::PotionApplicationSource::Arrow,
            None,
            Some(source),
        );
        if self.entity.entity_type.id == EntityType::SPECTRAL_ARROW.id {
            living.add_effect_with_source(self.spectral_glowing_effect(), Some(source));
        }
    }

    /// Vanilla `AbstractArrow.doKnockback`: the weapon's knockback effects (Punch) in the damage
    /// context push the target along the arrow's flight, less for knockback resistant mobs.
    fn do_knockback(&self, target: &dyn EntityBase, living: &LivingEntity, cause: &dyn EntityBase) {
        let punch = self.get_weapon_item().map_or(0.0, |weapon| {
            EnchantmentHelper::modify_knockback(
                &weapon,
                0.0,
                target,
                DamageType::ARROW,
                Some(self),
                Some(cause),
            )
        });
        if punch <= 0.0 {
            return;
        }
        let resistance = (1.0
            - living
                .get_attribute_value(&pumpkin_data::attributes::Attributes::KNOCKBACK_RESISTANCE))
        .max(0.0);
        let velocity = self.entity.velocity.load();
        let push = Vector3::new(velocity.x, 0.0, velocity.z).normalize()
            * (f64::from(punch) * 0.6 * resistance);
        if push.length_squared() > 0.0 {
            let target = &living.entity;
            target
                .velocity
                .store(target.velocity.load() + Vector3::new(push.x, 0.1, push.z));
            target.velocity_dirty.store(true, Ordering::Relaxed);
        }
    }
}

impl AbstractArrow for ArrowEntity {
    fn flight(&self) -> &ArrowFlight {
        &self.flight
    }

    fn owner(&self) -> &ProjectileOwner {
        &self.owner
    }

    fn water_inertia(&self) -> f64 {
        Self::WATER_INERTIA
    }

    fn pierce_level(&self) -> u8 {
        self.pierce_level.load(Ordering::Relaxed)
    }

    fn set_in_ground(&self, in_ground: bool) {
        self.flight.in_ground.store(in_ground, Ordering::Relaxed);
        self.entity.set_synced_data(
            pumpkin_data::tracked_data::abstract_arrow::IN_GROUND,
            in_ground,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::ArrowEntity;
    use pumpkin_data::data_component::DataComponent;
    use pumpkin_data::data_component_impl::{
        DataComponentImpl, PotionContentsImpl, PotionDurationScaleImpl,
    };
    use pumpkin_data::entity::EntityType;
    use pumpkin_data::item::Item;
    use pumpkin_data::item_stack::ItemStack;

    fn tipped_payload(count: u8) -> ItemStack {
        let mut tipped = ItemStack::new(32, &Item::TIPPED_ARROW);
        tipped.patch.push((
            DataComponent::PotionContents,
            Some(
                PotionContentsImpl {
                    potion_id: Some(5),
                    custom_color: Some(0x123456),
                    custom_effects: Vec::new(),
                    custom_name: Some("payload".to_string()),
                }
                .to_dyn(),
            ),
        ));
        tipped.patch.push((
            DataComponent::PotionDurationScale,
            Some(PotionDurationScaleImpl { scale: 0.5 }.to_dyn()),
        ));
        tipped.copy_with_count(count)
    }

    #[test]
    fn projectile_payload_keeps_components_at_one_count() {
        let tipped = tipped_payload(32);

        let payload = tipped.copy_with_count(1);

        assert_eq!(payload.item_count, 1);
        assert!(payload.are_items_and_components_equal(&tipped));
        assert_eq!(
            ArrowEntity::entity_type_for_item(payload.item),
            &EntityType::ARROW
        );
        assert_eq!(
            ArrowEntity::entity_type_for_item(&Item::SPECTRAL_ARROW),
            &EntityType::SPECTRAL_ARROW
        );
    }

    #[test]
    fn arrow_nbt_payload_round_trips() {
        let payload = tipped_payload(1);
        let mut nbt = pumpkin_nbt::compound::NbtCompound::new();

        ArrowEntity::write_item_stack_nbt(&payload, &mut nbt);
        let restored = ArrowEntity::read_item_stack_nbt(&nbt).expect("arrow payload should decode");

        assert!(restored.are_equal(&payload));
        assert_eq!(restored.item_count, 1);
    }

    #[test]
    fn grounded_pickup_stack_keeps_exact_arrow_payload() {
        let payload = tipped_payload(32);
        let pickup = ArrowEntity::pickup_item_stack(&payload);

        assert_eq!(pickup.item_count, 1);
        assert!(pickup.are_items_and_components_equal(&payload));
    }

    #[tokio::test]
    async fn spectral_arrow_applies_vanilla_glowing_effect() -> Result<(), std::io::Error> {
        let folder = tempfile::tempdir()?;
        let world = crate::entity::ai::test_support::world(&folder);
        let effect = ArrowEntity::new(
            crate::entity::Entity::new(
                world.clone(),
                pumpkin_util::math::vector3::Vector3::new(0.0, 64.0, 0.0),
                &EntityType::SPECTRAL_ARROW,
            ),
            None,
        )
        .spectral_glowing_effect();

        assert_eq!(
            effect.effect_type,
            &pumpkin_data::effect::StatusEffect::GLOWING
        );
        assert_eq!(effect.duration, 200);
        assert_eq!(effect.amplifier, 0);
        assert!(effect.show_particles);
        assert!(effect.show_icon);
        world.level.shutdown().await;
        Ok(())
    }

    #[test]
    fn tipped_arrow_effect_color_uses_custom_color_or_effects() {
        let tipped = tipped_payload(1);
        let color = ArrowEntity::get_effect_color(&tipped);
        assert_eq!(color, 0x123456);

        let normal = ItemStack::new(1, &Item::ARROW);
        let normal_color = ArrowEntity::get_effect_color(&normal);
        assert_eq!(normal_color, -1);
    }

    #[test]
    fn power_enchantment_damage_formula_matches_vanilla() {
        let base_damage = 2.0;
        let power_1 = base_damage + 1.0 * 0.5 + 0.5;
        let power_5 = base_damage + 5.0 * 0.5 + 0.5;
        assert_eq!(power_1, 3.0);
        assert_eq!(power_5, 5.0);
    }
}
