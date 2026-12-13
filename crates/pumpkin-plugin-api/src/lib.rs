//! Pumpkin plugin API.
#![warn(missing_docs)]
#![allow(
    clippy::undocumented_unsafe_blocks,
    clippy::option_if_let_else,
    clippy::collection_is_never_read,
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::cargo,
    clippy::panic
)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
//!
//! This crate provides everything needed to write a Pumpkin server plugin compiled
//! to WebAssembly. A plugin consists of a type that implements [`Plugin`], registered
//! with the [`register_plugin!`] macro.
//!
//! The SDK targets the v0.2 plugin API, whose host calls and callbacks are `async`:
//! [`Plugin::on_load`], event, command and AI goal handlers, scheduled tasks and custom block
//! callbacks are `async fn`s, and host calls that the WIT marks `async` are `.await`ed. The
//! server must be built with the `plugin-v0_2` feature (on by default in this fork).
//!
//! # Building
//!
//! Build with `cargo build --target wasm32-wasip2`. Debug builds of this crate's export glue
//! exceed WebAssembly's local variable limit, so the server cannot compile them; optimize the
//! SDK in your plugin's `Cargo.toml`:
//!
//! ```toml
//! [profile.dev.package.pumpkin-plugin-api]
//! opt-level = 1
//! ```
//!
//! # Quick start
//!
//! ```rust,ignore
//! use pumpkin_plugin_api::{Plugin, PluginMetadata, Context, register_plugin, permissions::permissions};
//!
//! struct MyPlugin;
//!
//! impl Plugin for MyPlugin {
//!     fn new() -> Self { MyPlugin }
//!     fn metadata(&self) -> PluginMetadata {
//!         PluginMetadata {
//!             name: "my-plugin".into(),
//!             version: "0.1.0".into(),
//!             authors: vec!["you".into()],
//!             description: "An example plugin.".into(),
//!             dependencies: vec![],
//!             permissions: vec![permissions::NETWORK_DNS.into()],
//!         }
//!     }
//! }
//!
//! register_plugin!(MyPlugin);
//! ```
//!
//! # Persisting data
//!
//! Plugins run as WebAssembly with WASI, so a plugin stores data that survives
//! server restarts by reading and writing its own files with your language's
//! normal file API (for example `std::fs` in Rust). There is no separate
//! storage API; the file system is the storage.
//!
//! Each plugin has a private data folder. To use it:
//!
//! 1. Request the `fs.read.data` and/or `fs.write.data` permissions
//!    (`permissions::FS_READ_DATA` / `permissions::FS_WRITE_DATA`) in your
//!    [`PluginMetadata`]. Without them the folder is not accessible.
//! 2. Get the folder path from the context's `get_data_folder` method inside
//!    `on_load` or `on_unload`. The returned path is the folder as seen from
//!    inside the WASI sandbox.
//! 3. Read and write files under that path with your normal file API.
//!
//! ```rust,ignore
//! async fn on_load(&self, context: Context) -> Result<(), String> {
//!     let path = format!("{}/state.json", context.get_data_folder());
//!     let saved = std::fs::read_to_string(&path).unwrap_or_default();
//!     // ...parse and use `saved`, then later write it back...
//!     Ok(())
//! }
//! ```

use crate::{
    commands::{COMMAND_HANDLERS, COMMAND_SUGGESTION_HANDLERS},
    events::EVENT_HANDLERS,
    logging::WitSubscriber,
    scheduler::TASK_HANDLERS,
    text::TextComponent,
};
use std::sync::OnceLock;

