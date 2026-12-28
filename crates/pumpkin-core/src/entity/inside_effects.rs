use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use pumpkin_data::BlockStateId;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_util::math::position::BlockPos;
use rand::RngExt;

use super::{EntityBase, combust_by_block, lava_hurt};
use crate::plugin::api::events::entity::entity_combust::CombustCause;
use crate::world::World;

/// Vanilla `InsideBlockEffectType`, in the order the effects of one step apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsideBlockEffect {
    Freeze,
    ClearFreeze,
    FireIgnite,
    LavaIgnite,
    Extinguish,
}

const APPLY_ORDER: [InsideBlockEffect; 5] = [
    InsideBlockEffect::Freeze,
    InsideBlockEffect::ClearFreeze,
    InsideBlockEffect::FireIgnite,
    InsideBlockEffect::LavaIgnite,
    InsideBlockEffect::Extinguish,
];

/// What blocks run right before (`runBefore`) or after (`runAfter`) one of the effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InsideBlockAction {
    /// A burning entity melts the powder snow.
    MeltPowderSnow(BlockPos),
    /// A burning entity uses up a layer of the cauldron.
    LowerCauldron(BlockPos, BlockStateId),
    FireHurt(f32),
    LavaHurt,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum FinalEffect {
    Effect(InsideBlockEffect, BlockPos),
    Action(InsideBlockAction),
}

#[derive(Default)]
struct Collected {
    last_step: Option<i32>,
    /// The effects of this step, each with the first block that has it.
    in_step: [Option<BlockPos>; APPLY_ORDER.len()],
    before: Vec<(InsideBlockEffect, InsideBlockAction)>,
    after: Vec<(InsideBlockEffect, InsideBlockAction)>,
    finals: Vec<FinalEffect>,
}

impl Collected {
    fn flush_step(&mut self) {
        for effect in APPLY_ORDER {
            let of_effect = |(of, action): &(InsideBlockEffect, InsideBlockAction)| {
                (*of == effect).then_some(FinalEffect::Action(*action))
            };
            self.finals.extend(self.before.iter().filter_map(of_effect));
            if let Some(pos) = self.in_step[effect as usize].take() {
                self.finals.push(FinalEffect::Effect(effect, pos));
            }
            self.finals.extend(self.after.iter().filter_map(of_effect));
        }
        self.before.clear();
        self.after.clear();
    }
}

/// Vanilla `InsideBlockEffectApplier.StepBasedCollector`: gathers what the blocks and fluids an
/// entity passes do to it, so that each step freezes, burns and extinguishes in a fixed order.
#[derive(Default)]
pub struct InsideBlockEffects(RefCell<Collected>);

impl InsideBlockEffects {
    pub fn advance_step(&self, step: i32) {
        let mut collected = self.0.borrow_mut();
        if collected.last_step != Some(step) {
            collected.last_step = Some(step);
            collected.flush_step();
        }
    }

    pub fn apply(&self, effect: InsideBlockEffect, pos: BlockPos) {
        self.0.borrow_mut().in_step[effect as usize].get_or_insert(pos);
    }

    pub fn run_before(&self, effect: InsideBlockEffect, action: InsideBlockAction) {
        self.0.borrow_mut().before.push((effect, action));
    }

    pub fn run_after(&self, effect: InsideBlockEffect, action: InsideBlockAction) {
        self.0.borrow_mut().after.push((effect, action));
    }

    /// What lava and lava cauldrons do.
    pub fn lava(&self, pos: BlockPos) {
        self.apply(InsideBlockEffect::ClearFreeze, pos);
        self.apply(InsideBlockEffect::LavaIgnite, pos);
        self.run_after(InsideBlockEffect::LavaIgnite, InsideBlockAction::LavaHurt);
    }

    fn take_finals(self) -> Vec<FinalEffect> {
        let mut collected = self.0.into_inner();
        collected.flush_step();
        collected.finals
    }

    /// Vanilla `applyAndClear`: stops once the entity is dead or gone.
    pub fn apply_to(self, entity: &dyn EntityBase, world: &Arc<World>) {
        for effect in self.take_finals() {
            if !is_alive(entity) {
                break;
            }
            match effect {
                FinalEffect::Effect(effect, pos) => apply_effect(entity, effect, pos),
                FinalEffect::Action(action) => run_action(entity, world, action),
            }
        }
    }
}

