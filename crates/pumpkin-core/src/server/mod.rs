use crate::block::registry::BlockRegistry;
use crate::command::commands::default_dispatcher;
use crate::command::commands::defaultgamemode::DefaultGamemode;
use crate::data::VanillaData;
use crate::data::datapack::DatapackManager;
use crate::data::player_server::ServerPlayerData;
use crate::entity::NBTStorage;
use crate::item::registry::ItemRegistry;
use crate::net::authentication::fetch_mojang_public_keys;
use crate::net::{ClientPlatform, DisconnectReason, EncryptionError, GameProfile, PlayerConfig};
use crate::plugin::PluginManager;
use crate::plugin::loader::PluginLoader;
use crate::plugin::player::player_login::PlayerLoginEvent;
use crate::plugin::server::server_broadcast::ServerBroadcastEvent;
use crate::server::tick_rate_manager::ServerTickRateManager;
use crate::world::WorldPortal;
use crate::world::custom_bossbar::CustomBossbars;
use crate::world::time::{LevelTime, OVERWORLD_CLOCK, THE_END_CLOCK, default_clock};
use crate::world::weather::Weather;
use crate::{
    command::node::dispatcher::CommandDispatcher, entity::player::Player, world::World,
    world::map::MapManager,
};
use arc_swap::ArcSwap;
use connection_cache::CachedBranding;
pub use connection_cache::CachedStatus;
use key_store::KeyStore;
use pumpkin_config::{AdvancedConfiguration, BasicConfiguration, TelemetryConfig};
use pumpkin_data::dimension::Dimension;
use pumpkin_util::permission::PermissionManager;
use pumpkin_util::text::color::NamedColor;
use pumpkin_world::generation::generator::GeneratorInit;
use pumpkin_world::level::Level;
use pumpkin_world::world::WorldPortalExt;
use pumpkin_world::world_info::data_files::{
    WorldClocksData, read_saved_data, read_weather, read_world_clocks, write_weather,
    write_world_clocks,
};
use tracing::{debug, error, info, warn};

use pumpkin_protocol::java::client::login::CEncryptionRequest;
use pumpkin_protocol::java::client::play::{CChangeDifficulty, CTabList};
use pumpkin_protocol::{ClientPacket, java::client::config::CPluginMessage};
use pumpkin_util::Difficulty;
use pumpkin_util::text::TextComponent;
use pumpkin_world::world_info::anvil::{
    AnvilLevelInfo, LEVEL_DAT_BACKUP_FILE_NAME, LEVEL_DAT_FILE_NAME,
};
use pumpkin_world::world_info::{
    DataPacks, LevelData, WorldInfoError, WorldInfoReader, WorldInfoWriter,
};
use rand::seq::IndexedRandom;
use rayon::prelude::*;
use rsa::PublicKey as RsaPublicKey;
use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32};
use std::{future::Future, sync::atomic::Ordering, time::Duration};
use tokio::sync::OnceCell;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

pub mod builtin_game_tests;
mod connection_cache;
pub(crate) mod debug_profiler;
mod disk_space;
pub mod enchantment;
mod key_store;
pub mod perf_profiler;
pub mod recipe;
mod respawn;
pub mod safety;
pub mod scheduler;
pub mod seasonal_events;
pub mod server_test_manager;
pub mod tick_rate_manager;
pub mod ticker;
pub mod world_folders;
pub mod world_generators;

pub use recipe::RecipeManager;
pub use respawn::RespawnData;

use crate::data::advancement_data::AdvancementManager;

/// Player permissions and metadata set by plugins (see [`Server::save_permissions`]).
pub const PERMISSIONS_FILE: &str = "permissions.json";

/// Represents a Minecraft server instance.
#[repr(C)]
pub struct Server {
    pub basic_config: BasicConfiguration,
    pub advanced_config: AdvancedConfiguration,
    pub telemetry_config: TelemetryConfig,
    /// Tracks active and completed player session durations for anonymous telemetry.
    pub telemetry_sessions: crate::telemetry::TelemetrySessionTracker,

    pub data: VanillaData,

    /// Plugin manager
    pub plugin_manager: Arc<PluginManager>,
    /// Whether the default worlds still wait for [`Server::finish_world_setup`], and if the
    /// world is new.
    pub pending_world_setup: std::sync::Mutex<Option<bool>>,

    /// Permission manager for the server.
    pub permission_manager: Arc<PermissionManager>,

    /// Handles cryptographic keys for secure communication.
    key_store: OnceCell<Arc<KeyStore>>,
    /// Bedrock OIDC provider keys, fetched on startup for 1.26.10+ token validation.
    pub bedrock_oidc_keys: Arc<OnceCell<(String, pumpkin_auth::jwt::Jwks)>>,
    /// Cached Bedrock server private key (process-lifetime). Generated on first Bedrock login and reused.
    /// Manages server status information.
    listing: CachedStatus,
    /// Saves server branding information.
    branding: CachedBranding,
    /// Saves and dispatches commands to appropriate handlers.
    pub command_dispatcher: ArcSwap<CommandDispatcher>,
    /// Block behaviour.
    pub block_registry: Arc<BlockRegistry>,
    /// Item behaviour.
    pub item_registry: Arc<ItemRegistry>,
    /// Manages multiple worlds within the server.
    pub worlds: ArcSwap<Vec<Arc<World>>>,
    /// All the dimensions that exist on the server.
    pub dimensions: Vec<Dimension>,
    /// Assigns unique IDs to containers.
    container_id: AtomicU32,
    pub recipe_manager: Arc<recipe::RecipeManager>,
    pub datapack_manager: Arc<crate::data::datapack::DatapackManager>,
    pub enchantment_manager: Arc<enchantment::EnchantmentManager>,
    /// Assigns unique IDs to maps.
    /// Mojang's public keys, used for chat session signing
    /// Pulled from Mojang API on startup
    pub mojang_public_keys: ArcSwap<Vec<RsaPublicKey>>,
    /// The server's custom bossbars
    pub bossbars: std::sync::Mutex<CustomBossbars>,
    /// Manages all maps on the server
    pub map_manager: MapManager,
    /// The default gamemode when a player joins the server (reset every restart)
    pub defaultgamemode: std::sync::Mutex<DefaultGamemode>,
    /// Manages player data storage
    pub player_data_storage: ServerPlayerData,
    /// Command storage for `/data` command
    pub command_storage:
        std::sync::Mutex<std::collections::HashMap<String, pumpkin_nbt::compound::NbtCompound>>,
    /// Global server stopwatches
    pub stopwatches: std::sync::Mutex<crate::world::stopwatches::Stopwatches>,
    /// Global server random sequences
    pub random_sequences: std::sync::Mutex<crate::world::random_sequences::RandomSequences>,
    // Manages player advancement
    pub advancement_manager: Arc<AdvancementManager>,
    // Whether the server whitelist is on or off
    pub white_list: AtomicBool,
    /// Manages the server's tick rate, freezing, and sprinting
    pub tick_rate_manager: Arc<ServerTickRateManager>,
    /// Stores the duration of the last 100 ticks for performance analysis
    pub tick_times_nanos: std::sync::Mutex<[i64; 100]>,
    /// Aggregated tick times for efficient rolling average calculation
    pub aggregated_tick_times_nanos: AtomicI64,
    /// Total number of ticks processed by the server
    pub tick_count: AtomicI32,
    /// Vanilla `emptyTicks`: ticks in a row without players.
    empty_ticks: AtomicI32,
    /// Owns the server-wide tick profiling session used by `/debug`.
    pub(crate) debug_profiler: debug_profiler::DebugProfiler,
    /// The metrics recording session driven by `/perf`
    pub perf_profiler: perf_profiler::PerfProfiler,
    /// Random unique Server ID used by Bedrock Edition
    pub server_guid: u64,
    /// Player idle timeout in minutes (0 = disabled)
    pub player_idle_timeout: AtomicI32,
    /// Manages scheduled tasks (e.g. from plugins)
    /// Manages scheduled datapack functions (`/schedule`)
    pub scheduled_functions: Arc<crate::server::scheduler::ScheduledFunctionQueue>,
    tasks: TaskTracker,
    pub runtime: tokio::runtime::Handle,
    /// Dedicated Rayon thread pool for synchronous world and entity simulation (ticks).
    pub simulation_pool: Arc<rayon::ThreadPool>,
    /// Dedicated Rayon thread pool for background CPU computation (RSA, Bedrock crypto, compression).
    pub compute_pool: Arc<rayon::ThreadPool>,
    pub management_hub: Arc<crate::net::management::hub::ManagementHub>,
    /// Cancelled when this server should stop. A child of [`crate::STOP_INTERRUPT`], so a
    /// process-wide stop reaches it, while an integrated server can stop without ending the
    /// process.
    pub stop_token: CancellationToken,
    /// Set once shutdown closes admission, so the shutdown kick pass sees every admitted player.
    admission_closed: std::sync::RwLock<bool>,

    // world stuff which maybe should be put into a struct
    pub level_info: Arc<ArcSwap<LevelData>>,
    world_info_writer: Arc<dyn WorldInfoWriter>,
}

/// What clients show for `message` from `sender` in a chat type without a target (the `chat`
/// decorations of the `chat_type` registry).
fn decorate_chat(message: &TextComponent, sender: &TextComponent, chat_type: u8) -> TextComponent {
    use pumpkin_data::world::{EMOTE_COMMAND, RAW, SAY_COMMAND};
    let key = match chat_type {
        RAW => return message.clone(),
        EMOTE_COMMAND => "chat.type.emote",
        SAY_COMMAND => "chat.type.announcement",
        _ => "chat.type.text",
    };
    TextComponent::translate(key, [sender.clone(), message.clone()])
}

