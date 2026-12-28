//! Vanilla `ServerRecipeBook`: the recipes a player knows, the ones still highlighted as new,
//! and the open/filter state of each recipe book. Saved in the player data under
//! `recipeBook` like vanilla.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use arc_swap::ArcSwap;
use indexmap::IndexSet;
use pumpkin_inventory::crafting::recipe_provider::RecipeProvider;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::codec::recipe::DynamicRecipe;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::client::play::{
    CRecipeBookAdd, CRecipeBookRemove, CRecipeBookSettings, RECIPE_ENTRY_HIGHLIGHT,
    RECIPE_ENTRY_NOTIFICATION,
};
use pumpkin_util::version::JavaMinecraftVersion;
use pumpkin_world::world_info::LevelData;

use crate::entity::player::Player;
use crate::entity::player::advancement::trigger::AdvancementTrigger;
use crate::net::ClientPlatform;
use crate::server::Server;
use crate::server::recipe::{RecipeBookIndex, RecipeManager};

/// Vanilla `ServerRecipeBook.RECIPE_BOOK_TAG`.
pub const RECIPE_BOOK_TAG: &str = "recipeBook";

/// The NBT keys of each book's open and filtering flags (vanilla `RecipeBookSettings`), in
/// `RecipeBookType` order: crafting, furnace, blast furnace, smoker.
const SETTING_KEYS: [(&str, &str); 4] = [
    ("isGuiOpen", "isFilteringCraftable"),
    ("isFurnaceGuiOpen", "isFurnaceFilteringCraftable"),
    (
        "isBlastingFurnaceGuiOpen",
        "isBlastingFurnaceFilteringCraftable",
    ),
    ("isSmokerGuiOpen", "isSmokerFilteringCraftable"),
];

/// Vanilla `RecipeBookSettings.TypeSettings`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct RecipeBookTypeSettings {
    pub open: bool,
    pub filtering: bool,
}

/// Vanilla `RecipeBookSettings`: one entry per `RecipeBookType`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct RecipeBookSettings {
    pub books: [RecipeBookTypeSettings; 4],
}

impl RecipeBookSettings {
    #[must_use]
    pub const fn to_packet(&self) -> CRecipeBookSettings {
        let [crafting, furnace, blast_furnace, smoker] = self.books;
        CRecipeBookSettings {
            crafting_open: crafting.open,
            crafting_filtering: crafting.filtering,
            furnace_open: furnace.open,
            furnace_filtering: furnace.filtering,
            blast_furnace_open: blast_furnace.open,
            blast_furnace_filtering: blast_furnace.filtering,
            smoker_open: smoker.open,
            smoker_filtering: smoker.filtering,
        }
    }
}

/// Vanilla `ServerRecipeBook`.
#[derive(Default, Debug)]
pub struct ServerRecipeBook {
    known: IndexSet<String>,
    highlight: HashSet<String>,
    pub settings: RecipeBookSettings,
}

impl ServerRecipeBook {
    #[must_use]
    pub fn contains(&self, recipe_id: &str) -> bool {
        self.known.contains(recipe_id)
    }

    /// The known recipe ids.
    pub fn known(&self) -> impl Iterator<Item = &str> {
        self.known.iter().map(String::as_str)
    }

    #[must_use]
    pub fn is_highlighted(&self, recipe_id: &str) -> bool {
        self.highlight.contains(recipe_id)
    }

    pub fn add(&mut self, recipe_id: &str) {
        self.known.insert(recipe_id.to_string());
    }

    pub fn add_highlight(&mut self, recipe_id: &str) {
        self.highlight.insert(recipe_id.to_string());
    }

    /// Vanilla `remove`: forgets the recipe and its highlight.
    pub fn remove(&mut self, recipe_id: &str) {
        self.known.shift_remove(recipe_id);
        self.highlight.remove(recipe_id);
    }

    pub fn remove_highlight(&mut self, recipe_id: &str) {
        self.highlight.remove(recipe_id);
    }

    /// Vanilla `RecipeBook.setBookSetting`; unknown book types are ignored.
    pub fn set_book_setting(&mut self, book_type: i32, open: bool, filtering: bool) {
        if let Some(book) = usize::try_from(book_type)
            .ok()
            .and_then(|index| self.settings.books.get_mut(index))
        {
            book.open = open;
            book.filtering = filtering;
        }
    }

    /// Writes the `recipeBook` compound (vanilla `ServerRecipeBook.Packed`).
    pub fn write_nbt(&self, nbt: &mut NbtCompound) {
        let mut book = NbtCompound::new();
        for (settings, (open_key, filtering_key)) in self.settings.books.iter().zip(SETTING_KEYS) {
            book.put_bool(open_key, settings.open);
            book.put_bool(filtering_key, settings.filtering);
        }
        book.put_list(
            "recipes",
            self.known
                .iter()
                .map(|id| NbtTag::String(id.as_str().into()))
                .collect(),
        );
        book.put_list(
            "toBeDisplayed",
            self.highlight
                .iter()
                .map(|id| NbtTag::String(id.as_str().into()))
                .collect(),
        );
        nbt.put_compound(RECIPE_BOOK_TAG, book);
    }

