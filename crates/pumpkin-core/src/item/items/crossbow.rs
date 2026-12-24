use crate::block::registry::BlockActionResult;
use std::any::Any;
use std::sync::atomic::Ordering;

use crate::entity::living::LivingEntity;
use crate::entity::mob::Mob;
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase};
use crate::item::items::projectile_weapon::ProjectileWeaponItem;
use crate::item::{ItemBehaviour, ItemMetadata};
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{ChargedProjectilesImpl, EnchantmentsImpl, EquipmentSlot};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::statistic::StatisticCategory;
use pumpkin_util::{GameMode, Hand};

pub struct CrossbowItem;

impl ItemMetadata for CrossbowItem {
    fn ids() -> Box<[u16]> {
        Box::new([Item::CROSSBOW.id])
    }
}

impl ItemBehaviour for CrossbowItem {
    fn normal_use_with_hand(
        &self,
        _item: &Item,
        player: &Player,
        _yaw: f32,
        _pitch: f32,
        hand: Hand,
    ) -> BlockActionResult {
        let stack = player.inventory().get_stack_in_hand(hand);

        // Every crossbow carries a ChargedProjectiles component by default, so its mere
        // presence does not mean the crossbow is loaded. Vanilla checks the list is also
        // non-empty (CrossbowItem.java:68).
        if Self::is_charged(&stack) {
            Self::fire_projectiles(player, hand);
            return BlockActionResult::Consume;
        }

        let has_projectiles = player.find_crossbow_projectile().is_some();
        if !has_projectiles && player.gamemode.load() != GameMode::Creative {
            return BlockActionResult::Pass;
        }

        player
            .living_entity
            .set_active_hand(hand, stack, Self::USE_DURATION);
        BlockActionResult::Consume
    }