impl Server {
    /// Creates the server and its default worlds. A new world's spawn search and the default
    /// worlds' init/load events wait for [`Server::finish_world_setup`].
    #[expect(clippy::too_many_lines)]
    pub fn new(
        basic_config: BasicConfiguration,
        advanced_config: AdvancedConfiguration,
        telemetry_config: TelemetryConfig,
        vanilla_data: VanillaData,
        plugin_loaders: Vec<Arc<dyn PluginLoader>>,
    ) -> Result<Arc<Self>, WorldInfoError> {
        let permission_manager = Arc::new(PermissionManager::new());
        // Plugin-set player permissions and metadata, kept across restarts.
        if let Ok(text) = std::fs::read_to_string(PERMISSIONS_FILE)
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        {
            permission_manager.load_json(&value);
        }
        // First register the default commands. After that, plugins can put in their own.
        let command_dispatcher = ArcSwap::from_pointee(default_dispatcher(
            &permission_manager,
            &advanced_config.commands,
        ));

        crate::command::set_broadcast_console_to_ops(
            advanced_config.commands.broadcast_console_to_ops,
        );

        crate::world::border::set_absolute_max_size(basic_config.max_world_size);
        crate::world::set_max_chained_updates(basic_config.max_chained_neighbor_updates);
        crate::world::entity_tracker::set_entity_broadcast_range(
            basic_config.entity_broadcast_range_percentage,
        );

        let player_idle_timeout = basic_config.player_idle_timeout;

        let world_path = basic_config.get_world_path();

        let block_registry = super::block::registry::default_registry();

        pumpkin_protocol::bedrock::network_item::BEDROCK_MAP_ITEM_DATA.store(
            advanced_config.networking.bedrock.map_packets,
            std::sync::atomic::Ordering::Relaxed,
        );
        advanced_config.gameplay.install();
        let mut new_world = false;
        let level_info = match AnvilLevelInfo.read_world_info(&world_path) {
            Ok(mut level_info) => {
                DatapackManager::configure_world_packs(&world_path, &mut level_info, false);
                let dat_path = world_path.join(LEVEL_DAT_FILE_NAME);
                if dat_path.exists() {
                    let backup_path = world_path.join(LEVEL_DAT_BACKUP_FILE_NAME);
                    if let Err(err) = fs::copy(&dat_path, &backup_path) {
                        warn!("Failed to create backup {LEVEL_DAT_BACKUP_FILE_NAME}: {err}");
                    }
                }
                level_info
            }
            Err(WorldInfoError::InfoNotFound) => {
                warn!(
                    "No {LEVEL_DAT_FILE_NAME} in {}, creating a new world with seed {}",
                    world_path.display(),
                    basic_config.seed.0 as i64
                );
                let overworld_gen = pumpkin_world::generation::generator::VanillaGenerator::new(
                    basic_config.seed,
                    Dimension::OVERWORLD,
                );
                let mut default_data =
                    LevelData::from_world_generator(basic_config.seed, &overworld_gen);
                if basic_config.hardcore {
                    default_data.difficulty = Difficulty::Hard;
                    default_data.difficulty_locked = true;
                }
                default_data.data_packs = DataPacks {
                    enabled: basic_config.initial_enabled_packs.clone(),
                    disabled: basic_config.initial_disabled_packs.clone(),
                };
                DatapackManager::configure_world_packs(&world_path, &mut default_data, true);
                AnvilLevelInfo.write_world_info(&default_data, &world_path)?;
                new_world = true;
                default_data
            }
            Err(
                error @ (WorldInfoError::UnsupportedDataVersion(_)
                | WorldInfoError::UnsupportedLevelVersion(_)),
            ) => {
                error!("Failed to load world info!");
                error!("{error}");
                error!("Unsupported world version! See the logs for more info.");
                return Err(error);
            }
            Err(error) => {
                error!("Failed to load the world data in {}!", world_path.display());
                error!("{error}");
                error!(
                    "Refusing to continue: a default world would generate different terrain on top of the existing region files. Restore {LEVEL_DAT_FILE_NAME} from {LEVEL_DAT_BACKUP_FILE_NAME}, which also holds a copy of the world seed, or move the world folder aside to start a new world."
                );
                error!("Failed to load the world data! See the logs for more info.");
                return Err(error);
            }
        };

        let mut level_info = level_info;
        if basic_config.hardcore {
            level_info.difficulty = Difficulty::Hard;
            level_info.difficulty_locked = true;
            if let Err(err) = AnvilLevelInfo.write_world_info(&level_info, &world_path) {
                error!("Failed to persist hardcore difficulty fix: {err}");
            }
        }

        let seed = level_info.world_gen_settings.seed;
        let level_info = Arc::new(ArcSwap::new(Arc::new(level_info)));

        let listing = CachedStatus::new(
            &basic_config,
            &advanced_config.networking.java.motd,
            advanced_config.networking.java.max_players,
        );
        let defaultgamemode = std::sync::Mutex::new(DefaultGamemode {
            gamemode: basic_config.default_gamemode,
        });
        let players_dir = world_path.join("players");
        let player_data_storage = ServerPlayerData::new(
            players_dir.join("data"),
            Duration::from_secs(advanced_config.player_data.save_player_cron_interval),
            advanced_config.player_data.save_player_data,
        );
        let advancement_manager = Arc::new(AdvancementManager::new(
            players_dir,
            advanced_config.advancement.enabled,
            advanced_config.advancement.save_advancements,
        ));
        let white_list = AtomicBool::new(basic_config.white_list);

        let tick_rate_manager = Arc::new(ServerTickRateManager::new(basic_config.tps));

        let dimensions = {
            let mut dimensions = vec![Dimension::OVERWORLD];
            if basic_config.allow_nether {
                dimensions.push(Dimension::THE_NETHER);
            }
            if basic_config.allow_end {
                dimensions.push(Dimension::THE_END);
            }
            dimensions
        };
        info!(
            "Enabled dimensions: {:?}",
            dimensions
                .iter()
                .map(|d| d.minecraft_name)
                .collect::<Vec<_>>()
        );

        let management_settings = Arc::new(crate::net::management::hub::ManagementSettings::new(
            &basic_config,
            &advanced_config,
            &advanced_config.networking.management,
        ));
        let management_hub = Arc::new(crate::net::management::hub::ManagementHub::new(
            management_settings,
        ));

        let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let simulation_pool = Arc::new(
            rayon::ThreadPoolBuilder::new()
                .num_threads(cpus)
                .thread_name(|i| format!("Simulation-{i}"))
                .build()
                .map_err(|e| WorldInfoError::IoError(std::io::Error::other(e)))?,
        );
        let compute_threads = (cpus / 2).clamp(2, 8);
        let compute_pool = Arc::new(
            rayon::ThreadPoolBuilder::new()
                .num_threads(compute_threads)
                .thread_name(|i| format!("Compute-{i}"))
                .build()
                .map_err(|e| WorldInfoError::IoError(std::io::Error::other(e)))?,
        );

        let server = Self {
            basic_config,
            advanced_config,
            telemetry_config,
            telemetry_sessions: crate::telemetry::TelemetrySessionTracker::default(),
            data: vanilla_data,
            plugin_manager: Arc::new(PluginManager::new(plugin_loaders)),
            pending_world_setup: std::sync::Mutex::new(None),
            permission_manager,
            container_id: 0.into(),
            recipe_manager: Arc::new(recipe::RecipeManager::new()),
            datapack_manager: Arc::new(crate::data::datapack::DatapackManager::new()),
            enchantment_manager: Arc::new(enchantment::EnchantmentManager::new()),
            worlds: ArcSwap::from_pointee(vec![]),
            dimensions,
            command_dispatcher,
            block_registry: block_registry.clone(),
            item_registry: super::item::items::default_registry(),
            key_store: OnceCell::new(),
            bedrock_oidc_keys: Arc::new(OnceCell::new()),
            listing,
            branding: CachedBranding::new(),
            bossbars: std::sync::Mutex::new(
                pumpkin_world::world_info::data_files::read_saved_data(
                    &world_path,
                    "custom_boss_events",
                )
                .map_or_else(CustomBossbars::new, |(data, _)| {
                    CustomBossbars::from_nbt(&data)
                }),
            ),
            map_manager: MapManager::new(&world_path, level_info.load().map_id),
            defaultgamemode,
            player_data_storage,
            command_storage: std::sync::Mutex::new(std::collections::HashMap::new()),
            stopwatches: std::sync::Mutex::new(
                pumpkin_world::world_info::data_files::read_saved_data(&world_path, "stopwatches")
                    .map_or_else(crate::world::stopwatches::Stopwatches::new, |(data, _)| {
                        crate::world::stopwatches::Stopwatches::from_nbt(&data)
                    }),
            ),
            random_sequences: std::sync::Mutex::new(
                pumpkin_world::world_info::data_files::read_random_sequences(&world_path)
                    .map_or_else(
                        crate::world::random_sequences::RandomSequences::new,
                        |data| crate::world::random_sequences::RandomSequences::from_nbt(&data),
                    ),
            ),
            advancement_manager,
            white_list,
            tick_rate_manager,
            tick_times_nanos: std::sync::Mutex::new([0; 100]),
            aggregated_tick_times_nanos: AtomicI64::new(0),
            tick_count: AtomicI32::new(0),
            empty_ticks: AtomicI32::new(0),
            debug_profiler: debug_profiler::DebugProfiler::new(),
            perf_profiler: perf_profiler::PerfProfiler::default(),
            tasks: TaskTracker::new(),
            stop_token: crate::STOP_INTERRUPT.child_token(),
            admission_closed: std::sync::RwLock::new(false),
            runtime: tokio::runtime::Handle::current(),
            simulation_pool,
            compute_pool,
            scheduled_functions: Arc::new(
                pumpkin_world::world_info::data_files::read_saved_data(
                    &world_path,
                    "scheduled_events",
                )
                // Paper keeps them with the overworld.
                .or_else(|| {
                    pumpkin_world::world_info::data_files::read_saved_data(
                        &world_path.join("dimensions/minecraft/overworld"),
                        "scheduled_events",
                    )
                })
                .map_or_else(
                    crate::server::scheduler::ScheduledFunctionQueue::new,
                    |(data, _)| crate::server::scheduler::ScheduledFunctionQueue::from_nbt(&data),
                ),
            ),
            server_guid: rand::random(),
            player_idle_timeout: AtomicI32::new(player_idle_timeout),
            mojang_public_keys: ArcSwap::from_pointee(Vec::new()),
            world_info_writer: Arc::new(AnvilLevelInfo),
            level_info,
            management_hub,
        };
        let server = Arc::new(server);

        // Fetch / generate keys in background tasks to avoid blocking startup
        let server_clone = server.clone();
        server.spawn_task(async move {
            let key_store = Arc::new(KeyStore::new());
            let _ = server_clone.key_store.set(key_store);
        });

        if server.basic_config.allow_chat_reports {
            let server_clone = server.clone();
            server.spawn_task(async move {
                let auth_config = server_clone
                    .advanced_config
                    .networking
                    .java
                    .authentication
                    .clone();
                let keys = fetch_mojang_public_keys(&auth_config)
                    .await
                    .unwrap_or_else(|e| {
                        error!("Failed to fetch Mojang keys: {e}");
                        Vec::new()
                    });
                server_clone.mojang_public_keys.store(Arc::new(keys));
            });
        }

        if server.advanced_config.networking.bedrock.online_mode
            && server
                .advanced_config
                .networking
                .bedrock
                .authentication
                .enabled
        {
            let server_clone = server.clone();
            server.spawn_task(async move {
                let auth = server_clone
                    .advanced_config
                    .networking
                    .bedrock
                    .authentication
                    .clone();
                let keys = match pumpkin_auth::jwt::fetch_oidc_jwks(
                    auth.url.as_deref(),
                    auth.connect_timeout,
                    auth.read_timeout,
                )
                .await
                {
                    Ok(keys) => keys,
                    Err(error) => {
                        error!("Failed to fetch Bedrock OIDC keys: {error}");
                        (String::new(), pumpkin_auth::jwt::Jwks { keys: Vec::new() })
                    }
                };
                let _ = server_clone.bedrock_oidc_keys.set(keys);
            });
        }

        let mut level_data = server.level_info.load_full();
        let mut dimension_definitions = std::collections::HashMap::new();
        server.datapack_manager.load_all_with_dimensions(
            &world_path,
            &level_data.data_packs.enabled,
            &server.recipe_manager,
            Some(&mut dimension_definitions),
        );
        // Vanilla creates a new world's dimensions from `level-type` once the data packs are
        // loaded, so a data pack's preset can be used.
        if new_world {
            let mut info = (*level_data).clone();
            info.world_gen_settings = pumpkin_world::world_info::WorldGenSettings::from_level_type(
                &server.basic_config.level_type,
                &server.basic_config.generator_settings,
                server.basic_config.seed,
            );
            info.world_gen_settings.seed = level_data.world_gen_settings.seed;
            info.world_gen_settings.generate_structures = server.basic_config.generate_structures;
            if info.world_gen_settings != level_data.world_gen_settings {
                AnvilLevelInfo.write_world_info(&info, &world_path)?;
                server.level_info.store(Arc::new(info));
                level_data = server.level_info.load_full();
            }
        }
        let dimensions = DatapackManager::resolve_dimensions(
            level_data.world_gen_settings.dimensions.clone(),
            dimension_definitions,
            &server.dimensions,
        )?;

        let mut worlds_vec = Vec::new();
        let scoreboard = Arc::new(std::sync::Mutex::new(World::read_scoreboard(&world_path)));
        // Vanilla's clocks are the server's: the worlds without one show the overworld's.
        let [overworld_time, end_time] = {
            let info = server.level_info.load();
            [OVERWORLD_CLOCK, THE_END_CLOCK].map(|clock| {
                Arc::new(std::sync::Mutex::new(LevelTime::from_saved(
                    info.clocks.get(clock).copied().unwrap_or_default(),
                    info.game_time,
                )))
            })
        };
        for dim in &server.dimensions {
            info!(
                "Loading {}",
                TextComponent::text(dim.minecraft_name.to_string())
                    .color_named(NamedColor::DarkGreen)
                    .to_pretty_console()
            );
            let config = Arc::new(server.advanced_config.world.clone());
            let dim = server
                .datapack_manager
                .with_dimension_type_attributes(dim.clone());
            // The generator a data pack's dimension definition gives, else the saved one.
            let generator = dimensions
                .get(dim.minecraft_name)
                .map(|definition| &definition.generator);
            let level = Level::from_root_folder_with_generator(
                &config,
                world_path.clone(),
                seed,
                dim.clone(),
                generator,
                level_data.world_gen_settings.generate_structures,
            );
            let level_time = if default_clock(dim.minecraft_name) == Some(THE_END_CLOCK) {
                &end_time
            } else {
                &overworld_time
            };
            let mut world = World::load_with_scoreboard(
                level.clone(),
                server.level_info.clone(),
                dim,
                block_registry.clone(),
                Arc::downgrade(&server),
                scoreboard.clone(),
            );
            world.level_time = level_time.clone();
            world.weather =
                std::sync::Mutex::new(Weather::from_saved(&server.level_info.load().weather));
            let world = Arc::new(world);
            let portal: Arc<dyn WorldPortalExt> = Arc::new(WorldPortal(world.clone()));
            level.world_portal.store(Arc::new(Some(portal)));
            worlds_vec.push(world);
        }

        server.worlds.store(Arc::new(worlds_vec));
        // Plugins load after this returns. The default worlds' init/load events and a new
        // world's spawn search (which generates the spawn chunks) wait for them, so a plugin
        // generator set in `on-load` or through `[world.generators]` makes the first chunk.
        *server
            .pending_world_setup
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(new_world);

        info!("All worlds loaded successfully.");

        let enabled_packs = server.level_info.load().data_packs.enabled.clone();
        server
            .datapack_manager
            .load_all(&world_path, &enabled_packs, &server.recipe_manager);
        server.datapack_manager.freeze_enchantments();

        crate::net::item_view::install(&server);

        Ok(server)
    }

