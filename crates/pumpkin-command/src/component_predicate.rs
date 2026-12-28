//! Vanilla's item predicate (`ItemPredicate`) and the component predicates
//! (`DataComponentPredicate.Type`) it is made of.
//!
//! Commands read them from SNBT (`/clear @s stick[custom_data~{foo:1}]`) and loot tables from
//! JSON, so decoding works on any [`PredicateData`].

use std::borrow::Cow;

use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::basic::{CustomDataImpl, DamageImpl, MaxDamageImpl};
use pumpkin_data::data_component_impl::combat::{
    Modifier, Operation, StoredEnchantmentsImpl, TrimImpl, slot_from_name,
};
use pumpkin_data::data_component_impl::{
    AttributeModifiersImpl, BundleContentsImpl, ContainerImpl, DataComponentImpl, EnchantmentsImpl,
    FireworkExplosionImpl, FireworkExplosionShape, FireworksImpl, JukeboxPlayableImpl,
    PotionContentsImpl, VillagerVariantImpl, WritableBookContentImpl, WrittenBookContentImpl,
    read_data,
};
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::potion::Potion;
use pumpkin_data::tag::{RegistryKey, Tag, Taggable, get_tag};
use pumpkin_data::{AttributeModifierSlot, Enchantment};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::bounds::{Bounds, DoubleBounds, IntBounds};
use pumpkin_util::text::TextComponent;
use serde_json::Value;

use crate::snbt::SnbtParser;
use crate::string_reader::StringReader;

/// Data a predicate can be decoded from.
pub trait PredicateData: Sized {
    fn as_integer(&self) -> Option<i32>;
    fn as_double(&self) -> Option<f64>;
    fn as_boolean(&self) -> Option<bool>;
    fn as_text(&self) -> Option<&str>;
    fn as_elements(&self) -> Option<&[Self]>;
    fn is_map(&self) -> bool;
    /// The entries of a map; none when this is something else.
    fn entries(&self) -> impl Iterator<Item = (&str, &Self)>;
    fn field(&self, name: &str) -> Option<&Self>;
    fn to_nbt(&self) -> Option<NbtTag>;
}

impl PredicateData for NbtTag {
    fn as_integer(&self) -> Option<i32> {
        self.extract_int()
    }
    fn as_double(&self) -> Option<f64> {
        self.extract_double()
    }
    fn as_boolean(&self) -> Option<bool> {
        self.extract_bool()
    }
    fn as_text(&self) -> Option<&str> {
        self.extract_string()
    }
    fn as_elements(&self) -> Option<&[Self]> {
        self.extract_list()
    }
    fn is_map(&self) -> bool {
        matches!(self, Self::Compound(_))
    }
    fn entries(&self) -> impl Iterator<Item = (&str, &Self)> {
        self.extract_compound()
            .into_iter()
            .flat_map(|compound| compound.child_tags.iter().map(|(key, tag)| (&**key, tag)))
    }
    fn field(&self, name: &str) -> Option<&Self> {
        self.extract_compound()?.get(name)
    }
    fn to_nbt(&self) -> Option<NbtTag> {
        Some(self.clone())
    }
}

impl PredicateData for Value {
    fn as_integer(&self) -> Option<i32> {
        self.as_i64().and_then(|value| i32::try_from(value).ok())
    }
    fn as_double(&self) -> Option<f64> {
        self.as_f64()
    }
    fn as_boolean(&self) -> Option<bool> {
        self.as_bool()
    }
    fn as_text(&self) -> Option<&str> {
        self.as_str()
    }
    fn as_elements(&self) -> Option<&[Self]> {
        self.as_array().map(Vec::as_slice)
    }
    fn is_map(&self) -> bool {
        self.is_object()
    }
    fn entries(&self) -> impl Iterator<Item = (&str, &Self)> {
        self.as_object()
            .into_iter()
            .flat_map(|map| map.iter().map(|(key, value)| (key.as_str(), value)))
    }
    fn field(&self, name: &str) -> Option<&Self> {
        self.get(name)
    }
    fn to_nbt(&self) -> Option<NbtTag> {
        json_to_nbt(self)
    }
}