    /// Reads the `recipeBook` compound. Unknown recipes are dropped later, once the recipes are
    /// loaded (see [`Self::retain_existing`]).
    pub fn read_nbt(&mut self, nbt: &NbtCompound) {
        let Some(book) = nbt.get_compound(RECIPE_BOOK_TAG) else {
            return;
        };
        for (settings, (open_key, filtering_key)) in
            self.settings.books.iter_mut().zip(SETTING_KEYS)
        {
            settings.open = book.get_bool(open_key).unwrap_or(false);
            settings.filtering = book.get_bool(filtering_key).unwrap_or(false);
        }
        let ids = |key: &str| -> Vec<String> {
            book.get_list(key)
                .unwrap_or_default()
                .iter()
                .filter_map(|tag| match tag {
                    NbtTag::String(id) => Some(id.to_string()),
                    _ => None,
                })
                .collect()
        };
        self.known = ids("recipes").into_iter().collect();
        self.highlight = ids("toBeDisplayed").into_iter().collect();
    }

    /// Vanilla `loadRecipes`: recipes that no longer exist are dropped with an error.
    pub fn retain_existing(&mut self, index: &RecipeBookIndex) {
        self.known.retain(|id| {
            let exists = index.get(id).is_some();
            if !exists {
                tracing::error!("Tried to load unrecognized recipe: {id} removed now.");
            }
            exists
        });
        self.highlight.retain(|id| index.get(id).is_some());
    }
}

/// The recipe provider of one player's crafting grids: vanilla `setRecipeUsed(ServerPlayer,
/// recipe)`, which refuses recipes the player does not know while `limited_crafting` is on.
pub struct PlayerRecipeProvider {
    manager: Arc<RecipeManager>,
    book: Arc<Mutex<ServerRecipeBook>>,
    level_info: Arc<ArcSwap<LevelData>>,
    /// The server and player for `PrepareItemCraftEvent` (the player is looked up when the
    /// event fires, as the provider is made before the player).
    server: std::sync::Weak<Server>,
    player: uuid::Uuid,
}

impl PlayerRecipeProvider {
    #[must_use]
    pub const fn new(
        manager: Arc<RecipeManager>,
        book: Arc<Mutex<ServerRecipeBook>>,
        level_info: Arc<ArcSwap<LevelData>>,
        server: std::sync::Weak<Server>,
        player: uuid::Uuid,
    ) -> Self {
        Self {
            manager,
            book,
            level_info,
            server,
            player,
        }
    }
}

impl RecipeProvider for PlayerRecipeProvider {
    fn get_dynamic_recipes(&self) -> Vec<DynamicRecipe> {
        self.manager.get_dynamic_recipes()
    }

    fn plugin_recipe_count(&self) -> usize {
        self.manager.plugin_recipe_count()
    }

    fn map_scale(&self, map_id: i32) -> Option<i8> {
        self.manager.map_scale(map_id)
    }

    fn can_craft(&self, recipe_id: Option<&str>, special: bool) -> bool {
        if special || !self.level_info.load().game_rules.limited_crafting {
            return true;
        }
        recipe_id.is_some_and(|id| {
            self.book
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .contains(id)
        })
    }

    fn prepare_result(
        &self,
        matrix: &[pumpkin_data::item_stack::ItemStack],
        recipe_id: Option<&str>,
        result: pumpkin_data::item_stack::ItemStack,
    ) -> pumpkin_data::item_stack::ItemStack {
        let Some(server) = self.server.upgrade() else {
            return result;
        };
        let Some(player) = server.get_player_by_uuid(self.player) else {
            return result;
        };
        let mut event =
            crate::plugin::api::events::inventory::prepare_item_craft::PrepareItemCraftEvent::new(
                player,
                recipe_id.unwrap_or_default().to_string(),
                matrix.to_vec(),
                result,
            );
        server.plugin_manager.fire_blocking(&server, &mut event);
        if event.cancelled {
            pumpkin_data::item_stack::ItemStack::EMPTY.clone()
        } else {
            event.result
        }
    }
}

impl Player {
    fn lock_recipe_book(&self) -> std::sync::MutexGuard<'_, ServerRecipeBook> {
        self.recipe_book
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether this client gets recipe book packets (Java 1.21.2+, `send_recipes` on).
    fn gets_recipe_book(&self, server: &Server) -> bool {
        server.advanced_config.recipe.send_recipes
            && matches!(
                self.client.as_ref(),
                ClientPlatform::Java(client)
                    if client.version.load() >= JavaMinecraftVersion::V_1_21_2
            )
    }

