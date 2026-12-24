use pumpkin_data::tracked_data;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};

use crate::entity::mob::Mob;

pub const BABY_START_AGE: i32 = -24000;
pub const DEFAULT_BABY_SPAWN_CHANCE: f32 = 0.05;
pub const ABSTRACT_HORSE_BABY_SPAWN_CHANCE: f32 = 0.2;
pub const OCELOT_BABY_SPAWN_CHANCE: f32 = 1.0;
pub const PANDA_BABY_SPAWN_CHANCE: f32 = 0.2;
pub const POLAR_BEAR_BABY_SPAWN_CHANCE: f32 = 1.0;
pub const STRIDER_BABY_SPAWN_CHANCE: f32 = 0.5;
pub const FORCED_AGE_PARTICLE_TICKS: i32 = 40;
pub const AGE_LOCK_COOLDOWN_TICKS: i32 = 40;

pub struct AgeableData {
    pub forced_age: AtomicI32,
    pub forced_age_timer: AtomicI32,
    pub age_locked: AtomicBool,
    pub age_lock_particle_timer: AtomicI32,
}

impl Default for AgeableData {
    fn default() -> Self {
        Self {
            forced_age: AtomicI32::new(0),
            forced_age_timer: AtomicI32::new(0),
            age_locked: AtomicBool::new(false),
            age_lock_particle_timer: AtomicI32::new(0),
        }
    }
}

#[must_use]
pub fn get_speed_up_seconds_when_feeding(ticks_until_adult: i32) -> i32 {
    ((ticks_until_adult / 20) as f32 * 0.1) as i32
}

#[must_use]
pub fn can_use_golden_dandelion(
    stack: &pumpkin_data::item_stack::ItemStack,
    is_baby: bool,
    cooldown: i32,
    mob: &(impl Mob + ?Sized),
) -> bool {
    use pumpkin_data::{
        item::Item,
        tag::{self, Taggable},
    };
    stack.item == &Item::GOLDEN_DANDELION
        && is_baby
        && cooldown == 0
        && !mob
            .get_entity()
            .entity_type
            .has_tag(&tag::EntityType::MINECRAFT_CANNOT_BE_AGE_LOCKED)
}

/// The happy villager particle a fed baby shows every fourth tick.
fn spawn_growth_particle(entity: &crate::entity::Entity) {
    use pumpkin_util::math::vector3::Vector3;
    use rand::RngExt;
    let mut rng = rand::rng();
    let pos = entity.pos.load();
    let width = f64::from(entity.width());
    let x = width.mul_add(rng.random::<f64>().mul_add(2.0, -1.0), pos.x);
    let y = f64::from(entity.height()).mul_add(rng.random::<f64>(), pos.y) + 0.5;
    let z = width.mul_add(rng.random::<f64>().mul_add(2.0, -1.0), pos.z);
    entity.world.load().spawn_particles(
        pumpkin_data::particle::Particle::HappyVillager,
        Vector3::new(x, y, z),
        1,
        Vector3::new(0.0, 0.0, 0.0),
        0.0,
    );
}

/// Vanilla `AgeableMob.makeAgeLockedParticle`: every other tick of the timer a pause (locked)
/// or reset growth particle above the mob. Returns the timer, one lower.
pub fn make_age_locked_particle(
    entity: &crate::entity::Entity,
    ticks: i32,
    age_locked: bool,
) -> i32 {
    use rand::RngExt;
    if ticks <= 0 {
        return ticks;
    }
    if ticks % 2 == 0 {
        let mut rng = rand::rng();
        let pos = entity.pos.load();
        let width = f64::from(entity.width());
        let height = f64::from(entity.height());
        let offset = if age_locked { 0.2 } else { 0.0 };
        let x = width.mul_add(rng.random::<f64>().mul_add(2.0, -1.0), pos.x);
        let y =
            height.mul_add(rng.random::<f64>().mul_add(2.0, -1.0) * 0.2, pos.y) + height + offset;
        let z = width.mul_add(rng.random::<f64>().mul_add(2.0, -1.0), pos.z);
        entity.world.load().spawn_particles(
            if age_locked {
                pumpkin_data::particle::Particle::PauseMobGrowth
            } else {
                pumpkin_data::particle::Particle::ResetMobGrowth
            },
            pumpkin_util::math::vector3::Vector3::new(x, y, z),
            1,
            pumpkin_util::math::vector3::Vector3::new(0.0, 0.0, 0.0),
            0.0,
        );
    }
    ticks - 1
}

