pub mod advancement_loader;
pub mod context_provider_loader;
pub mod damage_type_loader;
mod dimension_type;
pub mod dynamic_registry_loader;
pub mod dynamic_registry_manager;
pub mod function_loader;
pub mod item_modifier_loader;
pub mod loot_table_loader;
mod network_tags;
mod pack_files;
pub mod predicate_loader;
pub mod recipe_loader;
mod server_tags;
pub mod slot_source_loader;
pub mod structure_loader;
pub mod tag_loader;
pub mod test_loader;
pub mod trade_loader;

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use pumpkin_world::world_info::{
    DEFAULT_ENABLED_DATA_PACK, Dimensions, GeneratorSettings, LevelData, WorldInfoError,
    feature_flags,
};
use std::sync::{Arc, RwLock};
use tracing::{error, info, warn};

use pumpkin_data::damage::DamageType;
use pumpkin_data::registry::RegistryEntryData;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_nbt::{NbtCompound, nbt_compress::read_gzip_compound_tag};
use pumpkin_protocol::codec::recipe::DynamicRecipe;
use pumpkin_util::loot_table::DynamicLootTable;

use crate::command::context::command_source::{CommandSource, ResultValueTaker};
use crate::command::frame;
use crate::server::Server;
use crate::server::recipe::RecipeManager;
use crate::world::loot::LootTableHandle;

use self::context_provider_loader::ContextProviderRegistry;
use self::damage_type_loader::{DamageTypeDefinition, DamageTypeEntry, DamageTypeRegistry};
use self::test_loader::{
    TestInstance, TestInstanceRegistry, load_test_instances_from_dir, to_registry_entry,
};
use self::trade_loader::{ResolvedTradeSet, TradeRegistry};

/// The major data pack format of 26.4 (`version.json`, `pack_version.data_major`).
pub const DATA_PACK_FORMAT: u32 = 129;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownPackData {
    pub namespace: String,
    pub id: String,
    pub version: String,
}

#[derive(Clone, Debug)]
pub struct LoadedDatapack {
    pub id: String,
    pub name: String,
    pub description: String,
    pub pack_format: u32,
    /// The folders of the pack: its own, then its overlays for this version.
    pub roots: Vec<PathBuf>,
    pub recipe_count: usize,
    pub function_count: usize,
    pub known_packs: Vec<KnownPackData>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatapackInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub pack_format: u32,
    pub is_enabled: bool,
    pub recipe_count: usize,
    pub function_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatapackEnablePosition {
    First,
    Last,
    Before(String),
    After(String),
}

pub struct DatapackManager {
    loaded_packs: RwLock<Vec<LoadedDatapack>>,
    functions: RwLock<HashMap<String, Arc<[String]>>>,
    /// Vanilla `MacroFunction.cache`: the last 8 checked instantiations of each macro function,
    /// least recently used first.
    macro_cache: std::sync::Mutex<HashMap<String, std::collections::VecDeque<Arc<[String]>>>>,
    function_tags: RwLock<HashMap<String, Vec<String>>>,
    test_instances: RwLock<TestInstanceRegistry>,
    context_int_providers: RwLock<ContextProviderRegistry>,
    context_float_providers: RwLock<ContextProviderRegistry>,
    damage_types: RwLock<DamageTypeRegistry>,
    loot_tables: RwLock<HashMap<String, Arc<DynamicLootTable>>>,
    /// Loot tables registered by plugins; they survive `/reload` and win over datapacks.
    plugin_loot_tables: RwLock<HashMap<String, Arc<DynamicLootTable>>>,
    dynamic_registries: RwLock<HashMap<String, HashMap<String, RegistryEntryData>>>,
    /// Synced registry entries registered by plugins (trim materials, jukebox songs, ...); they
    /// survive `/reload`.
    plugin_registry_entries: RwLock<HashMap<String, HashMap<String, RegistryEntryData>>>,
    pub dynamic_registry_manager: Arc<dynamic_registry_manager::DynamicRegistryManager>,
    trade_registry: RwLock<TradeRegistry>,
    advancements: RwLock<HashMap<String, advancement_loader::DynamicAdvancementDefinition>>,
    predicates: RwLock<HashMap<String, serde_json::Value>>,
    item_modifiers: RwLock<HashMap<String, serde_json::Value>>,
    slot_sources: RwLock<HashMap<String, serde_json::Value>>,
    tags: RwLock<HashMap<String, HashMap<String, tag_loader::DynamicTagEntry>>>,
    /// The enchantment definitions of the datapacks (vanilla `Registries.ENCHANTMENT`), by id.
    enchantments: RwLock<HashMap<String, serde_json::Value>>,
    /// Enchantments plugins added with `register_plugin_registry_entry`.
    plugin_enchantments: RwLock<HashMap<String, serde_json::Value>>,
    /// Set once the server has started: like vanilla, which loads registries only at startup,
    /// `/reload` then keeps the enchantments (connected clients keep their registry data).
    enchantments_frozen: std::sync::atomic::AtomicBool,
}

fn share_function_bodies(
    functions: HashMap<String, Vec<String>>,
) -> HashMap<String, Arc<[String]>> {
    functions
        .into_iter()
        .map(|(name, lines)| (name, lines.into()))
        .collect()
}

/// Why a function could not be executed.
#[derive(Debug, PartialEq, Eq)]
pub enum FunctionRunError {
    /// The function or function tag does not exist, or could not be read.
    Unknown(String),
    /// A macro function could not be instantiated (vanilla `FunctionInstantiationException`).
    Instantiation {
        id: String,
        message: pumpkin_util::text::TextComponent,
    },
}

/// A function body looked up for one call.
#[derive(Clone)]
pub struct ResolvedFunction {
    pub id: String,
    pub lines: Arc<[String]>,
}

impl fmt::Display for FunctionRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(reason) => f.write_str(reason),
            Self::Instantiation { id, message } => write!(
                f,
                "Failed to instantiate function {id}: {}",
                message.clone().get_text()
            ),
        }
    }
}

