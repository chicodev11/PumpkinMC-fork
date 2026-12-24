//! Mob equipment: the regional difficulty that scales it, spawn enchantments, picking items up
//! and the slots of a mob as containers. What each mob wears is up to its `finalize_spawn`.

use std::sync::Arc;

use pumpkin_data::AttributeModifierSlot;
use pumpkin_data::Enchantment;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::data_component_impl::{
    AttributeModifiersImpl, CustomNameImpl, EnchantmentsImpl, EquipmentSlot, EquipmentType,
    EquippableImpl, IDSet, Operation,
};
use pumpkin_data::dimension::Dimension;
use pumpkin_data::enchantment_provider::EnchantmentProvider;
use pumpkin_data::entity::EntityType;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::SoundCategory;
use pumpkin_data::tag::{Tag, Taggable};
use pumpkin_util::difficulty::Difficulty;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::EntityBase;
use crate::entity::mob::{Mob, MobEntity};
use crate::entity::player::Player;
use crate::world::raid::Raid;

/// Default per-slot drop chance for equipment on mob death.
/// From vanilla `Mob.DEFAULT_EQUIPMENT_DROP_CHANCE`.
pub const DEFAULT_EQUIPMENT_DROP_CHANCE: f32 = 0.085;

// ══════════════════════════════════════════════════════════════════
// Regional Difficulty — exact vanilla DifficultyInstance.java
// Vanilla approximation: identical formula to vanilla Minecraft 26.2's
// DifficultyInstance, including clamped regional difficulty, special
// multiplier (0-1 linear), and effective difficulty (2-4 range).
// ══════════════════════════════════════════════════════════════════

/// Computed difficulty values for a specific world chunk.
///
/// Mirrors Vanilla's `DifficultyInstance`. Used to scale equipment spawn rates,
/// enchantment costs, and loot-pickup flags.
#[derive(Clone, Copy)]
pub struct RegionalDifficulty {
    /// The world's base difficulty level (`Easy`, `Normal`, `Hard`).
    pub base_difficulty: Difficulty,
    /// Effective difficulty computed from game time, inhabited time, and moon phase.
    /// Clamped to the range `[2.0, 4.0]` (or `0.0` for Peaceful).
    pub effective_difficulty: f32,
    /// Linear multiplier in `[0.0, 1.0]` derived from `effective_difficulty`.
    /// When `0.0` (fresh chunk + early game), no equipment, enchantments, or
    /// loot-pickup flags are applied.
    pub special_multiplier: f32,
}

impl RegionalDifficulty {
    /// Computes difficulty at the given world position.
    ///
    /// Looks up the chunk's inhabited time and combines it with the world's
    /// difficulty, game time, and moon phase.
    pub fn at(world: &Arc<crate::world::World>, pos: Vector3<f64>) -> Self {
        let level_info = world.level_info.load();
        let difficulty = level_info.difficulty;
        // Vanilla `getOverworldClockTime`: the End's own clock does not count.
        let time_of_day = if world.dimension == Dimension::THE_END {
            world.server.upgrade().map_or_else(
                || world.get_time_of_day(),
                |server| {
                    server
                        .get_world_from_dimension(&Dimension::OVERWORLD)
                        .get_time_of_day()
                },
            )
        } else {
            world.get_time_of_day()
        };
        let inhabited = {
            let chunk_x = (pos.x / 16.0).floor() as i32;
            let chunk_z = (pos.z / 16.0).floor() as i32;
            world
                .level
                .loaded_chunks
                .get(&pumpkin_util::math::vector2::Vector2::new(chunk_x, chunk_z))
                .map(|c| c.inhabited_time.load(std::sync::atomic::Ordering::Relaxed))
        };
        // Vanilla `getCurrentDifficultyAt`: an unloaded chunk has neither.
        let (inhabited_time, moon_brightness) = inhabited.map_or((0, 0.0), |time| {
            (
                time,
                world.get_moon_brightness(&BlockPos::floored(pos.x, pos.y, pos.z)),
            )
        });

        Self::calculate(difficulty, time_of_day, inhabited_time, moon_brightness)
    }

