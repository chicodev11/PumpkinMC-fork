use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_util::Hand;
use rand::RngExt;
use std::sync::Arc;

use crate::entity::ai::goal::{Controls, Goal};
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::mob::Mob;
use crate::entity::projectile::arrow::{ArrowEntity, ArrowPickup};
use crate::entity::{Entity, EntityBase};

/// Ranged bow attack used by skeletons and their variants.
/// Mirrors vanilla `RangedBowAttackGoal`: the mob keeps its distance, draws the bow
/// and releases an arrow once it has been drawn long enough.
pub struct BowAttackGoal {
    goal_control: Controls,
    speed: f64,
    attack_interval: i32,
    /// Vanilla `AbstractSkeleton.getAttackInterval` / `getHardAttackInterval`.
    difficulty_intervals: Option<(i32, i32)>,
    /// The equipment at the last reassessment: vanilla reassesses on every `setItemSlot`.
    assessed_equipment: Option<Vec<(u16, u8)>>,
    squared_range: f64,
    attack_time: i32,
    see_time: i32,
    strafing_clockwise: bool,
    strafing_backwards: bool,
    strafing_time: i32,
}

impl BowAttackGoal {
    /// Ticks the bow has to be drawn before the arrow is released.
    const DRAW_TIME: i32 = 20;
    /// Vanilla arrow speed for mob shots.
    const ARROW_SPEED: f64 = 1.6;
    /// Vanilla `BowItem.getUseDuration`.
    const BOW_USE_DURATION: i32 = 72000;

    #[must_use]
    pub fn new(speed: f64, attack_interval: i32, range: f32) -> Self {
        Self {
            goal_control: Controls::MOVE | Controls::LOOK,
            speed,
            attack_interval,
            difficulty_intervals: None,
            assessed_equipment: None,
            squared_range: f64::from(range * range),
            attack_time: -1,
            see_time: 0,
            strafing_clockwise: false,
            strafing_backwards: false,
            strafing_time: -1,
        }
    }

    /// Vanilla `reassessWeaponGoal`: `setMinAttackInterval(hard ? hard : normal)`, picked
    /// with the difficulty when the mob is created (spawned or loaded).
    #[must_use]
    pub const fn with_difficulty_intervals(
        mut self,
        normal: i32,
        hard: i32,
        difficulty: pumpkin_util::Difficulty,
    ) -> Self {
        self.difficulty_intervals = Some((normal, hard));
        self.attack_interval = Self::interval_for(normal, hard, difficulty);
        self
    }

    const fn interval_for(normal: i32, hard: i32, difficulty: pumpkin_util::Difficulty) -> i32 {
        if matches!(difficulty, pumpkin_util::Difficulty::Hard) {
            hard
        } else {
            normal
        }
    }

    fn equipment_snapshot(mob: &dyn Mob) -> Vec<(u16, u8)> {
        const SLOTS: [EquipmentSlot; 6] = [
            EquipmentSlot::MAIN_HAND,
            EquipmentSlot::OFF_HAND,
            EquipmentSlot::FEET,
            EquipmentSlot::LEGS,
            EquipmentSlot::CHEST,
            EquipmentSlot::HEAD,
        ];
        SLOTS
            .iter()
            .map(|slot| {
                let stack = Self::hand_item(mob, slot);
                (stack.item.id, stack.item_count)
            })
            .collect()
    }

    /// Vanilla reassesses the weapon goal (and with it the interval, from the difficulty
    /// at that moment) whenever an equipment slot is set; a later difficulty change alone
    /// keeps the old interval.
    fn reassess_if_equipment_changed(&mut self, mob: &dyn Mob) {
        let Some((normal, hard)) = self.difficulty_intervals else {
            return;
        };
        let snapshot = Self::equipment_snapshot(mob);
        match &self.assessed_equipment {
            Some(previous) if *previous == snapshot => return,
            Some(_) => {
                let difficulty = mob.get_entity().world.load().level_info.load().difficulty;
                self.attack_interval = Self::interval_for(normal, hard, difficulty);
            }
            None => {}
        }
        self.assessed_equipment = Some(snapshot);
    }

    #[cfg(test)]
    pub(crate) const fn attack_interval_for_test(&self) -> i32 {
        self.attack_interval
    }

    fn hand_item(mob: &dyn Mob, slot: &EquipmentSlot) -> ItemStack {
        mob.get_mob_entity()
            .living_entity
            .entity_equipment
            .try_lock()
            .map_or_else(|_| ItemStack::EMPTY.clone(), |eq| eq.get(slot))
    }

