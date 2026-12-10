use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use pumpkin_data::BlockState;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::potion::Effect;
use pumpkin_data::sound::Sound;
use pumpkin_data::tag;
use pumpkin_data::world::WorldEvent;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::Difficulty;
use pumpkin_util::math::position::BlockPos;
use rand::RngExt;

use crate::entity::ai::behavior::hunting;
use crate::entity::ai::goal::ranged_attack::RangedAttackGoal;
use crate::entity::ai::goal::wander_around::WanderAroundGoal;
use crate::entity::ai::goal::zombie_attack::ZombieAttackGoal;
use crate::entity::ai::goal::{Controls, Goal};
use crate::entity::ai::pathfinder::node::PathType;
use crate::entity::mob::equipment::{self, RegionalDifficulty};
use crate::entity::mob::spawn::{EntitySpawnReason, SpawnGroupData};
use crate::entity::mob::zombie::{ZOMBIE_HUNTS, ZombieEntityBase};
use crate::entity::mob::{Mob, RangedAttackMob};
use crate::entity::projectile::ice_ball::IceBallEntity;
use crate::entity::{Entity, EntityBase};
use crate::world::World;

/// Vanilla `Frostbite.MELEE_ATTACK_TICKS`.
const MELEE_ATTACK_TICKS: i32 = 30;
/// Vanilla `Frostbite.FREEZING_TICKS_ON_MELEE`.
const FREEZING_TICKS_ON_MELEE: i32 = 60;
/// Vanilla `Frostbite.MAX_RANGED_ATTACK_DISTANCE`.
const MAX_RANGED_ATTACK_DISTANCE: f32 = 16.0;
/// Vanilla `RangedZombie.MELEE_MODE_DISTANCE_SQR` / `RANGED_MODE_DISTANCE_SQR`.
const MELEE_MODE_DISTANCE_SQR: f64 = 9.0;
const RANGED_MODE_DISTANCE_SQR: f64 = 25.0;
/// `Projectile.getTrajectoryCorrectionFactor`: gravity * 4 (ice ball gravity 0.03).
const ICE_BALL_TRAJECTORY_CORRECTION: f64 = 0.03 * 4.0;
const ICE_BALL_SHOOT_POWER: f64 = 1.6;
const ICE_BALL_EQUIP_CHANCE: f32 = 0.25;

/// Vanilla 26.4 `Frostbite` (a `RangedZombie`): throws ice balls from range and freezes
/// what it hits in melee.
pub struct FrostbiteEntity {
    entity: Arc<ZombieEntityBase>,
    is_ranged: AtomicBool,
}

