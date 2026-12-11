//! Vanilla `SlotProvider`, `SlotSource` and `SlotCollection`: addressing item slots of entities,
//! containers and the items inside them.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};

use pumpkin_data::data_component_impl::{BundleContentsImpl, EquipmentSlot};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::slot_ranges::get_slot_range;
use pumpkin_inventory::Inventory;
use pumpkin_inventory::screen_handler::ScreenHandler;
use serde_json::Value;

use super::LootContextParameters;
use super::generation::component_functions::{container_items, set_container_component};
use super::predicates::context_entity;
use crate::entity::EntityBase;
use crate::entity::mob::equipment::get_equipment_slot_for_item;
use crate::entity::player::Player;
use pumpkin_command::component_predicate::StackPredicate;

/// How deep slot sources may nest, so a datapack source that refers to itself ends.
const MAX_SOURCE_DEPTH: usize = 64;

/// Vanilla `SlotAccess`.
pub trait SlotAccess {
    fn get(&self) -> ItemStack;
    /// Whether the slot took the stack.
    fn set(&self, stack: ItemStack) -> bool;
}

/// A slot of an entity or a container.
pub struct SlotRef<'a> {
    get: Box<dyn Fn() -> ItemStack + 'a>,
    set: Box<dyn Fn(ItemStack) -> bool + 'a>,
}

impl<'a> SlotRef<'a> {
    fn new(get: impl Fn() -> ItemStack + 'a, set: impl Fn(ItemStack) + 'a) -> Self {
        Self {
            get: Box::new(get),
            set: Box::new(move |stack| {
                set(stack);
                true
            }),
        }
    }
}

impl SlotAccess for SlotRef<'_> {
    fn get(&self) -> ItemStack {
        (self.get)()
    }

    fn set(&self, stack: ItemStack) -> bool {
        (self.set)(stack)
    }
}

/// Vanilla `Container.getSlot`.
#[must_use]
pub fn inventory_slot(inventory: &Arc<dyn Inventory>, slot: usize) -> Option<SlotRef<'static>> {
    if slot >= inventory.size() {
        return None;
    }
    let (reader, writer) = (inventory.clone(), inventory.clone());
    Some(SlotRef::new(
        move || reader.get_stack(slot),
        move |stack| writer.set_stack(slot, stack),
    ))
}

/// A slot of a mob inventory that only keeps the stacks it has.
fn list_slot(list: &Mutex<Vec<ItemStack>>, slot: usize) -> SlotRef<'_> {
    SlotRef::new(
        move || {
            list.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(slot)
                .cloned()
                .unwrap_or_else(|| ItemStack::EMPTY.clone())
        },
        move |stack| {
            let mut list = list.lock().unwrap_or_else(PoisonError::into_inner);
            if list.len() <= slot {
                list.resize_with(slot + 1, || ItemStack::EMPTY.clone());
            }
            list[slot] = stack;
            while list.last().is_some_and(ItemStack::is_empty) {
                list.pop();
            }
        },
    )
}

/// Vanilla `LivingEntity.getEquipmentSlot(int)`.
const fn equipment_slot(slot: usize) -> Option<EquipmentSlot> {
    Some(match slot {
        98 => EquipmentSlot::MAIN_HAND,
        99 => EquipmentSlot::OFF_HAND,
        100 => EquipmentSlot::FEET,
        101 => EquipmentSlot::LEGS,
        102 => EquipmentSlot::CHEST,
        103 => EquipmentSlot::HEAD,
        105 => EquipmentSlot::BODY,
        106 => EquipmentSlot::SADDLE,
        _ => return None,
    })
}

/// Vanilla `LivingEntity.createEquipmentSlotAccess`: body slots only take what is worn there.
fn fits_equipment_slot(stack: &ItemStack, slot: &EquipmentSlot) -> bool {
    stack.is_empty()
        || *slot == EquipmentSlot::HEAD
        || *slot == EquipmentSlot::MAIN_HAND
        || *slot == EquipmentSlot::OFF_HAND
        || get_equipment_slot_for_item(stack) == *slot
}

