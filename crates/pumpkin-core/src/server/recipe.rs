use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use indexmap::IndexMap;
use pumpkin_data::recipes::{
    CraftingRecipeTypes, RECIPES_COOKING, RECIPES_CRAFTING, RECIPES_CRAFTING_IDS,
    RECIPES_SMITHING_TRANSFORM_IDS, RECIPES_SMITHING_TRIM_IDS, RECIPES_STONECUTTING_IDS,
    SpecialCraftingRecipe,
};
use pumpkin_protocol::codec::recipe::OwnedCraftingRecipe;

use pumpkin_inventory::crafting::recipe_provider::RecipeProvider;
pub use pumpkin_protocol::codec::recipe::DynamicRecipe;

pub struct RecipeManager {
    dynamic_recipes: RwLock<Vec<DynamicRecipe>>,
    /// Recipes plugins added at runtime, put back on top of the datapack recipes after every
    /// datapack (re)load, like Bukkit keeps plugin recipes across `/reload`.
    plugin_recipes: RwLock<Vec<DynamicRecipe>>,
    /// Set when plugins change recipes at runtime; the server tick then resends recipes to
    /// online players (vanilla only changes them on `/reload`, which resends too).
    dirty: AtomicBool,
    /// The recipe book view of all recipes, rebuilt when the recipes change.
    book_index: RwLock<Option<Arc<RecipeBookIndex>>>,
}

/// What the recipe book needs to know about one recipe.
#[derive(Debug, Clone)]
pub struct RecipeBookInfo {
    /// Vanilla `Recipe.isSpecial`: special recipes are never learned or listed.
    pub special: bool,
    /// Vanilla `Recipe.showNotification`.
    pub notification: bool,
    /// The recipe book display ids of this recipe (crafting and cooking recipes have one).
    pub displays: Vec<i32>,
}

/// Every recipe by id, with its recipe book displays.
///
/// Like vanilla `RecipeManager` with its `ServerDisplayInfo` list. Display ids count the crafting and cooking displays in the order
/// `CRecipeBookAdd` writes them: vanilla crafting, vanilla cooking, then plugin and datapack
/// crafting and cooking recipes.
#[derive(Debug, Default)]
pub struct RecipeBookIndex {
    recipes: IndexMap<String, RecipeBookInfo>,
    display_recipes: HashMap<i32, String>,
}

impl RecipeBookIndex {
    /// Builds the index over the vanilla recipes and `dynamic`.
    #[must_use]
    pub fn build(dynamic: &[DynamicRecipe]) -> Self {
        let mut index = Self::default();
        let mut next_display = 0i32;
        let mut take_display = || {
            let id = next_display;
            next_display += 1;
            id
        };
        for (recipe, id) in RECIPES_CRAFTING.iter().zip(RECIPES_CRAFTING_IDS) {
            let (special, notification, display) = match recipe {
                CraftingRecipeTypes::CraftingShaped {
                    show_notification, ..
                } => (false, *show_notification, Some(take_display())),
                CraftingRecipeTypes::CraftingShapeless { .. }
                | CraftingRecipeTypes::CraftingTransmute { .. } => {
                    (false, true, Some(take_display()))
                }
                // `DyeRecipe` and `ImbueRecipe` are normal crafting recipes in vanilla; Pumpkin
                // has no recipe book display for them.
                CraftingRecipeTypes::CraftingSpecial(
                    SpecialCraftingRecipe::Dye { .. } | SpecialCraftingRecipe::Imbue { .. },
                ) => (false, true, None),
                CraftingRecipeTypes::CraftingDecoratedPot { .. }
                | CraftingRecipeTypes::CraftingSpecial(_) => (true, true, None),
            };
            index.insert(id, special, notification, display);
        }
        for recipe in RECIPES_COOKING {
            let id = match recipe {
                pumpkin_data::recipes::CookingRecipeType::Smelting(r)
                | pumpkin_data::recipes::CookingRecipeType::Blasting(r)
                | pumpkin_data::recipes::CookingRecipeType::Smoking(r)
                | pumpkin_data::recipes::CookingRecipeType::CampfireCooking(r) => r.recipe_id,
            };
            index.insert(id, false, true, Some(take_display()));
        }
        for id in RECIPES_STONECUTTING_IDS
            .iter()
            .chain(RECIPES_SMITHING_TRIM_IDS)
            .chain(RECIPES_SMITHING_TRANSFORM_IDS)
        {
            index.insert(id, false, true, None);
        }
        for recipe in dynamic {
            let (special, notification, display) = match recipe {
                DynamicRecipe::Crafting(OwnedCraftingRecipe::Shaped {
                    show_notification, ..
                }) => (false, *show_notification, Some(take_display())),
                DynamicRecipe::Crafting(OwnedCraftingRecipe::Shapeless { .. })
                | DynamicRecipe::Cooking(_) => (false, true, Some(take_display())),
                DynamicRecipe::Stonecutting(_)
                | DynamicRecipe::SmithingTransform(_)
                | DynamicRecipe::SmithingTrim(_) => (false, true, None),
                DynamicRecipe::Brewing(_) | DynamicRecipe::SpecialCrafting(_) => (true, true, None),
            };
            if let Some(id) = recipe.recipe_id() {
                index.insert(id, special, notification, display);
            }
        }
        index
    }

    fn insert(&mut self, id: &str, special: bool, notification: bool, display: Option<i32>) {
        let info = self
            .recipes
            .entry(id.to_string())
            .or_insert_with(|| RecipeBookInfo {
                special,
                notification,
                displays: Vec::new(),
            });
        // A datapack or plugin recipe with a vanilla id replaces it.
        info.special = special;
        info.notification = notification;
        if let Some(display) = display {
            info.displays.push(display);
            self.display_recipes.insert(display, id.to_string());
        }
    }