#[must_use]
pub fn json_to_nbt(value: &Value) -> Option<NbtTag> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(value) => NbtTag::Byte(i8::from(*value)),
        Value::String(value) => NbtTag::String(value.clone().into()),
        Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                i32::try_from(value).map_or_else(|_| NbtTag::Long(value), NbtTag::Int)
            } else if value.is_f64() {
                NbtTag::Double(value.as_f64()?)
            } else {
                return None;
            }
        }
        Value::Array(values) => {
            NbtTag::List(values.iter().map(json_to_nbt).collect::<Option<_>>()?)
        }
        Value::Object(values) => {
            let mut compound = NbtCompound::new();
            for (key, value) in values {
                compound.put(key, json_to_nbt(value)?);
            }
            NbtTag::Compound(compound)
        }
    })
}

/// Why data is not a valid predicate, as shown to the player.
pub type DecodeError = Cow<'static, str>;
type Decoded<T> = Result<T, DecodeError>;

fn strip(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

fn list<D: PredicateData, T>(data: &D, decode: impl Fn(&D) -> Decoded<T>) -> Decoded<Vec<T>> {
    data.as_elements()
        .ok_or("Not a list")?
        .iter()
        .map(decode)
        .collect()
}

fn map<D: PredicateData>(data: &D) -> Decoded<&D> {
    data.is_map().then_some(data).ok_or("Not a map".into())
}

fn optional<D: PredicateData, T>(
    data: &D,
    name: &str,
    decode: impl Fn(&D) -> Decoded<T>,
) -> Decoded<Option<T>> {
    data.field(name).map(decode).transpose()
}

fn boolean<D: PredicateData>(data: &D) -> Decoded<bool> {
    data.as_boolean().ok_or("Not a boolean".into())
}

fn text<D: PredicateData>(data: &D) -> Decoded<String> {
    Ok(data.as_text().ok_or("Not a string")?.to_string())
}

/// A number, or `min` and `max` (either may be missing).
fn bounds<D: PredicateData, T: Copy + PartialOrd>(
    data: &D,
    number: impl Fn(&D) -> Option<T>,
) -> Decoded<Bounds<T>> {
    if let Some(value) = number(data) {
        return Ok(Bounds::<T>::new(Some(value), Some(value)));
    }
    let end = |name| {
        optional(map(data)?, name, |end| {
            number(end).ok_or("Not a number".into())
        })
    };
    let bounds = Bounds::<T>::new(end("min")?, end("max")?);
    if bounds.are_swapped() {
        return Err("Swapped bounds in range".into());
    }
    Ok(bounds)
}

pub fn int_bounds<D: PredicateData>(data: &D) -> Decoded<IntBounds> {
    bounds(data, D::as_integer).map(IntBounds::from_bounds)
}

fn double_bounds<D: PredicateData>(data: &D) -> Decoded<DoubleBounds> {
    bounds(data, D::as_double).map(DoubleBounds::from_bounds)
}

fn in_bounds(bounds: Option<&IntBounds>, value: i32) -> bool {
    bounds.is_none_or(|bounds| bounds.matches(value))
}

/// The component a vanilla id names, with or without its namespace.
#[must_use]
pub fn component_by_name(name: &str) -> Option<DataComponent> {
    DataComponent::try_from_name(name)
}

/// The tag `name` (without `#`) of a registry.
#[must_use]
pub fn find_tag(registry: RegistryKey, name: &str) -> Option<&'static Tag> {
    if name.contains(':') {
        get_tag(registry, name)
    } else {
        get_tag(registry, &format!("minecraft:{name}"))
    }
}

/// Ids and tags of one registry (vanilla `HolderSet`): a `#tag`, an id, or a list.
#[derive(Clone, Debug, Default)]
struct HolderSet {
    ids: Vec<Box<str>>,
    tags: Vec<&'static Tag>,
}

