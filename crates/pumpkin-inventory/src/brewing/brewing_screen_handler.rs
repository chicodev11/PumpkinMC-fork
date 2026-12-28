use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::inventory::Inventory;
use crate::window_property::PropertyDelegate;
use pumpkin_data::data_component_impl::{BrewingFuelImpl, PotionContentsImpl};
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::potion_brewing::BREWING_RECIPES;
use pumpkin_data::screen::WindowType;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_protocol::codec::recipe::{DynamicRecipe, OwnedBrewingRecipe, recipe_order};

use crate::cooking::{StationRecipes, station_recipes};
use crate::player::player_inventory::PlayerInventory;
use crate::screen_handler::{
    InventoryPlayer, ScreenHandler, ScreenHandlerBehaviour, ScreenProperty,
};
use crate::slot::Slot;

#[must_use]
pub fn is_fuel(stack: &ItemStack) -> bool {
    stack.get_data_component::<BrewingFuelImpl>().is_some()
}

/// Vanilla `RecipePropertySet.BREWING_REAGENTS`.
#[must_use]
pub fn is_ingredient(stack: &ItemStack) -> bool {
    let recipes = station_recipes();
    BREWING_RECIPES
        .iter()
        .any(|recipe| recipe.ingredient().id == stack.item.id && recipes.has_vanilla(recipe.id))
        || dynamic_brewing(&recipes).any(|(_, recipe)| {
            recipe.reagent.match_item(stack.item) || recipe.reagent.match_stack(stack)
        })
}

/// Vanilla `PotionIngredient.isPotionInput`.
#[must_use]
pub fn is_potion_input(stack: &ItemStack) -> bool {
    if stack
        .item
        .has_tag(&tag::Item::MINECRAFT_BREWING_POTION_INPUTS)
    {
        return true;
    }
    let recipes = station_recipes();
    BREWING_RECIPES
        .iter()
        .any(|recipe| recipe.from_item().id == stack.item.id && recipes.has_vanilla(recipe.id))
        || dynamic_brewing(&recipes).any(|(_, recipe)| {
            recipe.input.match_item(stack.item) || recipe.input.match_stack(stack)
        })
}

fn dynamic_brewing(recipes: &StationRecipes) -> impl Iterator<Item = (bool, &OwnedBrewingRecipe)> {
    recipes
        .recipes
        .iter()
        .filter_map(|(plugin, recipe)| match recipe {
            DynamicRecipe::Brewing(recipe) => Some((*plugin, recipe)),
            _ => None,
        })
}

/// What `reagent` brews `input` into, if anything: always a new item, nothing of the input is
/// kept.
#[must_use]
pub fn brew(input: &ItemStack, reagent: &ItemStack) -> Option<ItemStack> {
    brew_with(&station_recipes(), input, reagent)
}

fn brew_with(
    recipes: &StationRecipes,
    input: &ItemStack,
    reagent: &ItemStack,
) -> Option<ItemStack> {
    if input.is_empty() || reagent.is_empty() {
        return None;
    }
    let potion = input
        .get_data_component::<PotionContentsImpl>()
        .and_then(|contents| contents.potion_id);
    let vanilla = BREWING_RECIPES.iter().find(|recipe| {
        input.item.id == recipe.from_item().id
            && reagent.item.id == recipe.ingredient().id
            && potion == Some(i32::from(recipe.from_potion().id))
            && recipes.has_vanilla(recipe.id)
    });
    let dynamic = dynamic_brewing(recipes).find(|(_, recipe)| recipe.matches(input, reagent));
    if let Some((plugin, recipe)) = dynamic
        && vanilla.is_none_or(|vanilla| {
            plugin || recipe_order(&recipe.recipe_id) < recipe_order(vanilla.id)
        })
    {
        return Some(recipe.output.to_stack());
    }
    let recipe = vanilla?;
    let mut output = ItemStack::new(1, recipe.to_item());
    output.set_data_component(PotionContentsImpl {
        potion_id: Some(i32::from(recipe.to_potion().id)),
        custom_color: None,
        custom_effects: Vec::new(),
        custom_name: None,
    });
    Some(output)
}