impl Default for DatapackManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DatapackManager {
    #[must_use]
    pub fn new() -> Self {
        Self {
            loaded_packs: RwLock::new(Vec::new()),
            functions: RwLock::new(HashMap::new()),
            macro_cache: std::sync::Mutex::new(HashMap::new()),
            function_tags: RwLock::new(HashMap::new()),
            test_instances: RwLock::new(HashMap::new()),
            context_int_providers: RwLock::new(HashMap::new()),
            context_float_providers: RwLock::new(HashMap::new()),
            damage_types: RwLock::new(HashMap::new()),
            loot_tables: RwLock::new(HashMap::new()),
            plugin_loot_tables: RwLock::new(HashMap::new()),
            dynamic_registries: RwLock::new(HashMap::new()),
            plugin_registry_entries: RwLock::new(HashMap::new()),
            dynamic_registry_manager: Arc::new(
                dynamic_registry_manager::DynamicRegistryManager::new(
                    pumpkin_data::packet::CURRENT_MC_VERSION,
                ),
            ),
            trade_registry: RwLock::new(TradeRegistry::vanilla()),
            advancements: RwLock::new(HashMap::new()),
            predicates: RwLock::new(HashMap::new()),
            item_modifiers: RwLock::new(HashMap::new()),
            slot_sources: RwLock::new(HashMap::new()),
            tags: RwLock::new(HashMap::new()),
            enchantments: RwLock::new(HashMap::new()),
            plugin_enchantments: RwLock::new(HashMap::new()),
            enchantments_frozen: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn load_all(
        &self,
        world_path: &Path,
        enabled_packs: &[String],
        recipe_manager: &RecipeManager,
    ) {
        self.load_all_with_dimensions(world_path, enabled_packs, recipe_manager, None);
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn load_all_with_dimensions(
        &self,
        world_path: &Path,
        enabled_packs: &[String],
        recipe_manager: &RecipeManager,
        dimension_definitions: Option<&mut HashMap<String, serde_json::Value>>,
    ) {
        let datapacks_dir = world_path.join("datapacks");
        structure_loader::clear_dynamic_worldgen_data();
        let mut loaded_packs_vec = Vec::new();
        let mut all_recipes: Vec<DynamicRecipe> = Vec::new();
        let mut all_functions: HashMap<String, Vec<String>> = HashMap::new();
        let mut all_function_tags: HashMap<String, Vec<String>> = HashMap::new();
        let mut all_test_instances: TestInstanceRegistry = HashMap::new();
        let mut all_context_int_providers: ContextProviderRegistry = HashMap::new();
        let mut all_context_float_providers: ContextProviderRegistry = HashMap::new();
        let mut all_damage_type_defs: HashMap<String, DamageTypeDefinition> = HashMap::new();
        let mut all_loot_tables: HashMap<String, Arc<DynamicLootTable>> = HashMap::new();

        // Embedded test instances are compile-time constants and always load,
        // so on-disk packs can override them by id.
        let embedded_count = test_loader::load_embedded_test_instances(&mut all_test_instances);
        if embedded_count > 0 {
            info!("Loaded {embedded_count} embedded test instance(s)");
        }
        let (embedded_ints, embedded_floats) =
            context_provider_loader::load_embedded_context_providers(
                &mut all_context_int_providers,
                &mut all_context_float_providers,
            );
        if embedded_ints > 0 || embedded_floats > 0 {
            info!(
                "Loaded {embedded_ints} int and {embedded_floats} float embedded context provider(s)"
            );
        }
        let mut all_dynamic_registries: HashMap<String, HashMap<String, RegistryEntryData>> =
            HashMap::new();
        let mut all_trade_registry = TradeRegistry::vanilla();
        let mut all_advancements: HashMap<
            String,
            advancement_loader::DynamicAdvancementDefinition,
        > = HashMap::new();
        let mut all_predicates: HashMap<String, serde_json::Value> = HashMap::new();
        let mut all_item_modifiers: HashMap<String, serde_json::Value> = HashMap::new();
        let mut all_slot_sources: HashMap<String, serde_json::Value> = HashMap::new();
        let mut all_tags: HashMap<String, HashMap<String, tag_loader::DynamicTagEntry>> =
            HashMap::new();
        let mut all_enchantments: HashMap<String, serde_json::Value> = HashMap::new();
        let mut all_worldgen: HashMap<&'static str, HashMap<String, serde_json::Value>> =
            HashMap::new();
        let installs_worldgen = dimension_definitions.is_some();

        let mut acc = PackContentAccumulators {
            recipes: &mut all_recipes,
            functions: &mut all_functions,
            function_tags: &mut all_function_tags,
            test_instances: &mut all_test_instances,
            damage_types: &mut all_damage_type_defs,
            context_int_providers: &mut all_context_int_providers,
            context_float_providers: &mut all_context_float_providers,
            loot_tables: &mut all_loot_tables,
            dynamic_registries: &mut all_dynamic_registries,
            dimension_definitions,
            trade_registry: &mut all_trade_registry,
            advancements: &mut all_advancements,
            predicates: &mut all_predicates,
            item_modifiers: &mut all_item_modifiers,
            slot_sources: &mut all_slot_sources,
            tags: &mut all_tags,
            enchantments: &mut all_enchantments,
            worldgen: &mut all_worldgen,
        };

        load_enabled_packs(
            &datapacks_dir,
            enabled_packs,
            &mut acc,
            &mut loaded_packs_vec,
        );

        // Worldgen registries are read once, before the worlds load (vanilla needs a restart to
        // change them too).
        if installs_worldgen {
            let mut worldgen = pumpkin_world::generation::datapack::WorldgenData::vanilla();
            for (registry, entries) in all_worldgen {
                for (id, value) in entries {
                    worldgen.insert(registry, &id, value);
                }
            }
            pumpkin_world::generation::datapack::install(worldgen);
        }

        let damage_type_registry = build_damage_type_registry(all_damage_type_defs);

        recipe_manager.set_recipes(all_recipes);
        *self
            .loaded_packs
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = loaded_packs_vec;
        let all_functions = share_function_bodies(all_functions);
        *self
            .functions
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_functions;
        self.macro_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        *self
            .function_tags
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_function_tags;
        *self
            .test_instances
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_test_instances;
        *self
            .context_int_providers
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_context_int_providers;
        *self
            .context_float_providers
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_context_float_providers;
        for (id, entry) in &damage_type_registry {
            all_dynamic_registries
                .entry("minecraft:damage_type".to_string())
                .or_default()
                .insert(id.clone(), entry.to_registry_entry());
        }
        Self::merge_plugin_entries(
            &mut all_dynamic_registries,
            &self
                .plugin_registry_entries
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        let enchantments_frozen = self
            .enchantments_frozen
            .load(std::sync::atomic::Ordering::Relaxed);
        if enchantments_frozen {
            const ENCHANTMENT: &str = "minecraft:enchantment";
            match self
                .dynamic_registries
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(ENCHANTMENT)
            {
                Some(entries) => {
                    all_dynamic_registries.insert(ENCHANTMENT.to_string(), entries.clone());
                }
                None => {
                    all_dynamic_registries.remove(ENCHANTMENT);
                }
            }
        }
        self.dynamic_registry_manager
            .apply_custom_registries(&all_dynamic_registries);

        *self
            .damage_types
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = damage_type_registry;
        *self
            .loot_tables
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_loot_tables;
        *self
            .dynamic_registries
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_dynamic_registries;

        *self
            .trade_registry
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_trade_registry;
        advancement_loader::apply_advancements(&all_advancements);
        *self
            .advancements
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_advancements;
        *self
            .predicates
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_predicates;
        *self
            .item_modifiers
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_item_modifiers;
        *self
            .slot_sources
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_slot_sources;
        *self
            .tags
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = all_tags;
        self.apply_tags();
        if !enchantments_frozen {
            *self
                .enchantments
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = all_enchantments;
            self.apply_enchantments();
        }
    }

    /// Ends the startup loads: later `load_all` calls (`/reload`) keep the enchantments.
    pub fn freeze_enchantments(&self) {
        self.enchantments_frozen
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    #[must_use]
    pub fn get_predicate(&self, id: &str) -> Option<serde_json::Value> {
        let guard = self
            .predicates
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let full_id = if id.contains(':') {
            id.to_string()
        } else {
            format!("minecraft:{id}")
        };
        guard
            .get(&full_id)
            .or_else(|| guard.get(id))
            .cloned()
            .or_else(|| {
                pumpkin_data::loot_table::get_loot_predicate(&full_id)
                    .or_else(|| pumpkin_data::loot_table::get_loot_predicate(id))
                    .cloned()
            })
    }

    #[must_use]
    pub fn get_predicate_ids(&self) -> Vec<String> {
        let guard = self
            .predicates
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = guard.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    #[must_use]
    pub fn get_item_modifier(&self, id: &str) -> Option<serde_json::Value> {
        let guard = self
            .item_modifiers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let full_id = if id.contains(':') {
            id.to_string()
        } else {
            format!("minecraft:{id}")
        };
        guard.get(&full_id).or_else(|| guard.get(id)).cloned()
    }

    #[must_use]
    pub fn get_item_modifier_ids(&self) -> Vec<String> {
        let guard = self
            .item_modifiers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = guard.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    #[must_use]
    pub fn get_slot_source(&self, id: &str) -> Option<serde_json::Value> {
        let guard = self
            .slot_sources
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let full_id = if id.contains(':') {
            id.to_string()
        } else {
            format!("minecraft:{id}")
        };
        guard.get(&full_id).or_else(|| guard.get(id)).cloned()
    }

    #[must_use]
    pub fn get_slot_source_ids(&self) -> Vec<String> {
        let guard = self
            .slot_sources
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = guard.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    #[must_use]
    pub fn get_tag_values(&self, category: &str, tag_id: &str) -> Option<Vec<String>> {
        let guard = self
            .tags
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cat_map = guard.get(category)?;
        let full_id = if tag_id.contains(':') {
            tag_id.to_string()
        } else {
            format!("minecraft:{tag_id}")
        };
        cat_map
            .get(&full_id)
            .or_else(|| cat_map.get(tag_id))
            .map(|e| e.values.clone())
    }

    #[must_use]
    pub fn get_tags_for_category(&self, category: &str) -> HashMap<String, Vec<String>> {
        let guard = self
            .tags
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(category).map_or_else(HashMap::new, |cat_map| {
            cat_map
                .iter()
                .map(|(k, v)| (k.clone(), v.values.clone()))
                .collect()
        })
    }

    pub fn get_advancement(
        &self,
        id: &str,
    ) -> Option<advancement_loader::DynamicAdvancementDefinition> {
        self.advancements
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    pub fn get_advancement_ids(&self) -> Vec<String> {
        self.advancements
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .keys()
            .cloned()
            .collect()
    }

    pub fn get_loaded_packs(&self) -> Vec<LoadedDatapack> {
        self.loaded_packs
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn get_functions(&self) -> HashMap<String, Vec<String>> {
        self.functions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|(name, lines)| (name.clone(), lines.to_vec()))
            .collect()
    }

    pub fn get_test_instance(&self, name: &str) -> Option<TestInstance> {
        self.test_instances
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(name)
            .cloned()
    }

    pub fn get_test_instance_names(&self) -> Vec<String> {
        let test_instances = self
            .test_instances
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = test_instances.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    #[must_use]
    pub fn get_context_int_provider(&self, id: &str) -> Option<NbtTag> {
        self.context_int_providers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    #[must_use]
    pub fn get_context_float_provider(&self, id: &str) -> Option<NbtTag> {
        self.context_float_providers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    #[must_use]
    pub fn get_context_int_provider_names(&self) -> Vec<String> {
        let providers = self
            .context_int_providers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = providers.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    #[must_use]
    pub fn get_context_float_provider_names(&self) -> Vec<String> {
        let providers = self
            .context_float_providers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = providers.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    pub fn insert_context_int_provider(&self, id: String, tag: NbtTag) {
        self.context_int_providers
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id, tag);
    }

    pub fn insert_context_float_provider(&self, id: String, tag: NbtTag) {
        self.context_float_providers
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id, tag);
    }

    #[must_use]
    pub fn get_loot_table(&self, key: &str) -> Option<LootTableHandle> {
        let full_key = if key.contains(':') {
            key.to_string()
        } else {
            format!("minecraft:{key}")
        };

        {
            let plugin = self
                .plugin_loot_tables
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !plugin.is_empty()
                && let Some(table) = plugin.get(&full_key)
            {
                return Some(LootTableHandle::Dynamic(table.clone()));
            }
        }

        let guard = self
            .loot_tables
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(table) = guard.get(&full_key).or_else(|| guard.get(key)) {
            return Some(LootTableHandle::Dynamic(table.clone()));
        }

        pumpkin_data::loot_table::get_loot_table(key)
            .or_else(|| pumpkin_data::loot_table::get_loot_table(&full_key))
            .map(|table| LootTableHandle::vanilla(table, &full_key))
    }

    #[must_use]
    pub fn get_loot_table_names(&self) -> Vec<String> {
        let guard = self
            .loot_tables
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = guard.keys().cloned().collect();
        names.extend(pumpkin_data::loot_table::loot_table_names().map(str::to_string));
        names.sort_unstable();
        names.dedup();
        names
    }

    /// Registers (or replaces) a plugin loot table from vanilla loot table JSON.
    pub fn register_plugin_loot_table(&self, key: &str, json: &str) -> Result<(), String> {
        if !key.contains(':') {
            return Err(format!("loot table id `{key}` needs a namespace"));
        }
        let table = loot_table_loader::parse_loot_table(json)
            .ok_or_else(|| format!("loot table `{key}` is not valid loot table JSON"))?;
        self.plugin_loot_tables
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.to_string(), Arc::new(table));
        Ok(())
    }

    /// Gives the server the enchantments of the datapacks and plugins, which add entries to the
    /// built-in ones or replace them. Run after the registries and tags are applied: entries are
    /// looked up by network id and tags by name.
    fn apply_enchantments(&self) {
        crate::enchantment::EnchantmentHelper::install_item_requirement_test();
        let datapacks = self
            .enchantments
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let plugins = self
            .plugin_enchantments
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let errors = pumpkin_data::enchantment_loader::set_loaded(
            datapacks
                .iter()
                .chain(plugins.iter())
                .map(|(id, json)| (id.as_str(), json)),
            &|id| pumpkin_data::dynamic_registry::raw_id("enchantment", id),
            &|id| self.get_predicate(id),
        );
        for error in errors {
            error!("Couldn't load enchantment {error}");
        }
    }

    fn merge_plugin_entries(
        into: &mut HashMap<String, HashMap<String, RegistryEntryData>>,
        plugin: &HashMap<String, HashMap<String, RegistryEntryData>>,
    ) {
        for (registry, entries) in plugin {
            let target = into.entry(registry.clone()).or_default();
            for (id, entry) in entries {
                target.insert(id.clone(), entry.clone());
            }
        }
    }

    /// Adds an entry to a synced registry (vanilla datapack JSON for that registry, such as a
    /// `trim_material`, `trim_pattern`, `jukebox_song` or `painting_variant`). Players who
    /// join afterwards get it with the other registries, so register entries while loading.
    pub fn register_plugin_registry_entry(
        &self,
        registry: &str,
        id: &str,
        json: &str,
    ) -> Result<(), String> {
        let registry = pumpkin_data::dynamic_registry::full_name(registry);
        if !id.contains(':') || id.starts_with("minecraft:") {
            return Err(format!("entry id `{id}` needs the plugin's own namespace"));
        }
        if !self
            .dynamic_registry_manager
            .get_synced_registries()
            .iter()
            .any(|r| pumpkin_data::dynamic_registry::full_name(&r.registry_id) == registry)
        {
            return Err(format!("`{registry}` is not a synced registry"));
        }
        if self.dynamic_registry_manager.contains_entry(&registry, id) {
            return Err(format!("`{id}` is already in `{registry}`"));
        }
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|error| format!("invalid JSON: {error}"))?;
        if !value.is_object() {
            return Err("the entry must be a JSON object".to_string());
        }
        let entry = RegistryEntryData {
            entry_id: id.to_string(),
            data: Some(dynamic_registry_loader::json_to_registry_nbt_bytes(&value)),
        };
        let mut plugin = self
            .plugin_registry_entries
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        plugin
            .entry(registry.clone())
            .or_default()
            .insert(id.to_string(), entry);
        let mut all = self
            .dynamic_registries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        Self::merge_plugin_entries(&mut all, &plugin);
        drop(plugin);
        self.dynamic_registry_manager.apply_custom_registries(&all);
        // Datapack tags may name the new entry.
        self.apply_tags();
        if registry == "minecraft:enchantment" {
            self.plugin_enchantments
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(id.to_string(), value);
            self.apply_enchantments();
        }
        Ok(())
    }

    /// Removes a plugin loot table. Returns whether it existed.
    pub fn unregister_plugin_loot_table(&self, key: &str) -> bool {
        self.plugin_loot_tables
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(key)
            .is_some()
    }

    pub fn insert_loot_table(&self, key: String, table: Arc<DynamicLootTable>) {
        self.loot_tables
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key, table);
    }

    #[must_use]
    pub fn get_damage_type(&self, id: &str) -> Option<DamageType> {
        let guard = self
            .damage_types
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let full_id = if id.contains(':') {
            id.to_string()
        } else {
            format!("minecraft:{id}")
        };
        guard
            .get(&full_id)
            .or_else(|| guard.get(id))
            .map(|e| e.damage_type)
    }

    #[must_use]
    pub fn get_damage_type_names(&self) -> Vec<String> {
        let guard = self
            .damage_types
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names: Vec<_> = guard.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    #[must_use]
    pub fn get_damage_type_registry_map(&self) -> HashMap<String, DamageTypeEntry> {
        self.damage_types
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    #[must_use]
    pub fn get_all_damage_type_registry_entries(&self) -> Vec<RegistryEntryData> {
        let guard = self
            .damage_types
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut entries: Vec<RegistryEntryData> = guard
            .values()
            .map(DamageTypeEntry::to_registry_entry)
            .collect();
        entries.sort_by(|a, b| a.entry_id.cmp(&b.entry_id));
        entries
    }

    #[must_use]
    pub fn merge_damage_type_entries(
        &self,
        vanilla_entries: &[RegistryEntryData],
    ) -> Vec<RegistryEntryData> {
        let guard = self
            .damage_types
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        merge_damage_type_entries(vanilla_entries, &guard)
    }

    #[must_use]
    pub fn merge_registry_entries(
        &self,
        registry_id: &str,
        vanilla_entries: &[RegistryEntryData],
    ) -> Vec<RegistryEntryData> {
        let guard = self
            .dynamic_registries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let custom = guard
            .get(registry_id)
            .or_else(|| guard.get(&format!("minecraft:{registry_id}")))
            .or_else(|| {
                registry_id
                    .strip_prefix("minecraft:")
                    .and_then(|r| guard.get(r))
            });
        custom.map_or_else(
            || vanilla_entries.iter().map(clone_registry_entry).collect(),
            |custom| {
                dynamic_registry_loader::merge_dynamic_registry_entries(vanilla_entries, custom)
            },
        )
    }

    #[must_use]
    pub fn get_custom_registry_entry(
        &self,
        registry_id: &str,
        entry_id: &str,
    ) -> Option<RegistryEntryData> {
        let guard = self
            .dynamic_registries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let custom_map = guard
            .get(registry_id)
            .or_else(|| guard.get(&format!("minecraft:{registry_id}")))
            .or_else(|| {
                registry_id
                    .strip_prefix("minecraft:")
                    .and_then(|r| guard.get(r))
            })?;
        custom_map.get(entry_id).map(clone_registry_entry)
    }

    #[must_use]
    pub fn get_custom_registry_entries(&self, registry_id: &str) -> Vec<RegistryEntryData> {
        let guard = self
            .dynamic_registries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let custom_map = guard
            .get(registry_id)
            .or_else(|| guard.get(&format!("minecraft:{registry_id}")))
            .or_else(|| {
                registry_id
                    .strip_prefix("minecraft:")
                    .and_then(|r| guard.get(r))
            });
        custom_map.map_or_else(Vec::new, |entries| {
            let mut list: Vec<_> = entries.values().map(clone_registry_entry).collect();
            list.sort_by(|a, b| a.entry_id.cmp(&b.entry_id));
            list
        })
    }

    /// Applies datapack generator overrides to the dimensions opened at startup.
    pub(crate) fn resolve_dimensions(
        mut dimensions: Dimensions,
        mut dimension_definitions: HashMap<String, serde_json::Value>,
        enabled: &[pumpkin_data::dimension::Dimension],
    ) -> Result<Dimensions, WorldInfoError> {
        for dimension in enabled {
            let id = dimension.minecraft_name;
            let Some(definition) = dimension_definitions.remove(id) else {
                continue;
            };
            let invalid = |message| {
                WorldInfoError::DeserializationError(format!(
                    "Datapack dimension '{id}': {message}"
                ))
            };
            let resolved: pumpkin_world::world_info::Dimension =
                serde_json::from_value(definition).map_err(|error| invalid(error.to_string()))?;

            if resolved.dimension_type != id {
                return Err(invalid(format!(
                    "expected dimension type '{id}', found '{}'",
                    resolved.dimension_type
                )));
            }
            if resolved.generator.generator_type == "minecraft:flat"
                && resolved
                    .generator
                    .settings
                    .as_ref()
                    .and_then(GeneratorSettings::as_flat_settings)
                    .is_none()
            {
                return Err(invalid("expected valid minecraft:flat settings".to_owned()));
            }
            dimensions.insert(id.to_owned(), resolved);
        }
        Ok(dimensions)
    }

    #[must_use]
    pub fn get_dynamic_registry_ids(&self) -> Vec<String> {
        let guard = self
            .dynamic_registries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut ids: Vec<_> = guard.keys().cloned().collect();
        ids.sort();
        ids
    }

    #[must_use]
    pub fn get_dynamic_registry_raw_id(&self, registry_id: &str, entry_id: &str) -> Option<u32> {
        self.dynamic_registry_manager
            .get_raw_id(registry_id, entry_id)
    }

    #[must_use]
    pub fn get_dynamic_registry_entry_id(&self, registry_id: &str, raw_id: u32) -> Option<String> {
        self.dynamic_registry_manager
            .get_entry_id(registry_id, raw_id)
    }

    #[must_use]
    pub fn get_dynamic_registry_entry_data(
        &self,
        registry_id: &str,
        entry_id: &str,
    ) -> Option<Box<[u8]>> {
        self.dynamic_registry_manager
            .get_entry_data(registry_id, entry_id)
    }

    #[must_use]
    pub fn get_dynamic_registry_entries(&self, registry_id: &str) -> Vec<RegistryEntryData> {
        self.dynamic_registry_manager
            .get_registry_entries(registry_id)
    }

    #[must_use]
    pub fn has_dynamic_registry_entry(&self, registry_id: &str, entry_id: &str) -> bool {
        self.dynamic_registry_manager
            .contains_entry(registry_id, entry_id)
    }

    #[must_use]
    pub fn get_all_synced_registries(&self) -> Vec<pumpkin_data::registry::Registry> {
        self.dynamic_registry_manager.get_synced_registries()
    }

    /// The trade set `key` with its trades (vanilla ones unless a datapack replaced them).
    #[must_use]
    pub fn get_trade_set(&self, key: &str) -> Option<ResolvedTradeSet> {
        let registry = self
            .trade_registry
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        registry.resolve_trade_set(key)
    }

    /// Returns datapack test instances in the protocol's synced-registry entry format.
    /// The vanilla Test Instance Block renderer resolves required/padding/base rotation
    /// through this registry using the controller's `data.test` resource key.
    pub fn get_test_instance_registry_entries(&self) -> Vec<RegistryEntryData> {
        let test_instances = self
            .test_instances
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut entries: Vec<_> = test_instances
            .iter()
            .map(|(id, instance)| to_registry_entry(id.clone(), instance))
            .collect();
        entries.sort_unstable_by(|left, right| left.entry_id.cmp(&right.entry_id));
        entries
    }

    /// Returns the list of known packs for client configuration / pack synchronization,
    /// matching vanilla's `server.getResourceManager().listPacks().flatMap(p -> p.location().knownPackInfo().stream())`.
    pub fn get_known_packs<'a>(
        &self,
        server: &Server,
        server_version: &'a str,
        loaded_packs: &'a [LoadedDatapack],
    ) -> Vec<pumpkin_protocol::KnownPack<'a>> {
        use pumpkin_protocol::KnownPack;

        let mut known_packs = Vec::new();

        // 1. Primary vanilla core pack
        known_packs.push(KnownPack {
            namespace: "minecraft",
            id: "core",
            version: server_version,
        });

        // 2. Built-in feature packs that are enabled, vanilla `KnownPack.vanilla(id)`
        let enabled_packs = Self::get_enabled_packs(server);
        for pack_name in &enabled_packs {
            let Some(feature_pack) = loaded_packs
                .iter()
                .find(|pack| pack.id == *pack_name && !pack.id.starts_with("file/"))
            else {
                continue;
            };
            let pack = KnownPack {
                namespace: "minecraft",
                id: &feature_pack.id,
                version: server_version,
            };
            if !known_packs
                .iter()
                .any(|p| p.namespace == pack.namespace && p.id == pack.id)
            {
                known_packs.push(pack);
            }
        }

        // 3. Loaded packs with known_pack info from pack.mcmeta
        for pack in loaded_packs {
            for kp in &pack.known_packs {
                let p = KnownPack {
                    namespace: &kp.namespace,
                    id: &kp.id,
                    version: &kp.version,
                };
                if !known_packs.iter().any(|existing| {
                    existing.namespace == p.namespace
                        && existing.id == p.id
                        && existing.version == p.version
                }) {
                    known_packs.push(p);
                }
            }
        }

        known_packs
    }

    /// Vanilla `WorldDataConfiguration.enabledFeatures`: fixed when the world loads.
    #[must_use]
    pub fn get_enabled_features(server: &Server) -> Vec<&'static str> {
        server
            .level_info
            .load()
            .enabled_features
            .iter()
            .filter_map(|feature| feature_flags::ALL.iter().find(|flag| **flag == feature))
            .copied()
            .collect()
    }

    #[must_use]
    pub fn is_feature_enabled(server: &Server, feature: &str) -> bool {
        server.level_info.load().is_feature_enabled(feature)
    }

    /// The flags `pack` requests that this world doesn't have; vanilla won't enable it then.
    /// `None` when vanilla can't read the pack at all.
    #[must_use]
    pub fn missing_features(server: &Server, pack: &str) -> Option<Vec<&'static str>> {
        if Self::is_embedded_pack(pack) {
            return Some(Vec::new());
        }
        let available = available_packs(&server.basic_config.get_world_path(), false);
        let pack = available.iter().find(|available| available.id == pack)?;
        Some(missing_flags(
            &pack.requested_features,
            &server.level_info.load().enabled_features,
        ))
    }

    /// Vanilla `DataPackCommand.getPack`: a feature pack that requests flags can't be disabled.
    #[must_use]
    pub fn is_feature_pack(pack: &str) -> bool {
        feature_packs().iter().any(|feature_pack| {
            feature_pack.id == pack && !feature_pack.requested_features.is_empty()
        })
    }

    /// Vanilla `MinecraftServer.configurePackRepository`: the packs and features `level` runs
    /// with. A new world allows every feature, an existing one only the features it was saved
    /// with, which it also keeps.
    pub fn configure_world_packs(world_path: &Path, level: &mut LevelData, new_world: bool) {
        let available = available_packs(world_path, true);
        let legacy = !new_world && level.enabled_features_missing;
        if legacy {
            enable_legacy_pack_features(level, &available);
        }
        let saved: Vec<&'static str> = level
            .enabled_features
            .iter()
            .filter_map(|feature| {
                let flag = feature_flags::ALL.iter().find(|flag| **flag == feature);
                if flag.is_none() {
                    warn!("Unknown feature flag: {feature}");
                }
                flag.copied()
            })
            .collect();
        let allowed: Vec<&'static str> = if new_world {
            feature_flags::ALL.to_vec()
        } else {
            saved.clone()
        };
        let forced = if new_world { Vec::new() } else { saved };

        let features_of = |id: &str| {
            available
                .iter()
                .find(|pack| pack.id == id)
                .map(|pack| pack.requested_features.as_slice())
        };
        let mut selected: Vec<String> = Vec::new();
        for id in &level.data_packs.enabled {
            if selected.contains(id) {
                continue;
            }
            if features_of(id).is_some() {
                selected.push(id.clone());
            } else if let Some(pack) = legacy_feature_pack(id, &available).filter(|_| legacy) {
                // Takes the alias's place, so the pack keeps its load order.
                if !selected.contains(&pack.id) {
                    info!("Using feature pack {} for data pack {id}", pack.id);
                    selected.push(pack.id.clone());
                }
            } else if is_world_archive_pack(world_path, id) {
                warn!("Can't load data pack {id}, Pumpkin only loads folder packs");
                selected.push(id.clone());
            } else if !Self::is_embedded_pack(id) {
                warn!("Missing data pack {id}");
            }
        }
        for pack in &available {
            let id = &pack.id;
            if level.data_packs.disabled.contains(id) {
                continue;
            }
            let is_selected = selected.contains(id);
            let missing = missing_flags(&pack.requested_features, &allowed);
            if !is_selected && pack.source.should_add_automatically() {
                if missing.is_empty() {
                    info!("Found new data pack {id}, loading it automatically");
                    selected.push(id.clone());
                } else {
                    info!(
                        "Found new data pack {id}, but can't load it due to missing features {}",
                        missing.join(", ")
                    );
                }
            }
            if is_selected && !missing.is_empty() {
                warn!(
                    "Pack {id} requires features {} that are not enabled for this world, disabling pack.",
                    missing.join(", ")
                );
                selected.retain(|pack| pack != id);
            }
        }
        if selected.is_empty() {
            info!("No datapacks selected, forcing vanilla");
            selected.push(DEFAULT_ENABLED_DATA_PACK.to_owned());
        }

        enable_forced_feature_packs(&mut selected, &forced, &available);

        let mut features = vec![feature_flags::VANILLA];
        for feature in selected
            .iter()
            .filter_map(|id| features_of(id))
            .flatten()
            .chain(&forced)
        {
            if !features.contains(feature) {
                features.push(feature);
            }
        }
        level.data_packs.disabled = disabled_packs(
            world_path,
            &available,
            &selected,
            &level.data_packs.disabled,
        );
        level.data_packs.enabled = selected;
        level.enabled_features = features.into_iter().map(str::to_owned).collect();
    }

    /// Loads a Java Edition structure NBT from the currently enabled datapacks.
    ///
    /// Structure identifiers are resource locations such as
    /// `minecraft:village/plains/houses/plains_small_house_1`. Both the current
    /// `structure` directory and the legacy `structures` directory are checked.
    pub async fn load_structure(&self, resource_location: &str) -> Result<NbtCompound, String> {
        let (namespace, path) = parse_structure_resource_location(resource_location)?;

        let nbt_path = {
            let loaded_packs = self
                .loaded_packs
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);

            let mut nbt_path = None;

            // Runtime datapacks override embedded resources.
            'packs: for pack in loaded_packs.iter().rev() {
                for root in pack.roots.iter().rev() {
                    for structure_dir in ["structure", "structures"] {
                        let candidate = root
                            .join("data")
                            .join(namespace)
                            .join(structure_dir)
                            .join(format!("{path}.nbt"));

                        if candidate.is_file() {
                            nbt_path = Some(candidate);
                            break 'packs;
                        }
                    }
                }
            }

            nbt_path
        };

        if let Some(nbt_path) = nbt_path {
            let display_path = nbt_path.display().to_string();

            return tokio::task::spawn_blocking(move || {
                let file = fs::File::open(&nbt_path).map_err(|error| {
                    format!("Failed to open structure '{display_path}': {error}")
                })?;

                read_gzip_compound_tag(file)
                    .map_err(|error| format!("Failed to parse structure '{display_path}': {error}"))
            })
            .await
            .map_err(|error| format!("Structure loader task failed: {error}"))?;
        }

        // Fall back to compile-time embedded structures.
        let structure_id = format!("{namespace}:{path}");

        if let Some(template) =
            pumpkin_world::generation::structure::template::get_template(&structure_id)
        {
            return Ok(template.save());
        }

        Err(format!(
            "Structure '{resource_location}' was not found in any enabled datapack or embedded resources"
        ))
    }

    pub fn get_function_names(&self) -> Vec<String> {
        let fns = self
            .functions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let tags = self
            .function_tags
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut names = Vec::with_capacity(fns.len() + tags.len());
        names.extend(fns.keys().cloned());
        for tag in tags.keys() {
            names.push(format!("#{tag}"));
        }
        names
    }

    /// Vanilla `ServerFunctionLibrary.reload` / `CommandFunction.fromLines`: parses every command
    /// of every function with the compilation source (game master permissions) and drops a
    /// function whose command does not parse (`Failed to load function`). Macro lines are
    /// parsed when they are instantiated. Runs once commands are registered (plugins included).
    pub fn validate_functions(&self, server: &Arc<Server>) {
        let source = server.function_compilation_source();
        let dispatcher = server.command_dispatcher.load();
        let mut functions = self
            .functions
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        functions.retain(|id, lines| {
            for line in lines.iter().filter(|line| !line.starts_with('$')) {
                let parsed = dispatcher.parse_input(line, &source);
                if let Err(error) = dispatcher.validate(parsed) {
                    tracing::error!(
                        "Failed to load function {id}: Whilst parsing command '{line}': {}",
                        error.message.get_text()
                    );
                    return false;
                }
            }
            true
        });
    }

    /// Vanilla `ServerFunctionManager.execute` for every function of a function or function
    /// tag (tick/load tags, advancement rewards, `run_function` enchantment effects, the plugin
    /// API): each function gets its own execution context with no result callback, or waits
    /// behind the running command when one runs. A macro function without arguments fails to
    /// instantiate and is skipped. Returns the commands run.
    pub fn execute_function(
        &self,
        server: &Arc<Server>,
        source: &CommandSource,
        name: &str,
    ) -> Result<usize, FunctionRunError> {
        let functions = self.resolve_functions(name)?;
        let source = source
            .clone()
            .with_command_result_taker(ResultValueTaker::new());
        let mut total_executed = 0;
        for function in &functions {
            let Ok(lines) = self.instantiate(server, function, None) else {
                continue;
            };
            total_executed +=
                frame::execute_in_context(&source, ResultValueTaker::new(), |frame| {
                    frame::queue_call_function(
                        frame,
                        server.clone(),
                        source.clone(),
                        lines,
                        source.command_result_taker.clone(),
                        false,
                    );
                });
        }
        Ok(total_executed)
    }

    /// Vanilla `CommandFunction.instantiate`: the function's lines with the macro `args`
    /// substituted. Like `MacroFunction`, a substituted line that does not parse fails the
    /// instantiation (`commands.function.error.parse`), and the last 8 instantiations of each
    /// macro function are kept so they are not checked again.
    pub fn instantiate(
        &self,
        server: &Arc<Server>,
        function: &ResolvedFunction,
        args: Option<&NbtCompound>,
    ) -> Result<Arc<[String]>, FunctionRunError> {
        let lines = match function_loader::instantiate(&function.id, &function.lines, args)? {
            std::borrow::Cow::Borrowed(_) => return Ok(function.lines.clone()),
            std::borrow::Cow::Owned(lines) => lines,
        };
        let mut cache = self
            .macro_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entries = cache.entry(function.id.clone()).or_default();
        if let Some(index) = entries.iter().position(|cached| **cached == *lines) {
            // `getAndMoveToLast`
            let cached = entries
                .remove(index)
                .unwrap_or_else(|| lines.clone().into());
            entries.push_back(cached.clone());
            return Ok(cached);
        }
        drop(cache);

        let source = server.function_compilation_source();
        let dispatcher = server.command_dispatcher.load();
        for (template, line) in function.lines.iter().zip(lines.iter()) {
            if !template.starts_with('$') {
                continue;
            }
            let parsed = dispatcher.parse_input(line, &source);
            if let Err(error) = dispatcher.validate(parsed) {
                let key = pumpkin_data::translation::java::COMMANDS_FUNCTION_ERROR_PARSE;
                return Err(FunctionRunError::Instantiation {
                    id: function.id.clone(),
                    message: pumpkin_util::text::TextComponent::translate_cross(
                        key,
                        key,
                        [
                            pumpkin_util::text::TextComponent::text(function.id.clone()),
                            pumpkin_util::text::TextComponent::text(line.clone()),
                            error.message,
                        ],
                    ),
                });
            }
        }

        let lines: Arc<[String]> = lines.into();
        let mut cache = self
            .macro_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entries = cache.entry(function.id.clone()).or_default();
        if entries.len() >= 8 {
            entries.pop_front();
        }
        entries.push_back(lines.clone());
        Ok(lines)
    }

    /// Resolves a function id or `#tag` to the functions it runs, in order.
    pub fn resolve_functions(&self, name: &str) -> Result<Vec<ResolvedFunction>, FunctionRunError> {
        let (functions_to_run, is_tag) = if let Some(tag_name) = name.strip_prefix('#') {
            let tags = self
                .function_tags
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(fns) = tags.get(tag_name) else {
                return Err(FunctionRunError::Unknown(format!(
                    "Unknown function tag: #{tag_name}"
                )));
            };
            (fns.clone(), true)
        } else {
            (vec![name.to_string()], false)
        };

        let all_fns = self
            .functions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut functions = Vec::with_capacity(functions_to_run.len());
        for fn_id in functions_to_run {
            let Some(lines) = all_fns.get(&fn_id) else {
                if !is_tag {
                    return Err(FunctionRunError::Unknown(format!(
                        "Unknown function: {fn_id}"
                    )));
                }
                continue;
            };
            functions.push(ResolvedFunction {
                lines: Arc::clone(lines),
                id: fn_id,
            });
        }
        Ok(functions)
    }

    /// Runs `visit` on the lines of every function `name` resolves to.
    #[cfg(test)]
    fn visit_function_lines(
        &self,
        name: &str,
        mut visit: impl FnMut(&str),
    ) -> Result<usize, FunctionRunError> {
        let mut total_executed = 0;
        for function in self.resolve_functions(name)? {
            for line in function.lines.iter() {
                visit(line);
                total_executed += 1;
            }
        }
        Ok(total_executed)
    }

    #[must_use]
    pub fn is_embedded_pack(name: &str) -> bool {
        pumpkin_world::generation::structure::template::all_embedded_datapack_names()
            .contains(&name)
    }

    pub fn get_all_known_packs(server: &Server) -> Vec<String> {
        let mut packs: Vec<String> =
            pumpkin_world::generation::structure::template::all_embedded_datapack_names()
                .iter()
                .map(|name| (*name).to_owned())
                .collect();

        for pack in available_packs(&server.basic_config.get_world_path(), false) {
            if !packs.contains(&pack.id) {
                packs.push(pack.id);
            }
        }
        packs
    }

    pub fn get_enabled_packs(server: &Server) -> Vec<String> {
        // Compile-time embedded datapacks cannot be disabled at runtime, so
        // expose them as permanently enabled.
        let mut packs: Vec<String> =
            pumpkin_world::generation::structure::template::all_embedded_datapack_names()
                .iter()
                .map(|name| (*name).to_owned())
                .collect();

        // Zip packs stay in `level.dat` for vanilla, but Pumpkin can't load them.
        let world_path = server.basic_config.get_world_path();
        for pack in &server.level_info.load().data_packs.enabled {
            if !is_world_archive_pack(&world_path, pack)
                && !packs.iter().any(|existing| existing == pack)
            {
                packs.push(pack.clone());
            }
        }

        packs
    }

    pub fn get_available_packs(server: &Server) -> Vec<String> {
        let enabled = Self::get_enabled_packs(server);
        let level_info = server.level_info.load();
        // Vanilla lists only packs this world's features allow.
        available_packs(&server.basic_config.get_world_path(), false)
            .into_iter()
            .filter(|pack| {
                !enabled.contains(&pack.id)
                    && missing_flags(&pack.requested_features, &level_info.enabled_features)
                        .is_empty()
            })
            .map(|pack| pack.id)
            .collect()
    }

    pub fn find_pack_name(server: &Server, input: &str) -> Option<String> {
        Self::resolve_pack_name(&Self::get_all_known_packs(server), input)
    }

    /// The pack `/datapack disable` targets. Vanilla drops a pack that became unreadable from the
    /// selection on reload, but Pumpkin keeps it in `DataPacks.Enabled`, so it stays removable.
    pub fn find_pack_to_disable(server: &Server, input: &str) -> Option<String> {
        Self::find_pack_name(server, input)
            .or_else(|| Self::resolve_pack_name(&Self::get_enabled_packs(server), input))
    }

    /// Resolves `input` to one of `known`, also matching a world pack's name without `file/`.
    fn resolve_pack_name(known: &[String], input: &str) -> Option<String> {
        if let Some(p) = known.iter().find(|p| *p == input) {
            return Some(p.clone());
        }
        let file_input = format!("file/{input}");
        if let Some(p) = known.iter().find(|p| **p == file_input) {
            return Some(p.clone());
        }
        if let Some(p) = known
            .iter()
            .find(|p| p.strip_prefix("file/") == Some(input))
        {
            return Some(p.clone());
        }
        None
    }

    pub fn get_pack_info(server: &Server, name_or_id: &str) -> Option<DatapackInfo> {
        let resolved_name = Self::find_pack_name(server, name_or_id)?;
        let enabled_packs = Self::get_enabled_packs(server);
        let loaded = server.datapack_manager.get_loaded_packs();
        Some(Self::pack_info(
            server,
            &resolved_name,
            &enabled_packs,
            &loaded,
        ))
    }

    /// Details of the known pack `resolved_name`.
    fn pack_info(
        server: &Server,
        resolved_name: &str,
        enabled_packs: &[String],
        loaded: &[LoadedDatapack],
    ) -> DatapackInfo {
        let is_enabled = enabled_packs.iter().any(|pack| pack == resolved_name);
        if let Some(pack) = loaded.iter().find(|p| p.id == resolved_name) {
            return DatapackInfo {
                id: pack.id.clone(),
                name: pack.name.clone(),
                description: pack.description.clone(),
                pack_format: pack.pack_format,
                is_enabled,
                recipe_count: pack.recipe_count,
                function_count: pack.function_count,
            };
        }

        let (id, name, description, pack_format) = if resolved_name == "vanilla" {
            (
                "vanilla".to_string(),
                "vanilla".to_string(),
                "The default data pack".to_string(),
                DATA_PACK_FORMAT,
            )
        } else if Self::is_embedded_pack(resolved_name) {
            (
                resolved_name.to_owned(),
                resolved_name.to_owned(),
                format!("Embedded datapack: {resolved_name}"),
                DATA_PACK_FORMAT,
            )
        } else if let Some(stripped) = resolved_name.strip_prefix("file/") {
            let pack_path = server
                .basic_config
                .get_world_path()
                .join("datapacks")
                .join(stripped);
            let (desc, format, _) =
                read_pack_mcmeta(&pack_files::pack_dir(&pack_path).unwrap_or(pack_path));
            (resolved_name.to_owned(), stripped.to_string(), desc, format)
        } else {
            (
                resolved_name.to_owned(),
                resolved_name.to_owned(),
                format!("Bundled datapack: {resolved_name}"),
                DATA_PACK_FORMAT,
            )
        };

        DatapackInfo {
            id,
            name,
            description,
            pack_format,
            is_enabled,
            recipe_count: 0,
            function_count: 0,
        }
    }

    /// Details of `packs`, already resolved ids, without rescanning the packs per entry.
    fn pack_infos(server: &Server, packs: &[String]) -> Vec<DatapackInfo> {
        let enabled_packs = Self::get_enabled_packs(server);
        let loaded = server.datapack_manager.get_loaded_packs();
        packs
            .iter()
            .map(|pack| Self::pack_info(server, pack, &enabled_packs, &loaded))
            .collect()
    }

    pub fn list_all_packs(server: &Server) -> Vec<DatapackInfo> {
        Self::pack_infos(server, &Self::get_all_known_packs(server))
    }

    pub fn list_enabled_packs(server: &Server) -> Vec<DatapackInfo> {
        Self::pack_infos(server, &Self::get_enabled_packs(server))
    }

    pub fn list_available_packs(server: &Server) -> Vec<DatapackInfo> {
        Self::pack_infos(server, &Self::get_available_packs(server))
    }

    pub fn is_pack_enabled(server: &Server, name: &str) -> bool {
        let Some(resolved) = Self::find_pack_name(server, name) else {
            return false;
        };
        Self::get_enabled_packs(server).contains(&resolved)
    }

    pub fn enable_pack(
        server: &Arc<Server>,
        name: &str,
        position: DatapackEnablePosition,
    ) -> Result<(), String> {
        let Some(resolved_name) = Self::find_pack_name(server, name) else {
            return Err(format!("Unknown datapack '{name}'"));
        };

        let enabled = Self::get_enabled_packs(server);
        if enabled.contains(&resolved_name) {
            return Err(format!("Datapack '{resolved_name}' is already enabled"));
        }
        let Some(missing) = Self::missing_features(server, &resolved_name) else {
            return Err(format!("Unknown datapack '{resolved_name}'"));
        };
        if !missing.is_empty() {
            return Err(no_flags_error(&resolved_name, &missing));
        }

        let target = resolved_name;
        match position {
            DatapackEnablePosition::First => {
                server.level_info.rcu(|level_info| {
                    let mut new_info = (**level_info).clone();
                    new_info.data_packs.disabled.retain(|p| p != &target);
                    new_info.data_packs.enabled.retain(|p| p != &target);
                    new_info.data_packs.enabled.insert(0, target.clone());
                    new_info
                });
            }
            DatapackEnablePosition::Last => {
                server.level_info.rcu(|level_info| {
                    let mut new_info = (**level_info).clone();
                    new_info.data_packs.disabled.retain(|p| p != &target);
                    new_info.data_packs.enabled.retain(|p| p != &target);
                    new_info.data_packs.enabled.push(target.clone());
                    new_info
                });
            }
            DatapackEnablePosition::Before(existing_name) => {
                let Some(existing_pack) = Self::find_pack_name(server, &existing_name) else {
                    return Err(format!("Unknown existing datapack '{existing_name}'"));
                };
                if !enabled.contains(&existing_pack) {
                    return Err(format!("Datapack '{existing_pack}' is not enabled"));
                }
                server.level_info.rcu(|level_info| {
                    let mut new_info = (**level_info).clone();
                    new_info.data_packs.disabled.retain(|p| p != &target);
                    new_info.data_packs.enabled.retain(|p| p != &target);
                    if let Some(idx) = new_info
                        .data_packs
                        .enabled
                        .iter()
                        .position(|p| p == &existing_pack)
                    {
                        new_info.data_packs.enabled.insert(idx, target.clone());
                    } else {
                        new_info.data_packs.enabled.push(target.clone());
                    }
                    new_info
                });
            }
            DatapackEnablePosition::After(existing_name) => {
                let Some(existing_pack) = Self::find_pack_name(server, &existing_name) else {
                    return Err(format!("Unknown existing datapack '{existing_name}'"));
                };
                if !enabled.contains(&existing_pack) {
                    return Err(format!("Datapack '{existing_pack}' is not enabled"));
                }
                server.level_info.rcu(|level_info| {
                    let mut new_info = (**level_info).clone();
                    new_info.data_packs.disabled.retain(|p| p != &target);
                    new_info.data_packs.enabled.retain(|p| p != &target);
                    if let Some(idx) = new_info
                        .data_packs
                        .enabled
                        .iter()
                        .position(|p| p == &existing_pack)
                    {
                        new_info.data_packs.enabled.insert(idx + 1, target.clone());
                    } else {
                        new_info.data_packs.enabled.push(target.clone());
                    }
                    new_info
                });
            }
        }

        if let Err(err) = server.save_world_info() {
            tracing::error!("Failed to save world info: {err}");
        }

        server.reload_datapacks(server);
        Ok(())
    }

    pub fn disable_pack(server: &Arc<Server>, name: &str) -> Result<(), String> {
        let Some(target_pack) = Self::find_pack_to_disable(server, name) else {
            return Err(format!("Unknown datapack '{name}'"));
        };

        let enabled = Self::get_enabled_packs(server);
        if !enabled.contains(&target_pack) {
            return Err(format!("Datapack '{target_pack}' is not enabled"));
        }

        if Self::is_embedded_pack(&target_pack) {
            return Err(format!(
                "Cannot disable embedded datapack '{target_pack}' because it is compiled into the server"
            ));
        }
        if Self::is_feature_pack(&target_pack) {
            return Err(format!(
                "Pack '{target_pack}' cannot be disabled, since it is part of an enabled flag!"
            ));
        }
        // Vanilla `DataPackCommand.getPack` checks the flags when disabling too.
        if let Some(missing) = Self::missing_features(server, &target_pack)
            && !missing.is_empty()
        {
            return Err(no_flags_error(&target_pack, &missing));
        }

        let target = target_pack;
        server.level_info.rcu(|level_info| {
            let mut new_info = (**level_info).clone();
            new_info.data_packs.enabled.retain(|p| p != &target);
            if !new_info.data_packs.disabled.contains(&target) {
                new_info.data_packs.disabled.push(target.clone());
            }
            new_info
        });

        if let Err(err) = server.save_world_info() {
            tracing::error!("Failed to save world info: {err}");
        }

        server.reload_datapacks(server);
        Ok(())
    }

    pub fn reload(server: &Arc<Server>) -> Result<(), String> {
        server.reload_datapacks(server);
        Ok(())
    }

    /// Runs a function with the game loop source (vanilla `FunctionCallback` for `/schedule`
    /// uses `getGameLoopSender`).
    pub fn execute_function_from_console(
        server: &Arc<Server>,
        name: &str,
    ) -> Result<usize, String> {
        let source = server.game_loop_source();
        server
            .datapack_manager
            .execute_function(server, &source, name)
            .map_err(|error| error.to_string())
    }
}

fn parse_structure_resource_location(resource_location: &str) -> Result<(&str, &str), String> {
    let (namespace, raw_path) = resource_location
        .split_once(':')
        .unwrap_or(("minecraft", resource_location));

    // A component of dots alone (`.`, `..`, `...`) would walk out of the structure folder.
    let dots_only = |component: &str| component.bytes().all(|byte| byte == b'.');
    if namespace.is_empty()
        || dots_only(namespace)
        || !namespace.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-' | b'.')
        })
    {
        return Err(format!(
            "Invalid structure namespace in '{resource_location}'"
        ));
    }

    let path = raw_path.strip_suffix(".nbt").unwrap_or(raw_path);
    if path.is_empty()
        || path
            .split('/')
            .any(|segment| segment.is_empty() || dots_only(segment))
        || !path.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'_' | b'-' | b'.' | b'/')
        })
    {
        return Err(format!("Invalid structure path in '{resource_location}'"));
    }

    Ok((namespace, path))
}

