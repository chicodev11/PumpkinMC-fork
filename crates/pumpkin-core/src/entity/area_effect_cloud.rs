use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, atomic::Ordering};

use pumpkin_command::argument_types::particle_options::ParticleOptions;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::{
    DataComponentImpl, PotionContentsImpl, StatusEffectInstance,
};
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::particle::Particle;
use pumpkin_data::potion::Effect;
use pumpkin_data::tracked_data;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_util::math::boundingbox::EntityDimensions;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::living::EffectSource;
use crate::entity::{Entity, EntityBase, projectile::owner::EntityReference};
use crate::item::potion::PotionContents;
use crate::server::Server;

/// A particle with its options as entity metadata.
#[derive(Clone)]
struct ParticleMeta(ParticleOptions);

impl pumpkin_protocol::java::client::play::MetadataSerializer for ParticleMeta {
    fn write_metadata(
        &self,
        writer: &mut impl std::io::Write,
        _version: &pumpkin_util::version::JavaMinecraftVersion,
    ) -> Result<(), pumpkin_protocol::ser::WritingError> {
        use pumpkin_protocol::ser::NetworkWriteExt;
        writer.write_var_int(&VarInt(i32::from(self.0.particle.to_id())))?;
        writer.write_slice(&self.0.data)
    }
}

/// What vanilla's setters and save data hold.
#[derive(Clone)]
pub struct CloudSettings {
    pub potion_contents: PotionContentsImpl,
    pub potion_duration_scale: f32,
    /// Replaces the potion coloured particle; kept as the NBT it is saved as.
    pub custom_particle: Option<NbtCompound>,
    pub radius: f32,
    /// Ticks until the cloud disappears after its wait time, -1 for never.
    pub duration: i32,
    pub wait_time: i32,
    pub reapplication_delay: i32,
    pub duration_on_use: i32,
    pub radius_on_use: f32,
    pub radius_per_tick: f32,
}

impl Default for CloudSettings {
    fn default() -> Self {
        Self {
            potion_contents: Self::no_potion(),
            potion_duration_scale: 1.0,
            custom_particle: None,
            radius: 3.0,
            duration: -1,
            wait_time: 20,
            reapplication_delay: 20,
            duration_on_use: 0,
            radius_on_use: 0.0,
            radius_per_tick: 0.0,
        }
    }
}

impl CloudSettings {
    /// Vanilla `PotionContents.EMPTY`.
    #[must_use]
    pub const fn no_potion() -> PotionContentsImpl {
        PotionContentsImpl {
            potion_id: None,
            custom_color: None,
            custom_effects: Vec::new(),
            custom_name: None,
        }
    }

    /// Vanilla `PowerParticleOption.create(ParticleTypes.DRAGON_BREATH, 1.0F)`.
    #[must_use]
    pub fn dragon_breath_particle() -> NbtCompound {
        let mut particle = NbtCompound::new();
        particle.put_string("type", "minecraft:dragon_breath".to_string());
        particle.put_float("power", 1.0);
        particle
    }

    /// Vanilla `AreaEffectCloud.addEffect`.
    #[must_use]
    pub fn with_effect(mut self, effect: &Effect) -> Self {
        self.potion_contents
            .custom_effects
            .push(StatusEffectInstance {
                effect_id: effect.effect_type.minecraft_name.into(),
                amplifier: i32::from(effect.amplifier),
                duration: effect.duration,
                ambient: effect.ambient,
                show_particles: effect.show_particles,
                show_icon: effect.show_icon,
            });
        self
    }

    /// Vanilla `new MobEffectInstance(MobEffects.INSTANT_DAMAGE, 1, amplifier)`.
    #[must_use]
    pub fn with_harming(self, amplifier: u8) -> Self {
        self.with_effect(&Effect {
            effect_type: &StatusEffect::INSTANT_DAMAGE,
            duration: 1,
            amplifier,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: false,
        })
    }

    fn particle(&self) -> ParticleOptions {
        self.custom_particle
            .as_ref()
            .and_then(|nbt| {
                let name = nbt.get_string("type")?;
                let name = name.strip_prefix("minecraft:").unwrap_or(name);
                ParticleOptions::parse(Particle::from_name(name)?, nbt).ok()
            })
            .unwrap_or_else(|| ParticleOptions {
                particle: Particle::EntityEffect,
                data: (PotionContents::color(&self.potion_contents) | -0x0100_0000)
                    .to_be_bytes()
                    .to_vec(),
            })
    }
}