pub fn set_age_locked(
    mob: &(impl Mob + ?Sized),
    is_age_locked: impl Fn() -> bool,
    player: &std::sync::Arc<crate::entity::player::Player>,
    stack: &mut pumpkin_data::item_stack::ItemStack,
    set_age_lock_data: impl FnOnce(),
) {
    use pumpkin_data::sound::{Sound, SoundCategory};
    let entity = mob.get_entity();
    // Paper `PlayerToggleEntityAgeLockEvent`
    if entity
        .world
        .load()
        .entity_event(entity.entity_id, |target| {
            crate::plugin::api::events::player::player_toggle_entity_age_lock::PlayerToggleEntityAgeLockEvent {
                player: player.clone(),
                entity: target,
                item: stack.clone(),
                age_locked: !is_age_locked(),
                cancelled: false,
            }
        })
        .is_some_and(|event| event.cancelled)
    {
        return;
    }
    set_age_lock_data();
    stack.decrement_unless_creative(player.gamemode.load(), 1);
    let age_locked = is_age_locked();
    if age_locked {
        mob.get_mob_entity()
            .persistence_required
            .store(true, Relaxed);
    }
    if !entity.is_silent() {
        entity.world.load().play_sound(
            if age_locked {
                Sound::ItemGoldenDandelionUse
            } else {
                Sound::ItemGoldenDandelionUnuse
            },
            SoundCategory::Players,
            &entity.block_pos.load().0.to_f64().add_raw(0.5, 0.5, 0.5),
        );
    }
}

pub trait AgeableMob: Mob {
    fn get_ageable_data(&self) -> &AgeableData;

    fn get_baby_start_age(&self) -> i32 {
        BABY_START_AGE
    }

    fn is_baby(&self) -> bool {
        self.can_be_a_baby() && self.get_mob_entity().living_entity.is_baby()
    }

    fn set_baby(&self, baby: bool) {
        if self.can_be_a_baby() {
            self.set_age(if baby { self.get_baby_start_age() } else { 0 });
        }
    }

    fn get_age(&self) -> i32 {
        self.get_mob_entity().living_entity.entity.age.load(Relaxed)
    }

    fn set_age(&self, new_age: i32) {
        let mob = self.get_mob_entity();
        let entity = &mob.living_entity.entity;
        let old_age = entity.age.swap(new_age, Relaxed);

        if (old_age < 0 && new_age >= 0) || (old_age >= 0 && new_age < 0) {
            let is_baby = new_age < 0;
            entity.set_synced_data(tracked_data::ageable_mob::DATA_BABY_ID, is_baby);
            entity.refresh_dimensions();
            self.age_boundary_reached();
            // Full refresh, so growing up also clears the Bedrock baby flag and scale.
            let mut actor_data = entity.bedrock_metadata();
            if let Some(meta) = self.mob_metadata() {
                actor_data.merge(meta.to_bedrock_actor_data());
            }
            entity.send_bedrock_actor_data(&actor_data);
        }
    }

    fn age_boundary_reached(&self) {
        self.leave_too_small_boat();
    }

    /// Vanilla `AgeableMob.ageBoundaryReached`: a mob that grew up leaves a boat it no longer
    /// fits in.
    fn leave_too_small_boat(&self) {
        use pumpkin_data::tag::Taggable;
        let entity = self.get_entity();
        if self.is_baby() {
            return;
        }
        if let Some(vehicle) = entity.get_vehicle()
            && vehicle
                .get_entity()
                .entity_type
                .has_tag(&pumpkin_data::tag::EntityType::MINECRAFT_BOAT)
            && entity.width() >= vehicle.get_entity().width()
        {
            entity.stop_riding();
        }
    }

    fn default_should_spawn_baby(&self) -> bool {
        true
    }

    fn default_baby_spawn_chance(&self) -> f32 {
        DEFAULT_BABY_SPAWN_CHANCE
    }

