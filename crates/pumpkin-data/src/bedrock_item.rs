//! How Bedrock clients are shown custom (plugin) items.
//!
//! Without a definition a Bedrock client sees the vanilla item a custom item is made of. With one
//! it gets an item of its own, sent with the item registry when the player joins: the icon comes
//! from the Bedrock resource pack, the rest (stack size, durability, armour, food, cooldown) from
//! the components of the registered stack.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{PoisonError, RwLock};

use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;

use crate::data_component_impl::{
    AttributeModifiersImpl, ConsumableImpl, ConsumeAnimation, EnchantableImpl,
    EnchantmentGlintOverrideImpl, EquipmentSlot, EquippableImpl, FoodImpl, Operation,
    UseCooldownImpl,
};
use crate::item::{BedrockItem, Item};
use crate::item_stack::ItemStack;

/// The Bedrock form of a custom item.
#[derive(Debug, Clone)]
pub struct ItemDefinition {
    /// `namespace:path`, not in the `minecraft` namespace.
    pub identifier: String,
    /// Short name from the resource pack's `item_texture.json`.
    pub icon: String,
    pub display_name: String,
    /// Held like a tool.
    pub hand_equipped: bool,
    pub allow_off_hand: bool,
}

struct Entry {
    id: String,
    runtime_id: i16,
    definition: ItemDefinition,
    /// The registered stack, `None` while the custom item does not exist.
    template: Option<ItemStack>,
}

static ENTRIES: RwLock<Vec<Entry>> = RwLock::new(Vec::new());
/// Set once any definition exists, so servers without them never take the lock.
static ANY: AtomicBool = AtomicBool::new(false);

/// The first item id vanilla leaves free.
fn first_free_id() -> i16 {
    BedrockItem::ALL_BEDROCK_ITEMS
        .iter()
        .map(|item| item.id)
        .max()
        .unwrap_or(0)
        + 1
}

/// Gives the custom item `id` its own Bedrock item. Must be done before players join: clients
/// learn the items when they do.
pub fn set(id: &str, definition: ItemDefinition) -> Result<(), String> {
    crate::bedrock_block::check_identifier(&definition.identifier)?;
    let template = crate::custom_item::get(id);
    let mut entries = ENTRIES.write().unwrap_or_else(PoisonError::into_inner);
    if entries
        .iter()
        .any(|entry| entry.id != id && entry.definition.identifier == definition.identifier)
    {
        return Err(format!(
            "Bedrock item `{}` is already defined",
            definition.identifier
        ));
    }
    if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
        entry.definition = definition;
        return Ok(());
    }
    let runtime_id = i16::try_from(entries.len())
        .ok()
        .and_then(|index| first_free_id().checked_add(index))
        .ok_or("no free Bedrock item ids left")?;
    entries.push(Entry {
        id: id.to_string(),
        runtime_id,
        definition,
        template,
    });
    ANY.store(true, Ordering::Release);
    Ok(())
}

/// Follows the custom item registry.
pub(crate) fn set_template(id: &str, template: Option<&ItemStack>) {
    if !ANY.load(Ordering::Acquire) {
        return;
    }
    let mut entries = ENTRIES.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
        entry.template = template.cloned();
    }
}

/// The id of the Bedrock item `stack` is shown as, if it is a custom item with its own.
#[must_use]
pub fn runtime_id(stack: &ItemStack) -> Option<i16> {
    if !ANY.load(Ordering::Acquire) || stack.patch.is_empty() {
        return None;
    }
    ENTRIES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|entry| {
            entry
                .template
                .as_ref()
                .is_some_and(|template| crate::custom_item::is_made_from(stack, template))
        })
        .map(|entry| entry.runtime_id)
}

/// An item the registry packet sends besides the vanilla ones.
pub struct RegistryItem {
    pub identifier: String,
    pub runtime_id: i16,
    /// The component definition; `None` for the item form Bedrock wants of every custom block.
    pub components: Option<NbtCompound>,
}

/// Every defined item, then an item form for each of `blocks` (identifiers).
#[must_use]
pub fn registry_items(blocks: impl IntoIterator<Item = String>) -> Vec<RegistryItem> {
    let entries = ENTRIES.read().unwrap_or_else(PoisonError::into_inner);
    let mut items: Vec<RegistryItem> = entries
        .iter()
        .map(|entry| RegistryItem {
            identifier: entry.definition.identifier.clone(),
            runtime_id: entry.runtime_id,
            components: Some(item_nbt(entry)),
        })
        .collect();
    let mut next = first_free_id().saturating_add(items.len() as i16);
    for identifier in blocks {
        if items.iter().any(|item| item.identifier == identifier) {
            continue;
        }
        items.push(RegistryItem {
            identifier,
            runtime_id: next,
            components: None,
        });
        next = next.saturating_add(1);
    }
    items
}

