use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::recipes::RecipeIngredientTypes;
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_protocol::codec::recipe::OwnedRecipeIngredient;
use pumpkin_protocol::java::client::play::{owned_ingredient_items, vanilla_ingredient_items};

#[derive(Clone, Copy)]
pub enum GenericIngredient<'a> {
    Vanilla(&'a RecipeIngredientTypes),
    Dynamic(&'a OwnedRecipeIngredient),
}

impl GenericIngredient<'_> {
    /// Vanilla `Ingredient.test`; a plugin's exact ingredient also compares components.
    #[must_use]
    pub fn match_stack(&self, stack: &ItemStack) -> bool {
        match self {
            Self::Vanilla(v) => v.match_stack(stack),
            Self::Dynamic(d) => d.match_stack(stack),
        }
    }

    /// Vanilla `Ingredient.isEmpty`: no item fits, such as an empty tag.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Vanilla(v) => vanilla_ingredient_items(v).is_empty(),
            Self::Dynamic(d) => owned_ingredient_items(d).is_empty(),
        }
    }

    /// Whether the recipe book may take `stack` for this ingredient. Plugin items named by the
    /// recipe itself count although they are renamed or enchanted.
    #[must_use]
    pub fn takes(&self, stack: &ItemStack) -> bool {
        let names_the_stack = matches!(
            self,
            Self::Dynamic(OwnedRecipeIngredient::Exact(_) | OwnedRecipeIngredient::Custom(_))
        );
        (names_the_stack || PlayerInventory::is_usable_for_crafting(stack))
            && self.match_stack(stack)
    }
}

/// The items of one kind: one item, told apart further only where a plugin's ingredients do.
struct AvailableItem {
    stack: ItemStack,
    accepted_by: Vec<bool>,
    amount: i32,
}

/// Vanilla `StackedItemContents`, for one recipe's ingredients.
pub struct StackedContents {
    ingredient_count: usize,
    items: Vec<AvailableItem>,
}

impl StackedContents {
    #[must_use]
    pub const fn new(ingredient_count: usize) -> Self {
        Self {
            ingredient_count,
            items: Vec::new(),
        }
    }

    /// Vanilla `accountSimpleStack` (`any` = false) and `accountStack` (`any` = true, which
    /// also counts damaged, enchanted and renamed items).
    pub fn account(&mut self, ingredients: &[GenericIngredient<'_>], stack: &ItemStack, any: bool) {
        if stack.is_empty() {
            return;
        }
        let accepted_by: Vec<bool> = ingredients
            .iter()
            .map(|ingredient| {
                if any {
                    ingredient.match_stack(stack)
                } else {
                    ingredient.takes(stack)
                }
            })
            .collect();
        if !accepted_by.contains(&true) {
            return;
        }
        let amount = i32::from(stack.item_count.min(stack.get_max_stack_size()));
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|item| item.stack.item.id == stack.item.id && item.accepted_by == accepted_by)
        {
            item.amount += amount;
        } else {
            self.items.push(AvailableItem {
                stack: stack.clone(),
                accepted_by,
                amount,
            });
        }
    }

    /// The item of a kind `try_pick` returned.
    #[must_use]
    pub fn stack(&self, kind: usize) -> &ItemStack {
        &self.items[kind].stack
    }

    /// Vanilla `RecipePicker.tryPick`: a kind of item for every ingredient with `amount` of it
    /// each, or `None` when there are not enough.
    #[must_use]
    pub fn try_pick(&self, amount: i32) -> Option<Vec<usize>> {
        let mut left: Vec<i32> = self.items.iter().map(|item| item.amount).collect();
        // The kind of item each ingredient is assigned.
        let mut assigned: Vec<Option<usize>> = vec![None; self.ingredient_count];
        while let Some(path) = self.assignment_path(&left, &assigned, amount) {
            left[path[0].0] -= amount;
            // Every ingredient on the path moves over to the item before it.
            for (item, ingredient) in path {
                assigned[ingredient] = Some(item);
            }
        }
        assigned.into_iter().collect()
    }