fn build_damage_type_registry(
    mut all_damage_type_defs: HashMap<String, DamageTypeDefinition>,
) -> DamageTypeRegistry {
    let mut damage_type_registry: DamageTypeRegistry = HashMap::new();
    let mut next_custom_id = 51u8;
    let mut static_map: HashMap<String, &'static DamageType> = HashMap::new();
    let mut names = Vec::new();

    let mut sorted_ids: Vec<String> = all_damage_type_defs.keys().cloned().collect();
    sorted_ids.sort();

    for id in sorted_ids {
        let Some(def) = all_damage_type_defs.remove(&id) else {
            continue;
        };
        let path = id.split_once(':').map_or(id.as_str(), |(_, p)| p);
        let numeric_id = pumpkin_data::damage::DamageType::from_name(path)
            .or_else(|| pumpkin_data::damage::DamageType::from_name(&id))
            .map_or_else(
                || {
                    let nid = next_custom_id;
                    next_custom_id = next_custom_id.saturating_add(1);
                    nid
                },
                |vanilla_dt| vanilla_dt.id,
            );

        let dt = damage_type_loader::to_damage_type(numeric_id, &def);
        let nbt_data = damage_type_loader::to_registry_nbt_bytes(&def);
        let leaked_dt = Box::leak(Box::new(dt));
        static_map.insert(id.clone(), leaked_dt);
        static_map.insert(path.to_string(), leaked_dt);
        names.push(id.clone());

        damage_type_registry.insert(
            id.clone(),
            DamageTypeEntry {
                id,
                numeric_id,
                definition: def,
                damage_type: dt,
                nbt_data,
            },
        );
    }

    pumpkin_command::argument_types::resource::register_dynamic_damage_types(
        Box::new(move |req_id: &str| static_map.get(req_id).copied()),
        names,
    );

    damage_type_registry
}