impl HolderSet {
    /// `registry` is the one whose tags may be named, for registries that have any;
    /// `known` tells whether an id (without `minecraft:`) exists.
    fn decode<D: PredicateData>(
        data: &D,
        registry: Option<RegistryKey>,
        known: impl Fn(&str) -> bool,
    ) -> Decoded<Self> {
        let mut set = Self::default();
        let mut add = |data: &D| -> Decoded<()> {
            let name = data.as_text().ok_or("Not a string")?;
            if let Some(tag) = name.strip_prefix('#') {
                let tag = registry
                    .and_then(|registry| find_tag(registry, tag))
                    .ok_or_else(|| format!("Missing tag: '{tag}'"))?;
                set.tags.push(tag);
            } else {
                let name = strip(name);
                if !known(name) {
                    return Err(format!("Failed to get element {name}").into());
                }
                set.ids.push(name.into());
            }
            Ok(())
        };
        match data.as_elements() {
            Some(elements) => elements.iter().try_for_each(add)?,
            None => add(data)?,
        }
        Ok(set)
    }

    fn contains(&self, name: &str) -> bool {
        let name = strip(name);
        self.ids.iter().any(|id| **id == *name)
            || self
                .tags
                .iter()
                .any(|tag| tag.values().iter().any(|value| strip(value) == name))
    }

    /// Like [`Self::contains`], comparing numeric ids in tags.
    fn contains_entry<T: Taggable>(&self, entry: &T) -> bool {
        let name = strip(entry.registry_key());
        self.ids.iter().any(|id| **id == *name)
            || self
                .tags
                .iter()
                .any(|tag| tag.contains(entry.registry_id()))
    }
}

/// Vanilla `CollectionPredicate`: what a list of things must hold.
#[derive(Clone, Debug)]
struct CollectionPredicate<P> {
    contains: Vec<P>,
    counts: Vec<(P, IntBounds)>,
    size: Option<IntBounds>,
}

impl<P> CollectionPredicate<P> {
    fn decode<D: PredicateData>(
        data: &D,
        element: impl Fn(&D) -> Decoded<P> + Copy,
    ) -> Decoded<Self> {
        let data = map(data)?;
        Ok(Self {
            contains: optional(data, "contains", |data| list(data, element))?.unwrap_or_default(),
            counts: optional(data, "count", |data| {
                list(data, |entry| {
                    Ok((
                        element(entry.field("test").ok_or("No key test")?)?,
                        int_bounds(entry.field("count").ok_or("No key count")?)?,
                    ))
                })
            })?
            .unwrap_or_default(),
            size: optional(data, "size", int_bounds)?,
        })
    }

    /// Decodes the field `name` of the map `data`.
    fn field<D: PredicateData>(
        data: &D,
        name: &str,
        element: impl Fn(&D) -> Decoded<P> + Copy,
    ) -> Decoded<Option<Self>> {
        optional(map(data)?, name, |data| Self::decode(data, element))
    }

    fn test<T>(&self, values: &[T], test: impl Fn(&P, &T) -> bool) -> bool {
        self.contains
            .iter()
            .all(|predicate| values.iter().any(|value| test(predicate, value)))
            && self.counts.iter().all(|(predicate, count)| {
                count.matches(values.iter().filter(|value| test(predicate, value)).count() as i32)
            })
            && in_bounds(self.size.as_ref(), values.len() as i32)
    }
}

#[derive(Clone, Debug)]
struct EnchantmentPredicate {
    enchantments: Option<HolderSet>,
    levels: Option<IntBounds>,
}

impl EnchantmentPredicate {
    fn decode<D: PredicateData>(data: &D) -> Decoded<Self> {
        let data = map(data)?;
        Ok(Self {
            enchantments: optional(data, "enchantments", |data| {
                HolderSet::decode(data, Some(RegistryKey::Enchantment), |name| {
                    Enchantment::from_name(name).is_some()
                })
            })?,
            levels: optional(data, "levels", int_bounds)?,
        })
    }