/// Vanilla `Player.getSlot`.
fn player_slot(player: &Player, slot: usize) -> Option<SlotRef<'_>> {
    const CURSOR: usize = 499;
    const CRAFTING: usize = 500;
    const ENDER_CHEST: usize = 200;

    if slot == CURSOR {
        let cursor = player
            .current_screen_handler
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_behaviour()
            .cursor_stack
            .clone();
        let writer = cursor.clone();
        return Some(SlotRef::new(
            move || {
                cursor
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
            },
            move |stack| *writer.lock().unwrap_or_else(PoisonError::into_inner) = stack,
        ));
    }
    if (CRAFTING..CRAFTING + 4).contains(&slot) {
        // Slot 0 of the inventory menu is the crafting result.
        let menu_slot = player
            .player_screen_handler
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_behaviour()
            .slots[slot - CRAFTING + 1]
            .clone();
        let writer = menu_slot.clone();
        return Some(SlotRef::new(
            move || menu_slot.get_cloned_stack(),
            move |stack| {
                writer.set_stack(stack);
                writer.mark_dirty();
            },
        ));
    }
    if (ENDER_CHEST..ENDER_CHEST + player.ender_chest_inventory.size()).contains(&slot) {
        let inventory: Arc<dyn Inventory> = player.ender_chest_inventory.clone();
        return inventory_slot(&inventory, slot - ENDER_CHEST);
    }

    let inventory = &player.inventory;
    if slot < 36 {
        return Some(SlotRef::new(
            move || inventory.get_stack(slot),
            move |stack| {
                inventory.set_stack(slot, stack.clone());
                if slot == usize::from(inventory.get_selected_slot()) {
                    player
                        .living_entity
                        .send_equipment_changes(&[(EquipmentSlot::MAIN_HAND, stack)]);
                }
            },
        ));
    }
    let equipment = equipment_slot(slot)?;
    // The player inventory has no body or saddle slot.
    let index = move || match slot {
        98 => Some(usize::from(inventory.get_selected_slot())),
        99 => Some(40),
        100..=103 => Some(slot - 64),
        _ => None,
    };
    index()?;
    Some(SlotRef {
        get: Box::new(move || {
            index().map_or_else(|| ItemStack::EMPTY.clone(), |i| inventory.get_stack(i))
        }),
        set: Box::new(move |stack| {
            let Some(index) = index() else {
                return false;
            };
            if !fits_equipment_slot(&stack, &equipment) {
                return false;
            }
            inventory.set_stack(index, stack.clone());
            player
                .living_entity
                .send_equipment_changes(&[(equipment.clone(), stack)]);
            true
        }),
    })
}

/// The single item some entities hold, as their slot 0.
fn held_item_slot(entity: &dyn EntityBase) -> Option<SlotRef<'_>> {
    use crate::entity::decoration::{display::ItemDisplayEntity, item_frame::ItemFrameEntity};
    use crate::entity::item::ItemEntity;
    use crate::entity::projectile::{
        arrow::ArrowEntity, fireball::FireballEntity, trident::TridentEntity,
    };

    let any = entity.cast_any();
    if let Some(frame) = any.downcast_ref::<ItemFrameEntity>() {
        return Some(SlotRef::new(
            || frame.get_item(),
            |stack| frame.set_item(stack, true),
        ));
    }
    if let Some(display) = any.downcast_ref::<ItemDisplayEntity>() {
        return Some(SlotRef::new(
            || display.get_item(),
            |stack| display.set_item(stack),
        ));
    }
    if let Some(item) = any.downcast_ref::<ItemEntity>() {
        return Some(SlotRef::new(
            || {
                item.get_item_stack()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
            },
            |stack| item.set_item_stack(stack),
        ));
    }
    if let Some(fireball) = any.downcast_ref::<FireballEntity>() {
        return Some(SlotRef::new(
            || fireball.get_item(),
            |stack| fireball.set_item(stack),
        ));
    }
    let pickup_item = any
        .downcast_ref::<ArrowEntity>()
        .map(|arrow| (&arrow.item_stack, &Item::ARROW))
        .or_else(|| {
            any.downcast_ref::<TridentEntity>()
                .map(|trident| (&trident.item_stack, &Item::TRIDENT))
        });
    pickup_item.map(|(item_stack, default_item)| {
        SlotRef::new(
            move || {
                item_stack
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
            },
            // `setPickupItemStack`: an arrow always has something to pick up.
            move |stack| {
                *item_stack.write().unwrap_or_else(PoisonError::into_inner) = if stack.is_empty() {
                    ItemStack::new(1, default_item)
                } else {
                    stack
                };
            },
        )
    })
}

