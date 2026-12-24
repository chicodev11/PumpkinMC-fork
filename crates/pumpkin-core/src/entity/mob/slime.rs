use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use pumpkin_data::attributes::Attributes;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::Sound;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::Difficulty;
use pumpkin_util::math::boundingbox::EntityDimensions;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use crate::enchantment::EnchantmentHelper;
use crate::entity::ai::behavior::hunting::{self, Hunt};
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::custom_sound::CustomSound;
use crate::entity::{
    Entity, EntityBase,
    ai::goal::{Goal, to_goal_ticks},
    mob::{
        Mob, MobEntity, conversion,
        cube_mob::{
            CubeMob, CubeMobData, CubeMobFloatGoal, CubeMobKeepOnJumpingGoal, CubeMobMoveControl,
            CubeMobRandomDirectionGoal,
        },
        equipment::RegionalDifficulty,
        spawn::{EntitySpawnReason, SpawnGroupData},
    },
};
use crate::world::World;
use pumpkin_util::random::RandomImpl;
use rand::RngExt;

const PASSENGER_SINK_PER_SIZE: f64 = 0.015_625;

const SLIME_HUNTS: &[Hunt] = &[
    Hunt::new(1, TargetMatch::Type(&EntityType::PLAYER), true)
        .matching(hunting::within_four_blocks_height),
    Hunt::new(3, TargetMatch::Type(&EntityType::IRON_GOLEM), true),
];

/// A slime or a magma cube.
pub struct SlimeEntity {
    entity: Arc<MobEntity>,
    cube: CubeMobData,
}

