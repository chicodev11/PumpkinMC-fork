//! Cooking recipe lookup for furnaces, blast furnaces, smokers and campfires.
//!
//! Plugins' recipes come first, like on Paper (so an exact ingredient for a custom item wins over
//! the vanilla recipe for its base item), then datapacks' and vanilla's in vanilla's order.
use std::sync::{Arc, RwLock};

use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::recipes::{CookingRecipeKind, CookingRecipeType, RECIPES_COOKING};
use pumpkin_protocol::codec::recipe::{
    DynamicRecipe, OwnedCookingRecipe, OwnedCookingRecipeType, recipe_order,
};
use rustc_hash::FxHashSet;

/// The cooking and brewing recipes of plugins and datapacks.
#[derive(Default)]
pub struct StationRecipes {
    /// With whether a plugin added them; plugins' come first, then vanilla's order.
    pub(crate) recipes: Vec<(bool, DynamicRecipe)>,
    /// Every added recipe id: the vanilla recipe with that id is gone.
    replaced: FxHashSet<String>,
}

impl StationRecipes {
    /// `dynamic` holds the `plugin_recipes` recipes of plugins first.
    #[must_use]
    pub fn new(dynamic: &[DynamicRecipe], plugin_recipes: usize) -> Self {
        Self {
            recipes: dynamic
                .iter()
                .enumerate()
                .filter(|(_, recipe)| {
                    matches!(
                        recipe,
                        DynamicRecipe::Cooking(_) | DynamicRecipe::Brewing(_)
                    )
                })
                .map(|(index, recipe)| (index < plugin_recipes, recipe.clone()))
                .collect(),
            replaced: dynamic
                .iter()
                .filter(|recipe| !matches!(recipe, DynamicRecipe::SpecialCrafting(_)))
                .filter_map(|recipe| recipe.recipe_id().map(str::to_string))
                .collect(),
        }
    }

    pub(crate) fn has_vanilla(&self, id: &str) -> bool {
        !self.replaced.contains(id)
    }
}

/// Kept here so block entities and menus without server access can find them.
static STATION_RECIPES: RwLock<Option<Arc<StationRecipes>>> = RwLock::new(None);

/// Replaces the plugin and datapack recipes (the recipe manager calls this whenever its recipes
/// change).
pub fn set_station_recipes(recipes: StationRecipes) {
    *STATION_RECIPES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(recipes));
}

pub(crate) fn station_recipes() -> Arc<StationRecipes> {
    STATION_RECIPES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

/// A cooking recipe found for an input.
#[derive(Clone)]
pub struct CookingMatch {
    pub recipe_id: String,
    pub cooking_time: i32,
    pub experience: f32,
    /// The output, with its components.
    pub result: ItemStack,
}

const fn dynamic_of_kind<'a>(
    recipe: &'a DynamicRecipe,
    kind: &CookingRecipeKind,
) -> Option<&'a OwnedCookingRecipe> {
    let DynamicRecipe::Cooking(recipe) = recipe else {
        return None;
    };
    match (recipe, kind) {
        (OwnedCookingRecipeType::Smelting(r), CookingRecipeKind::Smelting)
        | (OwnedCookingRecipeType::Blasting(r), CookingRecipeKind::Blasting)
        | (OwnedCookingRecipeType::Smoking(r), CookingRecipeKind::Smoking)
        | (OwnedCookingRecipeType::CampfireCooking(r), CookingRecipeKind::CampfireCooking) => {
            Some(r)
        }
        _ => None,
    }
}

const fn vanilla_of_kind<'a>(
    recipe: &'a CookingRecipeType,
    kind: &CookingRecipeKind,
) -> Option<&'a pumpkin_data::recipes::CookingRecipe> {
    match (recipe, kind) {
        (CookingRecipeType::Smelting(r), CookingRecipeKind::Smelting)
        | (CookingRecipeType::Blasting(r), CookingRecipeKind::Blasting)
        | (CookingRecipeType::Smoking(r), CookingRecipeKind::Smoking)
        | (CookingRecipeType::CampfireCooking(r), CookingRecipeKind::CampfireCooking) => Some(r),
        _ => None,
    }
}

/// The recipe that cooks `input` in a station of `kind`, if any.
#[must_use]
#[allow(
    clippy::needless_pass_by_value,
    reason = "kinds are passed as constants"
)]
pub fn find_cooking_recipe(input: &ItemStack, kind: CookingRecipeKind) -> Option<CookingMatch> {
    if input.is_empty() {
        return None;
    }
    // A custom item's own recipe wins over one it only fits as a stand-in for another item.
    let substitutes = pumpkin_data::custom_item::recipe_substitutes(input);
    let recipes = station_recipes();
    find_cooking_recipe_for(&recipes, input, &substitutes.own(), &kind).or_else(|| {
        (!substitutes.items.is_empty())
            .then(|| find_cooking_recipe_for(&recipes, input, &substitutes, &kind))
            .flatten()
    })
}