    fn on_use_tick(
        &self,
        _stack: &ItemStack,
        user: &dyn crate::entity::EntityBase,
        remaining_use_ticks: i32,
    ) {
        let Some(living) = user.get_living_entity() else {
            return;
        };
        let hand = (*living
            .active_hand
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
        .unwrap_or(Hand::Right);
        let mut stack = living.get_stack_in_hand(user, hand);
        if stack.item.id != Item::CROSSBOW.id {
            return;
        }

        let charge_time = Self::charge_duration(&stack).max(1);
        let use_ticks = Self::USE_DURATION - remaining_use_ticks;
        let prev_percent = (use_ticks - 1) as f32 / charge_time as f32;
        let tick_percent = use_ticks as f32 / charge_time as f32;
        let world = living.entity.world.load();
        let pos = living.entity.pos.load();

        if prev_percent < 0.2 && tick_percent >= 0.2 {
            let start_sound = match Self::quick_charge_level(&stack) {
                1 => Sound::ItemCrossbowQuickCharge1,
                2 => Sound::ItemCrossbowQuickCharge2,
                3.. => Sound::ItemCrossbowQuickCharge3,
                _ => Sound::ItemCrossbowLoadingStart,
            };
            world.play_sound_fine(start_sound, SoundCategory::Players, &pos, 0.5, 1.0);
        }

        if prev_percent < 0.5 && tick_percent >= 0.5 && Self::quick_charge_level(&stack) == 0 {
            world.play_sound_fine(
                Sound::ItemCrossbowLoadingMiddle,
                SoundCategory::Players,
                &pos,
                0.5,
                1.0,
            );
        }

        if tick_percent >= 1.0 && !Self::is_charged(&stack) {
            let loaded = if let Some(player) = user.get_player() {
                Self::try_load_projectiles(player, hand, &mut stack)
            } else {
                Self::try_load_mob_projectiles(user, hand, stack)
            };
            if loaded {
                world.play_sound_fine(
                    Sound::ItemCrossbowLoadingEnd,
                    user.sound_source(),
                    &pos,
                    1.0,
                    1.0 / (rand::random::<f32>() * 0.5 + 1.0) + 0.2,
                );
            }
        }
    }

    fn on_stopped_using(&self, _stack: &ItemStack, player: &Player) {
        let use_ticks = player.living_entity.item_use_time.load(Ordering::Relaxed);
        let use_ticks = Self::USE_DURATION - use_ticks;

        let hand = (*player
            .living_entity
            .active_hand
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
        .unwrap_or(Hand::Right);
        let mut stack = player.inventory().get_stack_in_hand(hand);
        let charge_time =
            crate::enchantment::EnchantmentHelper::modify_crossbow_charge_time(&stack, 25).max(1);

        let f = (use_ticks as f32 / charge_time as f32).min(1.0);
        if f >= 1.0
            && !Self::is_charged(&stack)
            && Self::try_load_projectiles(player, hand, &mut stack)
        {
            player.world().play_sound(
                Sound::ItemCrossbowLoadingEnd,
                SoundCategory::Players,
                &player.position(),
            );
        }
        player.living_entity.clear_active_hand();
    }

    fn get_use_duration(&self) -> i32 {
        Self::USE_DURATION
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl CrossbowItem {
    pub const USE_DURATION: i32 = 72000;
    pub const ARROW_POWER: f32 = 3.15;
    pub const FIREWORK_POWER: f32 = 1.6;
    pub const MOB_ARROW_POWER: f32 = 1.6;

    #[must_use]
    pub fn is_charged(stack: &ItemStack) -> bool {
        stack
            .get_data_component::<ChargedProjectilesImpl>()
            .is_some_and(|charged| !charged.projectiles.is_empty())
    }

    /// Vanilla `getChargeDuration`.
    #[must_use]
    pub fn charge_duration(stack: &ItemStack) -> i32 {
        crate::enchantment::EnchantmentHelper::modify_crossbow_charge_time(stack, 25)
    }

    /// Vanilla `ProjectileUtil.getWeaponHoldingHand(mob, Items.CROSSBOW)` and what it holds: the
    /// main hand if it holds a crossbow, otherwise the off hand.
    fn weapon_hand(living: &LivingEntity) -> (Hand, EquipmentSlot, ItemStack) {
        let equipment = living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let main = equipment.get(&EquipmentSlot::MAIN_HAND);
        if main.item.id == Item::CROSSBOW.id {
            (Hand::Right, EquipmentSlot::MAIN_HAND, main)
        } else {
            let off = equipment.get(&EquipmentSlot::OFF_HAND);
            (Hand::Left, EquipmentSlot::OFF_HAND, off)
        }
    }

    /// Vanilla `isHolding(Items.CROSSBOW)`.
    #[must_use]
    pub fn is_held_by(living: &LivingEntity) -> bool {
        Self::weapon_hand(living).2.item.id == Item::CROSSBOW.id
    }

    fn is_being_used(living: &LivingEntity) -> bool {
        living
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    /// A mob starts charging the crossbow it holds (`startUsingItem`).
    pub fn start_charging(mob: &dyn Mob) {
        let living = &mob.get_mob_entity().living_entity;
        if !Self::is_being_used(living) {
            let (hand, _, stack) = Self::weapon_hand(living);
            living.set_active_hand(hand, stack, Self::USE_DURATION);
        }
        if let Some(crossbow_mob) = mob.as_crossbow_attack_mob() {
            crossbow_mob.set_charging_crossbow(true);
        }
    }

    /// The charging step of vanilla `RangedCrossbowAttackGoal` and `CrossbowAttack`: lets go of
    /// the crossbow once it is drawn. `None` when the mob stopped using it.
    pub fn tick_charging(mob: &dyn Mob) -> Option<bool> {
        let living = &mob.get_mob_entity().living_entity;
        if !Self::is_being_used(living) {
            return None;
        }
        let (_, _, stack) = Self::weapon_hand(living);
        let remaining = living.item_use_time.load(Ordering::Relaxed);
        if Self::USE_DURATION - remaining < Self::charge_duration(&stack) {
            return Some(false);
        }
        // Vanilla `releaseUsingItem` runs one more use tick (`useOnRelease`), which loads it.
        if let Some(this) = living
            .entity
            .world
            .load()
            .get_entity_by_id(living.entity.entity_id)
        {
            Self.on_use_tick(&stack, this.as_ref(), remaining);
        }
        living.clear_active_hand();
        if let Some(crossbow_mob) = mob.as_crossbow_attack_mob() {
            crossbow_mob.set_charging_crossbow(false);
        }
        Some(true)
    }

    /// `tryLoadProjectiles` for a mob: held arrows or fireworks are used up, otherwise it loads an
    /// arrow of its own.
    fn try_load_mob_projectiles(user: &dyn EntityBase, hand: Hand, mut stack: ItemStack) -> bool {
        let Some(mob) = user.get_mob() else {
            return false;
        };
        let mob_entity = mob.get_mob_entity();
        let (ammo_slot, mut ammo) = ProjectileWeaponItem::mob_projectile(
            &mob_entity.living_entity,
            ProjectileWeaponItem::is_arrow_or_firework,
        );
        let drawn = ProjectileWeaponItem::draw(user, &stack, &ammo, false);
        let Some(first) = drawn.first() else {
            return false;
        };
        let ammo_used = first
            .get_data_component::<pumpkin_data::data_component_impl::IntangibleProjectileImpl>()
            .is_none();
        stack.set_data_component(ChargedProjectilesImpl {
            projectiles: drawn.iter().filter_map(ItemStack::to_nbt).collect(),
        });
        let slot = if hand == Hand::Left {
            EquipmentSlot::OFF_HAND
        } else {
            EquipmentSlot::MAIN_HAND
        };
        mob_entity.set_item_slot(&slot, stack);
        if let Some(ammo_slot) = ammo_slot
            && ammo_used
        {
            ammo.decrement(1);
            mob_entity.set_item_slot(&ammo_slot, ammo);
        }
        true
    }

    /// Vanilla `CrossbowAttackMob.performCrossbowAttack`: shoots what the crossbow is loaded with
    /// at the target and wears the crossbow down.
    pub fn perform_mob_attack(mob: &dyn Mob, target: &Entity) {
        let mob_entity = mob.get_mob_entity();
        let living = &mob_entity.living_entity;
        let (_, slot, mut weapon) = Self::weapon_hand(living);
        if weapon.item.id == Item::CROSSBOW.id && Self::is_charged(&weapon) {
            let projectiles: Vec<ItemStack> = weapon
                .get_data_component::<ChargedProjectilesImpl>()
                .map(|charged| {
                    charged
                        .projectiles
                        .iter()
                        .filter_map(ItemStack::read_item_stack)
                        .collect()
                })
                .unwrap_or_default();
            weapon.set_data_component(ChargedProjectilesImpl {
                projectiles: Vec::new(),
            });
            mob_entity.set_item_slot(&slot, weapon.clone());
            Self::shoot_at(mob, &slot, weapon, &projectiles, target);
        }
        if let Some(crossbow_mob) = mob.as_crossbow_attack_mob() {
            crossbow_mob.on_crossbow_attack_performed();
        }
    }

    fn shoot_at(
        mob: &dyn Mob,
        slot: &EquipmentSlot,
        mut weapon: ItemStack,
        projectiles: &[ItemStack],
        target: &Entity,
    ) {
        let living = &mob.get_mob_entity().living_entity;
        let shooter = &living.entity;
        let world = shooter.world.load_full();
        // Vanilla `RangedAttackMob.rangedAttackUncertainty`.
        let uncertainty = (14 - world.level_info.load().difficulty as i32 * 4) as f32;
        let max_angle =
            crate::enchantment::EnchantmentHelper::process_projectile_spread(&weapon, shooter, 0.0);
        for (i, projectile) in projectiles.iter().enumerate() {
            if let Some(server) = world.server.upgrade() {
                let mut event =
                    crate::plugin::api::events::entity::entity_shoot_bow::EntityShootBowEvent::new(
                        shooter.entity_id,
                        "minecraft:crossbow".to_string(),
                        Self::MOB_ARROW_POWER,
                    );
                server.plugin_manager.fire_blocking(&server, &mut event);
                if event.cancelled {
                    return;
                }
            }
            ProjectileWeaponItem::shoot_crossbow_projectile(
                &world,
                shooter,
                &weapon,
                projectile,
                i,
                ProjectileWeaponItem::shot_angle(max_angle, projectiles.len(), i),
                Self::MOB_ARROW_POWER,
                uncertainty,
                false,
                false,
                Some(target),
                mob.sound_source(),
            );
            let wear = if projectile.item.id == Item::FIREWORK_ROCKET.id {
                3
            } else {
                1
            };
            living.damage_equipped_item(&world, slot, wear);
            weapon = living
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(slot);
            if weapon.is_empty() {
                break;
            }
        }
    }

    fn quick_charge_level(stack: &ItemStack) -> i32 {
        stack
            .get_data_component::<EnchantmentsImpl>()
            .and_then(|enchantments| {
                enchantments
                    .enchantment
                    .iter()
                    .find(|(e, _)| **e == pumpkin_data::Enchantment::QUICK_CHARGE)
                    .map(|(_, level)| *level)
            })
            .unwrap_or(0)
    }

    fn try_load_projectiles(player: &Player, hand: Hand, stack: &mut ItemStack) -> bool {
        let arrow_slot = player.find_crossbow_projectile();
        let gamemode = player.gamemode.load();
        let is_creative = gamemode == GameMode::Creative;

        if arrow_slot.is_none() && !is_creative {
            return false;
        }
        // Paper `EntityLoadCrossbowEvent`
        let consume = match player.plugin_event(|player| {
            crate::plugin::api::events::entity::entity_load_crossbow::EntityLoadCrossbowEvent {
                entity: player,
                crossbow: stack.clone(),
                hand: if hand == Hand::Left {
                    "OFF_HAND"
                } else {
                    "HAND"
                }
                .to_string(),
                consume_item: true,
                cancelled: false,
            }
        }) {
            Some(event) if event.cancelled => return false,
            Some(event) => event.consume_item,
            None => true,
        };

        let projectile = arrow_slot.map_or_else(
            || ItemStack::new(1, &Item::ARROW),
            |slot| player.inventory().get_slot(slot).copy_with_count(1),
        );

        let drawn = ProjectileWeaponItem::draw(player, stack, &projectile, is_creative);
        if drawn.is_empty() {
            return false;
        }

        let charged_nbts: Vec<_> = drawn.iter().filter_map(ItemStack::to_nbt).collect();

        stack
            .patch
            .retain(|(id, _)| *id != DataComponent::ChargedProjectiles);
        stack.patch.push((
            DataComponent::ChargedProjectiles,
            Some(Box::new(ChargedProjectilesImpl {
                projectiles: charged_nbts,
            })),
        ));
        player.inventory().set_stack_in_hand(hand, stack.clone());

        // Vanilla `useAmmo`: nothing is used when the ammo use effects bring it to 0 (the first
        // drawn projectile is then intangible).
        let ammo_used = drawn.first().is_some_and(|projectile| {
            projectile
                .get_data_component::<pumpkin_data::data_component_impl::IntangibleProjectileImpl>()
                .is_none()
        });
        if let Some(slot) = arrow_slot
            && !is_creative
            && consume
            && ammo_used
        {
            player.consume_arrow(slot);
        }

        true
    }

    fn fire_projectiles(player: &Player, hand: Hand) {
        let mut held = player.inventory().get_stack_in_hand(hand);
        let charged_opt = held.get_data_component::<ChargedProjectilesImpl>().cloned();

        if let Some(charged) = charged_opt {
            let mut projectiles = Vec::new();
            for projectile_nbt in charged.projectiles {
                if let Some(projectile) = ItemStack::read_item_stack(&projectile_nbt) {
                    projectiles.push(projectile);
                }
            }

            if !projectiles.is_empty() {
                let world = player.world();

                let has_firework = projectiles
                    .iter()
                    .any(|p| p.item.id == Item::FIREWORK_ROCKET.id);
                let power = if has_firework {
                    Self::FIREWORK_POWER
                } else {
                    Self::ARROW_POWER
                };

                let is_creative = player.gamemode.load() == GameMode::Creative;
                let max_angle = crate::enchantment::EnchantmentHelper::process_projectile_spread(
                    &held,
                    player.get_entity(),
                    0.0,
                );
                for (i, projectile) in projectiles.iter().enumerate() {
                    ProjectileWeaponItem::shoot_crossbow_projectile(
                        &world,
                        player.get_entity(),
                        &held,
                        projectile,
                        i,
                        ProjectileWeaponItem::shot_angle(max_angle, projectiles.len(), i),
                        power,
                        1.0,
                        true,
                        is_creative,
                        None,
                        SoundCategory::Players,
                    );
                }

                player.trigger_advancement(
                    crate::entity::player::advancement::trigger::AdvancementTrigger::ShotCrossbow {
                        item: crate::entity::player::advancement::trigger::TriggerStack(
                            held.clone(),
                        ),
                    },
                );

                let durability_use: i32 = projectiles
                    .iter()
                    .map(|p| {
                        if p.item.id == Item::FIREWORK_ROCKET.id {
                            3
                        } else {
                            1
                        }
                    })
                    .sum();

                held.patch
                    .retain(|(id, _)| *id != DataComponent::ChargedProjectiles);
                player.inventory().set_stack_in_hand(hand, held.clone());
                let slot = if hand == Hand::Left {
                    EquipmentSlot::OFF_HAND
                } else {
                    EquipmentSlot::MAIN_HAND
                };
                player.damage_item_in_slot(&slot, durability_use);
                player.increment_stat(StatisticCategory::Used, i32::from(held.item.id), 1);
            }
        }
    }
}