    /// The crafting grid recipe provider for this player (see [`PlayerRecipeProvider`]).
    #[must_use]
    pub fn recipe_provider(&self, server: &Server) -> Arc<dyn RecipeProvider> {
        Arc::new(PlayerRecipeProvider::new(
            server.recipe_manager.clone(),
            self.recipe_book.clone(),
            self.world().level_info.clone(),
            self.world().server.clone(),
            self.gameprofile.id,
        ))
    }

    /// Vanilla `ServerPlayer.awardRecipes` / `ServerRecipeBook.addRecipes`: learns each recipe
    /// that is neither known nor special, highlights it, sends the new recipe book entries and
    /// fires the `recipe_unlocked` trigger. Unknown ids are skipped (`awardRecipesByKey`).
    /// Returns the number of recipe book entries sent, like vanilla.
    pub fn award_recipes_by_id(&self, recipe_ids: &[&str]) -> i32 {
        let Some(server) = self.world().server.upgrade() else {
            return 0;
        };
        let index = server.recipe_manager.book_index();
        let mut entries: HashMap<i32, u8> = HashMap::new();
        let mut count = 0usize;
        let mut unlocked = Vec::new();
        for recipe_id in recipe_ids {
            let Some(id) = index.resolve_id(recipe_id) else {
                continue;
            };
            let Some(info) = index.get(id) else {
                continue;
            };
            if info.special || self.lock_recipe_book().contains(id) {
                continue;
            }
            // Paper `PlayerRecipeDiscoverEvent`
            if let Some(event) = self.plugin_event(|player| {
                crate::plugin::api::events::player::player_recipe_discover::PlayerRecipeDiscoverEvent::new(
                    player,
                    id.to_string(),
                )
            }) && event.cancelled
            {
                continue;
            }
            let mut book = self.lock_recipe_book();
            book.add(id);
            book.add_highlight(id);
            drop(book);
            let flags = RECIPE_ENTRY_HIGHLIGHT
                | if info.notification {
                    RECIPE_ENTRY_NOTIFICATION
                } else {
                    0
                };
            for display in &info.displays {
                entries.insert(*display, flags);
            }
            count += info.displays.len();
            unlocked.push(id.to_string());
        }
        if !entries.is_empty() && self.gets_recipe_book(&server) {
            let dynamic = server.recipe_manager.get_dynamic_recipes_internal();
            self.try_send_client_packet(&CRecipeBookAdd::with_entries(false, &dynamic, &entries));
        }
        for recipe_id in unlocked {
            self.trigger_advancement(AdvancementTrigger::RecipeUnlocked { recipe_id });
        }
        count as i32
    }

    /// Vanilla `ServerPlayer.resetRecipes` / `ServerRecipeBook.removeRecipes`: forgets each known
    /// recipe and removes its entries from the client. Returns the number of entries removed.
    pub fn reset_recipes_by_id(&self, recipe_ids: &[&str]) -> i32 {
        let Some(server) = self.world().server.upgrade() else {
            return 0;
        };
        let index = server.recipe_manager.book_index();
        let mut displays = Vec::new();
        {
            let mut book = self.lock_recipe_book();
            for recipe_id in recipe_ids {
                let Some(id) = index.resolve_id(recipe_id) else {
                    continue;
                };
                if !book.contains(id) {
                    continue;
                }
                book.remove(id);
                if let Some(info) = index.get(id) {
                    displays.extend(info.displays.iter().map(|display| VarInt(*display)));
                }
            }
        }
        if !displays.is_empty() && self.gets_recipe_book(&server) {
            self.try_send_client_packet(&CRecipeBookRemove::new(&displays));
        }
        displays.len() as i32
    }

    /// Whether the player knows this recipe (Paper `hasDiscoveredRecipe`).
    #[must_use]
    pub fn has_discovered_recipe(&self, recipe_id: &str) -> bool {
        let Some(server) = self.world().server.upgrade() else {
            return false;
        };
        let index = server.recipe_manager.book_index();
        index
            .resolve_id(recipe_id)
            .is_some_and(|id| self.lock_recipe_book().contains(id))
    }

    /// The ids of every recipe the player knows (Paper `getDiscoveredRecipes`).
    #[must_use]
    pub fn discovered_recipes(&self) -> Vec<String> {
        self.lock_recipe_book()
            .known()
            .map(ToString::to_string)
            .collect()
    }

    /// Whether the player knows the recipe behind a recipe book display (vanilla
    /// `handlePlaceRecipe` only places known recipes).
    #[must_use]
    pub fn knows_recipe_display(&self, server: &Server, display_id: i32) -> bool {
        server
            .recipe_manager
            .book_index()
            .recipe_for_display(display_id)
            .is_some_and(|id| self.lock_recipe_book().contains(id))
    }

