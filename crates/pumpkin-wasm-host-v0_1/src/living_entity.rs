use std::sync::Arc;
use wasmtime::component::{Access, HasSelf, Resource};

use crate::pumpkin::plugin::{
    attributes::{
        Attribute, AttributeModifier as WitAttributeModifier,
        ModifierOperation as WitModifierOperation,
    },
    damage_types::DamageType as WitDamageType,
    item_stack::ItemStack as WitHostItemStack,
    text::TextComponent,
    world::{
        Entity, EquipmentSlot as WitEquipmentSlot, HostLivingEntity,
        LivingEntity as WitLivingEntity, Mob as WitMob,
    },
};
use pumpkin_wasm_host_common::state::PluginHostState;

fn active_plugin(
    state: &PluginHostState,
) -> wasmtime::Result<Arc<pumpkin_wasm_host_common::plugin::WasmPlugin>> {
    state
        .plugin
        .as_ref()
        .and_then(std::sync::Weak::upgrade)
        .ok_or_else(|| wasmtime::Error::msg("Plugin instance not available"))
}

#[must_use]
pub const fn from_wit_attribute(attr: Attribute) -> &'static pumpkin_data::attributes::Attributes {
    use pumpkin_data::attributes::Attributes;
    match attr {
        Attribute::AirDragModifier => &Attributes::AIR_DRAG_MODIFIER,
        Attribute::Armor => &Attributes::ARMOR,
        Attribute::ArmorToughness => &Attributes::ARMOR_TOUGHNESS,
        Attribute::AttackDamage => &Attributes::ATTACK_DAMAGE,
        Attribute::AttackKnockback => &Attributes::ATTACK_KNOCKBACK,
        Attribute::AttackSpeed => &Attributes::ATTACK_SPEED,
        Attribute::BelowNameDistance => &Attributes::BELOW_NAME_DISTANCE,
        Attribute::BlockBreakSpeed => &Attributes::BLOCK_BREAK_SPEED,
        Attribute::BlockInteractionRange => &Attributes::BLOCK_INTERACTION_RANGE,
        Attribute::Bounciness => &Attributes::BOUNCINESS,
        Attribute::BurningTime => &Attributes::BURNING_TIME,
        Attribute::CameraDistance => &Attributes::CAMERA_DISTANCE,
        Attribute::ExplosionKnockbackResistance => &Attributes::EXPLOSION_KNOCKBACK_RESISTANCE,
        Attribute::EntityInteractionRange => &Attributes::ENTITY_INTERACTION_RANGE,
        Attribute::FallDamageMultiplier => &Attributes::FALL_DAMAGE_MULTIPLIER,
        Attribute::FlyingSpeed => &Attributes::FLYING_SPEED,
        Attribute::FollowRange => &Attributes::FOLLOW_RANGE,
        Attribute::FrictionModifier => &Attributes::FRICTION_MODIFIER,
        Attribute::Gravity => &Attributes::GRAVITY,
        Attribute::JumpStrength => &Attributes::JUMP_STRENGTH,
        Attribute::KnockbackResistance => &Attributes::KNOCKBACK_RESISTANCE,
        Attribute::Luck => &Attributes::LUCK,
        Attribute::MaxAbsorption => &Attributes::MAX_ABSORPTION,
        Attribute::MaxHealth => &Attributes::MAX_HEALTH,
        Attribute::MiningEfficiency => &Attributes::MINING_EFFICIENCY,
        Attribute::MovementEfficiency => &Attributes::MOVEMENT_EFFICIENCY,
        Attribute::MovementSpeed => &Attributes::MOVEMENT_SPEED,
        Attribute::NameTagDistance => &Attributes::NAME_TAG_DISTANCE,
        Attribute::OxygenBonus => &Attributes::OXYGEN_BONUS,
        Attribute::SafeFallDistance => &Attributes::SAFE_FALL_DISTANCE,
        Attribute::Scale => &Attributes::SCALE,
        Attribute::SneakingSpeed => &Attributes::SNEAKING_SPEED,
        Attribute::SpawnReinforcements => &Attributes::SPAWN_REINFORCEMENTS,
        Attribute::StepHeight => &Attributes::STEP_HEIGHT,
        Attribute::SubmergedMiningSpeed => &Attributes::SUBMERGED_MINING_SPEED,
        Attribute::SweepingDamageRatio => &Attributes::SWEEPING_DAMAGE_RATIO,
        Attribute::TemptRange => &Attributes::TEMPT_RANGE,
        Attribute::WaterMovementEfficiency => &Attributes::WATER_MOVEMENT_EFFICIENCY,
        Attribute::WaypointTransmitRange => &Attributes::WAYPOINT_TRANSMIT_RANGE,
        Attribute::WaypointReceiveRange => &Attributes::WAYPOINT_RECEIVE_RANGE,
    }
}