    fn all_contained_in(predicates: &[Self], enchantments: &[(&'static Enchantment, i32)]) -> bool {
        predicates
            .iter()
            .all(|predicate| predicate.contained_in(enchantments))
    }

    fn contained_in(&self, enchantments: &[(&'static Enchantment, i32)]) -> bool {
        enchantments.iter().any(|(enchantment, level)| {
            self.enchantments
                .as_ref()
                .is_none_or(|set| set.contains_entry(*enchantment))
                && in_bounds(self.levels.as_ref(), *level)
        })
    }
}

#[derive(Clone, Debug)]
struct EffectPredicate {
    effect: &'static StatusEffect,
    amplifier: Option<IntBounds>,
    duration: Option<IntBounds>,
    ambient: Option<bool>,
    visible: Option<bool>,
}

impl EffectPredicate {
    fn decode_map<D: PredicateData>(data: &D) -> Decoded<Vec<Self>> {
        map(data)?
            .entries()
            .map(|(name, data)| {
                let data = map(data)?;
                Ok(Self {
                    effect: StatusEffect::from_name(strip(name))
                        .ok_or_else(|| format!("Failed to get element {name}"))?,
                    amplifier: optional(data, "amplifier", int_bounds)?,
                    duration: optional(data, "duration", int_bounds)?,
                    ambient: optional(data, "ambient", boolean)?,
                    visible: optional(data, "visible", boolean)?,
                })
            })
            .collect()
    }

    fn test(&self, effect: &PotionEffect) -> bool {
        strip(self.effect.minecraft_name) == strip(effect.name)
            && in_bounds(self.amplifier.as_ref(), effect.amplifier)
            && in_bounds(self.duration.as_ref(), effect.duration)
            && self.ambient.is_none_or(|ambient| ambient == effect.ambient)
            && self.visible.is_none_or(|visible| visible == effect.visible)
    }
}

/// An effect of a potion, from the potion itself or a custom one.
struct PotionEffect<'a> {
    name: &'a str,
    amplifier: i32,
    duration: i32,
    ambient: bool,
    visible: bool,
}

fn potion_effects<'a>(
    potion: Option<&'static Potion>,
    contents: &'a PotionContentsImpl,
) -> Vec<PotionEffect<'a>> {
    let base = potion.map_or(&[][..], |potion| potion.effects);
    base.iter()
        .map(|effect| PotionEffect {
            name: effect.effect_type.minecraft_name,
            amplifier: i32::from(effect.amplifier),
            duration: effect.duration,
            ambient: effect.ambient,
            visible: effect.show_particles,
        })
        .chain(contents.custom_effects.iter().map(|effect| PotionEffect {
            name: &effect.effect_id,
            amplifier: effect.amplifier,
            duration: effect.duration,
            ambient: effect.ambient,
            visible: effect.show_particles,
        }))
        .collect()
}

#[derive(Clone, Debug)]
struct ExplosionPredicate {
    shape: Option<FireworkExplosionShape>,
    twinkle: Option<bool>,
    trail: Option<bool>,
}

impl ExplosionPredicate {
    fn decode<D: PredicateData>(data: &D) -> Decoded<Self> {
        let data = map(data)?;
        Ok(Self {
            shape: optional(data, "shape", |shape| {
                let name = text(shape)?;
                FireworkExplosionShape::from_name(&name)
                    .ok_or_else(|| format!("Unknown element name: {name}").into())
            })?,
            twinkle: optional(data, "has_twinkle", boolean)?,
            trail: optional(data, "has_trail", boolean)?,
        })
    }