fn compound(fill: impl FnOnce(&mut NbtCompound)) -> NbtCompound {
    let mut nbt = NbtCompound::new();
    fill(&mut nbt);
    nbt
}

fn item_nbt(entry: &Entry) -> NbtCompound {
    let definition = &entry.definition;
    let mut properties = NbtCompound::new();
    let mut components = NbtCompound::new();

    properties.put_compound(
        "minecraft:icon",
        compound(|nbt| {
            nbt.put_compound(
                "textures",
                compound(|nbt| nbt.put_string("default", definition.icon.clone())),
            );
        }),
    );
    properties.put_bool("allow_off_hand", definition.allow_off_hand);
    properties.put_bool("hand_equipped", definition.hand_equipped);
    properties.put_bool("can_destroy_in_creative", true);
    components.put_compound(
        "minecraft:display_name",
        compound(|nbt| nbt.put_string("value", definition.display_name.clone())),
    );
    components.put_compound(
        "minecraft:can_destroy_in_creative",
        compound(|nbt| nbt.put_bool("value", true)),
    );

    let stack_size = entry
        .template
        .as_ref()
        .map_or(64, |stack| stack.get_max_stack_size().clamp(1, 64));
    properties.put_int("max_stack_size", i32::from(stack_size));
    // Also as a component: `minecraft:wearable` would reset it to one.
    components.put_compound(
        "minecraft:max_stack_size",
        compound(|nbt| nbt.put_byte("value", stack_size as i8)),
    );
    if let Some(stack) = &entry.template {
        stack_components(
            stack,
            &definition.identifier,
            &mut properties,
            &mut components,
        );
    }
    components.put_compound("item_properties", properties);

    compound(|nbt| {
        nbt.put_compound("components", components);
        nbt.put_int("id", i32::from(entry.runtime_id));
        nbt.put_string("name", definition.identifier.clone());
    })
}

/// The armour points `stack` gives where it is worn.
fn protection(stack: &ItemStack) -> i32 {
    stack
        .get_data_component::<AttributeModifiersImpl>()
        .map_or(0, |modifiers| {
            modifiers
                .attribute_modifiers
                .iter()
                .filter(|modifier| {
                    *modifier.r#type == crate::attributes::Attributes::ARMOR
                        && matches!(modifier.operation, Operation::AddValue)
                })
                .map(|modifier| modifier.amount)
                .sum::<f64>() as i32
        })
}