/// The inventory slots of villagers, wandering traders, piglins, pillagers and horses.
fn mob_inventory_slot(entity: &dyn EntityBase, slot: usize) -> Option<SlotRef<'_>> {
    use crate::entity::mob::{piglin::PiglinEntity, pillager::PillagerEntity};
    use crate::entity::passive::villager::{INVENTORY_SIZE, VillagerEntity};
    use crate::entity::passive::wandering_trader::WanderingTraderEntity;

    const MOB_INVENTORY: usize = 300;
    const HORSE_CHEST: usize = 499;
    const HORSE_INVENTORY: usize = 500;

    if let Some(index) = slot.checked_sub(MOB_INVENTORY) {
        let any = entity.cast_any();
        let inventory = any
            .downcast_ref::<VillagerEntity>()
            .map(|villager| (&villager.inventory, INVENTORY_SIZE))
            .or_else(|| {
                any.downcast_ref::<WanderingTraderEntity>()
                    .map(|trader| (&trader.inventory, INVENTORY_SIZE))
            })
            .or_else(|| {
                any.downcast_ref::<PiglinEntity>()
                    .map(|piglin| (&piglin.inventory, PiglinEntity::INVENTORY_SIZE))
            })
            .or_else(|| {
                any.downcast_ref::<PillagerEntity>()
                    .map(|pillager| (&pillager.inventory, PillagerEntity::INVENTORY_SIZE))
            });
        if let Some((inventory, size)) = inventory
            && index < size
        {
            return Some(list_slot(inventory, index));
        }
    }
    if slot < HORSE_CHEST {
        return None;
    }
    let horse = entity.get_mob()?.as_abstract_horse()?;
    if slot >= HORSE_INVENTORY {
        let inventory: Arc<dyn Inventory> = horse.inventory();
        return inventory_slot(&inventory, slot - HORSE_INVENTORY);
    }
    // `AbstractChestedHorse.getSlot`
    matches!(
        entity.get_entity().entity_type.resource_name,
        "donkey" | "mule" | "llama" | "trader_llama"
    )
    .then(|| SlotRef {
        get: Box::new(|| {
            if horse.has_chest() {
                ItemStack::new(1, &Item::CHEST)
            } else {
                ItemStack::EMPTY.clone()
            }
        }),
        set: Box::new(|stack| {
            let has_chest = !stack.is_empty();
            if has_chest && stack.item != &Item::CHEST {
                return false;
            }
            if horse.has_chest() != has_chest {
                horse.set_chest(has_chest);
                horse.create_inventory();
            }
            true
        }),
    })
}

/// Vanilla `Entity.getSlot` with its overrides.
#[must_use]
pub fn entity_slot(entity: &dyn EntityBase, slot: usize) -> Option<SlotRef<'_>> {
    if let Some(inventory) = entity.get_container_inventory() {
        return inventory_slot(&inventory, slot);
    }
    if let Some(player) = entity.get_player() {
        return player_slot(player, slot);
    }
    if slot == 0 {
        return held_item_slot(entity);
    }
    if let Some(slot) = mob_inventory_slot(entity, slot) {
        return Some(slot);
    }
    let living = entity.get_living_entity()?;
    let equipment = equipment_slot(slot)?;
    let read_slot = equipment.clone();
    Some(SlotRef {
        get: Box::new(move || {
            living
                .entity_equipment
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&read_slot)
        }),
        set: Box::new(move |stack| {
            if !fits_equipment_slot(&stack, &equipment) {
                return false;
            }
            living
                .entity_equipment
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .put(&equipment, stack.clone());
            living.send_equipment_changes(&[(equipment.clone(), stack)]);
            true
        }),
    })
}

