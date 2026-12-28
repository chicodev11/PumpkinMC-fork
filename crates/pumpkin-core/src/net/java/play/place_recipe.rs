#[allow(clippy::wildcard_imports)]
use super::*;
use crate::net::java::recipe_helper::{GenericIngredient, StackedContents, recipe_grid_slots};
use crate::server::recipe::DynamicRecipe;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::recipes::{
    CookingRecipeType, CraftingRecipeTypes, RECIPES_COOKING, RECIPES_CRAFTING,
    SpecialCraftingRecipe,
};
use pumpkin_data::screen::WindowType;
use pumpkin_inventory::crafting::crafting_inventory::CraftingInventory;
use pumpkin_inventory::crafting::crafting_screen_handler::crafting_recipe_matches;
use pumpkin_inventory::crafting::recipe_provider::{GenericRecipe, RecipeProvider};
use pumpkin_inventory::inventory::Inventory;
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_protocol::codec::recipe::{OwnedCookingRecipeType, OwnedCraftingRecipe};
use pumpkin_protocol::java::client::play::{CPlaceGhostRecipeDisplay, RecipeBookDisplay};

/// Vanilla `PlacementInfo`: a recipe's ingredients and which of them each slot takes.
#[derive(Default)]
struct Placement<'a> {
    ingredients: Vec<GenericIngredient<'a>>,
    slots: Vec<Option<usize>>,
    /// The size of a shaped recipe. Others fill the grid from the start.
    shape: Option<(usize, usize)>,
    /// The recipe, for a crafting grid.
    crafting: Option<GenericRecipe<'a>>,
}

impl<'a> Placement<'a> {
    fn push(&mut self, ingredient: Option<GenericIngredient<'a>>) {
        self.slots.push(ingredient.map(|ingredient| {
            self.ingredients.push(ingredient);
            self.ingredients.len() - 1
        }));
    }

    fn of(
        display: RecipeBookDisplay,
        dynamic_recipes: &'a [DynamicRecipe],
        cooking_menu: bool,
    ) -> Option<Self> {
        let mut placement = Self::default();
        match (display, cooking_menu) {
            (RecipeBookDisplay::Cooking(index), true) => {
                let (CookingRecipeType::Smelting(recipe)
                | CookingRecipeType::Blasting(recipe)
                | CookingRecipeType::Smoking(recipe)
                | CookingRecipeType::CampfireCooking(recipe)) = &RECIPES_COOKING[index];
                placement.push(Some(GenericIngredient::Vanilla(&recipe.ingredient)));
            }
            (
                RecipeBookDisplay::Crafting(index) | RecipeBookDisplay::Transmute { index, .. },
                false,
            ) => {
                let recipe = &RECIPES_CRAFTING[index];
                placement.crafting = Some(GenericRecipe::Vanilla(recipe));
                placement.push_crafting(recipe)?;
            }
            (
                RecipeBookDisplay::Dynamic(index)
                | RecipeBookDisplay::DynamicTransmute { index, .. },
                _,
            ) => match (dynamic_recipes.get(index)?, cooking_menu) {
                (
                    DynamicRecipe::Cooking(
                        OwnedCookingRecipeType::Smelting(recipe)
                        | OwnedCookingRecipeType::Blasting(recipe)
                        | OwnedCookingRecipeType::Smoking(recipe)
                        | OwnedCookingRecipeType::CampfireCooking(recipe),
                    ),
                    true,
                ) => placement.push(Some(GenericIngredient::Dynamic(&recipe.ingredient))),
                (DynamicRecipe::Crafting(recipe), false) => {
                    placement.crafting = Some(GenericRecipe::Dynamic(recipe));
                    placement.push_dynamic_crafting(recipe);
                }
                _ => return None,
            },
            _ => return None,
        }
        // Vanilla `isImpossibleToPlace`.
        let possible = !placement.slots.is_empty()
            && !placement
                .ingredients
                .iter()
                .any(GenericIngredient::is_empty);
        possible.then_some(placement)
    }

