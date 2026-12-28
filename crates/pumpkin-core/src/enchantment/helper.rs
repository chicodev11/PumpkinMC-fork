use std::sync::Arc;

use crate::enchantment::effects::{DamageEntity, EnchantmentEntityEffectExt};
use crate::entity::attributes::{Modifier, ModifierOperation};
use crate::entity::living::{LivingEntity, attribute_modifier_slot_matches};
use crate::entity::player::Player;
use crate::entity::projectile::arrow::ArrowEntity;
use crate::entity::{Entity, EntityBase};
use crate::world::World;
use crate::world::loot::LootContextParameters;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::Operation;
use pumpkin_data::data_component_impl::{EnchantmentsImpl, EquipmentSlot};
use pumpkin_data::enchantment::{Enchantment, EnchantmentEntityEffect, EnchantmentTarget};
use pumpkin_data::enchantment_loader::EnchantmentCondition;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_inventory::Inventory;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::random::{RandomGenerator, get_seed, xoroshiro128::Xoroshiro};

/// Data-driven helper for enchantment effects matching vanilla `EnchantmentHelper`.
pub struct EnchantmentHelper;

impl EnchantmentHelper {
    /// Returns the highest level on equipment slots allowed by the enchantment.
    #[must_use]
    pub fn get_enchantment_level(
        enchantment: &'static Enchantment,
        caller: &dyn crate::entity::EntityBase,
    ) -> i32 {
        use crate::entity::living::attribute_modifier_slot_matches;
        use pumpkin_data::data_component_impl::EquipmentSlot;
        use pumpkin_inventory::Inventory;
        let Some(living) = caller.get_living_entity() else {
            return 0;
        };
        let level = |slot: &EquipmentSlot, stack: &ItemStack| {
            if !stack.is_empty()
                && enchantment
                    .slots
                    .iter()
                    .any(|group| attribute_modifier_slot_matches(group, slot))
            {
                stack.get_enchantment_level(enchantment)
            } else {
                0
            }
        };
        caller.get_player().map_or_else(
            || {
                living
                    .entity_equipment
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .equipment
                    .iter()
                    .map(|(slot, stack)| level(slot, stack))
                    .max()
                    .unwrap_or(0)
            },
            |player| {
                let main_hand = level(&EquipmentSlot::MAIN_HAND, &living.held_item(caller));
                player
                    .inventory
                    .equipment_slots
                    .iter()
                    .map(|(index, slot)| level(slot, &player.inventory.get_stack(*index)))
                    .max()
                    .unwrap_or(0)
                    .max(main_hand)
            },
        )
    }