    /// Vanilla `ProjectileUtil.getWeaponHoldingHand(mob, Items.BOW)`: the main hand if it holds
    /// a bow, otherwise the off hand.
    fn bow_hand(mob: &dyn Mob) -> (Hand, ItemStack) {
        let main = Self::hand_item(mob, &EquipmentSlot::MAIN_HAND);
        if main.item.id == Item::BOW.id {
            (Hand::Right, main)
        } else {
            (Hand::Left, Self::hand_item(mob, &EquipmentSlot::OFF_HAND))
        }
    }

    /// Vanilla `RangedBowAttackGoal.isHoldingBow`: `mob.isHolding(Items.BOW)`, either hand.
    #[must_use]
    pub fn is_holding_bow(mob: &dyn Mob) -> bool {
        Self::hand_item(mob, &EquipmentSlot::MAIN_HAND).item.id == Item::BOW.id
            || Self::hand_item(mob, &EquipmentSlot::OFF_HAND).item.id == Item::BOW.id
    }

    fn is_using_item(mob: &dyn Mob) -> bool {
        mob.get_mob_entity()
            .living_entity
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    /// Vanilla `getTicksUsingItem`: use duration minus the remaining use ticks.
    fn ticks_using_item(mob: &dyn Mob) -> i32 {
        if Self::is_using_item(mob) {
            Self::BOW_USE_DURATION
                - mob
                    .get_mob_entity()
                    .living_entity
                    .item_use_time
                    .load(std::sync::atomic::Ordering::Relaxed)
        } else {
            0
        }
    }

    /// Vanilla `BowItem.getPowerForTime`.
    fn power_for_time(ticks: i32) -> f32 {
        let f = ticks as f32 / 20.0;
        ((f * f + f * 2.0) / 3.0).min(1.0)
    }

    /// Spawns the arrow, matching vanilla `AbstractSkeleton::performRangedAttack`.
    fn shoot(mob: &dyn Mob, target: &Arc<dyn EntityBase>, power: f32) {
        let entity = mob.get_entity();
        let world = entity.world.load();
        let world_full = entity.world.load_full();

        let arrow_entity = Entity::new(world.clone(), entity.pos.load(), &EntityType::ARROW);
        let projectile = ItemStack::new(1, &Item::ARROW);
        let (_, bow_item) = Self::bow_hand(mob);
        let arrow = ArrowEntity::new_shot_with_weapon(
            arrow_entity,
            entity,
            &projectile,
            &bow_item,
            ArrowPickup::Disallowed,
        );

        // Vanilla `ProjectileUtil.getMobArrow`: `setBaseDamageFromMob(power)` with the bow's
        // draw power (1.0 after 20 ticks), not the arrow speed.
        let difficulty = world.level_info.load().difficulty as i32;
        arrow.set_base_damage_from_mob(f64::from(power), difficulty);
        let arrow = mob.get_arrow(arrow);

        arrow.set_base_damage(crate::enchantment::EnchantmentHelper::modify_damage(
            &bow_item,
            arrow.get_base_damage(),
        ));
        arrow.punch_level.store(
            crate::enchantment::EnchantmentHelper::modify_knockback(&bow_item, 0.0) as u8,
            std::sync::atomic::Ordering::Relaxed,
        );
        arrow.apply_on_projectile_spawned(&projectile);
        if entity.is_on_fire() {
            arrow.set_flame(true);
        }

        let mob_pos = entity.pos.load();
        let target_entity = target.get_entity();
        let target_pos = target_entity.pos.load();

        let dx = target_pos.x - mob_pos.x;
        let dy = (target_pos.y + f64::from(target_entity.entity_dimension.load().height) / 3.0)
            - arrow.entity.pos.load().y;
        let dz = target_pos.z - mob_pos.z;
        let horizontal_distance = dx.hypot(dz);

        // Vanilla scales the spread with the world difficulty: 14 - difficulty * 4.
        let divergence = f64::from(14 - difficulty * 4);

        arrow.set_velocity(
            dx,
            horizontal_distance.mul_add(0.2, dy),
            dz,
            Self::ARROW_SPEED,
            divergence,
        );

        // Vanilla `AbstractSkeleton` / `Illusioner.performRangedAttack`.
        let pitch = 1.0 / mob.get_random().random::<f32>().mul_add(0.4, 0.8);
        mob.play_entity_sound(Sound::EntitySkeletonShoot, 1.0, pitch);

        let arrow: Arc<dyn EntityBase> = Arc::new(arrow);
        let entity_id = entity.entity_id;
        if let Some(server) = world_full.server.upgrade() {
            let mut event =
                crate::plugin::api::events::entity::entity_shoot_bow::EntityShootBowEvent::new(
                    entity_id,
                    "minecraft:bow".to_string(),
                    power,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }
        world_full.spawn_entity(arrow);
    }
}

impl Goal for BowAttackGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        self.reassess_if_equipment_changed(mob);
        mob.get_mob_entity().get_target().is_some() && Self::is_holding_bow(mob)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        let navigating = !mob.is_navigator_idle();
        (self.can_start(mob) || navigating) && Self::is_holding_bow(mob)
    }

