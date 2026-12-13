use std::sync::Arc;

use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::tag::{self, RegistryKey, Taggable, get_tag_values};
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::vector3::Vector3;
use serde_json::Value;

use crate::entity::EntityBase;
use crate::entity::living::LivingEntity;
use crate::entity::player::Player;

pub type ItemEnchantment<'a> = (&'a str, u32);

/// Checks if an expected identifier equals the actual identifier, ignoring "minecraft:" prefix.
#[must_use]
pub fn matches_id(expected: &str, actual: &str) -> bool {
    let exp_clean = expected.strip_prefix("minecraft:").unwrap_or(expected);
    let act_clean = actual.strip_prefix("minecraft:").unwrap_or(actual);
    exp_clean == act_clean
}

/// Matches an identifier or tag against a registry tag collection.
#[must_use]
pub fn matches_tag_or_id(registry_key: RegistryKey, expected: &str, actual: &str) -> bool {
    if let Some(tag_name) = expected.strip_prefix('#') {
        if let Some(values) = get_tag_values(registry_key, tag_name) {
            let act_clean = actual.strip_prefix("minecraft:").unwrap_or(actual);
            return values.iter().any(|v| {
                let v_clean = v.strip_prefix("minecraft:").unwrap_or(v);
                v_clean == act_clean
            });
        }
        if !tag_name.contains(':') {
            let full_tag = format!("minecraft:{tag_name}");
            if let Some(values) = get_tag_values(registry_key, &full_tag) {
                let act_clean = actual.strip_prefix("minecraft:").unwrap_or(actual);
                return values.iter().any(|v| {
                    let v_clean = v.strip_prefix("minecraft:").unwrap_or(v);
                    v_clean == act_clean
                });
            }
        }
        false
    } else {
        matches_id(expected, actual)
    }
}

/// Matches against a string, tag, or array of strings/tags in JSON.
#[must_use]
pub fn matches_any_tag_or_id(registry_key: RegistryKey, expected: &Value, actual: &str) -> bool {
    match expected {
        Value::String(s) => matches_tag_or_id(registry_key, s, actual),
        Value::Array(arr) => arr.iter().any(|item| {
            item.as_str()
                .is_some_and(|s| matches_tag_or_id(registry_key, s, actual))
        }),
        _ => false,
    }
}

/// Checks if integer value is within the specified bounds (single number or `{"min": ..., "max": ...}`).
#[must_use]
pub fn matches_int_bounds(bounds: &Value, val: i64) -> bool {
    IntBounds::from_value(bounds).is_none_or(|b| b.matches(val))
}

/// Checks if float value is within the specified bounds (single number or `{"min": ..., "max": ...}`).
#[must_use]
pub fn matches_float_bounds(bounds: &Value, val: f64) -> bool {
    FloatBounds::from_value(bounds).is_none_or(|b| b.matches(val))
}

/// Strongly-typed bounds for integer numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntBounds {
    pub min: Option<i64>,
    pub max: Option<i64>,
}

impl IntBounds {
    #[must_use]
    pub fn matches(&self, val: i64) -> bool {
        self.min.is_none_or(|min| val >= min) && self.max.is_none_or(|max| val <= max)
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Option<Self> {
        match val {
            Value::Number(n) => n.as_i64().map(|v| Self {
                min: Some(v),
                max: Some(v),
            }),
            Value::Object(map) => {
                let min = map.get("min").and_then(Value::as_i64);
                let max = map.get("max").and_then(Value::as_i64);
                Some(Self { min, max })
            }
            _ => None,
        }
    }
}

/// Strongly-typed bounds for floating point numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct FloatBounds {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl FloatBounds {
    #[must_use]
    pub fn matches(&self, val: f64) -> bool {
        self.min.is_none_or(|min| val >= min) && self.max.is_none_or(|max| val <= max)
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Option<Self> {
        match val {
            Value::Number(n) => n.as_f64().map(|v| Self {
                min: Some(v),
                max: Some(v),
            }),
            Value::Object(map) => {
                let min = map.get("min").and_then(Value::as_f64);
                let max = map.get("max").and_then(Value::as_f64);
                Some(Self { min, max })
            }
            _ => None,
        }
    }
}

/// Vanilla `DistancePredicate`: bounds on the distance along each axis, horizontally and in
/// total between two positions.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DistancePredicate {
    pub x: Option<FloatBounds>,
    pub y: Option<FloatBounds>,
    pub z: Option<FloatBounds>,
    pub horizontal: Option<FloatBounds>,
    pub absolute: Option<FloatBounds>,
}

impl DistancePredicate {
    #[must_use]
    pub fn from_value(val: &Value) -> Option<Self> {
        let map = val.as_object()?;
        let bounds = |key: &str| map.get(key).and_then(FloatBounds::from_value);
        Some(Self {
            x: bounds("x"),
            y: bounds("y"),
            z: bounds("z"),
            horizontal: bounds("horizontal"),
            absolute: bounds("absolute"),
        })
    }

    /// An axis-only predicate with a minimum, as the vanilla advancements use.
    #[must_use]
    pub const fn min_y(min: f64) -> Self {
        Self {
            x: None,
            y: Some(FloatBounds {
                min: Some(min),
                max: None,
            }),
            z: None,
            horizontal: None,
            absolute: None,
        }
    }

    /// A horizontal-only predicate with a minimum, as the vanilla advancements use.
    #[must_use]
    pub const fn min_horizontal(min: f64) -> Self {
        Self {
            x: None,
            y: None,
            z: None,
            horizontal: Some(FloatBounds {
                min: Some(min),
                max: None,
            }),
            absolute: None,
        }
    }

    /// Vanilla `DistancePredicate.matches`: the differences are floats, the axes compare their
    /// absolute values, horizontal and absolute compare squares (`matchesSqr`).
    #[must_use]
    pub fn matches(
        &self,
        from: pumpkin_util::math::vector3::Vector3<f64>,
        to: pumpkin_util::math::vector3::Vector3<f64>,
    ) -> bool {
        let dx = (from.x - to.x) as f32;
        let dy = (from.y - to.y) as f32;
        let dz = (from.z - to.z) as f32;
        let axis = |bounds: &Option<FloatBounds>, value: f32| {
            bounds
                .as_ref()
                .is_none_or(|bounds| bounds.matches(f64::from(value.abs())))
        };
        let squared = |bounds: &Option<FloatBounds>, value: f32| {
            bounds.as_ref().is_none_or(|bounds| {
                let value = f64::from(value);
                bounds.min.is_none_or(|min| value >= min * min)
                    && bounds.max.is_none_or(|max| value <= max * max)
            })
        };
        axis(&self.x, dx)
            && axis(&self.y, dy)
            && axis(&self.z, dz)
            && squared(&self.horizontal, dx.mul_add(dx, dz * dz))
            && squared(&self.absolute, dx.mul_add(dx, dy.mul_add(dy, dz * dz)))
    }
}

/// Matches against one or more item/block/entity tags or IDs.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TagOrIdMatcher {
    pub patterns: Vec<String>,
}

impl TagOrIdMatcher {
    #[must_use]
    pub fn matches(&self, registry_key: RegistryKey, actual: &str) -> bool {
        if self.patterns.is_empty() {
            return true;
        }
        self.patterns
            .iter()
            .any(|pattern| matches_tag_or_id(registry_key, pattern, actual))
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Option<Self> {
        match val {
            Value::String(s) => Some(Self {
                patterns: vec![s.clone()],
            }),
            Value::Array(arr) => {
                let patterns = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect();
                Some(Self { patterns })
            }
            _ => None,
        }
    }
}

/// Enchantment requirement for an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnchantmentPredicate {
    pub enchantment: String,
    pub min_level: i64,
}

/// Strongly-typed condition for item matching.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ItemPredicate {
    pub items: Option<TagOrIdMatcher>,
    pub count: Option<IntBounds>,
    pub durability: Option<IntBounds>,
    pub enchantments: Vec<EnchantmentPredicate>,
    /// The predicate as a datapack wrote it: tested in full (components, sub-predicates)
    /// whenever the stack itself is there to test.
    pub raw: Option<Arc<Value>>,
}

impl ItemPredicate {
    #[must_use]
    pub fn matches(&self, item_key: &str, count: u32, enchantments: &[(&str, u32)]) -> bool {
        if let Some(items) = &self.items
            && !items.matches(RegistryKey::Item, item_key)
        {
            return false;
        }
        if let Some(count_bounds) = &self.count
            && !count_bounds.matches(i64::from(count))
        {
            return false;
        }
        for target_ench in &self.enchantments {
            let matched = enchantments.iter().any(|(name, level)| {
                matches_tag_or_id(RegistryKey::Enchantment, &target_ench.enchantment, name)
                    && i64::from(*level) >= target_ench.min_level
            });
            if !matched {
                return false;
            }
        }
        true
    }

    #[must_use]
    pub fn from_value(pred_val: &Value) -> Self {
        let Value::Object(pred_map) = pred_val else {
            return TagOrIdMatcher::from_value(pred_val).map_or_else(Self::default, |matcher| {
                Self {
                    items: Some(matcher),
                    count: None,
                    durability: None,
                    enchantments: Vec::new(),
                    raw: None,
                }
            });
        };

        let items = pred_map.get("items").and_then(TagOrIdMatcher::from_value);
        let count = pred_map.get("count").and_then(IntBounds::from_value);
        let durability = pred_map.get("durability").and_then(IntBounds::from_value);

        let mut enchantments = Vec::new();
        if let Some(predicates) = pred_map.get("predicates").and_then(Value::as_object)
            && let Some(enchants) = predicates
                .get("minecraft:enchantments")
                .and_then(Value::as_array)
        {
            for ench_cond in enchants {
                if let Some(target_ench) = ench_cond.get("enchantments").and_then(Value::as_str) {
                    let min_level = ench_cond
                        .get("levels")
                        .and_then(|l| l.get("min"))
                        .and_then(Value::as_i64)
                        .unwrap_or(1);
                    enchantments.push(EnchantmentPredicate {
                        enchantment: target_ench.to_string(),
                        min_level,
                    });
                }
            }
        }

        Self {
            items,
            count,
            durability,
            enchantments,
            raw: Some(Arc::new(pred_val.clone())),
        }
    }