    /// Puts the plugin generators named in the advanced config's `[world.generators]` on the
    /// default worlds. Runs once plugins have loaded, before those worlds generate a chunk.
    pub fn apply_configured_generators(&self) {
        let seed = self.level_info.load().world_gen_settings.seed as u64;
        for (dimension, spec) in &self.advanced_config.world.generators {
            let dimension_name = if dimension.contains(':') {
                dimension.clone()
            } else {
                format!("minecraft:{dimension}")
            };
            let worlds = self.worlds.load();
            let Some(world) = worlds
                .iter()
                .find(|world| world.dimension.minecraft_name == dimension_name)
            else {
                warn!("[world.generators]: no default world of dimension {dimension_name}");
                continue;
            };
            let Some(generator) = world_generators::get(spec)
                .and_then(|factory| factory(world.dimension.clone(), seed))
                .and_then(|choice| choice.build(seed, &world.dimension))
            else {
                error!(
                    "[world.generators]: no plugin registered the world generator '{spec}' for {dimension_name}; it keeps its own generator"
                );
                continue;
            };
            world.level.set_world_gen(generator);
            info!("{dimension_name} generates with the plugin world generator '{spec}'");
        }
    }

    /// The default worlds' setup that waits for plugins: their init and load events, a new
    /// world's spawn search and the `#minecraft:load` functions. Runs once.
    pub async fn finish_world_setup(self: &Arc<Self>) {
        let Some(new_world) = self
            .pending_world_setup
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        else {
            return;
        };
        let worlds = self.worlds.load_full();
        for world in worlds.iter() {
            let mut world_init_event =
                crate::plugin::api::events::world::world_init::WorldInitEvent::new(world.clone());
            self.plugin_manager.fire(self, &mut world_init_event).await;

            let mut world_load_event =
                crate::plugin::api::events::world::world_load::WorldLoadEvent::new(world.clone());
            self.plugin_manager.fire(self, &mut world_load_event).await;
        }

        // Vanilla `setInitialSpawn`: a new world searches the spawn chunks for dry ground.
        if new_world {
            let overworld = self.get_world_from_dimension(&Dimension::OVERWORLD);
            let info = self.level_info.load_full();
            let origin =
                pumpkin_util::math::vector2::Vector2::new(info.spawn_x >> 4, info.spawn_z >> 4);
            let spawn = crate::world::spawn_finder::initial_spawn(&overworld, origin).await;
            let mut new_info = (*info).clone();
            new_info.spawn_x = spawn.0.x;
            new_info.spawn_y = spawn.0.y;
            new_info.spawn_z = spawn.0.z;
            self.level_info.store(Arc::new(new_info));
            info!(
                "World spawn set to {} {} {}",
                spawn.0.x, spawn.0.y, spawn.0.z
            );
        }

        self.datapack_manager.validate_functions(self);
        let source = self.game_loop_source();
        let _ = self
            .datapack_manager
            .execute_function(self, &source, "#minecraft:load");
    }

    /// Vanilla `ServerFunctionManager.getGameLoopSender`: the server source with game master
    /// permissions and no output, for tick/load functions.
    #[must_use]
    pub fn game_loop_source(self: &Arc<Self>) -> crate::command::CommandSource {
        self.function_compilation_source()
    }

    /// Vanilla `createCommandSourceStack` with `function-permission-level` and no output: the
    /// source of game loop functions and of function validation.
    pub fn function_compilation_source(self: &Arc<Self>) -> crate::command::CommandSource {
        crate::command::CommandSender::Console
            .into_source(self)
            .with_maximum_permission(self.basic_config.function_permission_level)
            .with_silent()
    }