    fn test(&self, explosion: &FireworkExplosionImpl) -> bool {
        self.shape.is_none_or(|shape| shape == explosion.shape)
            && self
                .twinkle
                .is_none_or(|twinkle| twinkle == explosion.has_twinkle)
            && self.trail.is_none_or(|trail| trail == explosion.has_trail)
    }
}

#[derive(Clone, Debug)]
struct ModifierPredicate {
    attribute: Option<HolderSet>,
    id: Option<String>,
    amount: Option<DoubleBounds>,
    operation: Option<Operation>,
    slot: Option<AttributeModifierSlot>,
}

impl ModifierPredicate {
    fn decode<D: PredicateData>(data: &D) -> Decoded<Self> {
        let data = map(data)?;
        Ok(Self {
            attribute: optional(data, "attribute", |data| {
                HolderSet::decode(data, None, |_| true)
            })?,
            id: optional(data, "id", text)?,
            amount: optional(data, "amount", double_bounds)?,
            operation: optional(data, "operation", |data| {
                let name = text(data)?;
                Operation::from_name(&name)
                    .ok_or_else(|| format!("Unknown element name: {name}").into())
            })?,
            slot: optional(data, "slot", |data| {
                let name = text(data)?;
                slot_from_name(&name).ok_or_else(|| format!("Unknown element name: {name}").into())
            })?,
        })
    }