    /// The predicate against a whole stack: the datapack's JSON when there is one, else the
    /// typed conditions.
    #[must_use]
    pub fn matches_stack(&self, stack: &pumpkin_data::item_stack::ItemStack) -> bool {
        if let Some(raw) = &self.raw {
            return crate::world::loot::item_predicate_matches(stack, raw);
        }
        StackSummary::of(stack).matches_typed(self)
    }
}

/// Slot condition for `minecraft:inventory_changed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InventorySlotsPredicate {
    pub empty: Option<IntBounds>,
    pub full: Option<IntBounds>,
    pub occupied: Option<IntBounds>,
}

/// Strongly-typed condition for `minecraft:inventory_changed`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct InventoryChangedPredicate {
    pub items: Vec<ItemPredicate>,
    pub slots: Option<InventorySlotsPredicate>,
}

impl InventoryChangedPredicate {
    #[must_use]
    pub fn matches(
        &self,
        inventory: &[pumpkin_data::item_stack::ItemStack],
        slots_full: usize,
        slots_empty: usize,
        slots_occupied: usize,
    ) -> bool {
        if let Some(slots) = &self.slots {
            if let Some(empty) = &slots.empty
                && !empty.matches(slots_empty as i64)
            {
                return false;
            }
            if let Some(full) = &slots.full
                && !full.matches(slots_full as i64)
            {
                return false;
            }
            if let Some(occupied) = &slots.occupied
                && !occupied.matches(slots_occupied as i64)
            {
                return false;
            }
        }

        // Vanilla removes every predicate a stack passes, so one stack may serve several.
        self.items.iter().all(|item_pred| {
            inventory
                .iter()
                .any(|stack| !stack.is_empty() && item_pred.matches_stack(stack))
        })
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Value::Object(map) = val else {
            return Self::default();
        };

        let slots = map
            .get("slots")
            .and_then(Value::as_object)
            .map(|slots_map| InventorySlotsPredicate {
                empty: slots_map.get("empty").and_then(IntBounds::from_value),
                full: slots_map.get("full").and_then(IntBounds::from_value),
                occupied: slots_map.get("occupied").and_then(IntBounds::from_value),
            });

        let mut items = Vec::new();
        if let Some(items_val) = map.get("items").and_then(Value::as_array) {
            for item_val in items_val {
                items.push(ItemPredicate::from_value(item_val));
            }
        }

        Self { items, slots }
    }
}

/// Strongly-typed location condition.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct LocationPredicate {
    pub x: Option<FloatBounds>,
    pub y: Option<FloatBounds>,
    pub z: Option<FloatBounds>,
    pub biome: Option<TagOrIdMatcher>,
    pub dimension: Option<String>,
    pub block: Option<TagOrIdMatcher>,
    pub can_see_sky: Option<bool>,
    pub smokey: Option<bool>,
    pub structure: Option<String>,
    pub stepping_on: Option<TagOrIdMatcher>,
    pub feet_item: Option<TagOrIdMatcher>,
}

impl LocationPredicate {
    #[must_use]
    #[expect(clippy::too_many_arguments)]
    pub fn matches(
        &self,
        pos: (f64, f64, f64),
        biome: Option<&str>,
        dimension: Option<&str>,
        step_block: Option<&str>,
        can_see_sky: Option<bool>,
        smokey: Option<bool>,
        stepping_block: Option<&str>,
        feet_item: Option<&str>,
    ) -> bool {
        if let Some(x) = &self.x
            && !x.matches(pos.0)
        {
            return false;
        }
        if let Some(y) = &self.y
            && !y.matches(pos.1)
        {
            return false;
        }
        if let Some(z) = &self.z
            && !z.matches(pos.2)
        {
            return false;
        }
        if let Some(expected_dim) = &self.dimension {
            let Some(dim) = dimension else {
                return false;
            };
            if !matches_id(expected_dim, dim) {
                return false;
            }
        }
        if let Some(biome_matcher) = &self.biome {
            let Some(b) = biome else {
                return false;
            };
            if !biome_matcher.matches(RegistryKey::WorldgenBiome, b) {
                return false;
            }
        }
        if let Some(block_matcher) = &self.block {
            let Some(blk) = step_block else {
                return false;
            };
            if !block_matcher.matches(RegistryKey::Block, blk) {
                return false;
            }
        }
        if let Some(stepping_matcher) = &self.stepping_on {
            let Some(blk) = stepping_block else {
                return false;
            };
            if !stepping_matcher.matches(RegistryKey::Block, blk) {
                return false;
            }
        }
        if let Some(feet_matcher) = &self.feet_item {
            let Some(f) = feet_item else {
                return false;
            };
            if !feet_matcher.matches(RegistryKey::Item, f) {
                return false;
            }
        }
        if let Some(expected_sky) = self.can_see_sky
            && can_see_sky != Some(expected_sky)
        {
            return false;
        }
        if let Some(expected_smokey) = self.smokey
            && smokey != Some(expected_smokey)
        {
            return false;
        }
        self.structure.is_none()
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Value::Object(map) = val else {
            return Self::default();
        };

        let loc_val = map
            .get("player")
            .and_then(|p| p.get("predicate"))
            .and_then(|pred| {
                pred.get("minecraft:location")
                    .or_else(|| pred.get("location"))
            })
            .or_else(|| map.get("location"))
            .unwrap_or(val);
        let loc_map = loc_val.as_object().unwrap_or(map);

        let (x, y, z) = loc_map
            .get("position")
            .map_or((None, None, None), |pos_val| {
                (
                    pos_val.get("x").and_then(FloatBounds::from_value),
                    pos_val.get("y").and_then(FloatBounds::from_value),
                    pos_val.get("z").and_then(FloatBounds::from_value),
                )
            });

        let biome = loc_map
            .get("biomes")
            .or_else(|| loc_map.get("biome"))
            .and_then(TagOrIdMatcher::from_value);

        let dimension = loc_map
            .get("dimension")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        let block = loc_map
            .get("block")
            .or_else(|| loc_map.get("blocks"))
            .and_then(|b_val| {
                let pred = b_val.get("blocks").unwrap_or(b_val);
                TagOrIdMatcher::from_value(pred)
            });

        let can_see_sky = loc_map.get("can_see_sky").and_then(Value::as_bool);
        let smokey = loc_map.get("smokey").and_then(Value::as_bool);
        let structure = loc_map
            .get("structures")
            .or_else(|| loc_map.get("structure"))
            .map(|v| {
                v.as_str()
                    .map_or_else(|| v.to_string(), ToString::to_string)
            });

        let player_pred = map.get("player").and_then(|p| p.get("predicate"));
        let stepping_on = player_pred
            .and_then(|p| {
                p.get("minecraft:stepping_on")
                    .or_else(|| p.get("stepping_on"))
            })
            .and_then(|s| s.get("block").or_else(|| s.get("blocks")))
            .and_then(|b| b.get("blocks").or(Some(b)))
            .and_then(TagOrIdMatcher::from_value);
        let feet_item = player_pred
            .and_then(|p| p.get("minecraft:equipment").or_else(|| p.get("equipment")))
            .and_then(|eq| eq.get("feet"))
            .and_then(|f| f.get("items"))
            .and_then(TagOrIdMatcher::from_value);

        Self {
            x,
            y,
            z,
            biome,
            dimension,
            block,
            can_see_sky,
            smokey,
            structure,
            stepping_on,
            feet_item,
        }
    }
}

/// Strongly-typed entity condition.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct EntityPredicate {
    pub entity_type: Option<TagOrIdMatcher>,
    pub distance_horizontal: Option<FloatBounds>,
    pub distance_absolute: Option<FloatBounds>,
    pub is_baby: Option<bool>,
    pub vehicle_type: Option<TagOrIdMatcher>,
    pub passenger_type: Option<TagOrIdMatcher>,
    pub stepping_on: Option<String>,
    pub looking_at: Option<TagOrIdMatcher>,
    pub feet_item: Option<TagOrIdMatcher>,
    pub safe_armor_disallowed: Option<bool>,
    /// The terms of a condition list, all of which must match as well.
    pub all_of: Vec<Self>,
    /// The terms of an `any_of` condition, at least one of which must match as well.
    pub any_of: Option<Vec<Self>>,
    /// The condition as a datapack wrote it (vanilla `ContextAwarePredicate`): tested in full
    /// through the loot conditions whenever a live entity is there to test.
    pub raw: Option<Arc<Value>>,
}

impl EntityPredicate {
    #[must_use]
    pub fn matches(&self, entity_type: &str, distance: Option<f64>, is_baby: Option<bool>) -> bool {
        if !self
            .all_of
            .iter()
            .all(|term| term.matches(entity_type, distance, is_baby))
            || self.any_of.as_ref().is_some_and(|terms| {
                !terms
                    .iter()
                    .any(|term| term.matches(entity_type, distance, is_baby))
            })
        {
            return false;
        }
        if let Some(types) = &self.entity_type
            && !types.matches(RegistryKey::EntityType, entity_type)
        {
            return false;
        }
        if let Some(dist_bounds) = &self.distance_horizontal {
            let Some(d) = distance else {
                return false;
            };
            if !dist_bounds.matches(d) {
                return false;
            }
        }
        if let Some(dist_bounds) = &self.distance_absolute {
            let Some(d) = distance else {
                return false;
            };
            if !dist_bounds.matches(d) {
                return false;
            }
        }
        if let Some(expected_baby) = self.is_baby
            && is_baby != Some(expected_baby)
        {
            return false;
        }
        true
    }

    /// Whether this predicate, or any term it must also match, rejects piglin-safe armor.
    #[must_use]
    pub fn disallows_safe_armor(&self) -> bool {
        self.safe_armor_disallowed == Some(true)
            || self.all_of.iter().any(Self::disallows_safe_armor)
    }