    fn push_crafting(&mut self, recipe: &'a CraftingRecipeTypes) -> Option<()> {
        match recipe {
            CraftingRecipeTypes::CraftingShaped { pattern, key, .. } => {
                self.shape = Some((pattern.first().map_or(0, |row| row.len()), pattern.len()));
                for symbol in pattern.iter().flat_map(|row| row.chars()) {
                    self.push(
                        key.iter()
                            .find(|(k, _)| symbol != ' ' && *k == symbol)
                            .map(|(_, ingredient)| GenericIngredient::Vanilla(ingredient)),
                    );
                }
            }
            CraftingRecipeTypes::CraftingShapeless { ingredients, .. } => {
                for ingredient in *ingredients {
                    self.push(Some(GenericIngredient::Vanilla(ingredient)));
                }
            }
            // Vanilla `TransmuteRecipe`: the input, then the most material it takes.
            CraftingRecipeTypes::CraftingTransmute {
                input,
                material,
                material_count,
                ..
            } => {
                self.push(Some(GenericIngredient::Vanilla(input)));
                for _ in 0..material_count.1 {
                    self.push(Some(GenericIngredient::Vanilla(material)));
                }
            }
            CraftingRecipeTypes::CraftingSpecial(SpecialCraftingRecipe::Dye {
                target,
                dye,
                ..
            }) => {
                self.push(Some(GenericIngredient::Vanilla(target)));
                self.push(Some(GenericIngredient::Vanilla(dye)));
            }
            // Vanilla `ImbueRecipe`: `source` in the middle of the 3x3 grid.
            CraftingRecipeTypes::CraftingSpecial(SpecialCraftingRecipe::Imbue {
                source,
                material,
                ..
            }) => {
                for slot in 0..9 {
                    self.push(Some(GenericIngredient::Vanilla(if slot == 4 {
                        source
                    } else {
                        material
                    })));
                }
            }
            // Vanilla `CustomRecipe`: not placeable.
            CraftingRecipeTypes::CraftingDecoratedPot { .. }
            | CraftingRecipeTypes::CraftingSpecial(_) => return None,
        }
        Some(())
    }

    fn push_dynamic_crafting(&mut self, recipe: &'a OwnedCraftingRecipe) {
        match recipe {
            OwnedCraftingRecipe::Shaped { pattern, key, .. } => {
                self.shape = Some((pattern.first().map_or(0, String::len), pattern.len()));
                for symbol in pattern.iter().flat_map(|row| row.chars()) {
                    self.push(
                        key.iter()
                            .find(|(k, _)| symbol != ' ' && *k == symbol)
                            .map(|(_, ingredient)| GenericIngredient::Dynamic(ingredient)),
                    );
                }
            }
            OwnedCraftingRecipe::Shapeless { ingredients, .. } => {
                for ingredient in ingredients {
                    self.push(Some(GenericIngredient::Dynamic(ingredient)));
                }
            }
        }
    }
}

/// Vanilla `ServerPlaceRecipe`.
struct RecipePlacer<'a> {
    player: &'a Arc<Player>,
    menu: Arc<dyn Inventory>,
    /// The grid's width and height.
    grid: (usize, usize),
    /// The slots emptied first: the grid, or a furnace's ingredient and result.
    slots_to_clear: Vec<usize>,
    cooking: bool,
    use_max_items: bool,
}