/// What slots are looked up in (vanilla `SlotProvider`).
#[derive(Clone, Copy)]
pub enum SlotProvider<'a> {
    Entity(&'a dyn EntityBase),
    Inventory(&'a Arc<dyn Inventory>),
}

impl<'a> SlotProvider<'a> {
    fn slots(self, slots: &[usize]) -> SlotCollection<'a> {
        SlotCollection::Slots(
            slots
                .iter()
                .filter_map(|&slot| match self {
                    Self::Entity(entity) => entity_slot(entity, slot),
                    Self::Inventory(inventory) => inventory_slot(inventory, slot),
                })
                .collect(),
        )
    }
}

/// Vanilla `ItemProvider`: the stacks an operation hands out.
pub struct ItemProvider {
    items: Vec<ItemStack>,
    position: usize,
    end: ItemProviderEnd,
}

/// What an [`ItemProvider`] does after its last stack.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemProviderEnd {
    Stop,
    Cycle,
    /// Empty stacks follow.
    Empty,
}

impl ItemProvider {
    #[must_use]
    pub const fn new(items: Vec<ItemStack>, end: ItemProviderEnd) -> Self {
        Self {
            items,
            position: 0,
            end,
        }
    }

    pub const fn restart(&mut self) {
        self.position = 0;
    }

    const fn has_next(&self) -> bool {
        match self.end {
            ItemProviderEnd::Stop => self.position < self.items.len(),
            ItemProviderEnd::Cycle => !self.items.is_empty(),
            ItemProviderEnd::Empty => true,
        }
    }

    fn peek(&self) -> ItemStack {
        let index = if self.end == ItemProviderEnd::Cycle && !self.items.is_empty() {
            self.position % self.items.len()
        } else {
            self.position
        };
        self.items.get(index).unwrap_or(ItemStack::EMPTY).clone()
    }

    fn next(&mut self) -> ItemStack {
        let stack = self.peek();
        self.position += 1;
        stack
    }

    /// Moves on to the next non-empty stack, if there is one.
    fn find_next_non_empty(&mut self) -> bool {
        let remaining = if self.end == ItemProviderEnd::Cycle {
            self.items.len()
        } else {
            self.items.len().saturating_sub(self.position)
        };
        let start = self.position;
        for offset in 0..remaining {
            self.position = start + offset;
            if !self.peek().is_empty() {
                return true;
            }
        }
        self.position = start;
        false
    }
}

/// Vanilla `SlotSelector.trySelectSlot`: whether the slot holding this stack takes part.
pub type SlotSelector<'s> = &'s mut dyn FnMut(&ItemStack) -> bool;
type SlotConsumer<'s> = &'s mut dyn FnMut(&dyn SlotAccess);

/// Vanilla `SlotCollection`.
pub enum SlotCollection<'a> {
    Slots(Vec<SlotRef<'a>>),
    Concat(Vec<Self>),
    /// No predicate: the filter was not a valid one, and nothing passes.
    Filtered(Box<Self>, Option<StackPredicate>),
    Limited(Box<Self>, usize),
    /// The items inside a container component of the items in the slots.
    Contents(Box<Self>, ContainerKind),
}

fn passes(filter: Option<&StackPredicate>, stack: &ItemStack) -> bool {
    filter.is_some_and(|filter| filter.test(stack))
}