/// Vanilla `Entity.isAlive`, which for living entities also asks for health.
pub(super) fn is_alive(entity: &dyn EntityBase) -> bool {
    !entity.get_entity().is_removed()
        && entity
            .get_living_entity()
            .is_none_or(|living| living.health.load() > 0.0)
}

fn apply_effect(entity: &dyn EntityBase, effect: InsideBlockEffect, pos: BlockPos) {
    let base = entity.get_entity();
    match effect {
        InsideBlockEffect::Freeze => {
            base.is_in_powder_snow.store(true, Relaxed);
            base.freeze_for_ticks(entity, 1);
        }
        InsideBlockEffect::ClearFreeze => {
            if base.get_frozen_ticks() != 0 {
                base.set_frozen_ticks(0);
            }
        }
        InsideBlockEffect::FireIgnite => fire_ignite(entity, pos),
        InsideBlockEffect::LavaIgnite => ignite(entity, 15.0, pos, CombustCause::Lava),
        InsideBlockEffect::Extinguish => base.extinguish(),
    }
}

fn run_action(entity: &dyn EntityBase, world: &Arc<World>, action: InsideBlockAction) {
    match action {
        InsideBlockAction::MeltPowderSnow(pos) => {
            crate::block::blocks::powder_snow::melt_around_burning(entity, world, &pos);
        }
        InsideBlockAction::LowerCauldron(pos, state) => {
            crate::block::blocks::cauldron::extinguish_burning(entity, world, &pos, state);
        }
        InsideBlockAction::FireHurt(damage) => {
            if !entity.get_entity().is_fire_immune() {
                entity.damage(entity, damage, DamageType::IN_FIRE);
            }
        }
        InsideBlockAction::LavaHurt => lava_hurt(entity),
    }
}

fn ignite(entity: &dyn EntityBase, seconds: f32, pos: BlockPos, cause: CombustCause) {
    let base = entity.get_entity();
    if !base.is_fire_immune()
        && let Some(seconds) = combust_by_block(base, seconds, pos)
    {
        entity.set_on_fire_for_cause(seconds, cause);
    }
}

/// Vanilla `BaseFireBlock.fireIgnite`.
fn fire_ignite(entity: &dyn EntityBase, pos: BlockPos) {
    let base = entity.get_entity();
    if base.is_fire_immune() {
        return;
    }
    let ticks = base.fire_ticks.load(Relaxed);
    if ticks < 0 {
        base.fire_ticks.store(ticks + 1, Relaxed);
    } else if base.entity_type == &EntityType::PLAYER {
        let added = rand::rng().random_range(1..3);
        base.fire_ticks.store(ticks + added, Relaxed);
    }
    if base.fire_ticks.load(Relaxed) >= 0 {
        ignite(entity, 8.0, pos, CombustCause::Fire);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAVA: BlockPos = BlockPos::new(0, 0, 0);
    const WATER: BlockPos = BlockPos::new(1, 0, 0);

    #[test]
    fn water_extinguishes_after_lava_of_the_same_step() {
        let effects = InsideBlockEffects::default();
        effects.advance_step(0);
        effects.apply(InsideBlockEffect::Extinguish, WATER);
        effects.advance_step(0);
        effects.apply(InsideBlockEffect::LavaIgnite, LAVA);
        effects.run_after(InsideBlockEffect::LavaIgnite, InsideBlockAction::LavaHurt);
        assert_eq!(
            effects.take_finals(),
            [
                FinalEffect::Effect(InsideBlockEffect::LavaIgnite, LAVA),
                FinalEffect::Action(InsideBlockAction::LavaHurt),
                FinalEffect::Effect(InsideBlockEffect::Extinguish, WATER),
            ]
        );
    }

    #[test]
    fn a_later_step_applies_after_the_earlier_one() {
        let effects = InsideBlockEffects::default();
        effects.advance_step(0);
        effects.apply(InsideBlockEffect::Extinguish, WATER);
        effects.advance_step(1);
        effects.apply(InsideBlockEffect::LavaIgnite, LAVA);
        assert_eq!(
            effects.take_finals(),
            [
                FinalEffect::Effect(InsideBlockEffect::Extinguish, WATER),
                FinalEffect::Effect(InsideBlockEffect::LavaIgnite, LAVA),
            ]
        );
    }
}