impl SlimeEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let slime = Self {
            entity: Arc::new(mob_entity),
            cube: CubeMobData::default(),
        };
        let mob_arc = Arc::new(slime);
        let weak = {
            let cube: Arc<dyn CubeMob> = mob_arc.clone();
            Arc::downgrade(&cube)
        };

        {
            let mut move_control = mob_arc
                .entity
                .move_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *move_control = Box::new(CubeMobMoveControl::new(weak.clone()));

            let goal_selector = &mob_arc.entity.goals_selector;
            let target_selector = &mob_arc.entity.target_selector;

            goal_selector.add_goal(1, Box::new(CubeMobFloatGoal::new(weak.clone())));
            goal_selector.add_goal(2, Box::new(SlimeAttackGoal::new(Arc::downgrade(&mob_arc))));
            goal_selector.add_goal(3, Box::new(CubeMobRandomDirectionGoal::new(weak.clone())));
            goal_selector.add_goal(5, Box::new(CubeMobKeepOnJumpingGoal::new(weak)));

            hunting::apply(target_selector, &mob_arc.entity, SLIME_HUNTS);
        };

        mob_arc.set_size(1, true);

        mob_arc
    }

    fn is_magma(&self) -> bool {
        self.get_entity().entity_type == &EntityType::MAGMA_CUBE
    }

    /// Vanilla `AbstractCubeMob.setSpawnSize`.
    fn set_spawn_size(&self, special_multiplier: f32) {
        let mut rng = self.get_random();
        let mut size_scale = rng.random_range(0..3);
        if size_scale < 2 && rng.random::<f32>() < 0.5 * special_multiplier {
            size_scale += 1;
        }
        self.set_size(1 << size_scale, true);
    }

    pub fn set_size(&self, size: i32, update_health: bool) {
        let actual_size = size.clamp(1, 127);
        let entity = &self.entity.living_entity.entity;
        entity.data.store(actual_size, Ordering::Relaxed);

        // Update attributes
        {
            let mut attributes = self
                .entity
                .living_entity
                .attributes
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(health) = attributes.get_mut(&Attributes::MAX_HEALTH.id) {
                health.base_value = (actual_size * actual_size) as f64;
                health.dirty.store(true, Ordering::Relaxed);
            }
            if let Some(speed) = attributes.get_mut(&Attributes::MOVEMENT_SPEED.id) {
                speed.base_value = (0.2 + 0.1 * actual_size as f32) as f64;
                speed.dirty.store(true, Ordering::Relaxed);
            }
            if let Some(damage) = attributes.get_mut(&Attributes::ATTACK_DAMAGE.id) {
                damage.base_value = actual_size as f64;
                damage.dirty.store(true, Ordering::Relaxed);
            }
            if self.is_magma()
                && let Some(armor) = attributes.get_mut(&Attributes::ARMOR.id)
            {
                armor.base_value = f64::from(size * 3);
                armor.dirty.store(true, Ordering::Relaxed);
            }
        }

        if update_health {
            let max_health = self
                .entity
                .living_entity
                .get_attribute_value(&Attributes::MAX_HEALTH) as f32;
            self.entity.living_entity.set_health(max_health);
        }

        // Refresh dimensions
        let scaled_dimensions = EntityDimensions {
            width: entity.entity_type.dimension[0] * actual_size as f32,
            height: entity.entity_type.dimension[1] * actual_size as f32,
            eye_height: entity.entity_type.eye_height * actual_size as f32,
        };
        entity.set_default_dimensions(scaled_dimensions);

        entity.set_synced_data(pumpkin_data::tracked_data::slime::ID_SIZE, actual_size);
        if let Some(meta) = self.mob_metadata() {
            entity.send_bedrock_actor_data(&meta.to_bedrock_actor_data());
        }
    }

    /// Vanilla `AbstractCubeMob.canDealDamage`; even tiny magma cubes hurt.
    fn can_deal_damage(&self) -> bool {
        (self.is_magma() || !self.is_tiny()) && !self.entity.is_no_ai()
    }

    /// Vanilla `AbstractCubeMob.dealDamage`: touching isn't enough, the target must be in
    /// melee range and in sight.
    fn deal_damage(&self, target: &dyn EntityBase) {
        let entity = self.get_entity();
        if !entity.is_alive()
            || !(self as &dyn EntityBase).do_teams_allow_damage(target)
            || !self.entity.is_in_attack_range(target)
            || !entity.has_line_of_sight(target.get_entity())
        {
            return;
        }
        let living = &self.entity.living_entity;
        let damage = living.get_attribute_value(&Attributes::ATTACK_DAMAGE) as f32
            + if self.is_magma() { 2.0 } else { 0.0 };
        if target.damage_with_context(
            target,
            damage,
            DamageType::MOB_ATTACK,
            None,
            Some(self),
            Some(self),
        ) {
            let pitch = {
                let mut rng = self.get_random();
                (rng.random::<f32>() - rng.random::<f32>()).mul_add(0.2, 1.0)
            };
            self.play_entity_sound(Sound::EntitySlimeAttack, 1.0, pitch);
            EnchantmentHelper::do_post_attack_effects(
                target,
                Some(self),
                self,
                DamageType::MOB_ATTACK,
            );
        }
    }

    pub fn get_size(&self) -> i32 {
        CubeMob::get_size(self)
    }

    pub fn is_tiny(&self) -> bool {
        CubeMob::is_tiny(self)
    }

    pub fn check_slime_spawn_rules(
        entity_type: &'static EntityType,
        world: &World,
        pos: &BlockPos,
        reason: EntitySpawnReason,
    ) -> bool {
        use pumpkin_data::tag::Taggable;
        if world.level_info.load().difficulty == Difficulty::Peaceful {
            return false;
        }
        if reason.is_spawner() {
            return MobEntity::check_mob_spawn_rules(entity_type, world, pos, reason);
        }

        // Vanilla surface spawning: swamps between y 50 and 70, more often near full moon
        // (`gameplay/surface_slime_spawn_chance`) and only in the dark.
        if world
            .get_biome(pos)
            .has_tag(&pumpkin_data::tag::WorldgenBiome::MINECRAFT_ALLOWS_SURFACE_SLIME_SPAWNS)
            && pos.0.y > 50
            && pos.0.y < 70
        {
            let chance = world.surface_slime_spawn_chance(pos);
            let mut rng = rand::rng();
            if rng.random::<f32>() < chance
                && i32::from(world.get_max_local_raw_brightness(pos)) <= rng.random_range(0..8)
            {
                return MobEntity::check_mob_spawn_rules(entity_type, world, pos, reason);
            }
        }

        // Slime Chunk Spawning
        let chunk_pos = pos.chunk_position();
        let world_seed = world.level.seed.0;
        let slime_seed = pumpkin_util::random::seed_slime_chunk(
            chunk_pos.x,
            chunk_pos.y,
            world_seed,
            987_234_911,
        );
        let mut slime_rand = pumpkin_util::random::legacy_rand::LegacyRand::from_seed(slime_seed);

        let mut rng = rand::rng();
        if rng.random_range(0..10) == 0 && slime_rand.next_bounded_i32(10) == 0 && pos.0.y < 40 {
            return MobEntity::check_mob_spawn_rules(entity_type, world, pos, reason);
        }

        false
    }
}

impl CubeMob for SlimeEntity {
    fn cube_data(&self) -> &CubeMobData {
        &self.cube
    }

    /// Vanilla `Slime.getJumpSound` / `MagmaCube.getJumpSound`.
    fn get_jump_sound(&self) -> Sound {
        let magma = self.is_magma();
        match (magma, self.is_tiny()) {
            // `MagmaCube.getJumpSound` has no small variant.
            (true, _) => Sound::EntityMagmaCubeJump,
            (false, true) => Sound::EntitySlimeJumpSmall,
            (false, false) => Sound::EntitySlimeJump,
        }
    }