impl SlotCollection<'_> {
    const EMPTY: Self = Self::Slots(Vec::new());

    /// Vanilla `itemCopies`.
    #[must_use]
    pub fn item_copies(&self) -> Vec<ItemStack> {
        match self {
            Self::Slots(slots) => slots.iter().map(SlotAccess::get).collect(),
            Self::Concat(terms) => terms.iter().flat_map(Self::item_copies).collect(),
            Self::Filtered(slots, filter) => {
                let mut items = slots.item_copies();
                items.retain(|item| passes(filter.as_ref(), item));
                items
            }
            Self::Limited(slots, limit) => {
                let mut items = slots.item_copies();
                items.truncate(*limit);
                items
            }
            Self::Contents(slots, kind) => slots
                .item_copies()
                .iter()
                .filter_map(|item| container_items(item, kind.name()))
                .flatten()
                .collect(),
        }
    }

    #[must_use]
    pub fn size(&self) -> usize {
        match self {
            Self::Slots(slots) => slots.len(),
            Self::Concat(terms) => terms.iter().map(Self::size).sum(),
            Self::Limited(slots, limit) => slots.size().min(*limit),
            Self::Filtered(..) | Self::Contents(..) => self.item_copies().len(),
        }
    }

    /// Vanilla `replaceSlotItems`: hands `items` to the selected slots in order and returns how
    /// many took one.
    pub fn replace_items(&self, items: &mut ItemProvider, select: SlotSelector<'_>) -> i32 {
        match self {
            Self::Slots(slots) => {
                let mut count = 0;
                for slot in slots {
                    if !items.has_next() {
                        break;
                    }
                    if select(&slot.get()) && slot.set(items.next()) {
                        count += 1;
                    }
                }
                count
            }
            Self::Concat(terms) => terms
                .iter()
                .map(|slots| slots.replace_items(items, &mut *select))
                .sum(),
            Self::Filtered(slots, filter) => slots.replace_items(items, &mut |stack| {
                passes(filter.as_ref(), stack) && select(stack)
            }),
            Self::Limited(slots, limit) => {
                let mut encountered = 0;
                slots.replace_items(items, &mut |stack| {
                    encountered < *limit && {
                        encountered += 1;
                        select(stack)
                    }
                })
            }
            Self::Contents(slots, kind) => {
                let mut count = 0;
                slots.modify(
                    &mut |slot| {
                        kind.edit(slot, |contents| {
                            count += contents.replace_items(items, &mut *select);
                        });
                    },
                    &mut |_| true,
                );
                count
            }
        }
    }

    /// Vanilla `modifySlots`: runs `consumer` on every selected slot.
    pub fn modify(&self, consumer: SlotConsumer<'_>, select: SlotSelector<'_>) {
        match self {
            Self::Slots(slots) => {
                for slot in slots {
                    if select(&slot.get()) {
                        consumer(slot);
                    }
                }
            }
            Self::Concat(terms) => {
                for slots in terms {
                    slots.modify(&mut *consumer, &mut *select);
                }
            }
            Self::Filtered(slots, filter) => slots.modify(consumer, &mut |stack| {
                passes(filter.as_ref(), stack) && select(stack)
            }),
            Self::Limited(slots, limit) => {
                let mut encountered = 0;
                slots.modify(consumer, &mut |stack| {
                    encountered < *limit && {
                        encountered += 1;
                        select(stack)
                    }
                });
            }
            Self::Contents(slots, kind) => slots.modify(
                &mut |slot| {
                    kind.edit(slot, |contents| {
                        let size = contents.items.len();
                        let contents = RefCell::new(contents);
                        for index in 0..size {
                            let slot = ContentsSlot {
                                contents: &contents,
                                index,
                            };
                            if select(&slot.get()) {
                                consumer(&slot);
                            }
                        }
                    });
                },
                &mut |_| true,
            ),
        }
    }
}

/// Vanilla `ContainerComponentManipulators`: the components that hold items.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    Container,
    Bundle,
    ChargedProjectiles,
}

impl ContainerKind {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name.trim_start_matches("minecraft:") {
            "container" => Self::Container,
            "bundle_contents" => Self::Bundle,
            "charged_projectiles" => Self::ChargedProjectiles,
            _ => return None,
        })
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::Bundle => "bundle_contents",
            Self::ChargedProjectiles => "charged_projectiles",
        }
    }

    /// Changes this component of the stack in `slot` through `ContainerComponent.Mutable`.
    fn edit(self, slot: &dyn SlotAccess, change: impl FnOnce(&mut MutableContents)) {
        let mut stack = slot.get();
        let bundle = (self == Self::Bundle)
            .then(|| stack.get_data_component::<BundleContentsImpl>().cloned())
            .flatten();
        let too_heavy = bundle.as_ref().is_some_and(|b| b.weight_to_one().is_none());
        let mut contents = MutableContents {
            kind: self,
            items: container_items(&stack, self.name())
                .filter(|_| !too_heavy)
                .unwrap_or_default(),
            needs_flattening: false,
        };
        change(&mut contents);
        if stack.is_empty() {
            return;
        }
        contents.merge_identical_stacks();
        if self == Self::Bundle {
            stack.set_data_component(BundleContentsImpl {
                items: contents.items,
                selected_item: bundle
                    .filter(|_| !too_heavy)
                    .map_or(BundleContentsImpl::NO_SELECTED_ITEM_INDEX, |bundle| {
                        bundle.selected_item
                    }),
            });
        } else {
            set_container_component(&mut stack, self.name(), contents.items);
        }
        if !stack.are_equal(&slot.get()) {
            slot.set(stack);
        }
    }
}