impl RecipePlacer<'_> {
    /// Returns whether the client should show the ghost recipe.
    fn place(&self, placement: &Placement<'_>) -> bool {
        if !self.player.is_creative() && !self.can_clear_grid() {
            return false;
        }

        let ingredients = &placement.ingredients;
        let mut available = StackedContents::new(ingredients.len());
        for slot in 0..PlayerInventory::MAIN_SIZE {
            available.account(ingredients, &self.player.inventory.get_slot(slot), false);
        }
        // A furnace counts everything it holds, whatever its state.
        for slot in 0..self.menu.size() {
            available.account(ingredients, &self.menu.get_stack(slot), self.cooking);
        }

        if available.try_pick(1).is_none() {
            self.clear_grid();
            return true;
        }
        self.place_available(placement, &available);
        false
    }

    const fn grid_slots(&self) -> std::ops::Range<usize> {
        0..self.grid.0 * self.grid.1
    }

    fn recipe_matches(&self, placement: &Placement<'_>) -> bool {
        placement.crafting.map_or_else(
            || {
                let input = self.menu.get_stack(0);
                !input.is_empty() && placement.ingredients[0].match_stack(&input)
            },
            |recipe| {
                self.menu
                    .as_any()
                    .downcast_ref::<CraftingInventory>()
                    .is_some_and(|grid| crafting_recipe_matches(recipe, grid))
            },
        )
    }

    fn place_available(&self, placement: &Placement<'_>, available: &StackedContents) {
        let already_placed = self.recipe_matches(placement);
        let biggest = available.biggest_craftable();
        let placed_stacks: Vec<ItemStack> = self
            .grid_slots()
            .map(|slot| self.menu.get_stack(slot))
            .filter(|stack| !stack.is_empty())
            .collect();
        if already_placed
            && placed_stacks.iter().any(|stack| {
                biggest.min(i32::from(stack.get_max_stack_size())) < i32::from(stack.item_count) + 1
            })
        {
            return;
        }

        let wanted = if self.use_max_items {
            biggest
        } else if already_placed {
            placed_stacks
                .iter()
                .map(|stack| i32::from(stack.item_count) + 1)
                .min()
                .unwrap_or(i32::MAX)
        } else {
            1
        };
        let Some(mut kinds) = available.try_pick(wanted) else {
            return;
        };
        let amount = kinds
            .iter()
            .map(|kind| {
                let item = available.stack(*kind).item;
                i32::from(ItemStack::new(1, item).get_max_stack_size())
            })
            .fold(wanted, i32::min);
        if amount != wanted {
            let Some(adjusted) = available.try_pick(amount) else {
                return;
            };
            kinds = adjusted;
        }

        self.clear_grid();
        let slots = recipe_grid_slots(
            self.grid,
            placement.shape.unwrap_or(self.grid),
            placement.slots.len(),
        );
        for (grid_slot, ingredient) in slots.into_iter().zip(&placement.slots) {
            let Some(ingredient) = *ingredient else {
                continue;
            };
            let kind = available.stack(kinds[ingredient]);
            let mut remaining = amount;
            while remaining > 0 {
                let Some(moved) = self.move_item_to_grid(
                    grid_slot,
                    kind,
                    &placement.ingredients[ingredient],
                    remaining,
                ) else {
                    break;
                };
                remaining -= moved;
            }
        }
        self.menu.mark_dirty();
    }

    /// Moves up to `count` items from the first fitting inventory slot, or `None` without one.
    fn move_item_to_grid(
        &self,
        grid_slot: usize,
        kind: &ItemStack,
        ingredient: &GenericIngredient<'_>,
        count: i32,
    ) -> Option<i32> {
        let mut placed = self.menu.get_stack(grid_slot);
        let inventory = &self.player.inventory;
        let (slot, mut stack) = (0..PlayerInventory::MAIN_SIZE)
            .map(|slot| (slot, inventory.get_slot(slot)))
            .find(|(_, stack)| {
                !stack.is_empty()
                    && stack.item.id == kind.item.id
                    && ingredient.takes(stack)
                    && (placed.is_empty() || placed.are_items_and_components_equal(stack))
            })?;
        let taken = stack.split(u8::try_from(count).unwrap_or(u8::MAX).min(stack.item_count));
        inventory.set_slot(slot, stack);
        let moved = i32::from(taken.item_count);
        if placed.is_empty() {
            placed = taken;
        } else {
            placed.increment(taken.item_count);
        }
        self.menu.set_stack(grid_slot, placed);
        Some(moved)
    }

    /// Gives the placed items back to the player.
    fn clear_grid(&self) {
        for slot in &self.slots_to_clear {
            let stack = self.menu.remove_stack(*slot);
            if !stack.is_empty() {
                self.player
                    .inventory
                    .offer(stack, false, self.player.as_ref());
            }
        }
        self.menu.mark_dirty();
    }

    /// Vanilla `testClearGrid`: whether the placed items fit back into the inventory.
    fn can_clear_grid(&self) -> bool {
        let inventory = &self.player.inventory;
        let free_slots = (0..PlayerInventory::MAIN_SIZE)
            .filter(|slot| inventory.get_slot(*slot).is_empty())
            .count();
        let mut new_stacks: Vec<ItemStack> = Vec::new();
        for slot in self.grid_slots() {
            let stack = self.menu.get_stack(slot);
            if stack.is_empty() || inventory.get_occupied_slot_with_room_for_stack(&stack) != -1 {
                continue;
            }
            let room = new_stacks.iter_mut().find(|other| {
                other.item.id == stack.item.id
                    && u16::from(other.item_count) + u16::from(stack.item_count)
                        <= u16::from(other.get_max_stack_size())
            });
            if let Some(other) = room {
                other.increment(stack.item_count);
            } else if new_stacks.len() >= free_slots {
                return false;
            } else {
                new_stacks.push(stack);
            }
        }
        true
    }
}

