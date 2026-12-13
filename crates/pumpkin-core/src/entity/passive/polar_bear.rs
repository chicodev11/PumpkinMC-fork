use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, AtomicI32, Ordering},
};

use pumpkin_data::BlockState;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_util::math::position::BlockPos;

use crate::entity::ai::behavior::hunting::{self, Hunt};
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::{
    Entity, EntityBase,
    ageable::{AgeableData, AgeableMob},
    ai::goal::reset_universal_anger::ResetUniversalAngerGoal,
    ai::goal::{
        active_target::TargetCondition, escape_danger::EscapeDangerGoal,
        follow_parent::FollowParentGoal, look_around::RandomLookAroundGoal,
        look_at_entity::LookAtEntityGoal, melee_attack::MeleeAttackGoal,
        polar_bear_attack_players::PolarBearAttackPlayersGoal, revenge::RevengeGoal,
        swim::SwimGoal, wander_around::WanderAroundGoal,
    },
    mob::{
        Mob, MobEntity,
        neutral::{NeutralData, NeutralMob},
    },
    passive::animal::Animal,
    player::Player,
};

fn is_baby(mob: &dyn Mob) -> bool {
    mob.as_ageable().is_some_and(AgeableMob::is_baby)
}

/// Vanilla's target goals 3 and 4, in that order: players it is angry at, then foxes.
const POLAR_BEAR_HUNTS: &[Hunt] = &[
    Hunt::new(3, TargetMatch::Type(&EntityType::PLAYER), true).when(TargetCondition::AngryAt),
    Hunt::new(4, TargetMatch::Type(&EntityType::FOX), true).when(TargetCondition::Adult),
];

pub struct PolarBearEntity {
    pub mob_entity: MobEntity,
    pub ageable_data: AgeableData,
    pub neutral_data: NeutralData,
    pub standing: AtomicBool,
    /// Vanilla `PolarBear.warningSoundTicks`.
    warning_sound_ticks: AtomicI32,
}

impl PolarBearEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let polar_bear = Self {
            mob_entity,
            ageable_data: AgeableData::default(),
            neutral_data: NeutralData::default(),
            standing: AtomicBool::new(false),
            warning_sound_ticks: AtomicI32::new(0),
        };
        let mob_arc = Arc::new(polar_bear);
        let mob_weak: Weak<dyn Mob> = {
            let mob_arc: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_arc)
        };

        {
            let goal_selector = &mob_arc.mob_entity.goals_selector;

            goal_selector.add_goal(0, Box::new(SwimGoal::default()));
            // Vanilla `PolarBearMeleeAttackGoal`.
            goal_selector.add_goal(
                1,
                Box::new(
                    MeleeAttackGoal::new(1.25, true)
                        .checking(polar_bear_check_and_perform_attack, polar_bear_stop_attack),
                ),
            );
            // Vanilla: cubs flee from `panic_causes`, adults only from the environmental ones.
            goal_selector.add_goal(
                1,
                EscapeDangerGoal::new(2.0).with_panic_tag(|bear| {
                    if is_baby(bear) {
                        &pumpkin_data::tag::DamageType::MINECRAFT_PANIC_CAUSES
                    } else {
                        &pumpkin_data::tag::DamageType::MINECRAFT_PANIC_ENVIRONMENTAL_CAUSES
                    }
                }),
            );
            goal_selector.add_goal(4, Box::new(FollowParentGoal::new(1.25)));
            goal_selector.add_goal(5, Box::new(WanderAroundGoal::new(1.0)));
            goal_selector.add_goal(
                6,
                LookAtEntityGoal::with_default(mob_weak, &EntityType::PLAYER, 6.0),
            );
            goal_selector.add_goal(7, Box::new(RandomLookAroundGoal::default()));
        };

        {
            let target_selector = &mob_arc.mob_entity.target_selector;

            target_selector.add_goal(
                1,
                Box::new(
                    RevengeGoal::new(true)
                        .raising_alarm_when(is_baby)
                        .alerting_only(|other| !is_baby(other)),
                ),
            );
            target_selector.add_goal(2, PolarBearAttackPlayersGoal::new(&mob_arc.mob_entity));
            // Goals start in the order they were added, so the reset comes last as in vanilla.
            hunting::apply(target_selector, &mob_arc.mob_entity, POLAR_BEAR_HUNTS);
            target_selector.add_goal(5, ResetUniversalAngerGoal::new(false));
        };

        mob_arc
    }

    #[must_use]
    pub fn is_standing(&self) -> bool {
        self.standing.load(Ordering::Relaxed)
    }

    /// Vanilla `PolarBear.playWarningSound`: at most once every 40 ticks.
    fn play_warning_sound(&self) {
        if self.warning_sound_ticks.load(Ordering::Relaxed) <= 0 {
            let pitch = self.mob_entity.living_entity.get_pitch();
            self.play_entity_sound(Sound::EntityPolarBearWarning, 1.0, pitch);
            self.warning_sound_ticks.store(40, Ordering::Relaxed);
        }
    }

    pub fn set_standing(&self, standing: bool) {
        self.standing.store(standing, Ordering::Relaxed);
        let entity = self.get_entity();
        entity.set_synced_data(
            pumpkin_data::tracked_data::polar_bear::DATA_STANDING_ID,
            standing,
        );
    }
}