/// Vanilla `ContainerComponent.Mutable` of the three container components.
struct MutableContents {
    kind: ContainerKind,
    items: Vec<ItemStack>,
    needs_flattening: bool,
}

impl MutableContents {
    /// How the contents weigh against a full bundle with `extra` in slot `replaced` (or added).
    fn bundle_weight(
        &self,
        replaced: Option<usize>,
        extra: Option<&ItemStack>,
    ) -> Option<std::cmp::Ordering> {
        let items = self
            .items
            .iter()
            .enumerate()
            .filter(|(index, item)| Some(*index) != replaced && !item.is_empty())
            .map(|(_, item)| item)
            .chain(extra.filter(|item| !item.is_empty()))
            .cloned()
            .collect();
        BundleContentsImpl::new(items).weight_to_one()
    }

    fn fits_bundle(&self, replaced: Option<usize>, stack: &ItemStack) -> bool {
        BundleContentsImpl::can_item_be_in_bundle(stack)
            && self
                .bundle_weight(replaced, Some(stack))
                .is_some_and(std::cmp::Ordering::is_le)
    }

    fn set(&mut self, index: usize, stack: ItemStack) -> bool {
        if self.kind == ContainerKind::Bundle {
            if !stack.is_empty() && !self.fits_bundle(Some(index), &stack) {
                return false;
            }
            self.needs_flattening = true;
        }
        self.items[index] = stack;
        true
    }

    /// `GrowableMutableContainer.canInsertNewSlots`
    fn can_insert_new_slots(&self) -> bool {
        match self.kind {
            ContainerKind::Container => self.items.len() < 256,
            ContainerKind::ChargedProjectiles => self.items.len() < 1024,
            ContainerKind::Bundle => self
                .bundle_weight(None, None)
                .is_some_and(std::cmp::Ordering::is_lt),
        }
    }

    /// `GrowableMutableContainer.addSlotWithItem`
    fn add_slot(&mut self, items: &mut ItemProvider) -> bool {
        if self.kind != ContainerKind::Container && !items.find_next_non_empty() {
            return false;
        }
        if self.kind == ContainerKind::Bundle {
            if !self.fits_bundle(None, &items.peek()) {
                return false;
            }
            self.needs_flattening = true;
        }
        self.items.push(items.next());
        true
    }

    /// Fills the selected slots, then adds slots while items and room are left.
    fn replace_items(&mut self, items: &mut ItemProvider, select: SlotSelector<'_>) -> i32 {
        let mut count = 0;
        for index in 0..self.items.len() {
            if !items.has_next() {
                break;
            }
            if select(&self.items[index]) && self.set(index, items.next()) {
                count += 1;
            }
        }
        while items.has_next()
            && self.can_insert_new_slots()
            && select(ItemStack::EMPTY)
            && self.add_slot(items)
        {
            count += 1;
        }
        count
    }

    /// `BundleContents.Mutable.mergeIdenticalStacks`
    fn merge_identical_stacks(&mut self) {
        if !self.needs_flattening {
            return;
        }
        let mut index = 0;
        while index < self.items.len() {
            let stack = self.items[index].clone();
            if stack.is_empty() {
                self.items.remove(index);
                continue;
            }
            let same = (index + 1..self.items.len()).find(|&other| {
                stack.is_stackable() && self.items[other].are_items_and_components_equal(&stack)
            });
            if let Some(same) = same {
                let count = stack.item_count.saturating_add(self.items[same].item_count);
                self.items[same] = stack.copy_with_count(count);
                self.items.remove(index);
            } else {
                index += 1;
            }
        }
        self.needs_flattening = false;
    }
}

struct ContentsSlot<'c, 'm> {
    contents: &'c RefCell<&'m mut MutableContents>,
    index: usize,
}