    /// Spawns a task associated with this server. All tasks spawned with this method are awaited
    /// when the server stops. This means tasks should complete in a reasonable (no looping) amount of time.
    pub fn spawn_task<F>(&self, task: F) -> JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.tasks.spawn_on(task, &self.runtime)
    }

    pub fn get_world_from_dimension(&self, dimension: &Dimension) -> Arc<World> {
        let worlds = self.worlds.load();
        worlds
            .iter()
            .find(|w| w.dimension.minecraft_name == dimension.minecraft_name)
            .cloned()
            .or_else(|| worlds.first().cloned())
            .unwrap_or_else(|| {
                error!("No default world exists");
                std::process::exit(1);
            })
    }

    /// The world's level key, as `/execute in` and the client know it: the dimension id
    /// (`minecraft:overworld`) for the default world of each dimension, and
    /// `minecraft:<folder name>` for other worlds (Paper's `WorldCreator` default key), e.g.
    /// `minecraft:arena_1`.
    pub fn world_key(&self, world: &World) -> String {
        let is_default = self
            .worlds
            .load()
            .iter()
            .find(|w| w.dimension.minecraft_name == world.dimension.minecraft_name)
            .is_some_and(|default| std::ptr::eq(default.as_ref(), world));
        if is_default {
            world.dimension.minecraft_name.to_string()
        } else {
            format!("minecraft:{}", world.get_world_name().to_ascii_lowercase())
        }
    }

    /// The world with this level key (see [`Self::world_key`]); `arena_1` and
    /// `minecraft:arena_1` are the same key.
    pub fn world_by_key(&self, key: &str) -> Option<Arc<World>> {
        let key = if key.contains(':') {
            key.to_ascii_lowercase()
        } else {
            format!("minecraft:{}", key.to_ascii_lowercase())
        };
        let worlds = self.worlds.load();
        worlds.iter().find(|w| self.world_key(w) == key).cloned()
    }

    /// The world with this name (`world_nether`, see [`World::plugin_name`]) or dimension id.
    pub fn world_by_name(&self, name: &str) -> Option<Arc<World>> {
        let worlds = self.worlds.load();
        worlds
            .iter()
            .find(|w| w.plugin_name() == name || w.dimension.minecraft_name == name)
            .cloned()
    }

    pub fn create_world(self: &Arc<Self>, name: String, dimension: Dimension) -> Arc<World> {
        self.create_world_with_generator(name, dimension, None)
    }

    /// `create_world` with a chosen generator used instead of the one saved for the world. It
    /// is set before the world loads, so spawn chunks use it too. An already loaded world is
    /// returned unchanged.
    pub fn create_world_with_generator(
        self: &Arc<Self>,
        name: String,
        dimension: Dimension,
        generator: Option<WorldGeneratorChoice>,
    ) -> Arc<World> {
        {
            let worlds = self.worlds.load();
            let world = worlds
                .iter()
                .find(|w| {
                    (w.get_world_name() == name || w.plugin_name() == name)
                        && w.dimension == dimension
                })
                .cloned();
            if let Some(world) = world {
                return world;
            }
        }

        let world_path = self.basic_config.get_world_path().join(name);
        let registry = self.block_registry.clone();
        let l_info = self.level_info.clone();
        let weak = Arc::downgrade(self);
        let config = Arc::new(self.advanced_config.world.clone());
        let seed = self.level_info.load().world_gen_settings.seed;

        let dimension = self
            .datapack_manager
            .with_dimension_type_attributes(dimension);
        let level =
            pumpkin_world::dimension::into_level(dimension.clone(), &config, world_path, seed);
        if let Some(generator) = generator.and_then(|choice| choice.build(seed as u64, &dimension))
        {
            level.set_world_gen(generator);
        }
        let scoreboard = self
            .worlds
            .load()
            .first()
            .map_or_else(Arc::default, |world| world.scoreboard.clone());
        let world: World = World::load_with_scoreboard(
            level.clone(),
            l_info,
            dimension,
            registry,
            weak,
            scoreboard,
        );
        // Clients get the game time of the overworld in every world (`sync_game_time`).
        let world_age = self.worlds.load().first().map_or(0, |w| w.get_world_age());
        world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .world_age = world_age;
        Self::load_own_time(&world);
        let world = Arc::new(world);
        let portal: Arc<dyn WorldPortalExt> = Arc::new(WorldPortal(world.clone()));
        level.world_portal.store(Arc::new(Some(portal)));
        self.worlds.rcu(|worlds| {
            let mut new_worlds = (**worlds).clone();
            new_worlds.push(world.clone());
            new_worlds
        });
        let mut event =
            crate::plugin::api::events::world::world_init::WorldInitEvent::new(world.clone());
        self.plugin_manager.fire_blocking(self, &mut event);
        world
    }

    pub async fn unload_world(&self, name: &str) -> Result<(), String> {
        let worlds = self.worlds.load();
        let world_to_unload = self
            .world_by_name(name)
            .ok_or_else(|| format!("World '{name}' not found"))?;

        if let Some(first_world) = worlds.first()
            && Arc::ptr_eq(first_world, &world_to_unload)
        {
            return Err("Cannot unload the primary/default world".to_string());
        }

        let player_count = world_to_unload.players.load().len();
        if player_count > 0 {
            return Err(format!(
                "Cannot unload world '{name}': {player_count} players are still in this world"
            ));
        }

        self.save_own_time(&world_to_unload);
        world_to_unload.shutdown().await;
        world_to_unload.unload().await;
        // Unload handlers can reopen regions after shutdown flushed them.
        world_to_unload.level.flush_all_regions().await;
        // Break the Level-to-World reference after the last unload callback.
        world_to_unload.level.world_portal.store(Arc::new(None));

        self.worlds.rcu(|w_list| {
            let mut new_list = (**w_list).clone();
            new_list.retain(|w| !Arc::ptr_eq(w, &world_to_unload));
            new_list
        });

        Ok(())
    }

    /// The saved clock and weather of a world with a folder of its own, if it has any.
    fn load_own_time(world: &World) {
        let folder = &world.level.level_folder.root_folder;
        if let Some(clock) = read_world_clocks(folder)
            .clocks
            .get(world.dimension.minecraft_name)
        {
            let mut time = world
                .level_time
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *time = LevelTime::from_saved(*clock, time.world_age);
        }
        if world.can_have_weather() && read_saved_data(folder, "weather").is_some() {
            *world
                .weather
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Weather::from_saved(&read_weather(folder));
        }
    }

    /// Whether a plugin created the world, with a folder, a clock and weather of its own.
    pub(crate) fn has_own_folder(&self, world: &World) -> bool {
        world.level.level_folder.root_folder != self.basic_config.get_world_path()
    }

    /// Saves the clock and the weather of a world with a folder of its own into that folder;
    /// those of the default worlds are in the level data.
    fn save_own_time(&self, world: &World) {
        if !self.has_own_folder(world) {
            return;
        }
        let folder = &world.level.level_folder.root_folder;
        let data_version = self.level_info.load().data_version;
        let clock = world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pack_state();
        // A folder can hold several dimensions, each with its clock.
        let mut data = WorldClocksData {
            data_version,
            ..read_world_clocks(folder)
        };
        data.clocks
            .insert(world.dimension.minecraft_name.to_string(), clock);
        let mut result = write_world_clocks(folder, &data);
        if result.is_ok() && world.can_have_weather() {
            let weather = world
                .weather
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .pack(data_version);
            result = write_weather(folder, &weather);
        }
        if let Err(err) = result {
            error!(
                "Failed to save the time of world {}: {err}",
                world.get_world_name()
            );
        }
    }

    /// Puts the game time, the clocks and the weather of the default worlds in the level data,
    /// which is what gets saved, and saves those of the other worlds.
    fn store_time_and_weather(&self) {
        let worlds = self.worlds.load();
        let Some(overworld) = worlds.first() else {
            return;
        };
        let world_age = overworld.get_world_age();
        let mut clocks = HashMap::new();
        for world in worlds.iter() {
            if self.has_own_folder(world) {
                self.save_own_time(world);
            } else if let Some(clock) = default_clock(world.dimension.minecraft_name) {
                clocks.entry(clock.to_string()).or_insert_with(|| {
                    world
                        .level_time
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .pack_state()
                });
            }
        }
        let weather = overworld
            .weather
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        self.level_info.rcu(|info| {
            let mut info = (**info).clone();
            info.game_time = world_age;
            info.clocks.extend(clocks.clone());
            info.weather = weather.pack(info.data_version);
            info
        });
    }

    pub fn save_world_info(&self) -> Result<(), WorldInfoError> {
        self.map_manager.save_all();
        self.store_time_and_weather();
        // Older Pumpkin versions kept the map counter here; keep it in step.
        let next_map_id = self.map_manager.peek_next_id();
        if self.level_info.load().map_id != next_map_id {
            self.level_info.rcu(|level_info| {
                let mut new_level_info = (**level_info).clone();
                new_level_info.map_id = next_map_id;
                new_level_info
            });
        }
        let level_data = self.level_info.load();
        let world_path = self.basic_config.get_world_path();
        self.world_info_writer
            .write_world_info(&level_data, &world_path)?;
        self.save_server_data(&world_path, level_data.data_version)?;
        self.save_random_sequences(&world_path, level_data.data_version)
    }

    /// Vanilla saves `CustomBossEvents`, `Stopwatches` and `TimerQueue` with the other server
    /// saved data.
    fn save_server_data(
        &self,
        world_path: &std::path::Path,
        data_version: i32,
    ) -> Result<(), WorldInfoError> {
        let bossbars = self
            .bossbars
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .to_nbt();
        let stopwatches = self
            .stopwatches
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .to_nbt();
        for (name, data) in [
            ("custom_boss_events", bossbars),
            ("stopwatches", stopwatches),
            ("scheduled_events", self.scheduled_functions.to_nbt()),
        ] {
            pumpkin_world::world_info::data_files::write_saved_data(
                world_path,
                name,
                data,
                data_version,
            )?;
        }
        Ok(())
    }

    /// Vanilla saves `RandomSequences` with the other server saved data.
    fn save_random_sequences(
        &self,
        world_path: &std::path::Path,
        data_version: i32,
    ) -> Result<(), WorldInfoError> {
        let data = self
            .random_sequences
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .to_nbt();
        pumpkin_world::world_info::data_files::write_random_sequences(
            world_path,
            data,
            data_version,
        )
    }

    pub fn reload_datapacks(&self, server: &Arc<Self>) {
        let enabled_packs = self.level_info.load().data_packs.enabled.clone();
        let world_path = self.basic_config.get_world_path();
        self.datapack_manager
            .load_all(&world_path, &enabled_packs, &self.recipe_manager);
        self.datapack_manager.validate_functions(server);

        let source = server.game_loop_source();
        let _ = self
            .datapack_manager
            .execute_function(server, &source, "#minecraft:load");

        self.recipe_manager.take_dirty();
        self.sync_tags_to_players();
        self.sync_recipes_to_players();
        // Vanilla `PlayerList.reloadResources`: advancements are resent for the new tree.
        for player in self.get_all_players() {
            let mut advancements = player
                .advancements
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            advancements.refresh_tree();
            advancements.flush_dirty(&player, false);
        }
        // Paper `ServerResourcesReloadedEvent`
        if server
            .plugin_manager
            .has_handlers::<crate::plugin::api::events::server::server_resources_reloaded::ServerResourcesReloadedEvent>()
        {
            let mut event = crate::plugin::api::events::server::server_resources_reloaded::ServerResourcesReloadedEvent {
                cause: "COMMAND".to_string(),
            };
            server.plugin_manager.fire_blocking(server, &mut event);
        }
    }

    /// Sends the datapacks' tags to every Java player again, after they were reloaded.
    fn sync_tags_to_players(&self) {
        let tags = self.datapack_manager.network_tags();
        let packet = pumpkin_protocol::java::client::play::CUpdateTagsPlay::new(&tags);
        for player in self.get_all_players() {
            if let crate::net::ClientPlatform::Java(java_client) = player.client.as_ref()
                && let Ok(data) = java_client.serialize_packet(&packet)
            {
                java_client.try_enqueue_packet(data);
            }
        }
    }

    /// Sends the recipe property sets, stonecutter options and recipe book to every Java
    /// player again, after datapacks or plugins changed recipes.
    pub fn sync_recipes_to_players(&self) {
        let dynamic_recipes = self.recipe_manager.get_dynamic_recipes_internal();
        for player in self.get_all_players() {
            if let crate::net::ClientPlatform::Java(java_client) = player.client.as_ref() {
                send_update_recipes(java_client, &dynamic_recipes);
            }
            // Vanilla `PlayerList.reloadResources` sends the recipe book again.
            player.send_initial_recipe_book(self);
        }
    }

    #[must_use]
    pub fn get_known_packs<'a>(
        &self,
        server_version: &'a str,
        loaded_packs: &'a [crate::data::datapack::LoadedDatapack],
    ) -> Vec<pumpkin_protocol::KnownPack<'a>> {
        self.datapack_manager
            .get_known_packs(self, server_version, loaded_packs)
    }

    #[must_use]
    pub fn get_enabled_features(&self) -> Vec<&'static str> {
        DatapackManager::get_enabled_features(self)
    }

    #[must_use]
    pub fn is_feature_enabled(&self, feature: &str) -> bool {
        DatapackManager::is_feature_enabled(self, feature)
    }

    /// Writes player permissions and metadata set through the API to `permissions.json`.
    pub fn save_permissions(&self) {
        let json = self.permission_manager.to_json();
        let text = serde_json::to_string_pretty(&json).unwrap_or_default();
        if let Err(error) = std::fs::write(PERMISSIONS_FILE, text) {
            error!("Failed to save {PERMISSIONS_FILE}: {error}");
        }
    }

    pub async fn save_all(&self) -> Result<(), String> {
        self.management_hub.broadcast_server_saving();
        self.save_permissions();

        if let Err(err) = self.save_world_info() {
            error!("Failed to save world info: {err}");
            return Err(format!("Failed to save world info: {err}"));
        }

        if let Err(err) = self.player_data_storage.save_all_players(self) {
            error!("Failed to save player data: {err}");
            return Err(format!("Failed to save player data: {err}"));
        }

        if let Err(err) = self
            .advancement_manager
            .save_all_players(&self.get_all_players())
            .await
        {
            error!("Failed to save player advancements: {err}");
            return Err(format!("Failed to save player advancements: {err}"));
        }

        for world in self.worlds.load().iter() {
            world.save().await;
        }

        self.management_hub.broadcast_server_saved();
        self.warn_on_low_disk_space();

        Ok(())
    }

    /// Adds a new player to the server.
    ///
    /// This function takes an `Arc<Client>` representing the connected client and performs the following actions:
    ///
    /// 1. Generates a new entity ID for the player.
    /// 2. Determines the player's gamemode (defaulting to Survival if not specified in configuration).
    /// 3. Selects the world for the player: the dimension saved in its player data, else the overworld.
    /// 4. Creates a new `Player` instance using the provided information.
    /// 5. Adds the player to the chosen world.
    ///
    /// # Arguments
    ///
    /// * `client`: An `Arc<Client>` representing the connected client.
    ///
    /// # Returns
    ///
    /// A tuple containing:
    ///
    /// - `Arc<Player>`: A reference to the newly created player object.
    /// - `Arc<World>`: A reference to the world the player was added to.
    ///
    /// # Note
    ///
    /// You still have to spawn the `Player` in a `World` to let them join and make them visible.
    fn load_player_world(
        &self,
        id: &uuid::Uuid,
    ) -> Option<(Arc<World>, Option<pumpkin_nbt::compound::NbtCompound>)> {
        let first_world = self.worlds.load().first().cloned()?;
        // Vanilla `PrepareSpawnTask`: without a saved dimension where the world spawn is.
        let Ok(Some(data)) = self.player_data_storage.load_data(id) else {
            return Some((self.respawn_world(), None));
        };
        let Some(dimension_key) = data.get_string("Dimension") else {
            return Some((self.respawn_world(), Some(data)));
        };
        let Some(dimension) = Dimension::from_name(dimension_key) else {
            warn!("Invalid dimension key in player data: {dimension_key}");
            return Some((first_world, Some(data)));
        };
        Some((self.get_world_from_dimension(dimension), Some(data)))
    }

    pub fn add_player(
        self: &Arc<Self>,
        client: Arc<ClientPlatform>,
        profile: GameProfile,
        config: Option<PlayerConfig>,
    ) -> Option<(Arc<Player>, Arc<World>)> {
        let gamemode = self
            .defaultgamemode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .gamemode;

        let (world, nbt) = self.load_player_world(&profile.id)?;

        let mut player = Player::new(
            client,
            profile,
            config.clone().unwrap_or_default(),
            &world,
            gamemode,
        );

        if let Some(mut nbt_data) = nbt {
            player.read_nbt(&mut nbt_data);
            // The data file itself proves this is a returning player. Older Bedrock
            // sessions could persist HasPlayedBefore as false and mask a valid Pos.
            player.has_played_before.store(true, Ordering::Relaxed);
        }
        self.player_data_storage.load_stats(
            &player.gameprofile.id,
            player
                .stats
                .get_mut()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );

        // Wrap in Arc after data is loaded
        let player = Arc::new(player);
        // Joining already sends play packets, which must reach `PacketSentEvent` for translation.
        player.client.set_player(player.clone());
        let player_clone = player.clone();
        self.spawn_task(async move {
            let properties = player_clone.gameprofile.properties.load().clone();
            if let Some(mut skin) = Player::fetch_skin(&properties).await {
                if skin.skin_id == "Standard_Custom" {
                    let skin_id = format!("pumpkin:{}", player_clone.gameprofile.id);
                    skin.skin_id.clone_from(&skin_id);
                    skin.full_id = skin_id;
                }
                player_clone.bedrock_skin.store(Arc::new(skin));
            }
        });
        {
            let mut advancements = player
                .advancements
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Err(e) = advancements.load() {
                warn!("Error loading player {}: {e}", player.gameprofile.id);
            }
            advancements.player = Arc::downgrade(&player);
        };

        send_cancellable_blocking! {{
            self;
            &mut PlayerLoginEvent::new(player.clone(), TextComponent::text("You have been kicked from the server"));
            'after: {
                player.screen_handler_sync_handler.store_player(player.clone());
                if !self.admit_player(&world, &player) {
                    player.kick(DisconnectReason::Shutdown, &TextComponent::text("Server stopped"));
                    player.client.clear_player();
                    return None;
                }
                Some({
                    {
                        let mut user_cache = self
                            .data
                            .user_cache
                            .write()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        user_cache.upsert(player.gameprofile.id, player.gameprofile.name.clone());
                    };

                    let player_dto = crate::net::management::dto::PlayerDto::new(
                        Some(player.gameprofile.id),
                        Some(player.gameprofile.name.clone()),
                    );
                    self.management_hub.broadcast_player_joined(&player_dto);
                    if self.telemetry_config.enabled {
                        self.telemetry_sessions.record_join(player.gameprofile.id);
                    }

                    (player, world)
                })
            }

            'cancelled: {
                player.kick(DisconnectReason::Kicked, &event.kick_message);
                player.client.clear_player();
                None
            }
        }}
    }

    pub fn remove_player(&self, player: &Player) {
        // Paper `PlayerConnectionCloseEvent`
        player.world().plugin_event(|| {
            crate::plugin::api::events::player::player_connection_close::PlayerConnectionCloseEvent {
                player_uuid: player.gameprofile.id.to_string(),
                player_name: player.gameprofile.name.clone(),
            }
        });
        if self.telemetry_config.enabled {
            self.telemetry_sessions.record_leave(player);
        }
        let player_dto = crate::net::management::dto::PlayerDto::new(
            Some(player.gameprofile.id),
            Some(player.gameprofile.name.clone()),
        );
        self.management_hub.broadcast_player_left(&player_dto);

        player.increment_stat(
            pumpkin_data::statistic::StatisticCategory::Custom,
            pumpkin_data::statistic::CustomStatistic::LeaveGame as i32,
            1,
        );
    }

    /// Adds player to `world` unless shutdown already closed admission.
    fn admit_player(&self, world: &World, player: &Arc<Player>) -> bool {
        let closed = self
            .admission_closed
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        !*closed && world.add_player(player).is_ok()
    }

    /// Refuses all later joins. Returns once every join in progress is in a world
    pub fn close_admission(&self) {
        *self
            .admission_closed
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
    }

    /// Asks this server to stop: the ticker ends and a standalone server stops accepting
    /// connections and shuts down.
    pub fn stop(&self) {
        self.stop_token.cancel();
    }

    pub async fn shutdown(&self) {
        self.management_hub.broadcast_server_stopping();
        self.save_permissions();

        self.tasks.close();
        debug!("Awaiting tasks for server");
        self.tasks.wait().await;
        debug!("Done awaiting tasks for server");

        info!("Starting worlds");
        for world in self.worlds.load().iter() {
            world.shutdown().await;
        }
        self.store_time_and_weather();
        let level_data = self.level_info.load();
        // then lets save the world info

        if let Err(err) = self
            .world_info_writer
            .write_world_info(&level_data, &self.basic_config.get_world_path())
        {
            error!("Failed to save level.dat: {err}");
        }
        if let Err(err) =
            self.save_server_data(&self.basic_config.get_world_path(), level_data.data_version)
        {
            error!("Failed to save the server data: {err}");
        }
        if let Err(err) =
            self.save_random_sequences(&self.basic_config.get_world_path(), level_data.data_version)
        {
            error!("Failed to save random_sequences.dat: {err}");
        }
        info!("Completed worlds");
    }

    /// Broadcasts a packet to all players in all worlds.
    ///
    /// This function sends the specified packet to every connected player in every world managed by the server.
    ///
    /// # Arguments
    ///
    /// * `packet`: A reference to the packet to be broadcast. The packet must implement the `ClientPacket` trait.
    pub fn broadcast_packet_all<P: ClientPacket>(&self, packet: &P) {
        for world in self.worlds.load().iter() {
            world.broadcast_packet_all(packet);
        }
    }

    /// The view distance Java clients get, which the management server can change.
    #[must_use]
    pub fn view_distance(&self) -> u8 {
        let settings = &self.management_hub.settings;
        settings.view_distance.load(Ordering::Relaxed).clamp(2, 32) as u8
    }

    /// How far around a player chunks tick, which the management server can change.
    #[must_use]
    pub fn simulation_distance(&self) -> u8 {
        let settings = &self.management_hub.settings;
        settings
            .simulation_distance
            .load(Ordering::Relaxed)
            .clamp(2, 32) as u8
    }

    /// Broadcasts custom server links to all players on the server.
    pub fn broadcast_server_links(&self, links: &[pumpkin_protocol::Link<'_>]) {
        let packet = pumpkin_protocol::java::client::play::CPlayServerLinks::new(links);
        self.broadcast_packet_all(&packet);
    }

    pub fn broadcast_tab_list_header_footer(&self, header: &TextComponent, footer: &TextComponent) {
        let packet = CTabList::new(header, footer);
        for world in self.worlds.load().iter() {
            for player in world.players.load().iter() {
                *player
                    .tab_list_header
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = header.clone();
                *player
                    .tab_list_footer
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = footer.clone();
            }
            world.broadcast_packet_all(&packet);
        }
    }

    pub fn broadcast_message(
        self: &Arc<Self>,
        message: &TextComponent,
        sender_name: &TextComponent,
        chat_type: u8,
        target_name: Option<&TextComponent>,
    ) {
        let mut event = ServerBroadcastEvent::new(message.clone(), sender_name.clone());
        self.plugin_manager.fire_blocking(self, &mut event);
        if !event.cancelled {
            // Vanilla `logChatMessage`; these messages never carry a signature.
            info!(
                "[Not Secure] {}",
                decorate_chat(&event.message, &event.sender, chat_type).to_pretty_console()
            );
            for world in self.worlds.load().iter() {
                world.broadcast_message(&event.message, &event.sender, chat_type, target_name);
            }
        }
    }

    /// Vanilla `PlayerList.broadcastChatMessage` for a command's message.
    pub fn broadcast_command_chat(
        self: &Arc<Self>,
        source: &crate::command::CommandSource,
        message: crate::net::chat::PlayerChatMessage,
        chat_type: u8,
    ) {
        let mut event =
            ServerBroadcastEvent::new(message.decorated_content(), source.display_name.clone());
        self.plugin_manager.fire_blocking(self, &mut event);
        if event.cancelled {
            return;
        }
        let message = message.with_unsigned_content(event.message);
        // Vanilla `logChatMessage`
        info!(
            "{}{}",
            if message.is_trusted() {
                ""
            } else {
                "[Not Secure] "
            },
            decorate_chat(&message.decorated_content(), &event.sender, chat_type)
                .to_pretty_console()
        );
        self.broadcast_chat_message(
            &message,
            crate::entity::player::Player::is_text_filtering_enabled,
            None,
            (chat_type + 1).into(),
            &event.sender,
            None,
        );
    }

    pub fn broadcast_chat_message(
        self: &Arc<Self>,
        message: &crate::net::chat::PlayerChatMessage,
        is_filtered: impl Fn(&crate::entity::player::Player) -> bool,
        sender_player: Option<&Arc<crate::entity::player::Player>>,
        chat_type: pumpkin_protocol::codec::var_int::VarInt,
        sender_name: &TextComponent,
        target_name: Option<&TextComponent>,
    ) {
        for world in self.worlds.load().iter() {
            world.broadcast_chat_message(
                message,
                &is_filtered,
                sender_player,
                chat_type,
                sender_name,
                target_name,
            );
        }
    }

    /// Gets the current difficulty of the server.
    pub fn get_difficulty(&self) -> Difficulty {
        self.level_info.load().difficulty
    }

    /// Sets the difficulty of the server.
    ///
    /// This function updates the difficulty level of the server and broadcasts the change to all players.
    /// It also iterates through all worlds to ensure the difficulty is applied consistently.
    /// If `force_update` is `Some(true)`, the difficulty will be set regardless of the current state.
    /// If `force_update` is `Some(false)` or `None`, the difficulty will only be updated if it is not locked.
    ///
    /// # Arguments
    ///
    /// * `difficulty`: The new difficulty level to set. This should be one of the variants of the `Difficulty` enum.
    /// * `force_update`: An optional boolean that, if set to `Some(true)`, forces the difficulty to be updated even if it is currently locked.
    ///
    /// # Note
    ///
    /// Mob spawning reads the difficulty every tick, so nothing else needs updating (vanilla's
    /// `updateMobSpawningFlags` caches it).
    pub fn set_difficulty(&self, difficulty: Difficulty, force_update: bool) {
        let current_info = self.level_info.load();
        if current_info.difficulty_locked && !force_update {
            return;
        }

        let new_difficulty = if self.basic_config.hardcore {
            Difficulty::Hard
        } else {
            difficulty
        };

        let mut new_info = (**current_info).clone();

        new_info.difficulty = new_difficulty;
        let locked = new_info.difficulty_locked;
        self.level_info.store(Arc::new(new_info));

        for world in self.worlds.load().iter() {
            world.set_difficulty(new_difficulty);
            // Paper `WorldDifficultyChangeEvent`
            world.plugin_event(|| crate::plugin::api::events::world::world_difficulty_change::WorldDifficultyChangeEvent {
                world: world.clone(),
                difficulty: format!("{new_difficulty:?}").to_uppercase(),
            });
            world.broadcast_editioned(
                &CChangeDifficulty::new(new_difficulty as u8, locked),
                &pumpkin_protocol::bedrock::client::CSetDifficulty {
                    difficulty: (new_difficulty as u32).into(),
                },
            );
        }
    }

    /// Sets the difficulty lock status of the server and broadcasts the update to all players.
    pub fn set_difficulty_locked(&self, locked: bool) {
        let current_info = self.level_info.load();
        let mut new_info = (**current_info).clone();
        new_info.difficulty_locked = locked;
        let difficulty = new_info.difficulty;
        self.level_info.store(Arc::new(new_info));

        for world in self.worlds.load().iter() {
            world.broadcast_editioned(
                &CChangeDifficulty::new(difficulty as u8, locked),
                &pumpkin_protocol::bedrock::client::CSetDifficulty {
                    difficulty: (difficulty as u32).into(),
                },
            );
        }
    }

    /// Searches for a player by their username across all worlds.
    ///
    /// This function iterates through each world managed by the server and attempts to find a player with the specified username.
    /// If a player is found in any world, it returns an `Arc<Player>` reference to that player. Otherwise, it returns `None`.
    ///
    /// # Arguments
    ///
    /// * `name`: The username of the player to search for.
    ///
    /// # Returns
    ///
    /// An `Option<Arc<Player>>` containing the player if found, or `None` if not found.
    pub fn get_player_by_name(&self, name: &str) -> Option<Arc<Player>> {
        for world in self.worlds.load().iter() {
            if let Some(player) = world.get_player_by_name(name) {
                return Some(player);
            }
        }
        None
    }

    pub fn get_players_by_ip(&self, ip: IpAddr) -> Vec<Arc<Player>> {
        let mut players = Vec::<Arc<Player>>::new();

        for world in self.worlds.load().iter() {
            for player in world.players.load().iter() {
                if player.client.address().ip() == ip {
                    players.push(player.clone());
                }
            }
        }

        players
    }

    /// Returns all players from all worlds.
    pub fn get_all_players(&self) -> Vec<Arc<Player>> {
        let mut players = Vec::<Arc<Player>>::new();

        for world in self.worlds.load().iter() {
            players.extend(world.players.load().iter().cloned());
        }

        players
    }

    pub fn for_each_player<F>(&self, mut f: F)
    where
        F: FnMut(&Arc<Player>),
    {
        let worlds = self.worlds.load();

        for world in worlds.iter() {
            let players = world.players.load();
            for player in players.iter() {
                f(player);
            }
        }
    }

    /// Returns a random player from any of the worlds, or `None` if all worlds are empty.
    pub fn get_random_player(&self) -> Option<Arc<Player>> {
        let players = self.get_all_players();
        players.choose(&mut rand::rng()).map(Arc::<_>::clone)
    }

    /// Searches for a player by their UUID across all worlds.
    ///
    /// This function iterates through each world managed by the server and attempts to find a player with the specified UUID.
    /// If a player is found in any world, it returns an `Arc<Player>` reference to that player. Otherwise, it returns `None`.
    ///
    /// # Arguments
    ///
    /// * `id`: The UUID of the player to search for.
    ///
    /// # Returns
    ///
    /// An `Option<Arc<Player>>` containing the player if found, or `None` if not found.
    pub fn get_player_by_uuid(&self, id: uuid::Uuid) -> Option<Arc<Player>> {
        for world in self.worlds.load().iter() {
            if let Some(player) = world.get_player_by_uuid(id) {
                return Some(player);
            }
        }
        None
    }

    /// Counts the total number of players across all worlds.
    ///
    /// This function iterates through each world and sums up the number of players currently connected to that world.
    ///
    /// # Returns
    ///
    /// The total number of players connected to the server.
    pub fn get_player_count(&self) -> usize {
        let mut count = 0;
        for world in self.worlds.load().iter() {
            count += world.players.load().len();
        }
        count
    }

    /// Similar to [`Server::get_player_count`] >= n, but may be more efficient since it stops its iteration through all worlds as soon as n players were found.
    pub fn has_n_players(&self, n: usize) -> bool {
        let mut count = 0;
        for world in self.worlds.load().iter() {
            count += world.players.load().len();
            if count >= n {
                return true;
            }
        }
        false
    }

    /// Returns the maximum number of Java players allowed on the server: the config value until
    /// MSMP `serversettings/max_players/set` or a plugin (Paper `setMaxPlayers`) changes it.
    #[must_use]
    pub fn max_players(&self) -> u32 {
        self.management_hub
            .settings
            .max_players
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Paper `setMaxPlayers` / MSMP `serversettings/max_players/set`.
    pub fn set_max_players(&self, max_players: u32) {
        self.management_hub
            .settings
            .max_players
            .store(max_players, std::sync::atomic::Ordering::Relaxed);
    }

    /// The server list MOTD: the config value until MSMP `serversettings/motd/set` or a plugin
    /// (Paper `setMotd`) changes it.
    #[must_use]
    pub fn motd(&self) -> Arc<String> {
        self.management_hub.settings.motd.load_full()
    }

    /// The game mode for new players (`/defaultgamemode`, MSMP `serversettings/game_mode`).
    #[must_use]
    pub fn default_gamemode(&self) -> pumpkin_util::GameMode {
        self.defaultgamemode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .gamemode
    }

    /// Vanilla `MinecraftServer.setDefaultGameMode` (`/defaultgamemode`, MSMP
    /// `serversettings/game_mode/set`, Paper `setDefaultGameMode`). Not saved to the config.
    pub fn set_default_gamemode(&self, gamemode: pumpkin_util::GameMode) {
        self.defaultgamemode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .gamemode = gamemode;
        self.management_hub
            .settings
            .game_mode
            .store(Arc::new(format!("{gamemode:?}").to_lowercase()));
    }

    /// Paper `setMotd` / MSMP `serversettings/motd/set`.
    pub fn set_motd(&self, motd: String) {
        self.management_hub.settings.motd.store(Arc::new(motd));
    }

    /// Starts the background telemetry task if enabled in configuration.
    pub fn start_telemetry(self: &Arc<Self>) {
        crate::telemetry::start_telemetry(self.clone());
    }

    /// Generates a new container id.
    pub fn new_container_id(&self) -> u32 {
        self.container_id.fetch_add(1, Ordering::SeqCst)
    }

    /// Generates a new map id (vanilla `getFreeMapId`).
    pub fn next_map_id(&self) -> i32 {
        self.map_manager.next_id()
    }

    pub const fn get_branding(&self) -> CPluginMessage<'_> {
        self.branding.get_branding()
    }

    pub const fn get_status(&self) -> &CachedStatus {
        &self.listing
    }

    async fn get_or_init_key_store(&self) -> &Arc<KeyStore> {
        self.key_store
            .get_or_init(|| async {
                let (tx, rx) = tokio::sync::oneshot::channel();
                self.compute_pool.spawn(move || {
                    let _ = tx.send(Arc::new(KeyStore::new()));
                });
                rx.await.unwrap_or_else(|_| Arc::new(KeyStore::new()))
            })
            .await
    }

    pub async fn encryption_request<'a>(
        &'a self,
        verification_token: &'a [u8; 4],
        should_authenticate: bool,
    ) -> CEncryptionRequest<'a> {
        self.get_or_init_key_store().await.encryption_request(
            "",
            verification_token,
            should_authenticate,
        )
    }

    pub async fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, EncryptionError> {
        let key_store = self.get_or_init_key_store().await.clone();
        let data = data.to_vec();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.compute_pool.spawn(move || {
            let _ = tx.send(key_store.decrypt(&data));
        });
        rx.await.map_err(|_| EncryptionError::FailedDecrypt)?
    }

    pub fn digest_secret(&self, secret: &[u8]) -> String {
        self.key_store.get().map_or_else(
            || KeyStore::new().get_digest(secret),
            |key_store| key_store.get_digest(secret),
        )
    }

    /// Vanilla `ServerCommonPacketListenerImpl.suspendFlushing`. Returns the suspended players.
    fn suspend_player_flushes(&self) -> Vec<Arc<Player>> {
        let mut suspended = Vec::new();
        self.for_each_player(|player| {
            if let Some(java) = player.client.java() {
                java.suspend_flushing();
                suspended.push(player.clone());
            }
        });
        suspended
    }

    /// Vanilla `resumeFlushing` / `Connection.flushChannel` at tick end (~50ms).
    /// Resumes the suspended set, not a fresh world scan
    /// off-tick respawn or world change can leave a player in no world's list at tick end.
    fn resume_player_flushes(suspended: &[Arc<Player>]) {
        for player in suspended {
            if let Some(java) = player.client.java() {
                java.resume_flushing();
            }
        }
    }

    /// Main server tick method. This now handles both player/network ticking (which always runs)
    /// and world/game logic ticking (which is affected by freeze state).
    pub fn tick(self: &Arc<Self>) {
        self.simulation_pool.install(|| {
            // Do not flush mid-tick; `Flush` is `flushChannel`.
            let suspended = self.suspend_player_flushes();
            if self.tick_rate_manager.runs_normally() || self.tick_rate_manager.is_sprinting() {
                self.tick_worlds();
                // Always run player and network ticking, even when game is frozen
            } else {
                self.sync_game_time();
                self.tick_players_and_network();
            }
            if self.recipe_manager.take_dirty() {
                self.sync_recipes_to_players();
            }
            self.flush_pending_block_updates();
            Self::resume_player_flushes(&suspended);
        });
    }

    /// Vanilla `tickServer` with `pause-when-empty-seconds`: counts the ticks without players
    /// and returns whether the worlds are paused. Saves everything when the pause starts.
    pub fn is_paused_when_empty(self: &Arc<Self>) -> bool {
        let settings = &self.management_hub.settings;
        let seconds = settings.pause_when_empty_seconds.load(Ordering::Relaxed);
        let threshold = seconds.saturating_mul(20);
        if threshold <= 0 {
            return false;
        }
        let has_players = self
            .worlds
            .load()
            .iter()
            .any(|world| !world.players.load().is_empty());
        if has_players || self.tick_rate_manager.is_sprinting() {
            self.empty_ticks.store(0, Ordering::Relaxed);
            return false;
        }
        let empty_ticks = self.empty_ticks.load(Ordering::Relaxed).saturating_add(1);
        self.empty_ticks.store(empty_ticks, Ordering::Relaxed);
        if empty_ticks == threshold {
            info!("Server empty for {seconds} seconds, pausing");
            if settings.autosave.load(Ordering::Relaxed) {
                let server = self.clone();
                self.spawn_task(async move {
                    if let Err(err) = server.save_all().await {
                        error!("Failed to save server data: {err}");
                    }
                });
            }
        }
        empty_ticks >= threshold
    }

    fn flush_pending_block_updates(&self) {
        for world in self.worlds.load().iter() {
            world.flush_block_updates();
        }
    }

    /// Ticks essential server functions that must run even when the game is frozen.
    /// This includes player ticking (network, keep-alives) and flushing world updates to clients.
    /// Vanilla `PlayerList.tick`: everyone's latency goes out every 600 ticks.
    fn tick_player_latency(&self) {
        if self.tick_count.load(Ordering::Relaxed) % 600 != 599 {
            return;
        }
        let latencies: Vec<_> = self
            .get_all_players()
            .iter()
            .map(|player| {
                (
                    player.gameprofile.id,
                    [
                        pumpkin_protocol::java::client::play::PlayerAction::UpdateLatency(
                            pumpkin_protocol::codec::var_int::VarInt(player.shown_latency()),
                        ),
                    ],
                )
            })
            .collect();
        if latencies.is_empty() {
            return;
        }
        let entries: Vec<_> = latencies
            .iter()
            .map(
                |(uuid, actions)| pumpkin_protocol::java::client::play::Player {
                    uuid: *uuid,
                    actions,
                },
            )
            .collect();
        self.broadcast_packet_all(
            &pumpkin_protocol::java::client::play::CPlayerInfoUpdate::new(
                pumpkin_protocol::java::client::play::PlayerInfoFlags::UPDATE_LATENCY.bits(),
                &entries,
            ),
        );
    }

    pub fn tick_players_and_network(self: &Arc<Self>) {
        self.tick_player_latency();
        let worlds = self.worlds.load();

        for world in worlds.iter() {
            world.flush_block_updates();

            let players = world.players.load();
            players.par_iter().for_each(|player| {
                player.process_inbound_packets();
            });
            players.par_iter().for_each(|player| {
                player.tick(self);
            });
            world.tick_frozen_vehicles(self);
        }
    }

    /// Ticks the game logic for all worlds. This is the part that is affected by `/tick freeze`.
    pub fn tick_worlds(self: &Arc<Self>) {
        let source = self.game_loop_source();
        let _ = self
            .datapack_manager
            .execute_function(self, &source, "#minecraft:tick");

        self.plugin_manager.tick_loaders(self);

        self.sync_game_time();

        let worlds = self.worlds.load();
        self.tick_clocks(&worlds);
        // Vanilla `ServerLevel.tickTime` of the overworld, right after the time moved on.
        if let Some(overworld) = worlds
            .iter()
            .find(|world| world.dimension.minecraft_name == Dimension::OVERWORLD.minecraft_name)
        {
            self.scheduled_functions
                .tick(self, overworld.get_world_age());
        }
        worlds.par_iter().enumerate().for_each(|(index, world)| {
            safety::mark_world_ticking(index, true);
            world.tick(self);
            safety::mark_world_ticking(index, false);
        });

        // Global tasks
        self.player_data_storage.tick(self);
        // Vanilla saves the level data and the maps with its 6000-tick autosave.
        if self.tick_count.load(Ordering::Relaxed) % 6000 == 5999 {
            if let Err(err) = self.save_world_info() {
                error!("Failed to save world info: {err}");
            }
            self.warn_on_low_disk_space();
        }
    }

    /// Vanilla `ServerClockManager.tick` and the game time of `ServerLevel.tickTime`, once
    /// for every clock and before the worlds tick side by side.
    fn tick_clocks(&self, worlds: &[Arc<World>]) {
        let advance_time = self.level_info.load().game_rules.advance_time;
        for (index, world) in worlds.iter().enumerate() {
            let ticked = worlds[..index]
                .iter()
                .any(|other| Arc::ptr_eq(&other.level_time, &world.level_time));
            if !ticked {
                world
                    .level_time
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .tick(advance_time);
            }
        }
    }

    /// Vanilla `tickChildren` "timeSync": every 20 ticks, also while frozen.
    /// Sync before `tickTime()`. `tick_count + 1` is this vanilla tick.
    fn sync_game_time(&self) {
        if self.tick_count.load(Ordering::Relaxed).wrapping_add(1) % 20 == 0
            && let Some(overworld) =
                self.worlds.load().iter().find(|world| {
                    world.dimension.minecraft_name == Dimension::OVERWORLD.minecraft_name
                })
        {
            overworld.force_game_time_synchronization(self);
        }
    }

    /// Updates the tick time statistics with the duration of the last tick.
    pub fn update_tick_times(&self, tick_duration_nanos: i64) {
        let tick_count = self.tick_count.fetch_add(1, Ordering::Relaxed);
        let index = (tick_count % 100) as usize;

        let mut tick_times = self
            .tick_times_nanos
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let old_time = tick_times[index];
        tick_times[index] = tick_duration_nanos;
        drop(tick_times);

        self.aggregated_tick_times_nanos
            .fetch_add(tick_duration_nanos - old_time, Ordering::Relaxed);

        let target_tick_nanos = self.tick_rate_manager.nanoseconds_per_tick();
        let idle_nanos = target_tick_nanos.saturating_sub(tick_duration_nanos);

        let sample_slice = [
            tick_duration_nanos.max(target_tick_nanos),
            tick_duration_nanos,
            0,
            idle_nanos,
        ];
        let packet = pumpkin_protocol::java::client::play::CDebugSample::new(
            &sample_slice,
            pumpkin_protocol::codec::var_int::VarInt(0),
        );
        for world in self.worlds.load().iter() {
            let players = world.players.load();
            let recipients = players
                .iter()
                .filter(|player| {
                    player.subscribed_debug_sample.load(Ordering::Relaxed)
                        && player.permission_lvl.load() >= pumpkin_util::PermissionLvl::Two
                })
                .filter_map(|player| player.client.java());
            World::broadcast_java_clients(&packet, recipients);
        }
    }

    /// Gets the rolling average tick time over the last 100 ticks, in nanoseconds.
    pub fn get_average_tick_time_nanos(&self) -> i64 {
        let tick_count = self.tick_count.load(Ordering::Relaxed);
        let sample_size = (tick_count as usize).min(100);
        if sample_size == 0 {
            return 0;
        }
        self.aggregated_tick_times_nanos.load(Ordering::Relaxed) / sample_size as i64
    }

    /// Returns the average Milliseconds Per Tick (MSPT).
    pub fn get_mspt(&self) -> f64 {
        let avg_nanos = self.get_average_tick_time_nanos();
        // Convert nanoseconds to decimal milliseconds
        avg_nanos as f64 / 1_000_000.0
    }

    /// Returns the Ticks Per Second (TPS).
    pub fn get_tps(&self) -> f64 {
        let mspt = self.get_mspt();
        if mspt <= 0.0 {
            return 0.0;
        }
        1000.0 / mspt
    }

    /// Returns a copy of the last 100 tick times.
    pub fn get_tick_times_nanos_copy(&self) -> [i64; 100] {
        *self
            .tick_times_nanos
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub async fn register_service(self: &Arc<Self>, service_name: String) {
        let mut service_event =
            crate::plugin::api::events::server::service_register::ServiceRegisterEvent::new(
                service_name,
            );
        self.plugin_manager.fire(self, &mut service_event).await;
    }

    pub async fn unregister_service(self: &Arc<Self>, service_name: String) {
        let mut service_event =
            crate::plugin::api::events::server::service_unregister::ServiceUnregisterEvent::new(
                service_name,
            );
        self.plugin_manager.fire(self, &mut service_event).await;
    }
}