    /// Vanilla `handleRecipeBookSeenRecipePacket`: the recipe is no longer highlighted.
    pub fn recipe_book_seen(&self, server: &Server, display_id: i32) {
        if let Some(id) = server
            .recipe_manager
            .book_index()
            .recipe_for_display(display_id)
        {
            self.lock_recipe_book().remove_highlight(id);
        }
    }

    /// Vanilla `handleRecipeBookChangeSettingsPacket`.
    pub fn set_recipe_book_setting(&self, book_type: i32, open: bool, filtering: bool) {
        self.lock_recipe_book()
            .set_book_setting(book_type, open, filtering);
    }

    /// Vanilla `ServerRecipeBook.sendInitialRecipeBook`: the book settings, then every known
    /// recipe (highlighted ones flagged) replacing the client's list. Sent on join and after
    /// recipes change. Recipes that no longer exist are dropped first.
    pub fn send_initial_recipe_book(&self, server: &Server) {
        let index = server.recipe_manager.book_index();
        let (settings, entries) = {
            let mut book = self.lock_recipe_book();
            book.retain_existing(&index);
            let mut entries: HashMap<i32, u8> = HashMap::new();
            for id in book.known() {
                if let Some(info) = index.get(id) {
                    let flags = if book.is_highlighted(id) {
                        RECIPE_ENTRY_HIGHLIGHT
                    } else {
                        0
                    };
                    for display in &info.displays {
                        entries.insert(*display, flags);
                    }
                }
            }
            (book.settings, entries)
        };
        if !self.gets_recipe_book(server) {
            return;
        }
        self.try_send_client_packet(&settings.to_packet());
        let dynamic = server.recipe_manager.get_dynamic_recipes_internal();
        self.try_send_client_packet(&CRecipeBookAdd::with_entries(true, &dynamic, &entries));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipe_book_nbt_round_trip() {
        let mut book = ServerRecipeBook::default();
        book.add("minecraft:crafting_table");
        book.add("minecraft:oak_planks");
        book.add_highlight("minecraft:oak_planks");
        book.set_book_setting(0, true, false);
        book.set_book_setting(3, false, true);
        let mut nbt = NbtCompound::new();
        book.write_nbt(&mut nbt);

        let compound = nbt.get_compound(RECIPE_BOOK_TAG).unwrap();
        assert_eq!(compound.get_bool("isGuiOpen"), Some(true));
        assert_eq!(compound.get_bool("isSmokerFilteringCraftable"), Some(true));

        let mut loaded = ServerRecipeBook::default();
        loaded.read_nbt(&nbt);
        assert!(loaded.contains("minecraft:crafting_table"));
        assert!(loaded.is_highlighted("minecraft:oak_planks"));
        assert!(!loaded.is_highlighted("minecraft:crafting_table"));
        assert_eq!(loaded.settings, book.settings);
    }

    #[test]
    fn index_drops_unknown_recipes_and_keeps_specials_out() {
        let index = RecipeBookIndex::build(&[]);
        let planks = index.get("minecraft:oak_planks").unwrap();
        assert!(!planks.special);
        assert_eq!(planks.displays.len(), 1);
        assert_eq!(
            index.recipe_for_display(planks.displays[0]),
            Some("minecraft:oak_planks")
        );
        assert!(
            index
                .get("minecraft:repair_item")
                .is_some_and(|r| r.special)
        );
        assert!(index.get("oak_planks").is_some());
        assert!(!index.learnable().any(|id| id == "minecraft:repair_item"));
        // Cooking, stonecutting, smithing and dye recipes have displays too.
        assert_eq!(
            index.get("minecraft:baked_potato").unwrap().displays.len(),
            1
        );
        let cut = index
            .get("minecraft:andesite_slab_from_andesite_stonecutting")
            .unwrap();
        assert!(!cut.special && cut.displays.len() == 1);
        for id in [
            "minecraft:netherite_axe_smithing",
            "minecraft:bolt_armor_trim_smithing_template_smithing_trim",
            "minecraft:leather_boots_dyed",
            "minecraft:tipped_arrow",
        ] {
            let info = index.get(id).unwrap_or_else(|| panic!("{id}"));
            assert!(!info.special && info.displays.len() == 1, "{id}");
            assert_eq!(index.recipe_for_display(info.displays[0]), Some(id));
        }

        let mut book = ServerRecipeBook::default();
        book.add("minecraft:oak_planks");
        book.add("minecraft:no_such_recipe");
        book.retain_existing(&index);
        assert_eq!(book.known().collect::<Vec<_>>(), ["minecraft:oak_planks"]);
    }
}