    /// The vehicle and passenger conditions of `started_riding`, including every term in `all_of`.
    #[must_use]
    pub fn matches_riding(&self, vehicle_type: Option<&str>, passenger_type: Option<&str>) -> bool {
        let matches = |types: Option<&TagOrIdMatcher>, actual: Option<&str>| {
            types.is_none_or(|types| {
                actual.is_some_and(|actual| types.matches(RegistryKey::EntityType, actual))
            })
        };
        matches(self.vehicle_type.as_ref(), vehicle_type)
            && matches(self.passenger_type.as_ref(), passenger_type)
            && self
                .all_of
                .iter()
                .all(|term| term.matches_riding(vehicle_type, passenger_type))
            && self.any_of.as_ref().is_none_or(|terms| {
                terms
                    .iter()
                    .any(|term| term.matches_riding(vehicle_type, passenger_type))
            })
    }

    fn matches_equipment(&self, living: Option<&LivingEntity>) -> bool {
        if self.feet_item.is_none() && self.safe_armor_disallowed != Some(true) {
            return true;
        }
        let Some(living) = living else {
            return false;
        };
        let equipment = living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(items) = &self.feet_item
            && !items.matches(
                RegistryKey::Item,
                equipment.get(&EquipmentSlot::FEET).item.registry_key,
            )
        {
            return false;
        }
        self.safe_armor_disallowed != Some(true)
            || ![
                EquipmentSlot::HEAD,
                EquipmentSlot::CHEST,
                EquipmentSlot::LEGS,
                EquipmentSlot::FEET,
            ]
            .iter()
            .any(|slot| {
                equipment
                    .get(slot)
                    .item
                    .has_tag(&tag::Item::MINECRAFT_PIGLIN_SAFE_ARMOR)
            })
    }

    /// Every condition of the predicate against a live entity, with distances measured from
    /// `origin`.
    #[must_use]
    pub fn matches_entity(&self, entity: &dyn EntityBase, origin: Vector3<f64>) -> bool {
        let base = entity.get_entity();
        if let Some(raw) = &self.raw {
            return matches_context_aware(raw, entity, origin);
        }
        if !self
            .all_of
            .iter()
            .all(|term| term.matches_entity(entity, origin))
            || self
                .any_of
                .as_ref()
                .is_some_and(|terms| !terms.iter().any(|term| term.matches_entity(entity, origin)))
        {
            return false;
        }
        if let Some(types) = &self.entity_type
            && !types.matches(RegistryKey::EntityType, base.entity_type.resource_name)
        {
            return false;
        }
        let pos = base.pos.load();
        let (dx, dy, dz) = (pos.x - origin.x, pos.y - origin.y, pos.z - origin.z);
        if let Some(bounds) = &self.distance_horizontal
            && !bounds.matches(dx.hypot(dz))
        {
            return false;
        }
        if let Some(bounds) = &self.distance_absolute
            && !bounds.matches((dx * dx + dy * dy + dz * dz).sqrt())
        {
            return false;
        }
        let living = entity.get_living_entity();
        if let Some(expected_baby) = self.is_baby
            && living.map(LivingEntity::is_baby) != Some(expected_baby)
        {
            return false;
        }
        let vehicle = base.get_vehicle();
        if let Some(types) = &self.vehicle_type
            && !vehicle.as_ref().is_some_and(|vehicle| {
                types.matches(
                    RegistryKey::EntityType,
                    vehicle.get_entity().entity_type.resource_name,
                )
            })
        {
            return false;
        }
        if let Some(types) = &self.passenger_type
            && !vehicle.as_ref().is_some_and(|vehicle| {
                vehicle
                    .get_entity()
                    .passengers
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .iter()
                    .any(|passenger| {
                        types.matches(
                            RegistryKey::EntityType,
                            passenger.get_entity().entity_type.resource_name,
                        )
                    })
            })
        {
            return false;
        }
        if let Some(block) = &self.stepping_on {
            let stepping = base.world.load().get_block(&base.get_on_pos());
            if !matches_tag_or_id(RegistryKey::Block, block, stepping.name) {
                return false;
            }
        }
        if !self.matches_equipment(living) {
            return false;
        }
        if let Some(types) = &self.looking_at {
            let Some(looked_at) = entity.get_player().and_then(looking_at) else {
                return false;
            };
            if !types.matches(
                RegistryKey::EntityType,
                looked_at.get_entity().entity_type.resource_name,
            ) {
                return false;
            }
        }
        true
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let pred_val = val.get("predicate").unwrap_or(val);
        let Value::Object(map) = pred_val else {
            return Self::default();
        };

        let entity_type = map
            .get("minecraft:entity_type")
            .or_else(|| {
                map.get("type").filter(|t| {
                    t.as_str().is_none_or(|s| {
                        !matches!(
                            s,
                            "minecraft:all_of"
                                | "minecraft:any_of"
                                | "minecraft:entity_properties"
                                | "minecraft:inverted"
                                | "minecraft:location_check"
                                | "minecraft:match_block"
                                | "minecraft:match_tool"
                        )
                    })
                })
            })
            .and_then(TagOrIdMatcher::from_value);

        let (distance_horizontal, distance_absolute) = map
            .get("minecraft:distance")
            .or_else(|| map.get("distance"))
            .map_or((None, None), |dist_val| {
                (
                    dist_val.get("horizontal").and_then(FloatBounds::from_value),
                    dist_val.get("absolute").and_then(FloatBounds::from_value),
                )
            });

        let is_baby = map
            .get("minecraft:flags")
            .or_else(|| map.get("flags"))
            .and_then(|f| f.get("is_baby"))
            .and_then(Value::as_bool);

        let (vehicle_type, passenger_type) = map
            .get("minecraft:vehicle")
            .or_else(|| map.get("vehicle"))
            .map_or((None, None), |v| {
                let vt = v
                    .get("minecraft:entity_type")
                    .or_else(|| v.get("type"))
                    .and_then(TagOrIdMatcher::from_value);
                let pt = v
                    .get("minecraft:passenger")
                    .or_else(|| v.get("passenger"))
                    .and_then(|p| p.get("minecraft:entity_type").or_else(|| p.get("type")))
                    .and_then(TagOrIdMatcher::from_value);
                (vt, pt)
            });

        let stepping_on = map
            .get("minecraft:stepping_on")
            .or_else(|| map.get("stepping_on"))
            .and_then(|s| s.get("block").or_else(|| s.get("blocks")))
            .and_then(|b| b.get("blocks").or(Some(b)))
            .and_then(Value::as_str)
            .map(ToString::to_string);

        let looking_at = map
            .get("minecraft:type_specific/player")
            .and_then(|p| p.get("looking_at"))
            .and_then(|l| l.get("minecraft:entity_type").or_else(|| l.get("type")))
            .and_then(TagOrIdMatcher::from_value);

        let feet_item = map
            .get("minecraft:equipment")
            .or_else(|| map.get("equipment"))
            .and_then(|eq| eq.get("feet"))
            .and_then(|f| f.get("items"))
            .and_then(TagOrIdMatcher::from_value);

        let val_str = val.to_string();
        let safe_armor_disallowed = (val_str.contains("piglin_safe_armor")
            && (val_str.contains("inverted") || val_str.contains("minecraft:inverted")))
        .then_some(true);

        Self {
            entity_type,
            distance_horizontal,
            distance_absolute,
            is_baby,
            vehicle_type,
            passenger_type,
            stepping_on,
            looking_at,
            feet_item,
            safe_armor_disallowed,
            all_of: Vec::new(),
            any_of: None,
            raw: None,
        }
    }
}

/// The entity in the player's crosshair within 100 blocks, while the player can see it.
pub(crate) fn looking_at(player: &Player) -> Option<Arc<dyn EntityBase>> {
    const LOOK_RANGE: f64 = 100.0;
    let entity = player.get_entity();
    let eye = entity.get_eye_pos();
    let view = entity.rotation();
    let end = Vector3::new(
        f64::from(view.x).mul_add(LOOK_RANGE, eye.x),
        f64::from(view.y).mul_add(LOOK_RANGE, eye.y),
        f64::from(view.z).mul_add(LOOK_RANGE, eye.z),
    );
    let search = BoundingBox::new(
        Vector3::new(eye.x.min(end.x), eye.y.min(end.y), eye.z.min(end.z)),
        Vector3::new(eye.x.max(end.x), eye.y.max(end.y), eye.z.max(end.z)),
    )
    .expand_all(1.0);
    entity
        .world
        .load()
        .get_all_at_box(&search)
        .into_iter()
        .filter(|candidate| {
            candidate.get_entity().entity_id != entity.entity_id && !candidate.is_spectator()
        })
        .filter_map(|candidate| {
            let hit = candidate.get_entity().bounding_box.load().clip(eye, end)?;
            Some((eye.squared_distance_to_vec(&hit), candidate))
        })
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
        .map(|(_, candidate)| candidate)
        .filter(|candidate| entity.has_line_of_sight(candidate.get_entity()))
}

/// Strongly-typed mob effect instance condition.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MobEffectPredicate {
    pub effect: String,
    pub amplifier: Option<IntBounds>,
    pub duration: Option<IntBounds>,
    pub ambient: Option<bool>,
    pub visible: Option<bool>,
}

impl MobEffectPredicate {
    #[must_use]
    pub fn matches(&self, effect: &pumpkin_data::potion::Effect) -> bool {
        if !matches_id(&self.effect, effect.effect_type.minecraft_name) {
            return false;
        }
        if let Some(amplifier) = &self.amplifier
            && !amplifier.matches(i64::from(effect.amplifier))
        {
            return false;
        }
        if let Some(duration) = &self.duration
            && !duration.matches(i64::from(effect.duration))
        {
            return false;
        }
        if let Some(ambient) = self.ambient
            && ambient != effect.ambient
        {
            return false;
        }
        if let Some(visible) = self.visible
            && visible != effect.show_particles
        {
            return false;
        }
        true
    }
}

/// Strongly-typed condition for `minecraft:effects_changed`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MobEffectsPredicate {
    pub effects: Vec<MobEffectPredicate>,
}