/// A generator for `Server::create_world_with_generator`.
pub enum WorldGeneratorChoice {
    /// Superflat layers (bottom first) and biome; no layers is a void world.
    Flat {
        layers: Vec<pumpkin_world::generation::generator::FlatLayer>,
        biome: String,
    },
    /// Vanilla noise generation with these noise settings (`minecraft:amplified`,
    /// `minecraft:large_biomes`), overworld only.
    Noise(&'static str),
    /// Vanilla noise generation of the dimension with a coordinate warp.
    NoiseWarped(pumpkin_world::generation::generator::NoiseWarp),
    /// Vanilla noise generation of the dimension whose chunks get their biomes replaced by the
    /// populator right after the vanilla biome stage, so surface rules and features follow them.
    NoiseWithBiomePopulator(Arc<dyn pumpkin_world::generation::populator::BiomePopulator>),
    /// A generator built by the caller (plugin generators).
    Custom(Arc<dyn pumpkin_world::generation::generator::CustomChunkGenerator>),
}

impl WorldGeneratorChoice {
    /// The generator for a world of `dimension`, or `None` to keep the world's own (vanilla's
    /// amplified and large biomes presets only change the overworld).
    #[must_use]
    pub fn build(
        self,
        seed: u64,
        dimension: &Dimension,
    ) -> Option<Arc<pumpkin_world::generation::generator::WorldGenerator>> {
        use pumpkin_world::generation::generator::WorldGenerator;
        let seed = pumpkin_util::world_seed::Seed(seed);
        let noise = |settings: Option<&str>| {
            pumpkin_world::generation::get_world_gen_with_all_settings(
                seed,
                dimension.clone(),
                None,
                settings,
                None,
                None,
            )
        };
        match self {
            Self::Flat { layers, biome } => Some(Arc::new(WorldGenerator::Flat(Box::new(
                pumpkin_world::generation::generator::flat::FlatGenerator::new(
                    seed,
                    dimension.clone(),
                    layers,
                    biome,
                ),
            )))),
            Self::Noise(settings) => {
                (*dimension == Dimension::OVERWORLD).then(|| Arc::from(noise(Some(settings))))
            }
            Self::NoiseWarped(warp) => {
                let mut generator = noise(None);
                if let WorldGenerator::Noise(noise) = &mut *generator {
                    noise.warp = Some(warp);
                }
                Some(Arc::from(generator))
            }
            Self::NoiseWithBiomePopulator(populator) => {
                let mut generator = noise(None);
                if let WorldGenerator::Noise(noise) = &mut *generator {
                    noise.biome_populator = Some(populator);
                }
                Some(Arc::from(generator))
            }
            Self::Custom(generator) => Some(Arc::new(WorldGenerator::Custom(generator))),
        }
    }
}

/// Vanilla `ClientboundUpdateRecipesPacket` for one Java player (1.21.2+ clients; older ones
/// get full recipes in a different format and are skipped).
pub fn send_update_recipes(
    java_client: &crate::net::java::JavaClient,
    dynamic_recipes: &[pumpkin_protocol::codec::recipe::DynamicRecipe],
) {
    let version = java_client.version.load();
    if version < pumpkin_util::version::JavaMinecraftVersion::V_1_21_2 {
        return;
    }
    match pumpkin_protocol::java::client::play::encode_update_recipes(dynamic_recipes, version) {
        Ok(body) => {
            let packet = pumpkin_protocol::java::client::play::CUpdateRecipes::new(&body);
            if let Ok(data) = java_client.serialize_packet(&packet) {
                java_client.try_enqueue_packet(data);
            }
        }
        Err(err) => warn!("Failed to encode recipes for a client: {err}"),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{
        AdvancedConfiguration, BasicConfiguration, Dimension, Server, TelemetryConfig, VanillaData,
    };
    use crate::plugin::{
        BoxFuture, EventHandler,
        api::events::{EventPriority, world::world_load::WorldUnloadEvent},
    };
    use pumpkin_config::chunk::{AnvilChunkConfig, ChunkConfig};
    use pumpkin_util::math::vector2::Vector2;
    use pumpkin_world::chunk::{ChunkData, io::Dirtiable};
    use std::{
        fs,
        path::Path,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
    };

    struct ReopenRegionOnUnload {
        pos: Vector2<i32>,
        ran: AtomicBool,
    }

    impl EventHandler<WorldUnloadEvent> for ReopenRegionOnUnload {
        fn handle<'a>(
            &'a self,
            _server: &'a Arc<Server>,
            event: &'a WorldUnloadEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                let level = &event.world.level;
                let root = &level.level_folder.root_folder;
                assert_eq!(open_regions(root), 0);
                assert!(!level.is_chunk_loaded(&self.pos));
                assert!(level.is_chunk_generated(self.pos).await);
                assert_eq!(open_regions(root), 1);
                self.ran.store(true, Ordering::Relaxed);
            })
        }
    }

    fn open_regions(world: &Path) -> usize {
        fs::read_dir("/proc/self/fd")
            .unwrap()
            .filter_map(|entry| fs::read_link(entry.ok()?.path()).ok())
            .filter(|path| {
                path.starts_with(world) && path.extension().is_some_and(|ext| ext == "mca")
            })
            .count()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn unloading_world_closes_anvil_regions() {
        let folder = tempfile::tempdir().unwrap();
        let basic = BasicConfiguration {
            default_level_name: folder.path().to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut advanced = AdvancedConfiguration::default();
        advanced.world.chunk = ChunkConfig::Anvil(AnvilChunkConfig::default());
        let server = Server::new(
            basic,
            advanced,
            TelemetryConfig::default(),
            VanillaData::default(),
            vec![],
        )
        .unwrap();

        let pos = Vector2::new(64, 64);
        let reopen = Arc::new(ReopenRegionOnUnload {
            pos,
            ran: AtomicBool::new(false),
        });
        server.plugin_manager.register::<WorldUnloadEvent, _>(
            reopen.clone(),
            EventPriority::Normal,
            false,
        );

        for retain_world in [false, true] {
            let world = server.create_world("arena".to_owned(), Dimension::OVERWORLD);
            let root = world.level.level_folder.root_folder.clone();
            let chunk = ChunkData::empty_sync(pos.x, pos.y);
            chunk.mark_dirty(true);
            world.level.write_chunks(vec![(pos, chunk)]).await;

            let entities = world.level.get_entity_chunk(pos).await;
            entities.mark_dirty(true);
            world.level.write_entity_chunks(vec![(pos, entities)]).await;

            assert_eq!(open_regions(&root), 2);
            let weak = Arc::downgrade(&world);
            let retained = retain_world.then_some(world);
            server.unload_world("arena").await.unwrap();

            assert!(reopen.ran.swap(false, Ordering::Relaxed));
            assert_eq!(open_regions(&root), 0);
            drop(retained);
            assert!(weak.upgrade().is_none());
            fs::remove_dir_all(&root).unwrap();
        }
        server.shutdown().await;
    }
}