/// Block definitions and block type helpers.
pub mod block;
/// Plugin command registration and handling utilities.
pub mod commands;
/// Custom blocks, block entities, items and loot tables.
pub mod custom_block;
/// Datapack management and query utilities.
pub mod datapack;
/// Display and interaction entity utilities and builders.
pub mod display;
/// Custom enchantment registration and builder utilities.
pub mod enchantment;
/// Event system and event handlers.
pub mod events;
mod ext;
/// Bedrock UI form builders.
pub mod forms;
/// Gametest callback registration.
pub mod gametest;
pub(crate) mod generated;
/// Unified inventory and container management utilities.
pub mod inventory;
/// Typed item definitions and `ItemStack` construction helpers.
pub mod item;
/// Specialized mob entity wrappers and helpers.
pub mod mobs;
/// Constants for plugin permissions.
///
/// Use these in your `PluginMetadata` to request access to specific host features.
pub mod permissions;
/// Custom recipe registration and builder utilities.
pub mod recipe;
/// Scheduler utilities.
pub mod scheduler;
/// Scoreboard team management and builder utilities.
pub mod team;
/// Custom world and chunk generation utilities and traits.
pub mod worldgen;

/// Command WIT API re-exports.
pub mod command {
    pub use crate::wit::pumpkin::plugin::command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
        CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
    };
}

pub use wit::pumpkin::plugin::{
    advancement as advancement_wit, bedrock_packets, block_entity, boss_bar,
    command as command_wit, common,
    context::{self, Context, MarketplaceMetadata, Server},
    damage_types as damage_types_wit, data_components, datapack as datapack_wit,
    display as display_wit, enchantments as enchantments_wit, entity,
    entity_statuses as entity_statuses_wit,
    entity_types::EntityType,
    event::{self as events_wit, EventType},
    game_events as game_events_wit, gui, i18n, inventory as inventory_wit, ipc, item_stack,
    java_dialogs, java_packets, map_screen, particles, permission, player, potions as potions_wit,
    process, recipe as recipe_wit, scoreboard, screens as screens_wit, server,
    statistics as statistics_wit, text, uuid, workers, world,
};

// Convenience re-exports of commonly-used plugin types so plugin authors can
// name them directly (e.g. build an `ItemStack` for a GUI or `/give`).
pub use block::{BlockStateTypeExt, BlockType, BlockTypeExt, IntoBlockKey};
pub use damage_types_wit::DamageType;
pub use datapack::{DatapackInfo, DatapackManager, EnablePosition};
pub use display::{
    BillboardMode, BlockDisplayEntity, DisplayEntity, DisplayEntityExt, DisplayTransformation,
    EntityDisplayExt, InteractionEntity, ItemDisplayEntity, ItemDisplayEntityExt, ItemDisplayMode,
    Quaternionf, TextAlignment, TextDisplayEntity, TextDisplayEntityExt, TransformationBuilder,
    Vector3f,
};
pub use enchantment::{
    AttributeModifierSlot, CustomEnchantment, CustomEnchantmentValue, Enchantment,
    EnchantmentBuilder, EnchantmentError, EnchantmentManager, RegistrableEnchantment,
};
pub use entity_statuses_wit::EntityStatus;
pub use events::{EventHandler, FromIntoEvent};
pub use ext::player::{PlayerCooldownExt, PlayerEnderChestExt};
pub use game_events_wit::GameEvent;
pub use inventory::{Inventory, PlayerInventory};
pub use item::{IntoItemKey, Item, ItemStackExt};
pub use mobs::{
    Ageable, AgeableData, Cat, CatData, Creeper, CreeperData, DyeColor, Enderman, EndermanData,
    EntityCastExt, Fox, FoxData, IronGolem, IronGolemData, MobCast, MobData, Sheep, SheepData,
    Shulker, ShulkerData, Slime, SlimeData, Villager, VillagerData, VillagerProfession, Wolf,
    WolfData, Zombie, ZombieData,
};
pub use potions_wit::PotionType;
pub use recipe::{
    CookingRecipeBuilder, Ingredient, RecipeCategory, RecipeError, RecipeManager,
    RegistrableRecipe, ShapedRecipeBuilder, ShapelessRecipeBuilder,
};
pub use screens_wit::Screen;
pub use statistics_wit::{CustomStatistic, StatisticCategory};
pub use team::{PlayerTeamExt, ScoreboardTeamExt, Team, TeamSettingsBuilder};
pub use wit::pumpkin::plugin::attributes::{Attribute, AttributeModifier, ModifierOperation};
pub use wit::pumpkin::plugin::item_stack::{ItemAttributeModifier, ItemStack};
pub use wit::pumpkin::plugin::player::{
    BedrockMinecraftVersion, BedrockPlayer, JavaMinecraftVersion, JavaPlayer, Player,
};
pub use wit::pumpkin::plugin::scoreboard::{CollisionRule, NametagVisibility, TeamSettings};
pub use wit::pumpkin::plugin::server::Dimension;
pub use wit::pumpkin::plugin::world::{
    Block, BlockDirection, BlockState, BlockStateInfo, Entity, Flammable, LivingEntity, Mob,
    PathNodeType, RayTraceBlockResult, RayTraceEntityResult, RaycastResult, World, WorldBorder,
};
pub use worldgen::{ChunkBuffer, ChunkGenerator, GenerationPhase, GeneratorManager};