    /// Direct calculation from raw inputs. Used by `at()` and for testing.
    #[must_use]
    pub fn calculate(
        difficulty: Difficulty,
        total_game_time: i64,
        chunk_inhabited_time: u64,
        moon_brightness: f32,
    ) -> Self {
        if difficulty == Difficulty::Peaceful {
            return Self {
                base_difficulty: difficulty,
                effective_difficulty: 0.0,
                special_multiplier: 0.0,
            };
        }

        let is_hard = difficulty == Difficulty::Hard;

        let mut scale = 0.75f32;
        let global_scale = ((total_game_time as f32 - 72000.0) / 1440000.0).clamp(0.0, 1.0) * 0.25;
        scale += global_scale;

        let mut local_scale = 0.0f32;
        local_scale += (chunk_inhabited_time as f32 / 3600000.0).clamp(0.0, 1.0)
            * if is_hard { 1.0 } else { 0.75 };
        local_scale += (moon_brightness * 0.25).clamp(0.0, global_scale);

        if difficulty == Difficulty::Easy {
            local_scale *= 0.5;
        }

        let difficulty_id = match difficulty {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => 1,
            Difficulty::Normal => 2,
            Difficulty::Hard => 3,
        };

        let effective = difficulty_id as f32 * (scale + local_scale);

        let special_multiplier = if effective < 2.0 {
            0.0
        } else if effective > 4.0 {
            1.0
        } else {
            (effective - 2.0) / 2.0
        };

        Self {
            base_difficulty: difficulty,
            effective_difficulty: effective,
            special_multiplier,
        }
    }
}

// ══════════════════════════════════════════════════════════════════
// Enchantment system — powered by data-driven EnchantmentProvider
// ══════════════════════════════════════════════════════════════════

/// Applies mob spawn equipment enchantments to a stack using the data-driven
/// `minecraft:mob_spawn_equipment` enchantment provider.
pub fn apply_vanilla_enchantments(
    stack: &mut ItemStack,
    _slot: &EquipmentSlot,
    special_multiplier: f32,
) {
    EnchantmentProvider::MOB_SPAWN_EQUIPMENT.apply_to_stack(stack, special_multiplier);
}

/// Vanilla `Pillager.applyRaidBuffs`: the crossbow enchantments of a raid wave. `false` when the
/// wave has none, which keeps the spawned crossbow.
pub fn apply_raid_pillager_enchantments(stack: &mut ItemStack, wave: i32) -> bool {
    let provider = if wave > Raid::get_num_groups(Difficulty::Normal) {
        &EnchantmentProvider::RAID_PILLAGER_POST_WAVE_5
    } else if wave > Raid::get_num_groups(Difficulty::Easy) {
        &EnchantmentProvider::RAID_PILLAGER_POST_WAVE_3
    } else {
        return false;
    };
    provider.apply_to_stack(stack, 0.0);
    true
}

/// Vanilla `Vindicator.applyRaidBuffs`: the axe enchantments of a raid wave.
pub fn apply_raid_vindicator_enchantments(stack: &mut ItemStack, wave: i32) {
    let provider = if wave > Raid::get_num_groups(Difficulty::Normal) {
        &EnchantmentProvider::RAID_VINDICATOR_POST_WAVE_5
    } else {
        &EnchantmentProvider::RAID_VINDICATOR
    };
    provider.apply_to_stack(stack, 0.0);
}

/// The Halloween costume shared by zombies and skeletons: on October 31st a quarter of those
/// with a bare head wear a carved pumpkin (one in ten a jack o'lantern) that never drops.
pub fn wear_halloween_head(mob: &MobEntity) {
    const HEAD_CHANCE: f32 = 0.25;
    const JACK_O_LANTERN_CHANCE: f32 = 0.1;
    let bare = mob
        .living_entity
        .entity_equipment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&EquipmentSlot::HEAD)
        .is_empty();
    if !bare || !is_halloween() || rand::random::<f32>() >= HEAD_CHANCE {
        return;
    }
    let head = if rand::random::<f32>() < JACK_O_LANTERN_CHANCE {
        &Item::JACK_O_LANTERN
    } else {
        &Item::CARVED_PUMPKIN
    };
    mob.set_item_slot(&EquipmentSlot::HEAD, ItemStack::new(1, head));
    mob.living_entity
        .equipment_drop_chances
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(EquipmentSlot::HEAD, 0.0);
}