impl JavaClient {
    pub fn handle_place_recipe(
        &self,
        server: &Arc<Server>,
        player: &Arc<Player>,
        packet: &SPlaceRecipe,
    ) {
        player.update_last_action_time();
        if player.is_spectator() {
            return;
        }
        let use_max = packet.use_max_items;
        let screen_handler = player
            .current_screen_handler
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let (window_id, window_type) = {
            let handler = screen_handler
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if handler.sync_id() as i8 != packet.container_id {
                return;
            }
            if !handler.can_use(player.as_ref()) || !player.is_open_container_still_valid() {
                debug!(
                    "Player {} interacted with invalid menu",
                    player.gameprofile.name
                );
                return;
            }
            (handler.sync_id(), handler.window_type())
        };

        // Vanilla `handlePlaceRecipe` only places recipes the player knows.
        if !player.knows_recipe_display(server, packet.recipe_display_id.0) {
            return;
        }

        let mut click_event = crate::plugin::api::events::player::player_recipe_book_click::PlayerRecipeBookClickEvent::new(
            player.clone(),
            format!("display_{}", packet.recipe_display_id.0),
            use_max,
        );
        server
            .plugin_manager
            .fire_blocking(server, &mut click_event);
        if click_event.cancelled {
            return;
        }

        // The recipe behind the display (vanilla `getRecipeFromDisplay`).
        let book_index = server.recipe_manager.book_index();
        let Some(display) = book_index.display(packet.recipe_display_id.0) else {
            return;
        };
        let dynamic_recipes = server.recipe_manager.get_dynamic_recipes();

        // The menus with a recipe book (vanilla `RecipeBookMenu`).
        let (first_slot, grid, slots_to_clear, cooking) = match window_type {
            Some(WindowType::Crafting) => (1, (3, 3), (0..9).collect(), false),
            None => (1, (2, 2), (0..4).collect(), false),
            Some(WindowType::Furnace | WindowType::BlastFurnace | WindowType::Smoker) => {
                (0, (1, 1), vec![0, 2], true)
            }
            _ => return,
        };
        let Some(placement) = Placement::of(display, &dynamic_recipes, cooking) else {
            return;
        };
        let menu = screen_handler
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_behaviour()
            .slots[first_slot]
            .get_inventory();

        let show_ghost = RecipePlacer {
            player,
            menu,
            grid,
            slots_to_clear,
            cooking,
            use_max_items: use_max,
        }
        .place(&placement);

        if show_ghost {
            self.try_send_packet(&CPlaceGhostRecipeDisplay {
                window_id,
                display,
                dynamic_recipes: &dynamic_recipes,
                recipe_id: book_index
                    .recipe_for_display(packet.recipe_display_id.0)
                    .unwrap_or_default(),
            });
        }

        screen_handler
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send_content_updates();
    }
}