    fn start(&mut self, mob: &dyn Mob) {
        mob.get_mob_entity().set_attacking(true);
    }

    fn stop(&mut self, mob: &dyn Mob) {
        mob.get_mob_entity().set_attacking(false);
        self.see_time = 0;
        self.attack_time = -1;
        mob.get_mob_entity().living_entity.clear_active_hand();
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let target = mob.get_mob_entity().get_target().clone();
        let Some(target) = target else {
            return;
        };

        let mob_pos = mob.get_entity().pos.load();
        let target_pos = target.get_entity().pos.load();
        let distance_sq = mob_pos.squared_distance_to_vec(&target_pos);

        let has_line_of_sight = mob.has_line_of_sight(target.get_entity());
        if has_line_of_sight != (self.see_time > 0) {
            self.see_time = 0;
        }
        if has_line_of_sight {
            self.see_time += 1;
        } else {
            self.see_time -= 1;
        }

        {
            let steered = mob.get_mob_entity().steered();
            let mut navigator = steered.navigator();
            if distance_sq <= self.squared_range && self.see_time >= 20 {
                navigator.stop();
                self.strafing_time += 1;
            } else {
                navigator.set_progress(NavigatorGoal {
                    current_progress: mob_pos,
                    destination: target_pos,
                    speed: self.speed,
                });
                self.strafing_time = -1;
            }
        }

        if self.strafing_time >= 20 {
            if mob.get_random().random::<f32>() < 0.3 {
                self.strafing_clockwise = !self.strafing_clockwise;
            }
            if mob.get_random().random::<f32>() < 0.3 {
                self.strafing_backwards = !self.strafing_backwards;
            }
            self.strafing_time = 0;
        }

        if self.strafing_time > -1 {
            if distance_sq > self.squared_range * 0.75 {
                self.strafing_backwards = false;
            } else if distance_sq < self.squared_range * 0.25 {
                self.strafing_backwards = true;
            }
            mob.get_mob_entity().steered().move_control().strafe(
                if self.strafing_backwards { -0.5 } else { 0.5 },
                if self.strafing_clockwise { 0.5 } else { -0.5 },
            );
            // Vanilla turns the mob (and a mob it rides) at once while strafing.
            // Vanilla `getControlledVehicle`: only a vehicle this mob controls.
            if let Some(vehicle) = mob.get_entity().get_vehicle()
                && vehicle
                    .get_controlling_passenger()
                    .is_some_and(|p| p.get_entity().entity_id == mob.get_entity().entity_id)
                && let Some(vehicle_mob) = vehicle.get_mob()
            {
                vehicle_mob
                    .get_mob_entity()
                    .look_at(target.get_entity(), 30.0, 30.0);
            }
            mob.get_mob_entity()
                .look_at(target.get_entity(), 30.0, 30.0);
        } else {
            mob.get_mob_entity()
                .look_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .look_at_entity_with_range(&target, 30.0, 30.0);
        }

        if Self::is_using_item(mob) {
            if !has_line_of_sight && self.see_time < -60 {
                mob.get_mob_entity().living_entity.clear_active_hand();
            } else if has_line_of_sight {
                let ticks = Self::ticks_using_item(mob);
                if ticks >= Self::DRAW_TIME {
                    mob.get_mob_entity().living_entity.clear_active_hand();
                    Self::shoot(mob, &target, Self::power_for_time(ticks));
                    self.attack_time = self.attack_interval;
                }
            }
        } else {
            self.attack_time -= 1;
            if self.attack_time <= 0 && self.see_time >= -60 {
                let (hand, stack) = Self::bow_hand(mob);
                mob.get_mob_entity().living_entity.set_active_hand(
                    hand,
                    stack,
                    Self::BOW_USE_DURATION,
                );
            }
        }
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> Controls {
        self.goal_control
    }
}

#[cfg(test)]
mod tests {
    use super::BowAttackGoal;

    /// Vanilla `BowItem.getPowerForTime`: a skeleton releases at 20 ticks with power 1.0, so its
    /// arrow's base damage is `2 * 1.0 + triangle`, not `2 * 1.6`.
    #[test]
    fn power_for_time_matches_bow_item() {
        assert!((BowAttackGoal::power_for_time(20) - 1.0).abs() < f32::EPSILON);
        assert!((BowAttackGoal::power_for_time(40) - 1.0).abs() < f32::EPSILON);
        assert!((BowAttackGoal::power_for_time(10) - 1.25 / 3.0).abs() < 1e-6);
    }
}