/// Vanilla `PolarBearMeleeAttackGoal.checkAndPerformAttack`: no swing; a target just out of
/// reach makes the bear rear up and warn when the attack is 10 ticks away.
fn polar_bear_check_and_perform_attack(
    mob: &dyn Mob,
    target: &dyn EntityBase,
    cooldown: &mut i32,
    max_cooldown: i32,
) {
    let Some(bear) = mob.cast_any().downcast_ref::<PolarBearEntity>() else {
        return;
    };
    if *cooldown <= 0
        && mob.is_in_attack_range(target)
        && mob.has_line_of_sight(target.get_entity())
    {
        *cooldown = max_cooldown;
        mob.do_hurt_target(target);
        bear.set_standing(false);
        return;
    }
    let reach = f64::from(target.get_entity().entity_dimension.load().width + 3.0);
    let distance_sq = mob
        .get_entity()
        .pos
        .load()
        .squared_distance_to_vec(&target.get_entity().pos.load());
    if distance_sq < (reach * reach) {
        if *cooldown <= 0 {
            bear.set_standing(false);
            *cooldown = max_cooldown;
        }
        if *cooldown <= 10 {
            bear.set_standing(true);
            bear.play_warning_sound();
        }
    } else {
        *cooldown = max_cooldown;
        bear.set_standing(false);
    }
}

/// Vanilla `PolarBearMeleeAttackGoal.stop`.
fn polar_bear_stop_attack(mob: &dyn Mob) {
    if let Some(bear) = mob.cast_any().downcast_ref::<PolarBearEntity>() {
        bear.set_standing(false);
    }
}

impl AgeableMob for PolarBearEntity {
    fn get_ageable_data(&self) -> &AgeableData {
        &self.ageable_data
    }

    fn default_baby_spawn_chance(&self) -> f32 {
        crate::entity::ageable::POLAR_BEAR_BABY_SPAWN_CHANCE
    }
}

impl Animal for PolarBearEntity {
    fn is_food(&self, _item_stack: &ItemStack) -> bool {
        false
    }
}

impl NeutralMob for PolarBearEntity {
    fn get_neutral_data(&self) -> &NeutralData {
        &self.neutral_data
    }
}

impl Mob for PolarBearEntity {
    fn get_ambient_sound(&self) -> Option<pumpkin_data::sound::Sound> {
        Some(if is_baby(self) {
            pumpkin_data::sound::Sound::EntityPolarBearAmbientBaby
        } else {
            pumpkin_data::sound::Sound::EntityPolarBearAmbient
        })
    }

    fn mob_play_step_sound(&self, _pos: &BlockPos, _state: &BlockState) {
        self.play_entity_sound(Sound::EntityPolarBearStep, 0.15, 1.0);
    }

    /// Vanilla `PolarBear.tick`: the warning sound cooldown.
    fn mob_tick(&self, _caller: &dyn EntityBase) {
        let ticks = self.warning_sound_ticks.load(Ordering::Relaxed);
        if ticks > 0 {
            self.warning_sound_ticks.store(ticks - 1, Ordering::Relaxed);
        }
    }

    fn as_ageable(&self) -> Option<&dyn AgeableMob> {
        Some(self)
    }

    fn as_animal(&self) -> Option<&dyn Animal> {
        Some(self)
    }

    fn as_neutral(&self) -> Option<&dyn NeutralMob> {
        Some(self)
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.mob_entity
    }

    fn mob_init_data_tracker(&self) {
        let entity = self.get_entity();
        let is_baby = entity.age.load(Ordering::Relaxed) < 0;
        if is_baby {
            entity.set_synced_data(pumpkin_data::tracked_data::polar_bear::DATA_BABY_ID, true);
        }
        entity.set_synced_data(
            pumpkin_data::tracked_data::polar_bear::DATA_STANDING_ID,
            self.is_standing(),
        );
    }

    fn mob_interact(&self, player: &Arc<Player>, item_stack: &mut ItemStack) -> bool {
        self.animal_interact(player, item_stack)
    }
}