impl MobEffectsPredicate {
    #[must_use]
    pub fn matches(&self, active_effects: &[pumpkin_data::potion::Effect]) -> bool {
        self.effects
            .iter()
            .all(|expected| active_effects.iter().any(|actual| expected.matches(actual)))
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Some(map) = val.as_object() else {
            return Self::default();
        };
        let effects = map
            .iter()
            .map(|(effect, predicate)| MobEffectPredicate {
                effect: effect.clone(),
                amplifier: predicate.get("amplifier").and_then(IntBounds::from_value),
                duration: predicate.get("duration").and_then(IntBounds::from_value),
                ambient: predicate.get("ambient").and_then(Value::as_bool),
                visible: predicate.get("visible").and_then(Value::as_bool),
            })
            .collect();
        Self { effects }
    }
}

/// Strongly-typed dimension change condition.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DimensionPredicate {
    pub from: Option<String>,
    pub to: Option<String>,
}

impl DimensionPredicate {
    #[must_use]
    pub fn matches(&self, from: Option<&str>, to: &str) -> bool {
        if let Some(expected_from) = &self.from {
            let Some(f) = from else {
                return false;
            };
            if !matches_id(expected_from, f) {
                return false;
            }
        }
        if let Some(expected_to) = &self.to
            && !matches_id(expected_to, to)
        {
            return false;
        }
        true
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Value::Object(map) = val else {
            return Self::default();
        };
        let from = map
            .get("from")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let to = map
            .get("to")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        Self { from, to }
    }
}

/// Strongly-typed placed block condition.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PlacedBlockPredicate {
    pub block: Option<TagOrIdMatcher>,
    pub item: Option<ItemPredicate>,
}

impl PlacedBlockPredicate {
    #[must_use]
    pub fn matches(&self, block_id: &str, item_id: Option<&str>) -> bool {
        if let Some(b) = &self.block
            && !b.matches(RegistryKey::Block, block_id)
        {
            return false;
        }
        if let Some(item_pred) = &self.item {
            let Some(actual_item) = item_id else {
                return false;
            };
            if !item_pred.matches(actual_item, 1, &[]) {
                return false;
            }
        }
        true
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Value::Object(map) = val else {
            return Self::default();
        };
        let block = map
            .get("block")
            .or_else(|| map.get("blocks"))
            .and_then(TagOrIdMatcher::from_value);
        let item = map.get("item").map(ItemPredicate::from_value);
        Self { block, item }
    }
}

/// Strongly-typed beacon construction condition.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BeaconPredicate {
    pub level: Option<IntBounds>,
}

impl BeaconPredicate {
    #[must_use]
    pub fn matches(&self, level: i32) -> bool {
        self.level
            .as_ref()
            .is_none_or(|b| b.matches(i64::from(level)))
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Value::Object(map) = val else {
            return Self::default();
        };
        Self {
            level: map.get("level").and_then(IntBounds::from_value),
        }
    }
}

/// Strongly-typed animal breeding condition.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BredAnimalsPredicate {
    pub parent: Option<EntityPredicate>,
    pub partner: Option<EntityPredicate>,
    pub child: Option<EntityPredicate>,
}

impl BredAnimalsPredicate {
    /// Vanilla `BredAnimalsTrigger.TriggerInstance.matches`: the child (when required) must
    /// exist and match; parent and partner match in either order.
    #[must_use]
    pub fn matches(
        &self,
        parent: &dyn EntityBase,
        partner: &dyn EntityBase,
        child: Option<&dyn EntityBase>,
        origin: Vector3<f64>,
    ) -> bool {
        if let Some(c) = &self.child
            && !child.is_some_and(|child| c.matches_entity(child, origin))
        {
            return false;
        }
        let test = |pred: &Option<EntityPredicate>, entity: &dyn EntityBase| {
            pred.as_ref()
                .is_none_or(|pred| pred.matches_entity(entity, origin))
        };
        (test(&self.parent, parent) && test(&self.partner, partner))
            || (test(&self.parent, partner) && test(&self.partner, parent))
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Value::Object(map) = val else {
            return Self::default();
        };
        let parent = map.get("parent").map(|p| EntityPredicate {
            raw: Some(Arc::new(p.clone())),
            ..EntityPredicate::from_value(p.get("predicate").unwrap_or(p))
        });
        let partner = map.get("partner").map(|p| EntityPredicate {
            raw: Some(Arc::new(p.clone())),
            ..EntityPredicate::from_value(p.get("predicate").unwrap_or(p))
        });
        let child = map.get("child").map(|p| EntityPredicate {
            raw: Some(Arc::new(p.clone())),
            ..EntityPredicate::from_value(p.get("predicate").unwrap_or(p))
        });
        Self {
            parent,
            partner,
            child,
        }
    }
}

/// Strongly-typed recipe unlocked/crafted condition.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RecipePredicate {
    pub recipes: Vec<String>,
}

impl RecipePredicate {
    #[must_use]
    pub fn matches(&self, recipe_id: &str) -> bool {
        if self.recipes.is_empty() {
            return true;
        }
        self.recipes.iter().any(|r| matches_id(r, recipe_id))
    }

    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        let Value::Object(map) = val else {
            return Self::default();
        };
        let mut recipes = Vec::new();
        if let Some(r_val) = map.get("recipes").or_else(|| map.get("recipe")) {
            match r_val {
                Value::String(s) => recipes.push(s.clone()),
                Value::Array(arr) => {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            recipes.push(s.to_string());
                        }
                    }
                }
                _ => {}
            }
        }
        Self { recipes }
    }
}

/// Strongly-typed criterion conditions for all advancement trigger types.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "parsed once at load; criteria are stored in a list"
)]
pub enum CriterionConditions {
    InventoryChanged(InventoryChangedPredicate),
    Location(LocationPredicate),
    /// Vanilla `KilledTrigger` (`player_killed_entity`): the victim.
    PlayerKilledEntity(KillPredicate),
    /// Vanilla `KilledByArrowTrigger`.
    KilledByArrow(KilledByArrowPredicate),
    ChangedDimension(DimensionPredicate),
    SleptInBed,
    ConsumeItem(ItemPredicate),
    PlacedBlock(PlacedBlockPredicate),
    /// Vanilla `EnterBlockTrigger`: `blocks` holder set and `state` properties.
    EnterBlock {
        blocks: Option<Value>,
        state: Option<Value>,
    },
    /// Vanilla `SlideDownBlockTrigger`.
    SlideDownBlock {
        blocks: Option<Value>,
        state: Option<Value>,
    },
    FishingRodHooked(FishingRodHookedPredicate),
    FilledBucket(ItemPredicate),
    UsingItem {
        item: ItemPredicate,
        looking_at: Option<TagOrIdMatcher>,
    },
    UsedTotem(ItemPredicate),
    /// Vanilla `EntityHurtPlayerTrigger`: a `DamagePredicate`.
    EntityHurtPlayer {
        damage: Option<Arc<Value>>,
    },
    /// Vanilla `KilledTrigger` (`entity_killed_player`): the killer.
    EntityKilledPlayer(KillPredicate),
    /// Vanilla `PlayerHurtEntityTrigger`: a `DamagePredicate` and the hurt entity's condition.
    PlayerHurtEntity {
        damage: Option<Arc<Value>>,
        entity: Option<Arc<Value>>,
    },
    BredAnimals(BredAnimalsPredicate),
    /// Vanilla `UsedEnderEyeTrigger`: the horizontal distance to the structure.
    UsedEnderEye {
        distance: Option<FloatBounds>,
    },
    /// Vanilla `ItemUsedOnLocationTrigger`: the `location` conditions, tested at the block
    /// with its state and the tool.
    ItemUsedOnBlock(Option<Arc<Value>>),
    /// Vanilla `DefaultBlockInteractionTrigger`: like `item_used_on_block` without a tool.
    DefaultBlockUse(Option<Arc<Value>>),
    /// Vanilla `AnyBlockInteractionTrigger` (`any_block_use`).
    AnyBlockUse(Option<Arc<Value>>),
    /// Vanilla `TargetBlockTrigger`.
    TargetHit {
        signal_strength: Option<IntBounds>,
        projectile: Option<Arc<Value>>,
    },
    /// Vanilla `CuredZombieVillagerTrigger`.
    CuredZombieVillager {
        zombie: Option<Arc<Value>>,
        villager: Option<Arc<Value>>,
    },
    /// Vanilla `TradeTrigger`.
    VillagerTrade {
        villager: Option<Arc<Value>>,
        item: Option<Arc<Value>>,
    },
    /// `ItemUsedOnLocationTrigger` for an allay's drop.
    AllayDropItemOnBlock(Option<Arc<Value>>),
    /// Vanilla `PickedUpItemTrigger`: the stack and the thrower.
    ThrownItemPickedUpByPlayer {
        item: Option<Arc<Value>>,
        entity: Option<EntityPredicate>,
    },
    TameAnimal(EntityPredicate),
    ConstructBeacon(BeaconPredicate),
    /// Vanilla `RecipeCraftedTrigger`: the `recipes` holder set and the used ingredients.
    RecipeCrafted {
        recipes: Option<Value>,
        ingredients: Vec<Value>,
    },
    RecipeUnlocked(RecipePredicate),
    /// Vanilla `LootTableTrigger`: the `loot_tables` holder set.
    PlayerGeneratesContainerLoot(Value),
    /// Vanilla `EnchantedItemTrigger`.
    EnchantedItem {
        item: Option<Arc<Value>>,
        levels: Option<IntBounds>,
    },
    /// Vanilla `BrewedPotionTrigger`: a `PotionsPredicate` (potion holder set).
    BrewedPotion {
        potion: Option<Value>,
    },
    /// Vanilla `ItemDurabilityTrigger`.
    ItemDurabilityChanged {
        item: ItemPredicate,
        vehicle_type: Option<TagOrIdMatcher>,
        /// The durability left after the change.
        durability: Option<IntBounds>,
        /// The damage before minus the damage after.
        delta: Option<IntBounds>,
    },
    /// Vanilla `LevitationTrigger`.
    Levitation {
        distance: Option<DistancePredicate>,
        duration: Option<IntBounds>,
    },
    /// Vanilla `DistanceTrigger` (`fall_from_height`).
    FallFromHeight {
        start_position: Option<Arc<Value>>,
        distance: Option<DistancePredicate>,
        /// The vanilla advancement's player location (`y` at most this); datapacks test it
        /// through the `player` condition.
        end_y_max: Option<f64>,
    },
    /// Vanilla `FallAfterExplosionTrigger`.
    FallAfterExplosion {
        start_position: Option<Arc<Value>>,
        distance: Option<DistancePredicate>,
        /// The condition on the entity that caused the explosion.
        cause: Option<Arc<Value>>,
    },
    /// Vanilla `DistanceTrigger` (`nether_travel`).
    NetherTravel {
        start_position: Option<Arc<Value>>,
        distance: Option<DistancePredicate>,
    },
    /// Vanilla `DistanceTrigger` (`ride_entity_in_lava`).
    RideEntityInLava {
        start_position: Option<Arc<Value>>,
        distance: Option<DistancePredicate>,
        dimension: Option<String>,
        vehicle_type: Option<TagOrIdMatcher>,
    },
    ShotCrossbow(ItemPredicate),
    AvoidVibration,
    /// Vanilla `BeeNestDestroyedTrigger`.
    BeeNestDestroyed {
        blocks: Option<Value>,
        state: Option<Value>,
        item: Option<Arc<Value>>,
        num_bees_inside: Option<IntBounds>,
    },
    /// Vanilla `ChanneledLightningTrigger`: every condition must match one of the victims.
    ChanneledLightning {
        victims: Vec<Value>,
    },
    /// Vanilla `LightningStrikeTrigger`: the bolt, and one bystander.
    LightningStrike {
        lightning: Option<Arc<Value>>,
        bystander: Option<Arc<Value>>,
    },
    /// Vanilla `KilledTrigger` (`kill_mob_near_sculk_catalyst`): the victim.
    KillMobNearSculkCatalyst(KillPredicate),
    HeroOfTheVillage,
    RaidOmen,
    /// Vanilla `PlayerInteractTrigger`: the item and the entity's condition.
    PlayerInteractedWithEntity {
        item: Option<Arc<Value>>,
        entity: Option<Arc<Value>>,
    },
    /// Vanilla `PickedUpItemTrigger` (`thrown_item_picked_up_by_entity`).
    ThrownItemPickedUpByEntity {
        item: Option<Arc<Value>>,
        entity: Option<Arc<Value>>,
    },
    /// Vanilla `PlayerInteractTrigger` (`player_sheared_equipment`).
    PlayerShearedEquipment {
        item: Option<Arc<Value>>,
        entity: Option<Arc<Value>>,
    },
    StartedRiding(Option<EntityPredicate>),
    SummonedEntity(EntityPredicate),
    /// `RecipeCraftedTrigger` for a crafter.
    CrafterRecipeCrafted {
        recipes: Option<Value>,
        ingredients: Vec<Value>,
    },
    EffectsChanged {
        effects: MobEffectsPredicate,
        source: Option<EntityPredicate>,
    },
    SpearMobs {
        count: Option<i32>,
    },
    Impossible,
    Tick,
    Custom {
        trigger: String,
        conditions: Value,
    },
}