/// Advancement WIT API re-exports.
pub mod advancement {
    pub use crate::wit::pumpkin::plugin::advancement::{
        AdvancementDisplay, AdvancementInfo, AdvancementProgress, FrameType,
    };
}

/// Java dialog WIT API re-exports.
pub mod java_dialog {
    pub use crate::wit::pumpkin::plugin::java_dialogs::{
        Action, ActionButton, AfterAction, CustomClickAction, Dialog, DialogBody, DialogInput,
        DialogInputBool, DialogInputNumberRange, DialogInputSingleOption, DialogInputText,
        DialogItem, DialogMessage, DialogMultiline, DialogType, DynamicCustomAction, Link,
        LinkLabel, LinkType,
    };
}

/// WIT-based logging subscriber.
pub mod logging;

#[allow(clippy::too_many_arguments, missing_docs)]
pub mod wit {
    wit_bindgen::generate!({
        skip: ["init-plugin"],
        path: "../pumpkin-plugin-wit/v0.2",
        world: "plugin-with-generation-workers",
        chainable_methods: [
            "pumpkin:plugin/command@0.2.0#command",
            "pumpkin:plugin/command@0.2.0#command-node",
            "pumpkin:plugin/text@0.2.0#text-component"
        ]
    });

    use super::Component;
    export!(Component);
}

struct Component;

/// Metadata that describes a plugin to the server.
pub struct PluginMetadata {
    /// The human-readable name of the plugin.
    pub name: String,
    /// The plugin's version string (e.g. `"1.0.0"`).
    pub version: String,
    /// The list of plugin authors.
    pub authors: Vec<String>,
    /// A short description of what the plugin does.
    pub description: String,
    /// The list of plugin dependencies.
    pub dependencies: Vec<String>,
    /// The list of permissions requested by the plugin.
    pub permissions: Vec<String>,
}

impl wit::exports::pumpkin::plugin::metadata::Guest for Component {
    /// Returns the plugin metadata to the host.
    fn get_metadata() -> wit::exports::pumpkin::plugin::metadata::PluginMetadata {
        let metadata = plugin().metadata();
        wit::exports::pumpkin::plugin::metadata::PluginMetadata {
            name: metadata.name,
            version: metadata.version,
            authors: metadata.authors,
            description: metadata.description,
            dependencies: metadata.dependencies,
            permissions: metadata.permissions,
        }
    }
}

impl wit::Guest for Component {
    /// WIT entry point — delegates to [`Plugin::on_load`].
    async fn on_load(context: Context) -> Result<(), String> {
        worldgen::register_worker_generators(plugin());
        plugin().on_load_erased(context).await
    }

    /// WIT entry point of a generation worker instance — registers the worker generators
    /// ([`Plugin::register_generators`]) and returns their ids.
    fn init_generation_worker() -> Vec<u32> {
        worldgen::register_worker_generators(plugin())
    }

    /// WIT entry point — delegates to [`Plugin::on_unload`].
    async fn on_unload(context: Context) -> Result<(), String> {
        plugin().on_unload_erased(context).await
    }