    fn test(&self, modifier: &Modifier) -> bool {
        self.attribute
            .as_ref()
            .is_none_or(|set| set.contains(modifier.r#type.name))
            && self
                .id
                .as_ref()
                .is_none_or(|id| strip(id) == strip(&modifier.id))
            && self
                .amount
                .as_ref()
                .is_none_or(|amount| amount.matches(modifier.amount))
            && self
                .operation
                .is_none_or(|operation| operation == modifier.operation)
            && self.slot.as_ref().is_none_or(|slot| *slot == modifier.slot)
    }
}

/// One vanilla `DataComponentPredicate`.
#[derive(Clone, Debug)]
pub struct ComponentPredicate(Kind);

#[derive(Clone, Debug)]
enum Kind {
    /// The stack has the component (vanilla `AnyValue`).
    Present(DataComponent),
    Damage {
        durability: Option<IntBounds>,
        damage: Option<IntBounds>,
    },
    Enchantments(Vec<EnchantmentPredicate>),
    StoredEnchantments(Vec<EnchantmentPredicate>),
    Potion {
        potions: Option<HolderSet>,
        effects: Option<CollectionPredicate<Vec<EffectPredicate>>>,
    },
    CustomData(NbtTag),
    Container(Option<CollectionPredicate<StackPredicate>>),
    Bundle(Option<CollectionPredicate<StackPredicate>>),
    FireworkExplosion(ExplosionPredicate),
    Fireworks {
        explosions: Option<CollectionPredicate<ExplosionPredicate>>,
        flight_duration: Option<IntBounds>,
    },
    WritableBook(Option<CollectionPredicate<String>>),
    WrittenBook {
        pages: Option<CollectionPredicate<TextComponent>>,
        author: Option<String>,
        title: Option<String>,
        generation: Option<IntBounds>,
        resolved: Option<bool>,
    },
    AttributeModifiers(Option<CollectionPredicate<ModifierPredicate>>),
    Trim {
        material: Option<HolderSet>,
        pattern: Option<HolderSet>,
    },
    JukeboxPlayable(Option<HolderSet>),
    VillagerVariant(HolderSet),
}

/// Vanilla reads the NBT to look for from a map or from a string of SNBT.
pub fn nbt_predicate<D: PredicateData>(data: &D) -> Result<NbtTag, DecodeError> {
    let tag = data.as_text().map_or_else(|| data.to_nbt(), parse_snbt);
    tag.filter(NbtTag::is_map).ok_or("Not a map".into())
}

/// Lets components read the NBT they keep as text; call it before anything is loaded.
pub fn install_snbt_reader() {
    pumpkin_nbt::snbt::set_snbt_reader(parse_snbt);
}

/// The tag a whole string of SNBT stands for.
#[must_use]
pub fn parse_snbt(text: &str) -> Option<NbtTag> {
    let mut reader = StringReader::new(text);
    let tag = SnbtParser::parse_for_commands(&mut reader).ok()?;
    reader.skip_whitespace();
    (!reader.can_read_char()).then_some(tag)
}

impl ComponentPredicate {
    /// Whether `name` is a predicate type: one of vanilla's, or any component.
    #[must_use]
    pub fn is_type(name: &str) -> bool {
        matches!(strip(name), "villager/variant") || component_by_name(name).is_some()
    }

    /// Decodes the predicate of the type `name`; a component without a predicate type of its
    /// own only asks that the stack has it.
    pub fn decode<D: PredicateData>(name: &str, data: &D) -> Result<Self, DecodeError> {
        let field = |name: &str, registry, known: fn(&str) -> bool| {
            optional(map(data)?, name, |data| {
                HolderSet::decode(data, registry, known)
            })
        };
        let any_name: fn(&str) -> bool = |_| true;
        Ok(Self(match strip(name) {
            "damage" => Kind::Damage {
                durability: optional(map(data)?, "durability", int_bounds)?,
                damage: optional(data, "damage", int_bounds)?,
            },
            "enchantments" => Kind::Enchantments(list(data, EnchantmentPredicate::decode)?),
            "stored_enchantments" => {
                Kind::StoredEnchantments(list(data, EnchantmentPredicate::decode)?)
            }
            "potion_contents" => Kind::Potion {
                potions: field("potions", Some(RegistryKey::Potion), |name| {
                    Potion::from_name(name).is_some()
                })?,
                effects: CollectionPredicate::field(data, "effects", EffectPredicate::decode_map)?,
            },
            "custom_data" => Kind::CustomData(nbt_predicate(data)?),
            "container" => Kind::Container(CollectionPredicate::field(
                data,
                "items",
                StackPredicate::decode,
            )?),
            "bundle_contents" => Kind::Bundle(CollectionPredicate::field(
                data,
                "items",
                StackPredicate::decode,
            )?),
            "firework_explosion" => Kind::FireworkExplosion(ExplosionPredicate::decode(data)?),
            "fireworks" => Kind::Fireworks {
                explosions: CollectionPredicate::field(
                    data,
                    "explosions",
                    ExplosionPredicate::decode,
                )?,
                flight_duration: optional(data, "flight_duration", int_bounds)?,
            },
            "writable_book_content" => {
                Kind::WritableBook(CollectionPredicate::field(data, "pages", text)?)
            }
            "written_book_content" => Kind::WrittenBook {
                pages: CollectionPredicate::field(data, "pages", |page| {
                    let page = page.to_nbt().ok_or("Not a text component")?;
                    Ok(TextComponent::from_nbt(&page))
                })?,
                author: optional(data, "author", text)?,
                title: optional(data, "title", text)?,
                generation: optional(data, "generation", int_bounds)?,
                resolved: optional(data, "resolved", boolean)?,
            },
            "attribute_modifiers" => Kind::AttributeModifiers(CollectionPredicate::field(
                data,
                "modifiers",
                ModifierPredicate::decode,
            )?),
            "trim" => Kind::Trim {
                material: field("material", None, any_name)?,
                pattern: field("pattern", None, any_name)?,
            },
            "jukebox_playable" => Kind::JukeboxPlayable(field("song", None, any_name)?),
            "villager/variant" => Kind::VillagerVariant(HolderSet::decode(data, None, any_name)?),
            _ => {
                let component = component_by_name(name)
                    .ok_or_else(|| format!("Unknown component predicate {name}"))?;
                map(data)?;
                Kind::Present(component)
            }
        }))
    }

    #[must_use]
    pub fn test(&self, stack: &ItemStack) -> bool {
        match &self.0 {
            Kind::Present(component) => has_component(stack, *component),
            Kind::Damage { durability, damage } => with(stack, |taken: &DamageImpl| {
                let max = stack
                    .get_data_component::<MaxDamageImpl>()
                    .map_or(0, |max| max.max_damage);
                in_bounds(durability.as_ref(), max - taken.damage)
                    && in_bounds(damage.as_ref(), taken.damage)
            }),
            Kind::Enchantments(predicates) => with(stack, |value: &EnchantmentsImpl| {
                EnchantmentPredicate::all_contained_in(predicates, &value.enchantment)
            }),
            Kind::StoredEnchantments(predicates) => {
                with(stack, |value: &StoredEnchantmentsImpl| {
                    EnchantmentPredicate::all_contained_in(predicates, &value.enchantment)
                })
            }
            Kind::Potion { potions, effects } => with(stack, |value: &PotionContentsImpl| {
                potion_matches(potions.as_ref(), effects.as_ref(), value)
            }),
            Kind::CustomData(expected) => {
                let data = stack.get_data_component::<CustomDataImpl>();
                let empty = NbtCompound::new();
                expected.extract_compound().is_some_and(|expected| {
                    data.map_or(&empty, |data| &data.data)
                        .holds_all_of(expected)
                })
            }
            Kind::Container(items) => with(stack, |value: &ContainerImpl| {
                items.as_ref().is_none_or(|items| {
                    let stacks: Vec<&ItemStack> = value
                        .items
                        .iter()
                        .map(|(_, stack)| stack)
                        .filter(|stack| !stack.is_empty())
                        .collect();
                    items.test(&stacks, |predicate, stack| predicate.test(stack))
                })
            }),
            Kind::Bundle(items) => with(stack, |value: &BundleContentsImpl| {
                items
                    .as_ref()
                    .is_none_or(|items| items.test(&value.items, StackPredicate::test))
            }),
            Kind::FireworkExplosion(predicate) => {
                with(stack, |value: &FireworkExplosionImpl| predicate.test(value))
            }
            Kind::Fireworks {
                explosions,
                flight_duration,
            } => with(stack, |value: &FireworksImpl| {
                explosions
                    .as_ref()
                    .is_none_or(|all| all.test(&value.explosions, ExplosionPredicate::test))
                    && in_bounds(flight_duration.as_ref(), value.flight_duration)
            }),
            Kind::WritableBook(pages) => with(stack, |value: &WritableBookContentImpl| {
                pages
                    .as_ref()
                    .is_none_or(|pages| pages.test(&value.pages, |page, value| *page == value.raw))
            }),
            Kind::WrittenBook {
                pages,
                author,
                title,
                generation,
                resolved,
            } => with(stack, |value: &WrittenBookContentImpl| {
                author.as_ref().is_none_or(|author| *author == value.author)
                    && title.as_ref().is_none_or(|title| *title == value.title.raw)
                    && in_bounds(generation.as_ref(), value.generation)
                    && resolved.is_none_or(|resolved| resolved == value.resolved)
                    && pages.as_ref().is_none_or(|pages| {
                        pages.test(&value.pages, |page, value| *page == value.raw)
                    })
            }),
            Kind::AttributeModifiers(modifiers) => with(stack, |value: &AttributeModifiersImpl| {
                modifiers.as_ref().is_none_or(|modifiers| {
                    modifiers.test(&value.attribute_modifiers, ModifierPredicate::test)
                })
            }),
            Kind::Trim { material, pattern } => with(stack, |value: &TrimImpl| {
                // A trim holds the id of its material and pattern, or an inline definition that no
                // set contains.
                let holds = |set: &Option<HolderSet>, actual: &NbtTag| {
                    set.as_ref().is_none_or(|set| {
                        actual
                            .extract_string()
                            .is_some_and(|actual| set.contains(actual))
                    })
                };
                holds(material, &value.material) && holds(pattern, &value.pattern)
            }),
            Kind::JukeboxPlayable(song) => with(stack, |value: &JukeboxPlayableImpl| {
                song.as_ref().is_none_or(|songs| songs.contains(value.song))
            }),
            Kind::VillagerVariant(types) => with(stack, |value: &VillagerVariantImpl| {
                types.contains(&value.value)
            }),
        }
    }
}

fn potion_matches(
    potions: Option<&HolderSet>,
    effects: Option<&CollectionPredicate<Vec<EffectPredicate>>>,
    contents: &PotionContentsImpl,
) -> bool {
    let potion = contents
        .potion_id
        .and_then(|id| u8::try_from(id).ok())
        .and_then(Potion::from_id);
    potions.is_none_or(|set| potion.is_some_and(|potion| set.contains(potion.name)))
        && effects.is_none_or(|effects| {
            effects.test(&potion_effects(potion, contents), |map, effect| {
                map.iter().any(|predicate| predicate.test(effect))
            })
        })
}

/// Tests the component `T` of a stack, which must have one.
fn with<T: DataComponentImpl + 'static>(stack: &ItemStack, test: impl Fn(&T) -> bool) -> bool {
    stack.get_data_component::<T>().is_some_and(test)
}

/// Whether `stack` has `component`; an empty stack has none.
#[must_use]
pub fn has_component(stack: &ItemStack, component: DataComponent) -> bool {
    !stack.is_empty() && stack.get_data_component_by_id(component).is_some()
}

/// A component and the value the stack must have for it.
#[derive(Clone)]
pub struct ExactComponent {
    component: DataComponent,
    value: Box<dyn DataComponentImpl>,
}

impl std::fmt::Debug for ExactComponent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ExactComponent")
            .field(&self.component.to_name())
            .field(&self.value.write_data())
            .finish()
    }
}