pub struct BrewingScreenHandler {
    pub inventory: Arc<dyn Inventory>,
    pub behaviour: ScreenHandlerBehaviour,
    pub property_delegate: Arc<dyn PropertyDelegate>,
}

impl BrewingScreenHandler {
    pub const BOTTLE_SLOT_START: usize = 0;
    pub const BOTTLE_SLOT_END: usize = 2;
    pub const INGREDIENT_SLOT: usize = 3;
    pub const FUEL_SLOT: usize = 4;
    pub const SLOT_COUNT: usize = 5;
    pub const DATA_COUNT: usize = 4;
    pub const INV_SLOT_START: usize = 5;
    pub const INV_SLOT_END: usize = 32;
    pub const USE_ROW_SLOT_START: usize = 32;
    pub const USE_ROW_SLOT_END: usize = 41;

    pub fn new(
        sync_id: u8,
        player_inventory: &Arc<PlayerInventory>,
        inventory: Arc<dyn Inventory>,
        property_delegate: &Arc<dyn PropertyDelegate>,
    ) -> Self {
        let mut handler = Self {
            inventory: inventory.clone(),
            behaviour: ScreenHandlerBehaviour::new(sync_id, Some(WindowType::BrewingStand)),
            property_delegate: property_delegate.clone(),
        };

        handler.add_property(ScreenProperty::new(property_delegate.clone(), 0));
        handler.add_property(ScreenProperty::new(property_delegate.clone(), 1));
        handler.add_property(ScreenProperty::new(property_delegate.clone(), 2));
        handler.add_property(ScreenProperty::new(property_delegate.clone(), 3));

        for i in 0..3 {
            handler.add_slot(Arc::new(BrewingPotionSlot::new(inventory.clone(), i)));
        }
        handler.add_slot(Arc::new(BrewingIngredientSlot::new(inventory.clone(), 3)));
        handler.add_slot(Arc::new(BrewingFuelSlot::new(inventory, 4)));

        let pi: Arc<dyn Inventory> = player_inventory.clone();
        handler.add_player_slots(&pi);

        handler
    }

    #[must_use]
    pub fn get_fuel(&self) -> i32 {
        self.property_delegate.get_property(1)
    }

    #[must_use]
    pub fn get_brewing_ticks(&self) -> i32 {
        self.property_delegate.get_property(0)
    }
}

impl ScreenHandler for BrewingScreenHandler {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_behaviour(&self) -> &ScreenHandlerBehaviour {
        &self.behaviour
    }

    fn get_behaviour_mut(&mut self) -> &mut ScreenHandlerBehaviour {
        &mut self.behaviour
    }

    fn on_closed(&mut self, player: &dyn InventoryPlayer) {
        self.default_on_closed(player);
    }

    fn quick_move(&mut self, player: &dyn InventoryPlayer, slot_index: i32) -> ItemStack {
        let mut clicked = ItemStack::EMPTY.clone();
        let slot = self.get_behaviour().slots.get(slot_index as usize).cloned();

        if let Some(slot) = slot {
            if !slot.has_stack() {
                return clicked;
            }

            let mut stack = slot.get_stack();
            clicked = stack.clone();

            if slot_index >= 5 {
                if is_fuel(&clicked) {
                    if self.insert_item(&mut stack, 4, 5, false)
                        || (is_ingredient(&clicked) && !self.insert_item(&mut stack, 3, 4, false))
                    {
                        // Unlike the arms below this one returns after a successful
                        // move, so the source slot has to be written back here.
                        if stack.is_empty() {
                            slot.set_stack(ItemStack::EMPTY.clone());
                        } else {
                            slot.set_stack(stack.clone());
                        }
                        return ItemStack::EMPTY.clone();
                    }
                } else if is_ingredient(&clicked) {
                    if !self.insert_item(&mut stack, 3, 4, false) {
                        return ItemStack::EMPTY.clone();
                    }
                } else if is_potion_input(&clicked) {
                    if !self.insert_item(&mut stack, 0, 3, false) {
                        return ItemStack::EMPTY.clone();
                    }
                } else if (5..32).contains(&slot_index) {
                    if !self.insert_item(&mut stack, 32, 41, false) {
                        return ItemStack::EMPTY.clone();
                    }
                } else if (32..41).contains(&slot_index) {
                    if !self.insert_item(&mut stack, 5, 32, false) {
                        return ItemStack::EMPTY.clone();
                    }
                } else if !self.insert_item(&mut stack, 5, 41, false) {
                    return ItemStack::EMPTY.clone();
                }
            } else {
                if !self.insert_item(&mut stack, 5, 41, true) {
                    return ItemStack::EMPTY.clone();
                }

                slot.on_quick_move_crafted(stack.clone(), clicked.clone());
            }

            if stack.is_empty() {
                slot.set_stack(ItemStack::EMPTY.clone());
            } else {
                slot.set_stack(stack.clone());
            }

            if stack.item_count == clicked.item_count {
                return ItemStack::EMPTY.clone();
            }

            slot.on_take_item(player, &clicked);
        }

        clicked
    }
}