    fn finalize_ageable_spawn(
        &self,
        group_data: Option<crate::entity::mob::spawn::SpawnGroupData>,
    ) -> Option<crate::entity::mob::spawn::SpawnGroupData> {
        use crate::entity::mob::spawn::SpawnGroupData;
        use rand::RngExt;

        let (group_size, should_spawn_baby, baby_spawn_chance) = match group_data {
            Some(SpawnGroupData::Ageable {
                group_size,
                should_spawn_baby,
                baby_spawn_chance,
            }) => (group_size, should_spawn_baby, baby_spawn_chance),
            _ => (
                0,
                self.default_should_spawn_baby(),
                self.default_baby_spawn_chance(),
            ),
        };
        if should_spawn_baby
            && group_size > 0
            && self.get_random().random::<f32>() <= baby_spawn_chance
        {
            self.set_baby(true);
        }
        self.get_mob_entity().finalize_spawn_base();
        Some(SpawnGroupData::Ageable {
            group_size: group_size + 1,
            should_spawn_baby,
            baby_spawn_chance,
        })
    }

    fn is_age_locked(&self) -> bool {
        self.get_ageable_data().age_locked.load(Relaxed)
    }

    fn set_age_locked(&self, locked: bool) {
        self.get_ageable_data().age_locked.store(locked, Relaxed);
        self.get_entity()
            .set_synced_data(tracked_data::ageable_mob::AGE_LOCKED, locked);
    }

    fn ageable_interact(
        &self,
        player: &std::sync::Arc<crate::entity::player::Player>,
        stack: &mut pumpkin_data::item_stack::ItemStack,
    ) -> bool {
        if !can_use_golden_dandelion(
            stack,
            self.is_baby(),
            self.get_ageable_data()
                .age_lock_particle_timer
                .load(Relaxed),
            self,
        ) {
            return false;
        }
        set_age_locked(
            self,
            || self.is_age_locked(),
            player,
            stack,
            || {
                self.set_age_locked(!self.is_age_locked());
                self.set_age(self.get_baby_start_age());
                self.get_ageable_data()
                    .age_lock_particle_timer
                    .store(AGE_LOCK_COOLDOWN_TICKS, Relaxed);
            },
        );
        true
    }

    fn tick_age_lock_particle_timer(&self) {
        let timer = &self.get_ageable_data().age_lock_particle_timer;
        timer.store(
            make_age_locked_particle(self.get_entity(), timer.load(Relaxed), self.is_age_locked()),
            Relaxed,
        );
    }

    fn can_age_up(&self) -> bool {
        self.is_baby() && !self.is_age_locked()
    }

    fn age_up(&self, seconds: i32, forced: bool) {
        let mut age = self.get_age();
        let old_age = age;
        age = age.wrapping_add(seconds.wrapping_mul(20));
        if age > 0 {
            age = 0;
        }

        let delta = age.wrapping_sub(old_age);
        self.set_age(age);

        let data = self.get_ageable_data();
        if forced {
            data.forced_age.fetch_add(delta, Relaxed);
            if data.forced_age_timer.load(Relaxed) == 0 {
                data.forced_age_timer.store(40, Relaxed);
            }
        }

        if self.get_age() == 0 {
            self.set_age(data.forced_age.load(Relaxed));
        }
    }

    fn write_ageable_nbt(&self, nbt: &mut pumpkin_nbt::compound::NbtCompound) {
        if self.can_be_a_baby() {
            nbt.put_int("Age", self.get_age());
            nbt.put_int(
                "ForcedAge",
                self.get_ageable_data().forced_age.load(Relaxed),
            );
            nbt.put_bool("AgeLocked", self.is_age_locked());
        }
    }

    fn read_ageable_nbt(&self, nbt: &pumpkin_nbt::compound::NbtCompound) {
        if self.can_be_a_baby() {
            self.set_age(nbt.get_int("Age").unwrap_or(0));
            self.get_ageable_data()
                .forced_age
                .store(nbt.get_int("ForcedAge").unwrap_or(0), Relaxed);
            self.set_age_locked(nbt.get_bool("AgeLocked").unwrap_or(false));
        }
    }

    fn can_be_a_baby(&self) -> bool {
        true
    }

    /// Vanilla `AgeableMob.aiStep`, after the living entity's own.
    fn ageable_ai_step(&self) {
        let forced_age_timer = &self.get_ageable_data().forced_age_timer;
        let timer = forced_age_timer.load(Relaxed);
        if timer > 0 {
            if timer % 4 == 0 {
                spawn_growth_particle(self.get_entity());
            }
            forced_age_timer.store(timer - 1, Relaxed);
        }
        if self.get_mob_entity().living_entity.is_alive() {
            if self.can_age_up() {
                self.set_age(self.get_age() + 1);
            } else if self.get_age() > 0 {
                self.set_age(self.get_age() - 1);
            }
        }
        self.tick_age_lock_particle_timer();
    }
}