impl FrostbiteEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let entity = ZombieEntityBase::with_behaviour_goals(entity, |_| {});
        {
            let mut navigator = entity
                .mob_entity
                .navigator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            navigator.set_pathfinding_malus(PathType::PowderSnow, 0.0);
            navigator.set_pathfinding_malus(PathType::DangerPowderSnow, 0.0);
        }
        let frostbite = Arc::new(Self {
            entity,
            is_ranged: AtomicBool::new(false),
        });
        let ranged: Weak<dyn RangedAttackMob> = {
            let ranged: Arc<dyn RangedAttackMob> = frostbite.clone();
            Arc::downgrade(&ranged)
        };

        let mob_entity = &frostbite.entity.mob_entity;
        let goal_selector = &mob_entity.goals_selector;
        let (min, max) = Self::ranged_attack_intervals(&frostbite.get_entity().world.load());
        goal_selector.add_goal(
            1,
            Box::new(RangedZombieRangedAttackGoal {
                ranged: RangedAttackGoal::new_with_range(
                    ranged,
                    1.0,
                    min,
                    max,
                    MAX_RANGED_ATTACK_DISTANCE,
                ),
            }),
        );
        // `RangedZombieMeleeAttackGoal(this, 1.0, false, MELEE_ATTACK_TICKS)`
        goal_selector.add_goal(
            2,
            ZombieAttackGoal::with_attack_interval(1.0, false, MELEE_ATTACK_TICKS),
        );
        goal_selector.add_goal(3, Box::new(WanderAroundGoal::new(1.0)));
        let target_selector = &mob_entity.target_selector;
        target_selector.add_goal(1, Box::new(ZombieEntityBase::revenge_goal()));
        hunting::apply(target_selector, mob_entity, ZOMBIE_HUNTS);

        frostbite
    }

    /// Vanilla `getRangedAttackIntervalMin` / `Max`.
    fn ranged_attack_intervals(world: &World) -> (i32, i32) {
        let (min, max) = match world.level_info.load().difficulty {
            Difficulty::Peaceful | Difficulty::Normal => (1.0, 2.0),
            Difficulty::Easy => (3.0, 3.0),
            Difficulty::Hard => (0.75, 1.5),
        };
        ((20.0f32 * min) as i32, (20.0f32 * max) as i32)
    }

    fn main_hand(&self) -> ItemStack {
        self.get_mob_entity()
            .living_entity
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&EquipmentSlot::MAIN_HAND)
    }

    /// Vanilla `RangedZombie.shouldDoRangedAttack`.
    fn should_do_ranged_attack(&self) -> bool {
        if self.main_hand().item != &Item::ICE_BALL {
            return false;
        }
        let Some(target) = self.get_mob_entity().get_target() else {
            return false;
        };
        if !target.get_entity().is_alive() {
            return false;
        }
        let distance_sqr = self
            .get_entity()
            .pos
            .load()
            .squared_distance_to_vec(&target.get_entity().pos.load());
        let max_range = f64::from(MAX_RANGED_ATTACK_DISTANCE);
        if distance_sqr > max_range * max_range {
            return false;
        }
        let range_threshold = if self.is_ranged.load(Ordering::Relaxed) {
            MELEE_MODE_DISTANCE_SQR
        } else {
            RANGED_MODE_DISTANCE_SQR
        };
        if distance_sqr >= range_threshold {
            return true;
        }
        if self.get_mob_entity().is_in_attack_range(target.as_ref()) {
            return false;
        }
        // The current path, else a new one, ends at the target's block without reaching it.
        let steered = self.get_mob_entity().steered();
        let mut navigator = steered.navigator();
        let target_block = target.get_entity().block_pos.load();
        let path = navigator.get_path().cloned().or_else(|| {
            navigator.create_path(
                &steered.mob_entity().living_entity,
                target.get_entity().pos.load(),
                0,
            )
        });
        path.is_some_and(|path| path.get_target() == target_block && !path.can_reach())
    }
}

impl RangedAttackMob for FrostbiteEntity {
    /// Vanilla `RangedZombie.performRangedAttack` and `Frostbite.performRangedAttack`.
    fn perform_ranged_attack(&self, target: &Arc<dyn EntityBase>, _power: f32) {
        let entity = self.get_entity();
        let world = entity.world.load_full();
        let ice_ball = IceBallEntity::new_shot(
            Entity::new(world.clone(), entity.get_eye_pos(), &EntityType::ICE_BALL),
            entity,
        );
        let target_entity = target.get_entity();
        let pos = entity.pos.load();
        let target_pos = target_entity.pos.load();
        let dx = target_pos.x - pos.x;
        let dy = (target_pos.y + f64::from(target_entity.entity_dimension.load().height) / 3.0)
            - ice_ball.get_entity().pos.load().y;
        let dz = target_pos.z - pos.z;
        let horizontal_distance = dx.hypot(dz);
        let difficulty = world.level_info.load().difficulty as i32;
        ice_ball.thrown.set_velocity(
            dx,
            horizontal_distance.mul_add(ICE_BALL_TRAJECTORY_CORRECTION, dy),
            dz,
            ICE_BALL_SHOOT_POWER,
            f64::from(14 - difficulty * 4),
        );
        world.spawn_entity(Arc::new(ice_ball));

        let pitch = 0.4 / self.get_random().random::<f32>().mul_add(0.4, 0.8);
        self.play_entity_sound(Sound::EntityFrostbiteThrow, 1.0, pitch);
        self.get_mob_entity().living_entity.swing_hand();
    }
}

impl Mob for FrostbiteEntity {
    crate::zombie_mob_hooks!(entity);

    fn wants_to_pick_up(&self, stack: &ItemStack) -> bool {
        super::wants_to_pick_up(self, stack)
    }

    fn can_replace_current_item(
        &self,
        new_item: &ItemStack,
        current_item: &ItemStack,
        slot: &EquipmentSlot,
    ) -> bool {
        equipment::can_replace_current_item(
            self.get_mob_entity(),
            self.get_preferred_weapon_type(),
            new_item,
            current_item,
            slot,
        )
    }