    /// WIT entry point — dispatches an incoming event to the registered handler for `event_id`.
    ///
    /// Returns the event unchanged if no handler is registered for the given id.
    async fn handle_event(event_id: u32, server: Server, event: events::Event) -> events::Event {
        let handler = EVENT_HANDLERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&event_id)
            .cloned();
        if let Some(handler) = handler {
            handler.handle_erased(server, event).await
        } else {
            event
        }
    }

    /// WIT entry point — dispatches an incoming command invocation to the registered handler for `command_id`.
    ///
    /// Returns a [`CommandError`](command::CommandError) if no handler is registered for the given id.
    async fn handle_command(
        command_id: u32,
        sender: command::CommandSender,
        server: Server,
        args: command::ConsumedArgs,
    ) -> Result<i32, command::CommandError> {
        let handler = COMMAND_HANDLERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&command_id)
            .cloned();
        match handler {
            Some(handler) => handler.handle_erased(sender, server, args).await,
            None => Err(command::CommandError::CommandFailed(TextComponent::text(
                &format!("no handler registered for command id {command_id}"),
            ))),
        }
    }

    /// WIT entry point — dispatches an incoming command suggestion request to the registered handler.
    async fn handle_command_suggestion(
        handler_id: u32,
        sender: command::CommandSender,
        server: Server,
        request: command::SuggestionRequest,
    ) -> command::CommandSuggestions {
        let handler = COMMAND_SUGGESTION_HANDLERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&handler_id)
            .cloned();
        if let Some(handler) = handler {
            handler.suggest_erased(sender, server, request).await
        } else {
            command::CommandSuggestions {
                start: request.start,
                length: 0,
                values: Vec::new(),
            }
        }
    }

    /// WIT entry point — dispatches a scheduled task invocation to the registered handler for `handler_id`.
    async fn handle_task(handler_id: u32, server: Server) {
        let handler = TASK_HANDLERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(handler_id);
        if let Some(handler) = handler {
            handler(server).await;
        }
    }

    async fn handle_ai_goal_can_start(
        goal_id: u32,
        server: Server,
        entity: entity::Entity,
    ) -> bool {
        match crate::ai::goal(goal_id) {
            Some(goal) => goal.can_start_erased(server, entity).await,
            None => false,
        }
    }

    async fn handle_ai_goal_should_continue(
        goal_id: u32,
        server: Server,
        entity: entity::Entity,
    ) -> bool {
        match crate::ai::goal(goal_id) {
            Some(goal) => goal.should_continue_erased(server, entity).await,
            None => false,
        }
    }

    async fn handle_ai_goal_start(goal_id: u32, server: Server, entity: entity::Entity) {
        if let Some(goal) = crate::ai::goal(goal_id) {
            goal.start_erased(server, entity).await;
        }
    }

    async fn handle_ai_goal_tick(goal_id: u32, server: Server, entity: entity::Entity) {
        if let Some(goal) = crate::ai::goal(goal_id) {
            goal.tick_erased(server, entity).await;
        }
    }

    async fn handle_ai_goal_stop(goal_id: u32, server: Server, entity: entity::Entity) {
        if let Some(goal) = crate::ai::goal(goal_id) {
            goal.stop_erased(server, entity).await;
        }
    }

    async fn handle_ipc_message(
        sender: wit::PluginId,
        message: wit::IpcMessage,
    ) -> Result<wit::IpcMessage, String> {
        plugin().handle_ipc_message_erased(sender, message).await
    }

    /// WIT entry point of a task worker instance — delegates to
    /// [`Plugin::handle_worker_task`].
    async fn handle_worker_task(task: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        plugin().handle_worker_task_erased(task, input).await
    }

    async fn handle_generate_phase(
        generator_id: u32,
        phase: wit::pumpkin::plugin::world::GenerationPhase,
        chunk: wit::pumpkin::plugin::world::ChunkBuffer,
    ) {
        let generator = crate::worldgen::GENERATOR_HANDLERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&generator_id)
            .cloned();
        if let Some(generator) = generator {
            let mut buffer = crate::worldgen::ChunkBuffer::new(chunk);
            match phase {
                wit::pumpkin::plugin::world::GenerationPhase::Biomes => {
                    generator.generate_biomes(&mut buffer);
                }
                wit::pumpkin::plugin::world::GenerationPhase::Noise => {
                    generator.generate_noise(&mut buffer);
                }
                wit::pumpkin::plugin::world::GenerationPhase::Surface => {
                    generator.generate_surface(&mut buffer);
                }
                wit::pumpkin::plugin::world::GenerationPhase::Features => {
                    generator.generate_features(&mut buffer);
                }
            }
        }
    }

    async fn handle_block_callback(
        server: Server,
        block: String,
        call: custom_block::BlockCall,
    ) -> custom_block::BlockCallResult {
        crate::custom_block::dispatch_block_call(server, block, call).await
    }

    async fn handle_block_entity_callback(
        server: Server,
        type_id: String,
        call: custom_block::BlockEntityCall,
    ) {
        crate::custom_block::dispatch_block_entity_call(server, type_id, call).await;
    }
}

