//! Enchantments from the loaded datapacks (vanilla `Registries.ENCHANTMENT` is a datapack
//! registry). The generated table has vanilla's; an enchantment a datapack adds or replaces is
//! parsed here, the same way the codegen reads vanilla's files, and leaked: entries live as long
//! as the server, like the generated ones.

use std::collections::HashMap;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use pumpkin_util::loot_table::{DynamicLootCondition, LootCondition};
use pumpkin_util::math::float_provider::{
    FloatProvider, NormalFloatProvider, TrapezoidFloatProvider, UniformFloatProvider,
};
use pumpkin_util::math::vector3::Vector3;
use serde_json::Value;

use crate::attributes::Attributes;
use crate::data_component_impl::Operation;
use crate::enchantment::{
    AttributeModifierSlot, ChargingSounds, ConditionalEffect, Cost, Enchantment,
    EnchantmentAttributeEffect, EnchantmentEffects, EnchantmentEntityEffect, EnchantmentTarget,
    EnchantmentValueEffect, LevelBasedValue, PositionSource, PositionSourceType,
    ReplaceDiskPredicate, TargetedConditionalEffect, VelocitySource,
};
use crate::tag::{RegistryKey, Tag, get_tag};

/// The requirements of an enchantment effect (vanilla `ConditionalEffect.requirements`).
#[derive(Clone, Copy, Debug)]
pub enum EnchantmentCondition {
    /// From vanilla's own data, generated.
    BuiltIn(LootCondition),
    /// From a datapack.
    Loaded(&'static DynamicLootCondition),
}

struct Loaded {
    all: &'static [&'static Enchantment],
    by_id: HashMap<u8, &'static Enchantment>,
    by_name: HashMap<String, &'static Enchantment>,
}

/// Null while no datapack defines an enchantment. Replaced registries are never freed.
static LOADED: AtomicPtr<Loaded> = AtomicPtr::new(ptr::null_mut());

fn loaded() -> Option<&'static Loaded> {
    // SAFETY: the pointer is null or comes from `Box::leak` in `set_loaded`.
    unsafe { LOADED.load(Ordering::Acquire).as_ref() }
}

fn full_name(name: &str) -> String {
    if name.contains(':') {
        name.to_string()
    } else {
        format!("minecraft:{name}")
    }
}

fn bare(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

impl Enchantment {
    /// Every enchantment of the registry, by network id.
    pub fn all() -> std::slice::Iter<'static, &'static Self> {
        loaded().map_or_else(Self::built_in_all, |loaded| loaded.all.iter())
    }

    /// The enchantment `name` (with or without `minecraft:`), as the datapacks define it.
    #[must_use]
    pub fn from_name(name: &str) -> Option<&'static Self> {
        match loaded() {
            Some(loaded) => loaded.by_name.get(&full_name(name)).copied(),
            None => Self::built_in_from_name(name),
        }
    }

    /// The enchantment with network id `id`.
    #[must_use]
    pub fn from_id(id: u8) -> Option<&'static Self> {
        match loaded() {
            Some(loaded) => loaded.by_id.get(&id).copied(),
            None => Self::built_in_from_id(id),
        }
    }
}

/// Tests enchantment requirements in vanilla's item context (`Enchantment.itemContext`: the
/// stack as `TOOL` and the enchantment level). The server installs it at load; until then
/// `ItemStack::damage_item` falls back to Unbreaking's armor split.
pub type ItemRequirementTest = fn(EnchantmentCondition, &crate::item_stack::ItemStack, i32) -> bool;

static ITEM_REQUIREMENT_TEST: std::sync::OnceLock<ItemRequirementTest> = std::sync::OnceLock::new();

/// Installs the item context requirement test (once; later calls are ignored).
pub fn set_item_requirement_test(test: ItemRequirementTest) {
    let _ = ITEM_REQUIREMENT_TEST.set(test);
}

/// The installed item context requirement test.
#[must_use]
pub fn item_requirement_test() -> Option<ItemRequirementTest> {
    ITEM_REQUIREMENT_TEST.get().copied()
}

