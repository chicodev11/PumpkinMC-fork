use pumpkin_protocol::codec::recipe::{DynamicRecipe, recipe_order};

pub trait RecipeProvider: Send + Sync {
    /// The plugins' recipes ([`Self::plugin_recipe_count`] of them), then the datapacks' in
    /// vanilla's order.
    fn get_dynamic_recipes(&self) -> Vec<DynamicRecipe>;

    fn plugin_recipe_count(&self) -> usize {
        0
    }

    /// The scale of a map, or none when there is no such map.
    fn map_scale(&self, _map_id: i32) -> Option<i8> {
        None
    }

    /// Vanilla `RecipeCraftingHolder.setRecipeUsed(ServerPlayer, recipe)`: whether the crafter
    /// may use this recipe. A player's provider refuses recipes they do not know while the
    /// `limited_crafting` game rule is on.
    fn can_craft(&self, _recipe_id: Option<&str>, _special: bool) -> bool {
        true
    }

    /// Bukkit `PrepareItemCraftEvent`: the result shown for the grid `matrix` (row by row),
    /// matched by `recipe_id` (none when no recipe matched). A player's provider lets plugins
    /// replace or clear it.
    fn prepare_result(
        &self,
        _matrix: &[pumpkin_data::item_stack::ItemStack],
        _recipe_id: Option<&str>,
        result: pumpkin_data::item_stack::ItemStack,
    ) -> pumpkin_data::item_stack::ItemStack {
        result
    }
}

#[derive(Clone, Copy)]
pub enum GenericRecipe<'a> {
    Vanilla(&'a pumpkin_data::recipes::CraftingRecipeTypes),
    Dynamic(&'a pumpkin_protocol::codec::recipe::OwnedCraftingRecipe),
}

#[derive(Clone, Copy)]
pub enum IngredientRef<'a> {
    Vanilla(&'a pumpkin_data::recipes::RecipeIngredientTypes),
    Dynamic(&'a pumpkin_protocol::codec::recipe::OwnedRecipeIngredient),
}

impl IngredientRef<'_> {
    #[must_use]
    pub fn match_item(&self, item: &pumpkin_data::item::Item) -> bool {
        match self {
            Self::Vanilla(v) => v.match_item(item),
            Self::Dynamic(d) => d.match_item(item),
        }
    }
}

/// Whether the datapack or plugin recipe at `index` is used before the vanilla recipe
/// `vanilla_id` when both match: plugins' always (like Paper), datapacks' by vanilla's order.
#[must_use]
pub fn comes_before_vanilla(
    index: usize,
    recipe_id: Option<&str>,
    plugin_recipes: usize,
    vanilla_id: &str,
) -> bool {
    index < plugin_recipes || recipe_order(recipe_id.unwrap_or_default()) < recipe_order(vanilla_id)
}