/// Vanilla `SpecialDates.isHalloween`: the server's local date is October 31st.
fn is_halloween() -> bool {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    now.month() == time::Month::October && now.day() == 31
}

#[must_use]
pub fn is_equippable_in_slot(
    entity_type: &EntityType,
    stack: &ItemStack,
    slot: &EquipmentSlot,
) -> bool {
    stack.get_data_component::<EquippableImpl>().map_or_else(
        || *slot == EquipmentSlot::MAIN_HAND,
        |equippable| {
            *equippable.slot == *slot
                && equippable
                    .allowed_entities
                    .as_ref()
                    .is_none_or(|allowed| match allowed {
                        IDSet::Tag(tag) => entity_type.is_tagged_with(tag).unwrap_or(false),
                        IDSet::IDs(ids) => ids.iter().any(|id| id.id == entity_type.id),
                    })
        },
    )
}

pub fn equip_on_target(mob: &dyn Mob, player: &Player, stack: &mut ItemStack) -> bool {
    let Some(equippable) = stack
        .get_data_component::<EquippableImpl>()
        .filter(|equippable| equippable.equip_on_interact)
    else {
        return false;
    };
    let slot = equippable.slot;
    let equip_sound = equippable.equip_sound.clone();
    let mob_entity = mob.get_mob_entity();
    let living = &mob_entity.living_entity;
    if !mob.is_equippable_in_slot(stack, slot)
        || !mob_entity.is_slot_empty(slot)
        || !living.entity.is_alive()
    {
        return false;
    }

    let equipped = stack.split_unless_creative(player.gamemode.load(), 1);
    mob_entity.set_item_slot_and_drop_when_killed(slot, equipped);
    let entity = &living.entity;
    if !entity.is_silent()
        && let Some(equip_sound) = &equip_sound
    {
        let world = entity.world.load();
        let pos = entity.pos.load();
        // 26.4 `LivingEntity.getEquipSound`: a `Saddleable` mob only swaps in its own saddle
        // sound for the default horse one, so a custom saddle keeps its equip sound.
        let default_saddle_sound = matches!(
            equip_sound,
            pumpkin_data::data_component_impl::IdOr::Id(
                pumpkin_data::sound::Sound::EntityHorseSaddle
            )
        );
        match mob
            .get_equip_sound(slot)
            .filter(|_| *slot != EquipmentSlot::SADDLE || default_saddle_sound)
        {
            Some(sound) => world.play_sound(sound, SoundCategory::Neutral, &pos),
            None => world.play_sound_event(equip_sound, SoundCategory::Neutral, &pos),
        }
    }
    entity.world.load().emit_game_event_by(
        Some(mob as &dyn EntityBase),
        GameEvent::Equip.name(),
        entity.pos.load(),
    );
    true
}

#[must_use]
pub fn get_equipment_slot_for_item(stack: &ItemStack) -> EquipmentSlot {
    stack
        .get_data_component::<EquippableImpl>()
        .map_or(EquipmentSlot::MAIN_HAND, |equippable| {
            equippable.slot.clone()
        })
}

#[must_use]
/// Whether `new_item` is an upgrade over `current_item` in `slot`.
pub fn can_replace_current_item(
    mob: &MobEntity,
    preferred_weapon_type: Option<&'static Tag>,
    new_item: &ItemStack,
    current_item: &ItemStack,
    slot: &EquipmentSlot,
) -> bool {
    if current_item.is_empty() {
        return true;
    }
    if slot.is_armor_slot() {
        compare_armor(mob, new_item, current_item, slot)
    } else {
        *slot == EquipmentSlot::MAIN_HAND
            && compare_weapons(mob, preferred_weapon_type, new_item, current_item, slot)
    }
}