/// Makes the registry the vanilla enchantments plus `definitions` (name and datapack JSON),
/// which add entries or replace vanilla ones. `raw_id` gives the network id of an entry,
/// `predicate` the JSON of a named predicate. Returns the entries that failed to load; they are
/// left out, or keep their vanilla definition.
pub fn set_loaded<'a>(
    definitions: impl IntoIterator<Item = (&'a str, &'a Value)>,
    raw_id: &impl Fn(&str) -> Option<u32>,
    predicate: &impl Fn(&str) -> Option<Value>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut entries: HashMap<u8, &'static Enchantment> = Enchantment::built_in_all()
        .map(|enchantment| (enchantment.id, *enchantment))
        .collect();
    let mut changed = false;
    for (name, json) in definitions {
        let name = full_name(name);
        let id = match raw_id(&name).map(u8::try_from) {
            Some(Ok(id)) => id,
            Some(Err(_)) => {
                errors.push(format!("{name}: more than 256 enchantments"));
                continue;
            }
            None => {
                errors.push(format!("{name}: not in the enchantment registry"));
                continue;
            }
        };
        match parse(&name, id, json, predicate) {
            Ok(enchantment) => {
                entries.insert(id, Box::leak(Box::new(enchantment)));
                changed = true;
            }
            Err(error) => errors.push(format!("{name}: {error}")),
        }
    }
    if !changed {
        LOADED.store(ptr::null_mut(), Ordering::Release);
        return errors;
    }
    let mut all: Vec<&'static Enchantment> = entries.values().copied().collect();
    all.sort_by_key(|enchantment| enchantment.id);
    let by_name = all
        .iter()
        .map(|enchantment| (enchantment.name.to_string(), *enchantment))
        .collect();
    let loaded = Loaded {
        all: Box::leak(all.into_boxed_slice()),
        by_id: entries,
        by_name,
    };
    LOADED.store(Box::leak(Box::new(loaded)), Ordering::Release);
    errors
}

fn leak_str(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn leak_slice<T>(items: Vec<T>) -> &'static [T] {
    Box::leak(items.into_boxed_slice())
}

/// A tag (`#name`), one entry or a list of entries of `registry` (vanilla `HolderSet`).
fn holder_set(
    registry: RegistryKey,
    value: &Value,
    id_of: impl Fn(&str) -> Option<u16>,
) -> Result<&'static Tag, String> {
    let names: Vec<&str> = match value {
        Value::String(name) => {
            if let Some(tag) = name.strip_prefix('#') {
                return get_tag(registry, &full_name(tag))
                    .ok_or_else(|| format!("unknown tag #{tag}"));
            }
            vec![name.as_str()]
        }
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        _ => return Err("expected a tag, an id or a list of ids".to_string()),
    };
    let mut values = Vec::with_capacity(names.len());
    let mut ids = Vec::with_capacity(names.len());
    for name in names {
        ids.push(id_of(name).ok_or_else(|| format!("unknown entry {name}"))?);
        values.push(leak_str(bare(name)));
    }
    Ok(Box::leak(Box::new(Tag::new(
        leak_slice(values),
        leak_slice(ids),
    ))))
}

fn item_set(value: &Value) -> Result<&'static Tag, String> {
    holder_set(RegistryKey::Item, value, |name| {
        crate::item::Item::from_registry_key(name).map(|item| item.id)
    })
}

fn parse(
    name: &str,
    id: u8,
    json: &Value,
    predicate: &impl Fn(&str) -> Option<Value>,
) -> Result<Enchantment, String> {
    let int = |key: &str| -> Result<i64, String> {
        json.get(key)
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("missing {key}"))
    };
    let cost = |key: &str| -> Result<Cost, String> {
        let cost = json.get(key).ok_or_else(|| format!("missing {key}"))?;
        Ok(Cost {
            base: cost.get("base").and_then(Value::as_i64).unwrap_or(0) as i32,
            per_level_above_first: cost
                .get("per_level_above_first")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32,
        })
    };
    let supported_items = item_set(
        json.get("supported_items")
            .ok_or("missing supported_items")?,
    )?;
    let primary_items = json.get("primary_items").map(item_set).transpose()?;
    let exclusive_set = json
        .get("exclusive_set")
        .map(|set| {
            holder_set(RegistryKey::Enchantment, set, |name| {
                crate::dynamic_registry::raw_id("enchantment", name)
                    .and_then(|id| u16::try_from(id).ok())
            })
        })
        .transpose()?;
    let slots = json
        .get("slots")
        .and_then(Value::as_array)
        .ok_or("missing slots")?
        .iter()
        .map(|slot| slot_group(slot.as_str().unwrap_or("")))
        .collect::<Result<Vec<_>, _>>()?;
    let max_level = int("max_level")?;
    if !(1..=255).contains(&max_level) {
        return Err(format!("max_level {max_level} is not in 1..=255"));
    }
    let effects = json
        .get("effects")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut parser = Parser { predicate };
    Ok(Enchantment {
        id,
        name: leak_str(name),
        registry_key: leak_str(bare(name)),
        description: leak_str(&description(json.get("description"))),
        anvil_cost: u32::try_from(int("anvil_cost")?).map_err(|_| "negative anvil_cost")?,
        supported_items,
        primary_items,
        exclusive_set,
        max_level: max_level as i32,
        slots: leak_slice(slots),
        weight: int("weight")? as i32,
        min_cost: cost("min_cost")?,
        max_cost: cost("max_cost")?,
        effects: parser.effects(&effects)?,
    })
}