    /// The recipe with this id (`minecraft:` may be left out).
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&RecipeBookInfo> {
        self.recipes.get(id).or_else(|| {
            if id.contains(':') {
                None
            } else {
                self.recipes.get(&format!("minecraft:{id}"))
            }
        })
    }

    /// The full id of a recipe, `None` when no recipe has it.
    #[must_use]
    pub fn resolve_id<'a>(&'a self, id: &str) -> Option<&'a str> {
        self.recipes
            .get_key_value(id)
            .or_else(|| {
                if id.contains(':') {
                    None
                } else {
                    self.recipes.get_key_value(&format!("minecraft:{id}"))
                }
            })
            .map(|(key, _)| key.as_str())
    }

    /// The recipe a recipe book display belongs to (vanilla `getRecipeFromDisplay`).
    #[must_use]
    pub fn recipe_for_display(&self, display_id: i32) -> Option<&str> {
        self.display_recipes.get(&display_id).map(String::as_str)
    }

    /// Every recipe that is not special (vanilla `RecipeManager.getLearnableRecipes`).
    pub fn learnable(&self) -> impl Iterator<Item = &str> {
        self.recipes
            .iter()
            .filter(|(_, info)| !info.special)
            .map(|(id, _)| id.as_str())
    }
}

impl Default for RecipeManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Hands the cooking recipes to the furnace and campfire lookup.
fn publish_cooking(recipes: &[DynamicRecipe]) {
    pumpkin_inventory::cooking::set_dynamic_cooking_recipes(
        recipes
            .iter()
            .filter_map(|recipe| match recipe {
                DynamicRecipe::Cooking(cooking) => Some(cooking.clone()),
                _ => None,
            })
            .collect(),
    );
}

impl RecipeManager {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            dynamic_recipes: RwLock::new(Vec::new()),
            plugin_recipes: RwLock::new(Vec::new()),
            dirty: AtomicBool::new(false),
            book_index: RwLock::new(None),
        }
    }

    /// The recipe book view of the current recipes.
    pub fn book_index(&self) -> Arc<RecipeBookIndex> {
        if let Some(index) = self
            .book_index
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            return index.clone();
        }
        let recipes = self
            .dynamic_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let index = Arc::new(RecipeBookIndex::build(&recipes));
        // Stored while the recipes stay read-locked, so a change cannot slip in between.
        *self
            .book_index
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(index.clone());
        drop(recipes);
        index
    }

    /// Drops the cached recipe book index after the recipes changed.
    fn invalidate_index(&self) {
        *self
            .book_index
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    /// Adds a plugin recipe, replacing an earlier one with the same id (like a datapack
    /// override). It stays registered across datapack reloads.
    pub fn add_recipe(&self, recipe: DynamicRecipe) {
        let mut plugin_recipes = self
            .plugin_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(id) = recipe.recipe_id() {
            plugin_recipes.retain(|existing| existing.recipe_id() != Some(id));
        }
        plugin_recipes.push(recipe.clone());
        drop(plugin_recipes);
        let mut recipes = self
            .dynamic_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(id) = recipe.recipe_id() {
            recipes.retain(|existing| existing.recipe_id() != Some(id));
        }
        recipes.push(recipe);
        publish_cooking(&recipes);
        self.invalidate_index();
        drop(recipes);
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Removes the recipe with this id. Returns whether one was there.
    pub fn remove_recipe(&self, id: &str) -> bool {
        self.plugin_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|existing| existing.recipe_id() != Some(id));
        let mut recipes = self
            .dynamic_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = recipes.len();
        recipes.retain(|existing| existing.recipe_id() != Some(id));
        let removed = recipes.len() != before;
        if removed {
            publish_cooking(&recipes);
            self.invalidate_index();
        }
        drop(recipes);
        if removed {
            self.dirty.store(true, Ordering::Relaxed);
        }
        removed
    }

    /// Whether a recipe with this id was added (by a plugin or a datapack).
    pub fn has_recipe(&self, id: &str) -> bool {
        self.dynamic_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|recipe| recipe.recipe_id() == Some(id))
    }

    /// The ids of every added recipe.
    pub fn recipe_ids(&self) -> Vec<String> {
        self.dynamic_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter_map(|recipe| recipe.recipe_id().map(ToString::to_string))
            .collect()
    }

    /// Returns whether recipes changed since the last call, and clears the flag.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }

    pub fn add_recipes(&self, new_recipes: impl IntoIterator<Item = DynamicRecipe>) {
        let mut recipes = self
            .dynamic_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        recipes.extend(new_recipes);
        publish_cooking(&recipes);
        self.invalidate_index();
    }

    /// Replaces the datapack recipes. Plugin recipes are added back on top, replacing datapack
    /// recipes with the same id.
    pub fn set_recipes(&self, mut new_recipes: Vec<DynamicRecipe>) {
        let plugin_recipes = self
            .plugin_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for recipe in plugin_recipes {
            if let Some(id) = recipe.recipe_id() {
                new_recipes.retain(|existing| existing.recipe_id() != Some(id));
            }
            new_recipes.push(recipe);
        }
        let mut recipes = self
            .dynamic_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *recipes = new_recipes;
        publish_cooking(&recipes);
        self.invalidate_index();
    }

    pub fn clear(&self) {
        let mut recipes = self
            .dynamic_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        recipes.clear();
        publish_cooking(&recipes);
        self.invalidate_index();
    }

    pub fn get_dynamic_recipes_internal(&self) -> Vec<DynamicRecipe> {
        self.dynamic_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl RecipeProvider for RecipeManager {
    fn get_dynamic_recipes(&self) -> Vec<DynamicRecipe> {
        self.dynamic_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}