fn compare_armor(
    mob: &MobEntity,
    new_item: &ItemStack,
    current_item: &ItemStack,
    slot: &EquipmentSlot,
) -> bool {
    if current_item.get_enchantment_level(&Enchantment::BINDING_CURSE) > 0 {
        return false;
    }
    let new_defense = approximate_attribute_with(mob, new_item, &Attributes::ARMOR, slot);
    let old_defense = approximate_attribute_with(mob, current_item, &Attributes::ARMOR, slot);
    let new_toughness =
        approximate_attribute_with(mob, new_item, &Attributes::ARMOR_TOUGHNESS, slot);
    let old_toughness =
        approximate_attribute_with(mob, current_item, &Attributes::ARMOR_TOUGHNESS, slot);
    if new_defense != old_defense {
        return new_defense > old_defense;
    }
    if new_toughness != old_toughness {
        return new_toughness > old_toughness;
    }
    can_replace_equal_item(new_item, current_item)
}

fn compare_weapons(
    mob: &MobEntity,
    preferred_weapon_type: Option<&'static Tag>,
    new_item: &ItemStack,
    current_item: &ItemStack,
    slot: &EquipmentSlot,
) -> bool {
    if let Some(preferred) = preferred_weapon_type {
        let current_preferred = current_item.item.has_tag(preferred);
        let new_preferred = new_item.item.has_tag(preferred);
        if current_preferred && !new_preferred {
            return false;
        }
        if !current_preferred && new_preferred {
            return true;
        }
    }
    let new_damage = approximate_attribute_with(mob, new_item, &Attributes::ATTACK_DAMAGE, slot);
    let old_damage =
        approximate_attribute_with(mob, current_item, &Attributes::ATTACK_DAMAGE, slot);
    if new_damage != old_damage {
        return new_damage > old_damage;
    }
    can_replace_equal_item(new_item, current_item)
}

fn approximate_attribute_with(
    mob: &MobEntity,
    stack: &ItemStack,
    attribute: &Attributes,
    slot: &EquipmentSlot,
) -> f64 {
    let base_value = mob.living_entity.get_attribute_base(attribute);
    let mut add_value = 0.0;
    let mut add_multiplied_base = 0.0;
    let mut multiplied_total = 1.0;
    if let Some(modifiers) = stack.get_data_component::<AttributeModifiersImpl>() {
        for modifier in modifiers.attribute_modifiers.iter() {
            if modifier.r#type.id != attribute.id || !attribute_slot_matches(&modifier.slot, slot) {
                continue;
            }
            match modifier.operation {
                Operation::AddValue => add_value += modifier.amount,
                Operation::AddMultipliedBase => add_multiplied_base += modifier.amount,
                Operation::AddMultipliedTotal => multiplied_total *= 1.0 + modifier.amount,
            }
        }
    }
    (base_value + add_value) * (1.0 + add_multiplied_base) * multiplied_total
}

fn attribute_slot_matches(group: &AttributeModifierSlot, slot: &EquipmentSlot) -> bool {
    match group {
        AttributeModifierSlot::Any => true,
        AttributeModifierSlot::MainHand => *slot == EquipmentSlot::MAIN_HAND,
        AttributeModifierSlot::OffHand => *slot == EquipmentSlot::OFF_HAND,
        AttributeModifierSlot::Hand => slot.slot_type() == EquipmentType::Hand,
        AttributeModifierSlot::Feet => *slot == EquipmentSlot::FEET,
        AttributeModifierSlot::Legs => *slot == EquipmentSlot::LEGS,
        AttributeModifierSlot::Chest => *slot == EquipmentSlot::CHEST,
        AttributeModifierSlot::Head => *slot == EquipmentSlot::HEAD,
        AttributeModifierSlot::Armor => slot.slot_type() == EquipmentType::HumanoidArmor,
        AttributeModifierSlot::Body => *slot == EquipmentSlot::BODY,
        AttributeModifierSlot::Saddle => *slot == EquipmentSlot::SADDLE,
    }
}

#[must_use]
pub fn can_replace_equal_item(new_item: &ItemStack, current_item: &ItemStack) -> bool {
    let enchantment_count = |stack: &ItemStack| {
        stack
            .get_data_component::<EnchantmentsImpl>()
            .map_or(0, |enchantments| enchantments.enchantment.len())
    };
    let new_enchantments = enchantment_count(new_item);
    let current_enchantments = enchantment_count(current_item);
    if new_enchantments != current_enchantments {
        return new_enchantments > current_enchantments;
    }
    let new_damage = new_item.get_damage();
    let current_damage = current_item.get_damage();
    if new_damage != current_damage {
        return new_damage < current_damage;
    }
    new_item.get_data_component::<CustomNameImpl>().is_some()
        && current_item
            .get_data_component::<CustomNameImpl>()
            .is_none()
}