/// Vanilla `AreaEffectCloud`: what a lingering potion, a creeper or dragon's breath leaves.
pub struct AreaEffectCloudEntity {
    pub entity: Entity,
    settings: Mutex<CloudSettings>,
    /// Entity ids and the tick from which they can be affected again.
    victims: Mutex<HashMap<i32, i32>>,
    pub owner: EntityReference,
}

impl AreaEffectCloudEntity {
    const TIME_BETWEEN_APPLICATIONS: i32 = 5;
    const MAX_RADIUS: f32 = 32.0;
    const MINIMAL_RADIUS: f32 = 0.5;
    const HEIGHT: f32 = 0.5;

    #[must_use]
    pub fn new(entity: Entity) -> Arc<Self> {
        Self::with_settings(entity, None, CloudSettings::default())
    }

    #[must_use]
    pub fn with_settings(
        entity: Entity,
        owner: Option<&Entity>,
        settings: CloudSettings,
    ) -> Arc<Self> {
        entity.no_physics.store(true, Ordering::Relaxed);
        let radius = settings.radius;
        let cloud = Self {
            entity,
            settings: Mutex::new(settings),
            victims: Mutex::new(HashMap::new()),
            owner: EntityReference::new(owner),
        };
        cloud.resize(radius);
        Arc::new(cloud)
    }

    fn settings(&self) -> MutexGuard<'_, CloudSettings> {
        self.settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[must_use]
    pub fn radius(&self) -> f32 {
        self.settings().radius
    }

    pub fn set_radius(&self, radius: f32) {
        let radius = radius.clamp(0.0, Self::MAX_RADIUS);
        self.settings().radius = radius;
        self.resize(radius);
        self.entity
            .set_synced_data(tracked_data::area_effect_cloud::RADIUS, radius);
    }

    /// Vanilla `getDimensions`: as wide as the radius reaches, half a block high.
    fn resize(&self, radius: f32) {
        self.entity.entity_dimension.store(EntityDimensions::new(
            radius * 2.0,
            Self::HEIGHT,
            Self::HEIGHT * 0.85,
        ));
        self.entity.set_pos(self.entity.pos.load());
    }

    fn is_waiting(&self) -> bool {
        self.entity.tick_count.load(Ordering::Relaxed) < self.settings().wait_time
    }

    fn apply_to(&self, target: &dyn EntityBase, effects: &[Effect]) {
        let Some(living) = target.get_living_entity() else {
            return;
        };
        let owner = self.owner.get(&self.entity.world.load());
        for effect in effects {
            if effect.effect_type.instantaneous {
                living.apply_instantaneous_effect(
                    effect.effect_type,
                    effect.amplifier,
                    0.5,
                    EffectSource {
                        direct: self,
                        owner: owner.as_deref(),
                    },
                );
            } else {
                living.add_effect_with_source(effect.clone(), Some(self));
            }
        }
    }