#[must_use]
pub const fn from_wit_modifier_op(
    op: WitModifierOperation,
) -> pumpkin_core::entity::attributes::ModifierOperation {
    match op {
        WitModifierOperation::Add => pumpkin_core::entity::attributes::ModifierOperation::Add,
        WitModifierOperation::MultiplyBase => {
            pumpkin_core::entity::attributes::ModifierOperation::MultiplyBase
        }
        WitModifierOperation::MultiplyTotal => {
            pumpkin_core::entity::attributes::ModifierOperation::MultiplyTotal
        }
    }
}

#[must_use]
pub const fn to_wit_modifier_op(
    op: pumpkin_core::entity::attributes::ModifierOperation,
) -> WitModifierOperation {
    match op {
        pumpkin_core::entity::attributes::ModifierOperation::Add => WitModifierOperation::Add,
        pumpkin_core::entity::attributes::ModifierOperation::MultiplyBase => {
            WitModifierOperation::MultiplyBase
        }
        pumpkin_core::entity::attributes::ModifierOperation::MultiplyTotal => {
            WitModifierOperation::MultiplyTotal
        }
    }
}

#[must_use]
pub const fn from_wit_equipment_slot(
    slot: WitEquipmentSlot,
) -> pumpkin_data::data_component_impl::EquipmentSlot {
    use pumpkin_data::data_component_impl::EquipmentSlot;
    match slot {
        WitEquipmentSlot::MainHand => EquipmentSlot::MAIN_HAND,
        WitEquipmentSlot::OffHand => EquipmentSlot::OFF_HAND,
        WitEquipmentSlot::Feet => EquipmentSlot::FEET,
        WitEquipmentSlot::Legs => EquipmentSlot::LEGS,
        WitEquipmentSlot::Chest => EquipmentSlot::CHEST,
        WitEquipmentSlot::Head => EquipmentSlot::HEAD,
        WitEquipmentSlot::Body => EquipmentSlot::BODY,
        WitEquipmentSlot::Saddle => EquipmentSlot::SADDLE,
    }
}

#[must_use]
pub const fn to_wit_damage_type(damage_type: &pumpkin_data::damage::DamageType) -> WitDamageType {
    // SAFETY: WIT enum is generated in the same order as the internal enum / id
    unsafe { std::mem::transmute(damage_type.id) }
}

#[must_use]
pub fn from_wit_damage_type(wit: WitDamageType) -> pumpkin_data::damage::DamageType {
    pumpkin_data::damage::DamageType::from_id(wit as u8)
        .unwrap_or(pumpkin_data::damage::DamageType::GENERIC)
}