/// Vanilla `ContextAwarePredicate.matches` with `EntityPredicate.createContext`.
///
/// `entity` is `this` at the player's position `origin`. A list of loot conditions must all
/// pass; an object is an entity predicate.
#[must_use]
pub fn matches_context_aware(
    condition: &Value,
    entity: &dyn EntityBase,
    origin: Vector3<f64>,
) -> bool {
    let world = entity.get_entity().world.load_full();
    let params = crate::world::loot::LootContextParameters {
        world: Some(&world),
        this_entity: Some(entity),
        position: Some(origin),
        world_time: world.get_time_of_day() as u64,
        is_raining: Some(world.is_raining()),
        is_thundering: Some(world.is_thundering()),
        ..Default::default()
    };
    test_conditions(condition, &params)
}

/// A vanilla `ContextAwarePredicate` (one condition or a list) tested in `params`.
fn test_conditions(
    condition: &Value,
    params: &crate::world::loot::LootContextParameters<'_>,
) -> bool {
    let test = |condition: &Value| match condition {
        // A reference to a predicate file.
        Value::String(name) => crate::world::loot::evaluate_predicate(name, params),
        condition => crate::world::loot::evaluate_predicate_value(condition, params),
    };
    match condition {
        Value::Array(conditions) => conditions.iter().all(test),
        condition => test(condition),
    }
}

/// Vanilla `ItemUsedOnLocationTrigger.trigger`: the `location` conditions with the player as
/// `this`, the block's center as origin, its state and the tool.
#[must_use]
pub fn matches_location_context(
    condition: &Value,
    player: &dyn EntityBase,
    pos: &pumpkin_util::math::position::BlockPos,
    tool: Option<&pumpkin_data::item_stack::ItemStack>,
) -> bool {
    let world = player.get_entity().world.load_full();
    let params = crate::world::loot::LootContextParameters {
        world: Some(&world),
        this_entity: Some(player),
        position: Some(pos.to_centered_f64()),
        block_state: Some(world.get_block_state(pos)),
        tool: tool.cloned(),
        world_time: world.get_time_of_day() as u64,
        is_raining: Some(world.is_raining()),
        is_thundering: Some(world.is_thundering()),
        ..Default::default()
    };
    test_conditions(condition, &params)
}

/// A vanilla `HolderSet` given as an id, a `#tag` or a list of ids.
#[must_use]
pub fn holder_set_matches(set: &Value, registry: RegistryKey, id: &str) -> bool {
    match set {
        Value::String(expected) => matches_tag_or_id(registry, expected, id),
        Value::Array(entries) => entries
            .iter()
            .filter_map(Value::as_str)
            .any(|expected| matches_tag_or_id(registry, expected, id)),
        _ => false,
    }
}

/// A holder set of a registry without tags here (recipes, loot tables).
#[must_use]
pub fn id_set_matches(set: &Value, id: &str) -> bool {
    match set {
        Value::String(expected) => matches_id(expected, id),
        Value::Array(entries) => entries
            .iter()
            .filter_map(Value::as_str)
            .any(|expected| matches_id(expected, id)),
        _ => false,
    }
}

/// Vanilla `DamagePredicate.matches(player, source, dealt, taken, blocked)`.
#[must_use]
pub fn damage_matches(
    damage: &Value,
    info: &crate::entity::player::advancement::trigger::HurtInfo,
    player: &dyn EntityBase,
) -> bool {
    let world = player.get_entity().world.load_full();
    let origin = player.get_entity().pos.load();
    let attacker = info.attacker.as_ref().map(|entity| entity.0.as_ref());
    let direct = info.direct.as_ref().map(|entity| entity.0.as_ref());
    damage
        .get("dealt")
        .and_then(FloatBounds::from_value)
        .is_none_or(|bounds| bounds.matches(f64::from(info.dealt)))
        && damage
            .get("taken")
            .and_then(FloatBounds::from_value)
            .is_none_or(|bounds| bounds.matches(f64::from(info.taken)))
        && damage.get("source_entity").is_none_or(|predicate| {
            crate::world::loot::entity_predicate_matches(predicate, attacker, &world, origin)
        })
        && damage
            .get("blocked")
            .and_then(Value::as_bool)
            .is_none_or(|blocked| blocked == info.blocked)
        && damage.get("type").is_none_or(|predicate| {
            crate::world::loot::damage_source_predicate_matches(
                predicate,
                &world,
                origin,
                info.damage_type,
                direct,
                attacker,
            )
        })
}

/// A criterion's entity condition under `key`, keeping the datapack's JSON for live entities.
fn parse_entity_field(val: &Value, key: &str) -> Option<EntityPredicate> {
    let field = val.get(key)?;
    Some(EntityPredicate {
        raw: Some(Arc::new(field.clone())),
        ..parse_entity_pred(field)
    })
}

/// [`parse_entity_pred`] of the criterion's `entity` with the datapack's JSON kept.
fn parse_entity_criterion(val: &Value) -> EntityPredicate {
    EntityPredicate {
        raw: val.get("entity").cloned().map(Arc::new),
        ..parse_entity_pred(val)
    }
}

fn parse_entity_pred(val: &Value) -> EntityPredicate {
    // A list of loot conditions: one is read like the single form, several must all match.
    if let Value::Array(conditions) = val {
        return match conditions.as_slice() {
            [] => EntityPredicate::default(),
            [condition] => parse_entity_pred(condition),
            _ => EntityPredicate {
                all_of: conditions.iter().map(parse_entity_pred).collect(),
                ..EntityPredicate::default()
            },
        };
    }
    let condition = val
        .get("type")
        .or_else(|| val.get("condition"))
        .and_then(Value::as_str);
    if let Some(terms) = val.get("terms") {
        match condition {
            // `all_of` holds the same list as the plain list form.
            Some("minecraft:all_of") => return parse_entity_pred(terms),
            Some("minecraft:any_of") => {
                return EntityPredicate {
                    any_of: Some(terms.as_array().map_or_else(Vec::new, |terms| {
                        terms.iter().map(parse_entity_pred).collect()
                    })),
                    ..EntityPredicate::default()
                };
            }
            _ => {}
        }
    }
    val.get("predicate").map_or_else(
        || {
            val.get("entity").map_or_else(
                || EntityPredicate::from_value(val),
                |p| {
                    if p.is_object() {
                        EntityPredicate::from_value(p.get("predicate").unwrap_or(p))
                    } else {
                        EntityPredicate::from_value(val)
                    }
                },
            )
        },
        EntityPredicate::from_value,
    )
}

/// The damage that killed, as vanilla `DamageSourcePredicate` reads it.
#[derive(Clone, Copy)]
pub struct KillingBlow<'a> {
    pub damage_type: pumpkin_data::damage::DamageType,
    /// The entity that dealt the damage directly (an arrow, or the attacker itself).
    pub direct: Option<&'a dyn EntityBase>,
    /// The entity responsible for it.
    pub attacker: Option<&'a dyn EntityBase>,
}