impl SlotAccess for ContentsSlot<'_, '_> {
    fn get(&self) -> ItemStack {
        self.contents.borrow().items[self.index].clone()
    }

    fn set(&self, stack: ItemStack) -> bool {
        self.contents.borrow_mut().set(self.index, stack)
    }
}

fn strip(name: &str) -> &str {
    name.trim_start_matches("minecraft:")
}

/// Checks a slot source like its vanilla codec; the error says what is wrong.
pub fn validate_slot_source(source: &Value) -> Result<(), String> {
    let field = |name: &str| {
        source
            .get(name)
            .ok_or_else(|| format!("No key {name} in {source}"))
    };
    match source {
        Value::String(_) => return Ok(()),
        Value::Array(terms) => return terms.iter().try_for_each(validate_slot_source),
        Value::Object(_) => {}
        _ => return Err(format!("Not a slot source: {source}")),
    }
    let kind = field("type")?.as_str().unwrap_or_default();
    match strip(kind) {
        "empty" => Ok(()),
        "group" => validate_slot_source(field("terms")?),
        "filtered" => {
            field("item_filter")?;
            validate_slot_source(field("slot_source")?)
        }
        "limit_slots" => {
            if field("limit")?.as_i64().is_none_or(|limit| limit <= 0) {
                return Err("Value must be positive: limit".to_owned());
            }
            validate_slot_source(field("slot_source")?)
        }
        "slot_range" => {
            let slots = field("slots")?.as_str().unwrap_or_default();
            get_slot_range(slots)
                .map(|_| ())
                .ok_or_else(|| format!("Unknown element name: {slots}"))
        }
        "contents" => {
            let component = field("component")?.as_str().unwrap_or_default();
            if ContainerKind::from_name(component).is_none() {
                return Err("No items in component".to_owned());
            }
            validate_slot_source(field("slot_source")?)
        }
        _ => Err(format!("Unknown slot source type: {kind}")),
    }
}

/// Vanilla `SlotSource.provide` with `container` as the context's `CONTAINER`.
#[must_use]
pub fn provide_slots<'a>(
    source: &Value,
    container: Option<SlotProvider<'a>>,
    params: &LootContextParameters<'a>,
) -> SlotCollection<'a> {
    provide(source, container, params, 0)
}