impl HostLivingEntity for PluginHostState {
    fn has_line_of_sight(
        &mut self,
        this: Resource<WitLivingEntity>,
        other: Resource<Entity>,
    ) -> wasmtime::Result<bool> {
        let entity = self.get(&this)?.clone();
        let other = self.get(&other)?.clone();
        let (me, them) = (entity.get_entity(), other.get_entity());
        // Vanilla `LivingEntity.hasLineOfSight(entity)`.
        if !Arc::ptr_eq(&me.world.load_full(), &them.world.load_full()) {
            return Ok(false);
        }
        let from = me.get_eye_pos();
        let to = them.get_eye_pos();
        let distance = from.squared_distance_to_vec(&to).sqrt();
        if distance.is_nan() || distance > 128.0 {
            return Ok(false);
        }
        Ok(me
            .world
            .load()
            .clip(&pumpkin_world::clip::ClipContext::new(
                from,
                to,
                pumpkin_world::clip::ClipBlock::Collider,
                pumpkin_world::clip::ClipFluid::None,
            ))
            .is_miss)
    }

    fn get_active_item(
        &mut self,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<Option<Resource<WitHostItemStack>>> {
        let entity = self.get(&this)?.clone();
        let stack = entity
            .get_living_entity()
            .and_then(|living| {
                living
                    .item_in_use
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone()
            })
            .filter(|stack| !stack.is_empty());
        stack
            .map(|stack| self.add(Arc::new(tokio::sync::Mutex::new(stack))))
            .transpose()
    }

    fn get_active_item_hand(
        &mut self,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<Option<crate::pumpkin::plugin::common::Hand>> {
        let entity = self.get(&this)?;
        let Some(living) = entity.get_living_entity() else {
            return Ok(None);
        };
        if !is_using_item(living) {
            return Ok(None);
        }
        let hand = *living
            .active_hand
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(hand.map(|hand| match hand {
            pumpkin_util::Hand::Left => crate::pumpkin::plugin::common::Hand::Left,
            pumpkin_util::Hand::Right => crate::pumpkin::plugin::common::Hand::Right,
        }))
    }

    fn get_active_item_remaining_ticks(
        &mut self,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<i32> {
        let entity = self.get(&this)?;
        Ok(entity.get_living_entity().map_or(0, |living| {
            if is_using_item(living) {
                living
                    .item_use_time
                    .load(std::sync::atomic::Ordering::Relaxed)
            } else {
                0
            }
        }))
    }

    fn is_hand_raised(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<bool> {
        let entity = self.get(&this)?;
        Ok(entity.get_living_entity().is_some_and(is_using_item))
    }

    fn get_arrows_in_body(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<i32> {
        let entity = self.get(&this)?;
        Ok(entity.get_living_entity().map_or(
            0,
            pumpkin_core::entity::living::LivingEntity::get_arrow_count,
        ))
    }

    fn set_arrows_in_body(
        &mut self,
        this: Resource<WitLivingEntity>,
        count: i32,
        fire_event: bool,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            let count = count.max(0);
            if fire_event {
                living.set_arrow_count(count);
            } else {
                living.set_arrow_count_silent(count);
            }
        }
        Ok(())
    }

    fn get_bee_stingers_in_body(
        &mut self,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<i32> {
        let entity = self.get(&this)?;
        Ok(entity.get_living_entity().map_or(
            0,
            pumpkin_core::entity::living::LivingEntity::get_stinger_count,
        ))
    }

    fn set_bee_stingers_in_body(
        &mut self,
        this: Resource<WitLivingEntity>,
        count: i32,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            living.set_stinger_count(count.max(0));
        }
        Ok(())
    }

    fn get_killer(
        &mut self,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<Option<Resource<Entity>>> {
        let entity = self.get(&this)?.clone();
        let killer = entity
            .get_living_entity()
            .and_then(pumpkin_core::entity::living::LivingEntity::get_last_hurt_by_player);
        killer
            .map(|player| self.add(player as Arc<dyn pumpkin_core::entity::EntityBase>))
            .transpose()
    }

    fn launch_projectile(
        &mut self,
        this: Resource<WitLivingEntity>,
        kind: crate::pumpkin::plugin::world::ProjectileKind,
        velocity: Option<crate::pumpkin::plugin::common::Position>,
    ) -> wasmtime::Result<Option<Resource<Entity>>> {
        use crate::pumpkin::plugin::world::ProjectileKind as K;
        use pumpkin_core::entity::projectile::launch::{LaunchKind, launch_projectile};
        let shooter = self.get(&this)?.clone();
        let kind = match kind {
            K::Arrow => LaunchKind::Arrow,
            K::Snowball => LaunchKind::Snowball,
            K::Egg => LaunchKind::Egg,
            K::EnderPearl => LaunchKind::EnderPearl,
            K::SplashPotion => LaunchKind::SplashPotion,
            K::Fireball => LaunchKind::Fireball,
            K::SmallFireball => LaunchKind::SmallFireball,
            K::Trident => LaunchKind::Trident,
            K::WindCharge => LaunchKind::WindCharge,
        };
        let velocity = velocity.map(crate::events::from_wasm_position);
        launch_projectile(shooter.as_ref(), kind, None, velocity)
            .map(|projectile| self.add(projectile))
            .transpose()
    }

    fn as_entity(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<Resource<Entity>> {
        self.add(self.get(&this)?.clone())
    }

    fn as_mob(
        &mut self,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<Option<Resource<WitMob>>> {
        let entity = self.get(&this)?;
        if entity.get_mob().is_some() {
            Ok(Some(self.add(entity.clone())?))
        } else {
            Ok(None)
        }
    }

    fn is_mob(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<bool> {
        let entity = self.get(&this)?;
        Ok(entity.get_mob().is_some())
    }

    fn get_health(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<f32> {
        let entity = self.get(&this)?;
        Ok(entity
            .get_living_entity()
            .map_or(0.0, |living| living.health.load()))
    }

    fn set_health(&mut self, this: Resource<WitLivingEntity>, health: f32) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            living.health.store(health);
        }
        Ok(())
    }

    fn get_max_health(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<f32> {
        let entity = self.get(&this)?;
        Ok(entity.get_living_entity().map_or(
            0.0,
            pumpkin_core::entity::living::LivingEntity::get_max_health,
        ))
    }

    fn set_max_health(
        &mut self,
        this: Resource<WitLivingEntity>,
        max_health: f32,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            living.set_max_health(max_health);
        }
        Ok(())
    }

    fn is_dead(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<bool> {
        let entity = self.get(&this)?;
        Ok(entity.get_living_entity().map_or_else(
            || entity.get_entity().removal_reason.load().is_some(),
            |living| living.dead.load(std::sync::atomic::Ordering::Relaxed),
        ))
    }

    fn get_absorption(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<f32> {
        let entity = self.get(&this)?;
        Ok(entity
            .get_living_entity()
            .map_or(0.0, |living| living.absorption.load()))
    }

    fn set_absorption(
        &mut self,
        this: Resource<WitLivingEntity>,
        amount: f32,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            living.absorption.store(amount);
        }
        Ok(())
    }

    fn get_attribute_value(
        &mut self,
        this: Resource<WitLivingEntity>,
        attr: Attribute,
    ) -> wasmtime::Result<f64> {
        let entity = self.get(&this)?;
        let attribute = from_wit_attribute(attr);
        Ok(entity
            .get_living_entity()
            .map_or(attribute.default_value, |living| {
                living.get_attribute_value(attribute)
            }))
    }

    fn get_attribute_base(
        &mut self,
        this: Resource<WitLivingEntity>,
        attr: Attribute,
    ) -> wasmtime::Result<f64> {
        let entity = self.get(&this)?;
        let attribute = from_wit_attribute(attr);
        Ok(entity
            .get_living_entity()
            .map_or(attribute.default_value, |living| {
                living.get_attribute_base(attribute)
            }))
    }

    fn set_attribute_base(
        &mut self,
        this: Resource<WitLivingEntity>,
        attr: Attribute,
        value: f64,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        let attribute = from_wit_attribute(attr);
        if let Some(living) = entity.get_living_entity() {
            living.set_attribute_base(attribute, value);
            pumpkin_core::entity::attributes::send_attribute_updates_for_living(
                living,
                vec![attribute.clone()],
            );
        }
        Ok(())
    }

    fn add_attribute_modifier(
        &mut self,
        this: Resource<WitLivingEntity>,
        attr: Attribute,
        modifier: WitAttributeModifier,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        let attribute = from_wit_attribute(attr);
        if let Some(living) = entity.get_living_entity() {
            let internal_mod = pumpkin_core::entity::attributes::Modifier {
                id: modifier.id,
                amount: modifier.amount,
                operation: from_wit_modifier_op(modifier.operation),
            };
            living.update_attribute(attribute, |inst| inst.add_or_replace_modifier(internal_mod));
            pumpkin_core::entity::attributes::send_attribute_updates_for_living(
                living,
                vec![attribute.clone()],
            );
        }
        Ok(())
    }

    fn remove_attribute_modifier(
        &mut self,
        this: Resource<WitLivingEntity>,
        attr: Attribute,
        id: String,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        let attribute = from_wit_attribute(attr);
        if let Some(living) = entity.get_living_entity() {
            living.update_attribute(attribute, |inst| inst.remove_modifier(&id));
            pumpkin_core::entity::attributes::send_attribute_updates_for_living(
                living,
                vec![attribute.clone()],
            );
        }
        Ok(())
    }

    fn get_attribute_modifiers(
        &mut self,
        this: Resource<WitLivingEntity>,
        attr: Attribute,
    ) -> wasmtime::Result<Vec<WitAttributeModifier>> {
        let entity = self.get(&this)?;
        let attribute = from_wit_attribute(attr);
        if let Some(living) = entity.get_living_entity() {
            let map = living
                .attributes
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(inst) = map.get(&attribute.id) {
                return Ok(inst
                    .modifiers
                    .iter()
                    .map(|m| WitAttributeModifier {
                        id: m.id.clone(),
                        amount: m.amount,
                        operation: to_wit_modifier_op(m.operation),
                    })
                    .collect());
            }
        }
        Ok(Vec::new())
    }

    fn reset_attribute(
        &mut self,
        this: Resource<WitLivingEntity>,
        attr: Attribute,
    ) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        let attribute = from_wit_attribute(attr);
        if let Some(living) = entity.get_living_entity() {
            {
                let mut map = living
                    .attributes
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                map.remove(&attribute.id);
            };
            pumpkin_core::entity::attributes::send_attribute_updates_for_living(
                living,
                vec![attribute.clone()],
            );
        }
        Ok(())
    }

    fn reset_all_attributes(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            living.reset_effects_and_attributes();
        }
        Ok(())
    }

    fn get_equipment(
        &mut self,
        this: Resource<WitLivingEntity>,
        slot: WitEquipmentSlot,
    ) -> wasmtime::Result<Option<Resource<WitHostItemStack>>> {
        let entity = self.get(&this)?.clone();
        if let Some(living) = entity.get_living_entity() {
            let slot = from_wit_equipment_slot(slot);
            let equipment = living
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let stack = equipment.get(&slot);
            if !stack.is_empty() {
                return Ok(Some(self.add(Arc::new(tokio::sync::Mutex::new(stack)))?));
            }
        }
        Ok(None)
    }

    async fn set_equipment(
        &mut self,
        this: Resource<WitLivingEntity>,
        slot: WitEquipmentSlot,
        stack: Option<Resource<WitHostItemStack>>,
    ) -> wasmtime::Result<()> {
        let item_stack = if let Some(stack_res) = stack {
            self.take(stack_res)?.lock().await.clone()
        } else {
            pumpkin_data::item_stack::ItemStack::EMPTY.clone()
        };

        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            let slot = from_wit_equipment_slot(slot);
            {
                let mut equipment = living
                    .entity_equipment
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                equipment.put(&slot, item_stack.clone());
            };

            living.send_equipment_changes(&[(slot, item_stack)]);
        }
        Ok(())
    }

    fn clear_equipment(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            let mut equipment = living
                .entity_equipment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let slots_to_clear: Vec<(
                pumpkin_data::data_component_impl::EquipmentSlot,
                pumpkin_data::item_stack::ItemStack,
            )> = equipment
                .equipment
                .drain()
                .map(|(slot, _)| (slot, pumpkin_data::item_stack::ItemStack::EMPTY.clone()))
                .collect();
            drop(equipment);

            living.send_equipment_changes(&slots_to_clear);
        }
        Ok(())
    }

    fn get_age(&mut self, this: Resource<WitLivingEntity>) -> wasmtime::Result<i32> {
        let entity = self.get(&this)?;
        Ok(entity.get_living_entity().map_or(0, |living| {
            living.entity.age.load(std::sync::atomic::Ordering::Relaxed)
        }))
    }

    fn set_age(&mut self, this: Resource<WitLivingEntity>, age: i32) -> wasmtime::Result<()> {
        let entity = self.get(&this)?;
        if let Some(living) = entity.get_living_entity() {
            living
                .entity
                .age
                .store(age, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(())
    }

    fn send_system_message(
        &mut self,
        this: Resource<WitLivingEntity>,
        message: Resource<TextComponent>,
    ) -> wasmtime::Result<()> {
        let text_res = self.take(message)?;
        if let Some(player) = self.get(&this)?.get_player() {
            player.send_system_message(&text_res);
        }
        Ok(())
    }

    fn has_effect(
        &mut self,
        this: Resource<WitLivingEntity>,
        effect: crate::pumpkin::plugin::status_effect::StatusEffectType,
    ) -> wasmtime::Result<bool> {
        let entity = self.get(&this)?;
        Ok(status_effect_of(effect).is_some_and(|status_effect| {
            entity
                .get_living_entity()
                .is_some_and(|living| living.has_effect(status_effect))
        }))
    }

    fn get_effect(
        &mut self,
        this: Resource<WitLivingEntity>,
        effect: crate::pumpkin::plugin::status_effect::StatusEffectType,
    ) -> wasmtime::Result<Option<crate::pumpkin::plugin::status_effect::StatusEffectInstance>> {
        let entity = self.get(&this)?;
        Ok(status_effect_of(effect)
            .and_then(|status_effect| entity.get_living_entity()?.get_effect(status_effect))
            .and_then(|effect| super::status_effect::to_wasm_status_effect_instance(&effect)))
    }

    fn get_active_effects(
        &mut self,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<Vec<crate::pumpkin::plugin::status_effect::StatusEffectInstance>> {
        let entity = self.get(&this)?;
        let Some(living) = entity.get_living_entity() else {
            return Ok(Vec::new());
        };
        let effects: Vec<_> = living
            .active_effects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        Ok(effects
            .iter()
            .filter_map(super::status_effect::to_wasm_status_effect_instance)
            .collect())
    }

    fn drop(&mut self, rep: Resource<WitLivingEntity>) -> wasmtime::Result<()> {
        self.drop(rep)
    }
}

impl crate::pumpkin::plugin::world::HostLivingEntityWithStore<PluginHostState>
    for HasSelf<PluginHostState>
{
    async fn damage(
        mut host: Access<'_, PluginHostState, Self>,
        this: Resource<WitLivingEntity>,
        amount: f32,
        damage_type: WitDamageType,
    ) -> wasmtime::Result<()> {
        let (entity, plugin) = {
            let state = host.get();
            (state.get(&this)?.clone(), active_plugin(state)?)
        };
        let damage_type = from_wit_damage_type(damage_type);
        plugin
            .store
            .pump_blocking(&mut host, move || {
                entity.damage(&*entity, amount, damage_type);
            })
            .await
    }
    async fn damage_by_entity(
        mut host: Access<'_, PluginHostState, Self>,
        this: Resource<WitLivingEntity>,
        amount: f32,
        damage_type: WitDamageType,
        attacker: Resource<Entity>,
    ) -> wasmtime::Result<()> {
        let (entity, attacker, plugin) = {
            let state = host.get();
            (
                state.get(&this)?.clone(),
                state.get(&attacker)?.clone(),
                active_plugin(state)?,
            )
        };
        let damage_type = from_wit_damage_type(damage_type);
        plugin
            .store
            .pump_blocking(&mut host, move || {
                entity.damage_with_context(
                    &*entity,
                    amount,
                    damage_type,
                    None,
                    Some(&*attacker),
                    Some(&*attacker),
                );
            })
            .await
    }

    async fn heal(
        mut host: Access<'_, PluginHostState, Self>,
        this: Resource<WitLivingEntity>,
        amount: f32,
    ) -> wasmtime::Result<()> {
        let (entity, plugin) = {
            let state = host.get();
            (state.get(&this)?.clone(), active_plugin(state)?)
        };
        plugin
            .store
            .pump_blocking(&mut host, move || {
                if let Some(player) = entity.get_player() {
                    player.heal(amount);
                } else if let Some(living) = entity.get_living_entity() {
                    living.heal(amount);
                }
            })
            .await
    }

    async fn add_effect(
        mut host: Access<'_, PluginHostState, Self>,
        this: Resource<WitLivingEntity>,
        effect: crate::pumpkin::plugin::status_effect::StatusEffectInstance,
    ) -> wasmtime::Result<()> {
        let (entity, plugin) = {
            let state = host.get();
            (state.get(&this)?.clone(), active_plugin(state)?)
        };
        let Some(status_effect) = status_effect_of(effect.effect_type) else {
            return Ok(());
        };
        let effect = pumpkin_data::potion::Effect {
            effect_type: status_effect,
            duration: effect.duration as i32,
            amplifier: effect.amplifier,
            ambient: effect.ambient,
            show_particles: effect.show_particles,
            show_icon: effect.show_icon,
            blend: false,
        };
        plugin
            .store
            .pump_blocking(&mut host, move || {
                if let Some(player) = entity.get_player() {
                    player.add_effect(effect);
                } else if let Some(living) = entity.get_living_entity() {
                    living.add_effect(effect);
                }
            })
            .await
    }

    async fn remove_effect(
        mut host: Access<'_, PluginHostState, Self>,
        this: Resource<WitLivingEntity>,
        effect: crate::pumpkin::plugin::status_effect::StatusEffectType,
    ) -> wasmtime::Result<()> {
        let (entity, plugin) = {
            let state = host.get();
            (state.get(&this)?.clone(), active_plugin(state)?)
        };
        let Some(status_effect) = status_effect_of(effect) else {
            return Ok(());
        };
        plugin
            .store
            .pump_blocking(&mut host, move || {
                if let Some(player) = entity.get_player() {
                    player.remove_effect(status_effect);
                } else if let Some(living) = entity.get_living_entity() {
                    living.remove_effect(status_effect);
                }
            })
            .await
    }

    async fn clear_effects(
        mut host: Access<'_, PluginHostState, Self>,
        this: Resource<WitLivingEntity>,
    ) -> wasmtime::Result<()> {
        let (entity, plugin) = {
            let state = host.get();
            (state.get(&this)?.clone(), active_plugin(state)?)
        };
        plugin
            .store
            .pump_blocking(&mut host, move || {
                if let Some(player) = entity.get_player() {
                    player.remove_all_effects();
                } else if let Some(living) = entity.get_living_entity() {
                    let effects: Vec<_> = living
                        .active_effects
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .keys()
                        .copied()
                        .collect();
                    for effect in effects {
                        living.remove_effect(effect);
                    }
                }
            })
            .await
    }
}

fn is_using_item(living: &pumpkin_core::entity::living::LivingEntity) -> bool {
    living
        .item_in_use
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
}

fn status_effect_of(
    effect: crate::pumpkin::plugin::status_effect::StatusEffectType,
) -> Option<&'static pumpkin_data::effect::StatusEffect> {
    let effect_type = super::status_effect::from_wasm_status_effect_type(effect);
    pumpkin_data::effect::StatusEffect::from_name(effect_type.to_name())
}
