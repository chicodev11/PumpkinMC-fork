use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock, Weak};

use indexmap::IndexMap;
use pumpkin_data::recipes::{
    CraftingRecipeTypes, RECIPES_COOKING, RECIPES_CRAFTING, RECIPES_CRAFTING_IDS,
    RECIPES_SMITHING_TRANSFORM_IDS, RECIPES_SMITHING_TRIM_IDS, RECIPES_STONECUTTING_IDS,
};
use pumpkin_protocol::java::client::play::{
    RecipeBookDisplay, cooking_recipe_id, crafting_has_display, recipe_book_displays,
};

use pumpkin_inventory::crafting::recipe_provider::RecipeProvider;
pub use pumpkin_protocol::codec::recipe::DynamicRecipe;
use pumpkin_protocol::codec::recipe::recipe_order;

use super::Server;

pub struct RecipeManager {
    dynamic_recipes: RwLock<Vec<DynamicRecipe>>,
    /// Recipes plugins added at runtime, put back on top of the datapack recipes after every
    /// datapack (re)load, like Bukkit keeps plugin recipes across `/reload`.
    plugin_recipes: RwLock<Vec<DynamicRecipe>>,
    /// Set when plugins change recipes at runtime; the server tick then resends recipes to
    /// online players (vanilla only changes them on `/reload`, which resends too).
    dirty: AtomicBool,
    server: OnceLock<Weak<Server>>,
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
    /// The recipe book display ids of this recipe (special recipes have none).
    pub displays: Vec<i32>,
}

/// Every recipe by id, with its recipe book displays.
///
/// Like vanilla `RecipeManager` with its `ServerDisplayInfo` list. Display ids follow
/// `recipe_book_displays`, the order `CRecipeBookAdd` writes them in.
#[derive(Debug, Default)]
pub struct RecipeBookIndex {
    recipes: IndexMap<String, RecipeBookInfo>,
    display_recipes: HashMap<i32, String>,
    /// Display id to source, see `recipe_book_displays`.
    displays: Vec<RecipeBookDisplay>,
}

impl RecipeBookIndex {
    /// Builds the index over the vanilla recipes and `dynamic`.
    #[must_use]
    pub fn build(dynamic: &[DynamicRecipe]) -> Self {
        let mut index = Self::default();
        for (recipe, id) in RECIPES_CRAFTING.iter().zip(RECIPES_CRAFTING_IDS) {
            let (special, notification) = match recipe {
                CraftingRecipeTypes::CraftingShaped {
                    show_notification, ..
                } => (false, *show_notification),
                // `DyeRecipe` and `ImbueRecipe` are normal crafting recipes in vanilla.
                _ => (!crafting_has_display(recipe), true),
            };
            index.insert(id, special, notification);
        }
        for recipe in RECIPES_COOKING {
            index.insert(cooking_recipe_id(recipe), false, true);
        }
        for id in RECIPES_STONECUTTING_IDS
            .iter()
            .chain(RECIPES_SMITHING_TRANSFORM_IDS)
            .chain(RECIPES_SMITHING_TRIM_IDS)
        {
            index.insert(id, false, true);
        }
        for recipe in dynamic {
            if let DynamicRecipe::Removed(id) = recipe {
                index.recipes.shift_remove(id);
                continue;
            }
            let special = matches!(
                recipe,
                DynamicRecipe::Brewing(_) | DynamicRecipe::SpecialCrafting(_)
            );
            if let Some(id) = recipe.recipe_id() {
                index.insert(id, special, recipe.show_notification());
            }
        }
        index.displays = recipe_book_displays(dynamic);
        for (display_id, display) in index.displays.clone().into_iter().enumerate() {
            if let Some(id) = display.recipe_id(dynamic) {
                index.add_display(id, display_id as i32);
            }
        }
        index
    }