/// Vanilla `KilledTrigger.TriggerInstance`: `entity` (the victim or the killer) and
/// `killing_blow`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KillPredicate {
    pub entity: Option<EntityPredicate>,
    pub killing_blow: Option<Arc<Value>>,
}

impl KillPredicate {
    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        Self {
            entity: val.get("entity").map(|_| parse_entity_criterion(val)),
            killing_blow: val.get("killing_blow").cloned().map(Arc::new),
        }
    }

    /// The entity seen from the player at `origin`, and the killing blow.
    #[must_use]
    pub fn matches(
        &self,
        entity: &dyn EntityBase,
        origin: Vector3<f64>,
        world: &crate::world::World,
        blow: KillingBlow<'_>,
    ) -> bool {
        self.entity
            .as_ref()
            .is_none_or(|pred| pred.matches_entity(entity, origin))
            && self.killing_blow.as_ref().is_none_or(|predicate| {
                crate::world::loot::damage_source_predicate_matches(
                    predicate,
                    world,
                    origin,
                    blow.damage_type,
                    blow.direct,
                    blow.attacker,
                )
            })
    }
}

/// Vanilla `KilledByArrowTrigger.TriggerInstance`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KilledByArrowPredicate {
    /// Loot conditions that each need a different victim.
    pub victims: Vec<Arc<Value>>,
    pub unique_entity_types: Option<IntBounds>,
    pub fired_from_weapon: Option<Arc<Value>>,
}

impl KilledByArrowPredicate {
    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        Self {
            victims: val
                .get("victims")
                .and_then(Value::as_array)
                .map(|victims| victims.iter().cloned().map(Arc::new).collect())
                .unwrap_or_default(),
            unique_entity_types: val
                .get("unique_entity_types")
                .and_then(IntBounds::from_value),
            fired_from_weapon: val.get("fired_from_weapon").cloned().map(Arc::new),
        }
    }

    /// Vanilla `matches`: the weapon, then each victim condition takes the first victim left
    /// that passes it, then the number of distinct victim types.
    #[must_use]
    pub fn matches(
        &self,
        victims: &[Arc<dyn EntityBase>],
        origin: Vector3<f64>,
        weapon: Option<&pumpkin_data::item_stack::ItemStack>,
    ) -> bool {
        if let Some(predicate) = &self.fired_from_weapon
            && !weapon
                .is_some_and(|weapon| crate::world::loot::item_predicate_matches(weapon, predicate))
        {
            return false;
        }
        let mut left: Vec<&Arc<dyn EntityBase>> = victims.iter().collect();
        for condition in &self.victims {
            let Some(index) = left
                .iter()
                .position(|victim| matches_context_aware(condition, victim.as_ref(), origin))
            else {
                return false;
            };
            left.remove(index);
        }
        let mut types: Vec<u16> = victims
            .iter()
            .map(|victim| victim.get_entity().entity_type.id)
            .collect();
        types.sort_unstable();
        types.dedup();
        self.unique_entity_types
            .as_ref()
            .is_none_or(|bounds| bounds.matches(types.len() as i64))
    }
}

/// Vanilla `FishingRodHookedTrigger.TriggerInstance`: `rod`, `entity` (the hooked entity, or
/// the hook itself) and `item` (the hooked item entity's stack or any caught stack).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FishingRodHookedPredicate {
    pub rod: Option<ItemPredicate>,
    /// A `ContextAwarePredicate`, tested on the live entity.
    pub entity: Option<Arc<Value>>,
    pub item: Option<ItemPredicate>,
}

/// One stack as the advancement predicates read it: item key, count and enchantments.
#[derive(Clone, Debug)]
pub struct StackSummary {
    pub item_key: String,
    pub count: u32,
    pub enchantments: Vec<(String, u32)>,
    /// The stack itself, for predicates a datapack wrote.
    pub stack: TriggerStackRef,
}

/// An item stack kept for a predicate test, printed by its item.
#[derive(Clone)]
pub struct TriggerStackRef(pub pumpkin_data::item_stack::ItemStack);

impl std::ops::Deref for TriggerStackRef {
    type Target = pumpkin_data::item_stack::ItemStack;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::fmt::Debug for TriggerStackRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.0.item_count, self.0.item.registry_key)
    }
}