pub struct BrewingPotionSlot {
    inventory: Arc<dyn Inventory>,
    index: usize,
    id: AtomicU8,
}

impl BrewingPotionSlot {
    #[must_use]
    pub fn new(inventory: Arc<dyn Inventory>, index: usize) -> Self {
        Self {
            inventory,
            index,
            id: AtomicU8::new(0),
        }
    }
}

impl Slot for BrewingPotionSlot {
    fn get_inventory(&self) -> Arc<dyn Inventory> {
        self.inventory.clone()
    }

    fn get_index(&self) -> usize {
        self.index
    }

    fn set_id(&self, id: usize) {
        self.id.store(id as u8, Ordering::Relaxed);
    }

    fn can_insert(&self, stack: &ItemStack) -> bool {
        is_potion_input(stack)
    }

    fn get_max_item_count(&self) -> u8 {
        1
    }

    fn get_max_item_count_for_stack(&self, _stack: &ItemStack) -> u8 {
        1
    }

    fn get_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn get_cloned_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn has_stack(&self) -> bool {
        !self.inventory.get_stack(self.index).is_empty()
    }

    fn set_stack(&self, stack: ItemStack) {
        self.inventory.set_stack(self.index, stack);
    }

    fn set_stack_prev(&self, _stack: ItemStack, _previous_stack: ItemStack) {}

    fn mark_dirty(&self) {
        self.inventory.mark_dirty();
    }

    fn on_take_item(&self, player: &dyn InventoryPlayer, stack: &ItemStack) {
        if stack.get_data_component::<PotionContentsImpl>().is_some() {
            player.on_brewed_potion(stack);
        }
        self.mark_dirty();
    }
}

pub struct BrewingIngredientSlot {
    inventory: Arc<dyn Inventory>,
    index: usize,
    id: AtomicU8,
}

impl BrewingIngredientSlot {
    #[must_use]
    pub fn new(inventory: Arc<dyn Inventory>, index: usize) -> Self {
        Self {
            inventory,
            index,
            id: AtomicU8::new(0),
        }
    }
}

impl Slot for BrewingIngredientSlot {
    fn get_inventory(&self) -> Arc<dyn Inventory> {
        self.inventory.clone()
    }

    fn get_index(&self) -> usize {
        self.index
    }

    fn set_id(&self, id: usize) {
        self.id.store(id as u8, Ordering::Relaxed);
    }

    fn can_insert(&self, stack: &ItemStack) -> bool {
        is_ingredient(stack)
    }

    fn get_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn get_cloned_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn has_stack(&self) -> bool {
        !self.inventory.get_stack(self.index).is_empty()
    }

    fn set_stack(&self, stack: ItemStack) {
        self.inventory.set_stack(self.index, stack);
    }

    fn set_stack_prev(&self, _stack: ItemStack, _previous_stack: ItemStack) {}

    fn mark_dirty(&self) {
        self.inventory.mark_dirty();
    }
}

pub struct BrewingFuelSlot {
    inventory: Arc<dyn Inventory>,
    index: usize,
    id: AtomicU8,
}