    /// Vanilla `Slime.getSquishSound` / `MagmaCube.getSquishSound`.
    fn get_squish_sound(&self) -> Sound {
        let magma = self.is_magma();
        match (magma, self.is_tiny()) {
            (true, true) => Sound::EntityMagmaCubeSquishSmall,
            (true, false) => Sound::EntityMagmaCubeSquish,
            (false, true) => Sound::EntitySlimeSquishSmall,
            (false, false) => Sound::EntitySlimeSquish,
        }
    }

    fn get_jump_delay(&self) -> i32 {
        let delay = self.get_random().random_range(10..30);
        if self.is_magma() { delay * 4 } else { delay }
    }
}

impl CustomSound for SlimeEntity {
    fn sound_volume(&self) -> f32 {
        CubeMob::get_sound_volume(self)
    }

    fn death_sound(&self) -> Option<Sound> {
        Some(match (self.is_magma(), self.is_tiny()) {
            (true, true) => Sound::EntityMagmaCubeDeathSmall,
            (true, false) => Sound::EntityMagmaCubeDeath,
            (false, true) => Sound::EntitySlimeDeathSmall,
            (false, false) => Sound::EntitySlimeDeath,
        })
    }

    fn hurt_sound(&self) -> Option<Sound> {
        Some(match (self.is_magma(), self.is_tiny()) {
            (true, true) => Sound::EntityMagmaCubeHurtSmall,
            (true, false) => Sound::EntityMagmaCubeHurt,
            (false, true) => Sound::EntitySlimeHurtSmall,
            (false, false) => Sound::EntitySlimeHurt,
        })
    }
}

impl Mob for SlimeEntity {
    fn xp_reward(&self) -> u32 {
        u32::try_from(self.get_size()).unwrap_or(0)
    }

    fn as_custom_sound(&self) -> Option<&dyn crate::entity::custom_sound::CustomSound> {
        Some(self)
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        nbt.put_int("Size", self.get_size() - 1);
        nbt.put_bool(
            "wasOnGround",
            self.cube.was_on_ground.load(Ordering::Relaxed),
        );
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        self.set_size(nbt.get_int("Size").unwrap_or(0) + 1, false);
        self.cube.was_on_ground.store(
            nbt.get_bool("wasOnGround").unwrap_or(false),
            Ordering::Relaxed,
        );
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.entity
    }

    fn mob_passenger_attachment_point(
        &self,
        _passenger: &dyn EntityBase,
        _index: usize,
    ) -> Option<Vector3<f64>> {
        let living = &self.entity.living_entity;
        let scale = living.get_attribute_value(&Attributes::SCALE);
        Some(Vector3::new(
            0.0,
            f64::from(living.entity.height())
                - PASSENGER_SINK_PER_SIZE * f64::from(self.get_size()) * scale,
            0.0,
        ))
    }

    fn mob_metadata(&self) -> Option<crate::entity::mob::MobMetadata> {
        Some(crate::entity::mob::MobMetadata::new().slime_size(self.get_size()))
    }

    fn get_max_look_pitch_change(&self) -> f32 {
        0.0
    }

    fn post_tick(&self) {
        crate::entity::mob::cube_mob::tick_cube_mob(self);
    }

    fn mob_receives_player_touch(&self) -> bool {
        true
    }

    fn mob_player_collision(&self, player: &Arc<crate::entity::player::Player>) {
        if self.can_deal_damage() {
            self.deal_damage(player.as_ref());
        }
    }

    fn do_push(&self, entity: &Arc<dyn EntityBase>) {
        if entity.get_entity().entity_type == &EntityType::IRON_GOLEM && self.can_deal_damage() {
            self.deal_damage(entity.as_ref());
        }
    }

    fn finalize_spawn(
        &self,
        world: &Arc<World>,
        _reason: EntitySpawnReason,
        group_data: Option<SpawnGroupData>,
    ) -> Option<SpawnGroupData> {
        let data = self.finalize_spawn_super(group_data);
        let difficulty = RegionalDifficulty::at(world, self.get_entity().pos.load());
        self.set_spawn_size(difficulty.special_multiplier);
        data
    }

    /// Vanilla `AbstractCubeMob.jumpFromGround`: straight up, whatever the speed was.
    fn on_jump_from_ground(&self) {
        let living = &self.entity.living_entity;
        let boost = if self.is_magma() {
            f64::from(self.get_size()) * 0.1
        } else {
            0.0
        };
        let mut velocity = living.entity.velocity.load();
        velocity.y = living.get_jump_velocity(1.0) + boost;
        living.entity.velocity.store(velocity);
        living.entity.velocity_dirty.store(true, Ordering::SeqCst);
    }