struct PackContentAccumulators<'a> {
    recipes: &'a mut Vec<DynamicRecipe>,
    functions: &'a mut HashMap<String, Vec<String>>,
    function_tags: &'a mut HashMap<String, Vec<String>>,
    test_instances: &'a mut TestInstanceRegistry,
    damage_types: &'a mut HashMap<String, DamageTypeDefinition>,
    context_int_providers: &'a mut ContextProviderRegistry,
    context_float_providers: &'a mut ContextProviderRegistry,
    loot_tables: &'a mut HashMap<String, Arc<DynamicLootTable>>,
    dynamic_registries: &'a mut HashMap<String, HashMap<String, RegistryEntryData>>,
    dimension_definitions: Option<&'a mut HashMap<String, serde_json::Value>>,
    trade_registry: &'a mut TradeRegistry,
    advancements: &'a mut HashMap<String, advancement_loader::DynamicAdvancementDefinition>,
    predicates: &'a mut HashMap<String, serde_json::Value>,
    item_modifiers: &'a mut HashMap<String, serde_json::Value>,
    slot_sources: &'a mut HashMap<String, serde_json::Value>,
    tags: &'a mut HashMap<String, HashMap<String, tag_loader::DynamicTagEntry>>,
    enchantments: &'a mut HashMap<String, serde_json::Value>,
    /// Worldgen JSON the noise routers compile from, by registry (`density_function`, `noise`,
    /// `noise_settings`) and id.
    worldgen: &'a mut HashMap<&'static str, HashMap<String, serde_json::Value>>,
}

#[derive(Default, Clone, Copy)]
struct PackContentCounts {
    recipes: usize,
    functions: usize,
    test_instances: usize,
    damage_types: usize,
    int_providers: usize,
    float_providers: usize,
    loot_tables: usize,
    structures: usize,
    template_pools: usize,
    processor_lists: usize,
    dynamic_registries: usize,
    trade_sets: usize,
    trades: usize,
    trade_tags: usize,
    advancements: usize,
    predicates: usize,
    item_modifiers: usize,
    slot_sources: usize,
    tags: usize,
}

/// The bundled copies of the vanilla jar's `data/minecraft/datapacks`, which hold the feature
/// packs, in lookup order.
fn bundled_datapacks_dirs() -> Vec<PathBuf> {
    let sub = "assets/datapack/data/minecraft/datapacks";
    let mut dirs = vec![
        PathBuf::from(sub),
        PathBuf::from(format!("../{sub}")),
        PathBuf::from(format!("../../{sub}")),
    ];
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        dirs.push(Path::new(&manifest_dir).join(format!("../../{sub}")));
    }
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        dirs.extend(
            exe_dir
                .ancestors()
                .take(5)
                .map(|ancestor| ancestor.join(sub)),
        );
    }
    dirs.retain(|dir| dir.is_dir());
    dirs
}