    fn get_preferred_weapon_type(&self) -> Option<&'static tag::Tag> {
        Some(&tag::Item::MINECRAFT_FROSTBITE_PREFERRED_WEAPONS)
    }

    fn get_ambient_sound(&self) -> Option<Sound> {
        Some(Sound::EntityFrostbiteAmbient)
    }

    fn mob_play_step_sound(&self, _pos: &BlockPos, _state: &BlockState) {
        self.play_entity_sound(Sound::EntityFrostbiteStep, 0.15, 1.0);
    }

    fn finalize_spawn(
        &self,
        world: &Arc<World>,
        reason: EntitySpawnReason,
        group_data: Option<SpawnGroupData>,
    ) -> Option<SpawnGroupData> {
        self.entity
            .finalize_zombie_spawn(self, world, reason, group_data)
    }

    /// Vanilla `Frostbite.doHurtTarget`: a landed hit freezes the target.
    fn do_hurt_target(&self, target: &dyn EntityBase) -> bool {
        if !self.entity.do_hurt_target(self, target) {
            return false;
        }
        if let Some(living) = target.get_living_entity() {
            living.add_effect_with_source(
                Effect {
                    effect_type: &StatusEffect::FREEZING,
                    duration: FREEZING_TICKS_ON_MELEE,
                    amplifier: 0,
                    ambient: false,
                    show_particles: true,
                    show_icon: true,
                    blend: false,
                },
                Some(self),
            );
        }
        true
    }

    /// Vanilla `Frostbite`: water turns it back into a zombie; it never converts by freezing.
    fn post_tick(&self) {
        self.entity.tick_drowning(
            self,
            &EntityType::ZOMBIE,
            WorldEvent::SoundFrostbiteToZombie,
        );
    }

    /// Vanilla `Frostbite.populateDefaultEquipmentSlots` (no zombie armour or weapons).
    fn populate_default_equipment_slots(
        &self,
        _world: &Arc<World>,
        _difficulty: &RegionalDifficulty,
    ) {
        if self.get_random().random::<f32>() > 1.0 - ICE_BALL_EQUIP_CHANCE {
            self.get_mob_entity().set_item_slot(
                &EquipmentSlot::MAIN_HAND,
                ItemStack::new(1, &Item::ICE_BALL),
            );
        }
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        self.entity.write_nbt(nbt);
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        self.entity.read_nbt(self, nbt);
    }
}

fn as_frostbite(mob: &dyn Mob) -> Option<&FrostbiteEntity> {
    mob.cast_any().downcast_ref::<FrostbiteEntity>()
}

/// Vanilla `RangedZombie.RangedZombieRangedAttackGoal`.
struct RangedZombieRangedAttackGoal {
    ranged: RangedAttackGoal,
}

impl Goal for RangedZombieRangedAttackGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        self.ranged.can_start(mob)
            && as_frostbite(mob).is_some_and(FrostbiteEntity::should_do_ranged_attack)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.ranged.should_continue(mob)
            && as_frostbite(mob).is_some_and(FrostbiteEntity::should_do_ranged_attack)
    }

    fn start(&mut self, mob: &dyn Mob) {
        // The intervals follow the current difficulty (`IntSupplier` in vanilla).
        let (min, max) = FrostbiteEntity::ranged_attack_intervals(&mob.get_entity().world.load());
        self.ranged.set_attack_intervals(min, max);
        self.ranged.start(mob);
        mob.get_mob_entity().set_attacking(true);
        if let Some(frostbite) = as_frostbite(mob) {
            frostbite.is_ranged.store(true, Ordering::Relaxed);
        }
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.ranged.stop(mob);
        mob.get_mob_entity().set_attacking(false);
        if let Some(frostbite) = as_frostbite(mob) {
            frostbite.is_ranged.store(false, Ordering::Relaxed);
        }
    }

    fn tick(&mut self, mob: &dyn Mob) {
        self.ranged.tick(mob);
    }

    fn should_run_every_tick(&self) -> bool {
        self.ranged.should_run_every_tick()
    }

    fn controls(&self) -> Controls {
        self.ranged.controls()
    }
}