    fn lava_jump_velocity(&self) -> Option<f64> {
        self.is_magma()
            .then(|| f64::from(self.get_size()).mul_add(0.05, 0.22))
    }

    /// Vanilla `AbstractCubeMob.remove`: a dead cube splits when its body disappears.
    fn on_removed(&self) {
        let living = &self.entity.living_entity;
        let entity = &living.entity;
        let size = self.get_size();
        if size <= 1 || living.health.load() > 0.0 {
            return;
        }
        // Bukkit `SlimeSplitEvent`: plugins may cancel the split or change the count.
        let mut event = crate::plugin::api::events::entity::slime_split::SlimeSplitEvent {
            entity_id: entity.entity_id,
            count: 2 + self.get_random().random_range(0..3),
            cancelled: false,
        };
        if entity.world.load_full().fire_plugin_event(&mut event) {
            return;
        }
        let pos = entity.pos.load();
        let xz_offset = entity.entity_dimension.load().width / 2.0;
        for i in 0..event.count.max(0) {
            let xd = ((i % 2) as f32 - 0.5) * xz_offset;
            let zd = ((i / 2) as f32 - 0.5) * xz_offset;
            let yaw = self.get_random().random_range(0.0..360.0);
            conversion::split_on_death(self, entity.entity_type, |child| {
                let Some(child) = child.cast_any().downcast_ref::<Self>() else {
                    return;
                };
                child.set_size(size / 2, true);
                let child_entity = child.get_entity();
                child_entity.set_pos(Vector3::new(
                    pos.x + f64::from(xd),
                    pos.y + 0.5,
                    pos.z + f64::from(zd),
                ));
                child_entity.set_rotation(yaw, 0.0);
            });
        }
    }
}

pub struct SlimeAttackGoal {
    slime: Weak<SlimeEntity>,
    grow_tired_timer: i32,
}

impl SlimeAttackGoal {
    #[must_use]
    pub const fn new(slime: Weak<SlimeEntity>) -> Self {
        Self {
            slime,
            grow_tired_timer: 0,
        }
    }
}

impl Goal for SlimeAttackGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        // Paper `SlimeTargetLivingEntityEvent`
        let Some(target) = mob.get_mob_entity().get_target() else {
            return false;
        };
        if !mob.can_attack(target.as_ref()) {
            return false;
        }
        let entity = &mob.get_mob_entity().living_entity.entity;
        !entity
            .world
            .load()
            .entity_event(entity.entity_id, |slime| {
                crate::plugin::api::events::entity::slime_target_living_entity::SlimeTargetLivingEntityEvent {
                    slime,
                    target: target.clone(),
                    cancelled: false,
                }
            })
            .is_some_and(|event| event.cancelled)
    }

    fn start(&mut self, _mob: &dyn Mob) {
        self.grow_tired_timer = to_goal_ticks(300);
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        if !mob
            .get_mob_entity()
            .get_target()
            .is_some_and(|target| mob.can_attack(target.as_ref()))
        {
            return false;
        }
        self.grow_tired_timer -= 1;
        self.grow_tired_timer > 0
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        let Some(slime) = self.slime.upgrade() else {
            return;
        };
        if let Some(target) = slime.entity.get_target() {
            slime.entity.look_at_entity(target.as_ref(), 10.0, 10.0);
        }
        let data = slime.cube_data();
        data.target_yaw.store(slime.get_entity().yaw.load());
        data.is_aggressive
            .store(slime.can_deal_damage(), Ordering::Relaxed);
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> crate::entity::ai::goal::Controls {
        crate::entity::ai::goal::Controls::LOOK
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::ai::test_support::world;

    #[tokio::test]
    async fn zero_speed_requests_are_consumed_as_movement_operations()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let slime = SlimeEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::SLIME,
        ));
        let living = &slime.entity.living_entity;
        living.entity.on_ground.store(true, Ordering::Relaxed);
        slime.cube.jump_delay.store(10, Ordering::Relaxed);
        slime.entity.set_speed(0.5);
        let (speed, delay, pending) = {
            let mut control = slime
                .entity
                .move_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            control.set_wanted_position(0.0, 64.0, 8.0, 0.0);
            control.tick(&*slime);
            (
                living.get_speed(),
                slime.cube.jump_delay.load(Ordering::Relaxed),
                control.has_wanted(),
            )
        };
        slime.entity.set_speed(0.5);
        let waiting_speed = {
            let mut control = slime
                .entity
                .move_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            control.tick(&*slime);
            living.get_speed()
        };
        world.level.shutdown().await;
        assert_eq!((speed, delay, pending), (0.0, 9, false));
        assert_eq!(waiting_speed, 0.5);
        assert_eq!(living.movement_input.load().z, 0.0);
        Ok(())
    }
}