/// Convenience alias for `core::result::Result<T, String>` used throughout the plugin API.
pub type Result<T, E = String> = core::result::Result<T, E>;

/// A pinned, boxed future, used where the SDK stores async handlers behind `dyn`.
///
/// Plugins run single-threaded in WebAssembly, so these futures are not `Send`.
pub type BoxFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + 'a>>;

/// The trait that every Pumpkin plugin must implement.
///
/// Use the [`register_plugin!`] macro to register your implementation with the runtime.
///
/// Callbacks are `async`: most host calls in the v0.2 API are async and are awaited from them.
/// While a callback awaits a host call, the server may call back into the same plugin (an event
/// fired by `set-block-state`, for example), so callbacks use shared references. Implementations
/// that mutate plugin state must use interior mutability, and must not hold a lock across an
/// `.await`.
#[allow(async_fn_in_trait)]
pub trait Plugin: Send + Sync {
    /// Creates a new instance of the plugin.
    ///
    /// Called once by the runtime before [`on_load`](Plugin::on_load). It must not call host
    /// functions.
    fn new() -> Self
    where
        Self: Sized;

    /// Returns the metadata for this plugin. It must not call host functions.
    fn metadata(&self) -> PluginMetadata;

    /// Called when the plugin is loaded by the server.
    ///
    /// Use this to register event handlers, commands, custom blocks, and perform any setup work.
    async fn on_load(&self, _context: Context) -> Result<()> {
        Ok(())
    }

    /// Called when the plugin is unloaded by the server.
    ///
    /// Use this to clean up any resources acquired during [`on_load`](Plugin::on_load).
    async fn on_unload(&self, _context: Context) -> Result<()> {
        Ok(())
    }

    /// Called when the plugin receives a message from another plugin.
    async fn handle_ipc_message(
        &self,
        _sender: wit::PluginId,
        _message: wit::IpcMessage,
    ) -> Result<wit::IpcMessage, String> {
        Err("This plugin cannot receive messages.".to_string())
    }

    /// Registers the plugin's parallel chunk generators with
    /// [`GeneratorManager::register`](worldgen::GeneratorManager::register).
    ///
    /// Called once in the plugin's main instance right before [`on_load`](Plugin::on_load),
    /// and once in each of the server's generation worker instances of the plugin. Generators
    /// registered here get the same ids in every instance, and the server runs their phases on
    /// the workers: many chunks at once, never waiting for the plugin's events, commands or
    /// tasks. Generators registered elsewhere (in `on_load`) run on the main instance only.
    ///
    /// Keep the ids (in a `OnceLock` field, say) to use them in `on_load`. Register the same
    /// generators in the same order every time and call no host functions here: a worker
    /// instance has no context and never runs `on_load`, so a generator running there should
    /// only use its [`ChunkBuffer`](worldgen::ChunkBuffer) and logging.
    fn register_generators(&self) {}