    /// Vanilla `tryAssigningNewItem`: a chain of (item, ingredient) steps from an item with
    /// enough left to an ingredient without one.
    fn assignment_path(
        &self,
        left: &[i32],
        assigned: &[Option<usize>],
        amount: i32,
    ) -> Option<Vec<(usize, usize)>> {
        let mut visited_items = vec![false; self.items.len()];
        let mut visited_ingredients = vec![false; self.ingredient_count];
        for start in 0..self.items.len() {
            if left[start] < amount {
                continue;
            }
            visited_items[start] = true;
            let mut path: Vec<(usize, usize)> = Vec::new();
            let mut item = start;
            loop {
                let next = (0..self.ingredient_count).find(|ingredient| {
                    !visited_ingredients[*ingredient]
                        && self.items[item].accepted_by[*ingredient]
                        && assigned[*ingredient] != Some(item)
                });
                if let Some(ingredient) = next {
                    visited_ingredients[ingredient] = true;
                    match assigned[ingredient] {
                        None => {
                            path.push((item, ingredient));
                            return Some(path);
                        }
                        Some(holder) if !visited_items[holder] => {
                            visited_items[holder] = true;
                            path.push((item, ingredient));
                            item = holder;
                        }
                        Some(_) => {}
                    }
                } else if let Some((previous, _)) = path.pop() {
                    item = previous;
                } else {
                    break;
                }
            }
        }
        None
    }

    /// Vanilla `RecipePicker.tryPickAll`: how often the recipe can be crafted.
    #[must_use]
    pub fn biggest_craftable(&self) -> i32 {
        let upper_bound = (0..self.ingredient_count)
            .map(|ingredient| {
                self.items
                    .iter()
                    .filter(|item| item.accepted_by[ingredient])
                    .map(|item| item.amount)
                    .max()
                    .unwrap_or(0)
            })
            .min()
            .unwrap_or(0);
        let mut min = 0;
        let mut max = upper_bound + 1;
        while max - min > 1 {
            let mid = i32::midpoint(min, max);
            if self.try_pick(mid).is_some() {
                min = mid;
            } else {
                max = mid;
            }
        }
        min
    }
}

/// Vanilla `PlaceRecipeHelper.placeRecipe`: the grid slot of each recipe slot, centering
/// recipes smaller than half the grid.
#[must_use]
pub fn recipe_grid_slots(
    grid: (usize, usize),
    recipe: (usize, usize),
    recipe_slots: usize,
) -> Vec<usize> {
    let (grid_width, grid_height) = grid;
    let (recipe_width, recipe_height) = recipe;
    let mut slots = Vec::with_capacity(recipe_slots);
    let mut grid_index = 0;
    let mut y = 0;
    while y < grid_height {
        // `recipe < grid / 2.0` and `floor(grid / 2.0 - recipe / 2.0)`.
        if recipe_height * 2 < grid_height && (grid_height - recipe_height) / 2 > y {
            grid_index += grid_width;
            y += 1;
        }
        for x in 0..grid_width {
            if slots.len() == recipe_slots {
                return slots;
            }
            let start = if recipe_width * 2 < grid_width {
                (grid_width - recipe_width) / 2
            } else {
                0
            };
            if x >= start && x < start + recipe_width {
                slots.push(grid_index);
            } else if start + recipe_width == x {
                grid_index += grid_width - x;
                break;
            }
            grid_index += 1;
        }
        y += 1;
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_data::item::Item;

    const PLANKS_OR_STICK: RecipeIngredientTypes =
        RecipeIngredientTypes::OneOf(&["minecraft:oak_planks", "minecraft:stick"]);
    const STICK: RecipeIngredientTypes = RecipeIngredientTypes::Simple("minecraft:stick");

    #[test]
    fn picking_reassigns_an_item_another_ingredient_needs() {
        let ingredients = [
            GenericIngredient::Vanilla(&PLANKS_OR_STICK),
            GenericIngredient::Vanilla(&STICK),
        ];
        let mut contents = StackedContents::new(2);
        contents.account(&ingredients, &ItemStack::new(3, &Item::STICK), false);
        contents.account(&ingredients, &ItemStack::new(5, &Item::OAK_PLANKS), false);
        let picked = contents.try_pick(3).expect("both ingredients are there");
        assert_eq!(contents.stack(picked[0]).item.id, Item::OAK_PLANKS.id);
        assert_eq!(contents.stack(picked[1]).item.id, Item::STICK.id);
        assert_eq!(contents.biggest_craftable(), 3);
        assert!(contents.try_pick(4).is_none());
    }

    #[test]
    fn small_recipes_are_centered() {
        // A 1x1 recipe goes in the middle of a 3x3 grid, a 2x2 one in the corner.
        assert_eq!(recipe_grid_slots((3, 3), (1, 1), 1), [4]);
        assert_eq!(recipe_grid_slots((3, 3), (2, 2), 4), [0, 1, 3, 4]);
        assert_eq!(recipe_grid_slots((3, 3), (1, 2), 2), [1, 4]);
        assert_eq!(recipe_grid_slots((2, 2), (1, 2), 2), [0, 2]);
    }
}