fn stack_components(
    stack: &ItemStack,
    identifier: &str,
    properties: &mut NbtCompound,
    components: &mut NbtCompound,
) {
    if let Some(max_damage) = stack.get_max_damage().filter(|damage| *damage > 0) {
        components.put_compound(
            "minecraft:durability",
            compound(|nbt| {
                nbt.put_compound(
                    "damage_chance",
                    compound(|nbt| {
                        nbt.put_int("max", 1);
                        nbt.put_int("min", 1);
                    }),
                );
                nbt.put_int("max_durability", max_damage);
            }),
        );
    }
    if let Some(equippable) = stack.get_data_component::<EquippableImpl>() {
        let slot = match equippable.slot {
            EquipmentSlot::Feet(_) => Some("slot.armor.feet"),
            EquipmentSlot::Legs(_) => Some("slot.armor.legs"),
            EquipmentSlot::Chest(_) => Some("slot.armor.chest"),
            EquipmentSlot::Head(_) => Some("slot.armor.head"),
            _ => None,
        };
        if let Some(slot) = slot {
            components.put_compound(
                "minecraft:wearable",
                compound(|nbt| {
                    nbt.put_string("slot", slot.to_string());
                    nbt.put_int("protection", protection(stack));
                }),
            );
        }
    }
    if let Some(enchantable) = stack.get_data_component::<EnchantableImpl>()
        && enchantable.value > 0
    {
        properties.put_string("enchantable_slot", "all".to_string());
        properties.put_int("enchantable_value", enchantable.value);
        components.put_compound(
            "minecraft:enchantable",
            compound(|nbt| {
                nbt.put_string("slot", "all".to_string());
                nbt.put_byte("value", enchantable.value.min(127) as i8);
            }),
        );
    }
    if let Some(glint) = stack.get_data_component::<EnchantmentGlintOverrideImpl>() {
        properties.put_bool("foil", glint.glint);
        components.put_compound(
            "minecraft:glint",
            compound(|nbt| nbt.put_bool("value", glint.glint)),
        );
    }
    if let Some(cooldown) = stack.get_data_component::<UseCooldownImpl>() {
        components.put_compound(
            "minecraft:cooldown",
            compound(|nbt| {
                let group = cooldown.cooldown_group.as_deref().unwrap_or(identifier);
                nbt.put_string("category", group.to_string());
                nbt.put_float("duration", cooldown.seconds);
            }),
        );
    }

    let mut use_seconds = None;
    if let Some(consumable) = stack.get_data_component::<ConsumableImpl>() {
        let animation = match consumable.animation {
            ConsumeAnimation::Eat => Some((1, "eat")),
            ConsumeAnimation::Drink => Some((2, "drink")),
            _ => None,
        };
        if let Some((id, name)) = animation {
            properties.put_int("use_animation", id);
            components.put_compound(
                "minecraft:use_animation",
                compound(|nbt| nbt.put_string("value", name.to_string())),
            );
        }
        let food = stack.get_data_component::<FoodImpl>();
        components.put_compound(
            "minecraft:food",
            compound(|nbt| {
                let nutrition = food.map_or(0, |food| food.nutrition);
                // Java stores the saturation itself: nutrition * modifier * 2.
                let modifier = food.map_or(0.0, |food| {
                    food.saturation / (nutrition.max(1) as f32 * 2.0)
                });
                nbt.put_bool(
                    "can_always_eat",
                    food.is_none_or(|food| food.can_always_eat),
                );
                nbt.put_int("nutrition", nutrition);
                nbt.put_float("saturation_modifier", modifier);
                nbt.put_compound("using_converts_to", NbtCompound::new());
            }),
        );
        use_seconds = Some(consumable.consume_seconds);
    }
    let is_bow = stack.item.id == Item::BOW.id;
    if is_bow || stack.item.id == Item::CROSSBOW.id {
        properties.put_int("frame_count", if is_bow { 3 } else { 10 });
        components.put_compound(
            "minecraft:shooter",
            compound(|nbt| {
                let arrow = compound(|nbt| {
                    nbt.put_compound(
                        "item",
                        compound(|nbt| nbt.put_string("name", "minecraft:arrow".to_string())),
                    );
                    nbt.put_bool("use_offhand", true);
                    nbt.put_bool("use_in_creative", false);
                    nbt.put_bool("search_inventory", true);
                });
                nbt.put_list("ammunition", vec![NbtTag::Compound(arrow)]);
                nbt.put_bool("charge_on_draw", !is_bow);
                nbt.put_float("max_draw_duration", if is_bow { 1.0 } else { 0.0 });
                nbt.put_bool("scale_power_by_draw_duration", true);
            }),
        );
        // Longer than anyone holds it.
        use_seconds = Some(1000.0);
    }
    if let Some(seconds) = use_seconds {
        // Ticks here, seconds in the component.
        properties.put_int("use_duration", (seconds * 20.0) as i32);
        components.put_compound(
            "minecraft:use_modifiers",
            compound(|nbt| {
                nbt.put_float("movement_modifier", 0.2);
                nbt.put_float("use_duration", seconds);
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_stacks_get_their_own_item() {
        use crate::data_component_impl::CustomDataImpl;
        let mut data = NbtCompound::new();
        data.put_string("pumpkin_test:bedrock", "ruby".to_string());
        let mut ruby = ItemStack::new(1, &Item::PAPER);
        ruby.set_data_component(CustomDataImpl::new(data));
        let definition = ItemDefinition {
            identifier: "pumpkin_test:ruby".to_string(),
            icon: "ruby".to_string(),
            display_name: "Ruby".to_string(),
            hand_equipped: false,
            allow_off_hand: true,
        };
        // The definition may come before the item.
        set("pumpkin_test:bedrock_ruby", definition.clone()).unwrap();
        assert!(set("pumpkin_test:other", definition).is_err());
        assert!(runtime_id(&ruby).is_none());
        crate::custom_item::register("pumpkin_test:bedrock_ruby", ruby.clone()).unwrap();
        let id = runtime_id(&ruby).unwrap();
        assert!(
            BedrockItem::ALL_BEDROCK_ITEMS
                .iter()
                .all(|item| item.id < id)
        );
        assert!(runtime_id(&ItemStack::new(1, &Item::PAPER)).is_none());

        let items = registry_items(["pumpkin_test:block".to_string()]);
        assert!(items.iter().any(|item| {
            item.runtime_id == id
                && item
                    .components
                    .as_ref()
                    .is_some_and(|nbt| nbt.get_string("name") == Some("pumpkin_test:ruby"))
        }));
        assert!(items.last().unwrap().components.is_none());
        crate::custom_item::unregister("pumpkin_test:bedrock_ruby");
        assert!(runtime_id(&ruby).is_none());
    }
}
