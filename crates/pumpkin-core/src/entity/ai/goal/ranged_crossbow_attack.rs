use std::sync::Arc;

use rand::RngExt;

use crate::entity::EntityBase;
use crate::entity::ai::goal::{Controls, Goal};
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::mob::Mob;
use crate::item::items::crossbow::CrossbowItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CrossbowState {
    Uncharged,
    Charging,
    Charged,
    ReadyToAttack,
}

/// Vanilla `RangedCrossbowAttackGoal` (pillagers). The crossbow state outlives a stopped goal.
pub struct RangedCrossbowAttackGoal {
    speed: f64,
    squared_range: f64,
    state: CrossbowState,
    see_time: i32,
    attack_delay: i32,
    update_path_delay: i32,
}

impl RangedCrossbowAttackGoal {
    #[must_use]
    pub fn new(speed: f64, range: f32) -> Self {
        Self {
            speed,
            squared_range: f64::from(range * range),
            state: CrossbowState::Uncharged,
            see_time: 0,
            attack_delay: 0,
            update_path_delay: 0,
        }
    }

    fn tick_movement(&mut self, mob: &dyn Mob, target: &Arc<dyn EntityBase>, needs_to_move: bool) {
        if !needs_to_move {
            self.update_path_delay = 0;
            mob.get_mob_entity().steered().navigator().stop();
            return;
        }
        self.update_path_delay -= 1;
        if self.update_path_delay <= 0 {
            let speed = if self.state == CrossbowState::Uncharged {
                self.speed
            } else {
                self.speed * 0.5
            };
            mob.get_mob_entity()
                .steered()
                .navigator()
                .set_progress(NavigatorGoal {
                    current_progress: mob.get_entity().pos.load(),
                    destination: target.get_entity().pos.load(),
                    speed,
                });
            self.update_path_delay = mob.get_random().random_range(20..=40);
        }
    }
}

impl Goal for RangedCrossbowAttackGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let mob_entity = mob.get_mob_entity();
        mob_entity
            .get_target()
            .is_some_and(|target| target.get_entity().is_alive())
            && CrossbowItem::is_held_by(&mob_entity.living_entity)
    }

    fn stop(&mut self, mob: &dyn Mob) {
        let mob_entity = mob.get_mob_entity();
        mob_entity.set_attacking(false);
        mob_entity.set_target(None);
        self.see_time = 0;
        let in_use = mob_entity
            .living_entity
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some();
        if in_use {
            mob_entity.living_entity.clear_active_hand();
            if let Some(crossbow_mob) = mob.as_crossbow_attack_mob() {
                crossbow_mob.set_charging_crossbow(false);
            }
        }
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let Some(target) = mob.get_mob_entity().get_target() else {
            return;
        };

        let has_line_of_sight = mob.has_line_of_sight(target.get_entity());
        if has_line_of_sight != (self.see_time > 0) {
            self.see_time = 0;
        }
        if has_line_of_sight {
            self.see_time += 1;
        } else {
            self.see_time -= 1;
        }

        let distance_sq = mob
            .get_entity()
            .pos
            .load()
            .squared_distance_to_vec(&target.get_entity().pos.load());
        let needs_to_move =
            (distance_sq > self.squared_range || self.see_time < 5) && self.attack_delay == 0;
        self.tick_movement(mob, &target, needs_to_move);

        mob.get_mob_entity()
            .look_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .look_at_entity_with_range(&target, 30.0, 30.0);

        match self.state {
            CrossbowState::Uncharged => {
                if !needs_to_move {
                    CrossbowItem::start_charging(mob);
                    self.state = CrossbowState::Charging;
                }
            }
            CrossbowState::Charging => match CrossbowItem::tick_charging(mob) {
                None => self.state = CrossbowState::Uncharged,
                Some(false) => {}
                Some(true) => {
                    self.state = CrossbowState::Charged;
                    self.attack_delay = 20 + mob.get_random().random_range(0..20);
                }
            },
            CrossbowState::Charged => {
                self.attack_delay -= 1;
                if self.attack_delay == 0 {
                    self.state = CrossbowState::ReadyToAttack;
                }
            }
            CrossbowState::ReadyToAttack => {
                if has_line_of_sight {
                    CrossbowItem::perform_mob_attack(mob, target.get_entity());
                    self.state = CrossbowState::Uncharged;
                }
            }
        }
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::LOOK
    }
}