/// The translation key of the description, or its text: the client shows a key it does not
/// know as it is.
fn description(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Object(component)) => component
            .get("translate")
            .or_else(|| component.get("text"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        Some(Value::Array(parts)) => parts.iter().map(|part| description(Some(part))).collect(),
        _ => String::new(),
    }
}

/// Vanilla `EquipmentSlotGroup` names.
fn slot_group(name: &str) -> Result<AttributeModifierSlot, String> {
    Ok(match name {
        "any" => AttributeModifierSlot::Any,
        "mainhand" => AttributeModifierSlot::MainHand,
        "offhand" => AttributeModifierSlot::OffHand,
        "hand" => AttributeModifierSlot::Hand,
        "feet" => AttributeModifierSlot::Feet,
        "legs" => AttributeModifierSlot::Legs,
        "chest" => AttributeModifierSlot::Chest,
        "head" => AttributeModifierSlot::Head,
        "armor" => AttributeModifierSlot::Armor,
        "body" => AttributeModifierSlot::Body,
        "saddle" => AttributeModifierSlot::Saddle,
        other => return Err(format!("unknown slot {other}")),
    })
}

fn level_based(value: &Value) -> LevelBasedValue {
    if let Some(number) = value.as_f64() {
        return LevelBasedValue::Constant(number as f32);
    }
    let float = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let inner = |key: &str| -> &'static LevelBasedValue {
        Box::leak(Box::new(level_based(
            value.get(key).unwrap_or(&Value::Null),
        )))
    };
    match value.get("type").and_then(Value::as_str).map(bare) {
        Some("linear") => LevelBasedValue::Linear {
            base: float("base"),
            per_level_above_first: float("per_level_above_first"),
        },
        Some("clamped") => LevelBasedValue::Clamped {
            value: inner("value"),
            min: float("min"),
            max: float("max"),
        },
        Some("fraction") => LevelBasedValue::Fraction {
            numerator: inner("numerator"),
            denominator: inner("denominator"),
        },
        Some("constant") => LevelBasedValue::Constant(float("value")),
        Some("exponent") => LevelBasedValue::Exponent {
            base: inner("base"),
            power: inner("power"),
        },
        Some("levels_squared") => LevelBasedValue::LevelsSquared {
            added: float("added"),
        },
        Some("lookup") => LevelBasedValue::Lookup {
            values: leak_slice(
                value
                    .get("values")
                    .and_then(Value::as_array)
                    .map(|values| {
                        values
                            .iter()
                            .filter_map(Value::as_f64)
                            .map(|v| v as f32)
                            .collect()
                    })
                    .unwrap_or_default(),
            ),
            fallback: inner("fallback"),
        },
        _ => LevelBasedValue::Constant(0.0),
    }
}

fn level_based_at(object: &Value, key: &str) -> LevelBasedValue {
    level_based(object.get(key).unwrap_or(&Value::Null))
}

fn float_provider(value: &Value) -> FloatProvider {
    if let Some(number) = value.as_f64() {
        return FloatProvider::Constant(number as f32);
    }
    let float = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    match value.get("type").and_then(Value::as_str).map(bare) {
        Some("constant") => FloatProvider::Constant(float("value")),
        Some("uniform") => FloatProvider::Object(NormalFloatProvider::Uniform(
            UniformFloatProvider::new(float("min_inclusive"), float("max_exclusive")),
        )),
        Some("trapezoid") => FloatProvider::Object(NormalFloatProvider::Trapezoid(
            TrapezoidFloatProvider::new(float("min"), float("max"), float("plateau")),
        )),
        _ => FloatProvider::Constant(0.0),
    }
}