    /// Runs one task sent with [`workers::run`](wit::pumpkin::plugin::workers::run) or
    /// `run_all`, in one of the server's task worker instances of the plugin, and returns its
    /// output. Workers run in parallel on different cores.
    ///
    /// A worker is a separate instance: `on_load` never ran there and it shares no memory with
    /// the main instance, so the task must get everything it needs from `input`. Call no host
    /// functions that need a plugin context (players, worlds, ...); logging works.
    async fn handle_worker_task(&self, task: String, _input: Vec<u8>) -> Result<Vec<u8>, String> {
        Err(format!("This plugin has no worker task `{task}`."))
    }
}

/// Object-safe form of [`Plugin`], implemented for every plugin type.
#[doc(hidden)]
pub trait ErasedPlugin: Send + Sync {
    fn metadata(&self) -> PluginMetadata;
    fn on_load_erased(&self, context: Context) -> BoxFuture<'_, Result<()>>;
    fn on_unload_erased(&self, context: Context) -> BoxFuture<'_, Result<()>>;
    fn handle_ipc_message_erased(
        &self,
        sender: wit::PluginId,
        message: wit::IpcMessage,
    ) -> BoxFuture<'_, Result<wit::IpcMessage, String>>;
    fn register_generators(&self);
    fn handle_worker_task_erased(
        &self,
        task: String,
        input: Vec<u8>,
    ) -> BoxFuture<'_, Result<Vec<u8>, String>>;
}

impl<P: Plugin> ErasedPlugin for P {
    fn metadata(&self) -> PluginMetadata {
        Plugin::metadata(self)
    }

    fn on_load_erased(&self, context: Context) -> BoxFuture<'_, Result<()>> {
        Box::pin(Plugin::on_load(self, context))
    }

    fn on_unload_erased(&self, context: Context) -> BoxFuture<'_, Result<()>> {
        Box::pin(Plugin::on_unload(self, context))
    }

    fn handle_ipc_message_erased(
        &self,
        sender: wit::PluginId,
        message: wit::IpcMessage,
    ) -> BoxFuture<'_, Result<wit::IpcMessage, String>> {
        Box::pin(Plugin::handle_ipc_message(self, sender, message))
    }

    fn register_generators(&self) {
        Plugin::register_generators(self);
    }

    fn handle_worker_task_erased(
        &self,
        task: String,
        input: Vec<u8>,
    ) -> BoxFuture<'_, Result<Vec<u8>, String>> {
        Box::pin(Plugin::handle_worker_task(self, task, input))
    }
}

#[doc(hidden)]
pub fn register_plugin(build_plugin: fn() -> Box<dyn ErasedPlugin>) {
    let _ = tracing::subscriber::set_global_default(WitSubscriber::new());
    assert!(
        PLUGIN.set(build_plugin()).is_ok(),
        "register_plugin must only be called once"
    );
}

/// Returns a reference to the currently loaded plugin instance.
///
/// # Panics
/// If called before [`register_plugin`] has initialized `PLUGIN`.
fn plugin() -> &'static dyn ErasedPlugin {
    #[allow(clippy::expect_used)]
    PLUGIN
        .get()
        .map(Box::as_ref)
        .expect("PLUGIN must be initialized with register_plugin before use")
}

/// The singleton plugin instance, initialised by [`register_plugin`].
static PLUGIN: OnceLock<Box<dyn ErasedPlugin>> = OnceLock::new();

/// Registers the provided type as a Pumpkin plugin.
///
/// This macro generates the WebAssembly export entry point that the server uses to
/// instantiate the plugin. The type must implement the [`Plugin`] trait.
///
/// # Example
/// ```rust,ignore
/// register_plugin!(MyPlugin);
/// ```
#[macro_export]
macro_rules! register_plugin {
    ($plugin_type:ty) => {
        #[unsafe(export_name = "init-plugin")]
        pub extern "C" fn __init_plugin() {
            $crate::register_plugin(|| Box::new(<$plugin_type as $crate::Plugin>::new()));
        }
    };
}
/// AI and mob goal utilities.
pub mod ai;
/// Persistent custom data containers (Bukkit-style `PersistentDataHolder`).
pub mod persistent_data;
pub use persistent_data::PersistentDataHolder;
/// Game rules definitions and values.
pub use wit::pumpkin::plugin::game_rules::{GameRule, GameRuleValue};