impl BrewingFuelSlot {
    #[must_use]
    pub fn new(inventory: Arc<dyn Inventory>, index: usize) -> Self {
        Self {
            inventory,
            index,
            id: AtomicU8::new(0),
        }
    }
}

impl Slot for BrewingFuelSlot {
    fn get_inventory(&self) -> Arc<dyn Inventory> {
        self.inventory.clone()
    }

    fn get_index(&self) -> usize {
        self.index
    }

    fn set_id(&self, id: usize) {
        self.id.store(id as u8, Ordering::Relaxed);
    }

    fn can_insert(&self, stack: &ItemStack) -> bool {
        is_fuel(stack)
    }

    fn get_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn get_cloned_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn has_stack(&self) -> bool {
        !self.inventory.get_stack(self.index).is_empty()
    }

    fn set_stack(&self, stack: ItemStack) {
        self.inventory.set_stack(self.index, stack);
    }

    fn set_stack_prev(&self, _stack: ItemStack, _previous_stack: ItemStack) {}

    fn mark_dirty(&self) {
        self.inventory.mark_dirty();
    }
}

pub fn create_brewing(
    sync_id: u8,
    player_inventory: &Arc<PlayerInventory>,
    inventory: Arc<dyn Inventory>,
    property_delegate: &Arc<dyn PropertyDelegate>,
) -> Option<BrewingScreenHandler> {
    let handler =
        BrewingScreenHandler::new(sync_id, player_inventory, inventory, property_delegate);
    Some(handler)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_data::item::Item;
    use pumpkin_data::potion::Potion;
    use pumpkin_protocol::codec::recipe::{OwnedRecipeIngredient, OwnedRecipeResult};

    fn potion(potion: &Potion) -> ItemStack {
        let mut stack = ItemStack::new(1, &Item::POTION);
        stack.set_data_component(PotionContentsImpl {
            potion_id: Some(i32::from(potion.id)),
            custom_color: Some(5),
            custom_effects: Vec::new(),
            custom_name: None,
        });
        stack
    }

    #[test]
    fn brewing_makes_a_new_potion() {
        let wart = ItemStack::new(1, &Item::NETHER_WART);
        let vanilla = StationRecipes::default();
        let brewed = brew_with(&vanilla, &potion(&Potion::WATER), &wart).unwrap();
        let contents = brewed.get_data_component::<PotionContentsImpl>().unwrap();
        assert_eq!(contents.potion_id, Some(i32::from(Potion::AWKWARD.id)));
        assert_eq!(contents.custom_color, None);
        assert!(brew_with(&vanilla, &potion(&Potion::AWKWARD), &wart).is_none());
    }

    #[test]
    fn datapack_brewing_takes_any_ingredient() {
        let recipe = |potions: Option<Vec<String>>| {
            StationRecipes::new(
                &[DynamicRecipe::Brewing(OwnedBrewingRecipe {
                    recipe_id: "test:brew".into(),
                    input: OwnedRecipeIngredient::OneOf(vec![
                        "minecraft:potion".into(),
                        "minecraft:glass_bottle".into(),
                    ]),
                    input_potions: potions,
                    reagent: OwnedRecipeIngredient::Simple("minecraft:dirt".into()),
                    reagent_potions: None,
                    output: OwnedRecipeResult {
                        item_id: "minecraft:stick".into(),
                        count: 1,
                        stack: None,
                    },
                })],
                0,
            )
        };
        let dirt = ItemStack::new(1, &Item::DIRT);
        let bottle = ItemStack::new(1, &Item::GLASS_BOTTLE);
        let any = recipe(None);
        assert_eq!(
            brew_with(&any, &bottle, &dirt).unwrap().item.id,
            Item::STICK.id
        );
        let water = recipe(Some(vec!["minecraft:water".into()]));
        assert!(brew_with(&water, &bottle, &dirt).is_none());
        assert!(brew_with(&water, &potion(&Potion::WATER), &dirt).is_some());
        assert!(brew_with(&water, &potion(&Potion::AWKWARD), &dirt).is_none());
    }
}