    /// The part of `serverTick` that runs every five ticks.
    fn affect_entities(&self, tick: i32) {
        let settings = self.settings().clone();
        let mut victims = self
            .victims
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        victims.retain(|_, until| tick < *until);
        let effects: Vec<Effect> = PotionContents::all_effects(&settings.potion_contents)
            .into_iter()
            .map(
                |(effect_type, duration, amplifier, ambient, show_particles, show_icon)| Effect {
                    effect_type,
                    duration: PotionContents::scaled_duration(
                        duration,
                        settings.potion_duration_scale,
                    ),
                    amplifier,
                    ambient,
                    show_particles,
                    show_icon,
                    blend: false,
                },
            )
            .collect();
        if effects.is_empty() {
            victims.clear();
            return;
        }
        drop(victims);

        let world = self.entity.world.load();
        let pos = self.entity.pos.load();
        let mut radius = settings.radius;
        for target in world.get_all_at_box(&self.entity.bounding_box.load()) {
            let target_id = target.get_entity().entity_id;
            if target.is_spectator()
                || !PotionContents::affects(target.as_ref())
                || self
                    .victims
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .contains_key(&target_id)
                || !target.get_living_entity().is_some_and(|living| {
                    effects.iter().any(|effect| living.can_be_affected(effect))
                })
            {
                continue;
            }
            let target_pos = target.get_entity().pos.load();
            let (dx, dz) = (target_pos.x - pos.x, target_pos.z - pos.z);
            if dx * dx + dz * dz > f64::from(radius * radius) {
                continue;
            }

            // Bukkit `AreaEffectCloudApplyEvent`; a plugin may drop this entity from the list.
            let mut event = crate::plugin::api::events::entity::area_effect_cloud_apply::AreaEffectCloudApplyEvent {
                entity_id: self.entity.entity_id,
                affected_entities: vec![target_id],
                cancelled: false,
            };
            if world.fire_plugin_event(&mut event) || !event.affected_entities.contains(&target_id)
            {
                continue;
            }

            self.victims
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(target_id, tick + settings.reapplication_delay);
            self.apply_to(target.as_ref(), &effects);

            if settings.radius_on_use != 0.0 {
                radius += settings.radius_on_use;
                if radius < Self::MINIMAL_RADIUS {
                    self.entity.remove();
                    return;
                }
                self.set_radius(radius);
            }
            if settings.duration_on_use != 0 && settings.duration != -1 {
                let duration = {
                    let mut current = self.settings();
                    current.duration += settings.duration_on_use;
                    current.duration
                };
                if duration <= 0 {
                    self.entity.remove();
                    return;
                }
            }
        }
    }
}

impl EntityBase for AreaEffectCloudEntity {
    /// Vanilla `AreaEffectCloud.doWaterSplashEffect` does nothing.
    fn do_water_splash_effect(&self, _caller: &dyn EntityBase) {}

    fn init_data_tracker(&self) {
        let (particle, radius) = {
            let settings = self.settings();
            (settings.particle(), settings.radius)
        };
        self.entity.set_synced_data(
            tracked_data::area_effect_cloud::PARTICLE,
            ParticleMeta(particle),
        );
        self.entity
            .set_synced_data(tracked_data::area_effect_cloud::RADIUS, radius);
        self.entity
            .set_synced_data(tracked_data::area_effect_cloud::WAITING, self.is_waiting());
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        let settings = self.settings();
        nbt.put_int("Age", self.entity.tick_count.load(Ordering::Relaxed));
        nbt.put_int("Duration", settings.duration);
        nbt.put_int("WaitTime", settings.wait_time);
        nbt.put_int("ReapplicationDelay", settings.reapplication_delay);
        nbt.put_int("DurationOnUse", settings.duration_on_use);
        nbt.put_float("RadiusOnUse", settings.radius_on_use);
        nbt.put_float("RadiusPerTick", settings.radius_per_tick);
        nbt.put_float("Radius", settings.radius);
        if let Some(particle) = &settings.custom_particle {
            nbt.put_compound("custom_particle", particle.clone());
        }
        self.owner.write_nbt(nbt, "Owner");
        if settings.potion_contents != CloudSettings::no_potion() {
            nbt.put("potion_contents", settings.potion_contents.write_data());
        }
        if settings.potion_duration_scale != 1.0 {
            nbt.put_float("potion_duration_scale", settings.potion_duration_scale);
        }
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        self.entity
            .tick_count
            .store(nbt.get_int("Age").unwrap_or(0), Ordering::Relaxed);
        let defaults = CloudSettings::default();
        let radius = nbt
            .get_float("Radius")
            .unwrap_or(defaults.radius)
            .clamp(0.0, Self::MAX_RADIUS);
        *self.settings() = CloudSettings {
            potion_contents: nbt
                .get("potion_contents")
                .and_then(PotionContentsImpl::read_data)
                .unwrap_or(defaults.potion_contents),
            potion_duration_scale: nbt
                .get_float("potion_duration_scale")
                .unwrap_or(defaults.potion_duration_scale),
            custom_particle: nbt.get_compound("custom_particle").cloned(),
            radius,
            duration: nbt.get_int("Duration").unwrap_or(defaults.duration),
            wait_time: nbt.get_int("WaitTime").unwrap_or(defaults.wait_time),
            reapplication_delay: nbt
                .get_int("ReapplicationDelay")
                .unwrap_or(defaults.reapplication_delay),
            duration_on_use: nbt
                .get_int("DurationOnUse")
                .unwrap_or(defaults.duration_on_use),
            radius_on_use: nbt
                .get_float("RadiusOnUse")
                .unwrap_or(defaults.radius_on_use),
            radius_per_tick: nbt
                .get_float("RadiusPerTick")
                .unwrap_or(defaults.radius_per_tick),
        };
        self.resize(radius);
        self.owner.read_nbt(nbt, "Owner");
        self.init_data_tracker();
    }