/// The folder packs in a world's `datapacks` directory, by folder name.
fn world_pack_dirs(datapacks_dir: &Path) -> Vec<(String, PathBuf)> {
    if !datapacks_dir.is_dir() {
        return Vec::new();
    }
    let entries = match fs::read_dir(datapacks_dir) {
        Ok(entries) => entries,
        Err(error) => {
            warn!(
                "Failed to read datapacks directory '{}': {error}",
                datapacks_dir.display()
            );
            return Vec::new();
        }
    };
    entries
        .flatten()
        .filter_map(|entry| {
            Some((
                entry.file_name().to_string_lossy().into_owned(),
                pack_files::pack_dir(&entry.path())?,
            ))
        })
        .collect()
}

/// Loads the enabled world and feature packs in `DataPacks.Enabled` order, so a later pack
/// overrides an earlier one like in vanilla `MultiPackResourceManager`.
fn load_enabled_packs(
    datapacks_dir: &Path,
    enabled_packs: &[String],
    acc: &mut PackContentAccumulators<'_>,
    loaded_packs_vec: &mut Vec<LoadedDatapack>,
) {
    let world_packs = world_pack_dirs(datapacks_dir);
    let feature_packs = feature_packs();
    for id in enabled_packs {
        // Vanilla ids: `minecart_improvements` is a feature pack, `file/minecart_improvements`
        // a world pack.
        let (name, pack_path, kind) = if let Some(name) = id.strip_prefix("file/") {
            let Some((_, path)) = world_packs.iter().find(|(dir, _)| dir == name) else {
                continue;
            };
            if read_pack_features(id, path).is_none() {
                continue;
            }
            (name, path.clone(), "datapack")
        } else if let Some(path) = feature_packs
            .iter()
            .find(|pack| pack.id == *id)
            .and_then(|pack| pack.path.clone())
        {
            (id.as_str(), path, "bundled datapack")
        } else {
            continue;
        };

        let (description, pack_format, known_packs) = read_pack_mcmeta(&pack_path);
        hide_filtered(&pack_files::PackFilter::read(&pack_path), acc);
        let roots = pack_files::pack_roots(&pack_path);
        let counts = load_pack_contents(&roots, acc);
        info!(
            "Loaded {kind} '{name}': {} recipe(s), {} function(s), {} test instance(s), {} damage type(s), {} int provider(s), {} float provider(s), {} loot table(s), {} structure(s), {} template pool(s), {} processor list(s), {} dynamic registry entry/entries, {} trade set(s), {} trade(s), {} advancement(s), {} predicate(s), {} tag(s)",
            counts.recipes,
            counts.functions,
            counts.test_instances,
            counts.damage_types,
            counts.int_providers,
            counts.float_providers,
            counts.loot_tables,
            counts.structures,
            counts.template_pools,
            counts.processor_lists,
            counts.dynamic_registries,
            counts.trade_sets,
            counts.trades,
            counts.advancements,
            counts.predicates,
            counts.tags,
        );
        loaded_packs_vec.push(LoadedDatapack {
            id: id.clone(),
            name: name.to_owned(),
            description,
            pack_format,
            roots,
            recipe_count: counts.recipes,
            function_count: counts.functions,
            known_packs,
        });
    }
}

/// Takes the files `filter` hides out of what the packs below gave (vanilla
/// `FallbackResourceManager.pushFilterOnly`). Hidden vanilla recipes and loot tables are gone as
/// well; the other vanilla files are not hidden.
fn hide_filtered(filter: &pack_files::PackFilter, acc: &mut PackContentAccumulators<'_>) {
    if filter.is_empty() {
        return;
    }
    let shown = |directory: &'static str| move |id: &String| !filter.hides(directory, id, "json");
    acc.recipes.retain(|recipe| {
        recipe
            .recipe_id()
            .is_none_or(|id| !filter.hides("recipe", id, "json"))
    });
    acc.recipes.extend(
        crate::server::recipe::vanilla_recipe_ids()
            .filter(|id| filter.hides("recipe", id, "json"))
            .map(|id| DynamicRecipe::Removed(id.to_string())),
    );
    let loot_table = shown("loot_table");
    acc.loot_tables.retain(|id, _| loot_table(id));
    if let Some(empty) = loot_table_loader::parse_loot_table("{}").map(Arc::new) {
        for name in pumpkin_data::loot_table::loot_table_names() {
            if !loot_table(&name.to_string()) {
                acc.loot_tables.insert(name.to_string(), empty.clone());
            }
        }
    }
    acc.functions
        .retain(|id, _| !filter.hides("function", id, "mcfunction"));
    let function_tag = shown("tags/function");
    acc.function_tags.retain(|id, _| function_tag(id));
    let advancement = shown("advancement");
    acc.advancements.retain(|id, _| advancement(id));
    for (directory, entries) in [
        ("predicate", &mut *acc.predicates),
        ("item_modifier", &mut *acc.item_modifiers),
        ("slot_source", &mut *acc.slot_sources),
        ("enchantment", &mut *acc.enchantments),
        ("trade_set", &mut acc.trade_registry.trade_sets),
        ("villager_trade", &mut acc.trade_registry.trades),
    ] {
        let entry = shown(directory);
        entries.retain(|id, _| entry(id));
    }
    for (category, tags) in acc.tags.iter_mut() {
        let directory = format!("tags/{category}");
        for (id, tag) in tags {
            // The vanilla values are hidden with the others.
            if filter.hides(&directory, id, "json") {
                tag.values.clear();
                tag.optional.clear();
            }
        }
    }
}

/// Loads recipes, functions, function tags, test instances, damage types, context number providers,
/// and loot tables from a single datapack directory, returning per-pack counts as [`PackContentCounts`].
#[allow(clippy::too_many_lines)]
fn load_pack_contents(
    roots: &[PathBuf],
    acc: &mut PackContentAccumulators<'_>,
) -> PackContentCounts {
    let mut counts = PackContentCounts::default();

    for root in roots {
        let Ok(ns_entries) = fs::read_dir(root.join("data")) else {
            continue;
        };
        for ns_entry in ns_entries.flatten() {
            let ns_path = ns_entry.path();
            if !ns_path.is_dir() {
                continue;
            }
            let namespace = ns_entry.file_name().to_string_lossy().to_string();

            // Load recipes
            for recipe_sub in ["recipe", "recipes"] {
                let recipe_dir = ns_path.join(recipe_sub);
                if recipe_dir.is_dir() {
                    load_recipes_from_dir(
                        &namespace,
                        &recipe_dir,
                        acc.recipes,
                        &mut counts.recipes,
                    );
                }
            }

            // Load functions
            for fn_sub in ["function", "functions"] {
                let fn_dir = ns_path.join(fn_sub);
                if fn_dir.is_dir() {
                    let before = acc.functions.len();
                    function_loader::load_functions_from_dir(&namespace, &fn_dir, acc.functions);
                    counts.functions += acc.functions.len() - before;
                }
            }

            // Load tags
            let tags_dir = ns_path.join("tags");
            if tags_dir.is_dir() {
                function_loader::load_function_tags_from_dir(
                    &namespace,
                    &tags_dir,
                    acc.function_tags,
                );
                counts.tags += tag_loader::load_tags_from_dir(&namespace, &tags_dir, acc.tags);
            }
            // Load game test instances
            let test_instance_dir = ns_path.join("test_instance");
            if test_instance_dir.is_dir() {
                counts.test_instances += load_test_instances_from_dir(
                    &namespace,
                    &test_instance_dir,
                    acc.test_instances,
                );
            }

            // Load damage types
            for dt_sub in ["damage_type", "damage_types"] {
                let dt_dir = ns_path.join(dt_sub);
                if dt_dir.is_dir() {
                    counts.damage_types += damage_type_loader::load_damage_types_from_dir(
                        &namespace,
                        &dt_dir,
                        acc.damage_types,
                    );
                }
            }

            // Load context int providers
            for int_sub in ["context_int_provider", "context_int_providers"] {
                let provider_dir = ns_path.join(int_sub);
                if provider_dir.is_dir() {
                    counts.int_providers +=
                        context_provider_loader::load_context_providers_from_dir(
                            &namespace,
                            &provider_dir,
                            acc.context_int_providers,
                        );
                }
            }

            // Load context float providers
            for float_sub in ["context_float_provider", "context_float_providers"] {
                let provider_dir = ns_path.join(float_sub);
                if provider_dir.is_dir() {
                    counts.float_providers +=
                        context_provider_loader::load_context_providers_from_dir(
                            &namespace,
                            &provider_dir,
                            acc.context_float_providers,
                        );
                }
            }

            // Load loot tables
            for lt_sub in ["loot_table", "loot_tables"] {
                let lt_dir = ns_path.join(lt_sub);
                if lt_dir.is_dir() {
                    counts.loot_tables += loot_table_loader::load_loot_tables_from_dir(
                        &namespace,
                        &lt_dir,
                        acc.loot_tables,
                    );
                }
            }

            // Load advancements
            for adv_sub in ["advancement", "advancements"] {
                let adv_dir = ns_path.join(adv_sub);
                if adv_dir.is_dir() {
                    counts.advancements += advancement_loader::load_advancements_from_dir(
                        &namespace,
                        &adv_dir,
                        acc.advancements,
                    );
                }
            }

            // Load predicates
            for pred_sub in ["predicate", "predicates"] {
                let pred_dir = ns_path.join(pred_sub);
                if pred_dir.is_dir() {
                    counts.predicates += predicate_loader::load_predicates_from_dir(
                        &namespace,
                        &pred_dir,
                        acc.predicates,
                    );
                }
            }

            // Load item modifiers
            for im_sub in ["item_modifier", "item_modifiers"] {
                let im_dir = ns_path.join(im_sub);
                if im_dir.is_dir() {
                    counts.item_modifiers += item_modifier_loader::load_item_modifiers_from_dir(
                        &namespace,
                        &im_dir,
                        acc.item_modifiers,
                    );
                }
            }

            // Load slot sources
            for ss_sub in ["slot_source", "slot_sources"] {
                let ss_dir = ns_path.join(ss_sub);
                if ss_dir.is_dir() {
                    counts.slot_sources += slot_source_loader::load_slot_sources_from_dir(
                        &namespace,
                        &ss_dir,
                        acc.slot_sources,
                    );
                }
            }

            // Load structure templates
            for st_sub in ["structure", "structures"] {
                let st_dir = ns_path.join(st_sub);
                if st_dir.is_dir() {
                    counts.structures +=
                        structure_loader::load_structures_from_dir(&namespace, &st_dir);
                }
            }

            // Load worldgen template pools and processor lists
            let worldgen_dir = ns_path.join("worldgen");
            if worldgen_dir.is_dir() {
                let pool_dir = worldgen_dir.join("template_pool");
                if pool_dir.is_dir() {
                    counts.template_pools +=
                        structure_loader::load_template_pools_from_dir(&namespace, &pool_dir);
                }
                let proc_dir = worldgen_dir.join("processor_list");
                if proc_dir.is_dir() {
                    counts.processor_lists +=
                        structure_loader::load_processor_lists_from_dir(&namespace, &proc_dir);
                }
                for registry in pumpkin_world::generation::datapack::REGISTRIES {
                    let dir = worldgen_dir.join(registry);
                    if dir.is_dir() {
                        load_json_dir(
                            &namespace,
                            &dir,
                            &dir,
                            acc.worldgen.entry(registry).or_default(),
                        );
                    }
                }
            }

            // The server reads enchantments from their JSON.
            let enchantment_dir = ns_path.join("enchantment");
            if enchantment_dir.is_dir() {
                load_json_dir(
                    &namespace,
                    &enchantment_dir,
                    &enchantment_dir,
                    acc.enchantments,
                );
            }

            // Load dynamic registry entries (wolf_variant, cat_variant, frog_variant, instrument,
            // trim_material, trim_pattern, banner_pattern, decorated_pot_pattern, chat_type, etc.)
            counts.dynamic_registries += dynamic_registry_loader::load_dynamic_registries_from_ns(
                &namespace,
                &ns_path,
                acc.dynamic_registries,
                acc.dimension_definitions.as_deref_mut(),
            );

            // Load trade sets
            for ts_sub in ["trade_set", "trade_sets"] {
                let ts_dir = ns_path.join(ts_sub);
                if ts_dir.is_dir() {
                    counts.trade_sets += trade_loader::load_trade_sets_from_dir(
                        &namespace,
                        &ts_dir,
                        &mut acc.trade_registry.trade_sets,
                    );
                }
            }

            // Load villager trades
            for vt_sub in ["villager_trade", "villager_trades"] {
                let vt_dir = ns_path.join(vt_sub);
                if vt_dir.is_dir() {
                    counts.trades += trade_loader::load_trades_from_dir(
                        &namespace,
                        &vt_dir,
                        &mut acc.trade_registry.trades,
                    );
                }
            }

            // Load villager trade tags
            let tags_dir = ns_path.join("tags");
            if tags_dir.is_dir() {
                for vt_tag_sub in ["villager_trade", "villager_trades"] {
                    let vt_tag_dir = tags_dir.join(vt_tag_sub);
                    if vt_tag_dir.is_dir() {
                        counts.trade_tags += trade_loader::load_trade_tags_from_dir(
                            &namespace,
                            &vt_tag_dir,
                            &mut acc.trade_registry.trade_tags,
                        );
                    }
                }
            }
        }
    }

    counts
}

#[must_use]
pub fn clone_registry_entry(entry: &RegistryEntryData) -> RegistryEntryData {
    RegistryEntryData {
        entry_id: entry.entry_id.clone(),
        data: entry.data.clone(),
    }
}

#[must_use]
pub fn merge_damage_type_entries<S: std::hash::BuildHasher>(
    vanilla_entries: &[RegistryEntryData],
    custom_entries: &HashMap<String, DamageTypeEntry, S>,
) -> Vec<RegistryEntryData> {
    if custom_entries.is_empty() {
        return vanilla_entries.iter().map(clone_registry_entry).collect();
    }

    let mut merged = Vec::with_capacity(vanilla_entries.len() + custom_entries.len());
    let mut overridden = std::collections::HashSet::new();

    for entry in vanilla_entries {
        let full_id = if entry.entry_id.contains(':') {
            entry.entry_id.clone()
        } else {
            format!("minecraft:{}", entry.entry_id)
        };

        if let Some(custom) = custom_entries
            .get(&full_id)
            .or_else(|| custom_entries.get(&entry.entry_id))
        {
            let mut reg_entry = custom.to_registry_entry();
            reg_entry.entry_id.clone_from(&entry.entry_id);
            merged.push(reg_entry);
            overridden.insert(full_id);
            overridden.insert(entry.entry_id.clone());
        } else {
            merged.push(clone_registry_entry(entry));
        }
    }

    let mut sorted_custom: Vec<&DamageTypeEntry> = custom_entries
        .values()
        .filter(|e| !overridden.contains(&e.id))
        .collect();
    sorted_custom.sort_by_key(|e| e.numeric_id);

    for custom in sorted_custom {
        merged.push(custom.to_registry_entry());
    }

    merged
}

/// The major version of a pack format, written as `129`, `[129]` or `[129, 0]`.
fn major_pack_format(value: &serde_json::Value) -> Option<u32> {
    let major = value
        .as_array()
        .map_or(Some(value), |parts| parts.first())?;
    u32::try_from(major.as_u64()?).ok()
}

fn read_json_file(path: impl AsRef<Path>) -> std::io::Result<String> {
    let mut json = fs::read_to_string(path)?;
    strip_json_bom(&mut json);
    Ok(json)
}

