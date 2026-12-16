use std::sync::Arc;

use rand::RngExt;

use crate::entity::EntityBase;
use crate::entity::mob::Mob;
use crate::item::items::crossbow::CrossbowItem;

use super::super::BrainTick;
use super::super::memory::position_tracker::{EntityTracker, PositionTracker};
use super::super::memory::{MemoryModuleId, MemoryStatus, types};
use super::timed::Behavior;
use super::utils::{can_see, is_within_attack_range};

const TIMEOUT: i32 = 1200;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CrossbowState {
    Uncharged,
    Charging,
    Charged,
    ReadyToAttack,
}

pub struct CrossbowAttack {
    conditions: [(MemoryModuleId, MemoryStatus); 1],
    attack_delay: i32,
    crossbow_state: CrossbowState,
}

impl Default for CrossbowAttack {
    fn default() -> Self {
        Self::new()
    }
}

impl CrossbowAttack {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            conditions: [(types::ATTACK_TARGET.id(), MemoryStatus::ValuePresent)],
            attack_delay: 0,
            crossbow_state: CrossbowState::Uncharged,
        }
    }

    fn able_to_attack(tick: &BrainTick<'_>) -> bool {
        let ctx = tick.visibility();
        let Some(target) = ctx.state.get(types::ATTACK_TARGET) else {
            return false;
        };
        is_holding_crossbow(ctx.mob)
            && can_see(&ctx, target.as_ref())
            && is_within_attack_range(ctx.mob, target.as_ref(), 0)
    }

    fn crossbow_attack(&mut self, tick: &BrainTick<'_>, target: &Arc<dyn EntityBase>) {
        match self.crossbow_state {
            CrossbowState::Uncharged => {
                CrossbowItem::start_charging(tick.mob);
                self.crossbow_state = CrossbowState::Charging;
            }
            CrossbowState::Charging => match CrossbowItem::tick_charging(tick.mob) {
                None => self.crossbow_state = CrossbowState::Uncharged,
                Some(false) => {}
                Some(true) => {
                    self.crossbow_state = CrossbowState::Charged;
                    self.attack_delay = 20 + tick.mob.get_random().random_range(0..20);
                }
            },
            CrossbowState::Charged => {
                self.attack_delay -= 1;
                if self.attack_delay == 0 {
                    self.crossbow_state = CrossbowState::ReadyToAttack;
                }
            }
            CrossbowState::ReadyToAttack => {
                CrossbowItem::perform_mob_attack(tick.mob, target.get_entity());
                self.crossbow_state = CrossbowState::Uncharged;
            }
        }
    }
}

impl Behavior for CrossbowAttack {
    fn entry_conditions(&self) -> &[(MemoryModuleId, MemoryStatus)] {
        &self.conditions
    }

    fn min_duration(&self) -> i32 {
        TIMEOUT
    }

    fn max_duration(&self) -> i32 {
        TIMEOUT
    }

    fn check_extra_start_conditions(&mut self, tick: &mut BrainTick<'_>) -> bool {
        Self::able_to_attack(tick)
    }

    fn can_still_use(&mut self, tick: &mut BrainTick<'_>) -> bool {
        tick.state.has_memory_value(types::ATTACK_TARGET.id()) && Self::able_to_attack(tick)
    }

    fn tick(&mut self, tick: &mut BrainTick<'_>) {
        let Some(target) = tick.state.get(types::ATTACK_TARGET).cloned() else {
            return;
        };
        tick.state.set(
            types::LOOK_TARGET,
            Arc::new(EntityTracker::new(Arc::clone(&target), true)) as Arc<dyn PositionTracker>,
        );
        self.crossbow_attack(tick, &target);
    }

    fn stop(&mut self, tick: &mut BrainTick<'_>) {
        if is_using_item(tick.mob) {
            tick.mob.get_mob_entity().living_entity.clear_active_hand();
        }
        if is_holding_crossbow(tick.mob) {
            set_charging(tick.mob, false);
        }
    }

    fn debug_name(&self) -> &'static str {
        "CrossbowAttack"
    }
}

fn is_holding_crossbow(mob: &dyn Mob) -> bool {
    CrossbowItem::is_held_by(&mob.get_mob_entity().living_entity)
}

fn is_using_item(mob: &dyn Mob) -> bool {
    mob.get_mob_entity()
        .living_entity
        .item_in_use
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
}

fn set_charging(mob: &dyn Mob, charging: bool) {
    if let Some(crossbow_mob) = mob.as_crossbow_attack_mob() {
        crossbow_mob.set_charging_crossbow(charging);
    }
}