impl ExactComponent {
    /// `None` when `value` is not valid for the component.
    #[must_use]
    pub fn read(component: DataComponent, value: &NbtTag) -> Option<Self> {
        Some(Self {
            component,
            value: read_data(component, value)?,
        })
    }

    #[must_use]
    pub fn test(&self, stack: &ItemStack) -> bool {
        !stack.is_empty()
            && stack
                .get_data_component_by_id(self.component)
                .is_some_and(|actual| actual.equal(self.value.as_ref()))
    }
}

/// Vanilla `ItemPredicate`.
#[derive(Clone, Debug)]
pub struct StackPredicate {
    items: Option<HolderSet>,
    count: Option<IntBounds>,
    components: Vec<ExactComponent>,
    predicates: Vec<ComponentPredicate>,
}

impl StackPredicate {
    pub fn decode<D: PredicateData>(data: &D) -> Result<Self, DecodeError> {
        let data = map(data)?;
        let mut components = Vec::new();
        if let Some(values) = data.field("components") {
            for (name, value) in map(values)?.entries() {
                let component =
                    component_by_name(name).ok_or_else(|| format!("Unknown component {name}"))?;
                let exact = value
                    .to_nbt()
                    .and_then(|value| ExactComponent::read(component, &value))
                    .ok_or_else(|| format!("Invalid value for {name}"))?;
                components.push(exact);
            }
        }
        let mut predicates = Vec::new();
        if let Some(values) = data.field("predicates") {
            for (name, value) in map(values)?.entries() {
                predicates.push(ComponentPredicate::decode(name, value)?);
            }
        }
        Ok(Self {
            items: optional(data, "items", |data| {
                HolderSet::decode(data, Some(RegistryKey::Item), |name| {
                    Item::from_registry_key(name).is_some()
                })
            })?,
            count: optional(data, "count", int_bounds)?,
            components,
            predicates,
        })
    }

    #[must_use]
    pub fn test(&self, stack: &ItemStack) -> bool {
        let (item, count) = if stack.is_empty() {
            (&Item::AIR, 0)
        } else {
            (stack.item, i32::from(stack.item_count))
        };
        self.items
            .as_ref()
            .is_none_or(|items| items.contains_entry(item))
            && in_bounds(self.count.as_ref(), count)
            && self.components.iter().all(|exact| exact.test(stack))
            && (self.predicates.is_empty()
                || !stack.is_empty()
                    && self
                        .predicates
                        .iter()
                        .all(|predicate| predicate.test(stack)))
    }
}