    /// Iterates through enchantments on an item stack, matching vanilla `runIterationOnItem`.
    pub fn run_iteration_on_item<F>(item_stack: &ItemStack, mut visitor: F)
    where
        F: FnMut(&'static Enchantment, i32),
    {
        if let Some(enchantments) = item_stack.get_data_component::<EnchantmentsImpl>() {
            for (enchantment, level) in enchantments.enchantment.iter() {
                visitor(enchantment, *level);
            }
        }
    }

    /// Vanilla `Enchantment.onProjectileSpawned` for every enchantment on `weapon`.
    pub fn on_projectile_spawned(
        weapon: &ItemStack,
        projectile: &dyn EntityBase,
        owner: Option<&Arc<Player>>,
        arrow: Option<&ArrowEntity>,
    ) {
        let entity = projectile.get_entity();
        let world = entity.world.load_full();
        Self::run_iteration_on_item(weapon, |enchantment, level| {
            for conditional in enchantment.effects.projectile_spawned {
                let params = Self::entity_context(&world, projectile);
                if !Self::requirements_match(conditional.requirements, &params, level) {
                    continue;
                }
                conditional
                    .effect
                    .apply(&world, level, owner, Some(entity), entity.pos.load());
                if let EnchantmentEntityEffect::Ignite { .. } = &conditional.effect
                    && let Some(arrow) = arrow
                {
                    arrow.set_flame(true);
                }
            }
        });
    }

    /// Vanilla `LivingEntity.postPiercingAttack` / `EnchantmentHelper.doPostPiercingAttackEffects`:
    /// the `post_piercing_attack` effects (Lunge) of the main-hand weapon, run on the user at its
    /// position after every melee, stab or spear attack.
    pub fn do_post_piercing_attack(user: &dyn EntityBase) {
        let Some(living) = user.get_living_entity() else {
            return;
        };
        let Some(weapon) = user.weapon_item() else {
            return;
        };
        let entity = user.get_entity();
        let world = entity.world.load_full();
        let owner = world.get_player_by_id(entity.entity_id);
        Self::run_iteration_on_item(&weapon, |enchantment, level| {
            for conditional in enchantment.effects.post_piercing_attack {
                // `entityContext(level, enchantmentLevel, user, user.position())`.
                let position = entity.pos.load();
                let params = LootContextParameters {
                    world: Some(&world),
                    this_entity: Some(user),
                    position: Some(position),
                    enchantment_level: Some(level),
                    ..Default::default()
                };
                if conditional.requirements.is_none_or(|requirements| {
                    crate::world::loot::test_enchantment_condition(requirements, &params)
                }) {
                    Self::apply_item_in_use_effect(
                        &world,
                        level,
                        &conditional.effect,
                        owner.as_ref(),
                        entity,
                        living,
                        &EquipmentSlot::MAIN_HAND,
                        position,
                    );
                }
            }
        });
    }

    /// An entity effect with an `EnchantedItemInUse` (the item in `slot` of `living`): item damage
    /// goes to that slot, the rest act on `entity` at `position`.
    #[allow(clippy::too_many_arguments)]
    fn apply_item_in_use_effect(
        world: &Arc<World>,
        level: i32,
        effect: &EnchantmentEntityEffect,
        owner: Option<&Arc<Player>>,
        entity: &Entity,
        living: &LivingEntity,
        slot: &EquipmentSlot,
        position: Vector3<f64>,
    ) {
        match effect {
            EnchantmentEntityEffect::AllOf(effects) => {
                for effect in *effects {
                    Self::apply_item_in_use_effect(
                        world, level, effect, owner, entity, living, slot, position,
                    );
                }
            }
            EnchantmentEntityEffect::ChangeItemDamage { amount } => {
                living.damage_equipped_item(world, slot, amount.calculate(level) as i32);
            }
            _ => effect.apply(world, level, owner, Some(entity), position),
        }
    }

    /// Applies the post-attack enchantment effects of the victim's equipment and the attacker's
    /// weapon, mirroring vanilla `doPostAttackEffectsWithItemSource`.
    pub fn on_post_attack(
        attacker: &dyn EntityBase,
        victim: &dyn EntityBase,
        weapon: &ItemStack,
        damage_type: DamageType,
    ) {
        let world = victim.get_entity().world.load_full();
        Self::apply_post_attack_effects(
            &world,
            victim,
            Some(weapon),
            Some(attacker),
            Some(attacker),
            damage_type,
        );
    }

    /// Vanilla `doPostAttackEffects`: the attacker's weapon item is the source, and an attack
    /// without a living attacker only runs the victim's own enchantments.
    pub fn do_post_attack_effects(
        victim: &dyn EntityBase,
        attacker: Option<&dyn EntityBase>,
        direct_entity: &dyn EntityBase,
        damage_type: DamageType,
    ) {
        let world = victim.get_entity().world.load_full();
        let weapon = attacker
            .filter(|attacker| attacker.get_living_entity().is_some())
            .and_then(EntityBase::weapon_item);
        Self::apply_post_attack_effects(
            &world,
            victim,
            weapon.as_ref(),
            attacker,
            Some(direct_entity),
            damage_type,
        );
    }

    fn equipped_stacks(
        living: &LivingEntity,
        player: Option<&Player>,
    ) -> Vec<(EquipmentSlot, ItemStack)> {
        player.map_or_else(
            || {
                living
                    .entity_equipment
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .equipment
                    .iter()
                    .map(|(slot, stack)| (slot.clone(), stack.clone()))
                    .collect()
            },
            |player| {
                let mut stacks = Vec::with_capacity(player.inventory.equipment_slots.len() + 1);
                stacks.push((EquipmentSlot::MAIN_HAND, player.inventory.held_item()));
                for (index, slot) in player.inventory.equipment_slots.iter() {
                    stacks.push((slot.clone(), player.inventory.get_stack(*index)));
                }
                stacks
            },
        )
    }

    fn requirements_match(
        requirements: Option<EnchantmentCondition>,
        params: &LootContextParameters<'_>,
        level: i32,
    ) -> bool {
        requirements.is_none_or(|requirements| {
            let params = LootContextParameters {
                enchantment_level: Some(level),
                ..params.clone()
            };
            crate::world::loot::test_enchantment_condition(requirements, &params)
        })
    }

    fn post_attack_target<'a>(
        affected: Option<EnchantmentTarget>,
        victim: &'a dyn EntityBase,
        attacker: Option<&'a dyn EntityBase>,
        direct_entity: Option<&'a dyn EntityBase>,
    ) -> Option<&'a Entity> {
        match affected? {
            EnchantmentTarget::Attacker => attacker.map(EntityBase::get_entity),
            EnchantmentTarget::DamagingEntity => direct_entity.map(EntityBase::get_entity),
            EnchantmentTarget::Victim => Some(victim.get_entity()),
        }
    }

    fn apply_post_attack_effect(
        world: &Arc<World>,
        level: i32,
        effect: &EnchantmentEntityEffect,
        owner: Option<&Arc<Player>>,
        target: &Entity,
        holder: &dyn EntityBase,
        slot: &EquipmentSlot,
    ) {
        match effect {
            EnchantmentEntityEffect::AllOf(effects) => {
                for effect in *effects {
                    Self::apply_post_attack_effect(
                        world, level, effect, owner, target, holder, slot,
                    );
                }
            }
            EnchantmentEntityEffect::ChangeItemDamage { amount } => {
                if let Some(living) = holder.get_living_entity() {
                    living.damage_equipped_item(world, slot, amount.calculate(level) as i32);
                }
            }
            EnchantmentEntityEffect::DamageEntity {
                min_damage,
                max_damage,
                damage_type,
            } => {
                let mut rng = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(get_seed()));
                let damage =
                    DamageEntity::new(min_damage.clone(), max_damage.clone(), *damage_type)
                        .calculate_damage(level, &mut rng);
                let damage_type = damage_type.copied().unwrap_or(DamageType::GENERIC);
                let target_entity = world
                    .get_player_by_id(target.entity_id)
                    .map(|p| p as Arc<dyn EntityBase>)
                    .or_else(|| world.get_entity_by_id(target.entity_id));
                if let Some(target_entity) = target_entity {
                    target_entity.damage_with_context(
                        target_entity.as_ref(),
                        damage,
                        damage_type,
                        None,
                        Some(holder),
                        Some(holder),
                    );
                }
            }
            _ => effect.apply(world, level, owner, Some(target), target.pos.load()),
        }
    }

    fn apply_post_attack_effects(
        world: &Arc<World>,
        victim: &dyn EntityBase,
        weapon: Option<&ItemStack>,
        attacker: Option<&dyn EntityBase>,
        direct_entity: Option<&dyn EntityBase>,
        damage_type: DamageType,
    ) {
        let victim_entity = victim.get_entity();
        let params = LootContextParameters {
            world: Some(world.as_ref()),
            this_entity: Some(victim),
            killer_entity: attacker,
            direct_killer_entity: direct_entity,
            position: Some(victim_entity.pos.load()),
            damage_type: Some(damage_type),
            ..Default::default()
        };

        if let Some(living) = victim.get_living_entity() {
            let owner = world.get_player_by_id(victim_entity.entity_id);
            for (slot, stack) in Self::equipped_stacks(living, owner.as_deref()) {
                Self::run_iteration_on_item(&stack, |enchantment, level| {
                    if !enchantment
                        .slots
                        .iter()
                        .any(|group| attribute_modifier_slot_matches(group, &slot))
                    {
                        return;
                    }
                    for targeted_effect in enchantment.get_post_attack_effects() {
                        if targeted_effect.enchanted != Some(EnchantmentTarget::Victim)
                            || !Self::requirements_match(
                                targeted_effect.requirements,
                                &params,
                                level,
                            )
                        {
                            continue;
                        }
                        if let Some(target) = Self::post_attack_target(
                            targeted_effect.affected,
                            victim,
                            attacker,
                            direct_entity,
                        ) {
                            Self::apply_post_attack_effect(
                                world,
                                level,
                                &targeted_effect.effect,
                                owner.as_ref(),
                                target,
                                victim,
                                &slot,
                            );
                        }
                    }
                });
            }
        }

        if let Some(weapon) = weapon
            && let Some(attacker) = attacker
        {
            let owner = world.get_player_by_id(attacker.get_entity().entity_id);
            Self::run_iteration_on_item(weapon, |enchantment, level| {
                if !enchantment
                    .slots
                    .iter()
                    .any(|group| attribute_modifier_slot_matches(group, &EquipmentSlot::MAIN_HAND))
                {
                    return;
                }
                for targeted_effect in enchantment.get_post_attack_effects() {
                    if targeted_effect.enchanted != Some(EnchantmentTarget::Attacker)
                        || !Self::requirements_match(targeted_effect.requirements, &params, level)
                    {
                        continue;
                    }
                    if let Some(target) = Self::post_attack_target(
                        targeted_effect.affected,
                        victim,
                        Some(attacker),
                        direct_entity,
                    ) {
                        Self::apply_post_attack_effect(
                            world,
                            level,
                            &targeted_effect.effect,
                            owner.as_ref(),
                            target,
                            attacker,
                            &EquipmentSlot::MAIN_HAND,
                        );
                    }
                }
            });
        }
    }

    /// Applies the `effects` whose requirements hold in `params` (vanilla
    /// `Enchantment.applyEffects` for a value effect component).
    fn process_value_effects(
        effects: &[pumpkin_data::enchantment::ConditionalEffect<
            pumpkin_data::enchantment::EnchantmentValueEffect,
        >],
        level: i32,
        value: f32,
        params: &LootContextParameters<'_>,
    ) -> f32 {
        effects.iter().fold(value, |value, effect| {
            if Self::requirements_match(effect.requirements, params, level) {
                effect.effect.process(level, value)
            } else {
                value
            }
        })
    }

    /// Vanilla `Enchantment.itemContext`: the stack as `TOOL`.
    fn item_context<'a>(world: Option<&'a World>, stack: &ItemStack) -> LootContextParameters<'a> {
        LootContextParameters {
            world,
            tool: Some(stack.clone()),
            ..Default::default()
        }
    }

    /// Vanilla `Enchantment.entityContext`: `entity` as `THIS_ENTITY` at its position.
    fn entity_context<'a>(
        world: &'a World,
        entity: &'a dyn EntityBase,
    ) -> LootContextParameters<'a> {
        LootContextParameters {
            world: Some(world),
            this_entity: Some(entity),
            position: Some(entity.get_entity().pos.load()),
            ..Default::default()
        }
    }

    /// Vanilla `Enchantment.damageContext`: the victim, its position and the damage source
    /// (`source` is the direct attacker, `cause` the one responsible).
    fn damage_context<'a>(
        world: &'a World,
        victim: &'a dyn EntityBase,
        damage_type: DamageType,
        source: Option<&'a dyn EntityBase>,
        cause: Option<&'a dyn EntityBase>,
    ) -> LootContextParameters<'a> {
        LootContextParameters {
            world: Some(world),
            this_entity: Some(victim),
            killer_entity: cause,
            direct_killer_entity: source,
            position: Some(victim.get_entity().pos.load()),
            damage_type: Some(damage_type),
            ..Default::default()
        }
    }

    /// Folds one value effect component of every enchantment on `stack` with `params`.
    fn process_item_value(
        stack: &ItemStack,
        value: f32,
        params: &LootContextParameters<'_>,
        effects: impl Fn(
            &'static Enchantment,
        ) -> &'static [pumpkin_data::enchantment::ConditionalEffect<
            pumpkin_data::enchantment::EnchantmentValueEffect,
        >],
    ) -> f32 {
        let mut value = value;
        Self::run_iteration_on_item(stack, |enchantment, level| {
            value = Self::process_value_effects(effects(enchantment), level, value, params);
        });
        value
    }

    /// Vanilla `EnchantmentHelper.hasTag`: whether any enchantment on `stack` is in the
    /// enchantment tag `tag` (datapack tags included).
    #[must_use]
    pub fn has_enchantment_in_tag(stack: &ItemStack, tag: &str) -> bool {
        let Some(values) =
            pumpkin_data::tag::get_tag(pumpkin_data::tag::RegistryKey::Enchantment, tag)
        else {
            return false;
        };
        let mut found = false;
        Self::run_iteration_on_item(stack, |enchantment, _| {
            let name = enchantment
                .name
                .strip_prefix("minecraft:")
                .unwrap_or(enchantment.name);
            found |= values
                .values()
                .iter()
                .any(|value| value.strip_prefix("minecraft:").unwrap_or(value) == name);
        });
        found
    }

    /// Lets `ItemStack::damage_item` (in `pumpkin-data`) test `item_damage` requirements in the
    /// item context.
    pub fn install_item_requirement_test() {
        pumpkin_data::enchantment_loader::set_item_requirement_test(
            |requirements, stack, level| {
                let params = LootContextParameters {
                    tool: Some(stack.clone()),
                    enchantment_level: Some(level),
                    ..Default::default()
                };
                crate::world::loot::test_enchantment_condition(requirements, &params)
            },
        );
    }

    /// Vanilla `EnchantmentHelper.processProjectileSpread` (entity context of the shooter).
    #[must_use]
    pub fn process_projectile_spread(
        weapon: &ItemStack,
        shooter: &dyn EntityBase,
        base_spread: f32,
    ) -> f32 {
        let world = shooter.get_entity().world.load();
        let params = Self::entity_context(&world, shooter);
        Self::process_item_value(weapon, base_spread, &params, |e| {
            e.effects.projectile_spread
        })
    }

    /// Vanilla `EnchantmentHelper.processProjectileCount` (entity context of the shooter).
    #[must_use]
    pub fn process_projectile_count(
        weapon: &ItemStack,
        shooter: &dyn EntityBase,
        base_count: usize,
    ) -> usize {
        let world = shooter.get_entity().world.load();
        let params = Self::entity_context(&world, shooter);
        let count = Self::process_item_value(weapon, base_count as f32, &params, |e| {
            e.effects.projectile_count
        });
        (count as i32).max(0) as usize
    }

    /// Vanilla `EnchantmentHelper.getPiercingCount`: the weapon's piercing effects tested
    /// against the ammo.
    #[must_use]
    pub fn process_projectile_piercing(world: &World, weapon: &ItemStack, ammo: &ItemStack) -> u8 {
        let params = Self::item_context(Some(world), ammo);
        let piercing =
            Self::process_item_value(weapon, 0.0, &params, |e| e.effects.projectile_piercing);
        (piercing as i32).clamp(0, i32::from(u8::MAX)) as u8
    }

    /// Vanilla `EnchantmentHelper.processAmmoUse`: the weapon's ammo use effects tested against
    /// the ammo (Infinity requires an arrow).
    #[must_use]
    pub fn process_ammo_use(
        world: Option<&World>,
        weapon: &ItemStack,
        projectile: &ItemStack,
        base_ammo: i32,
    ) -> i32 {
        let params = Self::item_context(world, projectile);
        Self::process_item_value(weapon, base_ammo as f32, &params, |e| e.effects.ammo_use) as i32
    }

    /// Modifies damage against a specific target type by enchantment identity. Only the unit
    /// tests still use it; the server goes through `modify_damage_for_hit`.
    #[must_use]
    pub fn modify_damage_against(
        weapon: &ItemStack,
        base_damage: f64,
        victim_type: Option<&'static EntityType>,
    ) -> f64 {
        let mut damage = base_damage;
        if let Some(enchantments) = weapon.get_data_component::<EnchantmentsImpl>() {
            for (enchantment, level) in enchantments.enchantment.iter() {
                enchantment.modify_damage_against(*level, &mut damage, victim_type);
            }
        }
        damage
    }

    /// Vanilla `EnchantmentHelper.modifyDamage`: the weapon's `minecraft:damage` effects whose
    /// requirements hold for this hit (`Enchantment.damageContext`: the victim, its position and
    /// the damage source). `source` is the direct attacker, `cause` the one responsible.
    #[must_use]
    pub fn modify_damage_for_hit(
        weapon: &ItemStack,
        base_damage: f64,
        victim: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> f64 {
        let world = victim.get_entity().world.load();
        let params = Self::damage_context(&world, victim, damage_type, source, cause);
        f64::from(Self::process_item_value(
            weapon,
            base_damage as f32,
            &params,
            |e| e.effects.damage,
        ))
    }

    /// Vanilla `EnchantmentHelper.getDamageProtection`: the `minecraft:damage_protection`
    /// effects of everything `victim` has equipped in a slot of the enchantment, whose
    /// requirements hold for the damage.
    #[must_use]
    pub fn damage_protection(
        living: &LivingEntity,
        victim: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> f32 {
        let world = victim.get_entity().world.load();
        let params = Self::damage_context(&world, victim, damage_type, source, cause);
        let mut protection = 0.0;
        for (slot, stack) in Self::equipped_stacks(living, victim.get_player()) {
            Self::run_iteration_on_item(&stack, |enchantment, level| {
                if !enchantment
                    .slots
                    .iter()
                    .any(|group| attribute_modifier_slot_matches(group, &slot))
                {
                    return;
                }
                for effect in enchantment.effects.damage_protection {
                    if Self::requirements_match(effect.requirements, &params, level) {
                        protection = effect.effect.process(level, protection);
                    }
                }
            });
        }
        protection
    }

    /// Applies post-attack enchantment effects for a projectile with `weapon` hitting `victim`.
    pub fn on_projectile_post_attack(
        world: &Arc<World>,
        projectile: &Entity,
        owner: Option<&dyn EntityBase>,
        victim: &dyn EntityBase,
        weapon: &ItemStack,
        damage_type: DamageType,
    ) {
        let attacker = owner.unwrap_or(projectile);
        Self::apply_post_attack_effects(
            world,
            victim,
            Some(weapon),
            Some(attacker),
            Some(projectile),
            damage_type,
        );
    }

    /// Vanilla `BlockPos.clampLocationWithin`: `location` moved just inside the block.
    #[must_use]
    pub fn clamp_location_within(pos: &BlockPos, location: Vector3<f64>) -> Vector3<f64> {
        const EPSILON: f64 = 1.0e-5f32 as f64;
        let clamp = |value: f64, block: i32| {
            let min = f64::from(block);
            value.clamp(min + EPSILON, min + 1.0 - EPSILON)
        };
        Vector3::new(
            clamp(location.x, pos.0.x),
            clamp(location.y, pos.0.y),
            clamp(location.z, pos.0.z),
        )
    }

    /// Vanilla `EnchantmentHelper.modifyFallBasedDamage` (Density), in the damage context.
    #[must_use]
    pub fn modify_fall_based_damage(
        weapon: &ItemStack,
        base_damage: f64,
        victim: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> f64 {
        let world = victim.get_entity().world.load();
        let params = Self::damage_context(&world, victim, damage_type, source, cause);
        f64::from(Self::process_item_value(
            weapon,
            base_damage as f32,
            &params,
            |e| e.effects.smash_damage_per_fallen_block,
        ))
    }

    /// Vanilla `EnchantmentHelper.modifyKnockback` (Knockback, Punch), in the damage context.
    #[must_use]
    pub fn modify_knockback(
        weapon: &ItemStack,
        base_knockback: f32,
        victim: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> f32 {
        let world = victim.get_entity().world.load();
        let params = Self::damage_context(&world, victim, damage_type, source, cause);
        Self::process_item_value(weapon, base_knockback, &params, |e| e.effects.knockback)
    }

    /// Vanilla `EnchantmentHelper.modifyArmorEffectiveness` (Breach): changes the armor
    /// fraction itself, in the damage context.
    #[must_use]
    pub fn modify_armor_effectiveness(
        weapon: &ItemStack,
        armor_fraction: f32,
        victim: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> f32 {
        let world = victim.get_entity().world.load();
        let params = Self::damage_context(&world, victim, damage_type, source, cause);
        Self::process_item_value(weapon, armor_fraction, &params, |e| {
            e.effects.armor_effectiveness
        })
    }

    /// Vanilla `CrossbowItem.getChargeDuration`: 1.25 seconds, changed by the enchantments, in
    /// whole ticks.
    #[must_use]
    pub fn crossbow_charge_duration(crossbow: &ItemStack) -> i32 {
        let mut seconds = 1.25f32;
        Self::run_iteration_on_item(crossbow, |enchantment, level| {
            enchantment.modify_crossbow_charge_time(level, &mut seconds);
        });
        (seconds.max(0.0) * 20.0).floor() as i32
    }

    /// Vanilla `EnchantmentHelper.processBlockExperience` (Silk Touch sets it to 0).
    #[must_use]
    pub fn process_block_experience(world: &World, tool: &ItemStack, base_xp: i32) -> i32 {
        let params = Self::item_context(Some(world), tool);
        Self::process_item_value(tool, base_xp as f32, &params, |e| {
            e.effects.block_experience
        }) as i32
    }

    /// Vanilla `EnchantmentHelper.processMobExperience`: `mob_experience` effects of every
    /// item the killer has equipped, in the slots each enchantment is active in, in the entity
    /// context of the killed mob.
    #[must_use]
    pub fn process_mob_experience(
        killer: Option<&dyn crate::entity::EntityBase>,
        killed: &dyn EntityBase,
        base_xp: i32,
    ) -> i32 {
        let Some(killer) = killer else {
            return base_xp;
        };
        let Some(living) = killer.get_living_entity() else {
            return base_xp;
        };
        let world = killed.get_entity().world.load();
        let params = Self::entity_context(&world, killed);
        let mut xp = base_xp as f32;
        for (slot, stack) in Self::equipped_stacks(living, killer.get_player()) {
            Self::run_iteration_on_item(&stack, |enchantment, level| {
                if enchantment
                    .slots
                    .iter()
                    .any(|group| attribute_modifier_slot_matches(group, &slot))
                {
                    xp = Self::process_value_effects(
                        enchantment.effects.mob_experience,
                        level,
                        xp,
                        &params,
                    );
                }
            });
        }
        xp as i32
    }

    /// Vanilla `EnchantmentHelper.modifyDurabilityToRepairFromXp` (Mending), item context.
    #[must_use]
    pub fn modify_durability_to_repair_from_xp(
        world: &World,
        item: &ItemStack,
        base_repair: f32,
    ) -> f32 {
        let params = Self::item_context(Some(world), item);
        Self::process_item_value(item, base_repair, &params, |e| e.effects.repair_with_xp)
    }

    /// Vanilla `EnchantmentHelper.getTridentReturnToOwnerAcceleration` (Loyalty), in the
    /// entity context of the thrown trident.
    #[must_use]
    pub fn modify_trident_return_acceleration(
        trident_stack: &ItemStack,
        trident: &dyn EntityBase,
        base_accel: f32,
    ) -> f32 {
        let world = trident.get_entity().world.load();
        let params = Self::entity_context(&world, trident);
        Self::process_item_value(trident_stack, base_accel, &params, |e| {
            e.effects.trident_return_acceleration
        })
    }

    /// Vanilla `EnchantmentHelper.getTridentSpinAttackStrength` (Riptide; no requirements).
    #[must_use]
    pub fn modify_trident_spin_attack_strength(trident: &ItemStack, base_strength: f32) -> f32 {
        let mut strength = base_strength;
        if let Some(enchantments) = trident.get_data_component::<EnchantmentsImpl>() {
            for (enchantment, level) in enchantments.enchantment.iter() {
                enchantment.modify_trident_spin_attack_strength(*level, &mut strength);
            }
        }
        strength
    }

    /// Vanilla `EnchantmentHelper.getFishingTimeReduction` (Lure), entity context of the fisher.
    #[must_use]
    pub fn modify_fishing_time_reduction(rod: &ItemStack, fisher: &dyn EntityBase) -> f32 {
        let world = fisher.get_entity().world.load();
        let params = Self::entity_context(&world, fisher);
        Self::process_item_value(rod, 0.0, &params, |e| e.effects.fishing_time_reduction)
    }

    /// Vanilla `EnchantmentHelper.getFishingLuckBonus` (Luck of the Sea): `max(0, (int) value)`.
    #[must_use]
    pub fn modify_fishing_luck_bonus(rod: &ItemStack, fisher: &dyn EntityBase) -> i32 {
        let world = fisher.get_entity().world.load();
        let params = Self::entity_context(&world, fisher);
        (Self::process_item_value(rod, 0.0, &params, |e| e.effects.fishing_luck_bonus) as i32)
            .max(0)
    }

    /// Vanilla `EnchantmentHelper.processEquipmentDropChance`: `equipment_drops` effects of
    /// the dying entity's own equipment (enchanted victim) and then of the killer's (enchanted
    /// attacker), each affecting the victim, in the damage context of the killing blow.
    #[must_use]
    pub fn process_equipment_drop_chance(
        victim: &dyn EntityBase,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
        chance: f32,
    ) -> f32 {
        let world = victim.get_entity().world.load();
        let params = Self::damage_context(&world, victim, damage_type, source, cause);
        let mut chance = chance;
        let mut apply = |holder: &dyn EntityBase, enchanted: EnchantmentTarget| {
            let Some(living) = holder.get_living_entity() else {
                return;
            };
            for (slot, stack) in Self::equipped_stacks(living, holder.get_player()) {
                Self::run_iteration_on_item(&stack, |enchantment, level| {
                    if !enchantment
                        .slots
                        .iter()
                        .any(|group| attribute_modifier_slot_matches(group, &slot))
                    {
                        return;
                    }
                    for effect in enchantment.effects.equipment_drops {
                        // `equipment_drops` always affects the victim.
                        if effect.enchanted == Some(enchanted)
                            && effect
                                .affected
                                .is_none_or(|affected| affected == EnchantmentTarget::Victim)
                            && Self::requirements_match(effect.requirements, &params, level)
                        {
                            chance = effect.effect.process(level, chance);
                        }
                    }
                });
            }
        };
        apply(victim, EnchantmentTarget::Victim);
        if let Some(attacker) = cause {
            apply(attacker, EnchantmentTarget::Attacker);
        }
        chance
    }

    /// Vanilla `EnchantmentHelper.runLocationChangedEffects(ServerLevel, LivingEntity)`.
    pub fn run_location_changed_effects(caller: &dyn EntityBase, living: &LivingEntity) {
        for (slot, stack) in Self::equipped_stacks(living, caller.get_player()) {
            Self::run_location_changed_effects_in_slot(caller, living, &stack, &slot);
        }
    }

    /// Vanilla `EnchantmentHelper.runLocationChangedEffects(ServerLevel, ItemStack, LivingEntity,
    /// EquipmentSlot)`.
    pub fn run_location_changed_effects_in_slot(
        caller: &dyn EntityBase,
        living: &LivingEntity,
        stack: &ItemStack,
        slot: &EquipmentSlot,
    ) {
        let world = living.entity.world.load_full();
        Self::run_iteration_on_item(stack, |enchantment, level| {
            Self::enchantment_location_changed(&world, caller, living, enchantment, level, slot);
        });
    }

    fn active_location_effects(
        living: &LivingEntity,
        slot: &EquipmentSlot,
        enchantment: &'static Enchantment,
    ) -> Vec<usize> {
        living
            .active_location_enchantments
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(slot)
            .and_then(|active| active.iter().find(|(e, _)| e.id == enchantment.id))
            .map(|(_, effects)| effects.clone())
            .unwrap_or_default()
    }

    /// Records whether location-changed effect `index` of `enchantment` in `slot` is on;
    /// empty entries are dropped like vanilla's.
    fn set_location_effect_active(
        living: &LivingEntity,
        slot: &EquipmentSlot,
        enchantment: &'static Enchantment,
        index: usize,
        active: bool,
    ) -> bool {
        let mut map = living
            .active_location_enchantments
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entries = map.entry(slot.clone()).or_default();
        let position = entries.iter().position(|(e, _)| e.id == enchantment.id);
        let changed = match (position, active) {
            (Some(i), true) => {
                if entries[i].1.contains(&index) {
                    false
                } else {
                    entries[i].1.push(index);
                    true
                }
            }
            (None, true) => {
                entries.push((enchantment, vec![index]));
                true
            }
            (Some(i), false) => {
                let before = entries[i].1.len();
                entries[i].1.retain(|&e| e != index);
                let changed = entries[i].1.len() != before;
                if entries[i].1.is_empty() {
                    entries.remove(i);
                }
                changed
            }
            (None, false) => false,
        };
        if entries.is_empty() {
            map.remove(slot);
        }
        changed
    }

    /// Vanilla `Enchantment.runLocationChangedEffects`.
    fn enchantment_location_changed(
        world: &Arc<World>,
        caller: &dyn EntityBase,
        living: &LivingEntity,
        enchantment: &'static Enchantment,
        level: i32,
        slot: &EquipmentSlot,
    ) {
        if !enchantment
            .slots
            .iter()
            .any(|s| attribute_modifier_slot_matches(s, slot))
        {
            let removed = {
                let mut map = living
                    .active_location_enchantments
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let removed = map.get_mut(slot).and_then(|entries| {
                    entries
                        .iter()
                        .position(|(e, _)| e.id == enchantment.id)
                        .map(|i| entries.remove(i).1)
                });
                if map.get(slot).is_some_and(Vec::is_empty) {
                    map.remove(slot);
                }
                removed
            };
            for index in removed.unwrap_or_default() {
                if let Some(effect) = enchantment.effects.location_changed.get(index) {
                    Self::location_effect_deactivated(&effect.effect, living, slot);
                }
            }
            return;
        }

        let position = living.entity.pos.load();
        for (index, conditional) in enchantment.effects.location_changed.iter().enumerate() {
            let was_active =
                Self::active_location_effects(living, slot, enchantment).contains(&index);
            let params = LootContextParameters {
                world: Some(world),
                this_entity: Some(caller),
                position: Some(position),
                enchantment_level: Some(level),
                enchantment_active: Some(was_active),
                ..Default::default()
            };
            let matches = conditional.requirements.is_none_or(|requirements| {
                crate::world::loot::test_enchantment_condition(requirements, &params)
            });
            if matches {
                if !was_active {
                    Self::set_location_effect_active(living, slot, enchantment, index, true);
                }
                Self::location_effect_changed(
                    world,
                    level,
                    &conditional.effect,
                    caller,
                    living,
                    slot,
                    position,
                    !was_active,
                );
            } else if Self::set_location_effect_active(living, slot, enchantment, index, false) {
                Self::location_effect_deactivated(&conditional.effect, living, slot);
            }
        }
    }

    /// Vanilla `EnchantmentLocationBasedEffect.onChangedBlock`: attributes only go on when the
    /// effect becomes active; entity effects run every time.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn location_effect_changed(
        world: &Arc<World>,
        level: i32,
        effect: &EnchantmentEntityEffect,
        caller: &dyn EntityBase,
        living: &LivingEntity,
        slot: &EquipmentSlot,
        position: Vector3<f64>,
        newly_active: bool,
    ) {
        match effect {
            EnchantmentEntityEffect::AllOf(effects) => {
                for effect in *effects {
                    Self::location_effect_changed(
                        world,
                        level,
                        effect,
                        caller,
                        living,
                        slot,
                        position,
                        newly_active,
                    );
                }
            }
            EnchantmentEntityEffect::Attribute(attribute) => {
                if newly_active {
                    let id = format!(
                        "{}/{}",
                        attribute.id,
                        crate::entity::living::equipment_slot_name(slot)
                    );
                    let amount = f64::from(attribute.amount.calculate(level));
                    let operation = match attribute.operation {
                        Operation::AddValue => ModifierOperation::Add,
                        Operation::AddMultipliedBase => ModifierOperation::MultiplyBase,
                        Operation::AddMultipliedTotal => ModifierOperation::MultiplyTotal,
                    };
                    living.update_attribute(attribute.attribute, |instance| {
                        instance.add_or_replace_modifier(Modifier {
                            id,
                            amount,
                            operation,
                        });
                    });
                }
            }
            EnchantmentEntityEffect::ChangeItemDamage { amount } => {
                living.damage_equipped_item(world, slot, amount.calculate(level) as i32);
            }
            _ => effect.apply(world, level, None, Some(caller.get_entity()), position),
        }
    }

    /// Vanilla `EnchantmentLocationBasedEffect.onDeactivated`: only attributes undo anything.
    pub(crate) fn location_effect_deactivated(
        effect: &EnchantmentEntityEffect,
        living: &LivingEntity,
        slot: &EquipmentSlot,
    ) {
        match effect {
            EnchantmentEntityEffect::AllOf(effects) => {
                for effect in *effects {
                    Self::location_effect_deactivated(effect, living, slot);
                }
            }
            EnchantmentEntityEffect::Attribute(attribute) => {
                let id = format!(
                    "{}/{}",
                    attribute.id,
                    crate::entity::living::equipment_slot_name(slot)
                );
                living.update_attribute(attribute.attribute, |instance| {
                    instance.remove_modifier(&id);
                });
            }
            _ => {}
        }
    }

    /// Vanilla `EnchantmentHelper.stopLocationBasedEffects(ItemStack, LivingEntity,
    /// EquipmentSlot)`: every effect still on in `slot` is turned off.
    pub fn stop_location_based_effects_in_slot(living: &LivingEntity, slot: &EquipmentSlot) {
        let removed = living
            .active_location_enchantments
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(slot);
        for (enchantment, indices) in removed.unwrap_or_default() {
            for index in indices {
                if let Some(effect) = enchantment.effects.location_changed.get(index) {
                    Self::location_effect_deactivated(&effect.effect, living, slot);
                }
            }
        }
    }

    /// Vanilla `EnchantmentHelper.stopLocationBasedEffects(LivingEntity)`.
    pub fn stop_location_based_effects(living: &LivingEntity) {
        let slots: Vec<EquipmentSlot> = living
            .active_location_enchantments
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .keys()
            .cloned()
            .collect();
        for slot in slots {
            Self::stop_location_based_effects_in_slot(living, &slot);
        }
    }

    /// Vanilla `EnchantmentHelper.onHitBlock`: `entity` (a projectile or the attacking player)
    /// hits a block with `weapon` at `position`. `holder` has the weapon in a slot, when it is
    /// held.
    pub fn on_hit_block(
        weapon: &ItemStack,
        entity: &dyn EntityBase,
        owner: Option<&Arc<Player>>,
        holder: Option<(&LivingEntity, &EquipmentSlot)>,
        position: Vector3<f64>,
        block_state: &'static pumpkin_data::BlockState,
    ) {
        let base = entity.get_entity();
        let world = base.world.load_full();
        Self::run_iteration_on_item(weapon, |enchantment, level| {
            for conditional in enchantment.effects.hit_block {
                // `Enchantment.blockHitContext`
                let params = LootContextParameters {
                    position: Some(position),
                    block_state: Some(block_state),
                    ..Self::entity_context(&world, entity)
                };
                if !Self::requirements_match(conditional.requirements, &params, level) {
                    continue;
                }
                if let Some((living, slot)) = holder {
                    Self::apply_item_in_use_effect(
                        &world,
                        level,
                        &conditional.effect,
                        owner,
                        base,
                        living,
                        slot,
                        position,
                    );
                } else {
                    conditional
                        .effect
                        .apply(&world, level, owner, Some(base), position);
                }
            }
        });
    }

    /// The enchantments `wanted` picks on the equipment of `living`, in slots they work in
    /// (vanilla `runIterationOnEquipment`).
    fn equipped_enchantments(
        living: &LivingEntity,
        player: Option<&Player>,
        wanted: fn(&Enchantment) -> bool,
    ) -> Vec<(EquipmentSlot, &'static Enchantment, i32)> {
        let mut found = Vec::new();
        let mut collect = |slot: &EquipmentSlot, stack: &ItemStack| {
            Self::run_iteration_on_item(stack, |enchantment, level| {
                if wanted(enchantment)
                    && enchantment
                        .slots
                        .iter()
                        .any(|group| attribute_modifier_slot_matches(group, slot))
                {
                    found.push((slot.clone(), enchantment, level));
                }
            });
        };
        if let Some(player) = player {
            collect(&EquipmentSlot::MAIN_HAND, &player.inventory.held_item());
            for (index, slot) in player.inventory.equipment_slots.iter() {
                collect(slot, &player.inventory.get_stack(*index));
            }
        } else {
            let equipment = living
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for (slot, stack) in &equipment.equipment {
                collect(slot, stack);
            }
        }
        found
    }

    /// Vanilla `EnchantmentHelper.tickEffects`: Soul Speed's particles and sound.
    pub fn tick_effects(caller: &dyn EntityBase, living: &LivingEntity) {
        let enchantments =
            Self::equipped_enchantments(living, caller.get_player(), |enchantment| {
                !enchantment.effects.tick.is_empty()
            });
        if enchantments.is_empty() {
            return;
        }
        let entity = &living.entity;
        let world = entity.world.load_full();
        let owner = world.get_player_by_id(entity.entity_id);
        for (slot, enchantment, level) in enchantments {
            for conditional in enchantment.effects.tick {
                let params = Self::entity_context(&world, caller);
                if Self::requirements_match(conditional.requirements, &params, level) {
                    Self::apply_item_in_use_effect(
                        &world,
                        level,
                        &conditional.effect,
                        owner.as_ref(),
                        entity,
                        living,
                        &slot,
                        entity.pos.load(),
                    );
                }
            }
        }
    }

    /// Vanilla `EnchantmentHelper.isImmuneToDamage`: Frost Walker against magma and campfires.
    #[must_use]
    pub fn is_immune_to_damage(
        victim: &dyn EntityBase,
        living: &LivingEntity,
        damage_type: DamageType,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        let enchantments =
            Self::equipped_enchantments(living, victim.get_player(), |enchantment| {
                !enchantment.effects.damage_immunity.is_empty()
            });
        if enchantments.is_empty() {
            return false;
        }
        let world = living.entity.world.load_full();
        let params = Self::damage_context(&world, victim, damage_type, source, cause);
        enchantments.into_iter().any(|(_, enchantment, level)| {
            enchantment
                .effects
                .damage_immunity
                .iter()
                .any(|immunity| Self::requirements_match(immunity.requirements, &params, level))
        })
    }

    /// Vanilla `EnchantmentHelper.pickHighestLevel`: the entry of `list` for the highest level of
    /// an enchantment that has one.
    #[must_use]
    pub fn pick_highest_level<T: 'static>(
        stack: &ItemStack,
        list: fn(&Enchantment) -> &'static [T],
    ) -> Option<&'static T> {
        let mut best: Option<(&'static [T], i32)> = None;
        Self::run_iteration_on_item(stack, |enchantment, level| {
            let list = list(enchantment);
            if !list.is_empty() && best.is_none_or(|(_, highest)| level > highest) {
                best = Some((list, level));
            }
        });
        let (list, level) = best?;
        list.get(usize::try_from(level.max(1)).ok()?.min(list.len()) - 1)
    }
}