    fn damage_with_context(
        &self,
        _caller: &dyn EntityBase,
        _amount: f32,
        _damage_type: DamageType,
        _position: Option<Vector3<f64>>,
        _source: Option<&dyn EntityBase>,
        _cause: Option<&dyn EntityBase>,
    ) -> bool {
        false
    }

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        self.entity.tick(caller, server);
        if self.entity.is_removed() {
            return;
        }
        let tick = self.entity.tick_count.load(Ordering::Relaxed);
        let (duration, wait_time, radius, radius_per_tick) = {
            let settings = self.settings();
            (
                settings.duration,
                settings.wait_time,
                settings.radius,
                settings.radius_per_tick,
            )
        };
        if duration != -1 && tick - wait_time >= duration {
            self.entity.remove();
            return;
        }
        if tick < wait_time {
            return;
        }
        if tick == wait_time {
            self.entity
                .set_synced_data(tracked_data::area_effect_cloud::WAITING, false);
        }
        if radius_per_tick != 0.0 {
            let radius = radius + radius_per_tick;
            if radius < Self::MINIMAL_RADIUS {
                self.entity.remove();
                return;
            }
            self.set_radius(radius);
        }
        if tick % Self::TIME_BETWEEN_APPLICATIONS == 0 {
            self.affect_entities(tick);
        }
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    fn get_living_entity(&self) -> Option<&crate::entity::living::LivingEntity> {
        None
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::ai::test_support::world;
    use crate::entity::passive::cow::CowEntity;
    use pumpkin_data::entity::EntityType;

    /// Every five ticks the cloud affects those within its radius once per reapplication delay,
    /// shrinks by `radius_on_use`, and keeps its settings through NBT.
    #[tokio::test]
    async fn affects_the_mobs_inside_and_shrinks() -> Result<(), std::io::Error> {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let cow_at = |x: f64| {
            let cow = CowEntity::new(Entity::new(
                world.clone(),
                Vector3::new(x, 64.0, 0.0),
                &EntityType::COW,
            ));
            world.spawn_entity(cow.clone());
            cow
        };
        let (near, far) = (cow_at(1.0), cow_at(6.0));
        let slowness = Effect {
            effect_type: &StatusEffect::SLOWNESS,
            duration: 400,
            amplifier: 1,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: false,
        };
        let new_cloud = |settings| {
            AreaEffectCloudEntity::with_settings(
                Entity::new(
                    world.clone(),
                    Vector3::new(0.0, 64.0, 0.0),
                    &EntityType::AREA_EFFECT_CLOUD,
                ),
                None,
                settings,
            )
        };
        let cloud = new_cloud(
            CloudSettings {
                radius_on_use: -0.5,
                potion_duration_scale: 0.25,
                ..CloudSettings::default()
            }
            .with_effect(&slowness),
        );
        cloud.affect_entities(20);
        let duration = |cow: &Arc<CowEntity>| {
            cow.get_living_entity()
                .and_then(|living| living.get_effect(&StatusEffect::SLOWNESS))
                .map(|effect| effect.duration)
        };
        let affected = (duration(&near), duration(&far));
        let after_one = cloud.radius();
        cloud.affect_entities(25);
        let while_waiting = cloud.radius();
        cloud.affect_entities(40);
        let after_two = cloud.radius();

        let mut nbt = NbtCompound::new();
        cloud.write_custom_nbt(&mut nbt);
        let restored = new_cloud(CloudSettings::default());
        restored.read_custom_nbt(&nbt);
        let same_potion = restored.settings().potion_contents == cloud.settings().potion_contents;
        let restored_radius = restored.radius();
        world.level.shutdown().await;

        assert_eq!(affected, (Some(100), None));
        assert_eq!((after_one, while_waiting, after_two), (2.5, 2.5, 2.0));
        assert!(same_potion);
        assert_eq!(restored_radius, 2.0);
        Ok(())
    }
}