// Gson's `JsonReader` skips one leading byte order mark.
fn strip_json_bom(json: &mut String) {
    if json.starts_with('\u{feff}') {
        json.remove(0);
    }
}

/// Vanilla `PackSource` of the packs a world can select.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PackSource {
    BuiltIn,
    Feature,
    World,
}

impl PackSource {
    const fn should_add_automatically(self) -> bool {
        !matches!(self, Self::Feature)
    }
}

/// A vanilla `Pack` in `PackRepository.available`.
struct AvailablePack {
    id: String,
    source: PackSource,
    requested_features: Vec<&'static str>,
    /// Where the pack's files are, `None` for the built-in `vanilla` pack.
    path: Option<PathBuf>,
}

/// The flags of `requested` that `allowed` lacks, vanilla `FeatureFlags.printMissingFlags`.
fn missing_flags<S: AsRef<str>>(requested: &[&'static str], allowed: &[S]) -> Vec<&'static str> {
    requested
        .iter()
        .filter(|feature| !allowed.iter().any(|allowed| allowed.as_ref() == **feature))
        .copied()
        .collect()
}

/// Archives are `file/<name>.zip`. One that can't be read stays in `level.dat`.
fn is_archive_pack(id: &str) -> bool {
    id.strip_prefix("file/").is_some_and(pack_files::is_archive)
}

fn is_world_archive_pack(world_path: &Path, id: &str) -> bool {
    is_archive_pack(id)
        && id
            .strip_prefix("file/")
            .is_some_and(|name| world_path.join("datapacks").join(name).is_file())
}

/// Vanilla `MinecraftServer.getSelectedPacks` with `disableInactive`: every available pack that
/// isn't selected, plus the zip packs `previous` disabled.
fn disabled_packs(
    world_path: &Path,
    available: &[AvailablePack],
    selected: &[String],
    previous: &[String],
) -> Vec<String> {
    let mut disabled: Vec<String> = available
        .iter()
        .map(|pack| &pack.id)
        .filter(|id| !selected.contains(id))
        .cloned()
        .collect();
    for id in previous {
        if !disabled.contains(id) && !selected.contains(id) && is_world_archive_pack(world_path, id)
        {
            disabled.push(id.clone());
        }
    }
    disabled
}

/// Older Pumpkin took flags from these pack names without saving `enabled_features`, so a
/// feature pack id, or its `file/` or `minecraft:` alias, in `DataPacks.Enabled` keeps its flags.
fn enable_legacy_pack_features(level: &mut LevelData, available: &[AvailablePack]) {
    for id in &level.data_packs.enabled {
        let name = legacy_pack_name(id);
        // Without the bundled pack, the name maps to its flag like it did in those versions, so
        // the saved flag brings the pack back once it's installed.
        let flags: Vec<&'static str> = legacy_feature_pack(id, available).map_or_else(
            || {
                feature_flags::ALL
                    .iter()
                    .copied()
                    .filter(|flag| flag.strip_prefix("minecraft:") == Some(name))
                    .collect()
            },
            |pack| pack.requested_features.clone(),
        );
        for flag in missing_flags(&flags, &level.enabled_features) {
            info!("Keeping feature {flag} that data pack {id} enabled in an older Pumpkin version");
            level.enabled_features.push(flag.to_owned());
        }
    }
}

/// The feature pack name in an older Pumpkin pack id.
fn legacy_pack_name(id: &str) -> &str {
    id.strip_prefix("file/")
        .or_else(|| id.strip_prefix("minecraft:"))
        .unwrap_or(id)
}

/// The feature pack an older Pumpkin pack id stood for.
fn legacy_feature_pack<'a>(id: &str, available: &'a [AvailablePack]) -> Option<&'a AvailablePack> {
    let name = legacy_pack_name(id);
    available
        .iter()
        .find(|pack| pack.source == PackSource::Feature && pack.id == name)
}

/// Vanilla `MinecraftServer.enableForcedFeaturePacks`: a saved flag no selected pack provides
/// selects the feature pack for it.
fn enable_forced_feature_packs(
    selected: &mut Vec<String>,
    forced: &[&'static str],
    available: &[AvailablePack],
) {
    let provided: Vec<&'static str> = available
        .iter()
        .filter(|pack| selected.contains(&pack.id))
        .flat_map(|pack| pack.requested_features.iter().copied())
        .collect();
    let mut missing = missing_flags(forced, &provided);
    for pack in available
        .iter()
        .filter(|pack| pack.source == PackSource::Feature)
    {
        if missing.is_empty() {
            break;
        }
        let flags = &pack.requested_features;
        if !flags.is_empty()
            && flags.iter().any(|flag| missing.contains(flag))
            && missing_flags(flags, forced).is_empty()
            && !selected.contains(&pack.id)
        {
            info!(
                "Found feature pack ('{}') for requested feature, forcing to enabled",
                pack.id
            );
            selected.push(pack.id.clone());
            missing.retain(|feature| !flags.contains(feature));
        }
    }
}

/// Vanilla `ServerPacksSource` feature packs: the bundled `data/minecraft/datapacks/*`. None
/// when the bundled assets are missing.
fn feature_packs() -> Vec<AvailablePack> {
    // The first copy of each pack wins, so an incomplete copy doesn't hide a later one.
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for dir in bundled_datapacks_dirs() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if path.join("pack.mcmeta").is_file() && !found.iter().any(|(known, _)| *known == id) {
                found.push((id, path));
            }
        }
    }
    let mut packs: Vec<AvailablePack> = found
        .into_iter()
        .filter_map(|(id, path)| {
            let requested_features = read_pack_features(&id, &path)?;
            Some(AvailablePack {
                id,
                source: PackSource::Feature,
                requested_features,
                path: Some(path),
            })
        })
        .collect();
    packs.sort_by(|a, b| a.id.cmp(&b.id));
    packs
}

/// Every pack a world can select, vanilla `PackRepository.available`, sorted by id like its
/// `TreeMap`. Unreadable ones are left out, with a warning when `warn_unreadable`.
fn available_packs(world_path: &Path, warn_unreadable: bool) -> Vec<AvailablePack> {
    let mut packs = vec![AvailablePack {
        id: DEFAULT_ENABLED_DATA_PACK.to_owned(),
        source: PackSource::BuiltIn,
        requested_features: Vec::new(),
        path: None,
    }];
    packs.extend(feature_packs());
    if let Ok(entries) = fs::read_dir(world_path.join("datapacks")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(path) = pack_files::pack_dir(&entry.path()) else {
                continue;
            };
            // `PackDetector`: a folder is a pack only with a `pack.mcmeta`.
            if !path.join("pack.mcmeta").is_file() {
                continue;
            }
            let id = format!("file/{name}");
            let requested_features = if warn_unreadable {
                read_pack_features(&id, &path)
            } else {
                mcmeta_features(&path).ok()
            };
            if let Some(requested_features) = requested_features {
                packs.push(AvailablePack {
                    id,
                    source: PackSource::World,
                    requested_features,
                    path: Some(path),
                });
            }
        }
    }
    packs.sort_by(|a, b| a.id.cmp(&b.id));
    packs
}

/// Vanilla `commands.datapack.enable.no_flags`, which it uses for disabling as well.
fn no_flags_error(pack: &str, missing: &[&str]) -> String {
    format!(
        "Pack '{pack}' cannot be enabled, since required flags are not enabled in this world: {}!",
        missing.join(", ")
    )
}

/// Why vanilla `Pack.readPackMetadata` refuses a pack.
enum PackMetaError {
    /// No `pack.mcmeta` or no `pack` section in it.
    Missing,
    /// Unreadable or malformed metadata.
    Invalid(String),
    UnknownFeatures(Vec<String>),
}

/// Vanilla `FeatureFlagsMetadataSection` of a `pack.mcmeta`, `None` when vanilla can't load the
/// pack.
fn read_pack_features(pack_id: &str, pack_path: &Path) -> Option<Vec<&'static str>> {
    match mcmeta_features(pack_path) {
        Ok(features) => Some(features),
        Err(PackMetaError::Missing) => {
            warn!("Missing metadata in pack {pack_id}");
            None
        }
        Err(PackMetaError::Invalid(error)) => {
            warn!("Failed to read pack {pack_id} metadata: {error}");
            None
        }
        Err(PackMetaError::UnknownFeatures(unknown)) => {
            warn!("Failed to read pack {pack_id} metadata: unknown feature ids {unknown:?}");
            None
        }
    }
}

/// Bounds reading a `pack.mcmeta`, far above any real one.
const MAX_PACK_MCMETA_BYTES: u64 = 1024 * 1024;

/// The flags a `pack.mcmeta` requests; no `features` section requests none.
fn mcmeta_features(pack_path: &Path) -> Result<Vec<&'static str>, PackMetaError> {
    let file = match fs::File::open(pack_path.join("pack.mcmeta")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(PackMetaError::Missing);
        }
        Err(error) => return Err(PackMetaError::Invalid(error.to_string())),
    };
    let mut content = String::new();
    file.take(MAX_PACK_MCMETA_BYTES + 1)
        .read_to_string(&mut content)
        .map_err(|error| PackMetaError::Invalid(error.to_string()))?;
    if content.len() as u64 > MAX_PACK_MCMETA_BYTES {
        return Err(PackMetaError::Invalid(format!(
            "pack.mcmeta is larger than {MAX_PACK_MCMETA_BYTES} bytes"
        )));
    }
    strip_json_bom(&mut content);
    let meta: serde_json::Value = serde_json::from_str(&content)
        .map_err(|error| PackMetaError::Invalid(error.to_string()))?;
    let meta = meta
        .as_object()
        .ok_or_else(|| PackMetaError::Invalid("pack.mcmeta is not a JSON object".to_owned()))?;
    let Some(pack) = meta.get("pack") else {
        return Err(PackMetaError::Missing);
    };
    // Vanilla `PackMetadataSection.FALLBACK_CODEC` needs only a `description` component, so a
    // bad format range alone doesn't reject the pack.
    // TODO: check the whole component, not just that it is a string, list or object.
    let has_description = pack
        .get("description")
        .is_some_and(|description| match description {
            serde_json::Value::String(_) | serde_json::Value::Object(_) => true,
            serde_json::Value::Array(parts) => !parts.is_empty(),
            _ => false,
        });
    if !has_description {
        return Err(PackMetaError::Invalid(
            "pack.description is missing or not a text component".to_owned(),
        ));
    }
    let Some(section) = meta.get("features") else {
        return Ok(Vec::new());
    };
    let requested = section
        .get("enabled")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| PackMetaError::Invalid("features.enabled is not a list".to_owned()))?;
    let mut features = Vec::new();
    let mut unknown = Vec::new();
    for id in requested {
        let id = id
            .as_str()
            .ok_or_else(|| PackMetaError::Invalid("feature id is not a string".to_owned()))?;
        let full = if id.contains(':') {
            id.to_owned()
        } else {
            format!("minecraft:{id}")
        };
        match feature_flags::ALL.iter().find(|flag| **flag == full) {
            Some(flag) => features.push(*flag),
            None => unknown.push(id.to_owned()),
        }
    }
    if unknown.is_empty() {
        Ok(features)
    } else {
        Err(PackMetaError::UnknownFeatures(unknown))
    }
}

fn read_pack_mcmeta(pack_path: &Path) -> (String, u32, Vec<KnownPackData>) {
    let mcmeta_path = pack_path.join("pack.mcmeta");
    if let Ok(content) = read_json_file(mcmeta_path)
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&content)
    {
        let pack = val.get("pack");
        let description = pack
            .and_then(|p| p.get("description"))
            .map(|d| {
                d.as_str()
                    .map_or_else(|| d.to_string(), ToString::to_string)
            })
            .unwrap_or_default();
        let pack_format = pack
            .and_then(|p| {
                ["pack_format", "max_format", "min_format"]
                    .iter()
                    .find_map(|key| p.get(key).and_then(major_pack_format))
            })
            .unwrap_or(DATA_PACK_FORMAT);

        let mut known_packs = Vec::new();
        let parse_item = |item: &serde_json::Value| -> Option<KnownPackData> {
            let ns = item.get("namespace").and_then(serde_json::Value::as_str)?;
            let id = item.get("id").and_then(serde_json::Value::as_str)?;
            let ver = item.get("version").and_then(serde_json::Value::as_str)?;
            Some(KnownPackData {
                namespace: ns.to_string(),
                id: id.to_string(),
                version: ver.to_string(),
            })
        };

        if let Some(packs_array) = val.get("known_packs").and_then(serde_json::Value::as_array) {
            for item in packs_array {
                if let Some(kp) = parse_item(item) {
                    known_packs.push(kp);
                }
            }
        } else if let Some(item) = val.get("known_pack") {
            if let Some(kp) = parse_item(item) {
                known_packs.push(kp);
            }
        } else if let Some(pack_obj) = pack {
            if let Some(packs_array) = pack_obj
                .get("known_packs")
                .and_then(serde_json::Value::as_array)
            {
                for item in packs_array {
                    if let Some(kp) = parse_item(item) {
                        known_packs.push(kp);
                    }
                }
            } else if let Some(item) = pack_obj.get("known_pack")
                && let Some(kp) = parse_item(item)
            {
                known_packs.push(kp);
            }
        }

        return (description, pack_format, known_packs);
    }
    (String::new(), DATA_PACK_FORMAT, Vec::new())
}

/// Reads the JSON files under `dir` into `into`, by id (`<namespace>:<path below base>`).
fn load_json_dir(
    namespace: &str,
    base: &Path,
    dir: &Path,
    into: &mut HashMap<String, serde_json::Value>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_json_dir(namespace, base, &path, into);
            continue;
        }
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let Ok(relative) = path.strip_prefix(base) else {
            continue;
        };
        let relative = relative.with_extension("");
        let id = format!(
            "{namespace}:{}",
            relative.to_string_lossy().replace('\\', "/")
        );
        match fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
        {
            Ok(value) => {
                into.insert(id, value);
            }
            Err(error) => error!("Couldn't read {id}: {error}"),
        }
    }
}

fn load_recipes_recursive(
    namespace: &str,
    base_dir: &Path,
    current_dir: &Path,
    all_recipes: &mut Vec<DynamicRecipe>,
    count: &mut usize,
) {
    let Ok(entries) = fs::read_dir(current_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_recipes_recursive(namespace, base_dir, &path, all_recipes, count);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            let Ok(relative_path) = path.strip_prefix(base_dir) else {
                continue;
            };

            let recipe_name = relative_path
                .with_extension("")
                .to_string_lossy()
                .replace('\\', "/");

            if let Ok(content) = read_json_file(&path)
                && let Some(recipe) = recipe_loader::parse_recipe(namespace, &recipe_name, &content)
            {
                all_recipes.push(recipe);
                *count += 1;
            }
        }
    }
}

fn load_recipes_from_dir(
    namespace: &str,
    dir: &Path,
    all_recipes: &mut Vec<DynamicRecipe>,
    count: &mut usize,
) {
    load_recipes_recursive(namespace, dir, dir, all_recipes, count);
}
#[cfg(test)]
mod tests {
    use super::{DatapackManager, FunctionRunError, enable_legacy_pack_features};

    #[test]
    fn structure_resource_locations_reject_dot_only_components() {
        for name in [
            "..:foo",
            ".:foo",
            "...:foo",
            "minecraft:../foo",
            "minecraft:foo/../bar",
            "minecraft:foo/.../bar",
        ] {
            assert!(
                super::parse_structure_resource_location(name).is_err(),
                "accepted {name}"
            );
        }
        assert_eq!(
            super::parse_structure_resource_location("namespace.with.dots:foo.bar/baz"),
            Ok(("namespace.with.dots", "foo.bar/baz"))
        );
    }