impl StackSummary {
    #[must_use]
    pub fn of(stack: &pumpkin_data::item_stack::ItemStack) -> Self {
        let enchantments = stack
            .get_data_component::<pumpkin_data::data_component_impl::EnchantmentsImpl>()
            .map(|e| {
                e.enchantment
                    .iter()
                    .map(|(ench, level)| {
                        (
                            ench.registry_key.to_string(),
                            u32::try_from(*level).unwrap_or(0),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            item_key: format!("minecraft:{}", stack.item.registry_key),
            count: u32::from(stack.item_count),
            enchantments,
            stack: TriggerStackRef(stack.clone()),
        }
    }

    #[must_use]
    pub fn matches(&self, pred: &ItemPredicate) -> bool {
        if pred.raw.is_some() {
            return pred.matches_stack(&self.stack);
        }
        self.matches_typed(pred)
    }

    fn matches_typed(&self, pred: &ItemPredicate) -> bool {
        let enchantments: Vec<(&str, u32)> = self
            .enchantments
            .iter()
            .map(|(name, level)| (name.as_str(), *level))
            .collect();
        pred.matches(&self.item_key, self.count, &enchantments)
    }
}

impl FishingRodHookedPredicate {
    #[must_use]
    pub fn from_value(val: &Value) -> Self {
        Self {
            rod: val.get("rod").map(ItemPredicate::from_value),
            entity: field(val, "entity"),
            item: val.get("item").map(ItemPredicate::from_value),
        }
    }

    /// Vanilla `TriggerInstance.matches`.
    #[must_use]
    pub fn matches(
        &self,
        rod: &StackSummary,
        entity: &dyn EntityBase,
        origin: Vector3<f64>,
        hooked_item: Option<&StackSummary>,
        caught: &[StackSummary],
    ) -> bool {
        if self.rod.as_ref().is_some_and(|pred| !rod.matches(pred)) {
            return false;
        }
        if self
            .entity
            .as_deref()
            .is_some_and(|pred| !matches_context_aware(pred, entity, origin))
        {
            return false;
        }
        if let Some(pred) = &self.item {
            let hooked = hooked_item.is_some_and(|stack| stack.matches(pred));
            if !hooked && !caught.iter().any(|stack| stack.matches(pred)) {
                return false;
            }
        }
        true
    }
}

/// A criterion's `item` predicate; none matches every stack.
fn parse_item_pred(val: &Value) -> ItemPredicate {
    val.get("item")
        .map_or_else(ItemPredicate::default, ItemPredicate::from_value)
}

/// A criterion field kept as the datapack wrote it.
fn field(val: &Value, key: &str) -> Option<Arc<Value>> {
    val.get(key).cloned().map(Arc::new)
}

/// A list field of a criterion (a missing one is empty).
fn list(val: &Value, key: &str) -> Vec<Value> {
    val.get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

impl CriterionConditions {
    #[must_use]
    #[expect(clippy::too_many_lines)]
    pub fn parse(trigger: &str, json_str: &str) -> Self {
        let val: Value = serde_json::from_str(json_str).unwrap_or(Value::Null);
        match trigger {
            "minecraft:inventory_changed" => {
                Self::InventoryChanged(InventoryChangedPredicate::from_value(&val))
            }
            // A player trigger: all of it is the `player` condition, tested for every listener.
            "minecraft:location" => Self::Location(LocationPredicate::default()),
            "minecraft:player_killed_entity" => {
                Self::PlayerKilledEntity(KillPredicate::from_value(&val))
            }
            "minecraft:killed_by_arrow" => {
                Self::KilledByArrow(KilledByArrowPredicate::from_value(&val))
            }
            "minecraft:changed_dimension" => {
                Self::ChangedDimension(DimensionPredicate::from_value(&val))
            }
            "minecraft:slept_in_bed" => Self::SleptInBed,
            "minecraft:consume_item" => Self::ConsumeItem(parse_item_pred(&val)),
            "minecraft:placed_block" => Self::PlacedBlock(PlacedBlockPredicate::from_value(&val)),
            "minecraft:enter_block" => Self::EnterBlock {
                blocks: val.get("blocks").cloned(),
                state: val.get("state").cloned(),
            },
            "minecraft:slide_down_block" => Self::SlideDownBlock {
                blocks: val.get("blocks").cloned(),
                state: val.get("state").cloned(),
            },
            "minecraft:fishing_rod_hooked" => {
                Self::FishingRodHooked(FishingRodHookedPredicate::from_value(&val))
            }
            "minecraft:filled_bucket" => Self::FilledBucket(parse_item_pred(&val)),
            "minecraft:using_item" => {
                let looking_at = val
                    .get("player")
                    .and_then(|p| p.get("predicate"))
                    .and_then(|pred| pred.get("minecraft:type_specific/player"))
                    .and_then(|p| p.get("looking_at"))
                    .and_then(|l| l.get("minecraft:entity_type").or_else(|| l.get("type")))
                    .and_then(TagOrIdMatcher::from_value);
                // `looking_at` is part of the `player` condition, tested for every listener.
                let _ = looking_at;
                Self::UsingItem {
                    item: parse_item_pred(&val),
                    looking_at: None,
                }
            }
            "minecraft:used_totem" => Self::UsedTotem(parse_item_pred(&val)),
            "minecraft:entity_hurt_player" => Self::EntityHurtPlayer {
                damage: field(&val, "damage"),
            },
            "minecraft:entity_killed_player" => {
                Self::EntityKilledPlayer(KillPredicate::from_value(&val))
            }
            "minecraft:player_hurt_entity" => Self::PlayerHurtEntity {
                damage: field(&val, "damage"),
                entity: field(&val, "entity"),
            },
            "minecraft:bred_animals" => Self::BredAnimals(BredAnimalsPredicate::from_value(&val)),
            "minecraft:used_ender_eye" => Self::UsedEnderEye {
                distance: val.get("distance").and_then(FloatBounds::from_value),
            },
            "minecraft:item_used_on_block" => Self::ItemUsedOnBlock(field(&val, "location")),
            "minecraft:default_block_use" => Self::DefaultBlockUse(field(&val, "location")),
            "minecraft:any_block_use" => Self::AnyBlockUse(field(&val, "location")),
            "minecraft:target_hit" => Self::TargetHit {
                signal_strength: val.get("signal_strength").and_then(IntBounds::from_value),
                projectile: field(&val, "projectile"),
            },
            "minecraft:cured_zombie_villager" => Self::CuredZombieVillager {
                zombie: field(&val, "zombie"),
                villager: field(&val, "villager"),
            },
            "minecraft:villager_trade" => Self::VillagerTrade {
                villager: field(&val, "villager"),
                item: field(&val, "item"),
            },
            "minecraft:allay_drop_item_on_block" => {
                Self::AllayDropItemOnBlock(field(&val, "location"))
            }
            "minecraft:thrown_item_picked_up_by_player" => Self::ThrownItemPickedUpByPlayer {
                item: val.get("item").cloned().map(Arc::new),
                entity: val.get("entity").map(|_| parse_entity_criterion(&val)),
            },
            "minecraft:tame_animal" => Self::TameAnimal(parse_entity_criterion(&val)),
            "minecraft:construct_beacon" => {
                Self::ConstructBeacon(BeaconPredicate::from_value(&val))
            }
            "minecraft:recipe_crafted" => Self::RecipeCrafted {
                recipes: val.get("recipes").cloned(),
                ingredients: list(&val, "ingredients"),
            },
            "minecraft:recipe_unlocked" => Self::RecipeUnlocked(RecipePredicate::from_value(&val)),
            "minecraft:player_generates_container_loot" => Self::PlayerGeneratesContainerLoot(
                val.get("loot_tables").cloned().unwrap_or(Value::Null),
            ),
            "minecraft:enchanted_item" => Self::EnchantedItem {
                item: field(&val, "item"),
                levels: val.get("levels").and_then(IntBounds::from_value),
            },
            "minecraft:brewed_potion" => Self::BrewedPotion {
                potion: val.get("potion").cloned(),
            },
            "minecraft:item_durability_changed" => {
                let vehicle_type = val
                    .get("player")
                    .and_then(|p| p.get("predicate"))
                    .and_then(|pred| {
                        pred.get("minecraft:vehicle")
                            .or_else(|| pred.get("vehicle"))
                    })
                    .and_then(|v| v.get("minecraft:entity_type").or_else(|| v.get("type")))
                    .and_then(TagOrIdMatcher::from_value);
                // The vehicle is part of the `player` condition, tested for every listener.
                let _ = vehicle_type;
                Self::ItemDurabilityChanged {
                    item: parse_item_pred(&val),
                    vehicle_type: None,
                    durability: val.get("durability").and_then(IntBounds::from_value),
                    delta: val.get("delta").and_then(IntBounds::from_value),
                }
            }
            "minecraft:levitation" => Self::Levitation {
                distance: val.get("distance").and_then(DistancePredicate::from_value),
                duration: val.get("duration").and_then(IntBounds::from_value),
            },
            "minecraft:fall_from_height" => Self::FallFromHeight {
                start_position: val.get("start_position").cloned().map(Arc::new),
                distance: val.get("distance").and_then(DistancePredicate::from_value),
                end_y_max: None,
            },
            "minecraft:fall_after_explosion" => Self::FallAfterExplosion {
                start_position: val.get("start_position").cloned().map(Arc::new),
                distance: val.get("distance").and_then(DistancePredicate::from_value),
                cause: field(&val, "cause"),
            },
            "minecraft:nether_travel" => Self::NetherTravel {
                start_position: val.get("start_position").cloned().map(Arc::new),
                distance: val.get("distance").and_then(DistancePredicate::from_value),
            },
            "minecraft:ride_entity_in_lava" => {
                let distance = val.get("distance").and_then(DistancePredicate::from_value);
                let dimension = val
                    .get("player")
                    .and_then(|p| p.get("predicate"))
                    .and_then(|pred| {
                        pred.get("minecraft:location")
                            .or_else(|| pred.get("location"))
                    })
                    .and_then(|l| l.get("dimension"))
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                let vehicle_type = val
                    .get("player")
                    .and_then(|p| p.get("predicate"))
                    .and_then(|pred| {
                        pred.get("minecraft:vehicle")
                            .or_else(|| pred.get("vehicle"))
                    })
                    .and_then(|v| v.get("minecraft:entity_type").or_else(|| v.get("type")))
                    .and_then(TagOrIdMatcher::from_value);
                // Dimension and vehicle are part of the `player` condition.
                let _ = (dimension, vehicle_type);
                Self::RideEntityInLava {
                    start_position: val.get("start_position").cloned().map(Arc::new),
                    distance,
                    dimension: None,
                    vehicle_type: None,
                }
            }
            "minecraft:shot_crossbow" => Self::ShotCrossbow(parse_item_pred(&val)),
            "minecraft:avoid_vibration" => Self::AvoidVibration,
            "minecraft:bee_nest_destroyed" => Self::BeeNestDestroyed {
                blocks: val.get("blocks").cloned(),
                state: val.get("state").cloned(),
                item: field(&val, "item"),
                num_bees_inside: val.get("num_bees_inside").and_then(IntBounds::from_value),
            },
            "minecraft:channeled_lightning" => Self::ChanneledLightning {
                victims: list(&val, "victims"),
            },
            "minecraft:lightning_strike" => Self::LightningStrike {
                lightning: field(&val, "lightning"),
                bystander: field(&val, "bystander"),
            },
            "minecraft:kill_mob_near_sculk_catalyst" => {
                Self::KillMobNearSculkCatalyst(KillPredicate::from_value(&val))
            }
            "minecraft:hero_of_the_village" => Self::HeroOfTheVillage,
            "minecraft:raid_omen" => Self::RaidOmen,
            "minecraft:player_interacted_with_entity" => Self::PlayerInteractedWithEntity {
                item: field(&val, "item"),
                entity: field(&val, "entity"),
            },
            "minecraft:thrown_item_picked_up_by_entity" => Self::ThrownItemPickedUpByEntity {
                item: field(&val, "item"),
                entity: field(&val, "entity"),
            },
            "minecraft:player_sheared_equipment" => Self::PlayerShearedEquipment {
                item: field(&val, "item"),
                entity: field(&val, "entity"),
            },
            // A player trigger: all of it is the `player` condition.
            "minecraft:started_riding" => Self::StartedRiding(None),
            "minecraft:summoned_entity" => Self::SummonedEntity(parse_entity_criterion(&val)),
            "minecraft:crafter_recipe_crafted" => Self::CrafterRecipeCrafted {
                recipes: val.get("recipes").cloned(),
                ingredients: list(&val, "ingredients"),
            },
            "minecraft:effects_changed" => Self::EffectsChanged {
                effects: MobEffectsPredicate::from_value(
                    val.get("effects").unwrap_or(&Value::Null),
                ),
                source: parse_entity_field(&val, "source"),
            },
            "minecraft:spear_mobs" => Self::SpearMobs {
                count: val.get("count").and_then(Value::as_i64).map(|v| v as i32),
            },
            "minecraft:impossible" => Self::Impossible,
            "minecraft:tick" => Self::Tick,
            _ => Self::Custom {
                trigger: trigger.to_string(),
                conditions: val,
            },
        }
    }
}

// Backward-compatible standalone matching functions

/// Matches an individual item predicate.
#[must_use]
pub fn matches_item(
    item_pred: &Value,
    item_key: &str,
    count: u32,
    enchantments: &[(&str, u32)],
) -> bool {
    ItemPredicate::from_value(item_pred).matches(item_key, count, enchantments)
}

/// Evaluates conditions for `minecraft:inventory_changed`.
#[must_use]
pub fn matches_inventory_condition(
    cond: &Value,
    inventory: &[pumpkin_data::item_stack::ItemStack],
    slots_full: usize,
    slots_empty: usize,
    slots_occupied: usize,
) -> bool {
    InventoryChangedPredicate::from_value(cond).matches(
        inventory,
        slots_full,
        slots_empty,
        slots_occupied,
    )
}

/// Evaluates conditions for `minecraft:location`.
#[expect(
    clippy::too_many_arguments,
    reason = "location condition has many properties"
)]
#[must_use]
pub fn matches_location_condition(
    cond: &Value,
    pos: (f64, f64, f64),
    biome: Option<&str>,
    dimension: Option<&str>,
    _features: &[&str],
    can_see_sky: Option<bool>,
    step_block: Option<&str>,
    feet_item: Option<&str>,
    _is_sneaking: bool,
) -> bool {
    LocationPredicate::from_value(cond).matches(
        pos,
        biome,
        dimension,
        step_block,
        can_see_sky,
        None,
        step_block,
        feet_item,
    )
}

/// Evaluates conditions for `minecraft:player_killed_entity`.
#[must_use]
pub fn matches_entity_condition(
    cond: &Value,
    entity_key: &str,
    target_type: &str,
    distance: Option<f64>,
    _location: Option<(&str, (f64, f64, f64))>,
    is_baby: Option<bool>,
    _variant: Option<&str>,
) -> bool {
    let pred_val = cond.get(entity_key).unwrap_or(cond);
    EntityPredicate::from_value(pred_val).matches(target_type, distance, is_baby)
}

/// Evaluates conditions for `minecraft:placed_block` and `minecraft:item_used_on_block`.
#[must_use]
pub fn matches_placed_block_condition(cond: &Value, block_id: &str, item_id: Option<&str>) -> bool {
    PlacedBlockPredicate::from_value(cond).matches(block_id, item_id)
}

/// Evaluates conditions for `minecraft:changed_dimension`.
#[must_use]
pub fn matches_dimension_condition(cond: &Value, from: Option<&str>, to: &str) -> bool {
    DimensionPredicate::from_value(cond).matches(from, to)
}

/// Evaluates conditions for `minecraft:recipe_unlocked` and `minecraft:recipe_crafted`.
#[must_use]
pub fn matches_recipe_condition(cond: &Value, recipe_id: &str) -> bool {
    RecipePredicate::from_value(cond).matches(recipe_id)
}

/// Evaluates conditions for `minecraft:consume_item`, `minecraft:filled_bucket`, `minecraft:fishing_rod_hooked`, `minecraft:used_totem`.
#[must_use]
pub fn matches_item_condition(cond: &Value, item_key: &str) -> bool {
    ItemPredicate::from_value(cond).matches(item_key, 1, &[])
}

/// Evaluates conditions for `minecraft:construct_beacon`.
#[must_use]
pub fn matches_beacon_condition(cond: &Value, level: i32) -> bool {
    BeaconPredicate::from_value(cond).matches(level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_id_works() {
        assert!(matches_id("minecraft:stone", "stone"));
        assert!(matches_id("stone", "minecraft:stone"));
        assert!(matches_id("minecraft:stone", "minecraft:stone"));
        assert!(!matches_id("minecraft:stone", "minecraft:dirt"));
    }

    #[test]
    fn matches_int_bounds_works() {
        assert!(matches_int_bounds(&json!(5), 5));
        assert!(!matches_int_bounds(&json!(5), 4));
        assert!(matches_int_bounds(&json!({"min": 1, "max": 10}), 5));
        assert!(matches_int_bounds(&json!({"min": 5}), 5));
        assert!(matches_int_bounds(&json!({"min": 5}), 10));
        assert!(!matches_int_bounds(&json!({"min": 5}), 4));
        assert!(matches_int_bounds(&json!({"max": 5}), 5));
        assert!(!matches_int_bounds(&json!({"max": 5}), 6));
    }

    #[test]
    fn matches_item_predicate_works() {
        let pred = json!({
            "items": "minecraft:stone_pickaxe",
            "count": {"min": 1}
        });
        assert!(matches_item(&pred, "stone_pickaxe", 1, &[]));
        assert!(matches_item(&pred, "minecraft:stone_pickaxe", 2, &[]));
        assert!(!matches_item(&pred, "iron_pickaxe", 1, &[]));

        // Array of items
        let pred_arr = json!({
            "items": ["minecraft:stone", "minecraft:cobblestone"]
        });
        assert!(matches_item(&pred_arr, "stone", 1, &[]));
        assert!(matches_item(&pred_arr, "cobblestone", 1, &[]));
        assert!(!matches_item(&pred_arr, "dirt", 1, &[]));
    }

    #[test]
    fn matches_inventory_condition_works() {
        let cond = json!({
            "items": [
                {"items": "minecraft:crafting_table"}
            ]
        });
        let inv = [pumpkin_data::item_stack::ItemStack::new(
            1,
            &pumpkin_data::item::Item::CRAFTING_TABLE,
        )];
        assert!(matches_inventory_condition(&cond, &inv, 0, 35, 1));

        let empty_inv = [];
        assert!(!matches_inventory_condition(&cond, &empty_inv, 0, 36, 0));
    }

    #[test]
    fn matches_location_condition_works() {
        let cond = json!({
            "player": {
                "type": "minecraft:entity_properties",
                "entity": "this",
                "predicate": {
                    "minecraft:location": {
                        "biomes": "minecraft:badlands",
                        "dimension": "minecraft:overworld"
                    }
                }
            }
        });
        assert!(matches_location_condition(
            &cond,
            (0.0, 64.0, 0.0),
            Some("badlands"),
            Some("minecraft:overworld"),
            &[],
            None,
            None,
            None,
            false,
        ));
        assert!(!matches_location_condition(
            &cond,
            (0.0, 64.0, 0.0),
            Some("desert"),
            Some("minecraft:overworld"),
            &[],
            None,
            None,
            None,
            false,
        ));
    }

    #[test]
    fn matches_dimension_condition_works() {
        let cond = json!({
            "to": "minecraft:the_nether"
        });
        assert!(matches_dimension_condition(
            &cond,
            None,
            "minecraft:the_nether"
        ));
        assert!(matches_dimension_condition(&cond, None, "the_nether"));
        assert!(!matches_dimension_condition(
            &cond,
            None,
            "minecraft:the_end"
        ));
    }

    #[test]
    fn location_structure_condition_does_not_match_everywhere() {
        for structures in [json!("minecraft:fortress"), json!(["minecraft:fortress"])] {
            let predicate = LocationPredicate::from_value(&json!({
                "player": {
                    "type": "minecraft:entity_properties",
                    "entity": "this",
                    "predicate": { "minecraft:location": { "structures": structures } }
                }
            }));
            assert!(predicate.structure.is_some());
            assert!(!predicate.matches(
                (0.0, 64.0, 0.0),
                Some("plains"),
                Some("minecraft:overworld"),
                None,
                None,
                None,
                None,
                None,
            ));
        }
    }

    #[test]
    fn typed_criterion_conditions_parsing() {
        let cond = CriterionConditions::parse(
            "minecraft:inventory_changed",
            r#"{"items":[{"items":"minecraft:diamond","count":{"min":1}}]}"#,
        );
        match &cond {
            CriterionConditions::InventoryChanged(pred) => {
                let inv = [pumpkin_data::item_stack::ItemStack::new(
                    2,
                    &pumpkin_data::item::Item::DIAMOND,
                )];
                assert!(pred.matches(&inv, 0, 35, 1));
                let inv_wood = [pumpkin_data::item_stack::ItemStack::new(
                    2,
                    &pumpkin_data::item::Item::OAK_PLANKS,
                )];
                assert!(!pred.matches(&inv_wood, 0, 35, 1));
            }
            _ => panic!("Expected InventoryChanged variant"),
        }
    }

    #[test]
    fn walk_on_powder_snow_predicate() {
        // The trigger leaves this to the generic `player` check; the typed predicate still reads it.
        let cond = CriterionConditions::Location(LocationPredicate::from_value(
            &serde_json::from_str::<Value>(
                r#"{
                "player": {
                    "type": "minecraft:entity_properties",
                    "predicate": {
                        "minecraft:equipment": { "feet": { "items": "minecraft:leather_boots" } },
                        "minecraft:stepping_on": { "block": { "blocks": "minecraft:powder_snow" } }
                    }
                }
            }"#,
            )
            .expect("valid json"),
        ));
        match &cond {
            CriterionConditions::Location(pred) => {
                assert!(pred.matches(
                    (0.0, 64.0, 0.0),
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some("powder_snow"),
                    Some("leather_boots")
                ));
                assert!(!pred.matches(
                    (0.0, 64.0, 0.0),
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some("stone"),
                    Some("leather_boots")
                ));
                assert!(!pred.matches(
                    (0.0, 64.0, 0.0),
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some("powder_snow"),
                    Some("diamond_boots")
                ));
            }
            _ => panic!("Expected Location variant"),
        }
    }

    #[test]
    fn ride_boat_with_goat_predicate() {
        // The trigger leaves this to the generic `player` check; the typed predicate still reads it.
        let json: Value = serde_json::from_str(
            r##"{
                "player": {
                    "type": "minecraft:entity_properties",
                    "predicate": {
                        "vehicle": {
                            "type": "#minecraft:boat",
                            "passenger": { "type": "minecraft:goat" }
                        }
                    }
                }
            }"##,
        )
        .expect("valid json");
        let cond = CriterionConditions::StartedRiding(json.get("player").map(parse_entity_pred));
        match &cond {
            CriterionConditions::StartedRiding(Some(pred)) => {
                assert!(
                    pred.vehicle_type
                        .as_ref()
                        .unwrap()
                        .matches(RegistryKey::EntityType, "minecraft:oak_boat")
                );
                assert!(
                    pred.passenger_type
                        .as_ref()
                        .unwrap()
                        .matches(RegistryKey::EntityType, "minecraft:goat")
                );
                assert!(
                    !pred
                        .passenger_type
                        .as_ref()
                        .unwrap()
                        .matches(RegistryKey::EntityType, "minecraft:pig")
                );
            }
            _ => panic!("Expected StartedRiding variant"),
        }
    }

    #[test]
    fn effects_changed_source_given_as_conditions() {
        let source = |json: &str| match CriterionConditions::parse(
            "minecraft:effects_changed",
            &format!(r#"{{ "source": {json} }}"#),
        ) {
            CriterionConditions::EffectsChanged { source, .. } => source,
            _ => None,
        };
        let condition = r#"{ "condition": "minecraft:entity_properties", "entity": "this",
            "predicate": { "type": "minecraft:dolphin" } }"#;

        let single = source(&format!("[{condition}]")).expect("a source");
        assert!(single.matches("minecraft:dolphin", None, None));
        assert!(!single.matches("minecraft:zombie", None, None));

        let several = source(&format!("[{condition}, {condition}]")).expect("a source");
        assert!(several.matches("minecraft:dolphin", None, None));
        assert!(!several.matches("minecraft:zombie", None, None));
        let adult = r#"{ "condition": "minecraft:entity_properties", "entity": "this",
            "predicate": { "flags": { "is_baby": false } } }"#;
        let adult_dolphin = source(&format!("[{condition}, {adult}]")).expect("a source");
        assert!(adult_dolphin.matches("minecraft:dolphin", None, Some(false)));
        assert!(!adult_dolphin.matches("minecraft:dolphin", None, Some(true)));

        let all_of = source(&format!(
            r#"{{ "type": "minecraft:all_of", "terms": [{condition}] }}"#
        ))
        .expect("a source");
        assert!(all_of.matches("minecraft:dolphin", None, None));
        assert!(!all_of.matches("minecraft:zombie", None, None));

        let all_of = source(&format!(
            r#"{{ "condition": "minecraft:all_of", "terms": [{condition}] }}"#
        ))
        .expect("a source");
        assert!(!all_of.matches("minecraft:zombie", None, None));

        let any_of = source(&format!(
            r#"[{{ "condition": "minecraft:any_of", "terms": [{condition}, {{
                "condition": "minecraft:entity_properties", "entity": "this",
                "predicate": {{ "type": "minecraft:bee" }} }}] }}]"#
        ))
        .expect("a source");
        assert!(any_of.matches("minecraft:dolphin", None, None));
        assert!(any_of.matches("minecraft:bee", None, None));
        assert!(!any_of.matches("minecraft:pufferfish", None, None));
    }
}