fn position_source(value: Option<&Value>) -> PositionSource {
    let float = |key: &str, default: f64| {
        value
            .and_then(|v| v.get(key))
            .and_then(Value::as_f64)
            .unwrap_or(default) as f32
    };
    let source_type = match value.and_then(|v| v.get("type")).and_then(Value::as_str) {
        Some("in_bounding_box") => PositionSourceType::InBoundingBox,
        _ => PositionSourceType::EntityPosition,
    };
    PositionSource::new(source_type, float("offset", 0.0), float("scale", 1.0))
}

fn velocity_source(value: Option<&Value>) -> VelocitySource {
    VelocitySource::new(
        value
            .and_then(|v| v.get("movement_scale"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32,
        value
            .and_then(|v| v.get("base"))
            .map_or(FloatProvider::Constant(0.0), float_provider),
    )
}

fn int_offset(object: &Value) -> (i32, i32, i32) {
    let at = |index: usize| {
        object
            .get("offset")
            .and_then(|offset| offset.get(index))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32
    };
    (at(0), at(1), at(2))
}

fn vec3(value: Option<&Value>) -> Vector3<f64> {
    let at = |index: usize| {
        value
            .and_then(|v| v.get(index))
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    };
    Vector3::new(at(0), at(1), at(2))
}

fn names(value: Option<&Value>) -> Vec<&str> {
    match value {
        Some(Value::String(name)) => vec![name.as_str()],
        Some(Value::Array(names)) => names.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// Like `names`, with a tag (`#name`) replaced by its entries.
fn expand_tag(registry: RegistryKey, value: Option<&Value>) -> Result<Vec<&str>, String> {
    match value
        .and_then(Value::as_str)
        .and_then(|s| s.strip_prefix('#'))
    {
        Some(tag) => get_tag(registry, &full_name(tag))
            .map(|tag| tag.values().to_vec())
            .ok_or_else(|| format!("unknown tag #{tag}")),
        None => Ok(names(value)),
    }
}

fn game_event(object: &Value) -> Result<Option<crate::game_event::GameEvent>, String> {
    object
        .get("trigger_game_event")
        .and_then(Value::as_str)
        .map(|name| {
            crate::game_event::GameEvent::from_name(bare(name))
                .ok_or_else(|| format!("unknown game event {name}"))
        })
        .transpose()
}

fn particle(value: &Value) -> Result<crate::particle::Particle, String> {
    let name = value
        .as_str()
        .or_else(|| value.get("type").and_then(Value::as_str))
        .unwrap_or("");
    crate::particle::Particle::from_name(bare(name))
        .ok_or_else(|| format!("unknown particle {name}"))
}

fn damage_type(object: &Value) -> Result<Option<&'static crate::damage::DamageType>, String> {
    object
        .get("damage_type")
        .and_then(Value::as_str)
        .map(|name| {
            crate::damage::DamageType::from_name(bare(name))
                .map(|damage_type| &*Box::leak(Box::new(damage_type)))
                .ok_or_else(|| format!("unknown damage type {name}"))
        })
        .transpose()
}

fn block_state(value: &Value) -> Result<&'static crate::block_state::BlockState, String> {
    let state = value.get("state").unwrap_or(value);
    let name = state
        .get("id")
        .or_else(|| state.get("Name"))
        .and_then(Value::as_str)
        .ok_or("block state without an id")?;
    let block = crate::Block::from_name(name).ok_or_else(|| format!("unknown block {name}"))?;
    let properties: Vec<crate::Property> = state
        .get("properties")
        .or_else(|| state.get("Properties"))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| block.parse_property(key, value.as_str()?).ok())
        .collect();
    Ok(crate::block_state::BlockState::from_id(
        block.apply_properties(block.default_state.id, &properties),
    ))
}

fn disk_predicate(value: &Value) -> Result<ReplaceDiskPredicate, String> {
    let (x, y, z) = int_offset(value);
    let offset = Vector3::new(x, y, z);
    Ok(match value.get("type").and_then(Value::as_str).map(bare) {
        Some("matching_block_tag") => {
            let tag = value.get("tag").and_then(Value::as_str).unwrap_or("");
            ReplaceDiskPredicate::MatchingBlockTag {
                offset,
                tag: get_tag(RegistryKey::Block, &full_name(tag.trim_start_matches('#')))
                    .ok_or_else(|| format!("unknown block tag {tag}"))?,
            }
        }
        Some("matching_blocks") => ReplaceDiskPredicate::MatchingBlocks {
            offset,
            blocks: leak_slice(
                names(value.get("blocks"))
                    .into_iter()
                    .map(leak_str)
                    .collect(),
            ),
        },
        Some("matching_fluids") => ReplaceDiskPredicate::MatchingFluids {
            offset,
            fluids: leak_slice(
                names(value.get("fluids"))
                    .into_iter()
                    .map(leak_str)
                    .collect(),
            ),
            source: value
                .get("state")
                .and_then(|state| state.get("source"))
                .and_then(Value::as_str)
                .map(|source| source == "true"),
        },
        Some("unobstructed") => ReplaceDiskPredicate::Unobstructed,
        Some("all_of") => ReplaceDiskPredicate::AllOf(leak_slice(
            value
                .get("predicates")
                .and_then(Value::as_array)
                .map(|predicates| predicates.iter().map(disk_predicate).collect())
                .transpose()?
                .unwrap_or_default(),
        )),
        _ => ReplaceDiskPredicate::AllOf(&[]),
    })
}

fn attribute_effect(effect: &Value) -> Result<EnchantmentAttributeEffect, String> {
    static ALL: &[Attributes] = &Attributes::ALL;
    let attribute_name = effect
        .get("attribute")
        .and_then(Value::as_str)
        .ok_or("attribute effect without an attribute")?;
    let attribute = ALL
        .iter()
        .find(|attribute| attribute.name == full_name(attribute_name))
        .ok_or_else(|| format!("unknown attribute {attribute_name}"))?;
    Ok(EnchantmentAttributeEffect {
        id: leak_str(
            effect
                .get("id")
                .and_then(Value::as_str)
                .ok_or("attribute effect without an id")?,
        ),
        attribute,
        amount: level_based_at(effect, "amount"),
        operation: match effect.get("operation").and_then(Value::as_str) {
            Some("add_value") => Operation::AddValue,
            Some("add_multiplied_base") => Operation::AddMultipliedBase,
            Some("add_multiplied_total") => Operation::AddMultipliedTotal,
            other => return Err(format!("unknown attribute operation {other:?}")),
        },
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "one arm per vanilla entity effect type"
)]
fn entity_effect(value: &Value) -> Result<EnchantmentEntityEffect, String> {
    let Some(kind) = value.get("type").and_then(Value::as_str) else {
        return Ok(EnchantmentEntityEffect::Other);
    };
    Ok(match bare(kind) {
        "attribute" => EnchantmentEntityEffect::Attribute(attribute_effect(value)?),
        "ignite" => EnchantmentEntityEffect::Ignite {
            duration: level_based_at(value, "duration"),
        },
        "damage_entity" => EnchantmentEntityEffect::DamageEntity {
            min_damage: level_based(
                value
                    .get("min_damage")
                    .or_else(|| value.get("damage"))
                    .unwrap_or(&Value::Null),
            ),
            max_damage: level_based(
                value
                    .get("max_damage")
                    .or_else(|| value.get("damage"))
                    .unwrap_or(&Value::Null),
            ),
            damage_type: damage_type(value)?,
        },
        "change_item_damage" => EnchantmentEntityEffect::ChangeItemDamage {
            amount: level_based_at(value, "amount"),
        },
        "play_sound" => EnchantmentEntityEffect::PlaySound {
            sounds: leak_slice(match value.get("sound") {
                Some(Value::Array(list)) => list
                    .iter()
                    .filter_map(Value::as_str)
                    .map(leak_str)
                    .collect(),
                Some(Value::String(sound)) => vec![leak_str(sound)],
                _ => Vec::new(),
            }),
            volume: float_provider(value.get("volume").unwrap_or(&Value::Null)),
            pitch: float_provider(value.get("pitch").unwrap_or(&Value::Null)),
        },
        "replace_block" => {
            let (offset_x, offset_y, offset_z) = int_offset(value);
            EnchantmentEntityEffect::ReplaceBlock {
                predicate: value.get("predicate").map(disk_predicate).transpose()?,
                block_state: block_state(
                    value
                        .get("block_state")
                        .ok_or("replace_block without a block_state")?,
                )?,
                offset_x,
                offset_y,
                offset_z,
                trigger_game_event: game_event(value)?,
            }
        }
        "set_block_properties" => {
            let (offset_x, offset_y, offset_z) = int_offset(value);
            let properties = value
                .get("properties")
                .and_then(Value::as_object)
                .map(|properties| {
                    properties
                        .iter()
                        .map(|(key, value)| (leak_str(key), leak_str(value.as_str().unwrap_or(""))))
                        .collect()
                })
                .unwrap_or_default();
            EnchantmentEntityEffect::SetBlockProperties {
                properties: leak_slice(properties),
                offset_x,
                offset_y,
                offset_z,
                trigger_game_event: game_event(value)?,
            }
        }
        "replace_disk" => {
            let (offset_x, offset_y, offset_z) = int_offset(value);
            EnchantmentEntityEffect::ReplaceDisk {
                radius: level_based_at(value, "radius"),
                height: level_based_at(value, "height"),
                offset_x,
                offset_y,
                offset_z,
                predicate: value
                    .get("predicate")
                    .filter(|predicate| !predicate.is_null())
                    .map(disk_predicate)
                    .transpose()?,
                block_state: match value.get("block_state") {
                    Some(state) => block_state(state)?,
                    None => crate::Block::FROSTED_ICE.default_state,
                },
                trigger_game_event: game_event(value)?,
            }
        }
        "summon_entity" => EnchantmentEntityEffect::SummonEntity {
            entity_types: leak_slice(
                expand_tag(RegistryKey::EntityType, value.get("entity"))?
                    .into_iter()
                    .map(|name| {
                        crate::entity::EntityType::from_name(name)
                            .ok_or_else(|| format!("unknown entity type {name}"))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            join_team: value
                .get("join_team")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
        "spawn_particles" => EnchantmentEntityEffect::SpawnParticles {
            particle: particle(value.get("particle").unwrap_or(&Value::Null))?,
            horizontal_position: position_source(value.get("horizontal_position")),
            vertical_position: position_source(value.get("vertical_position")),
            horizontal_velocity: velocity_source(value.get("horizontal_velocity")),
            vertical_velocity: velocity_source(value.get("vertical_velocity")),
            speed: float_provider(value.get("speed").unwrap_or(&Value::Null)),
        },
        "run_function" => EnchantmentEntityEffect::RunFunction {
            function: leak_str(value.get("function").and_then(Value::as_str).unwrap_or("")),
        },
        "apply_exhaustion" => EnchantmentEntityEffect::ApplyExhaustion {
            amount: level_based_at(value, "amount"),
        },
        "apply_impulse" => EnchantmentEntityEffect::ApplyImpulse {
            direction: vec3(value.get("direction")),
            coordinate_scale: vec3(value.get("coordinate_scale")),
            magnitude: level_based_at(value, "magnitude"),
        },
        "apply_mob_effect" => EnchantmentEntityEffect::ApplyMobEffect {
            to_apply: leak_slice(
                names(value.get("to_apply"))
                    .into_iter()
                    .map(|name| {
                        crate::effect::StatusEffect::from_name(bare(name))
                            .ok_or_else(|| format!("unknown mob effect {name}"))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            min_duration: level_based_at(value, "min_duration"),
            max_duration: level_based_at(value, "max_duration"),
            min_amplifier: level_based_at(value, "min_amplifier"),
            max_amplifier: level_based_at(value, "max_amplifier"),
        },
        "explode" => {
            let offset = vec3(value.get("offset"));
            let optional_particle = |key: &str| value.get(key).map(particle).transpose();
            EnchantmentEntityEffect::Explode {
                attribute_to_user: value
                    .get("attribute_to_user")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                damage_type: damage_type(value)?,
                knockback_multiplier: value.get("knockback_multiplier").map(level_based),
                immune_blocks: value
                    .get("immune_blocks")
                    .and_then(Value::as_str)
                    .map(leak_str),
                offset_x: offset.x,
                offset_y: offset.y,
                offset_z: offset.z,
                radius: level_based_at(value, "radius"),
                create_fire: value
                    .get("create_fire")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                block_interaction: leak_str(
                    value
                        .get("block_interaction")
                        .and_then(Value::as_str)
                        .unwrap_or("none"),
                ),
                small_particle: optional_particle("small_particle")?,
                large_particle: optional_particle("large_particle")?,
                sound: value
                    .get("sound")
                    .and_then(Value::as_str)
                    .map(|name| {
                        crate::sound::Sound::from_name(bare(name))
                            .ok_or_else(|| format!("unknown sound {name}"))
                    })
                    .transpose()?,
            }
        }
        "all_of" => EnchantmentEntityEffect::AllOf(leak_slice(
            value
                .get("effects")
                .and_then(Value::as_array)
                .map(|effects| effects.iter().map(entity_effect).collect())
                .transpose()?
                .unwrap_or_default(),
        )),
        _ => EnchantmentEntityEffect::Other,
    })
}

fn value_effect(value: &Value) -> EnchantmentValueEffect {
    match value.get("type").and_then(Value::as_str).map(bare) {
        Some("add") => EnchantmentValueEffect::Add(level_based_at(value, "value")),
        Some("multiply") => EnchantmentValueEffect::Multiply(level_based(
            value
                .get("factor")
                .or_else(|| value.get("value"))
                .unwrap_or(&Value::Null),
        )),
        Some("set") => EnchantmentValueEffect::Set(level_based_at(value, "value")),
        Some("remove_binomial") => {
            EnchantmentValueEffect::RemoveBinomial(level_based_at(value, "chance"))
        }
        Some("exponential") => EnchantmentValueEffect::Exponential {
            base: level_based_at(value, "base"),
            exponent: level_based_at(value, "exponent"),
        },
        Some("all_of") => EnchantmentValueEffect::AllOf(leak_slice(
            value
                .get("effects")
                .and_then(Value::as_array)
                .map(|effects| effects.iter().map(value_effect).collect())
                .unwrap_or_default(),
        )),
        _ => EnchantmentValueEffect::Other,
    }
}

fn charging_sounds(value: &Value) -> ChargingSounds {
    let sound = |key: &str| value.get(key).and_then(Value::as_str).map(leak_str);
    ChargingSounds {
        start: sound("start"),
        mid: sound("mid"),
        end: sound("end"),
    }
}

fn target(value: Option<&Value>) -> Option<EnchantmentTarget> {
    match value.and_then(Value::as_str) {
        Some("attacker") => Some(EnchantmentTarget::Attacker),
        Some("damaging_entity") => Some(EnchantmentTarget::DamagingEntity),
        Some("victim") => Some(EnchantmentTarget::Victim),
        _ => None,
    }
}

struct Parser<'a, P> {
    predicate: &'a P,
}

impl<P: Fn(&str) -> Option<Value>> Parser<'_, P> {
    fn requirements(&mut self, item: &Value) -> Result<Option<EnchantmentCondition>, String> {
        item.get("requirements")
            .map(|requirements| {
                pumpkin_util::loot_table::parser::parse_condition_with_predicates(
                    requirements,
                    self.predicate,
                )
                .map(|condition| EnchantmentCondition::Loaded(Box::leak(Box::new(condition))))
                .ok_or_else(|| "unsupported requirements".to_string())
            })
            .transpose()
    }

    fn conditional<T>(
        &mut self,
        list: Option<&Value>,
        effect: impl Fn(&Value) -> Result<T, String>,
    ) -> Result<&'static [ConditionalEffect<T>], String> {
        let mut effects = Vec::new();
        for item in list.and_then(Value::as_array).into_iter().flatten() {
            effects.push(ConditionalEffect {
                effect: effect(item.get("effect").unwrap_or(item))?,
                requirements: self.requirements(item)?,
            });
        }
        Ok(leak_slice(effects))
    }

    fn targeted<T>(
        &mut self,
        list: Option<&Value>,
        effect: impl Fn(&Value) -> Result<T, String>,
    ) -> Result<&'static [TargetedConditionalEffect<T>], String> {
        let mut effects = Vec::new();
        for item in list.and_then(Value::as_array).into_iter().flatten() {
            effects.push(TargetedConditionalEffect {
                enchanted: target(item.get("enchanted")),
                affected: target(item.get("affected")),
                effect: effect(item.get("effect").unwrap_or(item))?,
                requirements: self.requirements(item)?,
            });
        }
        Ok(leak_slice(effects))
    }

    fn effects(
        &mut self,
        map: &serde_json::Map<String, Value>,
    ) -> Result<EnchantmentEffects, String> {
        let get = |key: &str| {
            map.get(&format!("minecraft:{key}"))
                .or_else(|| map.get(key))
        };
        let values = |parser: &mut Self, key: &str| {
            parser.conditional(get(key), |value| Ok(value_effect(value)))
        };
        let single =
            |key: &str| get(key).map(|value| value_effect(value.get("effect").unwrap_or(value)));
        Ok(EnchantmentEffects {
            projectile_spawned: self.conditional(get("projectile_spawned"), entity_effect)?,
            post_attack: self.targeted(get("post_attack"), entity_effect)?,
            post_piercing_attack: self.conditional(get("post_piercing_attack"), entity_effect)?,
            projectile_count: values(self, "projectile_count")?,
            projectile_spread: values(self, "projectile_spread")?,
            projectile_piercing: values(self, "projectile_piercing")?,
            ammo_use: values(self, "ammo_use")?,
            damage: values(self, "damage")?,
            knockback: values(self, "knockback")?,
            armor_effectiveness: values(self, "armor_effectiveness")?,
            damage_protection: values(self, "damage_protection")?,
            hit_block: self.conditional(get("hit_block"), entity_effect)?,
            item_damage: values(self, "item_damage")?,
            equipment_drops: self
                .targeted(get("equipment_drops"), |value| Ok(value_effect(value)))?,
            fishing_time_reduction: values(self, "fishing_time_reduction")?,
            fishing_luck_bonus: values(self, "fishing_luck_bonus")?,
            block_experience: values(self, "block_experience")?,
            mob_experience: values(self, "mob_experience")?,
            repair_with_xp: values(self, "repair_with_xp")?,
            smash_damage_per_fallen_block: values(self, "smash_damage_per_fallen_block")?,
            trident_return_acceleration: values(self, "trident_return_acceleration")?,
            trident_spin_attack_strength: single("trident_spin_attack_strength"),
            crossbow_charge_time: single("crossbow_charge_time"),
            location_changed: self.conditional(get("location_changed"), entity_effect)?,
            tick: self.conditional(get("tick"), entity_effect)?,
            damage_immunity: self.conditional(get("damage_immunity"), |_| Ok(()))?,
            trident_sound: leak_slice(
                names(get("trident_sound"))
                    .into_iter()
                    .map(leak_str)
                    .collect(),
            ),
            crossbow_charging_sounds: leak_slice(
                get("crossbow_charging_sounds")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(charging_sounds)
                    .collect(),
            ),
            prevent_armor_change: get("prevent_armor_change").is_some(),
            prevent_equipment_drop: get("prevent_equipment_drop").is_some(),
            attributes: leak_slice(
                get("attributes")
                    .and_then(Value::as_array)
                    .map(|effects| effects.iter().map(attribute_effect).collect())
                    .transpose()?
                    .unwrap_or_default(),
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sharpness_like() -> Value {
        serde_json::json!({
            "anvil_cost": 1,
            "description": { "translate": "enchantment.test.keen" },
            "exclusive_set": "#minecraft:exclusive_set/damage",
            "max_cost": { "base": 21, "per_level_above_first": 11 },
            "max_level": 3,
            "min_cost": { "base": 1, "per_level_above_first": 11 },
            "slots": ["mainhand"],
            "supported_items": "#minecraft:enchantable/sharp_weapon",
            "weight": 10,
            "effects": {
                "minecraft:damage": [{
                    "effect": { "type": "minecraft:add", "value": { "type": "minecraft:linear", "base": 2.0, "per_level_above_first": 1.0 } },
                    "requirements": { "condition": "minecraft:entity_properties", "entity": "this", "predicate": { "type": "#minecraft:sensitive_to_smite" } }
                }],
                "minecraft:post_attack": [{
                    "affected": "victim", "enchanted": "attacker",
                    "effect": { "type": "minecraft:ignite", "duration": 4.0 }
                }]
            }
        })
    }

    #[test]
    fn parses_a_datapack_enchantment() {
        let enchantment = parse("test:keen", 200, &sharpness_like(), &|_| None).unwrap();
        assert_eq!(enchantment.max_level, 3);
        assert_eq!(enchantment.description, "enchantment.test.keen");
        assert!(enchantment.can_enchant(&crate::item::Item::DIAMOND_SWORD));
        assert!(!enchantment.can_enchant(&crate::item::Item::BOOK));
        assert!(
            enchantment
                .exclusive_set
                .unwrap()
                .contains(u16::from(Enchantment::SMITE.id))
        );
        let damage = &enchantment.effects.damage[0];
        assert!(matches!(
            damage.requirements,
            Some(EnchantmentCondition::Loaded(_))
        ));
        assert_eq!(damage.effect.process(3, 0.0), 4.0);
        assert!(matches!(
            enchantment.effects.post_attack[0].effect,
            EnchantmentEntityEffect::Ignite { .. }
        ));
    }

    #[test]
    fn rejects_unknown_references() {
        let mut json = sharpness_like();
        json["supported_items"] = Value::String("#test:missing".to_string());
        assert!(parse("test:keen", 200, &json, &|_| None).is_err());
    }
}