#[must_use]
/// Equips `stack` if it beats what is worn, returning what got equipped.
pub fn equip_item_if_possible<M: Mob + ?Sized>(mob: &M, stack: ItemStack) -> ItemStack {
    let Some(slot) = equip_slot_if_possible(mob, &stack) else {
        return ItemStack::EMPTY.clone();
    };
    let mut stack = stack;
    let to_equip = limit_for_slot(&slot, &mut stack);
    equip_in_slot(mob, &slot, to_equip.clone());
    to_equip
}

pub fn pick_up_item_as_equipment<M: Mob + ?Sized>(mob: &M, item: &crate::entity::item::ItemEntity) {
    let mut stack = item
        .get_item_stack()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let Some(slot) = equip_slot_if_possible(mob, &stack) else {
        return;
    };
    let planned = limit_for_slot(&slot, &mut stack).item_count;
    let living = &mob.get_mob_entity().living_entity;
    // Taken from the live stack, a stale copy would equip items another pickup already took.
    let Some(to_equip) = living.pick_up_from(item, planned, |ground| limit_for_slot(&slot, ground))
    else {
        return;
    };
    equip_in_slot(mob, &slot, to_equip);
}

#[must_use]
pub fn equip_slot_if_possible<M: Mob + ?Sized>(
    mob: &M,
    stack: &ItemStack,
) -> Option<EquipmentSlot> {
    let mob_entity = mob.get_mob_entity();
    let entity = &mob_entity.living_entity.entity;
    let mut slot = get_equipment_slot_for_item(stack);
    if !is_equippable_in_slot(entity.entity_type, stack, &slot) {
        return None;
    }

    let current = item_in(mob_entity, &slot);
    let mut can_replace = mob.can_replace_current_item(stack, &current, &slot);
    if slot.is_armor_slot() && !can_replace {
        slot = EquipmentSlot::MAIN_HAND;
        can_replace = item_in(mob_entity, &slot).is_empty();
    }
    (can_replace && mob.can_hold_item(stack)).then_some(slot)
}

pub fn equip_in_slot<M: Mob + ?Sized>(mob: &M, slot: &EquipmentSlot, to_equip: ItemStack) {
    let mob_entity = mob.get_mob_entity();
    let current = item_in(mob_entity, slot);
    let drop_chance = mob_entity.drop_chance(slot);
    if !current.is_empty() && (rand::random::<f32>() - 0.1).max(0.0) < drop_chance {
        mob_entity.living_entity.entity.spawn_at_location(current);
    }

    mob_entity.set_item_slot_and_drop_when_killed(slot, to_equip);
    mob_entity
        .persistence_required
        .store(true, std::sync::atomic::Ordering::Relaxed);
}

fn item_in(mob_entity: &MobEntity, slot: &EquipmentSlot) -> ItemStack {
    mob_entity
        .living_entity
        .entity_equipment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(slot)
}

// Hand slots have no count limit, every other slot holds one item.
pub fn limit_for_slot(slot: &EquipmentSlot, stack: &mut ItemStack) -> ItemStack {
    if slot.slot_type() == EquipmentType::Hand {
        std::mem::replace(stack, ItemStack::EMPTY.clone())
    } else {
        stack.split(1)
    }
}

/// One mob equipment slot as a single-slot inventory.
pub struct EquipmentSlotContainer {
    mob: std::sync::Weak<dyn EntityBase>,
    slot: EquipmentSlot,
}

impl EquipmentSlotContainer {
    #[must_use]
    pub const fn new(mob: std::sync::Weak<dyn EntityBase>, slot: EquipmentSlot) -> Self {
        Self { mob, slot }
    }

    fn with_mob<R>(&self, default: R, f: impl FnOnce(&dyn Mob) -> R) -> R {
        self.mob
            .upgrade()
            .and_then(|entity| entity.get_mob().map(f))
            .unwrap_or(default)
    }
}