fn find_cooking_recipe_for(
    recipes: &StationRecipes,
    input: &ItemStack,
    substitutes: &pumpkin_data::custom_item::RecipeSubstitutes,
    kind: &CookingRecipeKind,
) -> Option<CookingMatch> {
    let vanilla = RECIPES_COOKING
        .iter()
        .filter_map(|recipe| vanilla_of_kind(recipe, kind))
        .find(|recipe| {
            recipe.ingredient.match_item_or(input.item, substitutes)
                && recipes.has_vanilla(recipe.recipe_id)
        });
    let dynamic = recipes.recipes.iter().find_map(|(plugin, recipe)| {
        let recipe = dynamic_of_kind(recipe, kind)?;
        recipe
            .ingredient
            .match_stack_or(input, substitutes)
            .then_some((*plugin, recipe))
    });
    if let Some((plugin, recipe)) = dynamic
        && vanilla.is_none_or(|vanilla| {
            plugin || recipe_order(&recipe.recipe_id) < recipe_order(vanilla.recipe_id)
        })
    {
        let result = recipe.result.to_stack();
        if !result.is_empty() {
            return Some(CookingMatch {
                recipe_id: recipe.recipe_id.clone(),
                cooking_time: recipe.cooking_time,
                experience: recipe.experience,
                result,
            });
        }
    }
    let recipe = vanilla?;
    let item = Item::from_registry_key(
        recipe
            .result
            .id
            .strip_prefix("minecraft:")
            .unwrap_or(recipe.result.id),
    )?;
    let mut result = ItemStack::new(recipe.result.count, item);
    for (component, value) in recipe.result.components {
        result.apply_component(*component, Some(value.clone_dyn()));
    }
    Some(CookingMatch {
        recipe_id: recipe.recipe_id.to_string(),
        cooking_time: recipe.cookingtime,
        experience: recipe.experience,
        result,
    })
}

/// Whether any recipe of `kind` takes `item` (by item, as clients see ingredients).
#[must_use]
#[allow(
    clippy::needless_pass_by_value,
    reason = "kinds are passed as constants"
)]
pub fn is_cooking_input(item: &Item, kind: CookingRecipeKind) -> bool {
    let recipes = station_recipes();
    recipes
        .recipes
        .iter()
        .filter_map(|(_, recipe)| dynamic_of_kind(recipe, &kind))
        .any(|recipe| recipe.ingredient.match_item(item))
        || RECIPES_COOKING
            .iter()
            .filter_map(|recipe| vanilla_of_kind(recipe, &kind))
            .any(|recipe| {
                recipe.ingredient.match_item(item) && recipes.has_vanilla(recipe.recipe_id)
            })
}

/// The experience a cooking recipe gives per item, for furnaces paying out stored experience.
#[must_use]
pub fn cooking_recipe_experience(recipe_id: &str) -> Option<f32> {
    let recipes = station_recipes();
    let dynamic = recipes.recipes.iter().find_map(|(_, recipe)| match recipe {
        DynamicRecipe::Cooking(
            OwnedCookingRecipeType::Smelting(r)
            | OwnedCookingRecipeType::Blasting(r)
            | OwnedCookingRecipeType::Smoking(r)
            | OwnedCookingRecipeType::CampfireCooking(r),
        ) => (r.recipe_id == recipe_id).then_some(r.experience),
        _ => None,
    });
    dynamic.or_else(|| {
        recipes
            .has_vanilla(recipe_id)
            .then(|| pumpkin_data::recipes::get_recipe_experience(recipe_id))
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::{StationRecipes, find_cooking_recipe, find_cooking_recipe_for};
    use pumpkin_data::item::Item;
    use pumpkin_data::item_stack::ItemStack;
    use pumpkin_data::recipes::CookingRecipeKind;
    use pumpkin_data::recipes::RecipeCategoryTypes;
    use pumpkin_protocol::codec::recipe::{
        DynamicRecipe, OwnedCookingRecipe, OwnedCookingRecipeType, OwnedRecipeIngredient,
        OwnedRecipeResult,
    };

    fn raw_iron_to_gold(id: &str) -> DynamicRecipe {
        DynamicRecipe::Cooking(OwnedCookingRecipeType::Smelting(OwnedCookingRecipe {
            recipe_id: id.into(),
            category: RecipeCategoryTypes::Misc,
            group: None,
            show_notification: true,
            ingredient: OwnedRecipeIngredient::Simple("minecraft:raw_iron".into()),
            cooking_time: 50,
            experience: 2.0,
            result: OwnedRecipeResult {
                item_id: "minecraft:gold_ingot".into(),
                count: 1,
                stack: None,
            },
        }))
    }

    fn smelted(dynamic: &[DynamicRecipe], plugin_recipes: usize) -> Option<u16> {
        let raw_iron = ItemStack::new(1, &Item::RAW_IRON);
        find_cooking_recipe_for(
            &StationRecipes::new(dynamic, plugin_recipes),
            &raw_iron,
            &pumpkin_data::custom_item::recipe_substitutes(&raw_iron).own(),
            &CookingRecipeKind::Smelting,
        )
        .map(|found| found.result.item.id)
    }

    #[test]
    fn the_first_recipe_by_id_is_used() {
        const VANILLA: &str = "minecraft:iron_ingot_from_smelting_raw_iron";
        let raw_iron = ItemStack::new(1, &Item::RAW_IRON);
        let vanilla = find_cooking_recipe(&raw_iron, CookingRecipeKind::Smelting).unwrap();
        assert_eq!(vanilla.recipe_id, VANILLA);

        let (iron, gold) = (Some(Item::IRON_INGOT.id), Some(Item::GOLD_INGOT.id));
        assert_eq!(smelted(&[raw_iron_to_gold("test:z")], 0), iron);
        assert_eq!(smelted(&[raw_iron_to_gold("test:a")], 0), gold);
        // Plugins' come first whatever their id.
        assert_eq!(smelted(&[raw_iron_to_gold("test:z")], 1), gold);
        // The same id takes vanilla's place, as does a file that is no recipe.
        assert_eq!(smelted(&[raw_iron_to_gold(VANILLA)], 0), gold);
        assert_eq!(smelted(&[DynamicRecipe::Removed(VANILLA.into())], 0), None);
    }
}