    #[test]
    fn function_dispatch_releases_the_functions_lock() {
        let manager = DatapackManager::new();
        manager
            .functions
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                "test:reentrant".to_string(),
                vec!["first command".to_string(), "second command".to_string()].into(),
            );

        let mut visited = Vec::new();
        let executed = manager
            .visit_function_lines("test:reentrant", |line| {
                let functions = manager
                    .functions
                    .try_write()
                    .expect("function dispatch must not hold the functions read lock");
                drop(functions);
                visited.push(line.to_string());
            })
            .expect("execute function lines");

        assert_eq!(executed, 2);
        assert_eq!(visited, ["first command", "second command"]);
    }

    #[test]
    fn function_resolution_preserves_unknown_errors_and_skips_missing_tag_entries() {
        let manager = DatapackManager::new();
        manager
            .functions
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                "test:known".to_string(),
                vec!["known command".to_string()].into(),
            );
        manager
            .function_tags
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                "test:mixed".to_string(),
                vec!["test:missing".to_string(), "test:known".to_string()],
            );

        let mut visited = Vec::new();
        let executed = manager
            .visit_function_lines("#test:mixed", |line| visited.push(line.to_string()))
            .expect("execute function tag");
        assert_eq!(executed, 1);
        assert_eq!(visited, ["known command"]);

        assert_eq!(
            manager
                .visit_function_lines("test:missing", |_| {})
                .expect_err("unknown function must fail"),
            FunctionRunError::Unknown("Unknown function: test:missing".to_string())
        );
        assert_eq!(
            manager
                .visit_function_lines("#test:missing", |_| {})
                .expect_err("unknown function tag must fail"),
            FunctionRunError::Unknown("Unknown function tag: #test:missing".to_string())
        );
    }

    fn test_server(world_dir: &std::path::Path) -> std::sync::Arc<crate::server::Server> {
        use pumpkin_config::{AdvancedConfiguration, BasicConfiguration, TelemetryConfig};
        use pumpkin_util::world_seed::Seed;

        let basic_config = BasicConfiguration {
            seed: Seed(123),
            default_level_name: world_dir.to_string_lossy().into_owned(),
            allow_nether: false,
            allow_end: false,
            ..BasicConfiguration::default()
        };
        let advanced_config = {
            let mut advanced_config = AdvancedConfiguration::default();
            // Keep the test offline; the defaults would fetch keys and telemetry.
            advanced_config.networking.bedrock.online_mode = false;
            advanced_config.networking.bedrock.authentication.enabled = false;
            advanced_config
        };
        let vanilla_data = crate::data::VanillaData {
            banned_ip_list: std::sync::RwLock::new(crate::data::banned_ip::BannedIpList::default()),
            banned_player_list: std::sync::RwLock::new(
                crate::data::banned_player::BannedPlayerList::default(),
            ),
            operator_config: std::sync::RwLock::new(crate::data::op::OperatorConfig::default()),
            user_cache: std::sync::RwLock::new(crate::data::usercache::UserCache::default()),
            whitelist_config: std::sync::RwLock::new(
                crate::data::whitelist::WhitelistConfig::default(),
            ),
        };
        let telemetry_config = TelemetryConfig {
            enabled: false,
            ..TelemetryConfig::default()
        };
        crate::server::Server::new(
            basic_config,
            advanced_config,
            telemetry_config,
            vanilla_data,
            Vec::new(),
        )
        .expect("the test server must start")
    }

    #[test]
    fn noise_datapack_override_replaces_saved_overworld_generator() {
        use pumpkin_data::dimension::Dimension;
        use pumpkin_util::world_seed::Seed;
        use pumpkin_world::world_info::WorldGenSettings;
        use std::collections::HashMap;

        let saved = WorldGenSettings::new(Seed(0)).dimensions;
        let overworld = Dimension::OVERWORLD;
        let id = overworld.minecraft_name;
        let amplified = WorldGenSettings::from_preset_name("minecraft:amplified", Seed(0))
            .expect("amplified preset");
        let override_definition =
            serde_json::to_value(&amplified.dimensions[id]).expect("serialize noise definition");
        let resolved = DatapackManager::resolve_dimensions(
            saved.clone(),
            HashMap::from([(id.to_owned(), override_definition)]),
            &[overworld],
        )
        .expect("noise override");

        // Vanilla `WorldDimensions.bake`: a data pack's level stem wins over the saved one.
        assert_eq!(resolved[id], amplified.dimensions[id]);
        assert_ne!(resolved, saved);
    }

    #[tokio::test]
    async fn overworld_uses_the_datapack_generator_until_the_pack_is_removed() {
        use pumpkin_data::{Block, chunk::Biome, dimension::Dimension};
        use pumpkin_util::math::vector2::Vector2;

        let dir = tempfile::tempdir().expect("tempdir");
        let pack = dir.path().join("datapacks/pumpkin-void");
        let dimension = pack.join("data/minecraft/dimension");
        std::fs::create_dir_all(&dimension).expect("create pack");
        std::fs::write(
            pack.join("pack.mcmeta"),
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/tests/worldgen-datapacks/pumpkin-void/pack.mcmeta"
            )),
        )
        .expect("write pack metadata");
        std::fs::write(
            dimension.join("overworld.json"),
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/tests/worldgen-datapacks/pumpkin-void/data/minecraft/dimension/overworld.json"
            )),
        )
        .expect("write Overworld definition");

        let server = test_server(dir.path());
        let overworld = server.get_world_from_dimension(&Dimension::OVERWORLD);
        assert!(overworld.is_flat());
        overworld
            .level
            .get_or_fetch_chunk(Vector2::new(0, 0), |chunk| {
                assert!(
                    chunk
                        .section
                        .block_sections
                        .read()
                        .expect("read chunk blocks")
                        .iter()
                        .flat_map(|section| section.iter())
                        .all(|block| block == Block::AIR.default_state.id)
                );
                assert_eq!(
                    chunk
                        .section
                        .get_biome_absolute_y(0, Dimension::OVERWORLD.min_y, 0),
                    Some(Biome::THE_VOID.id)
                );
            })
            .await;
        server.shutdown().await;

        std::fs::remove_dir_all(pack).expect("remove void pack");
        let restarted = test_server(dir.path());
        assert!(
            !restarted
                .get_world_from_dimension(&Dimension::OVERWORLD)
                .is_flat()
        );
        restarted.shutdown().await;
    }

    fn add_function(server: &crate::server::Server, id: &str, lines: Vec<String>) {
        server
            .datapack_manager
            .functions
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id.to_string(), lines.into());
    }

    fn score(source: &crate::command::CommandSource, holder: &str) -> Option<i32> {
        source
            .world()
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_score_value(holder, "o")
    }

    #[tokio::test]
    async fn fan_out_stops_at_the_command_quota() {
        let world_dir = tempfile::tempdir().expect("tempdir");
        let server = test_server(world_dir.path());
        let mut lines = vec!["scoreboard players add c o 1".to_string(); 1024];
        lines.push("function test:fanout".to_string());
        add_function(&server, "test:fanout", lines);

        let source = crate::command::CommandSender::Console.into_source(&server);
        server
            .command_dispatcher
            .load()
            .handle_command(&source, "scoreboard objectives add o dummy");
        let executed = server
            .datapack_manager
            .execute_function(&server, &source, "test:fanout")
            .expect("the function exists");
        // Vanilla `max_command_sequence_length` (65536): every function call and every
        // command costs one, then the context stops without an error.
        assert_eq!(executed, 65_536);
        assert_eq!(score(&source, "c"), Some(65_536 - 65_536 / 1025 - 1));
    }

    #[tokio::test]
    async fn self_recursion_has_no_depth_limit_and_stops_at_the_quota() {
        let world_dir = tempfile::tempdir().expect("tempdir");
        let server = test_server(world_dir.path());
        add_function(
            &server,
            "test:self",
            vec![
                "scoreboard players add c o 1".to_string(),
                "function test:self".to_string(),
            ],
        );

        let source = crate::command::CommandSender::Console.into_source(&server);
        let run = |command: &str| {
            server
                .command_dispatcher
                .load()
                .handle_command(&source, command);
        };
        run("scoreboard objectives add o dummy");
        run("gamerule max_command_sequence_length 1000");
        // Each round costs the call and the scoreboard command (`function` itself is free):
        // 500 rounds, far deeper than a recursive runner could nest.
        run("function test:self");
        assert_eq!(score(&source, "c"), Some(500));
    }

    #[tokio::test]
    async fn a_command_started_inside_another_waits_for_it() {
        let world_dir = tempfile::tempdir().expect("tempdir");
        let server = test_server(world_dir.path());
        let source = crate::command::CommandSender::Console.into_source(&server);
        let dispatcher = server.command_dispatcher.load();
        dispatcher.handle_command(&source, "scoreboard objectives add o dummy");

        let mut seen_inside = Some(-1);
        crate::command::frame::perform_command(&source, "outer", &mut || {
            dispatcher.handle_command(&source, "scoreboard players set a o 2");
            seen_inside = score(&source, "a");
        });
        // Vanilla `Commands.executeCommandInContext` queues the inner command behind the
        // running one.
        assert_eq!(seen_inside, None);
        assert_eq!(score(&source, "a"), Some(2));
    }

    #[tokio::test]
    async fn a_macro_line_that_does_not_parse_fails_the_instantiation() {
        let world_dir = tempfile::tempdir().expect("tempdir");
        let server = test_server(world_dir.path());
        add_function(
            &server,
            "test:macro",
            vec![
                "scoreboard players set first o 1".to_string(),
                "$scoreboard players set x o $(v)".to_string(),
            ],
        );
        let source = crate::command::CommandSender::Console.into_source(&server);
        let run = |command: &str| {
            server
                .command_dispatcher
                .load()
                .handle_command(&source, command);
        };
        run("scoreboard objectives add o dummy");
        run("function test:macro {v:\"oops\"}");
        assert_eq!(score(&source, "first"), None, "nothing runs");
        run("function test:macro {v:3}");
        assert_eq!(score(&source, "x"), Some(3));
        run("function test:macro {v:3}");
        assert_eq!(
            score(&source, "x"),
            Some(3),
            "a cached instantiation still runs"
        );
    }

    #[tokio::test]
    #[expect(clippy::too_many_lines)]
    async fn functions_return_store_condition_and_macros_like_vanilla() {
        let world_dir = tempfile::tempdir().expect("tempdir");
        let server = test_server(world_dir.path());
        let add = |id: &str, lines: &[&str]| {
            server
                .datapack_manager
                .functions
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(
                    id.to_string(),
                    lines
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .into(),
                );
        };
        add(
            "t:ret",
            &[
                "scoreboard players set x o 1",
                "return 7",
                "scoreboard players set x o 2",
            ],
        );
        add("t:none", &["scoreboard players set n o 1"]);
        add(
            "t:retrun",
            &[
                "return run scoreboard players set q o 4",
                "scoreboard players set q o 9",
            ],
        );
        add(
            "t:nested",
            &["return run function t:ret", "scoreboard players set x o 3"],
        );
        add(
            "t:fall",
            &["return run function t:none", "scoreboard players set n o 5"],
        );
        add("t:macro", &["$scoreboard players set $(name) o $(value)"]);
        add("t:yes", &["return 1"]);
        add("t:no", &["return 0"]);

        let source = crate::command::CommandSender::Console.into_source(&server);
        let run = |command: &str| {
            server
                .command_dispatcher
                .load()
                .handle_command(&source, command);
        };
        let score = |holder: &str| {
            source
                .world()
                .scoreboard
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_score_value(holder, "o")
        };

        run("scoreboard objectives add o dummy");
        run("execute store result score r o run function t:ret");
        assert_eq!(score("x"), Some(1), "return stops the function");
        assert_eq!(score("r"), Some(7), "store gets the returned value");

        run("scoreboard players set s o 42");
        run("execute store result score s o run function t:none");
        assert_eq!(score("n"), Some(1));
        assert_eq!(
            score("s"),
            Some(42),
            "a function without return stores nothing"
        );

        run("execute store result score r2 o run function t:retrun");
        assert_eq!(
            score("q"),
            Some(4),
            "return run ends the function after its command"
        );
        assert_eq!(
            score("r2"),
            Some(4),
            "return run returns the command result"
        );

        run("execute store result score r3 o run function t:nested");
        assert_eq!(
            score("x"),
            Some(1),
            "return run function ends the caller too"
        );
        assert_eq!(score("r3"), Some(7));

        run("execute store success score r4 o run function t:fall");
        assert_eq!(
            score("n"),
            Some(1),
            "a returnless return run function still ends the caller"
        );
        assert_eq!(score("r4"), Some(0), "and returns a failure");

        run("function t:macro {name:\"m\",value:3}");
        assert_eq!(score("m"), Some(3), "macro arguments are substituted");
        run("data merge storage t:s {name:\"m2\",value:8}");
        run("function t:macro with storage t:s");
        assert_eq!(score("m2"), Some(8), "macro arguments come from storage");

        run("execute if function t:yes run scoreboard players set c1 o 1");
        run("execute if function t:no run scoreboard players set c2 o 1");
        run("execute unless function t:no run scoreboard players set c3 o 1");
        run("execute if function t:none run scoreboard players set c4 o 1");
        assert_eq!(score("c1"), Some(1));
        assert_eq!(score("c2"), None);
        assert_eq!(score("c3"), Some(1));
        assert_eq!(score("c4"), None, "no return counts as a failure");

        run("execute store success score st o run scoreboard players get missing o");
        assert_eq!(
            score("st"),
            Some(0),
            "store success gets 0 on a failed command"
        );
        run("execute store result storage t:out v int 2 run scoreboard players get x o");
        run("execute store result score fromdata o run data get storage t:out v");
        assert_eq!(
            score("fromdata"),
            Some(2),
            "store into storage scales the result"
        );
    }

    #[test]
    fn pack_formats_may_carry_a_minor_version() {
        let major = |json: &str| {
            super::major_pack_format(&serde_json::from_str::<serde_json::Value>(json).unwrap())
        };
        assert_eq!(major("129"), Some(129));
        assert_eq!(major("[129]"), Some(129));
        assert_eq!(major("[129, 0]"), Some(129));
        assert_eq!(major("[]"), None);
        assert_eq!(major("\"129\""), None);
    }

    #[test]
    fn read_pack_mcmeta_parses_known_packs() {
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let pack_path = temp_dir.path();

        // 1. Test root known_packs array
        let mcmeta_content = r#"{
            "pack": {
                "description": "Test Pack",
                "pack_format": 61
            },
            "known_packs": [
                {
                    "namespace": "example",
                    "id": "content",
                    "version": "1.0.0"
                }
            ]
        }"#;
        std::fs::write(pack_path.join("pack.mcmeta"), mcmeta_content).unwrap();

        let (desc, format, known_packs) = super::read_pack_mcmeta(pack_path);
        assert_eq!(desc, "Test Pack");
        assert_eq!(format, 61);
        assert_eq!(known_packs.len(), 1);
        assert_eq!(known_packs[0].namespace, "example");
        assert_eq!(known_packs[0].id, "content");
        assert_eq!(known_packs[0].version, "1.0.0");

        // 2. Test nested pack.known_packs
        let mcmeta_content_nested = r#"{
            "pack": {
                "description": "Nested Pack",
                "pack_format": 61,
                "known_packs": [
                    {
                        "namespace": "nested",
                        "id": "pack",
                        "version": "2.0.0"
                    }
                ]
            }
        }"#;
        std::fs::write(pack_path.join("pack.mcmeta"), mcmeta_content_nested).unwrap();

        let (_, _, known_packs) = super::read_pack_mcmeta(pack_path);
        assert_eq!(known_packs.len(), 1);
        assert_eq!(known_packs[0].namespace, "nested");
        assert_eq!(known_packs[0].id, "pack");
        assert_eq!(known_packs[0].version, "2.0.0");
    }

    #[test]
    fn world_packs_follow_the_saved_features() {
        let world = tempfile::tempdir().unwrap();
        let write_pack = |name: &str, features: &str| {
            let dir = world.path().join("datapacks").join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("pack.mcmeta"),
                format!(
                    r#"{{"features":{{"enabled":[{features}]}},"pack":{{"description":"","min_format":121,"max_format":121}}}}"#
                ),
            )
            .unwrap();
        };
        write_pack("carts", r#""minecraft:minecart_improvements""#);
        write_pack("broken", r#""minecraft:no_such_flag""#);
        let level =
            || pumpkin_world::world_info::LevelData::default(pumpkin_util::world_seed::Seed(0));
        let pack = |name: &str| name.to_owned();

        // A new world allows every flag and picks up its own packs.
        let mut created = level();
        DatapackManager::configure_world_packs(world.path(), &mut created, true);
        assert!(created.data_packs.enabled.contains(&pack("file/carts")));
        assert_eq!(
            created.enabled_features,
            ["minecraft:vanilla", "minecraft:minecart_improvements"]
        );
        // An unreadable pack is neither enabled nor disabled.
        assert!(!created.data_packs.enabled.contains(&pack("file/broken")));
        assert!(!created.data_packs.disabled.contains(&pack("file/broken")));
        // Packs compiled into Pumpkin aren't saved.
        assert!(
            !created
                .data_packs
                .enabled
                .contains(&pack("pumpkin-unit-test"))
        );

        // A world saved without the flag disables a pack that needs it, and keeps a zip pack
        // Pumpkin can't read.
        std::fs::write(world.path().join("datapacks").join("old.zip"), b"").unwrap();
        let mut plain = level();
        plain.data_packs.enabled.push(pack("file/carts"));
        plain.data_packs.enabled.push(pack("file/old.zip"));
        DatapackManager::configure_world_packs(world.path(), &mut plain, false);
        assert!(plain.data_packs.disabled.contains(&pack("file/carts")));
        assert!(plain.data_packs.enabled.contains(&pack("file/old.zip")));
        assert_eq!(plain.enabled_features, ["minecraft:vanilla"]);

        // Older Pumpkin enabled a feature from the pack name alone, but only saves without
        // `enabled_features` get it back.
        let mut saved = level();
        saved
            .data_packs
            .enabled
            .push(pack("file/minecart_improvements"));
        saved.data_packs.disabled.push(pack("file/carts"));
        let mut migrated = saved.clone();
        DatapackManager::configure_world_packs(world.path(), &mut saved, false);
        assert_eq!(saved.enabled_features, ["minecraft:vanilla"]);
        migrated.enabled_features_missing = true;
        DatapackManager::configure_world_packs(world.path(), &mut migrated, false);
        assert!(
            migrated
                .data_packs
                .enabled
                .contains(&pack("minecart_improvements"))
        );
        assert_eq!(
            migrated.enabled_features,
            ["minecraft:vanilla", "minecraft:minecart_improvements"]
        );
        // The alias keeps its place, even when another pack provides the same flag.
        let mut aliased = level();
        aliased.enabled_features_missing = true;
        aliased
            .data_packs
            .enabled
            .extend([pack("file/minecart_improvements"), pack("file/carts")]);
        DatapackManager::configure_world_packs(world.path(), &mut aliased, false);
        assert_eq!(
            aliased.data_packs.enabled,
            ["vanilla", "minecart_improvements", "file/carts"]
        );

        // A saved flag no pack provides brings its feature pack back.
        let mut kept = level();
        kept.data_packs.disabled.push(pack("file/carts"));
        kept.enabled_features
            .push("minecraft:minecart_improvements".to_owned());
        DatapackManager::configure_world_packs(world.path(), &mut kept, false);
        assert!(
            kept.data_packs
                .enabled
                .contains(&pack("minecart_improvements"))
        );
        assert_eq!(
            kept.enabled_features,
            ["minecraft:vanilla", "minecraft:minecart_improvements"]
        );
    }

    /// An older save keeps its feature flag even when the bundled feature packs are missing.
    #[test]
    fn legacy_features_survive_missing_bundled_packs() {
        let mut level =
            pumpkin_world::world_info::LevelData::default(pumpkin_util::world_seed::Seed(0));
        level.data_packs.enabled.extend([
            "file/minecart_improvements".to_owned(),
            "file/carts".to_owned(),
        ]);
        enable_legacy_pack_features(&mut level, &[]);
        assert_eq!(
            level.enabled_features,
            ["minecraft:vanilla", "minecraft:minecart_improvements"]
        );
    }

    #[test]
    fn pack_metadata_needs_a_described_pack_section() {
        let dir = tempfile::tempdir().unwrap();
        let features = |meta: &str| {
            std::fs::write(dir.path().join("pack.mcmeta"), meta).unwrap();
            super::mcmeta_features(dir.path())
        };
        // A bad format range falls back to the description alone, and no `features` is fine.
        assert!(matches!(
            features(r#"{"pack":{"description":"x","min_format":"bad"}}"#),
            Ok(requested) if requested.is_empty()
        ));
        assert!(matches!(
            features("\u{feff}{\"pack\":{\"description\":\"x\"}}"),
            Ok(requested) if requested.is_empty()
        ));
        assert!(matches!(
            features(r#"{"features":{"enabled":[]}}"#),
            Err(super::PackMetaError::Missing)
        ));
        for invalid in [
            r#"{"pack":null}"#,
            r#"{"pack":{}}"#,
            r#"{"pack":{"description":[]}}"#,
            "[]",
        ] {
            assert!(
                matches!(features(invalid), Err(super::PackMetaError::Invalid(_))),
                "{invalid}"
            );
        }
    }

    #[test]
    fn enabled_packs_load_in_saved_order() {
        let world = tempfile::tempdir().unwrap();
        let datapacks = world.path().join("datapacks");
        for name in ["a", "b"] {
            let dir = datapacks.join(name);
            std::fs::create_dir_all(dir.join("data/test/function")).unwrap();
            std::fs::create_dir_all(dir.join("data/minecraft/dimension")).unwrap();
            std::fs::write(dir.join("pack.mcmeta"), r#"{"pack":{"description":""}}"#).unwrap();
            std::fs::write(
                dir.join("data/test/function/f.mcfunction"),
                format!("say {name}"),
            )
            .unwrap();
            let definition = serde_json::json!({
                "type": "minecraft:overworld",
                "generator": {
                    "type": "minecraft:flat",
                    "settings": {
                        "biome": "minecraft:the_void",
                        "features": name == "a",
                        "layers": []
                    }
                }
            });
            std::fs::write(
                dir.join("data/minecraft/dimension/overworld.json"),
                definition.to_string(),
            )
            .unwrap();
        }

        let mut recipes = Vec::new();
        let mut functions = std::collections::HashMap::new();
        let mut function_tags = std::collections::HashMap::new();
        let mut test_instances = std::collections::HashMap::new();
        let mut damage_types = std::collections::HashMap::new();
        let mut context_int_providers = std::collections::HashMap::new();
        let mut context_float_providers = std::collections::HashMap::new();
        let mut loot_tables = std::collections::HashMap::new();
        let mut dynamic_registries = std::collections::HashMap::new();
        let mut dimensions = std::collections::HashMap::new();
        let mut trade_registry = super::TradeRegistry::new();
        let mut advancements = std::collections::HashMap::new();
        let mut predicates = std::collections::HashMap::new();
        let mut item_modifiers = std::collections::HashMap::new();
        let mut slot_sources = std::collections::HashMap::new();
        let mut tags = std::collections::HashMap::new();
        let mut enchantments = std::collections::HashMap::new();
        let mut acc = super::PackContentAccumulators {
            recipes: &mut recipes,
            functions: &mut functions,
            function_tags: &mut function_tags,
            test_instances: &mut test_instances,
            damage_types: &mut damage_types,
            context_int_providers: &mut context_int_providers,
            context_float_providers: &mut context_float_providers,
            loot_tables: &mut loot_tables,
            dynamic_registries: &mut dynamic_registries,
            dimension_definitions: Some(&mut dimensions),
            trade_registry: &mut trade_registry,
            advancements: &mut advancements,
            predicates: &mut predicates,
            item_modifiers: &mut item_modifiers,
            slot_sources: &mut slot_sources,
            tags: &mut tags,
            enchantments: &mut enchantments,
            worldgen: &mut std::collections::HashMap::new(),
        };
        let mut loaded = Vec::new();
        let enabled = ["file/b".to_owned(), "file/a".to_owned()];
        super::load_enabled_packs(&datapacks, &enabled, &mut acc, &mut loaded);

        let ids: Vec<&str> = loaded.iter().map(|pack| pack.id.as_str()).collect();
        assert_eq!(ids, ["file/b", "file/a"]);
        assert_eq!(functions["test:f"], ["say a"]);
        assert_eq!(
            dimensions["minecraft:overworld"]["generator"]["settings"]["features"].as_bool(),
            Some(true)
        );
    }

    #[test]
    fn vanilla_datapack_coverage_test() {
        let datapack_path = std::env::current_exe()
            .unwrap()
            .with_file_name("assets")
            .join("datapack");
        let datapack_path = if datapack_path.is_dir() {
            datapack_path
        } else {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/datapack")
        };
        if !datapack_path.join("data/minecraft").is_dir() {
            return;
        }

        let mut recipes = Vec::new();
        let mut functions = std::collections::HashMap::new();
        let mut function_tags = std::collections::HashMap::new();
        let mut test_instances = std::collections::HashMap::new();
        let mut damage_types = std::collections::HashMap::new();
        let mut context_int_providers = std::collections::HashMap::new();
        let mut context_float_providers = std::collections::HashMap::new();
        let mut loot_tables = std::collections::HashMap::new();
        let mut dynamic_registries = std::collections::HashMap::new();
        let mut trade_registry = super::TradeRegistry::new();
        let mut advancements = std::collections::HashMap::new();
        let mut predicates = std::collections::HashMap::new();
        let mut item_modifiers = std::collections::HashMap::new();
        let mut slot_sources = std::collections::HashMap::new();
        let mut tags = std::collections::HashMap::new();
        let mut enchantments = std::collections::HashMap::new();

        let mut acc = super::PackContentAccumulators {
            recipes: &mut recipes,
            functions: &mut functions,
            function_tags: &mut function_tags,
            test_instances: &mut test_instances,
            damage_types: &mut damage_types,
            context_int_providers: &mut context_int_providers,
            context_float_providers: &mut context_float_providers,
            loot_tables: &mut loot_tables,
            dynamic_registries: &mut dynamic_registries,
            dimension_definitions: None,
            trade_registry: &mut trade_registry,
            advancements: &mut advancements,
            predicates: &mut predicates,
            item_modifiers: &mut item_modifiers,
            slot_sources: &mut slot_sources,
            tags: &mut tags,
            enchantments: &mut enchantments,
            worldgen: &mut std::collections::HashMap::new(),
        };

        let counts = super::load_pack_contents(&[datapack_path], &mut acc);
        assert_eq!(counts.recipes, 2107, "all vanilla recipes must load");
        assert_eq!(
            counts.loot_tables, 1473,
            "all vanilla loot tables must load"
        );
        assert_eq!(
            counts.advancements, 1919,
            "all vanilla advancements must load"
        );
        assert_eq!(counts.structures, 1511, "all vanilla structures must load");
        assert_eq!(
            counts.template_pools, 245,
            "all vanilla template pools must load"
        );
        assert_eq!(
            counts.processor_lists, 40,
            "all vanilla processor lists must load"
        );
        assert_eq!(
            counts.damage_types, 51,
            "all vanilla damage types must load"
        );
        assert_eq!(
            counts.int_providers, 26,
            "all vanilla int providers must load"
        );
        assert_eq!(
            counts.float_providers, 4,
            "all vanilla float providers must load"
        );
        assert_eq!(
            counts.test_instances, 1,
            "all vanilla test instances must load"
        );
        assert!(
            counts.dynamic_registries >= 2080,
            "all vanilla dynamic registry entries must load"
        );
        assert!(counts.tags >= 1406, "all vanilla tags must load");
        assert_eq!(counts.predicates, 3, "all vanilla predicates must load");
    }

    #[test]
    fn bundled_trade_rebalance_coverage_test() {
        if let Some(pack_path) = super::feature_packs()
            .into_iter()
            .find(|pack| pack.id == "trade_rebalance")
            .and_then(|pack| pack.path)
        {
            let mut recipes = Vec::new();
            let mut functions = std::collections::HashMap::new();
            let mut function_tags = std::collections::HashMap::new();
            let mut test_instances = std::collections::HashMap::new();
            let mut damage_types = std::collections::HashMap::new();
            let mut context_int_providers = std::collections::HashMap::new();
            let mut context_float_providers = std::collections::HashMap::new();
            let mut loot_tables = std::collections::HashMap::new();
            let mut dynamic_registries = std::collections::HashMap::new();
            let mut trade_registry = super::TradeRegistry::new();
            let mut advancements = std::collections::HashMap::new();
            let mut predicates = std::collections::HashMap::new();
            let mut item_modifiers = std::collections::HashMap::new();
            let mut slot_sources = std::collections::HashMap::new();
            let mut tags = std::collections::HashMap::new();
            let mut enchantments = std::collections::HashMap::new();

            let mut acc = super::PackContentAccumulators {
                recipes: &mut recipes,
                functions: &mut functions,
                function_tags: &mut function_tags,
                test_instances: &mut test_instances,
                damage_types: &mut damage_types,
                context_int_providers: &mut context_int_providers,
                context_float_providers: &mut context_float_providers,
                loot_tables: &mut loot_tables,
                dynamic_registries: &mut dynamic_registries,
                dimension_definitions: None,
                trade_registry: &mut trade_registry,
                advancements: &mut advancements,
                predicates: &mut predicates,
                item_modifiers: &mut item_modifiers,
                slot_sources: &mut slot_sources,
                tags: &mut tags,
                enchantments: &mut enchantments,
                worldgen: &mut std::collections::HashMap::new(),
            };

            let counts = super::load_pack_contents(&[pack_path], &mut acc);
            assert!(counts.trades > 0, "trade rebalance must load trades");
            assert!(
                counts.trade_tags > 0,
                "trade rebalance must load trade tags"
            );
            assert!(
                counts.loot_tables > 0,
                "trade rebalance must load loot tables"
            );
        }
    }

    #[test]
    fn datapack_manager_dynamic_registry_and_tag_test() {
        let manager = super::DatapackManager::new();
        assert!(
            manager
                .dynamic_registry_manager
                .get_synced_registries()
                .len()
                >= 30
        );
        let synced = manager.get_all_synced_registries();
        assert!(
            synced
                .iter()
                .any(|r| r.registry_id == "minecraft:painting_variant")
        );
        assert!(
            synced
                .iter()
                .any(|r| r.registry_id == "minecraft:wolf_variant")
        );
    }
}