impl pumpkin_inventory::Clearable for EquipmentSlotContainer {
    fn clear(&self) {
        pumpkin_inventory::Inventory::set_stack(self, 0, ItemStack::EMPTY.clone());
    }
}

impl pumpkin_inventory::Inventory for EquipmentSlotContainer {
    fn size(&self) -> usize {
        1
    }

    fn is_empty(&self) -> bool {
        self.get_stack(0).is_empty()
    }

    fn get_stack(&self, _slot: usize) -> ItemStack {
        self.with_mob(ItemStack::EMPTY.clone(), |mob| {
            mob.get_mob_entity()
                .living_entity
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&self.slot)
        })
    }

    fn remove_stack(&self, _slot: usize) -> ItemStack {
        self.with_mob(ItemStack::EMPTY.clone(), |mob| {
            mob.get_mob_entity()
                .set_item_slot(&self.slot, ItemStack::EMPTY.clone())
        })
    }

    fn remove_stack_specific(&self, slot: usize, amount: u8) -> ItemStack {
        let mut stack = self.get_stack(slot);
        if stack.is_empty() || amount == 0 {
            return ItemStack::EMPTY.clone();
        }
        let removed = stack.split(amount);
        self.set_stack(slot, stack);
        removed
    }

    fn set_stack(&self, _slot: usize, stack: ItemStack) {
        self.with_mob((), |mob| {
            let mob_entity = mob.get_mob_entity();
            let empty = stack.is_empty();
            mob_entity.set_item_slot(&self.slot, stack);
            if !empty {
                mob_entity.set_guaranteed_drop(&self.slot);
                mob_entity
                    .persistence_required
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
    }

    fn get_max_count_per_stack(&self) -> u8 {
        1
    }

    fn is_valid_slot_for(&self, _slot: usize, stack: &ItemStack) -> bool {
        self.with_mob(false, |mob| mob.is_equippable_in_slot(stack, &self.slot))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn mob_spawn_equipment_enchantment_provider_applies_enchantments() {
        use pumpkin_data::data_component_impl::EquipmentSlot;
        use pumpkin_data::item::Item;
        use pumpkin_data::item_stack::ItemStack;

        let mut stack = ItemStack::new(1, &Item::DIAMOND_SWORD);
        super::apply_vanilla_enchantments(&mut stack, &EquipmentSlot::MAIN_HAND, 1.0);
        assert!(stack.has_enchantments());
    }

    #[test]
    fn pillager_crossbow_enchantments() {
        use pumpkin_data::Enchantment;
        use pumpkin_data::item::Item;
        use pumpkin_data::item_stack::ItemStack;

        let mut early = ItemStack::new(1, &Item::CROSSBOW);
        assert!(!super::apply_raid_pillager_enchantments(&mut early, 3));
        assert!(!early.has_enchantments());

        let mut wave4 = ItemStack::new(1, &Item::CROSSBOW);
        assert!(super::apply_raid_pillager_enchantments(&mut wave4, 4));
        assert_eq!(wave4.get_enchantment_level(&Enchantment::QUICK_CHARGE), 1);

        let mut wave6 = ItemStack::new(1, &Item::CROSSBOW);
        assert!(super::apply_raid_pillager_enchantments(&mut wave6, 6));
        assert_eq!(wave6.get_enchantment_level(&Enchantment::QUICK_CHARGE), 2);
    }

    #[test]
    fn vindicator_weapon_enchantments() {
        use pumpkin_data::Enchantment;
        use pumpkin_data::item::Item;
        use pumpkin_data::item_stack::ItemStack;

        let mut stack = ItemStack::new(1, &Item::IRON_AXE);
        super::apply_raid_vindicator_enchantments(&mut stack, 5);
        assert_eq!(stack.get_enchantment_level(&Enchantment::SHARPNESS), 1);

        let mut stack5 = ItemStack::new(1, &Item::IRON_AXE);
        super::apply_raid_vindicator_enchantments(&mut stack5, 6);
        assert_eq!(stack5.get_enchantment_level(&Enchantment::SHARPNESS), 2);
    }
}