    fn add_display(&mut self, id: &str, display_id: i32) {
        if let Some(info) = self.recipes.get_mut(id) {
            info.displays.push(display_id);
            self.display_recipes.insert(display_id, id.to_string());
        }
    }

    /// Where a recipe book display comes from.
    #[must_use]
    pub fn display(&self, display_id: i32) -> Option<RecipeBookDisplay> {
        usize::try_from(display_id)
            .ok()
            .and_then(|index| self.displays.get(index).copied())
    }

    fn insert(&mut self, id: &str, special: bool, notification: bool) {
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

/// Puts the plugins' recipes first and the datapacks' in vanilla's order after them, and hands
/// them to the furnace, campfire and brewing stand lookup.
fn publish(recipes: &mut [DynamicRecipe], plugin_recipes: &[DynamicRecipe]) {
    let plugin_ids: HashSet<&str> = plugin_recipes
        .iter()
        .filter_map(DynamicRecipe::recipe_id)
        .collect();
    let is_plugin =
        |recipe: &DynamicRecipe| recipe.recipe_id().is_none_or(|id| plugin_ids.contains(id));
    recipes.sort_by(|a, b| match (is_plugin(a), is_plugin(b)) {
        (true, true) => std::cmp::Ordering::Equal,
        (false, false) => recipe_order(a.recipe_id().unwrap_or_default())
            .cmp(&recipe_order(b.recipe_id().unwrap_or_default())),
        (a, b) => b.cmp(&a),
    });
    pumpkin_inventory::cooking::set_station_recipes(
        pumpkin_inventory::cooking::StationRecipes::new(recipes, plugin_recipes.len()),
    );
}

/// Keeps the last recipe of each id (packs further up replace the ones below).
fn replace_by_id(recipes: Vec<DynamicRecipe>) -> Vec<DynamicRecipe> {
    let mut by_id: IndexMap<String, DynamicRecipe> = IndexMap::new();
    let mut unnamed = Vec::new();
    for recipe in recipes {
        match recipe.recipe_id().map(str::to_string) {
            Some(id) => {
                by_id.insert(id, recipe);
            }
            None => unnamed.push(recipe),
        }
    }
    unnamed.extend(by_id.into_values());
    unnamed
}

impl RecipeManager {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            dynamic_recipes: RwLock::new(Vec::new()),
            plugin_recipes: RwLock::new(Vec::new()),
            dirty: AtomicBool::new(false),
            server: OnceLock::new(),
            book_index: RwLock::new(None),
        }
    }

    /// Gives the recipes access to the server's maps.
    pub fn set_server(&self, server: Weak<Server>) {
        let _ = self.server.set(server);
    }

    fn publish(&self, recipes: &mut [DynamicRecipe]) {
        publish(
            recipes,
            &self
                .plugin_recipes
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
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
        self.publish(&mut recipes);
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
            self.publish(&mut recipes);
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
            .any(|recipe| {
                recipe.recipe_id() == Some(id) && !matches!(recipe, DynamicRecipe::Removed(_))
            })
    }

    /// The ids of every added recipe.
    pub fn recipe_ids(&self) -> Vec<String> {
        self.dynamic_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter(|recipe| !matches!(recipe, DynamicRecipe::Removed(_)))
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
        self.publish(&mut recipes);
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
        new_recipes.extend(plugin_recipes);
        let mut recipes = self
            .dynamic_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *recipes = replace_by_id(new_recipes);
        self.publish(&mut recipes);
        self.invalidate_index();
    }

    pub fn clear(&self) {
        self.plugin_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        let mut recipes = self
            .dynamic_recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        recipes.clear();
        self.publish(&mut recipes);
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

    fn plugin_recipe_count(&self) -> usize {
        self.plugin_recipes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    fn map_scale(&self, map_id: i32) -> Option<i8> {
        let map = self.server.get()?.upgrade()?.map_manager.get_map(map_id)?;
        let scale = map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .scale;
        Some(scale)
    }
}