fn provide<'a>(
    source: &Value,
    container: Option<SlotProvider<'a>>,
    params: &LootContextParameters<'a>,
    depth: usize,
) -> SlotCollection<'a> {
    if depth > MAX_SOURCE_DEPTH {
        tracing::warn!("Slot sources nest too deeply");
        return SlotCollection::EMPTY;
    }
    match source {
        Value::String(id) => {
            let found = params
                .world
                .and_then(|world| world.server.upgrade())
                .and_then(|server| server.datapack_manager.get_slot_source(id));
            return found.map_or_else(
                || {
                    tracing::warn!("Unknown slot source {id}");
                    SlotCollection::EMPTY
                },
                |source| provide(&source, container, params, depth + 1),
            );
        }
        Value::Array(terms) => {
            return SlotCollection::Concat(
                terms
                    .iter()
                    .map(|term| provide(term, container, params, depth + 1))
                    .collect(),
            );
        }
        _ => {}
    }
    let text = |name: &str| source.get(name).and_then(Value::as_str);
    let inner = || {
        source
            .get("slot_source")
            .map_or(SlotCollection::EMPTY, |source| {
                provide(source, container, params, depth + 1)
            })
    };
    match strip(text("type").unwrap_or_default()) {
        "group" => source.get("terms").map_or(SlotCollection::EMPTY, |terms| {
            provide(terms, container, params, depth + 1)
        }),
        "filtered" => SlotCollection::Filtered(
            Box::new(inner()),
            source
                .get("item_filter")
                .and_then(|filter| StackPredicate::decode(filter).ok()),
        ),
        "limit_slots" => SlotCollection::Limited(
            Box::new(inner()),
            source
                .get("limit")
                .and_then(Value::as_u64)
                .map_or(0, |limit| limit as usize),
        ),
        "contents" => text("component")
            .and_then(ContainerKind::from_name)
            .map_or(SlotCollection::EMPTY, |kind| {
                SlotCollection::Contents(Box::new(inner()), kind)
            }),
        "slot_range" => {
            let Some(slots) = text("slots").and_then(get_slot_range) else {
                return SlotCollection::EMPTY;
            };
            match strip(text("source").unwrap_or("container")) {
                "container" => {
                    container.map_or(SlotCollection::EMPTY, |provider| provider.slots(slots))
                }
                "block_entity" => params
                    .block_entity
                    .clone()
                    .and_then(crate::block::entities::BlockEntity::get_inventory)
                    .map_or(SlotCollection::EMPTY, |inventory| {
                        SlotCollection::Slots(
                            slots
                                .iter()
                                .filter_map(|&slot| inventory_slot(&inventory, slot))
                                .collect(),
                        )
                    }),
                target => context_entity(params, target).map_or(SlotCollection::EMPTY, |entity| {
                    SlotProvider::Entity(entity).slots(slots)
                }),
            }
        }
        _ => SlotCollection::EMPTY,
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_inventory::SimpleInventory;

    use super::*;

    fn chest(items: &[(usize, ItemStack)]) -> Arc<dyn Inventory> {
        let inventory = SimpleInventory::new(27);
        for (slot, item) in items {
            inventory.set_stack(*slot, item.clone());
        }
        Arc::new(inventory)
    }

    fn slots<'a>(inventory: &'a Arc<dyn Inventory>, source: &str) -> SlotCollection<'a> {
        let source: Value = serde_json::from_str(source).unwrap();
        validate_slot_source(&source).unwrap();
        provide_slots(
            &source,
            Some(SlotProvider::Inventory(inventory)),
            &LootContextParameters::default(),
        )
    }

    #[test]
    fn fill_cycles_and_override_clears() {
        let chest = chest(&[(5, ItemStack::new(3, &Item::STONE))]);
        let range = slots(&chest, r#"{"type":"slot_range","slots":"container.*"}"#);
        let items = vec![
            ItemStack::new(1, &Item::DIRT),
            ItemStack::new(2, &Item::SAND),
        ];
        let mut fill = ItemProvider::new(items.clone(), ItemProviderEnd::Cycle);
        // Slots past the container's size do not exist.
        assert_eq!(range.replace_items(&mut fill, &mut |_| true), 27);
        assert_eq!(chest.get_stack(5).item, &Item::SAND);
        let mut replace = ItemProvider::new(items, ItemProviderEnd::Empty);
        assert_eq!(range.replace_items(&mut replace, &mut |_| true), 27);
        assert_eq!(chest.get_stack(1).item, &Item::SAND);
        assert!(chest.get_stack(2).is_empty());
    }

    #[test]
    fn filter_limit_and_contents_reach_nested_items() {
        let mut bundle = ItemStack::new(1, &Item::BUNDLE);
        bundle.set_data_component(BundleContentsImpl::new(vec![ItemStack::new(
            4,
            &Item::DIRT,
        )]));
        let chest = chest(&[(2, bundle), (3, ItemStack::new(3, &Item::STONE))]);
        let contents = slots(
            &chest,
            r#"{"type":"contents","component":"bundle_contents","slot_source":
                {"type":"limit_slots","limit":1,"slot_source":
                {"type":"filtered","item_filter":{"items":"minecraft:bundle"},"slot_source":
                {"type":"slot_range","slots":"container.*"}}}}"#,
        );
        assert_eq!(contents.size(), 1);
        // The full stack takes the only slot and leaves no room for the second one.
        let mut items = ItemProvider::new(
            vec![
                ItemStack::new(64, &Item::STONE),
                ItemStack::new(60, &Item::STONE),
            ],
            ItemProviderEnd::Stop,
        );
        let mut seen = 0;
        contents.modify(
            &mut |slot| {
                seen += 1;
                assert!(slot.set(slot.get().copy_with_count(2)));
            },
            &mut |_| true,
        );
        assert_eq!(seen, 1);
        assert_eq!(contents.item_copies()[0].item_count, 2);
        assert_eq!(contents.replace_items(&mut items, &mut |_| true), 1);
        let stored = contents.item_copies();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].item_count, 64);
    }
}
