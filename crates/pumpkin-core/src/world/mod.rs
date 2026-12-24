use crate::block::entities::{BlockEntity, block_entity_from_nbt};
use crate::plugin::api::events::world::{
    chunk_load::ChunkLoad, chunk_populate::ChunkPopulateEvent, chunk_save::ChunkSave,
    chunk_unload::ChunkUnloadEvent,
};
use crossbeam::channel::Receiver;
use dashmap::DashMap;
use pumpkin_data::chunk::Biome;
use pumpkin_data::item::{BedrockItem, BedrockItemVersion};
use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_data::poi_type::PoiType;
use pumpkin_protocol::bedrock::client::item_registry::{CItemRegistry, ItemData};
use pumpkin_protocol::bedrock::client::level_event::{CLevelEvent, LevelEvent};
use pumpkin_protocol::bedrock::client::{
    CBiomeDefinitionList, CJigsawStructureData, CVoxelShapes, block_actor_data::CBlockActorData,
};
use pumpkin_protocol::bedrock::network_item::NetworkItemDescriptor;
use pumpkin_protocol::codec::data_component::data_to_proto_sound;
use pumpkin_world::chunk_system::ChunkLoading;
use pumpkin_world::generation::generator::WorldGenerator;
use pumpkin_world::generation::proto_chunk::GenerationCache;
use pumpkin_world::poi::{PoiStorage, SectionPos};
use rayon::prelude::*;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, RwLock, Weak};
use std::{collections::HashMap, sync::atomic::Ordering};
use tracing::{debug, error, info, trace, warn};

mod active_chunks;
pub mod brightness;
pub mod chunker;
pub mod collider;
mod entity_index;
pub mod exploration_map;
pub mod structure_references;
pub(crate) use entity_index::EntityIndex;
pub mod cat_spawner;
pub mod entity_islands;
pub mod explosion;
pub mod game_event;
pub mod generation_cache;
pub mod loot;
pub mod map;
mod neighbor_updater;
pub mod phantom_spawner;
pub mod poi_scan;
pub mod portal;
mod post_process;
pub mod raid;
pub mod random_sequences;
pub mod stopwatches;
pub mod time;
pub mod village_siege;
pub mod wandering_trader_spawner;

use crate::block::RandomTickArgs;
use crate::world::chunker::is_within_chebyshev_distance;
use crate::{block::BlockEvent, entity::item::ItemEntity};
use crate::{
    block::{
        registry::BlockRegistry,
        {OnNeighborUpdateArgs, OnScheduledTickArgs},
    },
    command::client_suggestions,
    entity::{
        Entity, EntityBase, RemovalReason,
        player::Player,
        r#type::{load_entity_from_nbt, load_static_entity_from_nbt, self_and_passengers},
    },
    error::PumpkinError,
    net::{ClientPlatform, bedrock::BedrockClient, java::JavaClient},
    plugin::{
        block::block_break::BlockBreakEvent,
        player::{
            player_change_world::PlayerChangeWorldEvent, player_join::PlayerJoinEvent,
            player_leave::PlayerLeaveEvent, player_respawn::PlayerRespawnEvent,
        },
    },
    server::Server,
};
use active_chunks::{ActiveChunkTracker, ActivePlayerArea};
use arc_swap::ArcSwap;
use border::Worldborder;
use bytes::BufMut;
pub use explosion::{
    BlockInteraction, DefaultExplosionDamageCalculator, Explosion, ExplosionDamageCalculator,
    ExplosionInteraction, SimpleExplosionDamageCalculator,
};
use pumpkin_config::BasicConfiguration;
use pumpkin_data::block_properties::{blocks_movement, is_air};
use pumpkin_data::block_rotation::{Mirror, Rotation};
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::dimension::Dimension;
use pumpkin_data::entity::MobCategory;
use pumpkin_data::fluid::FluidState;
use pumpkin_data::game_rules::{GameRule, GameRuleValue};
use pumpkin_data::noise_settings::NoiseSettings;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{
    Block, BlockStateId,
    entity::{EntityStatus, EntityType},
    fluid::Fluid,
    item_stack::ItemStack,
    particle::Particle,
    sound::{Sound, SoundCategory},
    world::WorldEvent,
};
use pumpkin_data::{BlockDirection, BlockState, HorizontalFacingExt, translation};
use pumpkin_inventory::screen_handler::InventoryPlayer;
use pumpkin_inventory::{Clearable, Inventory};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::bedrock::client::set_actor_data::{CSetActorData, PropertySyncData};
use pumpkin_protocol::bedrock::client::start_game::{
    BlockProperty, CStartGame, ServerTelemetryData,
};
use pumpkin_protocol::java::client::play::{
    CBlockUpdate, CDisguisedChatMessage, CExplosion, CRespawn, CSetBlockDestroyStage, CWorldEvent,
    PlayerSpawnData,
};
use pumpkin_protocol::java::client::play::{CPlayerSpawnPosition, CSystemChatMessage};
use pumpkin_protocol::java::client::play::{CSetEntityMetadata, Metadata};
use pumpkin_protocol::{
    BClientPacket, ClientPacket, IdOr, SoundEvent,
    bedrock::{
        client::{
            block_event::CBlockEvent as CBedrockBlockEvent,
            common::BuildPlatform,
            creative_content::{
                CCreativeContent, CreativeCategory, CreativeGroupInfoPayload,
                CreativeItemEntryPayload,
            },
            level_sound_event::CLevelSoundEvent,
            player_list::{CPlayerList, PlayerListEntry, Skin},
            remove_actor::CRemoveActor,
            start_game::{Experiments, GamePublishSetting, LevelSettings},
            update_attributes::{AttributeData, CUpdateAttributes},
        },
        server::{
            actor_event::{ActorEventID, SActorEvent},
            text::SText,
        },
    },
    codec::{var_int::VarInt, var_long::VarLong, var_uint::VarUInt, var_ulong::VarULong},
    java::{
        self,
        client::play::{
            CBlockEntityData, CDamageEvent, CEntityStatus, CGameEvent, CLogin, CMultiBlockUpdate,
            CPlayerInfoUpdate, CRemoveEntities, CRemovePlayerInfo, CSetSelectedSlot, CSoundEffect,
            GameEvent, InitChat, PlayerAction, PlayerInfoFlags,
        },
    },
};
use pumpkin_protocol::{
    codec::item_stack_seralizer::{ItemStackSerializer, ItemStackTemplateSerializer},
    java::client::play::{
        CBlockEvent, CParticle, CRemoveMobEffect, CSetEquipment, CUpdateMobEffect,
    },
};
use pumpkin_util::resource_location::ResourceLocation;
use pumpkin_util::text::{TextComponent, color::NamedColor};
use pumpkin_util::version::JavaMinecraftVersion;
use pumpkin_util::{
    Difficulty,
    math::{boundingbox::BoundingBox, position::BlockPos, vector3::Vector3},
};
use pumpkin_util::{
    math::{position::chunk_section_from_pos, vector2::Vector2},
    random::{RandomImpl, get_seed, xoroshiro128::Xoroshiro},
};
use pumpkin_world::world::{GetBlockError, WorldPortalExt};
use pumpkin_world::{
    CURRENT_BEDROCK_MC_VERSION, biome,
    chunk::{io::Dirtiable, palette::bedrock_water_state},
};
use pumpkin_world::{chunk::ChunkData, chunk_system::ChunkPos, world::BlockAccessor};
use pumpkin_world::{
    level::Level,
    tick::{TickPriority, order},
};
pub use pumpkin_world::{world::BlockFlags, world_info::LevelData};
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{RngExt, rng};
use scoreboard::Scoreboard;
use time::LevelTime;

pub mod block_placer;
pub mod border;
pub mod bossbar;
mod chunk_tickets;
pub mod custom_bossbar;
pub mod dragon_fight;
pub mod end_podium;
pub mod entity_tracker;
pub mod environment;
pub mod natural_spawner;
mod player_touch;
pub(crate) use player_touch::pickup_area;
pub mod score_criteria;
pub mod scoreboard;
pub mod spawn_finder;
pub mod structure_spawns;
pub mod village_spawners;
pub mod waypoints;
pub mod weather;

pub use environment::EnvironmentAttributes;
pub use neighbor_updater::set_max_chained_updates;
pub use pumpkin_data::environment_attribute::{Activity, MoonPhase};

use crate::plugin::api::events::{Cancellable, Payload};
use crate::world::natural_spawner::{SpawnState, spawn_for_chunk};
use crate::world::player_touch::{pickup_body, touch_entities};
use pumpkin_config::lighting::LightingEngineConfig;
use pumpkin_data::effect::StatusEffect;
use pumpkin_world::chunk::ChunkHeightmapType::{self, MotionBlocking, WorldSurface};
use pumpkin_world::generation::biome::get_biome_blend;
use uuid::Uuid;
use weather::Weather;

const MAX_LIGHT_LEVEL: u8 = 15;
const LIGHTNING_ROD_SEARCH_RADIUS: i32 = 128;
pub const MOON_BRIGHTNESS_PER_PHASE: [f32; 8] = [1.0, 0.75, 0.5, 0.25, 0.0, 0.25, 0.5, 0.75];

fn bedrock_chest_block_actor(state_id: BlockStateId, position: BlockPos) -> Option<NbtCompound> {
    crate::block::entities::chest_like_block_entity::build_chest_actor(position, state_id, None)
}

use rustc_hash::{FxHashMap, FxHashSet};

impl PumpkinError for GetBlockError {
    fn is_kick(&self) -> bool {
        false
    }

    fn severity(&self) -> tracing::Level {
        tracing::Level::WARN
    }

    fn client_kick_reason(&self) -> Option<String> {
        None
    }
}

/// Block entities of one chunk in insertion order.
pub type ChunkBlockEntities =
    indexmap::IndexMap<BlockPos, Arc<dyn BlockEntity>, rustc_hash::FxBuildHasher>;

/// Represents a Minecraft world, containing entities, players, and the underlying level data.
///
/// Each dimension (Overworld, Nether, End) typically has its own `World`.
///
/// **Key Responsibilities:**
///
/// - Manages the `Level` instance for handling chunk-related operations.
/// - Stores and tracks active `Player` entities within the world.
/// - Provides a central hub for interacting with the world's entities and environment.
#[repr(C)]
pub struct World {
    /// Represents the World's Unique Identifier
    pub uuid: Uuid,
    /// The underlying level, responsible for chunk management and terrain generation.
    pub level: Arc<Level>,
    pub level_info: Arc<ArcSwap<LevelData>>,
    /// A map of active players within the world, keyed by their unique UUID.
    pub players: ArcSwap<Vec<Arc<Player>>>,
    /// A map of active entities within the world, keyed by their unique UUID.
    /// This does not include players.
    pub entities: ArcSwap<Vec<Arc<dyn EntityBase>>>,
    pub(crate) entity_index: Arc<EntityIndex>,
    island_schedule: std::sync::Mutex<entity_islands::Schedule>,
    /// The server scoreboard, shared by every world like vanilla's single `ServerScoreboard`.
    pub scoreboard: Arc<std::sync::Mutex<Scoreboard>>,
    /// The world's worldborder, defining the playable area and controlling its expansion or contraction.
    pub worldborder: std::sync::Mutex<Worldborder>,
    /// The world's time, including counting ticks for weather, time cycles, and statistics.
    pub level_time: Arc<std::sync::Mutex<LevelTime>>,
    /// Vanilla `ServerLevel.handlingTick`: set while the level runs its block, fluid and
    /// chunk ticks and block events.
    handling_tick: std::sync::atomic::AtomicBool,
    /// The level key, cached once the world is registered (see [`World::level_key`]).
    level_key: std::sync::OnceLock<&'static str>,
    /// See [`Self::plugin_name`].
    plugin_name: std::sync::OnceLock<String>,
    /// The type of dimension the world is in.
    pub dimension: Dimension,
    pub sea_level: i32,
    pub min_y: i32,
    /// The world's weather, including rain and thunder levels.
    pub weather: std::sync::Mutex<Weather>,
    /// Vanilla `SleepStatus`: active (non-spectator) and sleeping player counts.
    sleep_status: std::sync::Mutex<(usize, usize)>,
    /// Block Behaviour
    pub block_registry: Arc<BlockRegistry>,
    pub server: Weak<Server>,
    synced_block_event_queue: std::sync::Mutex<Vec<BlockEvent>>,
    /// A map of unsent block changes, keyed by block position.
    unsent_block_changes: std::sync::Mutex<HashMap<BlockPos, BlockStateId>>,
    /// Persisted vanilla POI storage for portal and villager lookups.
    pub portal_poi: std::sync::Mutex<portal::PortalPoiStorage>,
    /// Plugin colliders (furniture boxes), see [`collider::Colliders`].
    pub colliders: collider::Colliders,
    /// Vanilla `ServerLevel.waypointManager` (the locator bar).
    pub waypoints: std::sync::Mutex<waypoints::WaypointManager>,
    poi_chunk_receiver: std::sync::Mutex<Receiver<(ChunkPos, Weak<ChunkData>)>>,
    /// Villager job sites and their current owners.
    pub patrol_spawner: village_spawners::PatrolSpawner,
    /// Structures with spawn overrides around spawning chunks.
    pub structure_spawns: structure_spawns::StructureSpawnCache,
    pub wandering_trader_spawner: wandering_trader_spawner::WanderingTraderSpawner,
    pub phantom_spawner: phantom_spawner::PhantomSpawner,
    pub cat_spawner: cat_spawner::CatSpawner,
    pub village_siege: village_siege::VillageSiege,
    /// Active raids in this world.
    pub raids: std::sync::Mutex<raid::Raids>,
    /// Vanilla `StructureStart.references` for exploration maps.
    pub structure_references: std::sync::Mutex<structure_references::StructureReferences>,
    /// Paper `World.setSpawnLimit` per `MobCategory` id; negative uses the category's `max`.
    pub spawn_limits: [std::sync::atomic::AtomicI32; 8],
    /// Paper `World.setTicksPerSpawns` per `MobCategory` id; negative uses vanilla's schedule.
    pub ticks_per_spawn: [std::sync::atomic::AtomicI64; 8],
    /// End Dragon fight manager (only present in `THE_END` dimension).
    pub dragon_fight: Option<std::sync::Mutex<dragon_fight::DragonFight>>,
    /// Crystals destroyed while the fight held its own lock (its explosions), counted by the
    /// fight's next tick.
    pub dragon_fight_pending: std::sync::Mutex<Vec<Uuid>>,
    pub spawn_state: ArcSwap<SpawnState>,
    natural_spawn_chunk_cache: std::sync::Mutex<NaturalSpawnChunkCache>,
    pub active_chunks: RwLock<Arc<FxHashSet<Vector2<i32>>>>,
    pub(crate) navigation_change_sequence: std::sync::atomic::AtomicU64,
    /// Entities spawned by ticking entities, with their sequential order.
    tick_spawns: std::sync::Mutex<Vec<(u64, i32)>>,
    active_chunk_tracker: std::sync::Mutex<ActiveChunkTracker>,
    /// Vanilla `LevelTicks.toRunThisTickSet`: the block ticks due this tick that did not run yet.
    block_ticks_to_run: std::sync::Mutex<FxHashSet<(BlockPos, pumpkin_data::BlockId)>>,
    pub forced_chunks: std::sync::Mutex<FxHashSet<Vector2<i32>>>,
    /// The forced chunks that hold a forced ticket in the chunk loader, synced with
    /// `forced_chunks` by `update_active_chunks`.
    forced_chunk_tickets: std::sync::Mutex<FxHashSet<Vector2<i32>>>,
    /// Paper plugin chunk tickets: chunks a plugin keeps loaded and ticking (holograms, NPCs),
    /// with the plugins holding each. Not saved, and dropped when the plugin unloads.
    pub plugin_chunk_tickets: std::sync::Mutex<FxHashMap<Vector2<i32>, FxHashSet<String>>>,
    /// Vanilla tickets with a timeout (`TicketType.ENDER_PEARL`, `PORTAL`): the ticks left by
    /// chunk and radius. The portal ones are saved.
    timed_chunk_tickets: std::sync::Mutex<FxHashMap<(Vector2<i32>, i8), i32>>,
    /// Block entities indexed by chunk, so ticking only visits the currently
    /// active chunks instead of scanning every loaded block entity each tick.
    /// Per chunk, in the order they were added: vanilla ticks block entities one after
    /// another in `blockEntityTickers` order.
    pub block_entities: DashMap<Vector2<i32>, ChunkBlockEntities>,
    pending_block_entity_migrations: crossbeam::queue::SegQueue<Vector2<i32>>,
    /// Chunk load/unload/save changes seen by `update_active_chunks`, fired as plugin events
    /// from the tick (`fire_chunk_lifecycle_events`).
    pending_chunk_events: crossbeam::queue::SegQueue<pumpkin_world::level::LoadedChunkChange>,
    /// Chunks that started ticking since the last tick; their generation post-processing runs at
    /// the start of the next tick (vanilla `ChunkMap.prepareTickingChunk`).
    pending_post_processing: crossbeam::queue::SegQueue<Vector2<i32>>,

    /// Persistent custom data for the world (matching Bukkit's `PersistentDataHolder`)
    pub custom_data: std::sync::Mutex<NbtCompound>,
    /// Persistent custom data for block entities at specific positions
    pub custom_block_entity_data: DashMap<BlockPos, NbtCompound>,
    /// Vanilla `BlockEntity.components`: item components the block entity has no field for.
    block_entity_components: DashMap<BlockPos, NbtCompound>,
    /// The components of block entities removed this tick, for the drops rolled after it.
    removed_block_entity_components: DashMap<BlockPos, NbtCompound>,
    pub(crate) encoded_chunk_cache: DashMap<Vector2<i32>, crate::net::chunk_sender::EncodedChunk>,
    /// Entity tracker responsible for tracking entity visibility and sending delta/status packets to watchers.
    pub entity_tracker: entity_tracker::EntityTracker,
}

#[derive(Clone, Copy)]
pub(crate) enum BlockBreakingProgress {
    Start { stage: i32, speed: f32 },
    Update { stage: i32, speed: Option<f32> },
    Stop,
}

impl PartialEq for World {
    fn eq(&self, other: &Self) -> bool {
        self.uuid == other.uuid
    }
}

impl Eq for World {}

/// Vanilla `ServerLevel.sendParticles`: the player's block is within 32 blocks of the particles.
fn sees_particles_at(player: &Player, position: Vector3<f64>) -> bool {
    player
        .get_entity()
        .block_pos
        .load()
        .to_centered_f64()
        .squared_distance_to_vec(&position)
        < 32.0 * 32.0
}

impl World {
    const TAB_LIST_ADD_FLAGS: u8 = PlayerInfoFlags::ADD_PLAYER.bits()
        | PlayerInfoFlags::UPDATE_LISTED.bits()
        | PlayerInfoFlags::UPDATE_GAME_MODE.bits()
        | PlayerInfoFlags::UPDATE_LATENCY.bits()
        | PlayerInfoFlags::UPDATE_LIST_PRIORITY.bits()
        | PlayerInfoFlags::UPDATE_HAT.bits();

    #[must_use]
    pub fn is_flat(&self) -> bool {
        // Vanilla ServerLevel.isFlat uses the Overworld generator for every dimension.
        let overworld_id = Dimension::OVERWORLD.minecraft_name;
        if let Some(server) = self.server.upgrade()
            && let Some(overworld) = server
                .worlds
                .load()
                .iter()
                .find(|world| world.dimension.minecraft_name == overworld_id)
        {
            return matches!(
                overworld.level.world_gen().as_ref(),
                WorldGenerator::Flat(_)
            );
        }
        if self.dimension.minecraft_name == overworld_id {
            return matches!(self.level.world_gen().as_ref(), WorldGenerator::Flat(_));
        }
        self.level_info
            .load()
            .world_gen_settings
            .dimensions
            .get(overworld_id)
            .is_some_and(|dimension| dimension.generator.generator_type == "minecraft:flat")
    }

    pub async fn get_block_state_id_async(&self, position: &BlockPos) -> BlockStateId {
        if !self.is_in_build_limit(*position) {
            return Block::AIR.default_state.id;
        }

        let (chunk_coordinate, relative) = position.chunk_and_chunk_relative_position();
        self.level
            .get_or_fetch_chunk(chunk_coordinate, |chunk| {
                chunk
                    .section
                    .get_block_absolute_y(relative.x as usize, relative.y, relative.z as usize)
                    .unwrap_or(Block::AIR.default_state.id)
            })
            .await
    }

    pub async fn get_block_state_async(&self, position: &BlockPos) -> &'static BlockState {
        let id = self.get_block_state_id_async(position).await;
        BlockState::from_id(id)
    }

    pub async fn get_heightmap_height_async(
        &self,
        height_map: ChunkHeightmapType,
        x: i32,
        z: i32,
    ) -> i32 {
        let chunk_pos = Vector2::new(x >> 4, z >> 4);
        self.level
            .get_or_fetch_chunk(chunk_pos, |chunk| {
                chunk
                    .heightmap
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(height_map, x, z, self.min_y)
            })
            .await
    }

    /// Vanilla loads the border from the dimension's `world_border` saved data; an overworld
    /// without one takes the legacy `level.dat` fields (their lerp time is in milliseconds).
    fn load_world_border(
        dim_folder: &std::path::Path,
        dimension: &Dimension,
        info: &LevelData,
    ) -> Worldborder {
        if let Some(data) = pumpkin_world::world_info::data_files::read_world_border(dim_folder) {
            return Worldborder::from_data(&data);
        }
        if dimension.minecraft_name != Dimension::OVERWORLD.minecraft_name {
            return Worldborder::vanilla_default();
        }
        Worldborder::from_data(&pumpkin_world::world_info::data_files::WorldBorderData {
            center_x: info.border_center_x,
            center_z: info.border_center_z,
            damage_per_block: info.border_damage_per_block,
            safe_zone: info.border_safe_zone,
            warning_blocks: info.border_warning_blocks as i32,
            warning_time: info.border_warning_time as i32,
            size: info.border_size,
            lerp_time: info.border_size_lerp_time / 50,
            lerp_target: info.border_size_lerp_target,
            data_version: info.data_version,
        })
    }

    /// Writes the server scoreboard (`data/minecraft/scoreboard.dat` of the world root). Only
    /// the overworld writes it, as the scoreboard is shared by every world.
    pub fn save_scoreboard(&self) {
        if self.dimension.minecraft_name != Dimension::OVERWORLD.minecraft_name {
            return;
        }
        let data = self
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .to_nbt();
        if let Err(e) = pumpkin_world::world_info::data_files::write_saved_data(
            &self.level.level_folder.root_folder,
            "scoreboard",
            data,
            self.level_info.load().data_version,
        ) {
            error!("Failed to save scoreboard.dat: {e}");
        }
    }

    /// Reads the server scoreboard from the world root, empty when there is none.
    #[must_use]
    pub fn read_scoreboard(root_folder: &std::path::Path) -> Scoreboard {
        pumpkin_world::world_info::data_files::read_saved_data(root_folder, "scoreboard")
            .map(|(data, _)| Scoreboard::from_nbt(&data))
            .unwrap_or_default()
    }

    /// Writes the raids' saved data (`data/minecraft/raids.dat`).
    pub fn save_raids(&self) {
        let data = self
            .raids
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .to_nbt();
        if let Err(e) = pumpkin_world::world_info::data_files::write_saved_data(
            &self.level.level_folder.dim_folder,
            "raids",
            data,
            self.level_info.load().data_version,
        ) {
            error!("Failed to save raids.dat: {e}");
        }
    }

    /// Writes the chunk tickets that outlive a restart (`data/minecraft/chunk_tickets.dat`):
    /// `/forceload` and portals.
    pub fn save_chunk_tickets(&self) {
        let forced = self
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let timed = self
            .timed_chunk_tickets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Err(e) = pumpkin_world::world_info::data_files::write_saved_data(
            &self.level.level_folder.dim_folder,
            chunk_tickets::SAVED_DATA,
            chunk_tickets::to_nbt(&forced, &timed),
            self.level_info.load().data_version,
        ) {
            error!("Failed to save chunk_tickets.dat: {e}");
        }
    }

    /// Puts the chunk tickets of the last run back.
    fn load_chunk_tickets(&self) {
        let Some((data, _)) = pumpkin_world::world_info::data_files::read_saved_data(
            &self.level.level_folder.dim_folder,
            chunk_tickets::SAVED_DATA,
        ) else {
            return;
        };
        let (forced, timed) = chunk_tickets::from_nbt(&data);
        // `update_active_chunks` hands the forced ones to the chunk loader.
        *self
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = forced;
        for (pos, ticks) in timed {
            self.add_timed_chunk_ticket(pos, chunk_tickets::PORTAL_RADIUS, ticks);
        }
    }

    /// Writes the End's fight (`data/minecraft/ender_dragon_fight.dat`).
    pub fn save_dragon_fight(&self) {
        let Some(fight) = &self.dragon_fight else {
            return;
        };
        let data = fight
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .to_nbt();
        if let Err(e) = pumpkin_world::world_info::data_files::write_saved_data(
            &self.level.level_folder.dim_folder,
            dragon_fight::SAVED_DATA,
            data,
            self.level_info.load().data_version,
        ) {
            error!("Failed to save ender_dragon_fight.dat: {e}");
        }
    }

    /// Writes the border's saved data (`data/minecraft/world_border.dat`).
    pub fn save_world_border(&self) {
        let mut data = self
            .worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .to_data();
        data.data_version = self.level_info.load().data_version;
        if let Err(e) = pumpkin_world::world_info::data_files::write_world_border(
            &self.level.level_folder.dim_folder,
            &data,
        ) {
            error!("Failed to save world_border.dat: {e}");
        }
    }

    #[must_use]
    pub fn load(
        level: Arc<Level>,
        level_info: Arc<ArcSwap<LevelData>>,
        dimension: Dimension,
        block_registry: Arc<BlockRegistry>,
        server: Weak<Server>,
    ) -> Self {
        Self::load_with_scoreboard(
            level,
            level_info,
            dimension,
            block_registry,
            server,
            Arc::default(),
        )
    }

    /// Loads a world that uses the given server scoreboard.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn load_with_scoreboard(
        level: Arc<Level>,
        level_info: Arc<ArcSwap<LevelData>>,
        dimension: Dimension,
        block_registry: Arc<BlockRegistry>,
        server: Weak<Server>,
        scoreboard: Arc<std::sync::Mutex<Scoreboard>>,
    ) -> Self {
        // Vanilla `ChunkGenerator.getSeaLevel`: a noise generator's settings decide.
        let generation_settings = level.world_gen.load().structure_generator().map_or_else(
            || NoiseSettings::from_dimension(&dimension),
            |generator| generator.settings,
        );
        // Vanilla `Level.getMinY` comes from the dimension type.
        let min_y = i32::from(NoiseSettings::from_dimension(&dimension).shape.min_y);

        // Load portal POI from disk (PoiStorage::new automatically loads from disk if files exist)
        let portal_poi = portal::PortalPoiStorage::new(level.level_folder.poi_folder.clone());
        let poi_chunk_receiver = level.chunk_listener.add_global_chunk_listener();
        let dragon_fight = (dimension.minecraft_name == Dimension::THE_END.minecraft_name)
            .then(|| std::sync::Mutex::new(dragon_fight::DragonFight::load(&level)));

        let custom_data_path = level
            .level_folder
            .root_folder
            .join("pumpkin_custom_data.nbt");
        let custom_data = if custom_data_path.exists()
            && let Ok(bytes) = std::fs::read(&custom_data_path)
            && let Ok(nbt) = pumpkin_nbt::Nbt::read_unnamed(
                &mut pumpkin_nbt::deserializer::NbtReadHelperJava::new(&mut std::io::Cursor::new(
                    bytes,
                )),
            ) {
            nbt.root_tag
        } else {
            NbtCompound::new()
        };

        if let Some(server_arc) = server.upgrade() {
            let _ = level.rt_handle.set(server_arc.runtime.clone());
        }

        let raids = pumpkin_world::world_info::data_files::read_saved_data(
            &level.level_folder.dim_folder,
            "raids",
        )
        .map(|(data, _)| raid::Raids::from_nbt(&data, level_info.load().difficulty))
        .unwrap_or_default();
        let structure_references =
            structure_references::StructureReferences::load(&level.level_folder.dim_folder);
        let worldborder = Self::load_world_border(
            &level.level_folder.dim_folder,
            &dimension,
            &level_info.load(),
        );

        let world = Self {
            uuid: Uuid::new_v4(),
            level,
            level_info,
            players: ArcSwap::new(Arc::new(Vec::new())),
            entities: ArcSwap::new(Arc::new(Vec::new())),
            entity_index: Arc::default(),
            island_schedule: std::sync::Mutex::default(),
            scoreboard,
            worldborder: std::sync::Mutex::new(worldborder),
            level_time: Arc::new(std::sync::Mutex::new(LevelTime::new())),
            handling_tick: std::sync::atomic::AtomicBool::new(false),
            level_key: std::sync::OnceLock::new(),
            plugin_name: std::sync::OnceLock::new(),
            dimension,
            weather: std::sync::Mutex::new(Weather::new()),
            sleep_status: std::sync::Mutex::new((0, 0)),
            block_registry,
            sea_level: generation_settings.sea_level,
            min_y,
            synced_block_event_queue: std::sync::Mutex::new(Vec::new()),
            unsent_block_changes: std::sync::Mutex::new(HashMap::new()),
            portal_poi: std::sync::Mutex::new(portal_poi),
            colliders: collider::Colliders::default(),
            waypoints: std::sync::Mutex::new(waypoints::WaypointManager::default()),
            poi_chunk_receiver: std::sync::Mutex::new(poi_chunk_receiver),
            patrol_spawner: village_spawners::PatrolSpawner::default(),
            structure_spawns: structure_spawns::StructureSpawnCache::default(),
            wandering_trader_spawner: wandering_trader_spawner::WanderingTraderSpawner::default(),
            phantom_spawner: phantom_spawner::PhantomSpawner::default(),
            cat_spawner: cat_spawner::CatSpawner::default(),
            village_siege: village_siege::VillageSiege::default(),
            raids: std::sync::Mutex::new(raids),
            structure_references: std::sync::Mutex::new(structure_references),
            spawn_limits: std::array::from_fn(|_| std::sync::atomic::AtomicI32::new(-1)),
            ticks_per_spawn: std::array::from_fn(|_| std::sync::atomic::AtomicI64::new(-1)),
            dragon_fight,
            dragon_fight_pending: std::sync::Mutex::new(Vec::new()),
            spawn_state: ArcSwap::new(Arc::new(SpawnState::empty())),
            natural_spawn_chunk_cache: std::sync::Mutex::new(NaturalSpawnChunkCache::default()),
            active_chunks: RwLock::new(Arc::default()),
            navigation_change_sequence: std::sync::atomic::AtomicU64::new(0),
            tick_spawns: std::sync::Mutex::new(Vec::new()),
            active_chunk_tracker: std::sync::Mutex::new(ActiveChunkTracker::default()),
            block_ticks_to_run: std::sync::Mutex::new(FxHashSet::default()),
            forced_chunks: std::sync::Mutex::new(FxHashSet::default()),
            forced_chunk_tickets: std::sync::Mutex::new(FxHashSet::default()),
            plugin_chunk_tickets: std::sync::Mutex::new(FxHashMap::default()),
            timed_chunk_tickets: std::sync::Mutex::new(FxHashMap::default()),
            server,
            block_entities: DashMap::new(),
            pending_block_entity_migrations: crossbeam::queue::SegQueue::new(),
            pending_chunk_events: crossbeam::queue::SegQueue::new(),
            pending_post_processing: crossbeam::queue::SegQueue::new(),

            custom_data: std::sync::Mutex::new(custom_data),
            custom_block_entity_data: DashMap::new(),
            block_entity_components: DashMap::new(),
            removed_block_entity_components: DashMap::new(),
            encoded_chunk_cache: DashMap::new(),
            entity_tracker: entity_tracker::EntityTracker::new(),
        };
        world.load_chunk_tickets();
        world
    }

    /// Gives every forced chunk vanilla's forced ticket (`ServerLevel.setChunkForced`), which
    /// loads the two rings around it as well, and takes it from chunks no longer forced.
    fn sync_forced_chunk_tickets(&self) {
        let forced = self
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let mut ticketed = self
            .forced_chunk_tickets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *ticketed == forced {
            return;
        }
        let mut loading = self
            .level
            .chunk_loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for &pos in ticketed.difference(&forced) {
            loading.remove_forced_chunk_ticket(pos);
        }
        for &pos in forced.difference(&ticketed) {
            loading.add_forced_chunk_ticket(pos);
        }
        loading.send_change();
        *ticketed = forced;
    }

    /// Chunks kept active without players: `/forceload` and plugin tickets.
    fn held_chunks(&self) -> FxHashSet<Vector2<i32>> {
        let mut held = self
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        held.extend(
            self.plugin_chunk_tickets
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .keys()
                .copied(),
        );
        // A ticket of radius r puts the chunks within r - 2 at the entity-ticking level.
        for &(pos, radius) in self
            .timed_chunk_tickets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .keys()
        {
            let reach = i32::from(radius) - 2;
            for dx in -reach..=reach {
                for dz in -reach..=reach {
                    held.insert(pos.add_raw(dx, dz));
                }
            }
        }
        held
    }

    /// Vanilla `ServerChunkCache.addTicketWithRadius` for a ticket type that times out; adding it
    /// again starts the time over.
    pub fn add_timed_chunk_ticket(&self, pos: Vector2<i32>, radius: i8, ticks: i32) {
        let is_new = self
            .timed_chunk_tickets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert((pos, radius), ticks)
            .is_none();
        if is_new {
            let mut loading = self
                .level
                .chunk_loading
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            loading.add_ticket(pos, ChunkLoading::FULL_CHUNK_LEVEL - radius);
            loading.send_change();
        }
    }

    /// Vanilla `TicketStorage.purgeStaleTickets`.
    fn purge_stale_chunk_tickets(&self) {
        let mut expired = Vec::new();
        self.timed_chunk_tickets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|key, ticks| {
                *ticks -= 1;
                if *ticks < 0 {
                    expired.push(*key);
                }
                *ticks >= 0
            });
        if expired.is_empty() {
            return;
        }
        let mut loading = self
            .level
            .chunk_loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (pos, radius) in expired {
            loading.remove_ticket(pos, ChunkLoading::FULL_CHUNK_LEVEL - radius);
        }
        loading.send_change();
    }

    /// Paper `Chunk.addPluginChunkTicket`: keeps the chunk loaded (and its entities ticking)
    /// for `plugin` until removed. Returns false when the plugin already held it.
    pub fn add_plugin_chunk_ticket(&self, plugin: &str, pos: Vector2<i32>) -> bool {
        let first = {
            let mut tickets = self
                .plugin_chunk_tickets
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let holders = tickets.entry(pos).or_default();
            if !holders.insert(plugin.to_string()) {
                return false;
            }
            holders.len() == 1
        };
        if first {
            let mut loading = self
                .level
                .chunk_loading
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            loading.add_forced_chunk_ticket(pos);
            loading.send_change();
            drop(loading);
            self.update_active_chunks();
        }
        true
    }

    /// Paper `Chunk.removePluginChunkTicket`. Returns whether the plugin held the chunk.
    pub fn remove_plugin_chunk_ticket(&self, plugin: &str, pos: Vector2<i32>) -> bool {
        let last = {
            let mut tickets = self
                .plugin_chunk_tickets
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(holders) = tickets.get_mut(&pos) else {
                return false;
            };
            if !holders.remove(plugin) {
                return false;
            }
            let last = holders.is_empty();
            if last {
                tickets.remove(&pos);
            }
            last
        };
        if last {
            let mut loading = self
                .level
                .chunk_loading
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            loading.remove_forced_chunk_ticket(pos);
            loading.send_change();
            drop(loading);
            self.update_active_chunks();
        }
        true
    }

    /// The chunks `plugin` holds with tickets.
    pub fn plugin_chunk_tickets_of(&self, plugin: &str) -> Vec<Vector2<i32>> {
        self.plugin_chunk_tickets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter(|(_, holders)| holders.contains(plugin))
            .map(|(pos, _)| *pos)
            .collect()
    }

    /// Drops every ticket `plugin` holds (Paper does this when a plugin disables).
    pub fn remove_all_plugin_chunk_tickets(&self, plugin: &str) {
        for pos in self.plugin_chunk_tickets_of(plugin) {
            self.remove_plugin_chunk_ticket(plugin, pos);
        }
    }

    #[expect(clippy::too_many_lines)]
    pub fn update_active_chunks(&self) {
        let sim_dist = i32::from(
            self.server
                .upgrade()
                .map_or(16, |server| server.simulation_distance()),
        );
        let players = self.players.load();
        self.sync_forced_chunk_tickets();
        let forced_chunks = self.held_chunks();
        let mut tracker = self
            .active_chunk_tracker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut active_chunks = self
            .active_chunks
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut newly_active = Vec::new();
        let mut migrations = Vec::new();
        let mut current_players = FxHashSet::default();

        let spectators_generate_chunks =
            self.level_info.load().game_rules.spectators_generate_chunks;

        for player in players.iter() {
            if player.is_spectator() && !spectators_generate_chunks {
                continue;
            }
            let id = player.gameprofile.id;
            current_players.insert(id);
            tracker.update_player(
                id,
                ActivePlayerArea {
                    center: player.get_entity().chunk_pos.load(),
                    simulation_distance: sim_dist,
                },
                Arc::make_mut(&mut active_chunks),
                &mut newly_active,
            );
        }
        let removed_players: Vec<_> = tracker
            .players
            .keys()
            .filter(|id| !current_players.contains(id))
            .copied()
            .collect();
        for id in removed_players {
            tracker.remove_player(id, Arc::make_mut(&mut active_chunks));
        }
        tracker.sync_forced_chunks(
            &forced_chunks,
            Arc::make_mut(&mut active_chunks),
            &mut newly_active,
        );

        for pos in newly_active {
            if self.level.is_chunk_ready_to_tick(&pos) && tracker.loaded_active_chunks.insert(pos) {
                migrations.push(pos);
            }
        }
        let fire_chunk_events = self.server.upgrade().is_some_and(|server| {
            let plugins = &server.plugin_manager;
            plugins.has_handlers::<ChunkLoad>()
                || plugins.has_handlers::<ChunkPopulateEvent>()
                || plugins.has_handlers::<ChunkUnloadEvent>()
                || plugins.has_handlers::<ChunkSave>()
        });
        for change in self.level.loaded_chunk_changes() {
            if fire_chunk_events {
                self.pending_chunk_events.push(change);
            }
            match change {
                pumpkin_world::level::LoadedChunkChange::Saved(_) => {}
                pumpkin_world::level::LoadedChunkChange::Loaded(pos)
                | pumpkin_world::level::LoadedChunkChange::Generated(pos) => {
                    // Vanilla registers a chunk's saved (or generated) block and fluid ticks
                    // with `LevelTicks` when it loads; without this they waited until some
                    // other tick was scheduled in the same chunk.
                    self.level.resume_scheduled_ticks(pos);
                    self.apply_pending_structure_references(pos);
                    // A chunk starts ticking once it and its eight neighbours are loaded
                    // (vanilla `ChunkMap.prepareTickingChunk`), so a load is a chance for the
                    // chunk and the eight around it.
                    for candidate in Self::chunk_neighbourhood(pos) {
                        if active_chunks.contains(&candidate)
                            && self.level.is_chunk_ready_to_tick(&candidate)
                            && tracker.loaded_active_chunks.insert(candidate)
                        {
                            migrations.push(candidate);
                        }
                    }
                }
                pumpkin_world::level::LoadedChunkChange::Unloaded(pos) => {
                    // An unload stops the chunk and its neighbours; they start again with the
                    // next load around them.
                    if !self.level.is_chunk_loaded(&pos) {
                        for neighbour in Self::chunk_neighbourhood(pos) {
                            tracker.loaded_active_chunks.remove(&neighbour);
                        }
                    }
                }
            }
        }
        let mut pending_migrations = FxHashSet::default();
        while let Some(pos) = self.pending_block_entity_migrations.pop() {
            pending_migrations.insert(pos);
        }
        for pos in pending_migrations {
            if tracker.loaded_active_chunks.contains(&pos) {
                migrations.push(pos);
            }
        }
        drop(active_chunks);
        drop(tracker);
        let spawnable_chunks = self.count_natural_spawn_chunks(
            players
                .iter()
                .filter(|player| spectators_generate_chunks || !player.is_spectator())
                .filter(|player| player.affects_spawning.load(Relaxed))
                // Paper `PlayerNaturallySpawnCreaturesEvent`: a cancelled player's chunks do
                // not count toward natural spawning
                .filter(|player| {
                    !self
                        .plugin_event(|| {
                            crate::plugin::api::events::player::player_naturally_spawn_creatures::PlayerNaturallySpawnCreaturesEvent {
                                player: (*player).clone(),
                                radius: 8,
                                cancelled: false,
                            }
                        })
                        .is_some_and(|event| event.cancelled)
                })
                .map(|player| player.get_entity().chunk_pos.load()),
        );
        for pos in migrations {
            self.pending_post_processing.push(pos);
            self.migrate_pending_block_entities(pos);
        }

        self.spawn_state.store(Arc::new(SpawnState::new(
            spawnable_chunks,
            &self.entities,
            self,
        )));
    }

    /// `pos` and the eight chunks around it.
    fn chunk_neighbourhood(pos: Vector2<i32>) -> impl Iterator<Item = Vector2<i32>> {
        (-1..=1).flat_map(move |dx| (-1..=1).map(move |dz| pos.add_raw(dx, dz)))
    }

    fn process_poi_chunks(&self) {
        let mut chunks = Vec::new();
        if let Ok(receiver) = self.poi_chunk_receiver.try_lock() {
            for _ in 0..poi_scan::MAX_CHUNKS_PER_TICK {
                let Ok((pos, chunk)) = receiver.try_recv() else {
                    break;
                };
                // Vanilla full chunks carry their structure references from generation; start
                // the lookup as soon as the chunk loads so spawning never has to wait for it.
                let _ = self.structure_spawns.structures_at(self, pos.x, pos.y);
                if let Some(chunk) = chunk.upgrade() {
                    chunks.push(chunk);
                }
            }
        }
        if chunks.is_empty() {
            return;
        }
        let mut storage = self
            .portal_poi
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for chunk in chunks {
            poi_scan::scan_chunk(&mut storage, &chunk);
        }
    }

    fn count_natural_spawn_chunks(&self, player_chunks: impl Iterator<Item = Vector2<i32>>) -> i32 {
        self.natural_spawn_chunk_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .count(player_chunks.collect())
    }

    pub fn get_lighting_config(&self) -> LightingEngineConfig {
        self.server
            .upgrade()
            .map(|s| s.advanced_config.world.lighting)
            .unwrap_or_default()
    }

    /// The name plugins know the world by, like Bukkit's: `world`, `world_nether` and
    /// `world_the_end` for the default worlds, which share a folder, and the folder name for
    /// the others.
    pub fn plugin_name(&self) -> &str {
        if let Some(name) = self.plugin_name.get() {
            return name;
        }
        let folder = self.get_world_name();
        let Some(server) = self.server.upgrade() else {
            return folder;
        };
        self.plugin_name.get_or_init(|| {
            let dimension = self.dimension.minecraft_name;
            if server.has_own_folder(self) || dimension == Dimension::OVERWORLD.minecraft_name {
                folder.to_string()
            } else {
                let path = dimension.rsplit(':').next().unwrap_or(dimension);
                format!(
                    "{folder}_{}",
                    path.strip_prefix("the_nether").map_or(path, |_| "nether")
                )
            }
        })
    }

    /// Get the name of the folder the world is saved in, the same for every default world.
    /// Falls back to "world" if the name cannot be determined.
    pub fn get_world_name(&self) -> &str {
        self.level
            .level_folder
            .root_folder
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("world")
    }

    /// The block column at the centre of the world border.
    #[must_use]
    pub fn border_center(&self) -> (i32, i32) {
        let border = self
            .worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            border.center_x.floor() as i32,
            border.center_z.floor() as i32,
        )
    }

    /// Returns the shared world spawn block position and rotation, inside of the world border.
    #[must_use]
    pub fn get_spawn_location(&self) -> (BlockPos, f32, f32) {
        if let Some(server) = self.server.upgrade() {
            let respawn = server.respawn_data();
            return (respawn.position, respawn.yaw, respawn.pitch);
        }
        let level_info = self.level_info.load();
        (
            BlockPos::new(level_info.spawn_x, level_info.spawn_y, level_info.spawn_z),
            level_info.spawn_yaw,
            level_info.spawn_pitch,
        )
    }

    /// Vanilla `ServerLevel.mayInteract`: outside spawn protection and inside the world border.
    #[must_use]
    pub fn may_interact(&self, player: &Player, position: &BlockPos) -> bool {
        !self.is_in_spawn_protection(player, position) && self.is_within_border(position)
    }

    /// Vanilla `WorldBorder.isWithinBounds(BlockPos)`.
    #[must_use]
    pub fn is_within_border(&self, position: &BlockPos) -> bool {
        self.worldborder.lock().is_ok_and(|border| {
            border.is_within_bounds(f64::from(position.0.x), f64::from(position.0.z), 0.0)
        })
    }

    /// Vanilla `DedicatedServer.isUnderSpawnProtection`: only in the spawn's dimension, only
    /// once the server has an operator, and never for one.
    #[must_use]
    pub fn is_in_spawn_protection(&self, player: &Player, position: &BlockPos) -> bool {
        if self.level_info.load().spawn_dimension != self.dimension.minecraft_name {
            return false;
        }

        let Some(server) = self.server.upgrade() else {
            return false;
        };
        {
            let ops = server
                .data
                .operator_config
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if ops.ops.is_empty() || ops.get_entry(&player.gameprofile.id).is_some() {
                return false;
            }
        }

        let radius = server
            .management_hub
            .settings
            .spawn_protection_radius
            .load(Ordering::Relaxed);
        if radius == 0 {
            return false;
        }

        let radius = i32::try_from(radius).unwrap_or(i32::MAX);
        let spawn = self.get_spawn_location().0;
        let dx = (spawn.0.x - position.0.x).abs();
        let dz = (spawn.0.z - position.0.z).abs();

        dx <= radius && dz <= radius
    }

    pub async fn shutdown(&self) {
        let entities = self.entities.load_full();
        self.save_entities_by_chunk(&entities, self.level.live_entity_chunk_positions())
            .await;

        let chunks: Vec<Vector2<i32>> = self
            .block_entities
            .iter()
            .map(|chunk_block_entities| *chunk_block_entities.key())
            .collect();
        for chunk_pos in chunks {
            self.save_block_entities(chunk_pos);
        }

        self.save_world_border();
        self.save_raids();
        self.save_chunk_tickets();
        self.save_dragon_fight();
        self.save_structure_references();
        self.save_scoreboard();

        // Save portal POI to disk
        let save_result = self
            .portal_poi
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .save_all();
        if let Err(e) = save_result {
            error!("Failed to save portal POI: {e}");
        }

        self.level.shutdown().await;
    }

    /// Writes `entities` into the saved data of the chunks they are in. A live chunk is
    /// rebuilt from scratch, so `snapshot_chunks` lists the live chunks that must be rewritten
    /// even when nothing is left in them; a chunk that never went live keeps its records.
    async fn save_entities_by_chunk(
        &self,
        entities: &[Arc<dyn EntityBase>],
        snapshot_chunks: impl IntoIterator<Item = Vector2<i32>>,
    ) {
        let mut groups: FxHashMap<Vector2<i32>, Vec<NbtCompound>> = FxHashMap::default();
        for entity in entities {
            let base_entity = entity.get_entity();
            if base_entity.is_removed()
                || !base_entity.saves_to_disk.load(Relaxed)
                || is_saved_as_passenger(entity.as_ref())
            {
                continue;
            }
            let mut nbt = NbtCompound::new();
            entity.write_nbt(&mut nbt);
            groups
                .entry(base_entity.chunk_pos.load())
                .or_default()
                .push(nbt);
        }
        for pos in snapshot_chunks {
            groups.entry(pos).or_default();
        }

        for (pos, records) in groups {
            let chunk = if records.is_empty() {
                let Some(chunk) = self.level.get_entity_chunk_sync(&pos) else {
                    continue;
                };
                chunk
            } else {
                self.level.get_entity_chunk(pos).await
            };
            let live = chunk.live.load(Relaxed);
            if !live && records.is_empty() {
                continue;
            }
            let mut data = chunk
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            merge_entity_records(&mut data, live, records);
            drop(data);
            chunk.mark_dirty(true);
        }
    }

    /// Serializes the live block entities of a chunk back into that chunk's block
    /// entity data. The live map is the source of truth while a chunk is loaded -
    /// `get_block_entity` takes the saved NBT out of the chunk when it wakes an
    /// entity up - so this has to run before the chunk is dropped, or everything
    /// the entity did since it was loaded is lost.
    fn save_block_entities(&self, chunk_pos: Vector2<i32>) {
        let Some(block_entities) = self
            .block_entities
            .get(&chunk_pos)
            .map(|chunk_block_entities| chunk_block_entities.values().cloned().collect::<Vec<_>>())
        else {
            return;
        };

        for block_entity in block_entities {
            let nbt = self.saved_block_entity_nbt(block_entity.as_ref());
            self.store_block_entity_nbt_if_changed(block_entity.get_position(), &nbt);
        }
    }

    /// The chunk's saved copy of a live block entity: vanilla `saveWithFullMetadata`, so it
    /// keeps what the client never sees (`Items`, `LootTable`, `LootTableSeed`), plus the
    /// plugin data.
    fn saved_block_entity_nbt(&self, block_entity: &dyn BlockEntity) -> NbtCompound {
        let mut nbt = self.full_block_entity_nbt(block_entity);
        if let Some(custom_data) = self
            .custom_block_entity_data
            .get(&block_entity.get_position())
            && !custom_data.is_empty()
        {
            nbt.put_compound("PumpkinCustomData", custom_data.clone());
        }
        nbt
    }

    /// Like [`Self::add_block_entity_nbt`], but leaves the chunk clean when the saved copy is
    /// already the same, so an autosave only rewrites chunks whose block entities changed
    /// (vanilla `BlockEntity.setChanged` marks the chunk unsaved).
    fn store_block_entity_nbt_if_changed(&self, block_pos: BlockPos, nbt: &NbtCompound) {
        // The entity is live already, so no migration is queued.
        self.level
            .read_chunk_sync(&block_pos.chunk_position(), |chunk| {
                let mut pending = chunk
                    .pending_block_entities
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if pending.get(&block_pos) != Some(nbt) {
                    pending.insert(block_pos, nbt.clone());
                    chunk.mark_dirty(true);
                }
            });
    }

    /// Vanilla `MinecraftServer.saveEverything(true, false, false)` from the autosave: writes
    /// the live block entities and entities into their chunks before the chunk system saves
    /// the dirty chunks, so a crash loses at most what happened since the last autosave.
    fn autosave_live_data(self: &Arc<Self>) {
        let chunks: Vec<Vector2<i32>> = self
            .block_entities
            .iter()
            .map(|chunk_block_entities| *chunk_block_entities.key())
            .collect();
        for chunk_pos in chunks {
            self.save_block_entities(chunk_pos);
        }
        let Some(server) = self.server.upgrade() else {
            self.level.should_save.store(true, Relaxed);
            self.level.level_channel.notify();
            return;
        };
        let world = self.clone();
        server.spawn_task(async move {
            let entities = world.entities.load_full();
            world
                .save_entities_by_chunk(&entities, world.level.live_entity_chunk_positions())
                .await;
            world.level.should_save.store(true, Relaxed);
            world.level.level_channel.notify();
        });
    }

    /// Broadcasts an entity status update / event to all players tracking the specified entity,
    /// and to the entity itself if it is a player.
    /// Matching Vanilla's `ServerLevel.broadcastEntityEvent(entity, event)`.
    pub fn broadcast_entity_event(
        &self,
        entity: &Entity,
        java_status: EntityStatus,
        bedrock_status: ActorEventID,
    ) {
        let je_packet = CEntityStatus::new(entity.entity_id, java_status as i8);
        if bedrock_status == ActorEventID::None {
            self.send_to_tracking_players_and_self(entity, &je_packet);
        } else {
            let be_packet = SActorEvent {
                target_runtime_id: VarULong(entity.entity_id as u64),
                event_id: bedrock_status,
                data: VarInt(0),
                fire_at_position: None,
            };
            self.send_to_tracking_players_and_self_editioned(entity, &je_packet, &be_packet);
        }
    }

    /// Broadcasts a damage event to all players tracking the specified entity,
    /// and to the entity itself if it is a player.
    /// Matching Vanilla's `ServerLevel.broadcastDamageEvent(entity, source)`.
    pub fn broadcast_damage_event(
        &self,
        entity: &Entity,
        damage_type_id: i32,
        source_entity_id: Option<i32>,
        cause_entity_id: Option<i32>,
        position: Option<Vector3<f64>>,
    ) {
        let je_packet = CDamageEvent::new(
            entity.entity_id.into(),
            damage_type_id.into(),
            cause_entity_id.map(Into::into),
            source_entity_id.map(Into::into),
            position,
        );
        self.send_to_tracking_players_and_self(entity, &je_packet);
    }

    /// Sends an entity status update to all players tracking the specified entity.
    pub fn send_entity_status(
        &self,
        entity: &Entity,
        java_status: EntityStatus,
        bedrock_status: ActorEventID,
    ) {
        self.broadcast_entity_event(entity, java_status, bedrock_status);
    }

    pub fn send_remove_mob_effect(&self, entity: &Entity, effect_type: &'static StatusEffect) {
        let je_packet =
            CRemoveMobEffect::new(entity.entity_id.into(), VarInt(i32::from(effect_type.id)));

        let be_packet = pumpkin_protocol::bedrock::client::CMobEffect {
            target_runtime_id: VarULong(entity.entity_id as u64),
            event_id: pumpkin_protocol::bedrock::client::CMobEffect::EVENT_REMOVE,
            effect_id: VarInt(effect_type.to_bedrock_id()),
            effect_amplifier: VarInt(0),
            show_particles: false,
            effect_duration_ticks: VarInt(0),
            tick: VarULong(0),
            ambient: false,
        };
        self.send_to_tracking_players_and_self_editioned(entity, &je_packet, &be_packet);
    }

    pub fn send_add_mob_effect(&self, entity: &Entity, effect: &pumpkin_data::potion::Effect) {
        let mut flags: i8 = 0;
        if effect.ambient {
            flags |= 0x01;
        }
        if effect.show_particles {
            flags |= 0x02;
        }
        if effect.show_icon {
            flags |= 0x04;
        }

        let je_packet = CUpdateMobEffect::new(
            VarInt(entity.entity_id),
            VarInt(i32::from(effect.effect_type.id)),
            VarInt(i32::from(effect.amplifier)),
            VarInt(effect.duration),
            flags,
        );

        let be_packet = pumpkin_protocol::bedrock::client::CMobEffect {
            target_runtime_id: VarULong(entity.entity_id as u64),
            event_id: pumpkin_protocol::bedrock::client::CMobEffect::EVENT_ADD,
            effect_id: VarInt(effect.effect_type.to_bedrock_id()),
            effect_amplifier: VarInt(i32::from(effect.amplifier)),
            show_particles: effect.show_particles,
            effect_duration_ticks: VarInt(effect.duration),
            tick: VarULong(0),
            ambient: effect.ambient,
        };

        self.send_to_tracking_players_and_self_editioned(entity, &je_packet, &be_packet);
    }

    pub fn send_to_tracking_players<P: ClientPacket + Sync>(&self, entity: &Entity, packet: &P) {
        if let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) {
            tracked.send_to_tracking_players(packet, self);
        }
    }

    pub fn send_to_tracking_players_bedrock<P: BClientPacket + Sync>(
        &self,
        entity: &Entity,
        packet: &P,
    ) {
        if let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) {
            tracked.send_to_tracking_players_bedrock(packet, self);
        }
    }

    pub fn send_to_tracking_players_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        entity: &Entity,
        je_packet: &J,
        be_packet: &B,
    ) {
        if let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) {
            tracked.send_to_tracking_players_editioned(je_packet, be_packet, self);
        }
    }

    pub fn send_to_tracking_players_and_self<P: ClientPacket + Sync>(
        &self,
        entity: &Entity,
        packet: &P,
    ) {
        if let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) {
            tracked.send_to_tracking_players_and_self(packet, self);
        }
    }

    pub fn send_to_tracking_players_and_self_editioned<
        J: ClientPacket + Sync,
        B: BClientPacket + Sync,
    >(
        &self,
        entity: &Entity,
        je_packet: &J,
        be_packet: &B,
    ) {
        if let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) {
            tracked.send_to_tracking_players_and_self_editioned(je_packet, be_packet, self);
        } else if let Some(player) = self.get_player_by_id(entity.entity_id) {
            player.try_enqueue_packet_editioned(je_packet, be_packet);
        }
    }

    pub fn send_to_tracking_players_filtered<P: ClientPacket + Sync, F: Fn(&Player) -> bool>(
        &self,
        entity: &Entity,
        packet: &P,
        filter: F,
    ) {
        if let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) {
            tracked.send_to_tracking_players_filtered(packet, self, filter);
        }
    }

    pub fn send_to_tracking_players_filtered_editioned<
        J: ClientPacket + Sync,
        B: BClientPacket + Sync,
        F: Fn(&Player) -> bool,
    >(
        &self,
        entity: &Entity,
        je_packet: &J,
        be_packet: &B,
        filter: F,
    ) {
        if let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) {
            tracked.send_to_tracking_players_filtered_editioned(je_packet, be_packet, self, filter);
        }
    }

    #[must_use]
    pub fn is_tracked_by_any_player(&self, entity: &Entity) -> bool {
        self.entity_tracker
            .is_tracked_by_any_player(entity.entity_id)
    }

    pub fn set_difficulty(&self, difficulty: Difficulty) {
        let current_info = self.level_info.load();
        let mut new_info = (**current_info).clone();
        new_info.difficulty = difficulty;
        self.level_info.store(Arc::new(new_info));
    }

    pub fn get_game_rule(&self, rule: &GameRule) -> GameRuleValue<i64, bool> {
        let level_info = self.level_info.load();
        match level_info.game_rules.get(rule) {
            GameRuleValue::Int(v) => GameRuleValue::Int(*v),
            GameRuleValue::Bool(v) => GameRuleValue::Bool(*v),
        }
    }

    /// Vanilla `GameRules.set`. Returns whether `value` was applied.
    pub fn set_game_rule(&self, rule: &GameRule, value: GameRuleValue<i64, bool>) -> bool {
        // Paper `WorldGameRuleChangeEvent`: plugins may cancel or change the value
        let value = if let Some(world) = self.self_arc() {
            let current = match &value {
                GameRuleValue::Int(v) => v.to_string(),
                GameRuleValue::Bool(v) => v.to_string(),
            };
            match self.plugin_event(|| crate::plugin::api::events::world::world_game_rule_change::WorldGameRuleChangeEvent {
                world,
                game_rule: rule.to_string(),
                value: current,
                cancelled: false,
            }) {
                Some(event) if event.cancelled => return false,
                Some(event) => match &value {
                    GameRuleValue::Int(v) => GameRuleValue::Int(event.value.parse().unwrap_or(*v)),
                    GameRuleValue::Bool(v) => {
                        GameRuleValue::Bool(event.value.parse().unwrap_or(*v))
                    }
                },
                None => value,
            }
        } else {
            value
        };
        let bool_value = match &value {
            GameRuleValue::Bool(value) => Some(*value),
            GameRuleValue::Int(_) => None,
        };
        let current_info = self.level_info.load();
        if !current_info.is_game_rule_enabled(rule) {
            warn!("Tried to set invalid game rule '{rule}' to value '{value}'");
            return false;
        }
        let mut new_info = (**current_info).clone();
        match (new_info.game_rules.get_mut(rule), value) {
            (GameRuleValue::Int(target), GameRuleValue::Int(val)) => {
                if rule
                    .int_bounds()
                    .is_some_and(|(min, max)| !(i64::from(min)..=i64::from(max)).contains(&val))
                {
                    warn!("Game rule {rule} value {val} is out of range");
                    return false;
                }
                *target = val;
            }
            (GameRuleValue::Bool(target), GameRuleValue::Bool(val)) => {
                *target = val;
            }
            _ => return false,
        }
        self.level_info.store(Arc::new(new_info));
        self.on_game_rule_changed(rule, bool_value);
        true
    }

    /// Vanilla `MinecraftServer.onGameRuleChanged`: what clients must hear when a rule changes.
    /// `spawn_monsters` needs nothing here (spawning reads the rule live); `locator_bar`
    /// turned on is picked up by the next waypoint pass.
    pub fn on_game_rule_changed(&self, rule: &GameRule, bool_value: Option<bool>) {
        let server = self.server.upgrade();
        match (rule, bool_value) {
            (GameRule::ReducedDebugInfo, Some(value)) => {
                if let Some(server) = &server {
                    let status = if value { 22 } else { 23 };
                    for player in server.get_all_players() {
                        player.try_send_client_packet(&CEntityStatus::new(
                            player.entity_id(),
                            status,
                        ));
                    }
                }
                return;
            }
            (GameRule::LocatorBar, Some(false)) => {
                // Vanilla `onGameRuleChanged`: `breakAllConnections`.
                self.waypoints
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .break_all_connections();
                return;
            }
            (GameRule::LimitedCrafting | GameRule::ImmediateRespawn, Some(value)) => {
                if let Some(server) = &server {
                    let event = if *rule == GameRule::LimitedCrafting {
                        pumpkin_protocol::java::client::play::GameEvent::LimitedCrafting
                    } else {
                        pumpkin_protocol::java::client::play::GameEvent::EnabledRespawnScreen
                    };
                    server.broadcast_packet_all(&CGameEvent::new(
                        event,
                        if value { 1.0 } else { 0.0 },
                    ));
                }
                return;
            }
            _ => {}
        }
        if *rule == GameRule::AdvanceTime {
            // Vanilla sends every clock to every player.
            let worlds = server
                .as_ref()
                .map(|server| server.worlds.load_full())
                .unwrap_or_default();
            for world in worlds.iter() {
                for player in world.players.load().iter() {
                    player.send_time(world);
                }
                // Bedrock clients advance the sky themselves unless `dodaylightcycle` is off.
                if let Some(advance) = bool_value {
                    world.broadcast_bedrock_all(&crate::world::time::daylight_cycle_rule(advance));
                }
            }
        }
    }

    /// Vanilla `Level.blockEvent`: queued in a linked set, so an identical pending event is
    /// not added twice.
    pub fn add_synced_block_event(&self, pos: BlockPos, r#type: u8, data: u8) {
        let block = self.get_block(&pos).id;
        let mut queue = self
            .synced_block_event_queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if queue.iter().any(|event| {
            event.pos == pos && event.block == block && event.r#type == r#type && event.data == data
        }) {
            return;
        }
        queue.push(BlockEvent {
            pos,
            block,
            r#type,
            data,
        });
    }

    /// Vanilla `runBlockEvents`: runs until the queue is empty, so events queued by an event
    /// (a piston moving another) run in the same flush.
    pub fn flush_synced_block_events(self: &Arc<Self>) {
        // Events outside the block-ticking chunks wait for the next tick.
        let mut waiting = Vec::new();
        loop {
            // Taken out of the lock so events can queue more without deadlocking.
            let events = {
                let mut queue = self
                    .synced_block_event_queue
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                std::mem::take(&mut *queue)
            };
            if events.is_empty() {
                break;
            }
            let (ticking, idle): (Vec<_>, Vec<_>) = {
                let active_chunks = self
                    .active_chunks
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                events
                    .into_iter()
                    .partition(|event| active_chunks.contains(&event.pos.chunk_position()))
            };
            waiting.extend(idle);
            self.run_block_events(ticking);
        }
        if !waiting.is_empty() {
            self.synced_block_event_queue
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .extend(waiting);
        }
    }

    fn run_block_events(self: &Arc<Self>, events: Vec<BlockEvent>) {
        for event in events {
            let block = self.get_block(&event.pos);
            // Vanilla `doBlockEvent`: only for the block the event was meant for.
            if block.id != event.block {
                continue;
            }
            if !self.block_registry.on_synced_block_event(
                block,
                self,
                &event.pos,
                event.r#type,
                event.data,
            ) {
                continue;
            }
            let chunk_pos = event.pos.chunk_position();
            self.broadcast_to_chunk_editioned(
                chunk_pos,
                &CBlockEvent::new(
                    event.pos,
                    event.r#type,
                    event.data,
                    VarInt(block.id.as_u16() as i32),
                ),
                &CBedrockBlockEvent {
                    block_position: event.pos,
                    event_type: event.r#type.into(),
                    event_value: event.data.into(),
                },
            );
        }
    }

    pub fn broadcast_java_clients<'a, P: ClientPacket>(
        packet: &P,
        recipients: impl Iterator<Item = &'a JavaClient>,
    ) {
        let mut packet_data = None;
        for recipient in recipients {
            // Items rewritten per viewer: every player gets their own copy.
            if let Some(player) = recipient.player.load_full().as_ref()
                && let Some(server) = player.world().server.upgrade()
                && crate::net::item_view::is_active(&server)
            {
                if let Ok(data) = recipient.serialize_packet(packet) {
                    recipient.try_enqueue_packet(data);
                }
                continue;
            }
            let data = match &packet_data {
                Some(data) => data,
                None => {
                    match JavaClient::serialize_packet_for_version(packet, CURRENT_MC_VERSION) {
                        Ok(data) => packet_data.insert(data),
                        Err(pumpkin_protocol::ser::WritingError::UnsupportedVersion(_)) => return,
                        Err(err) => {
                            error!(
                                "Failed to serialize packet {} for version {:?}: {}",
                                std::any::type_name::<P>(),
                                CURRENT_MC_VERSION,
                                err
                            );
                            return;
                        }
                    }
                }
            };
            recipient.try_enqueue_packet(data.clone());
        }
    }

    pub(crate) fn broadcast_java_players<'a, P: ClientPacket>(
        packet: &P,
        players: impl Iterator<Item = &'a Arc<Player>>,
    ) {
        Self::broadcast_java_clients(
            packet,
            players.filter_map(|player| match player.client.as_ref() {
                ClientPlatform::Java(java_client) => Some(java_client),
                ClientPlatform::Bedrock(_) => None,
            }),
        );
    }

    fn broadcast_bedrock_grouped<'a, P: BClientPacket>(
        packet: &P,
        recipients: impl Iterator<Item = &'a Arc<BedrockClient>>,
    ) {
        for recipient in recipients {
            match recipient.serialize_packet(packet) {
                Ok(packet_data) => recipient.try_enqueue_packet(packet_data),
                Err(err) => {
                    error!(
                        "Failed to serialize bedrock packet {}: {}",
                        std::any::type_name::<P>(),
                        err
                    );
                }
            }
        }
    }

    /// Broadcasts a packet to all connected players within the world.
    /// Please avoid this as we want to replace it with `broadcast_editioned`
    ///
    /// Sends the specified packet to every player currently logged in to the world.
    ///
    /// **Note:** This function acquires a lock on the `current_players` map, ensuring thread safety.
    pub fn broadcast_packet_all<P: ClientPacket>(&self, packet: &P) {
        let players = self.players.load();
        Self::broadcast_java_players(packet, players.iter());
    }

    pub fn broadcast_bedrock_all<P: BClientPacket>(&self, packet: &P) {
        let players = self.players.load();
        Self::broadcast_bedrock_grouped(
            packet,
            players.iter().filter_map(|p| match p.client.as_ref() {
                ClientPlatform::Bedrock(be) => Some(be),
                ClientPlatform::Java(_) => None,
            }),
        );
    }

    /// Runs `f` for every world of the server (this one alone without a server). The tab list
    /// and system messages are server-wide in vanilla (`PlayerList.broadcastAll`).
    fn for_each_server_world(&self, mut f: impl FnMut(&Self)) {
        if let Some(server) = self.server.upgrade() {
            for world in server.worlds.load().iter() {
                f(world);
            }
        } else {
            f(self);
        }
    }

    /// Vanilla `PlayerList.broadcastAll`.
    pub fn broadcast_server_wide<P: ClientPacket>(&self, packet: &P) {
        self.for_each_server_world(|world| world.broadcast_packet_all(packet));
    }

    /// Everyone on the server, whatever their world.
    fn server_players(&self) -> Vec<Arc<Player>> {
        let mut players = Vec::new();
        self.for_each_server_world(|world| players.extend(world.players.load().iter().cloned()));
        players
    }

    pub fn broadcast_system_message(&self, message: &TextComponent, overlay: bool) {
        let je_packet = CSystemChatMessage::new(message, overlay);
        let be_packet = Self::component_to_bedrock_text(message);
        self.broadcast_editioned(&je_packet, &be_packet);
    }

    fn component_to_bedrock_text(message: &TextComponent) -> SText<'static> {
        match &*message.0.content {
            pumpkin_util::text::TextContent::Translate {
                translate,
                bedrock_translate,
                with,
                ..
            } => {
                let key = bedrock_translate.as_deref().unwrap_or(translate.as_ref());
                let parameters = with
                    .iter()
                    .map(pumpkin_util::text::TextComponentBase::to_bedrock_string)
                    .collect();
                SText::translation(message.0.to_bedrock_translation_message(key), parameters)
            }
            _ => SText::system_message(
                message
                    .0
                    .to_bedrock_legacy(pumpkin_util::translation::Locale::EnUs),
            ),
        }
    }

    pub fn broadcast_message(
        &self,
        message: &TextComponent,
        sender_name: &TextComponent,
        chat_type: u8,
        target_name: Option<&TextComponent>,
    ) {
        let be_packet = SText::new(message.clone().get_text(), sender_name.clone().get_text());
        let je_packet =
            CDisguisedChatMessage::new(message, (chat_type + 1).into(), sender_name, target_name);

        self.broadcast_editioned(&je_packet, &be_packet);
    }

    // This should replace broadcast_packet_all at some point
    pub fn broadcast_editioned<J: ClientPacket, B: BClientPacket>(
        &self,
        je_packet: &J,
        be_packet: &B,
    ) {
        let players = self.players.load();
        Self::broadcast_java_players(je_packet, players.iter());
        Self::broadcast_bedrock_grouped(
            be_packet,
            players.iter().filter_map(|p| match p.client.as_ref() {
                ClientPlatform::Bedrock(be) => Some(be),
                ClientPlatform::Java(_) => None,
            }),
        );
    }

    pub fn broadcast_chat_message(
        &self,
        message: &crate::net::chat::PlayerChatMessage,
        is_filtered: impl Fn(&Player) -> bool,
        sender_player: Option<&Arc<Player>>,
        chat_type: VarInt,
        sender_name: &TextComponent,
        target_name: Option<&TextComponent>,
    ) {
        let tracked = crate::net::chat::OutgoingChatMessage::create(message.clone());
        let mut was_fully_filtered = false;

        let players = self.players.load();
        for player in players.iter() {
            let filtered = is_filtered(player);
            tracked.send_to_player(player, filtered, chat_type, sender_name, target_name);
            was_fully_filtered |= filtered && message.is_fully_filtered();
        }

        if was_fully_filtered && let Some(sender) = sender_player {
            let filter_notice =
                TextComponent::translate(pumpkin_data::translation::java::CHAT_FILTERED_FULL, [])
                    .color_named(pumpkin_util::text::color::NamedColor::Red)
                    .italic();
            sender.send_system_message(&filter_notice);
        }
    }

    pub fn broadcast_packet_except_editioned<J: ClientPacket, B: BClientPacket>(
        &self,
        except: &[uuid::Uuid],
        je_packet: &J,
        be_packet: &B,
    ) {
        let players = self.players.load();
        Self::broadcast_java_players(
            je_packet,
            players
                .iter()
                .filter(|p| !except.contains(&p.gameprofile.id)),
        );
        Self::broadcast_bedrock_grouped(
            be_packet,
            players.iter().filter_map(|p| {
                if except.contains(&p.gameprofile.id) {
                    return None;
                }
                match p.client.as_ref() {
                    ClientPlatform::Bedrock(be_client) => Some(be_client),
                    ClientPlatform::Java(_) => None,
                }
            }),
        );
    }

    /// Broadcasts the skin layers of a player, encoding the metadata for each Java client's own
    /// protocol version since the tracked data index differs between versions.
    fn broadcast_skin_parts<B: BClientPacket>(
        &self,
        except: &[uuid::Uuid],
        entity_id: i32,
        skin_parts: u8,
        be_packet: &B,
    ) {
        let players = self.players.load();
        let mut java_recipients = Vec::new();
        let mut bedrock_recipients = Vec::new();

        for p in players.iter() {
            if except.contains(&p.gameprofile.id) {
                continue;
            }
            match p.client.as_ref() {
                ClientPlatform::Java(java_client) => java_recipients.push(java_client),
                ClientPlatform::Bedrock(be_client) => bedrock_recipients.push(be_client),
            }
        }

        if !java_recipients.is_empty() {
            let version = CURRENT_MC_VERSION;
            let mut buf = Vec::new();
            for meta in [
                Metadata::new(
                    pumpkin_data::tracked_data::player::PLAYER_MODE_CUSTOMISATION,
                    skin_parts,
                ),
                Metadata::new(
                    pumpkin_data::tracked_data::player::PLAYER_MODE_CUSTOMIZATION_ID,
                    skin_parts,
                ),
            ] {
                let _ = meta.write(&mut buf, &version);
            }
            buf.put_u8(255);
            let packet = CSetEntityMetadata::new(entity_id.into(), buf.into());
            Self::broadcast_java_clients(&packet, java_recipients.into_iter());
        }

        Self::broadcast_bedrock_grouped(be_packet, bedrock_recipients.into_iter());
    }

    /// Broadcasts a packet to all connected players within the world, excluding the specified players.
    ///
    /// Sends the specified packet to every player currently logged in to the world, excluding the players listed in the `except` parameter.
    ///
    /// **Note:** This function acquires a lock on the `current_players` map, ensuring thread safety.
    pub fn broadcast_packet_except<P: ClientPacket>(&self, except: &[uuid::Uuid], packet: &P) {
        let players = self.players.load();
        Self::broadcast_java_players(
            packet,
            players
                .iter()
                .filter(|candidate| !except.contains(&candidate.gameprofile.id)),
        );
    }

    /// Vanilla `ServerLevel.sendParticles`: to the players whose block is within 32 blocks.
    fn broadcast_particles(&self, position: Vector3<f64>, packet: &CParticle<'_>) {
        let players = self.players.load();
        Self::broadcast_java_players(
            packet,
            players
                .iter()
                .filter(|player| sees_particles_at(player, position)),
        );
    }

    pub fn spawn_particle(
        &self,
        position: Vector3<f64>,
        offset: Vector3<f32>,
        max_speed: f32,
        particle_count: i32,
        particle: Particle,
    ) {
        for player in self.players.load().iter() {
            if !sees_particles_at(player, position) {
                continue;
            }
            player.spawn_particle(position, offset, max_speed, particle_count, particle);
        }
    }

    /// Sends a particle whose type carries options; `data` is the option payload exactly as
    /// vanilla's particle stream codec writes it.
    pub fn spawn_particle_with_data(
        &self,
        particle: Particle,
        position: Vector3<f64>,
        offset: Vector3<f32>,
        max_speed: f32,
        particle_count: i32,
        data: &[u8],
    ) {
        let packet = CParticle::new(
            false,
            false,
            position,
            offset,
            max_speed,
            particle_count,
            (particle.to_id() as i32).into(),
            data,
        );
        self.broadcast_particles(position, &packet);
    }

    /// Spawns `minecraft:block` particles textured like the given block state.
    pub fn spawn_block_particle(
        &self,
        position: Vector3<f64>,
        offset: Vector3<f32>,
        max_speed: f32,
        particle_count: i32,
        state_id: u16,
    ) {
        let mut data = Vec::new();
        if VarInt(i32::from(state_id)).encode(&mut data).is_err() {
            return;
        }
        let packet = CParticle::new(
            false,
            false,
            position,
            offset,
            max_speed,
            particle_count,
            (pumpkin_data::particle::Particle::Block.to_id() as i32).into(),
            &data,
        );
        self.broadcast_particles(position, &packet);
    }

    /// Spawns `minecraft:item` particles textured like `stack`.
    pub fn spawn_item_particle(
        &self,
        position: Vector3<f64>,
        offset: Vector3<f32>,
        max_speed: f32,
        particle_count: i32,
        stack: &ItemStack,
    ) {
        let mut data = Vec::new();
        if ItemStackTemplateSerializer::from(stack.clone())
            .write(&mut data)
            .is_err()
        {
            return;
        }
        let packet = CParticle::new(
            false,
            false,
            position,
            offset,
            max_speed,
            particle_count,
            (pumpkin_data::particle::Particle::Item.to_id() as i32).into(),
            &data,
        );
        self.broadcast_particles(position, &packet);
    }

    /// Vanilla `PlayerList.broadcast` with `SoundEvent.getRange`: players closer than 16 blocks,
    /// or 16 times the volume when that is above 1.
    fn broadcast_sound<P: ClientPacket>(
        &self,
        packet: &P,
        position: &Vector3<f64>,
        volume: f32,
        except: Option<&Player>,
    ) {
        let range = if volume > 1.0 {
            f64::from(16.0 * volume)
        } else {
            16.0
        };
        let players = self.players.load();
        let recipients = players.iter().filter(|player| {
            except.is_none_or(|except| except.gameprofile.id != player.gameprofile.id)
                && player.position().squared_distance_to_vec(position) < range * range
        });
        Self::broadcast_java_players(packet, recipients);
    }

    pub fn play_sound(&self, sound: Sound, category: SoundCategory, position: &Vector3<f64>) {
        self.play_sound_raw(sound as u16, category, position, 1.0, 1.0);
    }

    pub fn play_sound_event(
        &self,
        sound: &pumpkin_data::data_component_impl::IdOr<
            pumpkin_data::data_component_impl::SoundEvent,
        >,
        category: SoundCategory,
        position: &Vector3<f64>,
    ) {
        self.play_sound_event_fine(sound, category, position, 1.0, 1.0);
    }

    pub fn play_sound_event_fine(
        &self,
        sound: &pumpkin_data::data_component_impl::IdOr<
            pumpkin_data::data_component_impl::SoundEvent,
        >,
        category: SoundCategory,
        position: &Vector3<f64>,
        volume: f32,
        pitch: f32,
    ) {
        let seed = rng().random::<i64>();
        let packet = CSoundEffect::new(
            data_to_proto_sound(sound),
            category,
            position,
            volume,
            pitch,
            seed,
        );
        self.broadcast_sound(&packet, position, volume, None);
    }

    pub fn play_sound_event_expect(
        &self,
        player: &Player,
        sound: &pumpkin_data::data_component_impl::IdOr<
            pumpkin_data::data_component_impl::SoundEvent,
        >,
        category: SoundCategory,
        position: &Vector3<f64>,
    ) {
        let seed = rng().random::<i64>();
        let packet = CSoundEffect::new(
            data_to_proto_sound(sound),
            category,
            position,
            1.0,
            1.0,
            seed,
        );
        self.broadcast_sound(&packet, position, 1.0, Some(player));
    }

    pub fn play_sound_fine(
        &self,
        sound: Sound,
        category: SoundCategory,
        position: &Vector3<f64>,
        volume: f32,
        pitch: f32,
    ) {
        self.play_sound_raw(sound as u16, category, position, volume, pitch);
    }

    /// Plays a custom sound event by identifier for all players in range.
    pub fn play_custom_sound(
        &self,
        sound_name: &str,
        category: SoundCategory,
        position: &Vector3<f64>,
        volume: f32,
        pitch: f32,
    ) {
        let seed = rand::random::<i64>();
        let packet = CSoundEffect::new(
            pumpkin_protocol::IdOr::Value(pumpkin_protocol::SoundEvent {
                sound_name: sound_name.into(),
                range: None,
            }),
            category,
            position,
            volume,
            pitch,
            seed,
        );
        self.broadcast_sound(&packet, position, volume, None);
    }

    /// Plays a sound (by its id, vanilla or resource pack) that follows an entity, like vanilla
    /// `ClientboundSoundEntityPacket` (Paper `World#playSound(Entity, String, ..)`).
    pub fn play_custom_sound_from_entity(
        &self,
        sound_name: &str,
        category: SoundCategory,
        entity_id: i32,
        volume: f32,
        pitch: f32,
    ) {
        let packet = pumpkin_protocol::java::client::play::CEntitySoundEffect::new(
            pumpkin_protocol::IdOr::Value(pumpkin_protocol::SoundEvent {
                sound_name: sound_name.into(),
                range: None,
            }),
            category,
            pumpkin_protocol::codec::var_int::VarInt(entity_id),
            volume,
            pitch,
            rand::random::<i64>(),
        );
        self.broadcast_packet_all(&packet);
    }

    /// Vanilla `ServerLevel.sendParticles` with a speed per axis and a 26.3 `RandomizationType`
    /// (0 default, 1 alternative, 2 alternative with speed).
    pub fn spawn_particles_with_speed(
        &self,
        particle: pumpkin_data::particle::Particle,
        pos: Vector3<f64>,
        count: i32,
        offset: Vector3<f32>,
        speed: Vector3<f32>,
        randomization: u8,
    ) {
        let packet = CParticle::new(
            false,
            false,
            pos,
            offset,
            speed.x,
            count,
            (particle.to_id() as i32).into(),
            &[],
        )
        .with_axis_speed(speed, randomization);
        self.broadcast_particles(pos, &packet);
    }

    /// Spawns a cluster of particles in the world for all players in range.
    pub fn spawn_particles(
        &self,
        particle: pumpkin_data::particle::Particle,
        pos: Vector3<f64>,
        count: u32,
        offset: Vector3<f32>,
        max_speed: f32,
    ) {
        let packet = CParticle::new(
            false,
            false,
            pos,
            offset,
            max_speed,
            count as i32,
            (particle.to_id() as i32).into(),
            &[],
        );
        self.broadcast_particles(pos, &packet);
    }

    /// Plays a Bedrock level sound for players close enough to hear it.
    pub fn play_bedrock_level_sound(
        &self,
        sound_id: &str,
        position: &Vector3<f64>,
        extra_data: i32,
    ) {
        let packet = CLevelSoundEvent {
            sound_event: sound_id.to_string(),
            position: Vector3::new(position.x as f32, position.y as f32, position.z as f32),
            data: VarInt(extra_data),
            actor_identifier: String::new(),
            is_baby: false,
            is_global: false,
            actor_unique_id: 0,
            fire_at_position: None,
        };
        let chunk_pos = BlockPos::floored_v(*position).chunk_position();

        for player in self.players.load().iter() {
            if is_within_chebyshev_distance(chunk_pos, player.get_entity().chunk_pos.load(), 1)
                && let ClientPlatform::Bedrock(client) = player.client.as_ref()
                && let Ok(data) = client.serialize_packet(&packet)
            {
                client.try_enqueue_packet(data);
            }
        }
    }

    pub fn play_sound_expect(
        &self,
        player: &Player,
        sound: Sound,
        category: SoundCategory,
        position: &Vector3<f64>,
    ) {
        self.play_sound_raw_expect(player, sound as u16, category, position, 1.0, 1.0);
    }

    pub fn play_sound_raw(
        &self,
        sound_id: u16,
        category: SoundCategory,
        position: &Vector3<f64>,
        volume: f32,
        pitch: f32,
    ) {
        let seed = rand::rng().random::<i64>();
        let packet = CSoundEffect::new(IdOr::Id(sound_id), category, position, volume, pitch, seed);
        self.broadcast_sound(&packet, position, volume, None);
    }

    pub fn play_sound_raw_expect(
        &self,
        player: &Player,
        sound_id: u16,
        category: SoundCategory,
        position: &Vector3<f64>,
        volume: f32,
        pitch: f32,
    ) {
        let seed = rand::rng().random::<i64>();
        let packet = CSoundEffect::new(IdOr::Id(sound_id), category, position, volume, pitch, seed);
        self.broadcast_sound(&packet, position, volume, Some(player));
    }

    pub fn play_block_sound(&self, sound: Sound, category: SoundCategory, position: BlockPos) {
        let new_vec = Vector3::new(
            f64::from(position.0.x) + 0.5,
            f64::from(position.0.y) + 0.5,
            f64::from(position.0.z) + 0.5,
        );
        self.play_sound(sound, category, &new_vec);
    }

    /// `level.playSound(player, pos, sound, BLOCKS, 1.0F, random.nextFloat() * 0.1F + 0.9F)`, as
    /// doors, trapdoors and fence gates play their sounds. `except` is a player whose client
    /// already played it.
    pub fn play_open_close_sound(&self, except: Option<&Player>, sound: Sound, position: BlockPos) {
        let pitch = rng().random::<f32>().mul_add(0.1, 0.9);
        let position = position.to_centered_f64();
        match except {
            Some(player) => self.play_sound_raw_expect(
                player,
                sound as u16,
                SoundCategory::Blocks,
                &position,
                1.0,
                pitch,
            ),
            None => self.play_sound_fine(sound, SoundCategory::Blocks, &position, 1.0, pitch),
        }
    }

    /// A game event at the centre of a block, caused by `source`.
    pub fn emit_block_game_event(
        &self,
        source: Option<&dyn crate::entity::EntityBase>,
        game_event: pumpkin_data::game_event::GameEvent,
        position: &BlockPos,
    ) {
        self.emit_game_event_with_context(
            game_event.name(),
            position.to_centered_f64(),
            &game_event::GameEventContext {
                source_entity: source,
            },
        );
    }

    /// `level.gameEvent(source, open ? BLOCK_OPEN : BLOCK_CLOSE, pos)`.
    pub fn emit_open_close_event(
        &self,
        source: Option<&dyn crate::entity::EntityBase>,
        open: bool,
        position: &BlockPos,
    ) {
        let game_event = if open {
            pumpkin_data::game_event::GameEvent::BlockOpen
        } else {
            pumpkin_data::game_event::GameEvent::BlockClose
        };
        self.emit_game_event_with_context(
            game_event.name(),
            position.to_centered_f64(),
            &game_event::GameEventContext {
                source_entity: source,
            },
        );
    }

    pub fn play_block_sound_expect(
        &self,
        player: &Player,
        sound: Sound,
        category: SoundCategory,
        position: BlockPos,
    ) {
        let new_vec = Vector3::new(
            f64::from(position.0.x) + 0.5,
            f64::from(position.0.y) + 0.5,
            f64::from(position.0.z) + 0.5,
        );
        self.play_sound_expect(player, sound, category, &new_vec);
    }

    /// Vanilla `TickRateManager.isEntityFrozen`: what carries a player keeps ticking in a frozen
    /// game.
    pub fn tick_frozen_vehicles(self: &Arc<Self>, server: &Server) {
        fn carries_player(entity: &Entity) -> bool {
            let passengers = entity
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            passengers.iter().any(|passenger| {
                passenger.get_player().is_some() || carries_player(passenger.get_entity())
            })
        }

        self.update_active_chunks();
        let active_chunks = self
            .active_chunks
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let ticks = |entity: &Entity| {
            let chunk = entity.chunk_pos.load();
            active_chunks.contains(&chunk) && self.level.is_chunk_loaded(&chunk)
        };
        for entity in self.entities.load().iter() {
            let base = entity.get_entity();
            if base.is_removed() || base.has_vehicle() || !carries_player(base) || !ticks(base) {
                continue;
            }
            crate::entity::common_tick(entity.as_ref(), server);
            crate::entity::tick_passengers(entity.as_ref(), &ticks, server);
        }
        for player in self.players.load().iter() {
            player.tick_riding();
        }
        self.entity_tracker.update_all(self);
    }

    #[expect(clippy::too_many_lines)]
    pub fn tick(self: &Arc<Self>, server: &Arc<Server>) {
        let start = std::time::Instant::now();

        self.flush_block_updates();
        // Vanilla runs packets as server tasks between ticks, so all of them are handled
        // before the level tick (and outside `isHandlingTick`): a button pressed now moves a
        // piston in this tick's block events.
        let t_packets = std::time::Instant::now();
        self.players.load().par_iter().for_each(|player| {
            player.process_inbound_packets();
        });
        let packet_elapsed = t_packets.elapsed();
        self.handling_tick.store(true, Ordering::Relaxed);
        self.purge_stale_chunk_tickets();
        self.removed_block_entity_components.clear();
        self.update_active_chunks();
        while let Some(chunk) = self.pending_post_processing.pop() {
            self.post_process_generation(chunk);
        }
        self.fire_chunk_lifecycle_events(server);
        self.colliders.respawn_unloaded(self);
        self.process_poi_chunks();
        self.tick_environment();
        let mut raids = {
            let mut guard = self
                .raids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *guard)
        };
        raids.tick(self);
        {
            let mut guard = self
                .raids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for (id, raid) in guard.raid_map.drain() {
                raids.raid_map.insert(id, raid);
            }
            raids.next_id = raids.next_id.max(guard.next_id);
            *guard = raids;
        };

        let t_chunks = std::time::Instant::now();
        self.tick_chunks();
        // Vanilla `ServerLevel.tick` runs the block events after the block, fluid and chunk
        // ticks, so a piston an observer fires starts moving in the same tick.
        self.flush_synced_block_events();
        let chunk_elapsed = t_chunks.elapsed();
        self.handling_tick.store(false, Ordering::Relaxed);

        let players = self.players.load();
        let player_count = players.len();

        let t_players = std::time::Instant::now();
        players.par_iter().for_each(|player| {
            player.tick(server);
        });
        self.encoded_chunk_cache.clear();
        // Vanilla `ServerPlayer.pushEntities`: one player after another, not while frozen
        if server.tick_rate_manager.runs_normally() {
            for player in players.iter() {
                player.push_entities();
            }
        }
        // One player after another, before entities move, like vanilla `doTick` after the
        // level tick
        for player in players.iter() {
            touch_entities(self, player);
        }
        let player_elapsed = t_players.elapsed();

        let entities_to_tick = self.entities.load();
        let entity_count = entities_to_tick.len();
        let active_chunks = self
            .active_chunks
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let level_for_entities = self.level.clone();

        let t_entities = std::time::Instant::now();
        let tickable: Vec<_> = entities_to_tick
            .par_iter()
            .filter_map(|entity| {
                let entity_chunk = entity.get_entity().chunk_pos.load();
                if !active_chunks.contains(&entity_chunk) {
                    return None;
                }
                if !level_for_entities.is_chunk_loaded(&entity_chunk) {
                    return None;
                }
                Some((entity, entity_chunk))
            })
            .collect();

        // Entities that can affect each other tick in list order; separate islands run in
        // parallel.
        let islands_config = &server.advanced_config.world.entity_islands;
        let plan_islands = !entity_islands::plugins_observe_entity_ticks(server)
            && self
                .island_schedule
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .should_plan(tickable.len());
        let islands = if plan_islands {
            let islands = (|| {
                let reports: Vec<_> = tickable
                    .par_iter()
                    .map(|(entity, _)| {
                        entity_islands::EntityReach::of(entity.as_ref(), islands_config)
                    })
                    .collect();
                let block_write_checks: Vec<_> = reports
                    .iter()
                    .zip(&tickable)
                    .map(|(report, (entity, _))| report.block_write_check(entity.as_ref()))
                    .collect();
                let mut reaches = entity_islands::resolve(reports, islands_config)?;
                entity_islands::prune_block_writes(self, &mut reaches, &block_write_checks)?;
                let nodes: Vec<_> = tickable
                    .iter()
                    .map(|(entity, _)| entity.get_entity().entity_id)
                    .zip(reaches)
                    .collect();
                let ticking: FxHashSet<i32> = nodes.iter().map(|(id, _)| *id).collect();
                let idle_entities: Vec<_> = entities_to_tick
                    .iter()
                    .map(|entity| entity.get_entity())
                    .filter(|entity| !ticking.contains(&entity.entity_id))
                    .map(|entity| (entity.entity_id, entity.bounding_box.load()))
                    .collect();
                // Includes the vehicle, like the pickup area.
                let player_bodies: Vec<_> = players
                    .iter()
                    .map(|player| (player.get_entity().entity_id, pickup_body(player).0))
                    .collect();
                let mut islands =
                    entity_islands::partition(&nodes, &idle_entities, &player_bodies)?;
                // Start the largest islands first.
                islands
                    .islands
                    .sort_by_key(|island| std::cmp::Reverse(island.len()));
                Some(islands)
            })();
            let parallel = self
                .island_schedule
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .record_plan(islands.as_ref().map_or(tickable.len(), |islands| {
                    islands.islands.first().map_or(0, Vec::len)
                }));
            islands.filter(|_| parallel)
        } else {
            None
        };
        let first_order = self.level.reserve_entity_tick_orders(tickable.len());

        let server_ref = server.as_ref();
        let ticks = |entity: &Entity| {
            let chunk = entity.chunk_pos.load();
            active_chunks.contains(&chunk) && level_for_entities.is_chunk_loaded(&chunk)
        };
        let tick_entity = |index: usize| {
            let (entity, _) = &tickable[index];
            let base = entity.get_entity();
            if base.is_removed() {
                return;
            }
            // Riders tick right after their vehicle, with its order.
            order::set_entity_order(Some(first_order + index as u64 * order::ORDERS_PER_ENTITY));
            if let Some(vehicle) = base.get_vehicle() {
                let vehicle_base = vehicle.get_entity();
                if !vehicle_base.is_removed() && vehicle_base.has_passenger(base.entity_id) {
                    // A player that rides nothing ticked in the player phase, so what rides it
                    // takes its own turn.
                    if vehicle.get_player().is_some() && !vehicle_base.has_vehicle() {
                        crate::entity::ride_tick(entity.as_ref(), server_ref);
                        crate::entity::tick_passengers(entity.as_ref(), &ticks, server_ref);
                    }
                    return;
                }
                base.stop_riding();
            }
            crate::entity::common_tick(entity.as_ref(), server_ref);
            crate::entity::tick_passengers(entity.as_ref(), &ticks, server_ref);
        };
        if let Some(islands) = islands {
            islands
                .islands
                .par_iter()
                .with_max_len(1)
                .for_each(|island| {
                    for &index in island {
                        #[cfg(debug_assertions)]
                        entity_islands::enter(&islands, tickable[index].0.get_entity().entity_id);
                        tick_entity(index);
                    }
                    order::set_entity_order(None);
                    #[cfg(debug_assertions)]
                    entity_islands::leave();
                });
        } else {
            for index in 0..tickable.len() {
                tick_entity(index);
            }
            order::set_entity_order(None);
        }
        self.order_tick_spawns();
        let entity_elapsed = t_entities.elapsed();

        // Like vanilla `sendChanges`: before the next tick's packets
        for player in players.iter() {
            player.tick_riding();
            player.send_velocity_changes();
        }
        self.entity_tracker.update_all(self);
        // Vanilla updates waypoint connections from `Entity.setPosRaw`; one pass after the moves.
        self.waypoints
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .tick(self);

        let mut block_entities: Vec<Arc<dyn BlockEntity>> = Vec::new();
        if self.block_entities.len() < active_chunks.len() {
            for chunk_block_entities in &self.block_entities {
                if active_chunks.contains(chunk_block_entities.key()) {
                    block_entities.extend(chunk_block_entities.values().cloned());
                }
            }
        } else {
            for chunk_pos in active_chunks.iter() {
                if let Some(chunk_block_entities) = self.block_entities.get(chunk_pos) {
                    block_entities.extend(chunk_block_entities.values().cloned());
                }
            }
        }
        let block_entity_count = block_entities.len();

        let t_be = std::time::Instant::now();
        // One after another like vanilla `tickBlockEntities`: neighbouring hoppers ticked on
        // different threads raced and could duplicate items.
        for be in &block_entities {
            // Vanilla skips a block entity removed earlier in this tick (`isRemoved`): one
            // that is no longer the block entity at its position must not tick.
            // Only the loaded map: `get_block_entity` would fall back to a chunk read here.
            let pos = be.get_position();
            let still_there = self
                .block_entities
                .get(&pos.chunk_position())
                .and_then(|m| m.get(&pos).cloned())
                .is_some_and(|current| std::ptr::addr_eq(Arc::as_ptr(&current), Arc::as_ptr(be)));
            if !still_there {
                continue;
            }
            be.tick(self);
        }
        // Drained after all ticks, so changes (hopper -> chest) land in the same tick.
        self.flush_comparator_updates(&block_entities);
        let block_entity_elapsed = t_be.elapsed();

        self.level
            .chunk_loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send_change();

        if let Some(ref fight_mutex) = self.dragon_fight {
            dragon_fight::DragonFight::tick(fight_mutex, self);
        }

        let total_elapsed = start.elapsed();
        if total_elapsed.as_millis() > 50 {
            debug!(
                "Slow Tick [{}ms]: Packets: {:?} | Chunks: {:?} | Players({}): {:?} | Entities({}): {:?} | Block Entities({}): {:?}",
                total_elapsed.as_millis(),
                packet_elapsed,
                chunk_elapsed,
                player_count,
                player_elapsed,
                entity_count,
                entity_elapsed,
                block_entity_count,
                block_entity_elapsed,
            );
        }
    }

    fn send_block_updated(
        &self,
        position: &BlockPos,
        old_state: BlockStateId,
        new_state: BlockStateId,
    ) {
        self.register_block_change(*position, new_state);
        // Extracted collision lists are canonical VoxelShape.toAabbs() geometry.
        if old_state.to_state().collision_shapes == new_state.to_state().collision_shapes {
            return;
        }
        let ticking = {
            let active = self
                .active_chunks
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            active.contains(&position.chunk_position())
        };
        if !ticking {
            return;
        }
        let sequence = self
            .navigation_change_sequence
            .fetch_add(1, Ordering::AcqRel)
            + 1;
        let entities = self.entities.load_full();
        for entity in entities.iter() {
            if let Some(mob) = entity.get_mob() {
                mob.get_mob_entity()
                    .on_navigation_block_changed(*position, self.uuid, sequence);
            }
        }
    }

    pub fn register_block_change(&self, position: BlockPos, block_state_id: BlockStateId) {
        self.unsent_block_changes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(position, block_state_id);
    }

    /// Queues block state changes for broadcast to nearby players.
    ///
    /// Call [`flush_block_updates`](Self::flush_block_updates) afterward to send the packets.
    pub fn queue_block_updates(&self, changes: &[(BlockPos, BlockStateId)]) {
        let mut guard = self
            .unsent_block_changes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (pos, state_id) in changes {
            guard.insert(*pos, *state_id);
        }
    }

    #[expect(clippy::too_many_lines)]
    pub fn flush_block_updates(&self) {
        let mut block_state_updates_by_chunk_section: HashMap<
            Vector3<i32>,
            Vec<(BlockPos, BlockStateId)>,
        > = HashMap::new();
        let changes = {
            let mut guard = self
                .unsent_block_changes
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *guard)
        };
        for (position, block_state_id) in changes {
            let chunk_section = chunk_section_from_pos(&position);
            block_state_updates_by_chunk_section
                .entry(chunk_section)
                .or_default()
                .push((position, block_state_id));
        }

        // Sent to the players watching each chunk; Java clients relight changed blocks
        // themselves.
        for (chunk_section, updates) in block_state_updates_by_chunk_section {
            if updates.is_empty() {
                continue;
            }
            let chunk_pos = Vector2::new(chunk_section.x, chunk_section.z);
            if updates.len() == 1 {
                let (block_pos, block_state_id) = updates[0];
                let be_block_id = pumpkin_data::block_remap::bedrock_runtime_id(block_state_id);
                self.broadcast_to_chunk_editioned(
                    chunk_pos,
                    &CBlockUpdate::new(block_pos, i32::from(block_state_id.as_u16()).into()),
                    &pumpkin_protocol::bedrock::client::CUpdateBlock::new(block_pos, be_block_id),
                );
                if let Some(block_entity) = self.get_block_entity(&block_pos)
                    && let Some(nbt) = block_entity.chunk_data_nbt()
                {
                    let bytes = pumpkin_nbt::Nbt::from(nbt).write_unnamed();
                    self.broadcast_to_chunk(
                        chunk_pos,
                        &CBlockEntityData::new(
                            block_pos,
                            VarInt(block_entity.get_id() as i32),
                            bytes.as_ref().into(),
                        ),
                    );
                }
                if let Some(data) = self.bedrock_block_entity_data(block_state_id, block_pos) {
                    self.broadcast_to_chunk_bedrock(
                        chunk_pos,
                        &CBlockActorData::new(block_pos, data),
                    );
                }
            } else {
                let players = self.players.load();
                let mut java_recipients = Vec::new();

                let recipients = players.iter().filter(|p| {
                    p.watched_section
                        .load()
                        .is_within_distance(chunk_pos.x, chunk_pos.y)
                });

                let mut bedrock_packets = Vec::new();
                for (block_pos, block_state_id) in &updates {
                    let be_block_id =
                        pumpkin_data::block_remap::bedrock_runtime_id(*block_state_id);
                    let update_packet = pumpkin_protocol::bedrock::client::CUpdateBlock::new(
                        *block_pos,
                        be_block_id,
                    );
                    let actor_packet = self
                        .bedrock_block_entity_data(*block_state_id, *block_pos)
                        .map(|data| CBlockActorData::new(*block_pos, data));
                    bedrock_packets.push((update_packet, actor_packet));
                }

                let mut bedrock_recipients = Vec::new();
                for p in recipients {
                    match p.client.as_ref() {
                        ClientPlatform::Java(java_client) => java_recipients.push(java_client),
                        ClientPlatform::Bedrock(be_client) => {
                            bedrock_recipients.push(be_client);
                        }
                    }
                }

                for be_client in bedrock_recipients {
                    for (update_packet, actor_packet) in &bedrock_packets {
                        if let Ok(data) = be_client.serialize_packet(update_packet) {
                            be_client.try_enqueue_packet(data);
                        }
                        if let Some(actor_packet) = actor_packet
                            && let Ok(data) = be_client.serialize_packet(actor_packet)
                        {
                            be_client.try_enqueue_packet(data);
                        }
                    }
                }

                Self::broadcast_java_clients(
                    &CMultiBlockUpdate::new(&updates),
                    java_recipients.into_iter(),
                );

                for (block_pos, _) in &updates {
                    if let Some(block_entity) = self.get_block_entity(block_pos)
                        && let Some(nbt) = block_entity.chunk_data_nbt()
                    {
                        let bytes = pumpkin_nbt::Nbt::from(nbt).write_unnamed();
                        self.broadcast_to_chunk(
                            chunk_pos,
                            &CBlockEntityData::new(
                                *block_pos,
                                VarInt(block_entity.get_id() as i32),
                                bytes.as_ref().into(),
                            ),
                        );
                    }
                }
            }

            let mut bedrock_water_packets = Vec::new();
            for (block_pos, block_state_id) in &updates {
                let water_state = bedrock_water_state(*block_state_id);
                let packet = pumpkin_protocol::bedrock::client::CUpdateBlock::with_layer(
                    *block_pos,
                    BlockState::to_be_network_id(water_state),
                    1,
                );
                bedrock_water_packets.push(packet);
            }

            if !bedrock_water_packets.is_empty() {
                let players = self.players.load();
                let recipients = players.iter().filter(|player| {
                    player
                        .watched_section
                        .load()
                        .is_within_distance(chunk_pos.x, chunk_pos.y)
                });
                for player in recipients {
                    if let ClientPlatform::Bedrock(client) = player.client.as_ref() {
                        for packet in &bedrock_water_packets {
                            if let Ok(data) = client.serialize_packet(packet) {
                                client.try_enqueue_packet(data);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn tick_environment(self: &Arc<Self>) {
        let time_of_day = {
            // `Server::tick_clocks` moved it on for this tick already.
            let level_time = self
                .level_time
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();

            // Auto-save logic
            if level_time.world_age % 100 == 0 {
                let cleaned_chunks = self.level.clean_memory();
                if !cleaned_chunks.is_empty() {
                    // Before `should_unload`: the chunk system drops a chunk that is not dirty
                    // without saving it.
                    for chunk_pos in &cleaned_chunks {
                        self.save_block_entities(*chunk_pos);
                    }
                    let world_clone = self.clone();
                    if let Some(server) = self.server.upgrade() {
                        server.spawn_task(async move {
                            world_clone.remove_entities_in_chunks(&cleaned_chunks).await;
                            world_clone.level.clean_entity_chunks(&cleaned_chunks);
                        });
                    }
                }
                self.level.should_unload.store(true, Relaxed);
                // If autosave is configured and this tick will trigger an autosave, don't double notify
                if self.level.autosave_ticks == 0 {
                    self.level.level_channel.notify();
                } else {
                    let autosave = self.level.autosave_ticks as i64;
                    if autosave == 0 || level_time.world_age % autosave != 0 {
                        self.level.level_channel.notify();
                    }
                }
            }
            if self.level.autosave_ticks > 0 && self.level.save_enabled.load(Relaxed) {
                let autosave = self.level.autosave_ticks as i64;
                if autosave > 0 && level_time.world_age % autosave == 0 {
                    self.autosave_live_data();
                }
            }
            level_time.time_of_day
        };

        // Vanilla: `resetWeatherCycle` after sleeping needs `advance_weather` and `isRaining`.
        let should_reset_weather = {
            let mut weather = self
                .weather
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Vanilla `ServerLevel.tick`: the border moves right before the weather cycle.
            self.worldborder
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .tick();
            weather.tick_weather(self);
            self.level_info.load().game_rules.advance_weather
                && self.can_have_weather()
                && weather.is_raining_level()
        };

        // Vanilla: no night check, so sleeping through a daytime thunderstorm also works
        if self.should_skip_night() {
            let advance_time = self.level_info.load().game_rules.advance_time;
            let level_time = {
                let mut guard = self
                    .level_time
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if advance_time && !self.dimension.has_fixed_time {
                    let time = time_of_day + 24000;
                    guard.set_time(time - time % 24000);
                }
                guard.clone()
            };
            level_time.send_time(self);

            // Vanilla `ServerLevel.wakeUpAllPlayers`: only the sleeping ones.
            for player in self.players.load().iter() {
                if player.is_sleeping() {
                    player.wake_up();
                }
            }

            if should_reset_weather {
                let mut weather = self
                    .weather
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                weather.reset_weather_cycle();
            }
        }
    }

    #[expect(clippy::too_many_lines)]
    pub fn tick_chunks(self: &Arc<Self>) {
        const BATCH_SIZE: usize = 32;
        let random_tick_speed = self.level_info.load().game_rules.random_tick_speed;

        // The block-ticking chunks: the active ones whose eight neighbours are loaded too, like
        // vanilla's `ServerChunkCache.isPositionTicking`.
        let active_chunks = self
            .active_chunk_tracker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .loaded_active_chunks
            .clone();
        let tick_data = self.level.get_tick_data(&active_chunks, random_tick_speed);

        // 1. Block ticks, then 2. fluid ticks, one at a time in (priority, sub-tick order) like
        // vanilla `LevelTicks.tick`. Running them in parallel made the order of same-tick
        // redstone updates (observers, repeaters, pistons) differ from run to run.
        self.block_ticks_to_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(
                tick_data
                    .block_ticks
                    .iter()
                    .map(|tick| (tick.position, tick.value.id)),
            );
        for scheduled_tick in &tick_data.block_ticks {
            let pos = scheduled_tick.position;
            self.block_ticks_to_run
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&(pos, scheduled_tick.value.id));
            let block = self.get_block(&pos);
            // Vanilla `tickBlock`: a tick only runs for the block it was scheduled for.
            if block.id != scheduled_tick.value.id
                || crate::block::frozen_states::is_frozen_at(self, &pos)
            {
                continue;
            }
            if let Some(pumpkin_block) = self.block_registry.get_pumpkin_block(block.id) {
                pumpkin_block.on_scheduled_tick(OnScheduledTickArgs {
                    world: self,
                    block,
                    position: &pos,
                });
            }
        }
        for scheduled_tick in &tick_data.fluid_ticks {
            let pos = scheduled_tick.position;
            let fluid = self.get_fluid(&pos);
            // Vanilla `tickFluid`: only for the fluid it was scheduled for. Pumpkin may store the
            // still and flowing forms of one fluid differently, so compare the fluid type.
            if !fluid.matches_type(scheduled_tick.value) {
                continue;
            }
            if let Some(pumpkin_fluid) = self.block_registry.get_pumpkin_fluid(fluid.id) {
                pumpkin_fluid.on_scheduled_tick(self, fluid, &pos);
            }
        }

        // Spawn list (sequential setup)
        let spawn_state = self.spawn_state.load();
        let (spawn_mobs, spawn_monsters, peaceful) = {
            let lock = self.level_info.load();
            (
                lock.game_rules.spawn_mobs,
                lock.game_rules.spawn_monsters,
                lock.difficulty == Difficulty::Peaceful,
            )
        };
        let spawn_enemies = !peaceful && spawn_monsters && spawn_mobs;
        let spawn_list = spawn_list_for_tick(self, &spawn_state, spawn_mobs, spawn_enemies);

        // Vanilla `tickSpawningChunks`: the chunks with a spawning player within 128 blocks,
        // shuffled, count inhabited time, roll for lightning and spawn mobs.
        let mut spawning_chunks = Vec::new();
        for pos in &active_chunks {
            if self.any_player_close_enough_for_spawning(*pos)
                && let Some(chunk) = self.level.read_chunk_sync(pos, std::clone::Clone::clone)
            {
                spawning_chunks.push((*pos, chunk));
            }
        }
        spawning_chunks.shuffle(&mut rng());
        for (pos, chunk) in spawning_chunks {
            chunk.inhabited_time.fetch_add(1, Relaxed);
            if self.is_raining() && self.is_thundering() && rng().random_range(0..100_000) == 0 {
                self.tick_thunder(pos);
            }
            self.tick_spawning_chunk(pos, &chunk, &spawn_list, &spawn_state);
        }

        // Vanilla `tickChunk` for the block-ticking chunks: ice, snow and cauldron
        // precipitation, then random ticks.
        for &chunk_pos in &active_chunks {
            self.tick_chunk_precipitation(chunk_pos, random_tick_speed);
        }

        // Random ticks, in parallel batches.
        let world = self.clone();
        tick_data
            .random_ticks
            .par_chunks(BATCH_SIZE)
            .for_each(|batch| {
                let world = world.clone();
                for scheduled_tick in batch {
                    let pos = scheduled_tick.position;
                    let (block, fluid) =
                        match (scheduled_tick.tick_block, scheduled_tick.tick_fluid) {
                            (true, true) => {
                                let (b, f) = world.get_block_and_fluid(&pos);
                                (Some(b), Some(f))
                            }
                            (true, false) => (Some(world.get_block(&pos)), None),
                            (false, true) => (None, Some(world.get_fluid(&pos))),
                            (false, false) => (None, None),
                        };

                    if let Some(block) = block
                        && !crate::block::frozen_states::is_frozen_at(&world, &pos)
                        && let Some(pumpkin_block) =
                            world.block_registry.get_pumpkin_block(block.id)
                    {
                        pumpkin_block.random_tick(RandomTickArgs {
                            world: &world,
                            block,
                            position: &pos,
                        });
                    }

                    if let Some(fluid) = fluid
                        && let Some(pumpkin_fluid) =
                            world.block_registry.get_pumpkin_fluid(fluid.id)
                    {
                        pumpkin_fluid.random_tick(fluid, &world, &pos);
                    }
                }
            });

        // Vanilla `tickCustomSpawners`, only while mobs spawn: the overworld's custom
        // spawners in `MinecraftServer.createLevels` order.
        if spawn_mobs && self.dimension == Dimension::OVERWORLD {
            self.phantom_spawner.tick(self, spawn_enemies);
            self.patrol_spawner.tick(self, spawn_enemies);
            self.cat_spawner.tick(self);
            self.village_siege.tick(self, spawn_enemies);
            self.wandering_trader_spawner.tick(self);
        }
    }

    /// Vanilla `ChunkMap.anyPlayerCloseEnoughForSpawning`: a non-spectator player that affects
    /// spawning within 128 blocks (horizontally) of the chunk's centre.
    #[must_use]
    pub fn any_player_close_enough_for_spawning(&self, chunk_pos: Vector2<i32>) -> bool {
        let cx = f64::from((chunk_pos.x << 4) + 8);
        let cz = f64::from((chunk_pos.y << 4) + 8);
        self.players.load().iter().any(|player| {
            if player.is_spectator() || !player.affects_spawning.load(Relaxed) {
                return false;
            }
            let pos = player.position();
            let (dx, dz) = (cx - pos.x, cz - pos.z);
            dx * dx + dz * dz < 16384.0
        })
    }

    pub fn contains_any_liquid(&self, bounding_box: BoundingBox) -> bool {
        let min_x = bounding_box.min.x.floor() as i32;
        let max_x = bounding_box.max.x.ceil() as i32;
        let min_y = bounding_box.min.y.floor() as i32;
        let max_y = bounding_box.max.y.ceil() as i32;
        let min_z = bounding_box.min.z.floor() as i32;
        let max_z = bounding_box.max.z.ceil() as i32;

        for x in min_x..max_x {
            for y in min_y..max_y {
                for z in min_z..max_z {
                    let pos = BlockPos::new(x, y, z);
                    if self.get_fluid_and_fluid_state(&pos).0.id != Fluid::EMPTY.id {
                        return true;
                    }
                }
            }
        }

        false
    }

    // FlowingFluid.getFlow()
    pub fn get_fluid_velocity(
        &self,
        pos0: BlockPos,
        fluid0: &Fluid,
        state0: &FluidState,
    ) -> Vector3<f64> {
        let mut velo = Vector3::default();

        for dir in BlockDirection::horizontal() {
            let offset = dir.to_offset();
            let pos = pos0.offset(offset);

            let (neighbor_fluid, neighbor_state) = self.get_fluid_and_fluid_state(&pos);

            if neighbor_fluid.matches_type(fluid0) {
                let mut neighbor_height = neighbor_state.height;
                let mut amplitude = 0.0;

                if neighbor_height == 0.0 {
                    let state_id = self.get_block_state_id(&pos);
                    let block_id = state_id.to_block_id();
                    let block_state = state_id.to_state();

                    let blocks_movement = blocks_movement(block_state, block_id);

                    if !blocks_movement {
                        let down_pos = pos.down();
                        let (down_fluid, down_state) = self.get_fluid_and_fluid_state(&down_pos);

                        if down_fluid.matches_type(fluid0) {
                            neighbor_height = down_state.height;
                            if neighbor_height > 0.0 {
                                amplitude = f64::from(state0.height)
                                    - (f64::from(neighbor_height) - 0.888_888_9);
                            }
                        }
                    }
                } else if neighbor_height > 0.0 {
                    amplitude = f64::from(state0.height) - f64::from(neighbor_height);
                }

                if amplitude != 0.0 {
                    velo.x += f64::from(offset.x) * amplitude;
                    velo.z += f64::from(offset.z) * amplitude;
                }
            }
        }

        if state0.falling {
            for dir in BlockDirection::horizontal() {
                let pos = pos0.offset(dir.to_offset());

                if self.is_solid_face(fluid0.id, pos, dir.to_block_direction())
                    || self.is_solid_face(fluid0.id, pos.up(), dir.to_block_direction())
                {
                    if velo.length_squared() != 0.0 {
                        velo = velo.normalize();
                    }

                    velo.y -= 6.0;
                    break;
                }
            }
        }

        if velo.length_squared() == 0.0 {
            velo
        } else {
            velo.normalize()
        }
    }

    // FlowingFluid.isSolidFace()
    fn is_solid_face(&self, fluid0_id: u16, pos: BlockPos, direction: BlockDirection) -> bool {
        let id = self.get_block_state_id(&pos);

        let fluid = Fluid::from_state_id(id).unwrap_or(&Fluid::EMPTY);

        if Fluid::same_fluid_type(fluid.id, fluid0_id) {
            return false;
        }

        if direction == BlockDirection::Up {
            return true;
        }

        let block = Block::from_state_id(id);

        // Doesn't count blue ice or packed ice

        if block == &Block::ICE || block == &Block::FROSTED_ICE {
            return false;
        }

        self.is_face_sturdy(&pos, direction)
    }

    pub fn check_outline<F>(
        bounding_box: &BoundingBox,
        pos: BlockPos,
        state: &BlockState,
        use_outline_shape: bool,
        mut using_outline_shape: F,
    ) -> bool
    where
        F: FnMut(&BoundingBox),
    {
        if state.outline_shapes.is_empty() {
            // Apparently we need this for air and moving pistons

            return true;
        }

        let mut inside = false;
        'shapes: for shape in state.get_block_outline_shapes_at(&pos) {
            let outline_shape = shape.at_pos(pos);

            if outline_shape.intersects(bounding_box) {
                inside = true;

                if !use_outline_shape {
                    break 'shapes;
                }

                using_outline_shape(&outline_shape);
            }
        }

        inside
    }

    /// Vanilla `BlockState.isSuffocating`: a shulker box only does while it is closed.
    #[must_use]
    pub fn is_suffocating(&self, pos: &BlockPos, state: &BlockState) -> bool {
        state.is_suffocating()
            && (!state
                .id
                .to_block()
                .has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES)
                || self.get_block_entity(pos).is_none_or(|entity| {
                    entity
                        .as_any()
                        .downcast_ref::<crate::block::entities::shulker_box::ShulkerBoxBlockEntity>(
                        )
                        .is_none_or(
                            crate::block::entities::shulker_box::ShulkerBoxBlockEntity::is_closed,
                        )
                }))
    }

    // For adjusting movement
    pub fn get_block_collisions(
        &self,
        bounding_box: BoundingBox,
        entity: &dyn EntityBase,
    ) -> (Vec<BoundingBox>, Vec<(usize, BlockPos)>) {
        self.block_collisions(bounding_box, Some(entity))
    }

    /// Vanilla `BlockCollisions`, for an entity or (`CollisionContext.empty()`) for none.
    fn block_collisions(
        &self,
        bounding_box: BoundingBox,
        entity: Option<&dyn EntityBase>,
    ) -> (Vec<BoundingBox>, Vec<(usize, BlockPos)>) {
        let mut collisions = Vec::new();

        let mut positions = Vec::new();

        let min = BlockPos::floored_v(bounding_box.min.add_raw(0.0, -0.50001, 0.0));
        let max = bounding_box.max_block_pos();
        let pos_iter = BlockPos::iterate(min, max);
        let ignored = entity.map(EntityBase::ignored_block_collisions);

        for pos in pos_iter {
            let state = self.get_block_state(&pos);

            if state.is_air()
                || ignored
                    .as_ref()
                    .is_some_and(|ignored| ignored.contains(&Some(pos)))
            {
                continue;
            }

            let block = Block::from_state_id(state.id);
            let mut collided = false;

            if block == &Block::LAVA {
                // Vanilla `LiquidBlock.getCollisionShape`: a still lava surface is a half slab
                // for entities that can stand on it, as long as they are above it already.
                if state.id == Block::LAVA.default_state.id
                    && entity.is_some_and(|entity| {
                        entity
                            .get_mob()
                            .is_some_and(crate::entity::mob::Mob::can_stand_on_lava)
                            && entity.get_entity().pos.load().y > f64::from(pos.0.y) + 0.5 - 1.0E-5
                    })
                    && !self
                        .get_fluid(&pos.up())
                        .has_tag(&tag::Fluid::MINECRAFT_LAVA)
                {
                    let shape =
                        BoundingBox::new(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 0.5, 1.0))
                            .at_pos(pos);
                    if shape.intersects(&bounding_box) {
                        collided = true;
                        collisions.push(shape);
                    }
                }
            } else if block.has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES)
                && let Some(shape) = self.shulker_box_shape(&pos)
            {
                // Vanilla `ShulkerBoxBlock.getShape`: the lid rises when it opens
                if shape.intersects(&bounding_box) {
                    collided = true;
                    collisions.push(shape);
                }
            } else if block == &Block::MOVING_PISTON {
                // Vanilla `MovingPistonBlock.getCollisionShape`: the moving block where it is now
                if let Some(block_entity) = self.get_block_entity(&pos)
                    && let Some(piston) = block_entity
                        .as_any()
                        .downcast_ref::<crate::block::entities::piston::PistonBlockEntity>(
                    )
                {
                    for shape in piston.collision_shapes() {
                        if shape.intersects(&bounding_box) {
                            collided = true;
                            collisions.push(shape);
                        }
                    }
                }
            } else if block == &Block::POWDER_SNOW {
                if let Some(shape) = entity.and_then(|entity| {
                    crate::block::blocks::powder_snow::collision_shape_for_entity(entity, &pos)
                }) {
                    let shape = shape.at_pos(pos);
                    if shape.intersects(&bounding_box) {
                        collided = true;
                        collisions.push(shape);
                    }
                }
            } else {
                for shape in state.get_block_collision_shapes_at(&pos) {
                    let shape = shape.at_pos(pos);
                    if shape.intersects(&bounding_box) {
                        collided = true;
                        collisions.push(shape);
                    }
                }
            }

            if collided {
                positions.push((collisions.len(), pos));
            }
        }

        self.collisions_around(min, max, &bounding_box, &mut collisions, &mut positions);
        // Plugin colliders (furniture) block like a block without a position.
        self.colliders.boxes_in(&bounding_box, &mut collisions);

        (collisions, positions)
    }

    /// The part of vanilla `BlockCollisions` one block past the box `min..=max`.
    fn collisions_around(
        &self,
        min: BlockPos,
        max: BlockPos,
        bounding_box: &BoundingBox,
        collisions: &mut Vec<BoundingBox>,
        positions: &mut Vec<(usize, BlockPos)>,
    ) {
        // Vanilla `BlockCollisions` also looks one block past the box: on a face only blocks
        // with a large shape (an open shulker box, a moving piston), on an edge only moving
        // pistons, never at a corner.
        let outer_min = BlockPos::new(min.0.x - 1, min.0.y - 1, min.0.z - 1);
        let outer_max = BlockPos::new(max.0.x + 1, max.0.y + 1, max.0.z + 1);
        for pos in BlockPos::iterate(outer_min, outer_max) {
            let outside = usize::from(!(min.0.x..=max.0.x).contains(&pos.0.x))
                + usize::from(!(min.0.y..=max.0.y).contains(&pos.0.y))
                + usize::from(!(min.0.z..=max.0.z).contains(&pos.0.z));
            if outside == 0 || outside == 3 {
                continue;
            }
            let block = self.get_block(&pos);
            let shapes = if block == &Block::MOVING_PISTON {
                let Some(block_entity) = self.get_block_entity(&pos) else {
                    continue;
                };
                let Some(piston) = block_entity
                    .as_any()
                    .downcast_ref::<crate::block::entities::piston::PistonBlockEntity>(
                ) else {
                    continue;
                };
                piston.collision_shapes()
            } else if outside == 1 && block.has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES) {
                let Some(shape) = self.shulker_box_shape(&pos) else {
                    continue;
                };
                vec![shape]
            } else {
                continue;
            };
            let mut collided = false;
            for shape in shapes {
                if shape.intersects(bounding_box) {
                    collided = true;
                    collisions.push(shape);
                }
            }
            if collided {
                positions.push((collisions.len(), pos));
            }
        }
    }

    /// An open shulker box's shape in world coordinates (`ShulkerBoxBlock.getShape`).
    fn shulker_box_shape(&self, pos: &BlockPos) -> Option<BoundingBox> {
        use pumpkin_data::FacingExt;
        let block_entity = self.get_block_entity(pos)?;
        let shulker = block_entity
            .as_any()
            .downcast_ref::<crate::block::entities::shulker_box::ShulkerBoxBlockEntity>(
        )?;
        let state = self.get_block_state(pos);
        let facing = pumpkin_data::block_properties::EndRodLikeProperties::from_state_id(state.id)
            .facing
            .to_block_direction();
        Some(shulker.bounding_box(facing).at_pos(*pos))
    }

    /// Vanilla `findFreePosition`: the point in `allowed_centers` closest to `preferred_center`
    /// where a box of `size` touches no block inside the world border.
    pub fn find_free_position(
        &self,
        source: &dyn EntityBase,
        allowed_centers: &BoundingBox,
        preferred_center: Vector3<f64>,
        size: Vector3<f64>,
    ) -> Option<Vector3<f64>> {
        let (collisions, _) =
            self.get_block_collisions(allowed_centers.expand(size.x, size.y, size.z), source);
        let mut free_spots = vec![*allowed_centers];
        {
            let border = self
                .worldborder
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for shape in collisions {
                if !border.contains(shape.min.x, shape.min.z)
                    || !border.contains(shape.max.x - 1.0E-5, shape.max.z - 1.0E-5)
                {
                    continue;
                }
                let blocked = shape.expand(size.x / 2.0, size.y / 2.0, size.z / 2.0);
                free_spots = free_spots
                    .iter()
                    .flat_map(|spot| spot.subtract(&blocked))
                    .collect();
            }
        }
        free_spots
            .iter()
            .map(|spot| spot.closest_point_to(preferred_center))
            .min_by(|a, b| {
                (*a - preferred_center)
                    .length_squared()
                    .total_cmp(&(*b - preferred_center).length_squared())
            })
    }

    /// Vanilla `noBlockCollision(null, box)`: no block (or plugin collider) is in the way.
    pub fn is_space_empty(&self, bounding_box: BoundingBox) -> bool {
        self.block_collisions(bounding_box, None).0.is_empty()
    }

    /// Vanilla `UnobstructedPredicate`: no building-blocking entity inside the block at `pos`.
    pub fn is_block_space_unobstructed(&self, pos: &BlockPos) -> bool {
        let bounds = BoundingBox::from_block(pos);
        let blocks = |other: &Entity| !other.is_removed() && other.blocks_building;
        !self
            .get_entities_at_box(&bounds)
            .iter()
            .any(|other| blocks(other.get_entity()))
            && !self
                .get_players_at_box(&bounds)
                .iter()
                .any(|player| blocks(player.get_entity()))
    }

    /// No other entity that blocks building overlaps `entity`, ignoring its own vehicle group.
    pub fn is_unobstructed(&self, entity: &Entity) -> bool {
        let bounds = entity.bounding_box.load();
        let root_vehicle = entity.root_vehicle_id();
        let unobstructed = |other: &dyn EntityBase| {
            let other = other.get_entity();
            !other.is_alive() || !other.blocks_building || other.root_vehicle_id() == root_vehicle
        };
        self.get_entities_at_box(&bounds)
            .iter()
            .all(|other| unobstructed(other.as_ref()))
            && self
                .get_players_at_box(&bounds)
                .iter()
                .all(|player| player.is_spectator() || unobstructed(player.as_ref()))
    }

    /// A living, non-spectator player is within `range` of `pos`; a negative range matches any.
    pub fn has_nearby_alive_player(&self, pos: Vector3<f64>, range: f64) -> bool {
        self.players.load().iter().any(|player| {
            !player.is_spectator()
                && player.get_entity().is_alive()
                && (range < 0.0
                    || player.get_entity().pos.load().squared_distance_to_vec(&pos) < range * range)
        })
    }

    pub fn no_collision(&self, source: &dyn EntityBase, bounding_box: BoundingBox) -> bool {
        self.get_block_collisions(bounding_box, source).0.is_empty()
            && self.no_entity_collision(source, bounding_box)
            && self.no_border_collision(source, bounding_box)
    }

    /// Whether a block, an entity or the world border is in the way at `x`, `z`, for no entity
    /// in particular.
    pub fn no_collision_at(&self, x: f64, z: f64, bounding_box: BoundingBox) -> bool {
        self.is_space_empty(bounding_box)
            && self.no_entity_collision_from(None, bounding_box)
            && self.no_border_collision_at(x, z, bounding_box)
    }

    pub fn no_entity_collision(&self, source: &dyn EntityBase, bounding_box: BoundingBox) -> bool {
        self.no_entity_collision_from(Some(source), bounding_box)
    }

    fn no_entity_collision_from(
        &self,
        source: Option<&dyn EntityBase>,
        bounding_box: BoundingBox,
    ) -> bool {
        let average_size = ((bounding_box.max.x - bounding_box.min.x)
            + (bounding_box.max.y - bounding_box.min.y)
            + (bounding_box.max.z - bounding_box.min.z))
            / 3.0;
        if average_size < 1.0E-7 {
            return true;
        }

        let area = bounding_box.expand_all(1.0E-7);
        !self.get_all_at_box(&area).iter().any(|entity| {
            let other = entity.get_entity();
            !entity.is_spectator()
                && (entity.can_be_collided_with(source)
                    || source.is_some_and(EntityBase::collides_with_pushables)
                        && entity.is_pushable())
                && !source
                    .is_some_and(|source| source.get_entity().is_passenger_of_same_vehicle(other))
        })
    }

    pub fn no_border_collision(&self, source: &dyn EntityBase, bounding_box: BoundingBox) -> bool {
        let pos = source.get_entity().pos.load();
        self.no_border_collision_at(pos.x, pos.z, bounding_box)
    }

    pub(crate) fn no_border_collision_at(&self, x: f64, z: f64, bounding_box: BoundingBox) -> bool {
        let border = self
            .worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        !border.is_inside_close_to_border(x, z, &bounding_box)
            || border.collision_shape_contains(&bounding_box)
    }

    /// Vanilla's `BlockView.getDismountHeight()`.
    /// Returns the Y surface height for dismounting at the given block position,
    /// or `f64::NEG_INFINITY` if no valid surface exists.
    pub fn get_dismount_height(&self, pos: &BlockPos) -> f64 {
        let state = self.get_block_state(pos);
        let max_y = state
            .get_block_collision_shapes_at(pos)
            .map(|s| s.max.y)
            .fold(f64::NEG_INFINITY, f64::max);
        if max_y != f64::NEG_INFINITY {
            return max_y;
        }
        // No collision at pos — check block below
        let below = BlockPos(Vector3::new(pos.0.x, pos.0.y - 1, pos.0.z));
        let below_state = self.get_block_state(&below);
        let below_max_y = below_state
            .get_block_collision_shapes_at(&below)
            .map(|s| s.max.y)
            .fold(f64::NEG_INFINITY, f64::max);
        if below_max_y >= 1.0 {
            below_max_y - 1.0
        } else {
            f64::NEG_INFINITY
        }
    }

    pub fn tick_spawning_chunk(
        self: &Arc<Self>,
        chunk_pos: Vector2<i32>,
        chunk: &Arc<ChunkData>,
        spawn_list: &Vec<&'static MobCategory>,
        spawn_state: &Arc<SpawnState>,
    ) {
        if spawn_list.is_empty() {
            return;
        }
        // Vanilla `canSpawnEntitiesInChunk`: the caller only passes active (entity-ticking)
        // chunks; the whole chunk must lie inside the border.
        let (min, max) = (chunk_pos * 16, chunk_pos * 16 + Vector2::new(15, 15));
        let in_border = self.worldborder.lock().is_ok_and(|border| {
            border.is_within_bounds(f64::from(min.x), f64::from(min.y), 0.0)
                && border.is_within_bounds(f64::from(max.x), f64::from(max.y), 0.0)
        });
        if !in_border {
            return;
        }
        spawn_for_chunk(
            self,
            chunk_pos,
            chunk,
            spawn_state,
            spawn_list,
            self.is_thundering(),
        );
    }

    fn tick_chunk_precipitation(self: &Arc<Self>, chunk_pos: Vector2<i32>, random_tick_speed: i64) {
        if !self.level.is_chunk_loaded(&chunk_pos) {
            return;
        }
        let mut rand_gen = rng();
        let samples = random_tick_speed.max(0);
        let min_x = chunk_pos.x << 4;
        let min_z = chunk_pos.y << 4;
        for _ in 0..samples {
            if rand_gen.random_range(0..48) == 0 {
                let rand_val = rand_gen.random::<i32>() >> 2;
                let random_pos =
                    BlockPos::new(min_x + (rand_val & 15), 0, min_z + ((rand_val >> 8) & 15));
                self.tick_precipitation(random_pos);
            }
        }
    }

    pub fn tick_precipitation(self: &Arc<Self>, pos: BlockPos) {
        let top_pos = BlockPos::new(
            pos.0.x,
            self.get_heightmap_height(MotionBlocking, pos.0.x, pos.0.z) + 1,
            pos.0.z,
        );
        let below_pos = top_pos.down();
        let biome = self.get_biome(&top_pos);

        if self.should_freeze_at(biome, &below_pos) {
            let allow = self.server.upgrade().is_none_or(|server| {
                let mut event = crate::plugin::api::events::block::block_form::BlockFormEvent::new(
                    below_pos,
                    &Block::ICE,
                );
                server.plugin_manager.fire_blocking(&server, &mut event);
                !event.cancelled
            });
            if allow {
                self.set_block_state(
                    &below_pos,
                    Block::ICE.default_state.id,
                    BlockFlags::NOTIFY_ALL,
                );
            }
        }

        if !self.is_raining() {
            return;
        }

        let max_snow_height = self
            .level_info
            .load()
            .game_rules
            .max_snow_accumulation_height;
        if max_snow_height > 0 && self.should_snow_at(biome, &top_pos) {
            let (top_block, top_state_id) = self.get_block_and_state_id(&top_pos);
            // Collision heights of the layers before and after (`SnowLayerBlock`: 2 pixels a
            // layer, the first one without collision), for `Block.pushEntitiesUp`.
            let mut grown_from = None;
            let next_snow_state = if top_block == &Block::SNOW {
                let mut props =
                    pumpkin_data::block_properties::SnowLikeProperties::from_state_id(top_state_id);
                let cap = max_snow_height.min(8) as u8;
                (props.layers < cap).then(|| {
                    grown_from = Some(props.layers);
                    props.layers += 1;
                    props.to_state_id(&Block::SNOW)
                })
            } else {
                Some(Block::SNOW.default_state.id)
            };
            if let Some(new_state_id) = next_snow_state {
                let allow = self.server.upgrade().is_none_or(|server| {
                    let mut event =
                        crate::plugin::api::events::block::block_form::BlockFormEvent::new(
                            top_pos,
                            &Block::SNOW,
                        );
                    server.plugin_manager.fire_blocking(&server, &mut event);
                    !event.cancelled
                });
                if allow {
                    if let Some(layers) = grown_from {
                        crate::block::blocks::farmland::push_entities_up_slice(
                            self,
                            &top_pos,
                            f64::from(layers - 1) * 2.0 / 16.0,
                            f64::from(layers) * 2.0 / 16.0,
                        );
                    }
                    self.set_block_state(&top_pos, new_state_id, BlockFlags::NOTIFY_ALL);
                }
            }
        }

        // Vanilla `getPrecipitationAt(belowPos)` of the biome at the top position.
        if biome.weather.has_precipitation() {
            let is_rain = biome.weather.warm_enough_to_rain(
                below_pos.0.x,
                below_pos.0.y,
                below_pos.0.z,
                self.sea_level,
            );
            let (below_block, below_state_id) = self.get_block_and_state_id(&below_pos);
            if matches!(
                below_block.id,
                pumpkin_data::BlockId::CAULDRON
                    | pumpkin_data::BlockId::WATER_CAULDRON
                    | pumpkin_data::BlockId::POWDER_SNOW_CAULDRON
            ) {
                crate::block::blocks::cauldron::CauldronBlock::handle_precipitation(
                    self,
                    &below_pos,
                    below_block.id,
                    below_state_id,
                    is_rain,
                );
            }
        }
    }

    fn should_freeze_at(&self, biome: &pumpkin_data::biome::Biome, pos: &BlockPos) -> bool {
        if biome
            .weather
            .warm_enough_to_rain(pos.0.x, pos.0.y, pos.0.z, self.sea_level)
        {
            return false;
        }
        let max_y = self.dimension.min_y + self.dimension.height;
        if pos.0.y < self.dimension.min_y || pos.0.y >= max_y {
            return false;
        }
        if self.get_block_light_level(pos).unwrap_or(0) >= 10 {
            return false;
        }
        if self.get_block_state_id(pos) != Block::WATER.default_state.id {
            return false;
        }
        let is_water = |neighbor: BlockPos| {
            !self.level.is_chunk_loaded(&neighbor.chunk_position())
                || pumpkin_data::tag::Taggable::has_tag(
                    self.get_fluid(&neighbor),
                    &pumpkin_data::tag::Fluid::MINECRAFT_WATER,
                )
        };
        !(is_water(pos.west())
            && is_water(pos.east())
            && is_water(pos.north())
            && is_water(pos.south()))
    }

    fn should_snow_at(&self, biome: &pumpkin_data::biome::Biome, pos: &BlockPos) -> bool {
        if !biome.weather.has_precipitation()
            || biome
                .weather
                .warm_enough_to_rain(pos.0.x, pos.0.y, pos.0.z, self.sea_level)
        {
            return false;
        }
        let max_y = self.dimension.min_y + self.dimension.height;
        if pos.0.y < self.dimension.min_y || pos.0.y >= max_y {
            return false;
        }
        if self.get_block_light_level(pos).unwrap_or(0) >= 10 {
            return false;
        }
        let (block, state) = self.get_block_and_state(pos);
        (state.is_air() || block == &Block::SNOW)
            && crate::block::blocks::snow::can_place_at(self, pos)
    }

    fn tick_thunder(self: &Arc<Self>, chunk_pos: Vector2<i32>) {
        let rand_value = rng().random::<i32>() >> 2;
        let random_pos = BlockPos(Vector3::new(
            (chunk_pos.x << 4) + (rand_value & 15),
            (rand_value >> 16) & 15,
            (chunk_pos.y << 4) + ((rand_value >> 8) & 15),
        ));
        let pos = self.find_lightning_target_around(random_pos);
        if !self.is_raining_at(&pos) {
            return;
        }
        let difficulty = crate::entity::mob::equipment::RegionalDifficulty::at(self, pos.to_f64());
        let is_trap = self.level_info.load().game_rules.spawn_mobs
            && rng().random::<f64>() < f64::from(difficulty.effective_difficulty) * 0.01
            && !pumpkin_data::tag::Taggable::has_tag(
                self.get_block(&pos.down()),
                &pumpkin_data::tag::Block::MINECRAFT_LIGHTNING_RODS,
            );
        if is_trap {
            let horse = crate::entity::r#type::from_type(
                &EntityType::SKELETON_HORSE,
                Vector3::new(f64::from(pos.0.x), f64::from(pos.0.y), f64::from(pos.0.z)),
                self,
                uuid::Uuid::new_v4(),
            );
            if let Some(skeleton_horse) =
                horse
                    .cast_any()
                    .downcast_ref::<crate::entity::passive::skeleton_horse::SkeletonHorseEntity>()
            {
                skeleton_horse.set_trap(true);
                crate::entity::ageable::AgeableMob::set_age(skeleton_horse, 0);
            }
            self.spawn_entity(horse);
        }
        let bolt = crate::entity::r#type::from_type(
            &EntityType::LIGHTNING_BOLT,
            pos.to_f64().add_raw(0.5, 0.0, 0.5),
            self,
            uuid::Uuid::new_v4(),
        );
        if let Some(lightning) = bolt
            .cast_any()
            .downcast_ref::<crate::entity::lightning::LightningBoltEntity>()
        {
            lightning.set_visual_only(is_trap);
        }
        self.spawn_entity(bolt);
    }

    fn find_lightning_target_around(&self, pos: BlockPos) -> BlockPos {
        let mut center = BlockPos(Vector3::new(
            pos.0.x,
            self.get_heightmap_height(MotionBlocking, pos.0.x, pos.0.z) + 1,
            pos.0.z,
        ));
        if let Some(rod) = self.find_lightning_rod(center) {
            return rod;
        }
        let max_y = self.dimension.min_y + self.dimension.height - 1;
        let search = BoundingBox::new(
            Vector3::new(
                f64::from(center.0.x),
                f64::from(center.0.y),
                f64::from(center.0.z),
            ),
            Vector3::new(
                f64::from(center.0.x + 1),
                f64::from(max_y + 2),
                f64::from(center.0.z + 1),
            ),
        )
        .expand(3.0, 3.0, 3.0);
        let mut targets: Vec<BlockPos> = self
            .get_entities_at_box(&search)
            .iter()
            .filter_map(|entity| entity.get_living_entity().map(|_| entity.get_entity()))
            .chain(
                self.get_players_at_box(&search)
                    .iter()
                    .map(|player| &player.living_entity.entity),
            )
            .filter(|entity| entity.is_alive() && self.can_see_sky(&entity.block_pos.load()))
            .map(|entity| entity.block_pos.load())
            .collect();
        if !targets.is_empty() {
            return targets.swap_remove(rng().random_range(0..targets.len()));
        }
        if center.0.y == self.dimension.min_y - 1 {
            center = center.up_height(2);
        }
        center
    }

    pub fn sections_to_village(&self, section: SectionPos) -> i32 {
        self.portal_poi
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .sections_to_village(section)
    }

    pub fn is_close_to_village(&self, pos: &BlockPos, section_distance: i32) -> bool {
        section_distance <= PoiStorage::MAX_VILLAGE_DISTANCE
            && self.sections_to_village(SectionPos::of(pos)) <= section_distance
    }

    pub fn is_village(&self, pos: &BlockPos) -> bool {
        self.is_close_to_village(pos, 1)
    }

    fn find_lightning_rod(&self, center: BlockPos) -> Option<BlockPos> {
        let (rod, _) = self
            .portal_poi
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .find_closest_where(center, LIGHTNING_ROD_SEARCH_RADIUS, |poi_type, rod_pos| {
                PoiType::from_name(poi_type) == Some(PoiType::LightningRod)
                    && rod_pos.squared_distance(&center)
                        <= LIGHTNING_ROD_SEARCH_RADIUS * LIGHTNING_ROD_SEARCH_RADIUS
                    && rod_pos.0.y
                        == self.get_heightmap_height(WorldSurface, rod_pos.0.x, rod_pos.0.z)
            })?;
        Some(rod.up())
    }

    /// Vanilla `ServerLevel.isHandlingTick`.
    #[must_use]
    pub fn is_handling_tick(&self) -> bool {
        self.handling_tick.load(Ordering::Relaxed)
    }

    pub fn get_world_age(&self) -> i64 {
        self.level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .world_age
    }

    /// Vanilla `MinecraftServer.forceGameTimeSynchronization`.
    ///
    /// Broadcasts current overworld `getGameTime()` with an empty clock map.
    /// Must run before [`crate::world::time::LevelTime::tick`]: the client
    /// already advanced to this number in `ClientLevel.tickTime()`. Sending the
    /// post-increment value, or a clock snapshot, makes `getGameTime()` hold
    /// for two client ticks, so `Entity.limitPistonMovement` does not reset
    /// `pistonDeltas` and clips the second honey/piston step at ±0.51.
    pub fn force_game_time_synchronization(&self, server: &Server) {
        let level_time = self
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        level_time.send_game_time_sync(server);
    }

    pub fn get_time_of_day(&self) -> i64 {
        self.level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .time_of_day
    }

    pub fn set_time_of_day(&self, time: i64) {
        let level_time = {
            let mut guard = self
                .level_time
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.set_time(time);
            guard.clone()
        };
        level_time.send_time(self);
    }

    /// Vanilla `Level.canHaveWeather`.
    #[must_use]
    pub fn can_have_weather(&self) -> bool {
        self.dimension.has_skylight
            && !self.dimension.has_ceiling
            && self.dimension != Dimension::THE_END
    }

    /// Vanilla `Level.isRaining`: the rain level, which ramps up and down over 100 ticks.
    pub fn is_raining(&self) -> bool {
        self.can_have_weather()
            && self
                .weather
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_raining_level()
    }

    pub fn is_raining_at(&self, pos: &BlockPos) -> bool {
        if !self.is_raining() {
            return false;
        }
        if self.get_heightmap_height(MotionBlocking, pos.0.x, pos.0.z) + 1 > pos.0.y {
            return false;
        }
        self.can_see_sky(pos)
            && self
                .get_biome(pos)
                .weather
                .is_rain_at(pos.0.x, pos.0.y, pos.0.z, self.sea_level)
    }

    /// Vanilla `Level.precipitationAt(pos) != NONE`: rain or snow falls on `pos` right now.
    #[must_use]
    pub fn has_precipitation_at(&self, pos: &BlockPos) -> bool {
        self.is_raining()
            && self.get_heightmap_height(MotionBlocking, pos.0.x, pos.0.z) < pos.0.y
            && self.can_see_sky(pos)
            && self.get_biome(pos).weather.has_precipitation()
    }

    pub fn set_raining(&self, raining: bool) {
        if let Some(server) = self.server.upgrade() {
            let world_arc = server.get_world_from_dimension(&self.dimension);
            let mut event =
                crate::plugin::api::events::world::weather_change::WeatherChangeEvent::new(
                    world_arc, raining,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }
        let mut weather = self
            .weather
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if weather.raining != raining {
            let thunder = weather.thundering;
            weather.set_weather_parameters(0, 0, raining, thunder);
        }
    }

    pub fn is_thundering(&self) -> bool {
        self.weather
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_thundering_level()
            && self.can_have_weather()
    }

    /// Thunder only counts while it rains, in a dimension that has weather.
    pub fn is_thunderstorm(&self) -> bool {
        self.is_raining() && self.is_thundering()
    }

    pub fn set_thundering(&self, thundering: bool) {
        if let Some(server) = self.server.upgrade() {
            let world_arc = server.get_world_from_dimension(&self.dimension);
            let mut event =
                crate::plugin::api::events::world::weather_change::ThunderChangeEvent::new(
                    world_arc, thundering,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }
        let mut weather = self
            .weather
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if weather.thundering != thundering {
            let raining = weather.raining;
            weather.set_weather_parameters(0, 0, raining, thundering);
        }
    }

    /// Gets the y position of the first non air block from the top down
    pub fn get_top_block(&self, position: Vector2<i32>) -> i32 {
        let chunk_pos = Vector2::new(position.x >> 4, position.y >> 4);
        let relative_x = (position.x & 15) as usize;
        let relative_z = (position.y & 15) as usize;

        self.level
            .read_chunk_sync(&chunk_pos, |chunk| {
                let height = chunk
                    .heightmap
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(
                        ChunkHeightmapType::WorldSurface,
                        position.x,
                        position.y,
                        self.dimension.min_y,
                    );

                if height >= self.dimension.min_y {
                    return height;
                }

                for y in (self.dimension.min_y..self.dimension.min_y + self.dimension.height).rev()
                {
                    if let Some(block_id) = chunk
                        .section
                        .get_block_absolute_y(relative_x, y, relative_z)
                        && !is_air(block_id)
                    {
                        return y;
                    }
                }
                self.dimension.min_y
            })
            .unwrap_or(self.dimension.min_y)
    }

    pub fn get_heightmap_height(&self, height_map: ChunkHeightmapType, x: i32, z: i32) -> i32 {
        let chunk_pos = Vector2::new(x >> 4, z >> 4);
        self.level
            .read_chunk_sync(&chunk_pos, |chunk| {
                chunk
                    .heightmap
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(height_map, x, z, self.min_y)
            })
            .unwrap_or(self.min_y)
    }

    #[allow(clippy::too_many_lines)]
    pub async fn spawn_bedrock_player(
        &self,
        base_config: &BasicConfiguration,
        player: Arc<Player>,
        server: &Arc<Server>,
    ) {
        static CREATIVE_CONTENT: std::sync::OnceLock<(
            Vec<CreativeGroupInfoPayload>,
            Vec<CreativeItemEntryPayload>,
        )> = std::sync::OnceLock::new();

        let level_info = server.level_info.load();
        let (rain_level, lightning_level) = {
            let weather = self
                .weather
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (weather.rain_level, weather.thunder_level)
        };
        let runtime_id = player.entity_id() as u64;
        let (position, yaw, pitch) = if player.has_played_before.load(Ordering::Relaxed) {
            let position = player.position();
            let yaw = player.get_entity().yaw.load(); //info.spawn_angle;
            let pitch = player.get_entity().pitch.load();

            (position, yaw, pitch)
        } else {
            let respawn = server.loaded_respawn_data().await;
            let position = spawn_finder::find_player_spawn(self, respawn.position).await;
            (position, respawn.yaw, respawn.pitch)
        };

        // Keep the server-side transform aligned with the StartGame position. In
        // particular, this ensures an early disconnect persists the real spawn.
        player.living_entity.entity.set_pos(position);
        player.living_entity.entity.set_rotation(yaw, pitch);
        player.living_entity.entity.last_pos.store(position);

        // Todo make the data less spread
        let level_settings = LevelSettings {
            seed: self.level.seed.0,
            spawn_biome_type: 0,
            custom_biome_name: String::new(),
            dimension: VarInt(0),
            generator_type: VarInt(1),
            world_gamemode: server
                .defaultgamemode
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .gamemode
                .into(),
            hardcore: base_config.hardcore,
            difficulty: VarInt(level_info.difficulty as i32),
            spawn_position: BlockPos::new(
                level_info.spawn_x,
                level_info.spawn_y,
                level_info.spawn_z,
            ),
            has_achievements_disabled: false,
            editor_world_type: VarInt(0),
            is_created_in_editor: false,
            is_exported_from_editor: false,
            editor_level_migration_version: 0,
            day_cycle_stop_time: VarInt(-1),
            education_edition_offer: VarUInt(0),
            has_education_features_enabled: false,
            education_product_id: String::new(),
            rain_level,
            lightning_level,
            has_confirmed_platform_locked_content: false,
            was_multiplayer_intended: true,
            was_lan_broadcasting_intended: true,
            xbox_live_broadcast_setting: GamePublishSetting::Public,
            platform_broadcast_setting: GamePublishSetting::Public,
            commands_enabled: level_info.allow_commands,
            is_texture_packs_required: false,
            rule_data: Vec::new(),
            experiments: Experiments {
                toggles: Vec::new(),
                experiments_ever_toggled: false,
            },
            bonus_chest: false,
            has_start_with_map_enabled: false,
            // Bedrock `PlayerPermissionLevel`: operators (level 2+) get 2, everyone else member (1).
            permission_level: if player.permission_lvl.load() >= pumpkin_util::PermissionLvl::Two {
                2
            } else {
                1
            },
            server_simulation_distance: server
                .advanced_config
                .networking
                .bedrock
                .simulation_distance
                .get()
                .into(),
            has_locked_behavior_pack: false,
            has_locked_resource_pack: false,
            is_from_locked_world_template: false,
            is_using_msa_gamertags_only: false,
            is_from_world_template: false,
            is_world_template_option_locked: false,
            is_only_spawning_v1_villagers: false,
            is_disabling_personas: false,
            is_disabling_custom_skins: false,
            emote_chat_muted: false,
            game_version: CURRENT_BEDROCK_MC_VERSION.into(),
            limited_world_width: 0,
            limited_world_height: 0,
            new_nether: true,
            edu_shared_uri_button_name: String::new(),
            edu_shared_uri_link_uri: String::new(),
            override_force_experimental_gameplay_has_value: false,
            chat_restriction_level: 0,
            disable_player_interactions: false,
            server_editor_connection_policy: VarInt(0),
            allow_anonymous_block_drops_in_editor_worlds: false,
        };
        drop(level_info);

        let Some(client) = player.client.bedrock() else {
            return;
        };

        let custom_blocks = pumpkin_data::bedrock_block::start_game_entries();
        let start_game = CStartGame {
            entity_id: VarLong(runtime_id as _),
            runtime_entity_id: VarULong(runtime_id),
            player_gamemode: player.gamemode.load().into(),
            // Bedrock represents the local player at eye height; Pumpkin stores feet position.
            position: Vector3::new(
                position.x as f32,
                position.y as f32 + player.get_entity().entity_type.eye_height,
                position.z as f32,
            ),
            pitch,
            yaw,
            level_settings,
            level_id: String::new(),
            level_name: "Pumpkin world".to_string(),
            premium_world_template_id: String::new(),
            is_trial: false,
            // Vanilla rewind window so a tick-tagged `SetActorMotion` can replay a jump
            rewind_history_size: VarInt(40),
            server_authoritative_block_breaking: true,
            current_level_time: self.get_world_age() as _,
            enchantment_seed: VarInt(0),
            block_properties: custom_blocks
                .iter()
                .map(|(name, properties)| BlockProperty::new(name.clone(), properties.clone()))
                .collect(),
            multiplayer_correlation_id: self.uuid.to_string(),
            enable_itemstack_net_manager: true,
            server_version: "Pumpkin Rust Server".to_string(),
            compound_id: 10,
            compound_len: VarUInt(0),
            compound_end: 0,
            block_registry_checksum: 0,
            world_template_id: Uuid::nil(),
            enable_clientside_generation: false,
            blocknetwork_ids_are_hashed: true,
            server_auth_sounds: true,
            server_join_information: None,
            telemetry: ServerTelemetryData {
                server_id: String::new(),
                scenario_id: String::new(),
                world_id: String::new(),
                owner_id: String::new(),
            },
        };
        client.send_packet(&CJigsawStructureData).await;
        client.send_packet(&CVoxelShapes).await;
        if let Ok(data) = client.serialize_packet(&start_game) {
            client.send_game_packet(data).await;
        }

        if let Ok(data) = client.serialize_packet(&CBiomeDefinitionList) {
            client.send_game_packet(data).await;
        }

        let item_registry = CItemRegistry {
            items: BedrockItem::ALL_BEDROCK_ITEMS
                .iter()
                .map(|b| ItemData {
                    item_name: b.registry_key.into(),
                    item_id: b.id,
                    is_component_based: b.component_based,
                    item_version: VarInt::from(match b.version {
                        BedrockItemVersion::Legacy => 0,
                        BedrockItemVersion::DataDriven => 1,
                        BedrockItemVersion::None => 2,
                    }),
                    component_data: b.definition_components.into(),
                })
                .chain(
                    pumpkin_data::bedrock_item::registry_items(
                        custom_blocks.into_iter().map(|(name, _)| name),
                    )
                    .into_iter()
                    .map(|item| ItemData {
                        item_name: item.identifier,
                        item_id: item.runtime_id,
                        is_component_based: item.components.is_some(),
                        // Data driven, or none for the item forms of blocks.
                        item_version: VarInt(if item.components.is_some() { 1 } else { 2 }),
                        component_data: pumpkin_nbt::Nbt::new(
                            String::new(),
                            item.components.unwrap_or_default(),
                        )
                        .write_bedrock()
                        .into(),
                    }),
                )
                .collect::<Vec<_>>(),
        };
        if let Ok(data) = client.serialize_packet(&item_registry) {
            client.send_game_packet(data).await;
        }

        let (groups, entries) = CREATIVE_CONTENT.get_or_init(|| {
            let groups = pumpkin_data::bedrock_creative::CREATIVE_GROUPS
                .iter()
                .map(|g| {
                    let creative_category = match g.category {
                        1 => CreativeCategory::Construction,
                        2 => CreativeCategory::Nature,
                        3 => CreativeCategory::Equipment,
                        4 => CreativeCategory::Items,
                        5 => CreativeCategory::ItemCommandOnly,
                        _ => CreativeCategory::Undefined,
                    };
                    let icon_item = if g.icon_item_id != 0 {
                        NetworkItemDescriptor {
                            id: VarInt::from(g.icon_item_id),
                            stack_size: 1,
                            aux_value: VarUInt(g.icon_item_aux_value),
                            block_runtime_id: VarInt(0),
                            nbt_data: pumpkin_nbt::Nbt::default(),
                            place_on_blocks: Vec::new(),
                            destroy_blocks: Vec::new(),
                            shield_blocking_tick: 0,
                        }
                    } else {
                        NetworkItemDescriptor::default()
                    };

                    CreativeGroupInfoPayload {
                        creative_category,
                        name: g.name.to_string(),
                        group_icon_item: icon_item,
                    }
                })
                .collect::<Vec<_>>();

            let entries = pumpkin_data::bedrock_creative::CREATIVE_ENTRIES
                .iter()
                .enumerate()
                .map(|(i, e)| CreativeItemEntryPayload {
                    id: VarUInt((i + 1) as u32),
                    item: NetworkItemDescriptor {
                        id: VarInt::from(e.item_id),
                        stack_size: 1,
                        aux_value: VarUInt(e.item_aux_value),
                        block_runtime_id: VarInt(0),
                        nbt_data: pumpkin_nbt::Nbt::default(),
                        place_on_blocks: Vec::new(),
                        destroy_blocks: Vec::new(),
                        shield_blocking_tick: 0,
                    },
                    group_index: VarUInt(e.group_index),
                })
                .collect::<Vec<_>>();

            (groups, entries)
        });
        let creative_content = CCreativeContent { groups, entries };
        if let Ok(data) = client.serialize_packet(&creative_content) {
            client.send_game_packet(data).await;
        }

        let crafting_data = pumpkin_protocol::bedrock::client::CCraftingData {
            recipes: crate::net::bedrock::recipe::crafting_data(&server.recipe_manager),
            clean_recipes: true,
        };
        if let Ok(data) = client.serialize_packet(&crafting_data) {
            client.send_game_packet(data).await;
        }

        player.on_screen_handler_opened(&player.player_screen_handler);

        {
            let mut abilities = player
                .abilities
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            abilities.set_for_gamemode(player.gamemode.load());
        };

        let entity = &player.get_entity();
        let metadata = entity.bedrock_metadata();

        let actor_data = CSetActorData {
            target_runtime_id: VarULong(runtime_id),
            actor_data: metadata,
            synced_properties: PropertySyncData {
                int_entries_list: HashMap::new(),
                float_entries_list: HashMap::new(),
            },
            tick: VarULong(0),
        };
        if let Ok(data) = client.serialize_packet(&actor_data) {
            client.send_game_packet(data).await;
        }
        player.send_abilities_update();

        {
            let command_dispatcher = server.command_dispatcher.load();
            client_suggestions::send_bedrock_commands_packet(&player, server, &command_dispatcher);
        };

        client
            .enqueue_client_packet(&CUpdateAttributes {
                target_runtime_id: VarULong(runtime_id),
                attribute_list: vec![
                    AttributeData {
                        min_value: 0.0,
                        max_value: 3.402_823_5E38,
                        current_value: 0.1,
                        default_min_value: 0.0,
                        default_max_value: 3.402_823_5E38,
                        default_value: 0.1,
                        name: "minecraft:movement".to_string(),
                        modifiers: Vec::new(),
                    },
                    AttributeData {
                        min_value: 0.0,
                        max_value: 3.402_823_5E38,
                        current_value: 0.02,
                        default_min_value: 0.0,
                        default_max_value: 3.402_823_5E38,
                        default_value: 0.02,
                        name: "minecraft:underwater_movement".to_string(),
                        modifiers: Vec::new(),
                    },
                    AttributeData {
                        min_value: 0.0,
                        max_value: 1.0,
                        current_value: 0.08,
                        default_min_value: 0.0,
                        default_max_value: 1.0,
                        default_value: 0.08,
                        name: "minecraft:gravity".to_string(),
                        modifiers: Vec::new(),
                    },
                    AttributeData {
                        min_value: 0.0,
                        max_value: 400.0,
                        current_value: 400.0,
                        default_min_value: 0.0,
                        default_max_value: 400.0,
                        default_value: 400.0,
                        name: "minecraft:air".to_string(),
                        modifiers: Vec::new(),
                    },
                    AttributeData {
                        min_value: 0.0,
                        max_value: 20.0,
                        current_value: player.living_entity.health.load(),
                        default_min_value: 0.0,
                        default_max_value: 20.0,
                        default_value: 20.0,
                        name: "minecraft:health".to_string(),
                        modifiers: Vec::new(),
                    },
                    AttributeData {
                        min_value: 0.0,
                        max_value: 20.0,
                        current_value: player.hunger_manager.level.load().into(),
                        default_min_value: 0.0,
                        default_max_value: 20.0,
                        default_value: 20.0,
                        name: "minecraft:player.hunger".to_string(),
                        modifiers: Vec::new(),
                    },
                ],
                tick: VarULong(0),
            })
            .await;

        // --- MULTIPLAYER BROADCASTING ---

        let gameprofile = &player.gameprofile;

        // 1. Broadcast the new Bedrock player to everyone else (Java + Bedrock)
        let bedrock_player_list = CPlayerList {
            action: CPlayerList::ACTION_ADD,
            entries: vec![PlayerListEntry {
                uuid: gameprofile.id,
                entity_unique_id: VarLong(runtime_id as i64),
                username: gameprofile.name.clone(),
                xuid: String::new(),
                platform_chat_id: String::new(),
                build_platform: BuildPlatform::Unknown,
                skin: (**player.bedrock_skin.load()).clone(),
                is_teacher: false,
                is_host: false,
                is_sub_client: player.client.bedrock().is_some_and(|c| c.is_sub_client()),
                player_color: [0, 0, 0, 0],
            }],
        };

        Self::with_player_list_entry(&player, |java, _| {
            self.for_each_server_world(|world| {
                world.broadcast_packet_except_editioned(
                    &[gameprofile.id],
                    java,
                    &bedrock_player_list,
                );
            });
        });

        // Vanilla `level.addNewPlayer`: in-range viewers get the spawn from the tracker.
        self.entity_tracker
            .add_entity(&(player.clone() as Arc<dyn EntityBase>), self);

        self.send_player_equipment(&player);
        player
            .living_entity
            .send_current_equipment_attribute_modifiers();

        // Broadcast metadata to Java players so they can correctly interact with the new player
        let skin_parts = player.config.load().skin_parts;

        self.broadcast_skin_parts(
            &[gameprofile.id],
            runtime_id as i32,
            skin_parts,
            &actor_data,
        );

        // 2. Spawn existing players for our new Bedrock client
        for existing_player in self
            .server_players()
            .iter()
            .filter(|p| p.gameprofile.id != gameprofile.id)
        {
            client
                .send_packet(&existing_player.bedrock_player_list())
                .await;
        }
        // Actors come from the tracker, in range only.
        self.pair_new_player_with_tracked_entities(&player);

        player.has_played_before.store(true, Ordering::Relaxed);

        // 3. Trigger Join Event and Broadcast Join Message
        let msg_comp = TextComponent::translate_cross(
            translation::java::MULTIPLAYER_PLAYER_JOINED,
            translation::bedrock::MULTIPLAYER_PLAYER_JOINED,
            [TextComponent::text(player.gameprofile.name.clone())],
        )
        .color_named(NamedColor::Yellow);

        player.load_and_spawn_ender_pearls(server);
        let mut event = PlayerJoinEvent::new(player.clone(), msg_comp);
        server.plugin_manager.fire(server, &mut event).await;

        if !event.cancelled {
            self.for_each_server_world(|world| {
                world.broadcast_system_message(&event.join_message, false);
            });
            info!("{}", event.join_message.to_pretty_console());
        }
    }

    #[expect(clippy::too_many_lines)]
    pub async fn spawn_java_player(
        &self,
        base_config: &BasicConfiguration,
        player: &Arc<Player>,
        server: &Arc<Server>,
    ) {
        let mut dimensions: Vec<ResourceLocation> = server
            .dimensions
            .iter()
            .map(|d| ResourceLocation::from(d.minecraft_name))
            .collect();
        // Paper lists every world's key, so the client's dimension argument
        // (`/execute in`) suggests and accepts plugin worlds too.
        for world in server.worlds.load().iter() {
            let key = server.world_key(world);
            if !dimensions.contains(&key) {
                dimensions.push(key);
            }
        }

        // This code follows the vanilla packet order
        let entity_id = player.entity_id();
        let gamemode = player.gamemode.load();
        debug!(
            "spawning player {}, entity id {}",
            player.gameprofile.name, entity_id
        );

        let Some(client) = player.client.java() else {
            return;
        };
        let last_death_location = player
            .last_death_location
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let login_rules = {
            let rules = &self.level_info.load().game_rules;
            (
                rules.reduced_debug_info,
                rules.immediate_respawn,
                rules.limited_crafting,
            )
        };
        // Send the login packet for our new player
        client
            .send_packet(&CLogin::new(
                entity_id,
                base_config.hardcore,
                &dimensions,
                server.max_players().try_into().unwrap_or(u16::MAX.into()),
                i32::from(server.view_distance()).into(),
                i32::from(server.simulation_distance()).into(),
                // Vanilla `PlayerList.placeNewPlayer`: the rules the client needs to know.
                login_rules.0,
                !login_rules.1,
                login_rules.2,
                PlayerSpawnData::new(
                    self.dimension.clone(),
                    biome::hash_seed(self.level.seed.0), // seed
                    gamemode as u8,
                    player
                        .previous_gamemode
                        .load()
                        .map_or(-1, |gamemode| gamemode as i8),
                    false,
                    self.is_flat(),
                    last_death_location,
                    VarInt(player.get_entity().portal_cooldown.load(Ordering::Relaxed) as i32),
                    self.sea_level.into(),
                ),
                server.advanced_config.networking.java.online_mode,
                // This should stay true even when reports are disabled.
                // It prevents the annoying popup when joining the server.
                true,
            ))
            .await;

        // tab list before `level.addNewPlayer`.
        // Java drops a player spawn whose info entry is missing and never retries,
        // so this must precede entity tracking and the first chunks.
        let gameprofile = &player.gameprofile;
        let bedrock_player_list = CPlayerList {
            action: CPlayerList::ACTION_ADD,
            entries: vec![PlayerListEntry {
                uuid: gameprofile.id,
                entity_unique_id: VarLong(entity_id as i64),
                username: gameprofile.name.clone(),
                xuid: String::new(),
                platform_chat_id: String::new(),
                build_platform: BuildPlatform::Unknown,
                skin: (**player.bedrock_skin.load()).clone(),
                is_teacher: false,
                is_host: false,
                is_sub_client: false,
                player_color: [0, 0, 0, 0],
            }],
        };

        let player_actions = [
            PlayerAction::AddPlayer {
                name: &gameprofile.name,
                properties: &gameprofile.properties.load(),
            },
            PlayerAction::UpdateGameMode(VarInt(gamemode as i32)),
            PlayerAction::UpdateListed(true),
            PlayerAction::UpdateLatency(VarInt(0)),
            PlayerAction::UpdateListOrder(VarInt(0)),
            PlayerAction::UpdateHat(player.is_hat_shown()),
        ];
        let java_player = [pumpkin_protocol::java::client::play::Player {
            uuid: gameprofile.id,
            actions: &player_actions,
        }];
        let player_info_update = CPlayerInfoUpdate::new(Self::TAB_LIST_ADD_FLAGS, &java_player);

        self.for_each_server_world(|world| {
            world.broadcast_editioned(&player_info_update, &bedrock_player_list);
        });

        // If the player has a custom tab_list_name, send an update for it
        if let Some(tab_list_name) = player.get_tab_list_name() {
            let actions = [PlayerAction::UpdateDisplayName(Some(&tab_list_name))];
            let java_player = [pumpkin_protocol::java::client::play::Player {
                uuid: gameprofile.id,
                actions: &actions,
            }];
            self.broadcast_server_wide(&CPlayerInfoUpdate::new(
                PlayerInfoFlags::UPDATE_DISPLAY_NAME.bits(),
                &java_player,
            ));
        }

        // Here, we send all the infos of players who already joined.
        let mut players_tab_list_names = Vec::new();
        {
            let players = self.server_players();
            let mut data_to_process = Vec::new();
            for p in players
                .iter()
                .filter(|p| p.gameprofile.id != player.gameprofile.id)
            {
                let props_guard = p.gameprofile.properties.load();
                data_to_process.push((props_guard, p));
            }

            let mut current_player_data = Vec::new();
            for (properties, player) in &data_to_process {
                let chat_session = player
                    .chat_session
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let tab_list_name = player.get_tab_list_name();

                let mut player_actions = vec![PlayerAction::AddPlayer {
                    name: &player.gameprofile.name,
                    properties,
                }];

                if base_config.allow_chat_reports {
                    let initialized = chat_session.is_initialized();
                    player_actions.push(PlayerAction::InitializeChat(initialized.then(|| {
                        InitChat {
                            session_id: chat_session.session_id,
                            expires_at: chat_session.expires_at,
                            public_key: chat_session.public_key.clone(),
                            signature: chat_session.signature.clone(),
                        }
                    })));
                }

                player_actions.extend([
                    PlayerAction::UpdateGameMode(VarInt(player.gamemode.load() as i32)),
                    PlayerAction::UpdateListed(player.tab_list_listed.load(Ordering::Relaxed)),
                    PlayerAction::UpdateLatency(VarInt(player.shown_latency())),
                    PlayerAction::UpdateListOrder(VarInt(
                        player.tab_list_order.load(Ordering::Relaxed),
                    )),
                    PlayerAction::UpdateHat(player.is_hat_shown()),
                ]);
                drop(chat_session);

                current_player_data.push((&player.gameprofile.id, player_actions));

                // Collect tab_list_names for sending later
                if tab_list_name.is_some() {
                    players_tab_list_names.push((player.gameprofile.id, tab_list_name));
                }
            }

            let mut action_flags = PlayerInfoFlags::ADD_PLAYER
                | PlayerInfoFlags::UPDATE_LISTED
                | PlayerInfoFlags::UPDATE_LATENCY
                | PlayerInfoFlags::UPDATE_LIST_PRIORITY
                | PlayerInfoFlags::UPDATE_GAME_MODE
                | PlayerInfoFlags::UPDATE_HAT;
            if base_config.allow_chat_reports {
                action_flags |= PlayerInfoFlags::INITIALIZE_CHAT;
            }

            let entries = current_player_data
                .iter()
                .map(|(id, actions)| java::client::play::Player {
                    uuid: **id,
                    actions,
                })
                .collect::<Vec<_>>();

            debug!("Sending player info to {}", player.gameprofile.name);
            client
                .enqueue_client_packet(&CPlayerInfoUpdate::new(action_flags.bits(), &entries))
                .await;

            // Send tab_list_names for existing players with custom names
            for (player_id, tab_list_name) in &players_tab_list_names {
                if let Some(name) = tab_list_name {
                    let actions = [PlayerAction::UpdateDisplayName(Some(name))];
                    let java_player = [pumpkin_protocol::java::client::play::Player {
                        uuid: *player_id,
                        actions: &actions,
                    }];
                    client
                        .enqueue_client_packet(&CPlayerInfoUpdate::new(
                            PlayerInfoFlags::UPDATE_DISPLAY_NAME.bits(),
                            &java_player,
                        ))
                        .await;
                }
            }
        };

        // Send the current ticking state to the new player so they are in sync.
        server.tick_rate_manager.update_joining_player(player).await;

        // Permissions
        player.send_permission_lvl_update();

        // Difficulty of the world
        player.send_difficulty_update();
        {
            let command_dispatcher = server.command_dispatcher.load();

            client_suggestions::send_c_commands_packet(player, server, &command_dispatcher);
        };
        if client.version.load() < JavaMinecraftVersion::V_1_20_2
            && client.version.load() >= JavaMinecraftVersion::V_1_13
        {
            let tags = server.datapack_manager.network_tags();
            let packet = pumpkin_protocol::java::client::play::CUpdateTagsPlay::new(&tags);
            client.send_packet(&packet).await;
        }

        let (position, yaw, pitch) = if player.has_played_before.load(Ordering::Relaxed) {
            let position = player.position();
            let yaw = player.get_entity().yaw.load(); //info.spawn_angle;
            let pitch = player.get_entity().pitch.load();

            (position, yaw, pitch)
        } else {
            let respawn = server.loaded_respawn_data().await;
            let position = spawn_finder::find_player_spawn(self, respawn.position).await;
            (position, respawn.yaw, respawn.pitch)
        };

        // Load chunks around the real spawn position before teleporting the client there.
        player.living_entity.entity.set_pos(position);
        player.living_entity.entity.set_rotation(yaw, pitch);
        player.living_entity.entity.last_pos.store(position);
        chunker::update_position(player);
        self.send_center_chunk(player).await;

        debug!("Sending player teleport to {}", player.gameprofile.name);
        player.request_teleport(position, yaw, pitch);

        // Vanilla pairs after the teleport; range, watched section and chunk readiness need the spawn position.
        self.pair_new_player_with_tracked_entities(player);

        // Vanilla `level.addNewPlayer`: in-range viewers get the spawn from the tracker.
        self.entity_tracker
            .add_entity(&(player.clone() as Arc<dyn EntityBase>), self);

        // Broadcast metadata to Java players so they can correctly interact with the new player
        let skin_parts = player.config.load().skin_parts;

        self.broadcast_skin_parts(
            &[gameprofile.id],
            entity_id,
            skin_parts,
            &CSetActorData {
                target_runtime_id: VarULong(entity_id as u64),
                actor_data: player.get_entity().bedrock_metadata(),
                synced_properties: PropertySyncData {
                    int_entries_list: HashMap::new(),
                    float_entries_list: HashMap::new(),
                },
                tick: VarULong(0),
            },
        );

        // Spawn players for our client.
        let id = player.gameprofile.id;
        for existing_player in self
            .players
            .load()
            .iter()
            .filter(|c| c.gameprofile.id != id)
        {
            let config = existing_player.config.load();
            let mut buf = Vec::new();
            {
                let meta = Metadata::new(
                    pumpkin_data::tracked_data::player::PLAYER_MODE_CUSTOMISATION,
                    config.skin_parts,
                );
                let _ = meta.write(&mut buf, &CURRENT_MC_VERSION);
            };
            {
                let meta = Metadata::new(
                    pumpkin_data::tracked_data::player::PLAYER_MODE_CUSTOMIZATION_ID,
                    config.skin_parts,
                );
                let _ = meta.write(&mut buf, &CURRENT_MC_VERSION);
            };
            drop(config);
            // END
            buf.put_u8(255);
            client
                .enqueue_client_packet(&CSetEntityMetadata::new(
                    existing_player.get_entity().entity_id.into(),
                    buf.into(),
                ))
                .await;

            {
                let held_item = existing_player.inventory.held_item();
                let equipment_list = {
                    let mut equipment_list =
                        vec![(EquipmentSlot::MAIN_HAND.discriminant(), held_item.clone())];

                    let equipment_guard = existing_player
                        .inventory
                        .entity_equipment
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    for (slot, item_stack) in &equipment_guard.equipment {
                        equipment_list.push((slot.discriminant(), item_stack.clone()));
                    }
                    equipment_list
                };

                let equipment: Vec<(i8, ItemStackSerializer)> = equipment_list
                    .iter()
                    .map(|(slot, stack)| (*slot, ItemStackSerializer::from(stack.clone())))
                    .collect();

                let je_packet = CSetEquipment::new(existing_player.entity_id().into(), equipment);

                let be_mob_equipment = pumpkin_protocol::bedrock::client::CMobEquipment {
                    target_runtime_id: (existing_player.entity_id() as u64).into(),
                    item: (&held_item).into(),
                    slot: 0,
                    selected_slot: 0,
                    container_id: 0,
                };

                player
                    .client
                    .enqueue_packet_editioned(&je_packet, &be_mob_equipment)
                    .await;
            }
        }
        player.send_client_information();

        player.send_abilities_update();
        player.send_post_effects();

        // Vanilla: the attributes loaded from the save are all dirty, so the first tick's
        // `refreshDirtyAttributes` sends every one the client should know.
        player.living_entity.mark_all_attributes_updated();

        // Sync selected slot
        player.enqueue_set_held_item_packet(&CSetSelectedSlot::new(
            player.get_inventory().get_selected_slot() as i8,
        ));

        if client.version.load() >= JavaMinecraftVersion::V_1_20_2 {
            // Start waiting for level chunks. Sets the "Loading Terrain" screen (Added in 1.20.2)
            debug!("Sending waiting chunks to {}", player.gameprofile.name);
            client
                .send_packet(&CGameEvent::new(GameEvent::StartWaitingChunks, 0.0))
                .await;
        }

        self.worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .init_client(client);

        // Sends initial time
        player.send_time(self);

        // Sends initial scoreboard state
        player.send_scoreboard();

        client
            .send_packet(&server.respawn_data().java_packet())
            .await;

        // Send initial weather state
        let (is_raining, rain_level, thunder_level) = {
            let weather = self
                .weather
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                self.can_have_weather() && weather.is_raining_level(),
                weather.rain_level.clamp(0.0, 1.0),
                weather.thunder_level.clamp(0.0, 1.0),
            )
        };
        if is_raining {
            client
                .enqueue_client_packet(&CGameEvent::new(GameEvent::BeginRaining, 0.0))
                .await;

            client
                .enqueue_client_packet(&CGameEvent::new(GameEvent::RainLevelChange, rain_level))
                .await;
            client
                .enqueue_client_packet(&CGameEvent::new(
                    GameEvent::ThunderLevelChange,
                    thunder_level,
                ))
                .await;
        }

        let player_bossbars = server
            .bossbars
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_player_bars(&player.gameprofile.id)
            .map(|bars| bars.into_iter().cloned().collect::<Vec<_>>());
        if let Some(bossbars) = player_bossbars {
            for bossbar in &bossbars {
                player.send_bossbar(bossbar);
            }
        }

        player.has_played_before.store(true, Ordering::Relaxed);
        player.on_screen_handler_opened(&player.player_screen_handler);

        player.send_active_effects();
        player.get_entity().sync_air_supply();
        self.send_player_equipment(player);
        player
            .living_entity
            .send_current_equipment_attribute_modifiers();

        if let crate::net::ClientPlatform::Java(java_client) = player.client.as_ref() {
            // Vanilla `PlayerList.placeNewPlayer` always sends the recipe property sets and the
            // stonecutter options; without them the client's stonecutter lists nothing.
            crate::server::send_update_recipes(
                java_client,
                &server.recipe_manager.get_dynamic_recipes_internal(),
            );
        }
        // Vanilla `PlayerList.placeNewPlayer`: `sendInitialRecipeBook` (only known recipes).
        player.send_initial_recipe_book(server);
        let msg_comp = TextComponent::translate_cross(
            translation::java::MULTIPLAYER_PLAYER_JOINED,
            translation::bedrock::MULTIPLAYER_PLAYER_JOINED,
            [TextComponent::text(player.gameprofile.name.clone())],
        )
        .color_named(NamedColor::Yellow);
        player.load_and_spawn_ender_pearls(server);
        let mut event = PlayerJoinEvent::new(player.clone(), msg_comp);

        server.plugin_manager.fire(server, &mut event).await;

        if !event.cancelled {
            self.for_each_server_world(|world| {
                world.broadcast_system_message(&event.join_message, false);
            });
            info!(
                player = %player.gameprofile.name,
                uuid = %player.gameprofile.id,
                "{}",
                event.join_message.to_pretty_console()
            );
        }
    }

    fn send_player_equipment(&self, from: &Player) {
        let held_item = from.inventory.held_item();
        let mut equipment_list = vec![(EquipmentSlot::MAIN_HAND.discriminant(), held_item.clone())];

        let equipment_guard = from
            .inventory
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (slot, item_stack) in &equipment_guard.equipment {
            equipment_list.push((slot.discriminant(), item_stack.clone()));
        }
        drop(equipment_guard);

        let equipment: Vec<(i8, ItemStackSerializer)> = equipment_list
            .iter()
            .map(|(slot, stack)| (*slot, ItemStackSerializer::from(stack.clone())))
            .collect();
        let je_packet = CSetEquipment::new(from.entity_id().into(), equipment);

        let be_mob_equipment = pumpkin_protocol::bedrock::client::CMobEquipment {
            target_runtime_id: (from.entity_id() as u64).into(),
            item: (&held_item).into(),
            slot: 0,
            selected_slot: 0,
            container_id: 0,
        };
        let be_offhand_equipment = pumpkin_protocol::bedrock::client::CMobEquipment {
            target_runtime_id: (from.entity_id() as u64).into(),
            item: (&from.inventory.get_slot(
                pumpkin_inventory::player::player_inventory::PlayerInventory::OFF_HAND_SLOT,
            ))
                .into(),
            slot: 0,
            selected_slot: 0,
            container_id: 119,
        };
        let be_armor_equipment = from.living_entity.bedrock_armor_packet(&[]);

        self.send_to_tracking_players_editioned(from.get_entity(), &je_packet, &be_mob_equipment);
        self.send_to_tracking_players_bedrock(from.get_entity(), &be_offhand_equipment);
        self.send_to_tracking_players_bedrock(from.get_entity(), &be_armor_equipment);
    }

    pub fn send_world_info(&self, player: &Arc<Player>) {
        if let ClientPlatform::Java(client) = player.client.as_ref() {
            self.worldborder
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .init_client(client);
        }

        if let ClientPlatform::Java(client) = player.client.as_ref()
            && client.version.load() >= JavaMinecraftVersion::V_1_20_2
        {
            player.try_send_client_packet(&CGameEvent::new(GameEvent::StartWaitingChunks, 0.0));
        }

        player.send_client_information();
        // The client just re-created the player entity (respawn or dimension change), so
        // it dropped its entity data; push it again or things like the second skin layer
        // stay hidden until the next change.
        player.get_entity().refresh_synced_data();

        chunker::update_position(player);

        // Vanilla PlayerList.sendLevelInfo (respawn and dimension change): time and weather.
        // Health is left alone: a dimension change keeps it, a respawn already reset it.
        player.send_time(self);
        let (raining, rain_level, thunder_level) = {
            let weather = self
                .weather
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                self.can_have_weather() && weather.is_raining_level(),
                weather.rain_level.clamp(0.0, 1.0),
                weather.thunder_level.clamp(0.0, 1.0),
            )
        };
        if raining {
            player.try_send_client_packet(&CGameEvent::new(GameEvent::BeginRaining, 0.0));
            player.try_send_client_packet(&CGameEvent::new(GameEvent::RainLevelChange, rain_level));
            player.try_send_client_packet(&CGameEvent::new(
                GameEvent::ThunderLevelChange,
                thunder_level,
            ));
        }
    }

    pub fn explode(
        self: &Arc<Self>,
        position: Vector3<f64>,
        power: f32,
        interaction: ExplosionInteraction,
    ) {
        let explosion = Explosion::new(power, position, self.get_block_interaction(interaction));
        self.run_explosion(&explosion);
    }

    /// Explodes at `position` with `source` as the entity that exploded.
    pub fn explode_from(
        self: &Arc<Self>,
        source: &dyn EntityBase,
        position: Vector3<f64>,
        power: f32,
        interaction: ExplosionInteraction,
    ) {
        let explosion = Explosion::new(power, position, self.get_block_interaction(interaction))
            .with_source(source);
        self.run_explosion(&explosion);
    }

    pub fn explode_with_calculator(
        self: &Arc<Self>,
        position: Vector3<f64>,
        power: f32,
        interaction: ExplosionInteraction,
        damage_calculator: Option<Arc<dyn ExplosionDamageCalculator>>,
    ) {
        self.explode_with(
            position,
            power,
            interaction,
            explosion::ExplosionOptions {
                damage_calculator,
                ..Default::default()
            },
        );
    }

    /// [`Self::explode_with_calculator`] caused by an entity of `source_type`.
    pub fn explode_from_source(
        self: &Arc<Self>,
        position: Vector3<f64>,
        power: f32,
        interaction: ExplosionInteraction,
        damage_calculator: Option<Arc<dyn ExplosionDamageCalculator>>,
        source_type: Option<&'static pumpkin_data::entity::EntityType>,
    ) {
        let block_interaction = self.get_block_interaction(interaction);
        let mut explosion = Explosion::new(power, position, block_interaction);
        if let Some(calc) = damage_calculator {
            explosion = explosion.with_damage_calculator(calc);
        }
        if let Some(source_type) = source_type {
            explosion = explosion.with_source_type(source_type);
        }
        self.run_explosion(&explosion);
    }

    /// Vanilla `Level.explode` with its source entity, damage source and fire flag.
    pub fn explode_with(
        self: &Arc<Self>,
        position: Vector3<f64>,
        power: f32,
        interaction: ExplosionInteraction,
        options: explosion::ExplosionOptions<'_>,
    ) {
        let block_interaction = self.get_block_interaction(interaction);
        let explosion = Explosion::new(power, position, block_interaction).with_options(options);
        self.run_explosion(&explosion);
    }

    pub fn explode_tnt_minecart(self: &Arc<Self>, position: Vector3<f64>, power: f32) {
        let block_interaction = self.get_block_interaction(ExplosionInteraction::Tnt);
        let explosion = Explosion::new(power, position, block_interaction).preserving_rails();
        self.run_explosion(&explosion);
    }

    #[must_use]
    pub fn get_block_interaction(&self, interaction: ExplosionInteraction) -> BlockInteraction {
        let game_rules = &self.level_info.load().game_rules;
        match interaction {
            ExplosionInteraction::None => BlockInteraction::Keep,
            ExplosionInteraction::Block => {
                Self::get_destroy_type(game_rules.block_explosion_drop_decay)
            }
            ExplosionInteraction::Mob => {
                if game_rules.mob_griefing {
                    Self::get_destroy_type(game_rules.mob_explosion_drop_decay)
                } else {
                    BlockInteraction::Keep
                }
            }
            ExplosionInteraction::Tnt => {
                Self::get_destroy_type(game_rules.tnt_explosion_drop_decay)
            }
            ExplosionInteraction::Trigger => BlockInteraction::TriggerBlock,
        }
    }

    #[must_use]
    pub const fn get_destroy_type(drop_decay: bool) -> BlockInteraction {
        if drop_decay {
            BlockInteraction::DestroyWithDecay
        } else {
            BlockInteraction::Destroy
        }
    }

    pub fn run_explosion(self: &Arc<Self>, explosion: &Explosion<'_>) {
        let position = explosion.center();
        let power = explosion.power();
        let mut event = crate::plugin::api::events::entity::entity_explode::EntityExplodeEvent::new(
            explosion
                .source()
                .map_or(0, |source| source.get_entity().entity_id),
            position,
            power,
        );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        if event.cancelled {
            return;
        }

        let block_count = explosion.explode(self);
        let particle = explosion.particle().map(|particle| VarInt(particle as i32));
        let sound = explosion
            .sound()
            .map(|sound| IdOr::<SoundEvent>::Id(sound as u16));
        let block_particles: Vec<_> = explosion
            .block_particles()
            .into_iter()
            .map(|(particle, scaling, speed, weight)| {
                (VarInt(particle as i32), scaling, speed, VarInt(weight))
            })
            .collect();
        for player in self.players.load().iter() {
            if player.position().squared_distance_to_vec(&position) > 4096.0 {
                continue;
            }
            let knockback = explosion.hit_player_knockback(player.entity_id());
            player.try_send_client_packet(
                &CExplosion::new(
                    position,
                    power,
                    block_count as i32,
                    knockback,
                    particle,
                    sound.clone(),
                )
                .with_block_particles(block_particles.clone()),
            );
        }
    }

    pub(crate) fn despawn_dead_java_player_for_bedrock(&self, subject: &Entity) {
        let Some(player) = self.get_player_by_id(subject.entity_id) else {
            return;
        };
        if matches!(player.client.as_ref(), ClientPlatform::Java(_)) {
            self.broadcast_to_chunk_bedrock(
                subject.chunk_pos.load(),
                &CRemoveActor::new(VarLong(subject.entity_id.into())),
            );
        }
    }

    async fn refresh_java_player_for_bedrock(&self, subject: &Player) {
        if !matches!(subject.client.as_ref(), ClientPlatform::Java(_)) {
            return;
        }

        let (player_list, add_player) = subject.bedrock_spawn_packets();
        let remove = CRemoveActor::new(VarLong(subject.entity_id().into()));

        let Some(tracked) = self.entity_tracker.get_tracked_entity(subject.entity_id()) else {
            return;
        };
        for recipient in self.players.load().iter() {
            if tracked.is_seen_by(&recipient.gameprofile.id)
                && let ClientPlatform::Bedrock(client) = recipient.client.as_ref()
            {
                client.send_packet(&remove).await;
                client.send_packet(&player_list).await;
                client.send_packet(&add_player).await;
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    pub async fn respawn_player(self: &Arc<Self>, player: &Arc<Player>, alive: bool) {
        // Vanilla `PlayerList.respawn` removes the dead player with `KILLED`, which runs its
        // on-death effects where it died.
        if !alive {
            player.living_entity.trigger_on_death_mob_effects();
        }
        let last_death_location = player
            .last_death_location
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();

        let data_kept = u8::from(alive);

        let server = self.server.upgrade();
        let keep_inventory = self.level_info.load().game_rules.keep_inventory;

        // Get respawn position and dimension
        let calculated = player.calculate_respawn_point(!alive).await;
        let own_respawn_point = calculated.is_some();
        let (position, yaw, pitch, respawn_dimension) = if let Some(respawn) = calculated {
            (
                respawn.position,
                respawn.yaw,
                respawn.pitch,
                respawn.dimension,
            )
        } else {
            // No valid respawn point - send notification if player had one set
            if player
                .respawn_point
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_some()
            {
                player
                    .send_client_packet(&CGameEvent::new(GameEvent::NoRespawnBlockAvailable, 0.0))
                    .await;
                // `copyRespawnPosition` is skipped when the respawn block is missing.
                *player
                    .respawn_point
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            }

            // Vanilla `PlayerSpawnFinder.findSpawn` around the world spawn.
            let (spawn_world, spawn, yaw, pitch) = if let Some(server) = &server {
                let respawn = server.loaded_respawn_data().await;
                (respawn.world, respawn.position, respawn.yaw, respawn.pitch)
            } else {
                let (spawn, yaw, pitch) = self.get_spawn_location();
                (self.clone(), spawn, yaw, pitch)
            };
            let position = spawn_finder::find_player_spawn(&spawn_world, spawn).await;
            (position, yaw, pitch, spawn_world.dimension.clone())
        };

        let mut spawn_loc_event = crate::plugin::api::events::player::player_spawn_location::PlayerSpawnLocationEvent::new(
            player.clone(),
            position,
        );
        if let Some(ref s) = server {
            s.plugin_manager.fire(s, &mut spawn_loc_event).await;
        }
        let position = spawn_loc_event.spawn_pos;

        // Candidate destination world for a cross-dimension respawn.
        let candidate_world = if respawn_dimension == self.dimension {
            None
        } else {
            server.as_ref().map_or_else(
                || {
                    warn!("Could not get server for cross-dimension respawn");
                    None
                },
                |s| {
                    let worlds = s.worlds.load();
                    worlds
                        .iter()
                        .find(|w| w.dimension == respawn_dimension)
                        .cloned()
                },
            )
        };

        // Fire PlayerChangeWorldEvent (cancellable) before the transfer; it runs before
        // the non-cancellable PlayerRespawnEvent, which observes the resolved world.
        let (resolved_world, position, yaw, pitch) = if let Some(new_world) = candidate_world {
            if let Some(ref s) = server {
                let mut event = PlayerChangeWorldEvent {
                    player: player.clone(),
                    previous_world: self.clone(),
                    new_world: new_world.clone(),
                    position,
                    yaw,
                    pitch,
                    cancelled: false,
                };
                s.plugin_manager.fire(s, &mut event).await;

                if event.cancelled {
                    (None, position, yaw, pitch)
                } else {
                    let destination = event.new_world;
                    let position = event.position;
                    let yaw = event.yaw;
                    let pitch = event.pitch;

                    // Skip the transfer if redirected back to the current world.
                    if destination.uuid != self.uuid {
                        debug!(
                            "Cross-dimension respawn: {} -> {}",
                            self.dimension.minecraft_name, destination.dimension.minecraft_name
                        );

                        // Detach from the old world before publishing into the new one, so no
                        // observer sees the player in a world whose chunk manager doesn't match.
                        self.remove_player(player, false).await;
                        player.unload_watched_chunks(self).await;
                        player.change_world_chunks(&self.level, &destination);
                        player.living_entity.entity.set_world(destination.clone());
                        destination.players.rcu(|current_list| {
                            let mut new_list = (**current_list).clone();
                            new_list.push(player.clone());
                            new_list
                        });
                    }

                    (Some(destination), position, yaw, pitch)
                }
            } else {
                warn!("Server dropped during cross-dimension respawn");
                (None, position, yaw, pitch)
            }
        } else {
            if respawn_dimension != self.dimension {
                warn!(
                    "Target world {:?} not found, using world spawn in {:?}",
                    respawn_dimension, self.dimension
                );
            }
            (None, position, yaw, pitch)
        };

        // Cancelled or unresolved cross-dimension respawns fall back to the current
        // world's spawn below; otherwise the resolved values from the event apply.
        let (target_world, position, yaw, pitch) = resolved_world.as_ref().map_or_else(
            || (self.clone(), position, yaw, pitch),
            |new_world| (new_world.clone(), position, yaw, pitch),
        );

        // Notify plugins that the player has respawned (non-cancellable).
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire(
                    &server,
                    &mut PlayerRespawnEvent::new(
                        player.clone(),
                        self.clone(),
                        target_world.clone(),
                        position,
                        yaw,
                        pitch,
                        alive,
                    ),
                )
                .await;
        }

        // Send respawn packet with target dimension (using send_packet_now to ensure proper order)
        player
            .send_client_packet(&CRespawn::new(
                player.spawn_data_for(&target_world, last_death_location),
                data_kept,
            ))
            .await;

        // Inform the client of the default spawn position so the client doesn't
        // fall back to (0, 2, 0) while the world reloads (fixes rubberbanding).
        // This must be sent after the CRespawn packet for proper client positioning.
        let spawn_block_pos = BlockPos(Vector3::new(
            position.x.round() as i32,
            position.y.round() as i32,
            position.z.round() as i32,
        ));
        let bedrock_dimension = crate::entity::player::bedrock_dimension_id(&target_world);
        // Java: vanilla PlayerList.respawn sends the world spawn (ServerLevel.getRespawnData),
        // which is what compasses point at, not the bed.
        let world_spawn = server.as_ref().map_or_else(
            || {
                CPlayerSpawnPosition::new(
                    spawn_block_pos,
                    yaw,
                    pitch,
                    target_world.dimension.minecraft_name.to_string(),
                )
            },
            |server| server.respawn_data().java_packet(),
        );
        player
            .send_packet_now_editioned(
                &world_spawn,
                &pumpkin_protocol::bedrock::client::CSetSpawnPosition {
                    spawn_position_type:
                        pumpkin_protocol::bedrock::client::SpawnPositionType::WorldRespawn,
                    block_position: spawn_block_pos,
                    dimension_type: bedrock_dimension.into(),
                    spawn_block_pos,
                },
            )
            .await;

        // Vanilla `restartClientLoadTimerAfterRespawn`: invulnerable and still until loaded
        player.set_client_loaded(false);
        // Vanilla `ServerPlayer.restoreFrom`: inventory, experience and score carry over
        // only with `keepInventory` or from a spectator.
        if !alive && !keep_inventory && player.gamemode.load() != pumpkin_util::GameMode::Spectator
        {
            player.set_experience(0, 0.0, 0);
            player.inventory.clear();
            player.set_score(0);
        }

        player.get_entity().set_pos(position);
        player.get_entity().set_rotation(yaw, pitch);
        player.get_entity().last_pos.store(position);
        // Restore health last so pickups only resume at the respawn position.
        if !alive {
            player.living_entity.reset_state();
        }

        player.send_permission_lvl_update();

        if !alive {
            player.hunger_manager.restart();
            let entity = player.get_entity();
            entity
                .air_supply
                .store(crate::entity::breath::MAX_AIR, Ordering::Relaxed);
            entity.sync_air_supply();
        }

        // Vanilla `PlayerList.respawn` / `ServerPlayer.teleport`: the client forgot these with the
        // respawn packet, so difficulty, the experience bar (`resetSentInfo`) and the active
        // effects go out again.
        player.send_difficulty_update();
        player.last_sent_xp.store(-1, Ordering::Relaxed);
        player.send_active_effects();
        player.send_post_effects();
        player.clear_raid_omen_position();

        // Registered after positioning; a same-dimension respawn keeps its client entities.
        if target_world.uuid == self.uuid {
            // The credits took the player out of the world.
            target_world.players.rcu(|players| {
                let mut players = (**players).clone();
                if !players
                    .iter()
                    .any(|other| other.gameprofile.id == player.gameprofile.id)
                {
                    players.push(player.clone());
                }
                players
            });
            // Clients never remove a dead entity themselves, so viewers would keep the corpse.
            target_world
                .entity_tracker
                .respawn_entity(&(player.clone() as Arc<dyn EntityBase>), &target_world);
        } else {
            target_world.add_arriving_player(player);
            target_world
                .entity_tracker
                .repair_respawned_player(player, &target_world);
        }

        // Load chunks and send world info FIRST (before teleport packet)
        target_world.send_world_info(player);
        target_world.send_center_chunk(player).await;

        // Send teleport packet after at least the center chunk was delivered
        player.request_teleport(position, yaw, pitch);

        // Vanilla `PlayerList.respawn`: only the player hears the anchor lose its charge.
        let respawn_point = player
            .respawn_point
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if !alive
            && own_respawn_point
            && let Some(respawn_point) = respawn_point
            && let Some(server) = server.as_ref()
            && server
                .get_world_from_dimension(&respawn_point.dimension)
                .get_block(&respawn_point.position)
                == &Block::RESPAWN_ANCHOR
        {
            player.play_sound(
                Sound::BlockRespawnAnchorDeplete as u16,
                SoundCategory::Blocks,
                &respawn_point.position.0.to_f64(),
                1.0,
                1.0,
                rand::random(),
            );
        }

        target_world.refresh_java_player_for_bedrock(player).await;

        // Paper `PlayerPostRespawnEvent`: the player is in place in the new world.
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire(
                    &server,
                    &mut crate::plugin::api::events::player::player_post_respawn::PlayerPostRespawnEvent {
                        player: player.clone(),
                        world: target_world,
                        position,
                        yaw,
                        pitch,
                    },
                )
                .await;
        }
    }

    /// Players counted for sleeping: spectators and players set to be ignored are not.
    fn counts_for_sleep(player: &Player) -> bool {
        !player.is_spectator()
            && !player
                .sleeping_ignored
                .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Vanilla `SleepStatus.sleepersNeeded`; a percentage above 100 never skips the night.
    fn sleepers_needed(&self, active: usize) -> usize {
        let percentage = self
            .level_info
            .load()
            .game_rules
            .players_sleeping_percentage
            .max(0);
        ((active as f32 * percentage as f32 / 100.0).ceil() as usize).max(1)
    }

    /// Vanilla `areEnoughSleeping` and `areEnoughDeepSleeping`.
    pub fn should_skip_night(&self) -> bool {
        let (active, sleeping) = *self
            .sleep_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let needed = self.sleepers_needed(active);
        if sleeping < needed {
            return false;
        }
        let deep_sleeping = self
            .players
            .load()
            .iter()
            .filter(|player| {
                player.is_sleeping() && player.get_sleep_timer() >= Player::FULL_SLEEP_TICKS
            })
            .count();
        deep_sleeping >= needed
    }

    /// Vanilla `updateSleepingPlayerList`: recount, and tell everyone how many sleep.
    pub fn update_sleeping_player_list(&self) {
        let players = self.players.load();
        if players.is_empty() {
            return;
        }
        let active = players.iter().filter(|p| Self::counts_for_sleep(p)).count();
        let sleeping = players
            .iter()
            .filter(|p| Self::counts_for_sleep(p) && p.is_sleeping())
            .count();
        let changed = {
            let mut status = self
                .sleep_status
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (old_active, old_sleeping) = *status;
            *status = (active, sleeping);
            (old_sleeping > 0 || sleeping > 0) && (old_active != active || old_sleeping != sleeping)
        };
        // Vanilla `announceSleepStatus`, only where nights can be slept through
        let can_sleep_through_nights = self
            .level_info
            .load()
            .game_rules
            .players_sleeping_percentage
            <= 100;
        if !changed || self.dimension.has_fixed_time || !can_sleep_through_nights {
            return;
        }
        let message = if sleeping >= self.sleepers_needed(active) {
            TextComponent::translate(translation::java::SLEEP_SKIPPING_NIGHT, [])
        } else {
            TextComponent::translate(
                translation::java::SLEEP_PLAYERS_SLEEPING,
                [
                    TextComponent::text(sleeping.to_string()),
                    TextComponent::text(self.sleepers_needed(active).to_string()),
                ],
            )
        };
        for player in players.iter() {
            player.send_system_message_raw(&message, true);
        }
    }

    // NOTE: This function doesn't actually await on anything, it just spawns two tokio tasks
    /// IMPORTANT: Chunks have to be non-empty
    fn spawn_world_entity_chunks(self: &Arc<Self>, player: Arc<Player>, chunks: Vec<Vector2<i32>>) {
        #[cfg(debug_assertions)]
        let inst = std::time::Instant::now();

        // Note: `chunks` originates from `Cylindrical::changed_chunks`, which is
        // already ordered from closest to farthest from center by the precompiled
        // cylindrical chunk view LUT. No re-sorting needed.

        let mut entity_receiver = self.level.receive_entity_chunks(chunks);
        let level = self.level.clone();
        let world = self.clone();

        player.clone().spawn_task(async move {
            'main: loop {
                let recv_result = tokio::select! {
                    () = player.client.await_close_interrupt() => {
                        debug!("Canceling player packet processing");
                        None
                    },
                    recv_result = entity_receiver.recv() => {
                        recv_result
                    }
                };

                let Some((chunk_weak, first_load)) = recv_result else {
                    break;
                };

                let Some(chunk) = chunk_weak.upgrade() else {
                    continue;
                };

                let position = Vector2::new(chunk.x, chunk.z);

                if !level.is_chunk_watched(&position) {
                    // No longer watched: don't make its entities live. Leave the
                    // serialized data untouched so the normal unload path persists
                    // it as-is (nothing went live, so there is nothing to save).
                    trace!(
                        "Received entity chunk {:?}, but it is no longer watched; leaving it for the unload path",
                        &position
                    );
                    continue 'main;
                }

                if first_load {
                    // First watcher: consume the serialized entities and make them
                    // live. The live entity list becomes the single source of
                    // truth, so the chunk's NBT is taken (cleared) to avoid keeping
                    // a duplicate copy that would be re-appended on the next unload
                    // and doubled on every reload.
                    let entity_nbts = std::mem::take(
                        &mut *chunk
                            .data
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner),
                    );
                    chunk.live.store(true, Relaxed);
                    let mut loaded = 0;
                    for entity_nbt in &entity_nbts {
                        let Some(root) =
                            load_entity_from_nbt(entity_nbt, Vector3::default(), &world)
                        else {
                            continue;
                        };
                        for entity in self_and_passengers(&root) {
                            match entity.get_mob() {
                                Some(mob) => mob.mob_init_data_tracker(),
                                None => entity.init_data_tracker(),
                            }

                            // Clear velocity so the client does not replay the drop
                            // animation; residual velocity from the original drop is
                            // stale data.
                            entity.get_entity().velocity.store(Vector3::default());

                            // UUID-dedupes if another watcher already loaded this entity.
                            // Tracker owns pairing (spawn packets + vehicle restore).
                            world.add_entity_silent(entity.clone());
                            player.try_restore_vehicle(&entity);
                            loaded += 1;
                        }
                    }
                    // Paper `EntitiesLoadEvent`: fired once per entity chunk, also when empty.
                    world.load_entities(position, loaded);
                } else {
                    // Already live for other watchers: pair this player now so
                    // spawn packets and vehicle restore do not wait on a tracker tick.
                    world
                        .entity_tracker
                        .update_player_chunks(&player, &world, &[position]);
                }
            }

            #[cfg(debug_assertions)]
            debug!("Chunks queued after {}ms", inst.elapsed().as_millis());
        });
    }

    /// Gets a `Player` by an entity id
    pub fn get_player_by_id(&self, id: i32) -> Option<Arc<Player>> {
        self.entity_index
            .player_by_id(&self.players.load_full(), id)
            .inspect(|_| entity_islands::check_reached(id))
    }

    /// Fires the event built by `event`, or returns `None` without building it when no plugin listens.
    pub fn plugin_event<E: Payload + 'static>(&self, event: impl FnOnce() -> E) -> Option<E> {
        let server = self.server.upgrade()?;
        if !server.plugin_manager.has_handlers::<E>() {
            return None;
        }
        let mut event = event();
        server.plugin_manager.fire_blocking(&server, &mut event);
        Some(event)
    }

    /// Fires a plugin event about one entity of this world, built only when a plugin listens
    /// and the entity is found.
    pub fn entity_event<E: Payload + 'static>(
        &self,
        entity_id: i32,
        event: impl FnOnce(Arc<dyn EntityBase>) -> E,
    ) -> Option<E> {
        let server = self.server.upgrade()?;
        if !server.plugin_manager.has_handlers::<E>() {
            return None;
        }
        let entity = self.get_entity_by_id(entity_id)?;
        let mut event = event(entity);
        server.plugin_manager.fire_blocking(&server, &mut event);
        Some(event)
    }

    /// Paper `Entity.setVisibleByDefault`: hides or shows the entity for every player that
    /// was not explicitly shown it.
    pub fn set_entity_visible_by_default(self: &Arc<Self>, entity: &Entity, visible: bool) {
        entity.visible_by_default.store(visible, Ordering::Relaxed);
        let Some(tracked) = self.entity_tracker.get_tracked_entity(entity.entity_id) else {
            return;
        };
        for player in self.players.load().iter() {
            if player.can_see_entity(entity) {
                tracked.update_player(player, self);
            } else {
                tracked.remove_player(player);
            }
        }
    }

    /// Bukkit `InventoryBlockStartEvent`, the parent of the furnace, brewing and campfire start
    /// events: fired after the specific one when the block actually starts working.
    pub fn fire_inventory_block_start(self: &Arc<Self>, block_pos: BlockPos) {
        self.plugin_event(|| {
            crate::plugin::api::events::block::inventory_block_start::InventoryBlockStartEvent::new(
                block_pos,
                self.clone(),
            )
        });
    }

    /// Whether a plugin cancelled the event, see [`Self::plugin_event`].
    pub fn cancelled_by_plugin<E: Payload + Cancellable + 'static>(
        &self,
        event: impl FnOnce() -> E,
    ) -> bool {
        self.plugin_event(event)
            .is_some_and(|event| event.cancelled())
    }

    /// Gets an entity by an entity id
    pub fn get_entity_by_id(&self, id: i32) -> Option<Arc<dyn EntityBase>> {
        if let Some(entity) = self.entity_index.by_id(&self.entities.load_full(), id) {
            entity_islands::check_reached(id);
            return Some(entity);
        }
        if let Some(player) = self
            .entity_index
            .player_by_id(&self.players.load_full(), id)
        {
            entity_islands::check_reached(id);
            return Some(player as Arc<dyn EntityBase>);
        }
        // Vanilla `ServerLevel.getEntityOrPart`: ender dragon parts carry the ids right after
        // their dragon's, so a player hitting a part reaches it.
        self.dragon_part_by_id(id)
    }

    fn dragon_part_by_id(&self, id: i32) -> Option<Arc<dyn EntityBase>> {
        for offset in 1..=8 {
            let Some(base) = self
                .entity_index
                .by_id(&self.entities.load_full(), id - offset)
            else {
                continue;
            };
            if let Some(dragon) =
                base.cast_any()
                    .downcast_ref::<crate::entity::boss::ender_dragon::EnderDragonEntity>()
            {
                return dragon.part_by_id(id);
            }
        }
        None
    }

    /// Gets a `Player` by a username
    pub fn get_player_by_name(&self, name: &str) -> Option<Arc<Player>> {
        for player in self.players.load().iter() {
            if player.gameprofile.name.eq_ignore_ascii_case(name) {
                return Some(player.clone());
            }
        }
        None
    }

    // Gets all entities at a Box
    pub fn get_all_at_box(&self, aabb: &BoundingBox) -> Vec<Arc<dyn EntityBase>> {
        self.entity_index
            .query(self.entities.load_full(), *aabb)
            .chain(
                self.entity_index
                    .query_players(self.players.load_full(), *aabb)
                    .map(|p| p as Arc<dyn EntityBase>),
            )
            .inspect(|entity| entity_islands::check_reached(entity.get_entity().entity_id))
            .collect()
    }

    // Gets all non Player entities at a Box
    pub fn get_entities_at_box(&self, aabb: &BoundingBox) -> Vec<Arc<dyn EntityBase>> {
        self.entity_index
            .query(self.entities.load_full(), *aabb)
            .inspect(|entity| entity_islands::check_reached(entity.get_entity().entity_id))
            .collect()
    }

    /// Non-player entities at a box whose type passes `matches`, in list order.
    pub fn get_entities_of_type_at_box(
        &self,
        aabb: &BoundingBox,
        matches: impl Fn(&'static EntityType) -> bool,
    ) -> Vec<Arc<dyn EntityBase>> {
        self.entity_index
            .query_types(self.entities.load_full(), *aabb, matches)
            .inspect(|entity| entity_islands::check_reached(entity.get_entity().entity_id))
            .collect()
    }

    // Gets all Player entities at a Box
    pub fn get_players_at_box(&self, aabb: &BoundingBox) -> Vec<Arc<Player>> {
        self.entity_index
            .query_players(self.players.load_full(), *aabb)
            .inspect(|player| entity_islands::check_reached(player.entity_id()))
            .collect()
    }

    /// Retrieves a player by their unique UUID.
    ///
    /// This function searches the world's active player list for a player with the specified UUID.
    /// If found, it returns an `Arc<Player>` reference to the player. Otherwise, it returns `None`.
    ///
    /// # Arguments
    ///
    /// * `id`: The UUID of the player to retrieve.
    ///
    /// # Returns
    ///
    /// An `Option<Arc<Player>>` containing the player if found, or `None` if not.
    pub fn get_player_by_uuid(&self, id: uuid::Uuid) -> Option<Arc<Player>> {
        self.entity_index
            .player_by_uuid(&self.players.load_full(), id)
            .inspect(|player| entity_islands::check_reached(player.entity_id()))
    }

    /// Retrieves an entity by their unique UUID.
    ///
    /// This function searches the world's entities for one with the specified UUID.
    /// If found, it returns an `Arc<dyn EntityBase>` reference to that entity. Otherwise, it returns `None`.
    ///
    /// # Arguments
    ///
    /// * `id`: The UUID of the entity to retrieve.
    ///
    /// # Returns
    ///
    /// An `Option<Arc<dyn EntityBase>>` containing the player if found, or `None` if not.
    pub fn get_entity_by_uuid(&self, id: uuid::Uuid) -> Option<Arc<dyn EntityBase>> {
        self.entity_index
            .by_uuid(&self.entities.load_full(), id)
            .inspect(|entity| entity_islands::check_reached(entity.get_entity().entity_id))
    }

    /// Gets a list of players whose location equals the given position in the world.
    ///
    /// It iterates through the players in the world and checks their location. If the player's location matches the
    /// given position, it will add this to a `Vec` which it later returns. If no
    /// player was found in that position, it will just return an empty `Vec`.
    ///
    /// # Arguments
    ///
    /// * `position`: The position the function will check.
    pub fn get_players_by_pos(&self, position: BlockPos) -> Vec<Arc<Player>> {
        self.players
            .load()
            .iter()
            .filter_map(|player| {
                let player_block_pos = player.get_entity().block_pos.load().0;
                (position.0.x == player_block_pos.x
                    && position.0.y == player_block_pos.y
                    && position.0.z == player_block_pos.z)
                    .then(|| Arc::clone(player))
            })
            .collect::<_>()
    }

    /// Gets the nearby players around a given world position.
    /// It "creates" a sphere and checks if whether players are inside
    /// and returns a `HashMap` where the UUID is the key and the `Player`
    /// object is the value.
    ///
    /// # Arguments
    /// * `pos`: The center of the sphere.
    /// * `radius`: The radius of the sphere. The higher the radius, the more area will be checked (in every direction).
    pub fn get_nearby_players(&self, pos: Vector3<f64>, radius: f64) -> Vec<Arc<Player>> {
        let radius_squared = radius.powi(2);

        self.players
            .load()
            .iter()
            .filter_map(|player| {
                let player_pos = player.get_entity().pos.load();
                (player_pos.squared_distance_to_vec(&pos) <= radius_squared).then(|| {
                    entity_islands::check_reached(player.entity_id());
                    player.clone()
                })
            })
            .collect()
    }

    pub fn get_nearby_entities(
        &self,
        pos: Vector3<f64>,
        radius: f64,
    ) -> HashMap<uuid::Uuid, Arc<dyn EntityBase>> {
        let radius_squared = radius.powi(2);

        self.entities
            .load()
            .iter()
            .filter_map(|entity| {
                let entity_pos = entity.get_entity().pos.load();
                (entity_pos.squared_distance_to_vec(&pos) <= radius_squared).then(|| {
                    entity_islands::check_reached(entity.get_entity().entity_id);
                    (entity.get_entity().entity_uuid, entity.clone())
                })
            })
            .collect()
    }

    /// Closest player that satisfies `predicate`. Unlike [`Self::get_closest_player`], a nearer
    /// player failing the predicate does not hide a farther one that passes it.
    pub fn get_nearest_player(
        &self,
        pos: Vector3<f64>,
        radius: f64,
        predicate: impl Fn(&Arc<Player>) -> bool,
    ) -> Option<Arc<Player>> {
        self.get_nearby_players(pos, radius)
            .into_iter()
            .filter(|player| predicate(player))
            .min_by(|a, b| {
                a.get_entity()
                    .pos
                    .load()
                    .squared_distance_to_vec(&pos)
                    .total_cmp(&b.get_entity().pos.load().squared_distance_to_vec(&pos))
            })
    }

    /// Closest entity that satisfies `predicate`. See [`Self::get_nearest_player`] for why this is
    /// not [`Self::get_closest_entity`] followed by a check.
    pub fn get_nearest_entity(
        &self,
        pos: Vector3<f64>,
        radius: f64,
        entity_types: Option<&[&'static EntityType]>,
        predicate: impl Fn(&Arc<dyn EntityBase>) -> bool,
    ) -> Option<Arc<dyn EntityBase>> {
        self.get_nearby_entities(pos, radius)
            .into_values()
            .filter(|entity| {
                entity_types.is_none_or(|types| types.contains(&entity.get_entity().entity_type))
                    && predicate(entity)
            })
            .min_by(|a, b| {
                a.get_entity()
                    .pos
                    .load()
                    .squared_distance_to_vec(&pos)
                    .total_cmp(&b.get_entity().pos.load().squared_distance_to_vec(&pos))
            })
    }

    pub fn get_closest_player(&self, pos: Vector3<f64>, radius: f64) -> Option<Arc<Player>> {
        self.get_nearest_player(pos, radius, |_| true)
    }

    /// Gets the closest entity to a position, with optional filtering by entity type.
    ///
    /// # Arguments
    ///
    /// * `pos` - The position to search around.
    /// * `radius` - The radius to search within.
    /// * `entity_types` - Optional array of entity types to filter by. If None, all entity types are included.
    ///
    /// # Returns
    ///
    /// The closest entity that matches the filter criteria, or None if no entities are found.
    pub fn get_closest_entity(
        &self,
        pos: Vector3<f64>,
        radius: f64,
        entity_types: Option<&[&'static EntityType]>,
    ) -> Option<Arc<dyn EntityBase>> {
        self.get_nearest_entity(pos, radius, entity_types, |_| true)
    }

    /// Adds entities to the provided [`Vec`] that satisfy a particular condition and are
    /// present in the provided [`BoundingBox`].
    ///
    /// # Arguments
    ///
    /// * `list`: The `Vec` to add to.
    /// * `max_list_capacity`: The maximum capacity of `list` for adding entities. If this limit is reached, no more
    ///   entities will be added to the list. If `list` already reaches this limit, nothing happens.
    /// * `bounding_box`: The bounding box to filter any added entities.
    /// * `predicate`: A predicate function, which has to be `true` for an entity to be added to the list.
    pub fn extend_entities_in_box_where(
        &self,
        list: &mut Vec<Arc<dyn EntityBase>>,
        max_list_capacity: usize,
        bounding_box: BoundingBox,
        predicate: impl Fn(&dyn EntityBase) -> bool,
    ) {
        if list.len() >= max_list_capacity {
            return;
        }
        for player in self
            .entity_index
            .query_players(self.players.load_full(), bounding_box)
        {
            if predicate(player.as_ref()) {
                entity_islands::check_reached(player.entity_id());
                list.push(player);
                if list.len() > max_list_capacity {
                    return;
                }
            }
        }
        for entity in self
            .entity_index
            .query(self.entities.load_full(), bounding_box)
        {
            if predicate(entity.as_ref()) {
                entity_islands::check_reached(entity.get_entity().entity_id);
                list.push(entity);
                if list.len() > max_list_capacity {
                    return;
                }
            }
        }
    }

    /// Adds entities to the provided [`Vec`] that satisfy a particular condition.
    ///
    /// # Arguments
    ///
    /// * `list`: The `Vec` to add to.
    /// * `max_list_capacity`: The maximum capacity of `list` for adding entities. If this limit is reached, no more
    ///   entities will be added to the list. If `list` already reaches this limit, nothing happens.
    /// * `predicate`: A predicate function, which has to be `true` for an entity to be added to the list.
    pub fn extend_entities_where(
        &self,
        list: &mut Vec<Arc<dyn EntityBase>>,
        max_list_capacity: usize,
        predicate: impl Fn(&dyn EntityBase) -> bool,
    ) {
        if list.len() >= max_list_capacity {
            return;
        }
        // Loop the players.
        for player in self.players.load().iter() {
            if !predicate(player.as_ref()) {
                continue;
            }
            entity_islands::check_reached(player.entity_id());
            // We add the player to the list.
            list.push(player.clone());
            // Check if the list is too big.
            if list.len() > max_list_capacity {
                return;
            }
        }
        // Same with entities.
        for entity in self.entities.load().iter() {
            if !predicate(entity.as_ref()) {
                continue;
            }
            entity_islands::check_reached(entity.get_entity().entity_id);
            list.push(entity.clone());
            if list.len() > max_list_capacity {
                return;
            }
            // Ender dragon parts stay out, like vanilla `ServerLevel.getEntities(typeTest, ...)`.
        }
    }

    /// Adds a player to the world and broadcasts a join message if enabled.
    ///
    /// This function takes a player's UUID and an `Arc<Player>` reference.
    /// It inserts the player into the world's `current_players` map using the UUID as the key.
    /// Additionally, it broadcasts a join message to all connected players in the world.
    ///
    /// # Arguments
    ///
    /// * `player`: An `Arc<Player>` reference to the player object.
    pub fn add_player(&self, player: &Arc<Player>) -> Result<(), String> {
        self.players.rcu(|current_list| {
            let mut new_list = (**current_list).clone();
            new_list.push(player.clone());
            new_list
        });
        self.update_sleeping_player_list();
        // Entity tracking starts in the spawn path, after the tab list reached viewers.
        Ok(())
    }

    /// Tab-list add entry for `player` from its stored state, as Java and Bedrock packets.
    pub(crate) fn with_player_list_entry<R>(
        player: &Player,
        f: impl FnOnce(&CPlayerInfoUpdate<'_>, &CPlayerList) -> R,
    ) -> R {
        let profile = &player.gameprofile;
        let properties = profile.properties.load();
        let actions = [
            PlayerAction::AddPlayer {
                name: &profile.name,
                properties: &properties,
            },
            PlayerAction::UpdateGameMode(VarInt(player.gamemode.load() as i32)),
            PlayerAction::UpdateListed(player.tab_list_listed.load(Ordering::Relaxed)),
            PlayerAction::UpdateLatency(VarInt(player.shown_latency())),
            PlayerAction::UpdateListOrder(VarInt(player.tab_list_order.load(Ordering::Relaxed))),
            PlayerAction::UpdateHat(player.is_hat_shown()),
        ];
        let entry = [pumpkin_protocol::java::client::play::Player {
            uuid: profile.id,
            actions: &actions,
        }];
        f(
            &CPlayerInfoUpdate::new(Self::TAB_LIST_ADD_FLAGS, &entry),
            &player.bedrock_player_list(),
        )
    }

    /// Publishes a player from another world. The tab list is server-wide, so everyone here
    /// has its entry already.
    pub fn add_arriving_player(&self, player: &Arc<Player>) {
        self.entity_tracker
            .add_entity(&(player.clone() as Arc<dyn EntityBase>), self);
    }

    /// Sends the centre chunk ahead of the teleport and records it as held.
    pub async fn send_center_chunk(&self, player: &Player) {
        let ClientPlatform::Java(java_client) = player.client.as_ref() else {
            return;
        };
        let center_chunk = player.get_entity().chunk_pos.load();
        let epoch = player.chunk_send_epoch.load(Ordering::Relaxed);
        let chunk = self
            .level
            .get_or_fetch_chunk(center_chunk, std::clone::Clone::clone)
            .await;
        // A cancelled `ChunkSend` keeps the chunk pending -> the batch path fires it again,
        // and parks it for a later retry if cancelled there too.
        if java_client
            .send_chunks(&[chunk])
            .await
            .sent
            .contains(&center_chunk)
        {
            let mut sender = player
                .chunk_sender
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // A world change resets the sender under this lock, after bumping the epoch,
            // so the chunk of the old world is not recorded in the new world's sender
            if player.chunk_send_epoch.load(Ordering::Relaxed) == epoch {
                sender.mark_sent_out_of_band(center_chunk);
                drop(sender);
                player.chunks_loaded_event(&[center_chunk]);
            }
        }
    }

    /// Must only be called after the player's own `CLogin` packet has been sent.
    pub fn pair_new_player_with_tracked_entities(&self, player: &Arc<Player>) {
        self.entity_tracker
            .pair_new_player_with_tracked_entities(player, self);
    }

    /// Removes a player from the world and broadcasts a disconnect message if enabled.
    ///
    /// This function removes a player from the world based on their `Player` reference.
    /// It performs the following actions:
    ///
    /// 1. Removes the player from the `current_players` map using their UUID.
    /// 2. Broadcasts a `CRemovePlayerInfo` packet to all connected players to inform them about the player leaving.
    /// 3. Removes the player's entity from the world using its entity ID.
    /// 4. Optionally sends a disconnect message to all other players notifying them about the player leaving.
    ///
    /// # Arguments
    ///
    /// * `player`: A reference to the `Player` object to be removed.
    /// * `fire_event`: A boolean flag indicating whether to fire a `PlayerLeaveEvent` event.
    ///
    /// # Notes
    ///
    /// - This function assumes `broadcast_packet_expect` and `remove_entity` are defined elsewhere.
    /// - The disconnect message sending is currently optional. Consider making it a configurable option.
    pub async fn remove_player(
        &self,
        player: &Arc<Player>,
        fire_event: bool,
    ) -> Option<Arc<Player>> {
        let mut removed_player: Option<Arc<Player>> = None;

        self.players.rcu(|current_list| {
            let mut new_list = (**current_list).clone();
            // Find the player before we filter them out
            let pos = new_list
                .iter()
                .position(|p| p.gameprofile.id == player.gameprofile.id);
            if let Some(pos) = pos {
                removed_player = Some(new_list.remove(pos));
            }
            new_list
        });
        if let Some(ref player) = removed_player {
            self.update_sleeping_player_list();
            self.entity_tracker
                .remove_entity(player.as_ref() as &dyn EntityBase, self);
            let uuid = player.gameprofile.id;
            let entity_id = player.entity_id();

            let bedrock_remove_player = CPlayerList {
                action: CPlayerList::ACTION_REMOVE,
                entries: vec![PlayerListEntry {
                    uuid,
                    entity_unique_id: VarLong(entity_id as i64),
                    username: player.gameprofile.name.clone(),
                    xuid: String::new(),
                    platform_chat_id: String::new(),
                    build_platform: BuildPlatform::Unknown,
                    skin: Skin::steve(),
                    is_teacher: false,
                    is_host: false,
                    is_sub_client: player.client.bedrock().is_some_and(|c| c.is_sub_client()),
                    player_color: [0, 0, 0, 0],
                }],
            };

            // A player who only changes worlds stays in the tab list.
            if fire_event {
                self.for_each_server_world(|world| {
                    world.broadcast_editioned(
                        &CRemovePlayerInfo::new(&[uuid]),
                        &bedrock_remove_player,
                    );
                });
            }

            self.broadcast_editioned(
                &CRemoveEntities::new(&[entity_id.into()]),
                &CRemoveActor::new(VarLong(entity_id as i64)),
            );

            if fire_event {
                let msg_comp = TextComponent::translate_cross(
                    translation::java::MULTIPLAYER_PLAYER_LEFT,
                    translation::bedrock::MULTIPLAYER_PLAYER_LEFT,
                    [TextComponent::text(player.gameprofile.name.clone())],
                )
                .color_named(NamedColor::Yellow);
                let mut event = PlayerLeaveEvent::new(player.clone(), msg_comp);

                if let Some(server) = self.server.upgrade() {
                    server.plugin_manager.fire(&server, &mut event).await;

                    if !event.cancelled {
                        for player in self.server_players() {
                            player.send_system_message(&event.leave_message);
                        }
                        info!("{}", event.leave_message.to_pretty_console());
                    }
                }
            }
        }
        removed_player
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn spawn_entity_non_save(&self, entity: Arc<dyn EntityBase>) {
        let _base_entity = entity.get_entity();
        self.entity_tracker.add_entity(&entity, self);
        self.spawn_state.load().add_entity(self, entity.as_ref());

        self.entities.rcu(|current_entities| {
            let mut new_entities = (**current_entities).clone();
            new_entities.push(entity.clone());
            new_entities
        });
        self.record_tick_spawn(entity.get_entity().entity_id);
        // Vanilla `EntityCallbacks.onTrackingStart`: a transmitting entity is a waypoint.
        if entity.get_player().is_none() && waypoints::is_transmitting(entity.as_ref()) {
            self.waypoints
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .track(entity.clone());
        }
        self.add_pending_riders(&entity);
        self.fire_entity_add_to_world(&entity);
    }

    /// This world's own `Arc`, looked up through the server.
    fn self_arc(&self) -> Option<Arc<Self>> {
        let server = self.server.upgrade()?;
        server
            .worlds
            .load()
            .iter()
            .find(|world| std::ptr::eq(world.as_ref(), self))
            .cloned()
    }

    /// Paper `EntityAddToWorldEvent`, once the entity is in the world's lists.
    fn fire_entity_add_to_world(&self, entity: &Arc<dyn EntityBase>) {
        self.plugin_event(|| {
            crate::plugin::api::events::entity::entity_add_to_world::EntityAddToWorldEvent {
                world: entity.get_entity().world.load_full(),
                entity: entity.clone(),
            }
        });
    }

    /// Paper `EntityRemoveFromWorldEvent`, once the entity is out of the world's lists.
    fn fire_entity_remove_from_world(&self, entity: &Arc<dyn EntityBase>) {
        self.plugin_event(|| {
            crate::plugin::api::events::entity::entity_remove_from_world::EntityRemoveFromWorldEvent {
                world: entity.get_entity().world.load_full(),
                entity: entity.clone(),
            }
        });
    }

    /// Records the sequential order of an entity spawned while an entity ticks.
    fn record_tick_spawn(&self, entity_id: i32) {
        if let Some(order) = order::next_entity_order() {
            self.tick_spawns
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((order, entity_id));
        }
    }

    /// Moves entities spawned by islands into sequential order, which is their next tick order.
    fn order_tick_spawns(&self) {
        let mut spawns = std::mem::take(
            &mut *self
                .tick_spawns
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        if spawns.len() < 2 {
            return;
        }
        spawns.sort_unstable();
        let rank: FxHashMap<i32, usize> = spawns
            .iter()
            .enumerate()
            .map(|(rank, (_, entity_id))| (*entity_id, rank))
            .collect();
        self.entities.rcu(|current_entities| {
            let (mut spawned, mut kept): (Vec<_>, Vec<_>) = current_entities
                .iter()
                .cloned()
                .partition(|entity| rank.contains_key(&entity.get_entity().entity_id));
            spawned.sort_by_key(|entity| rank[&entity.get_entity().entity_id]);
            kept.append(&mut spawned);
            kept
        });
    }

    /// Adds the riders a mob queued while being finalized (vanilla `addFreshEntityWithPassengers`).
    fn add_pending_riders(&self, vehicle: &Arc<dyn EntityBase>) {
        let Some(mob) = vehicle.get_mob() else {
            return;
        };
        if let Some(own_vehicle) = mob.get_mob_entity().take_pending_vehicle() {
            // Taken first so this mob mounts before the vehicle's other riders.
            let riders = own_vehicle
                .get_mob()
                .map(|vehicle| vehicle.get_mob_entity().take_pending_riders())
                .unwrap_or_default();
            // A jockey can mount a mob that is already in the world.
            if self
                .get_entity_by_id(own_vehicle.get_entity().entity_id)
                .is_none()
            {
                own_vehicle.init_data_tracker();
                self.add_entity_silent(own_vehicle.clone());
            }
            own_vehicle
                .get_entity()
                .add_passenger(own_vehicle.clone(), vehicle.clone());
            for rider in riders {
                rider.init_data_tracker();
                self.add_entity_silent(rider.clone());
                own_vehicle
                    .get_entity()
                    .add_passenger(own_vehicle.clone(), rider);
            }
        }
        for rider in mob.get_mob_entity().take_pending_riders() {
            rider.init_data_tracker();
            self.add_entity_silent(rider.clone());
            vehicle.get_entity().add_passenger(vehicle.clone(), rider);
        }
    }

    /// Returns `false` when a plugin cancels the [`EntitySpawnEvent`].
    ///
    /// [`EntitySpawnEvent`]: crate::plugin::api::events::entity::entity_spawn::EntitySpawnEvent
    pub fn spawn_entity(self: &Arc<Self>, entity: Arc<dyn EntityBase>) -> bool {
        let mut event = crate::plugin::api::events::entity::entity_spawn::EntitySpawnEvent::new(
            entity.clone(),
            self.clone(),
        );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        if event.cancelled {
            return false;
        }

        // Paper `Entity.setOrigin` on the first add to a world.
        let base = entity.get_entity();
        if base.origin.load().is_none() {
            base.origin.store(Some((base.pos.load(), self.uuid)));
        }

        entity.init_data_tracker();
        self.add_entity_silent(entity);
        true
    }

    /// Fires [`CreatureSpawnEvent`], then spawns the entity; `false` if either event is cancelled.
    ///
    /// [`CreatureSpawnEvent`]: crate::plugin::api::events::entity::creature_spawn::CreatureSpawnEvent
    pub fn spawn_creature(
        self: &Arc<Self>,
        entity: Arc<dyn EntityBase>,
        reason: crate::plugin::api::events::entity::creature_spawn::CreatureSpawnReason,
        player: Option<Arc<Player>>,
    ) -> bool {
        let mut event = crate::plugin::api::events::entity::creature_spawn::CreatureSpawnEvent::new(
            entity.clone(),
            self.clone(),
            reason,
            player,
        );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        if event.cancelled {
            return false;
        }
        self.spawn_entity(entity)
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn add_entity_silent(&self, entity: Arc<dyn EntityBase>) {
        let base_entity = entity.get_entity();

        // Guard against duplicate entities with the same UUID.
        // This can happen when chunk entity data is loaded while the entity
        // already exists in the world (e.g. another player is still tracking it).
        let already_exists = self
            .entities
            .load()
            .iter()
            .any(|e| e.get_entity().entity_uuid == base_entity.entity_uuid);
        if already_exists {
            return;
        }

        // The entity stays live-only: it is written to its chunk's saved data on
        // unload (see `save_entities_by_chunk`), never at spawn, so it can't be both live and
        // serialized at once (which would double it on the next reload).
        self.spawn_state.load().add_entity(self, entity.as_ref());
        self.entity_tracker.add_entity(&entity, self);

        self.entities.rcu(|current_entities| {
            let mut new_entities = (**current_entities).clone();
            new_entities.push(entity.clone());
            new_entities
        });
        self.record_tick_spawn(entity.get_entity().entity_id);
        // Vanilla `EntityCallbacks.onTrackingStart`: a transmitting entity is a waypoint.
        if entity.get_player().is_none() && waypoints::is_transmitting(entity.as_ref()) {
            self.waypoints
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .track(entity.clone());
        }
        self.add_pending_riders(&entity);
        self.fire_entity_add_to_world(&entity);
    }

    /// Fires a plugin event on this world's server, blocking until the handlers ran.
    /// Returns `true` when a plugin cancelled it. Free when nothing listens.
    pub fn fire_plugin_event<E>(&self, event: &mut E) -> bool
    where
        E: crate::plugin::api::events::Payload + crate::plugin::api::events::Cancellable + 'static,
    {
        if let Some(server) = self.server.upgrade()
            && server.plugin_manager.has_handlers::<E>()
        {
            server.plugin_manager.fire_blocking(&server, event);
            return event.cancelled();
        }
        false
    }

    /// Fires a plugin event that cannot be cancelled, blocking until the handlers ran.
    pub fn notify_plugins<E>(&self, event: &mut E)
    where
        E: crate::plugin::api::events::Payload + 'static,
    {
        if let Some(server) = self.server.upgrade()
            && server.plugin_manager.has_handlers::<E>()
        {
            server.plugin_manager.fire_blocking(&server, event);
        }
    }

    /// Bukkit `BlockFadeEvent` (melting ice and snow, dying coral, fire burning out).
    /// Returns `false` when a plugin cancelled the change.
    pub fn block_fade_allowed(&self, pos: &BlockPos) -> bool {
        let mut event = crate::plugin::api::events::block::block_fade::BlockFadeEvent {
            block_pos: *pos,
            block: self.get_block(pos),
            cancelled: false,
        };
        !self.fire_plugin_event(&mut event)
    }

    /// Paper `EntityRemoveEvent`: informs plugins that an entity left the world. The removal
    /// itself cannot be cancelled.
    fn fire_entity_remove(&self, entity: &dyn EntityBase, cause: &str) {
        let mut event = crate::plugin::api::events::entity::entity_remove::EntityRemoveEvent::new(
            entity.get_entity().entity_id,
            cause.to_string(),
        );
        self.fire_plugin_event(&mut event);
    }

    pub fn remove_entity(&self, entity: &dyn EntityBase) {
        // Entity::remove passes its base projection; retain the registered living owner.
        let registered = self.get_entity_by_id(entity.get_entity().entity_id);
        let entity = registered.as_deref().unwrap_or(entity);
        let base_entity = entity.get_entity();
        if base_entity
            .removal_reason
            .compare_exchange(None, Some(RemovalReason::Discarded))
            .is_err()
        {
            return;
        }
        base_entity.removed.store(true, Ordering::Release);
        let dead = entity
            .get_living_entity()
            .is_some_and(|living| living.dead.load(Ordering::Relaxed));
        self.fire_entity_remove(entity, if dead { "DEATH" } else { "DISCARD" });
        entity.drop_contents_on_removal();

        if let Some(vehicle) = base_entity.get_vehicle() {
            vehicle
                .get_entity()
                .remove_passenger_on_disconnect(base_entity.entity_id);
        }
        let passengers = base_entity
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for passenger in passengers {
            base_entity.remove_passenger(passenger.get_entity().entity_id);
        }

        self.spawn_state.load().remove_entity(self, entity);
        self.entity_tracker.remove_entity(entity, self);
        self.entities.rcu(|current_entities| {
            let mut new_entities = (**current_entities).clone();
            new_entities.retain(|e| e.get_entity().entity_uuid != base_entity.entity_uuid);
            new_entities
        });
        if let Some(mob) = entity.get_mob() {
            mob.get_mob_entity().finish_removal(mob);
        }
        if entity.get_player().is_none() {
            let mut scoreboard = self
                .scoreboard
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !scoreboard.is_empty() {
                scoreboard.entity_removed(self, &entity.get_scoreboard_name());
            }
        }
        if let Some(registered) = &registered {
            self.fire_entity_remove_from_world(registered);
        }
    }

    /// Vanilla `removeAfterChangingDimensions`: takes an entity out of this world for good
    /// because a copy of it went to another one. Nothing drops, and the passengers stay as
    /// they are (the caller moved them along).
    pub(crate) fn remove_entity_changed_dimension(&self, entity: &dyn EntityBase) {
        self.remove_entity_silently(entity, RemovalReason::ChangedDimension, "CHANGED_DIMENSION");
    }

    /// Takes an entity out of the world without drops because it lives on elsewhere: in another
    /// world, or in the data of the player it leaves with.
    pub(crate) fn remove_entity_silently(
        &self,
        entity: &dyn EntityBase,
        reason: RemovalReason,
        cause: &str,
    ) {
        let registered = self.get_entity_by_id(entity.get_entity().entity_id);
        let entity = registered.as_deref().unwrap_or(entity);
        let base_entity = entity.get_entity();
        if base_entity
            .removal_reason
            .compare_exchange(None, Some(reason))
            .is_err()
        {
            return;
        }
        base_entity.removed.store(true, Ordering::Release);
        self.fire_entity_remove(entity, cause);
        self.spawn_state.load().remove_entity(self, entity);
        self.entity_tracker.remove_entity(entity, self);
        self.entities.rcu(|current_entities| {
            let mut new_entities = (**current_entities).clone();
            new_entities.retain(|e| e.get_entity().entity_uuid != base_entity.entity_uuid);
            new_entities
        });
        if let Some(mob) = entity.get_mob() {
            mob.get_mob_entity().finish_removal(mob);
        }
        if let Some(registered) = &registered {
            self.fire_entity_remove_from_world(registered);
        }
    }

    pub async fn remove_entities_in_chunks(
        self: &Arc<Self>,
        chunks: impl IntoIterator<Item = impl std::borrow::Borrow<Vector2<i32>>>,
    ) {
        let chunks_set: FxHashSet<_> = chunks.into_iter().map(|c| *c.borrow()).collect();
        if chunks_set.is_empty() {
            return;
        }
        let mut entities_to_remove = Vec::new();
        // An online player's ender pearl keeps its own chunk loaded with a ticket.
        let held_by_owner = |entity: &dyn EntityBase| {
            entity
                .cast_any()
                .downcast_ref::<crate::entity::projectile::ender_pearl::EnderPearlEntity>()
                .is_some_and(
                    crate::entity::projectile::ender_pearl::EnderPearlEntity::has_online_owner,
                )
        };

        self.entities.rcu(|current_entities| {
            entities_to_remove.clear();
            let mut new_entities = (**current_entities).clone();
            new_entities.retain(|entity| {
                let pos = saved_chunk_pos(entity.as_ref());
                if chunks_set.contains(&pos) && !held_by_owner(entity.as_ref()) {
                    entities_to_remove.push(entity.clone());
                    false
                } else {
                    true
                }
            });
            new_entities
        });

        // Paper `EntitiesUnloadEvent`, before the entities are saved and removed.
        let mut unloading: FxHashMap<Vector2<i32>, usize> =
            chunks_set.iter().map(|pos| (*pos, 0)).collect();
        for entity in &entities_to_remove {
            if let Some(count) = unloading.get_mut(&saved_chunk_pos(entity.as_ref())) {
                *count += 1;
            }
        }
        for (pos, count) in unloading {
            self.unload_entities(pos, count);
        }

        self.save_entities_by_chunk(&entities_to_remove, chunks_set.iter().copied())
            .await;

        for entity in entities_to_remove {
            let base = entity.get_entity();
            if base
                .removal_reason
                .compare_exchange(None, Some(RemovalReason::UnloadedToChunk))
                .is_ok()
            {
                base.removed.store(true, Ordering::Release);
                self.fire_entity_remove(entity.as_ref(), "UNLOAD");
            }
            self.entity_tracker.remove_entity(entity.as_ref(), self);
            self.spawn_state.load().remove_entity(self, entity.as_ref());
            if let Some(mob) = entity.get_mob() {
                mob.get_mob_entity().finish_removal(mob);
            }
            self.fire_entity_remove_from_world(&entity);
        }

        for chunk_pos in &chunks_set {
            self.save_block_entities(*chunk_pos);
            if let Some((_, block_entities)) = self.block_entities.remove(chunk_pos) {
                for block_entity in block_entities.values() {
                    self.block_entity_components
                        .remove(&block_entity.get_position());
                    if let Some(custom) = block_entity
                        .as_any()
                        .downcast_ref::<crate::block::entities::custom::CustomBlockEntity>(
                    ) {
                        custom.unload();
                    }
                }
            }
        }
    }

    pub(crate) fn set_block_breaking(
        &self,
        from: &Entity,
        location: BlockPos,
        progress: BlockBreakingProgress,
    ) {
        let chunk_pos = location.chunk_position(); // pumpkin's BlockPos already has this method
        // Paper `BlockBreakProgressUpdateEvent`
        if let BlockBreakingProgress::Start { stage, .. }
        | BlockBreakingProgress::Update { stage, .. } = &progress
        {
            let stage = *stage;
            self.plugin_event(|| {
                crate::plugin::api::events::block::block_break_progress_update::BlockBreakProgressUpdateEvent {
                    block: location,
                    progress: (stage as f32 / 9.0).clamp(0.0, 1.0),
                    entity: self.get_entity_by_id(from.entity_id),
                }
            });
        }
        let (stage, bedrock_event) = match progress {
            BlockBreakingProgress::Start { stage, speed } => (
                stage,
                Some((
                    LevelEvent::BlockStartBreak,
                    bedrock_block_breaking_rate(speed),
                )),
            ),
            BlockBreakingProgress::Update { stage, speed } => (
                stage,
                speed.map(|speed| {
                    (
                        LevelEvent::BlockUpdateBreak,
                        bedrock_block_breaking_rate(speed),
                    )
                }),
            ),
            BlockBreakingProgress::Stop => (-1, Some((LevelEvent::BlockStopBreak, 0))),
        };
        let je_packet = CSetBlockDestroyStage::new(from.entity_id.into(), location, stage as i8);

        if let Some((event_id, data)) = bedrock_event {
            let be_packet = CLevelEvent {
                event_id: VarInt(event_id as i32),
                position: Vector3::new(
                    location.0.x as f32,
                    location.0.y as f32,
                    location.0.z as f32,
                ),
                data: VarInt(data),
            };

            if let Some(player) = self.get_player_by_uuid(from.entity_uuid)
                && let ClientPlatform::Bedrock(client) = player.client.as_ref()
                && let Ok(packet_data) = client.serialize_packet(&be_packet)
            {
                client.try_enqueue_packet(packet_data);
            }

            self.broadcast_to_chunk_except_editioned(
                chunk_pos,
                &[from.entity_uuid],
                &je_packet,
                &be_packet,
            );
        } else {
            self.broadcast_to_chunk_except(chunk_pos, &[from.entity_uuid], &je_packet);
        }
    }

    pub fn set_block_state(
        self: &Arc<Self>,
        position: &BlockPos,
        block_state_id: BlockStateId,
        flags: BlockFlags,
    ) -> BlockStateId {
        if !self.is_in_build_limit(*position) {
            return Block::AIR.default_state.id;
        }
        // A chunk that is not loaded took nothing: no callbacks, updates or lighting.
        let Some(replaced_block_state_id) =
            self.write_block_state_if(position, block_state_id, |_| true)
        else {
            return Block::AIR.default_state.id;
        };
        self.on_block_state_set(position, replaced_block_state_id, block_state_id, flags)
    }

    /// `set_block_state`, but only when `condition` accepts the current state. The check and
    /// the write are atomic, so a block another task placed in between is never overwritten.
    /// Returns the replaced state, or `None` when nothing was written.
    pub fn set_block_state_if(
        self: &Arc<Self>,
        position: &BlockPos,
        block_state_id: BlockStateId,
        flags: BlockFlags,
        condition: impl Fn(BlockStateId) -> bool,
    ) -> Option<BlockStateId> {
        if !self.is_in_build_limit(*position) {
            return None;
        }
        let replaced_block_state_id =
            self.write_block_state_if(position, block_state_id, condition)?;
        Some(self.on_block_state_set(position, replaced_block_state_id, block_state_id, flags))
    }

    /// Writes the state into the loaded chunk
    fn write_block_state_if(
        &self,
        position: &BlockPos,
        block_state_id: BlockStateId,
        condition: impl Fn(BlockStateId) -> bool,
    ) -> Option<BlockStateId> {
        let (chunk_coordinate, relative) = position.chunk_and_chunk_relative_position();
        self.level
            .read_chunk_sync(&chunk_coordinate, |chunk| {
                let replaced_block_state_id = chunk.set_block_absolute_y_if(
                    relative.x as usize,
                    relative.y,
                    relative.z as usize,
                    block_state_id,
                    &condition,
                )?;
                // Mark chunk dirty if it isn't already
                if replaced_block_state_id != block_state_id && !chunk.is_dirty() {
                    chunk.mark_dirty(true);
                }
                Some(replaced_block_state_id)
            })
            .flatten()
    }

    /// Everything `set_block_state` does after the chunk write: callbacks, neighbour updates,
    /// client sync, POI and lighting.
    fn update_poi(
        &self,
        position: &BlockPos,
        old_state_id: BlockStateId,
        new_state_id: BlockStateId,
    ) {
        let old = PoiType::from_state_id(old_state_id.as_u16());
        let new = PoiType::from_state_id(new_state_id.as_u16());
        if old == new {
            return;
        }
        let mut poi = self
            .portal_poi
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if old.is_some() {
            poi.remove(position);
        }
        if let Some(poi_type) = new {
            poi.add_poi(*position, poi_type);
        }
    }

    #[expect(clippy::too_many_lines)]
    fn on_block_state_set(
        self: &Arc<Self>,
        position: &BlockPos,
        replaced_block_state_id: BlockStateId,
        block_state_id: BlockStateId,
        flags: BlockFlags,
    ) -> BlockStateId {
        if !flags.contains(BlockFlags::FORCE_STATE) && replaced_block_state_id == block_state_id {
            return block_state_id;
        }

        let old_block = Block::from_state_id(replaced_block_state_id);
        let new_block = Block::from_state_id(block_state_id);
        let is_new_block = old_block != new_block;
        let block_moved = flags.contains(BlockFlags::MOVED);

        if is_new_block
            && old_block.default_state.block_entity_type != u16::MAX
            && old_block.default_state.block_entity_type
                != new_block.default_state.block_entity_type
            && let Some(entity) = self.get_block_entity(position)
        {
            self.remove_replaced_block_entity(entity, position, flags, replaced_block_state_id);
        } else if is_new_block
            && old_block.default_state.is_air()
            && let Some(entity) = self.get_block_entity(position)
        {
            // Left from a custom block that is no longer registered: its position loads as air,
            // and the data waits for the block to come back.
            self.remove_replaced_block_entity(entity, position, flags, replaced_block_state_id);
        } else if replaced_block_state_id != block_state_id
            && pumpkin_data::custom_block::is_custom_block(new_block.id)
            && let Some(entity) = self.get_block_entity(position)
            && let Some(custom) = entity
                .as_any()
                .downcast_ref::<crate::block::entities::custom::CustomBlockEntity>()
        {
            custom.state_changed(replaced_block_state_id);
        }

        // `newBlock instanceof BaseRailBlock`: rails also tell their neighbours about a new shape.
        let affects_neighbors = is_new_block
            || (replaced_block_state_id != block_state_id
                && new_block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_RAILS));
        if affects_neighbors && (flags.contains(BlockFlags::NOTIFY_NEIGHBORS) || block_moved) {
            self.block_registry.on_state_replaced(
                self,
                old_block,
                position,
                replaced_block_state_id,
                block_moved,
                flags,
            );
        }

        // Vanilla `LevelChunk.setBlockState`: when the removal side effects already put another
        // block here, the set ends (no `onPlace`, no block entity, and `Level.setBlock` returns
        // before its updates).
        if Block::from_state_id(self.get_block_state_id(position)) != new_block {
            let old_state = replaced_block_state_id.to_state();
            let new_state = block_state_id.to_state();
            if pumpkin_world::lighting::LightEngine::has_different_light_properties(
                old_state, new_state,
            ) {
                self.level
                    .light_engine
                    .update_lighting_at(&self.level, *position);
            }
            return replaced_block_state_id;
        }

        // Vanilla `LevelChunk.setBlockState` runs `onPlace` on every state change; the blocks
        // whose `onPlace` returns early for the same block skip the call here.
        let runs_on_place = is_new_block
            || (replaced_block_state_id != block_state_id
                && (self.block_registry.on_place_on_state_change(new_block)
                    || Self::is_liquid_block(new_block)));
        if !flags.contains(BlockFlags::SKIP_BLOCK_ADDED_CALLBACK) && runs_on_place {
            self.on_block_placed(
                position,
                new_block,
                block_state_id,
                replaced_block_state_id,
                block_moved,
            );
        } else if flags.contains(BlockFlags::SKIP_BLOCK_ADDED_CALLBACK)
            && is_new_block
            && new_block.default_state.block_entity_type != u16::MAX
            && self.get_block_entity(position).is_none()
            && let Some(entity) =
                crate::block::entities::create_block_entity_for_state(block_state_id, *position)
        {
            self.add_block_entity(entity);
        }

        // Level.java setBlock
        if self.get_block_state_id(position) == block_state_id {
            if flags.contains(BlockFlags::NOTIFY_LISTENERS) {
                self.send_block_updated(position, replaced_block_state_id, block_state_id);
            }

            if flags.contains(BlockFlags::NOTIFY_NEIGHBORS) {
                self.update_neighbors_at(position, old_block, None);
                if block_state_id.has_analog_output_signal() {
                    self.update_neighbour_for_output_signal(position, new_block);
                }
            }

            // Vanilla `Level.setBlock`: only `UPDATE_KNOWN_SHAPE` skips the shape updates;
            // blocks moved by pistons get them too (a wall fan on a moving slime pops).
            if !flags.contains(BlockFlags::UPDATE_KNOWN_SHAPE) {
                let mut neighbour_update_flags = flags;
                neighbour_update_flags.remove(BlockFlags::NOTIFY_NEIGHBORS);
                neighbour_update_flags.remove(BlockFlags::SKIP_DROPS);
                self.block_registry.prepare(
                    self,
                    position,
                    old_block,
                    replaced_block_state_id,
                    neighbour_update_flags,
                );
                self.block_registry
                    .update_neighbors(self, position, neighbour_update_flags);
                self.block_registry.prepare(
                    self,
                    position,
                    new_block,
                    block_state_id,
                    neighbour_update_flags,
                );
            }

            self.update_poi(position, replaced_block_state_id, block_state_id);
        }

        let old_state = replaced_block_state_id.to_state();
        let new_state = block_state_id.to_state();
        if pumpkin_world::lighting::LightEngine::has_different_light_properties(
            old_state, new_state,
        ) {
            self.level
                .light_engine
                .update_lighting_at(&self.level, *position);
        }

        replaced_block_state_id
    }

    /// Vanilla `LiquidBlock` (water and lava), whose `onPlace` schedules the fluid tick on
    /// every state change.
    fn is_liquid_block(block: &Block) -> bool {
        block == &Block::WATER || block == &Block::LAVA
    }

    /// Runs the placed callbacks for a block and its fluid, like vanilla `BlockState.onPlace`.
    pub(crate) fn on_block_placed(
        self: &Arc<Self>,
        position: &BlockPos,
        new_block: &Block,
        block_state_id: BlockStateId,
        replaced_block_state_id: BlockStateId,
        moved: bool,
    ) {
        let block_changed = Block::from_state_id(replaced_block_state_id) != new_block;
        if block_changed || self.block_registry.on_place_on_state_change(new_block) {
            self.block_registry.on_placed(
                self,
                new_block,
                block_state_id,
                position,
                replaced_block_state_id,
                moved,
            );
        }
        if !block_changed && !Self::is_liquid_block(new_block) {
            return;
        }
        let new_fluid = self.get_fluid(position);
        self.block_registry.on_placed_fluid(
            self,
            new_fluid,
            block_state_id,
            position,
            replaced_block_state_id,
            moved,
        );
    }

    #[expect(clippy::too_many_lines)]
    pub fn break_block(
        self: &Arc<Self>,
        position: &BlockPos,
        cause: Option<&Arc<Player>>,
        flags: BlockFlags,
    ) -> Option<BlockStateId> {
        if let Some(player) = cause
            && self.is_in_spawn_protection(player, position)
        {
            player.send_spawn_protection_message(position);
            return None;
        }

        let (broken_block, broken_block_state) = self.get_block_and_state(position);
        if broken_block_state.is_air() {
            return None;
        }

        // Vanilla `Level.destroyBlock` and `ServerPlayerGameMode.destroyBlock` set with flag 3.
        let mut flags = flags | BlockFlags::NOTIFY_ALL;
        if flags.contains(BlockFlags::SKIP_DROPS)
            && cause.is_some_and(|p| p.gamemode.load() == pumpkin_util::GameMode::Creative)
            && self
                .get_block_entity(position)
                .is_some_and(|entity| entity.drops_for_creative_player())
        {
            flags.remove(BlockFlags::SKIP_DROPS);
        }

        let mut event = BlockBreakEvent::new(
            cause.cloned(),
            broken_block,
            *position,
            0,
            !flags.contains(BlockFlags::SKIP_DROPS),
        );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        if event.cancelled {
            return None;
        }

        if event.drop {
            flags.remove(BlockFlags::SKIP_DROPS);
        } else {
            flags.insert(BlockFlags::SKIP_DROPS);
        }

        // Paper `BlockDestroyEvent`: a block destroyed without a player (pistons, entities,
        // physics, `/setblock destroy`)
        let play_effect = if cause.is_none()
            && let Some(event) = self.plugin_event(|| {
                crate::plugin::api::events::block::block_destroy::BlockDestroyEvent {
                    block: *position,
                    will_drop: !flags.contains(BlockFlags::SKIP_DROPS),
                    play_effect: true,
                    cancelled: false,
                }
            }) {
            if event.cancelled {
                return None;
            }
            if event.will_drop {
                flags.remove(BlockFlags::SKIP_DROPS);
            } else {
                flags.insert(BlockFlags::SKIP_DROPS);
            }
            event.play_effect
        } else {
            true
        };

        if broken_block == &Block::CREAKING_HEART {
            crate::block::entities::creaking_heart::CreakingHeartBlockEntity::player_will_destroy(
                self,
                position,
                broken_block_state.id,
                cause.map(|player| &**player),
            );
        }
        crate::block::blocks::beehive::BeehiveBlock::player_will_destroy(
            self,
            position,
            broken_block,
            broken_block_state,
            cause,
        );
        let broken_block_state =
            crate::block::blocks::decorated_pot::DecoratedPotBlock::player_will_destroy(
                self,
                position,
                broken_block,
                broken_block_state,
                cause,
            );

        if let Some(player) = cause
            && let Some(server) = self.server.upgrade()
            && let Some(behaviour) = self.block_registry.get_pumpkin_block(broken_block.id)
        {
            behaviour.player_will_destroy(crate::block::BrokenArgs {
                block: broken_block,
                player,
                position,
                server: &server,
                world: self,
                state: broken_block_state,
            });
        }

        let tool = cause.map(|player| player.inventory().held_item());
        if !flags.contains(BlockFlags::SKIP_DROPS) {
            let params = crate::world::loot::LootContextParameters {
                world: Some(self),
                tool: tool.clone().filter(|item| !item.is_empty()),
                block_state: Some(broken_block_state),
                position: Some(position.to_f64()),
                killed_by_player: Some(cause.is_some()),
                ..Default::default()
            };
            crate::block::drop_loot(self, broken_block, position, true, &params);
        }

        // Level.destroyBlock: the fluid's legacy block, air when empty
        let new_state_id = Fluid::fluid_state_of(self.get_block_state_id(position))
            .1
            .block_state_id;

        let block_entity = cause
            .filter(|player| player.gamemode.load() != pumpkin_util::GameMode::Creative)
            .filter(|_| broken_block_state.block_entity_type != u16::MAX)
            .and_then(|player| {
                self.get_block_entity(position)
                    .map(|entity| (player, entity))
            });
        let broken_state_id = self.set_block_state(position, new_state_id, flags);
        // Vanilla `Block.playerWillDestroy` / `Level.destroyBlock`: the break is heard
        if broken_state_id != new_state_id {
            self.emit_game_event_on_block(
                cause.map(|player| player.as_ref() as &dyn crate::entity::EntityBase),
                pumpkin_data::game_event::GameEvent::BlockDestroy,
                position.to_centered_f64(),
                broken_block_state,
            );
        }
        if let Some((player, entity)) = block_entity
            && let Some(tool) = tool
        {
            entity.on_player_destroyed(self, broken_state_id, player, &tool);
        }
        if play_effect {
            self.broadcast_destroy_block_particles(position, broken_state_id, new_state_id, cause);
        }

        Some(broken_state_id)
    }

    /// Vanilla `Block.spawnDestroyParticles`: a straw bed no player broke goes without the sound.
    fn destroy_block_event(block: &Block, by_player: bool) -> WorldEvent {
        if block == &Block::STRAW_BED && !by_player {
            WorldEvent::ParticlesDestroyBlock
        } else {
            WorldEvent::ParticlesAndSoundDestroyBlock
        }
    }

    pub(crate) fn broadcast_destroy_block_particles(
        &self,
        position: &BlockPos,
        broken_state_id: BlockStateId,
        new_state_id: BlockStateId,
        cause: Option<&Arc<Player>>,
    ) {
        let broken_block = Block::from_state_id(broken_state_id);
        if !broken_block.is_air() && broken_state_id != new_state_id {
            let je_packet = CWorldEvent::new(
                Self::destroy_block_event(broken_block, cause.is_some()) as i32,
                *position,
                broken_state_id.as_u16().into(),
                false,
            );
            let be_packet = CLevelEvent {
                event_id: VarInt(LevelEvent::ParticlesDestroyBlock as i32),
                position: position.to_centered_f64().to_f32_lossy(),
                data: VarInt(pumpkin_data::block_remap::bedrock_runtime_id(broken_state_id) as i32),
            };
            let chunk_pos = position.chunk_position();
            if broken_state_id.is_custom() {
                // Custom states: the breaker's client did not predict this break (the server
                // drove the dig), and plays resource pack sounds the server sends.
                crate::block::custom::play_custom_block_sound(
                    self,
                    broken_state_id,
                    position,
                    crate::block::custom::SoundKind::Break,
                );
                self.broadcast_to_chunk_editioned(chunk_pos, &je_packet, &be_packet);
            } else if let Some(player) = cause {
                // Java predicts its own break effect; Bedrock needs the server event.
                if let ClientPlatform::Bedrock(client) = player.client.as_ref() {
                    client.try_enqueue_client_packet(&be_packet);
                }
                self.broadcast_to_chunk_except_editioned(
                    chunk_pos,
                    &[player.get_entity().entity_uuid],
                    &je_packet,
                    &be_packet,
                );
            } else {
                self.broadcast_to_chunk_editioned(chunk_pos, &je_packet, &be_packet);
            }
        }
    }

    #[must_use]
    pub fn get_block_drops(
        self: &Arc<Self>,
        position: &BlockPos,
        tool: Option<ItemStack>,
        entity: Option<&dyn EntityBase>,
    ) -> Vec<ItemStack> {
        let (block, state) = self.get_block_and_state(position);
        if state.is_air() {
            return Vec::new();
        }
        if state.tool_required()
            && !tool
                .as_ref()
                .is_some_and(|stack| stack.is_correct_for_drops(block))
        {
            return Vec::new();
        }
        let Some(loot_table) = block.loot_table.and_then(|key| self.get_loot_table(key)) else {
            return Vec::new();
        };
        // Vanilla `getRandomItems(params)`: the table's random sequence rolls.
        let seed = 0;
        let params = crate::world::loot::LootContextParameters {
            world: Some(self),
            tool: Some(tool.unwrap_or_else(|| ItemStack::EMPTY.clone())),
            block_state: Some(state),
            position: Some(position.to_f64()),
            this_entity: entity,
            block_entity: self.get_block_entity(position),
            ..Default::default()
        };
        crate::world::loot::generate_loot_from_handle(&loot_table, seed, &params)
    }

    pub fn break_block_naturally(
        self: &Arc<Self>,
        position: &BlockPos,
        tool: Option<ItemStack>,
        trigger_effect: bool,
        mut flags: BlockFlags,
    ) -> bool {
        let (broken_block, broken_block_state) = self.get_block_and_state(position);
        if broken_block_state.is_air() {
            return false;
        }

        let can_harvest = !broken_block_state.tool_required()
            || tool
                .as_ref()
                .is_none_or(|stack| stack.is_correct_for_drops(broken_block));

        if !flags.contains(BlockFlags::SKIP_DROPS) && can_harvest {
            let params = crate::world::loot::LootContextParameters {
                world: Some(self),
                tool: tool.filter(|item| !item.is_empty()),
                block_state: Some(broken_block_state),
                position: Some(position.to_f64()),
                ..Default::default()
            };
            crate::block::drop_loot(self, broken_block, position, true, &params);
        }

        flags.insert(BlockFlags::SKIP_DROPS);
        // Level.destroyBlock: the fluid's legacy block, air when empty
        let new_state_id = Fluid::fluid_state_of(self.get_block_state_id(position))
            .1
            .block_state_id;

        let broken_state_id = self.set_block_state(position, new_state_id, flags);
        let broken_block = Block::from_state_id(broken_state_id);
        if trigger_effect && !broken_block.is_air() && broken_state_id != new_state_id {
            let je_packet = CWorldEvent::new(
                Self::destroy_block_event(broken_block, false) as i32,
                *position,
                broken_state_id.as_u16().into(),
                false,
            );
            let be_packet = CLevelEvent {
                event_id: VarInt(LevelEvent::ParticlesDestroyBlock as i32),
                position: position.to_centered_f64().to_f32_lossy(),
                data: VarInt(pumpkin_data::block_remap::bedrock_runtime_id(broken_state_id) as i32),
            };
            self.broadcast_to_chunk_editioned(position.chunk_position(), &je_packet, &be_packet);
        }

        broken_state_id != new_state_id || !broken_block.is_air()
    }

    #[must_use]
    pub const fn environment_attributes(&self) -> EnvironmentAttributes<'_> {
        EnvironmentAttributes::new(self)
    }

    #[must_use]
    pub fn get_sky_darken(&self) -> i32 {
        let sky_light_level = self.environment_attributes().get_dimension_value_f32(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplaySkyLightLevel,
        );
        (15.0 - sky_light_level).clamp(0.0, 15.0) as i32
    }

    #[must_use]
    pub fn is_bright_outside(&self) -> bool {
        !self.dimension.has_fixed_time && self.get_sky_darken() < 4
    }

    /// Paper `Block.tick()`: runs the block's scheduled tick now (vanilla `BlockState.tick`).
    pub fn tick_block_now(self: &Arc<Self>, pos: &BlockPos) {
        let block = self.get_block(pos);
        if let Some(pumpkin_block) = self.block_registry.get_pumpkin_block(block.id) {
            pumpkin_block.on_scheduled_tick(OnScheduledTickArgs {
                world: self,
                block,
                position: pos,
            });
        }
    }

    /// Paper `Block.randomTick()`: runs the block's random tick now (vanilla
    /// `BlockState.randomTick`).
    pub fn random_tick_block_now(self: &Arc<Self>, pos: &BlockPos) {
        let block = self.get_block(pos);
        if let Some(pumpkin_block) = self.block_registry.get_pumpkin_block(block.id) {
            pumpkin_block.random_tick(RandomTickArgs {
                world: self,
                block,
                position: pos,
            });
        }
    }

    /// Paper `World.getSpawnLimit`: the mob cap of `category` (its `max` unless changed).
    #[must_use]
    pub fn spawn_limit(&self, category: &pumpkin_data::entity::MobCategory) -> i32 {
        self.spawn_limits
            .get(category.id)
            .map(|limit| limit.load(std::sync::atomic::Ordering::Relaxed))
            .filter(|limit| *limit >= 0)
            .unwrap_or(category.max)
    }

    /// Paper `World.getTicksPerSpawns`: how often (in game ticks) natural spawning tries the
    /// category, 0 meaning never. Vanilla: every tick, persistent categories (creatures) every 400.
    #[must_use]
    pub fn ticks_per_spawn(&self, category: &pumpkin_data::entity::MobCategory) -> u32 {
        self.ticks_per_spawn
            .get(category.id)
            .map(|ticks| ticks.load(std::sync::atomic::Ordering::Relaxed))
            .and_then(|ticks| u32::try_from(ticks).ok())
            .unwrap_or(if category.is_persistent { 400 } else { 1 })
    }

    /// Paper `World.setTicksPerSpawns`; `None` goes back to vanilla's schedule.
    pub fn set_ticks_per_spawn(
        &self,
        category: &pumpkin_data::entity::MobCategory,
        ticks: Option<u32>,
    ) {
        if let Some(slot) = self.ticks_per_spawn.get(category.id) {
            slot.store(
                ticks.map_or(-1, i64::from),
                std::sync::atomic::Ordering::Relaxed,
            );
        }
    }

    /// Whether natural spawning tries `category` on this game tick ([`Self::ticks_per_spawn`]).
    #[must_use]
    pub fn spawns_category_this_tick(&self, category: &pumpkin_data::entity::MobCategory) -> bool {
        let ticks = self.ticks_per_spawn(category);
        ticks != 0 && self.get_world_age() % i64::from(ticks) == 0
    }

    /// Paper `World.setSpawnLimit`; `None` goes back to the category's `max`.
    pub fn set_spawn_limit(
        &self,
        category: &pumpkin_data::entity::MobCategory,
        limit: Option<i32>,
    ) {
        if let Some(slot) = self.spawn_limits.get(category.id) {
            slot.store(
                limit.map_or(-1, |limit| limit.max(0)),
                std::sync::atomic::Ordering::Relaxed,
            );
        }
    }

    /// Paper `Block.fluidTick()`: runs the fluid's scheduled tick now (vanilla `FluidState.tick`).
    pub fn fluid_tick_now(self: &Arc<Self>, pos: &BlockPos) {
        let fluid = self.get_fluid(pos);
        if let Some(pumpkin_fluid) = self.block_registry.get_pumpkin_fluid(fluid.id) {
            pumpkin_fluid.on_scheduled_tick(self, fluid, pos);
        }
    }

    /// Paper `Block.canPlace(data)`: vanilla `BlockState.canSurvive` for `state_id` at `pos`.
    #[must_use]
    pub fn can_block_survive(self: &Arc<Self>, pos: &BlockPos, state_id: u16) -> bool {
        let state =
            pumpkin_data::BlockState::from_id(pumpkin_data::BlockStateId::new_or_air(state_id));
        let block = Block::from_state_id(state.id);
        let server = self.server.upgrade();
        self.block_registry.can_place_at(
            server.as_deref(),
            Some(self),
            self.as_ref(),
            None,
            block,
            state,
            pos,
            None,
            None,
        )
    }

    #[must_use]
    pub fn is_dark_outside(&self) -> bool {
        !self.dimension.has_fixed_time && !self.is_bright_outside()
    }

    /// Checks if daylight burns undead monsters (`EnvironmentAttributes.MONSTERS_BURN`).
    #[must_use]
    pub fn monsters_burn(&self, pos: &BlockPos) -> bool {
        self.environment_attributes().get_value_bool(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplayMonstersBurn,
            pos,
        )
    }

    /// Checks if water evaporates here (`EnvironmentAttributes.WATER_EVAPORATES`).
    #[must_use]
    pub fn water_evaporates(&self, pos: &BlockPos) -> bool {
        self.environment_attributes().get_value_bool(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplayWaterEvaporates,
            pos,
        )
    }

    /// Checks if bees should stay inside beehives/nests (`EnvironmentAttributes.BEES_STAY_IN_HIVE`).
    #[must_use]
    pub fn bees_stay_in_hive(&self, pos: &BlockPos) -> bool {
        self.environment_attributes().get_value_bool(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplayBeesStayInHive,
            pos,
        )
    }

    /// Checks if a creaking heart is active (`EnvironmentAttributes.CREAKING_ACTIVE`).
    #[must_use]
    pub fn creaking_active(&self, pos: &BlockPos) -> bool {
        self.environment_attributes().get_value_bool(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplayCreakingActive,
            pos,
        )
    }

    /// Checks if an eyeblossom flower should be open (`EnvironmentAttributes.EYEBLOSSOM_OPEN`).
    #[must_use]
    pub fn eyeblossom_open(&self, pos: &BlockPos) -> Option<bool> {
        self.environment_attributes().get_value_tri_state(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplayEyeblossomOpen,
            pos,
        )
    }

    #[must_use]
    pub fn get_effective_sky_brightness(&self, pos: &BlockPos) -> i32 {
        self.effective_sky_brightness_from(self.get_sky_light_level(pos))
    }

    fn effective_sky_brightness_from(&self, sky_light: u8) -> i32 {
        i32::from(sky_light) - self.get_sky_darken()
    }

    #[must_use]
    pub fn get_sun_angle(&self, pos: &BlockPos) -> f32 {
        let sun_angle_deg = self.environment_attributes().get_value_f32(
            pumpkin_data::environment_attribute::EnvironmentAttribute::VisualSunAngle,
            pos,
        );
        sun_angle_deg * (std::f32::consts::PI / 180.0)
    }

    #[must_use]
    pub fn get_moon_phase(&self) -> MoonPhase {
        self.environment_attributes()
            .get_dimension_value_moon_phase()
    }

    #[must_use]
    pub fn get_moon_brightness(&self, pos: &BlockPos) -> f32 {
        let moon_phase = self.environment_attributes().get_value_moon_phase(pos);
        MOON_BRIGHTNESS_PER_PHASE[usize::from(moon_phase.index())]
    }

    #[must_use]
    pub fn can_pillager_patrol_spawn(&self, pos: &BlockPos) -> bool {
        self.environment_attributes().get_value_bool(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplayCanPillagerPatrolSpawn,
            pos,
        )
    }

    #[must_use]
    pub fn surface_slime_spawn_chance(&self, pos: &BlockPos) -> f32 {
        self.environment_attributes().get_value_f32(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplaySurfaceSlimeSpawnChance,
            pos,
        )
    }

    #[must_use]
    pub fn villager_activity(&self, pos: &BlockPos, baby: bool) -> Activity {
        self.environment_attributes().get_value_activity(baby, pos)
    }

    pub fn get_raw_brightness(&self, pos: &BlockPos, sky_darken: u8) -> u8 {
        let sky_light = self.get_sky_light_level(pos).saturating_sub(sky_darken);
        let block_light = self.get_block_light_level(pos).unwrap_or(0);
        sky_light.max(block_light)
    }

    pub fn get_max_local_raw_brightness(&self, pos: &BlockPos) -> u8 {
        self.get_raw_brightness(pos, self.get_sky_darken() as u8)
    }

    /// local brightness through the dimension curve.
    #[must_use]
    pub fn get_light_level_dependent_magic_value(&self, pos: &BlockPos) -> f32 {
        self.light_level_dependent_magic_value_with_sky(pos, self.get_sky_light_level(pos))
    }

    #[must_use]
    pub fn get_pathfinding_cost_from_light_levels(&self, pos: &BlockPos) -> f32 {
        self.get_light_level_dependent_magic_value(pos) - 0.5
    }

    /// [`Self::get_light_level_dependent_magic_value`] for a sky light the caller already read.
    #[must_use]
    pub fn light_level_dependent_magic_value_with_sky(&self, pos: &BlockPos, sky_light: u8) -> f32 {
        let sky_light = sky_light.saturating_sub(self.get_sky_darken() as u8);
        let block_light = self.get_block_light_level(pos).unwrap_or(0);
        brightness::light_level_curve(sky_light.max(block_light), self.dimension.ambient_light)
    }

    pub fn get_block_light_level(&self, position: &BlockPos) -> Option<u8> {
        self.level
            .light_engine
            .get_block_light_level(&self.level, position)
    }

    pub fn get_sky_light_level(&self, position: &BlockPos) -> u8 {
        self.level
            .light_engine
            .get_sky_light_level(&self.level, position)
    }

    #[must_use]
    pub fn can_see_sky(&self, position: &BlockPos) -> bool {
        self.is_within_build_height(position)
            && self.get_sky_light_level(position) >= MAX_LIGHT_LEVEL
    }

    /// [`Self::can_see_sky`] for a sky light the caller already read.
    #[must_use]
    pub const fn can_see_sky_with_light(&self, position: &BlockPos, sky_light: u8) -> bool {
        self.is_within_build_height(position) && sky_light >= MAX_LIGHT_LEVEL
    }

    const fn is_within_build_height(&self, position: &BlockPos) -> bool {
        position.0.y >= self.dimension.min_y
            && position.0.y < self.dimension.min_y + self.dimension.height
    }

    pub fn set_block_light_level(&self, position: &BlockPos, light_level: u8) {
        let _ = self
            .level
            .light_engine
            .set_block_light_level(&self.level, position, light_level);
    }

    pub fn set_sky_light_level(&self, position: &BlockPos, light_level: u8) {
        let _ = self
            .level
            .light_engine
            .set_sky_light_level(&self.level, position, light_level);
    }

    /// Vanilla `LevelReader.getBiome`: the biome the chunk stores for the block; in an unloaded
    /// chunk the biome source's, through the `BiomeManager` zoom.
    pub fn get_biome(&self, position: &BlockPos) -> &'static Biome {
        let loaded = self
            .level
            .read_chunk_sync(&position.chunk_position(), |chunk| {
                chunk.section.get_biome_absolute_y(
                    (position.0.x & 15) as usize,
                    position.0.y,
                    (position.0.z & 15) as usize,
                )
            })
            .flatten();
        loaded.map_or_else(
            || {
                self.level.uncached_noise_biome(get_biome_blend(
                    i16::try_from(self.min_y).unwrap_or(i16::MIN),
                    u16::try_from(self.dimension.height).unwrap_or(u16::MAX),
                    pumpkin_world::biome::hash_seed(self.level.seed.0),
                    position.0.x,
                    position.0.y,
                    position.0.z,
                ))
            },
            |id| Biome::from_id(id).unwrap_or(&Biome::PLAINS),
        )
    }

    pub fn schedule_block_tick(
        &self,
        block: &Block,
        block_pos: BlockPos,
        delay: impl Into<i32>,
        priority: TickPriority,
    ) {
        self.level
            .schedule_block_tick(block, block_pos, delay, priority);
    }

    pub fn schedule_fluid_tick(
        &self,
        fluid: &'static Fluid,
        block_pos: BlockPos,
        delay: impl Into<i32>,
        priority: TickPriority,
    ) {
        self.level
            .schedule_fluid_tick(fluid, block_pos, delay, priority);
    }

    /// Vanilla `LevelTicks.willTickThisTick`: a block tick is due this tick and still has to run.
    /// [`Self::is_block_tick_scheduled`] no longer reports such a tick.
    pub fn will_block_tick_this_tick(&self, block_pos: &BlockPos, block: &Block) -> bool {
        self.block_ticks_to_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&(*block_pos, block.id))
    }

    /// Vanilla `LevelTicks.copyAreaFrom`: schedules the block ticks waiting between `min` and
    /// `max` (both inside) in `source` here too, moved by `offset`.
    pub fn copy_block_ticks_from(
        &self,
        source: &Self,
        min: &BlockPos,
        max: &BlockPos,
        offset: Vector3<i32>,
    ) {
        let inside = |pos: &BlockPos| {
            (min.0.x..=max.0.x).contains(&pos.0.x)
                && (min.0.y..=max.0.y).contains(&pos.0.y)
                && (min.0.z..=max.0.z).contains(&pos.0.z)
        };
        let mut ticks = Vec::new();
        for chunk_x in (min.0.x >> 4)..=(max.0.x >> 4) {
            for chunk_z in (min.0.z >> 4)..=(max.0.z >> 4) {
                let chunk_ticks = source
                    .level
                    .read_chunk_sync(&Vector2::new(chunk_x, chunk_z), |chunk| {
                        chunk.block_ticks.to_vec()
                    });
                ticks.extend(
                    chunk_ticks
                        .into_iter()
                        .flatten()
                        .filter(|tick| inside(&tick.position)),
                );
            }
        }
        for tick in ticks {
            self.schedule_block_tick(
                tick.value,
                BlockPos(tick.position.0 + offset),
                tick.delay,
                tick.priority,
            );
        }
    }

    pub fn is_block_tick_scheduled(&self, block_pos: &BlockPos, block: &Block) -> bool {
        self.level.is_block_tick_scheduled(block_pos, block)
    }

    pub fn is_fluid_tick_scheduled(&self, block_pos: &BlockPos, fluid: &Fluid) -> bool {
        self.level.is_fluid_tick_scheduled(block_pos, fluid)
    }

    /// Close container screens for all players who have a container open at the given block position.
    pub fn close_container_screens_at(&self, position: &BlockPos) {
        let players = self.players.load();
        for player in players.iter() {
            if player.open_container_pos.load() == Some(*position) {
                player.close_handled_screen();
            }
        }
    }

    pub(crate) fn fire_item_spawn_event(&self, entity: &Entity, stack: &ItemStack) -> bool {
        let mut item_event = crate::plugin::api::events::entity::item_spawn::ItemSpawnEvent::new(
            entity.entity_id,
            entity.pos.load(),
            stack.item.registry_key.to_string(),
        );
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut item_event);
        }
        !item_event.cancelled
    }

    pub fn drop_stack(self: &Arc<Self>, pos: &BlockPos, stack: ItemStack) {
        if stack.is_empty() {
            return;
        }

        let half_height = f64::from(EntityType::ITEM.dimension[1]) / 2.0;
        // Note (RNG source, FORK_TODO): vanilla `popResource` rolls from `level.random`; not seed-reproducible.
        let spawn_pos = {
            let mut r = rand::rng();
            Vector3::new(
                f64::from(pos.0.x) + 0.5 + r.random_range(-0.25..0.25),
                f64::from(pos.0.y) + 0.5 + r.random_range(-0.25..0.25) - half_height,
                f64::from(pos.0.z) + 0.5 + r.random_range(-0.25..0.25),
            )
        };

        let entity = Entity::new(self.clone(), spawn_pos, &EntityType::ITEM);
        if !self.fire_item_spawn_event(&entity, &stack) {
            return;
        }

        let item_entity = Arc::new(ItemEntity::new(entity, stack));
        self.spawn_entity(item_entity);
    }

    pub fn drop_stack_from_face(
        self: &Arc<Self>,
        pos: &BlockPos,
        face: BlockDirection,
        stack: ItemStack,
    ) {
        if stack.is_empty() {
            return;
        }

        let offset = face.to_offset();
        let step_x = offset.x;
        let step_y = offset.y;
        let step_z = offset.z;

        let half_width = f64::from(EntityType::ITEM.dimension[0]) / 2.0;
        let half_height = f64::from(EntityType::ITEM.dimension[1]) / 2.0;

        let (spawn_pos, velocity) = {
            let mut r = rand::rng();
            let x = f64::from(pos.0.x)
                + 0.5
                + if step_x == 0 {
                    r.random_range(-0.25..0.25)
                } else {
                    f64::from(step_x) * (0.5 + half_width)
                };
            let y = f64::from(pos.0.y)
                + 0.5
                + if step_y == 0 {
                    r.random_range(-0.25..0.25)
                } else {
                    f64::from(step_y) * (0.5 + half_height)
                }
                - half_height;
            let z = f64::from(pos.0.z)
                + 0.5
                + if step_z == 0 {
                    r.random_range(-0.25..0.25)
                } else {
                    f64::from(step_z) * (0.5 + half_width)
                };

            let delta_x = if step_x == 0 {
                r.random_range(-0.1..0.1)
            } else {
                f64::from(step_x) * 0.1
            };
            let delta_y = if step_y == 0 {
                r.random_range(0.0..0.1)
            } else {
                f64::from(step_y) * 0.1 + 0.1
            };
            let delta_z = if step_z == 0 {
                r.random_range(-0.1..0.1)
            } else {
                f64::from(step_z) * 0.1
            };

            (
                Vector3::new(x, y, z),
                Vector3::new(delta_x, delta_y, delta_z),
            )
        };

        let entity = Entity::new(self.clone(), spawn_pos, &EntityType::ITEM);
        if !self.fire_item_spawn_event(&entity, &stack) {
            return;
        }

        let item_entity = Arc::new(ItemEntity::new_with_velocity(entity, stack, velocity, 10));
        self.spawn_entity(item_entity);
    }

    pub fn strike_lightning(self: &Arc<Self>, pos: Vector3<f64>, effect_only: bool) {
        use pumpkin_data::entity::EntityType;
        use uuid::Uuid;
        let server_ref = self.server.upgrade();
        if let Some(server_ref) = server_ref {
            let mut event =
                crate::plugin::api::events::world::lightning_strike::LightningStrikeEvent::new(
                    pos,
                    effect_only,
                );
            server_ref
                .plugin_manager
                .fire_blocking(&server_ref, &mut event);
            if event.cancelled {
                return;
            }
        }

        let lightning = crate::entity::r#type::from_type(
            &EntityType::LIGHTNING_BOLT,
            pos,
            self,
            Uuid::new_v4(),
        );

        if let Some(bolt) = lightning
            .cast_any()
            .downcast_ref::<crate::entity::lightning::LightningBoltEntity>()
        {
            bolt.set_visual_only(effect_only);
        }

        self.spawn_entity(lightning);
    }

    /* ItemScatterer.java */
    pub fn scatter_inventory(
        self: &Arc<Self>,
        position: &BlockPos,
        inventory: &Arc<dyn Inventory>,
    ) {
        for i in 0..inventory.size() {
            self.scatter_stack(
                f64::from(position.0.x),
                f64::from(position.0.y),
                f64::from(position.0.z),
                inventory.remove_stack(i),
            );
        }
    }
    pub fn scatter_stack(self: &Arc<Self>, x: f64, y: f64, z: f64, mut stack: ItemStack) {
        const TRIANGULAR_DEVIATION: f64 = 0.114_850_001_711_398_36;

        const XZ_MODE: f64 = 0.0;
        const Y_MODE: f64 = 0.2;

        let width = f64::from(EntityType::ITEM.dimension[0]);
        let half_width = width / 2.0;
        let spawn_area = 1.0 - width;

        let mut rng = Xoroshiro::from_seed(get_seed());

        // Vanilla uses the unseeded level random; a fresh unseeded one is equivalent.
        let x = rng.next_f64().mul_add(spawn_area, x.floor()) + half_width;
        let y = rng.next_f64().mul_add(spawn_area, y.floor());
        let z = rng.next_f64().mul_add(spawn_area, z.floor()) + half_width;

        while !stack.is_empty() {
            let item = stack.split((rng.next_bounded_i32(21) + 10) as u8);
            let velocity = Vector3::new(
                rng.next_triangular(XZ_MODE, TRIANGULAR_DEVIATION),
                rng.next_triangular(Y_MODE, TRIANGULAR_DEVIATION),
                rng.next_triangular(XZ_MODE, TRIANGULAR_DEVIATION),
            );

            let entity = Entity::new(self.clone(), Vector3::new(x, y, z), &EntityType::ITEM);
            // Vanilla `Containers.dropItemStack` leaves the pickup delay at 0.
            let entity = Arc::new(ItemEntity::new_with_velocity(entity, item, velocity, 0));
            self.spawn_entity(entity);
        }
    }
    /* End ItemScatterer.java */

    pub fn sync_world_event(&self, world_event: WorldEvent, position: BlockPos, data: i32) {
        let chunk_pos = position.chunk_position();
        self.broadcast_to_chunk(
            chunk_pos,
            &CWorldEvent::new(world_event as i32, position, data, false),
        );
    }

    /// Vanilla `levelEvent(player, ..)`: everyone but `except`, whose client predicted it.
    pub fn sync_world_event_except(
        &self,
        except: Option<&Player>,
        world_event: WorldEvent,
        position: BlockPos,
        data: i32,
    ) {
        let packet = CWorldEvent::new(world_event as i32, position, data, false);
        let chunk_pos = position.chunk_position();
        match except {
            Some(player) => self.broadcast_to_chunk_except(
                chunk_pos,
                &[player.get_entity().entity_uuid],
                &packet,
            ),
            None => self.broadcast_to_chunk(chunk_pos, &packet),
        }
    }

    /// Vanilla `ServerLevel.globalLevelEvent`. With `global_sound_events`, every player on the
    /// server hears it: players in this world at most 32 blocks away towards the event, others at
    /// their own position. Otherwise it is a plain `levelEvent` within 64 blocks.
    pub fn sync_global_world_event(&self, world_event: WorldEvent, position: BlockPos, data: i32) {
        let center = position.to_centered_f64();
        if !self.level_info.load().game_rules.global_sound_events {
            let origin = position.to_f64();
            let packet = CWorldEvent::new(world_event as i32, position, data, false);
            let players = self.players.load();
            Self::broadcast_java_players(
                &packet,
                players.iter().filter(|player| {
                    player
                        .get_entity()
                        .pos
                        .load()
                        .squared_distance_to_vec(&origin)
                        < 64.0 * 64.0
                }),
            );
            return;
        }
        let Some(server) = self.server.upgrade() else {
            return;
        };
        for player in server.get_all_players() {
            let player_pos = player.get_entity().pos.load();
            let pos = if std::ptr::eq(Arc::as_ptr(&player.world()), self) {
                if player_pos.squared_distance_to_vec(&center) < 32.0 * 32.0 {
                    center
                } else {
                    player_pos + (center - player_pos).normalize() * 32.0
                }
            } else {
                player_pos
            };
            let packet = CWorldEvent::new(world_event as i32, BlockPos::floored_v(pos), data, true);
            Self::broadcast_java_players(&packet, std::iter::once(&player));
        }
    }

    pub fn set_block_destroy_stage(&self, entity_id: i32, location: BlockPos, stage: i8) {
        let chunk_pos = location.chunk_position();
        let packet = CSetBlockDestroyStage::new(entity_id.into(), location, stage);
        self.broadcast_to_chunk(chunk_pos, &packet);
    }
    #[must_use]
    pub fn is_valid(dest: BlockPos) -> bool {
        Self::is_valid_horizontally(dest) && Self::is_valid_vertically(dest.0.y)
    }
    #[must_use]
    pub fn is_valid_horizontally(dest: BlockPos) -> bool {
        // Note: 30_000_000 is not valid, but -30_000_000 is.
        (-30_000_000..30_000_000).contains(&dest.0.x)
            && (-30_000_000..30_000_000).contains(&dest.0.z)
    }
    #[must_use]
    pub fn is_valid_vertically(y: i32) -> bool {
        // Note: 20_000_000 is not valid, but -20_000_000 is.
        (-20_000_000..20_000_000).contains(&y)
    }
    #[must_use]
    pub fn is_in_build_limit(&self, dest: BlockPos) -> bool {
        self.is_in_height_limit(dest.0.y) && Self::is_valid_horizontally(dest)
    }
    #[must_use]
    pub fn is_in_height_limit(&self, y: i32) -> bool {
        (self.get_bottom_y()..=self.get_top_y()).contains(&y)
    }
    pub const fn get_bottom_y(&self) -> i32 {
        self.dimension.min_y
    }
    pub const fn get_top_y(&self) -> i32 {
        self.dimension.min_y + self.dimension.height - 1
    }
    /// Gets a `Block` from the block registry. Returns `Block::AIR` if the block was not found.
    pub fn get_block(&self, position: &BlockPos) -> &'static Block {
        self.get_block_state_id_if_loaded(position)
            .map_or(&Block::AIR, Block::from_state_id)
    }

    #[must_use]
    pub fn get_block_state_id_if_loaded(&self, position: &BlockPos) -> Option<BlockStateId> {
        if !self.is_in_build_limit(*position) {
            return None;
        }

        let (chunk_coordinate, relative) = position.chunk_and_chunk_relative_position();
        self.level.read_chunk_sync(&chunk_coordinate, |chunk| {
            chunk
                .section
                .get_block_absolute_y(relative.x as usize, relative.y, relative.z as usize)
        })?
    }

    #[must_use]
    pub fn get_block_state_if_loaded(&self, position: &BlockPos) -> Option<&'static BlockState> {
        self.get_block_state_id_if_loaded(position)
            .map(BlockState::from_id)
    }

    #[must_use]
    pub fn is_loaded(&self, position: &BlockPos) -> bool {
        self.get_block_state_id_if_loaded(position).is_some()
    }

    /// Whether every chunk touching the block rectangle is loaded.
    #[must_use]
    pub fn has_chunks_at(&self, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
        (x0 >> 4..=x1 >> 4).all(|chunk_x| {
            (z0 >> 4..=z1 >> 4)
                .all(|chunk_z| self.level.is_chunk_loaded(&Vector2::new(chunk_x, chunk_z)))
        })
    }

    /// Whether `pos` lies in a piece of a generated structure from the `structures` tag.
    #[must_use]
    pub fn has_structure_piece_at(
        &self,
        pos: BlockPos,
        structures: &pumpkin_data::tag::Tag,
    ) -> bool {
        let wanted: Vec<_> = structures
            .values()
            .iter()
            .filter_map(|name| pumpkin_data::structures::StructureKeys::from_name(name))
            .collect();
        self.level
            .world_gen
            .load()
            .has_structure_piece_at(pos, &wanted)
    }

    /// A random living player in this world.
    #[must_use]
    pub fn get_random_player(&self) -> Option<Arc<Player>> {
        let players: Vec<_> = self
            .players
            .load()
            .iter()
            .filter(|player| player.living_entity.entity.is_alive())
            .cloned()
            .collect();
        players.choose(&mut rng()).cloned()
    }

    pub fn get_fluid(&self, position: &BlockPos) -> &'static pumpkin_data::fluid::Fluid {
        let id = self.get_block_state_id(position);
        Fluid::of_block_state(id)
    }

    pub fn get_block_and_fluid(
        &self,
        position: &BlockPos,
    ) -> (
        &'static pumpkin_data::Block,
        &'static pumpkin_data::fluid::Fluid,
    ) {
        let id = self.get_block_state_id(position);
        (id.to_block(), Fluid::of_block_state(id))
    }

    pub fn get_fluid_and_fluid_state(&self, position: &BlockPos) -> (&'static Fluid, FluidState) {
        Fluid::fluid_state_of(self.get_block_state_id(position))
    }

    /// Vanilla `FluidState.isSourceOfType` for a tag.
    pub fn is_fluid_source_of(
        &self,
        position: &BlockPos,
        tag: &'static pumpkin_data::tag::Tag,
    ) -> bool {
        use pumpkin_data::tag::Taggable;
        let (fluid, state) = self.get_fluid_and_fluid_state(position);
        state.is_source && fluid.has_tag(tag)
    }

    /// Vanilla `LevelEvent.playParticlesAndSoundDestroyBlock`: a silent entity breaks the block
    /// without the sound.
    pub fn play_destroy_block_effects(&self, entity: &Entity, pos: BlockPos, state: BlockStateId) {
        let event = if entity.is_silent() {
            WorldEvent::ParticlesDestroyBlock
        } else {
            WorldEvent::ParticlesAndSoundDestroyBlock
        };
        self.sync_world_event(event, pos, i32::from(state.as_u16()));
    }

    /// Whether the fluid at `position` is in `tag`, with a source counting as the still fluid.
    pub fn fluid_state_has_tag(
        &self,
        position: &BlockPos,
        tag: &'static pumpkin_data::tag::Tag,
    ) -> bool {
        use pumpkin_data::tag::Taggable;
        self.get_fluid_type(position).0.has_tag(tag)
    }

    /// The vanilla `FluidState` at `position`: its fluid (the still one for a source) and state.
    pub fn get_fluid_type(&self, position: &BlockPos) -> (&'static Fluid, FluidState) {
        let (fluid, state) = self.get_fluid_and_fluid_state(position);
        let fluid = if !state.is_source {
            fluid
        } else if fluid.matches_type(&Fluid::WATER) {
            &Fluid::WATER
        } else if fluid.matches_type(&Fluid::LAVA) {
            &Fluid::LAVA
        } else {
            fluid
        };
        (fluid, state)
    }

    /// `FluidState#getHeight` includes the full block when the same fluid is above.
    /// Keep `state.height` as the own height used by flow-velocity calculations.
    pub fn get_fluid_height(&self, position: &BlockPos, fluid: &Fluid, state: &FluidState) -> f32 {
        if state.is_empty {
            0.0
        } else if fluid.matches_type(self.get_fluid(&position.up())) {
            1.0
        } else {
            state.height
        }
    }

    pub fn get_block_state_id(&self, position: &BlockPos) -> BlockStateId {
        self.get_block_state_id_if_loaded(position)
            .unwrap_or(Block::AIR.default_state.id)
    }

    /// Gets the `BlockState` from the block registry. Returns Air if the block state was not found.
    pub fn get_block_state(&self, position: &BlockPos) -> &'static BlockState {
        let id = self.get_block_state_id(position);
        BlockState::from_id(id)
    }

    /// Gets the Block + Block state from the Block Registry, Returns Air if the Block state has not been found
    pub fn get_block_and_state(
        &self,
        position: &BlockPos,
    ) -> (&'static Block, &'static BlockState) {
        let id = self.get_block_state_id(position);
        BlockState::from_id_with_block(id)
    }

    /// Gets the Block + state id from the Block Registry, Returns Air if the Block state has not been found
    pub fn get_block_and_state_id(&self, position: &BlockPos) -> (&'static Block, BlockStateId) {
        let id = self.get_block_state_id(position);
        (Block::from_state_id(id), id)
    }

    /// Updates neighboring blocks of a block with a specified source block
    pub fn update_neighbors_at(
        self: &Arc<Self>,
        block_pos: &BlockPos,
        source_block: &Block,
        except: Option<BlockDirection>,
    ) {
        neighbor_updater::update_neighbors_at(self, block_pos, source_block, except);
    }

    /// Updates neighboring blocks of a block
    pub fn update_neighbors(
        self: &Arc<Self>,
        block_pos: &BlockPos,
        except: Option<BlockDirection>,
    ) {
        let source_block = self.get_block(block_pos);
        self.update_neighbors_at(block_pos, source_block, except);
    }

    pub fn update_neighbor(self: &Arc<Self>, neighbor_block_pos: &BlockPos, source_block: &Block) {
        neighbor_updater::update_neighbor(self, neighbor_block_pos, source_block);
    }

    fn execute_neighbor_update(
        self: &Arc<Self>,
        position: &BlockPos,
        source_position: &BlockPos,
        source_block: &Block,
        include_fluid: bool,
    ) {
        let (block, fluid) = if include_fluid {
            let (block, fluid) = self.get_block_and_fluid(position);
            (block, Some(fluid))
        } else {
            (self.get_block(position), None)
        };
        let frozen = crate::block::frozen_states::is_frozen_at(self, position);

        // Runs on every neighbor update, so the event (and the world lookup it needs) is only
        // built while a plugin listens.
        if let Some(server) = self.server.upgrade()
            && server
                .plugin_manager
                .has_handlers::<crate::plugin::api::events::block::block_physics::BlockPhysicsEvent>()
            && let Some(world) = self.arc_self()
        {
            let mut event = crate::plugin::api::events::block::block_physics::BlockPhysicsEvent::new(
                world,
                *position,
                *source_position,
            );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }

        if !frozen && let Some(pumpkin_block) = self.block_registry.get_pumpkin_block(block.id) {
            pumpkin_block.on_neighbor_update(OnNeighborUpdateArgs {
                world: self,
                block,
                position,
                source_block,
                notify: false,
            });
        }

        if let Some(fluid) = fluid
            && let Some(pumpkin_fluid) = self.block_registry.get_pumpkin_fluid(fluid.id)
        {
            pumpkin_fluid.on_neighbor_update(self, fluid, position, false);
        }
    }

    /// Vanilla `ServerLevel.updateNeighboursOnBlockSet`, after a command placed a block.
    pub fn update_neighbours_on_block_set(
        self: &Arc<Self>,
        pos: &BlockPos,
        old_state_id: BlockStateId,
    ) {
        let new_state_id = self.get_block_state_id(pos);
        let new_block = Block::from_state_id(new_state_id);
        let old_block = Block::from_state_id(old_state_id);
        if old_block != new_block {
            self.block_registry.on_state_replaced(
                self,
                old_block,
                pos,
                old_state_id,
                false,
                BlockFlags::NOTIFY_ALL,
            );
        }
        self.update_neighbors_at(pos, new_block, None);
        if new_state_id.has_analog_output_signal() {
            self.update_neighbour_for_output_signal(pos, new_block);
        }
    }

    pub fn update_neighbour_for_output_signal(
        self: &Arc<Self>,
        pos: &BlockPos,
        changed_block: &Block,
    ) {
        for direction in BlockDirection::horizontal() {
            let mut relative_pos = pos.offset(direction.to_offset());
            if self.is_loaded(&relative_pos) {
                let state = self.get_block_state(&relative_pos);
                if state.id.to_block() == &Block::COMPARATOR {
                    self.update_neighbor(&relative_pos, changed_block);
                } else if state.is_solid_block() {
                    relative_pos = relative_pos.offset(direction.to_offset());
                    if self.is_loaded(&relative_pos) {
                        let second_state = self.get_block_state(&relative_pos);
                        if second_state.id.to_block() == &Block::COMPARATOR {
                            self.update_neighbor(&relative_pos, changed_block);
                        }
                    }
                }
            }
        }
    }

    /// Sends output-signal updates for block entities changed this tick, in list order.
    fn flush_comparator_updates(self: &Arc<Self>, block_entities: &[Arc<dyn BlockEntity>]) {
        for be in block_entities {
            // Vanilla `BlockEntity.setChanged` -> `Level.updateNeighbourForOutputSignal`.
            if !be.is_comparator_dirty() {
                continue;
            }
            be.clear_comparator_dirty();
            let pos = be.get_position();
            // The list is a snapshot, so the chunk may be gone by now.
            if let Some(state_id) = self.get_block_state_id_if_loaded(&pos) {
                self.update_neighbour_for_output_signal(&pos, state_id.to_block());
            }
        }
    }

    pub fn update_from_neighbor_shapes(
        self: &Arc<Self>,
        state_id: BlockStateId,
        pos: &BlockPos,
    ) -> BlockStateId {
        let mut current_state_id = state_id;
        for direction in BlockDirection::all() {
            let block = Block::from_state_id(current_state_id);
            let neighbor_pos = pos.offset(direction.to_offset());
            let neighbor_state_id = self.get_block_state_id(&neighbor_pos);
            current_state_id = self.block_registry.get_state_for_neighbor_update(
                self,
                block,
                current_state_id,
                pos,
                direction,
                &neighbor_pos,
                neighbor_state_id,
            );
        }
        current_state_id
    }

    /// Loads custom NBT into the block entity at `pos` while preserving its `id` and coordinates.
    /// Returns `None` if no block entity exists at `pos`, or `Some(changed)` indicating whether
    /// the serialized block-entity fields changed.
    pub fn load_block_entity_nbt(
        self: &Arc<Self>,
        pos: BlockPos,
        tag: &NbtCompound,
    ) -> Option<bool> {
        let existing = self.get_block_entity(&pos)?;
        let before = self.block_entity_data_nbt(existing.as_ref());

        let mut load_nbt = tag.clone();
        load_nbt.put_string("id", existing.resource_location().to_string());
        load_nbt.put_int("x", pos.0.x);
        load_nbt.put_int("y", pos.0.y);
        load_nbt.put_int("z", pos.0.z);
        let reloaded = crate::block::entities::block_entity_from_nbt(&load_nbt)?;

        self.load_block_entity_components(reloaded.as_ref(), &load_nbt);
        let after = self.block_entity_data_nbt(reloaded.as_ref());
        let changed = before != after;

        reloaded.set_world(Arc::downgrade(self));
        self.add_block_entity(reloaded.clone());
        let full_nbt = self.saved_block_entity_nbt(reloaded.as_ref());
        self.add_block_entity_nbt(pos, &full_nbt);

        reloaded.on_nbt_loaded(self, Some(existing.as_ref()));
        let current_state_id = self.get_block_state_id(&pos);
        self.send_block_updated(&pos, current_state_id, current_state_id);
        if current_state_id.has_analog_output_signal() {
            self.update_neighbour_for_output_signal(&pos, Block::from_state_id(current_state_id));
        }

        Some(changed)
    }

    /// Mirrors `BlockInput.place(level, pos, update)`.
    pub fn place_block_input(
        self: &Arc<Self>,
        pos: &BlockPos,
        input: &crate::command::argument_types::block::BlockInput,
        flags: BlockFlags,
    ) -> bool {
        let mut state_id = if flags.contains(BlockFlags::UPDATE_KNOWN_SHAPE) {
            input.state_id
        } else {
            let shaped = self.update_from_neighbor_shapes(input.state_id, pos);
            if pumpkin_data::block_properties::is_air(shaped) {
                input.state_id
            } else {
                shaped
            }
        };
        state_id = input.overwrite_defined_properties(state_id);

        let replaced_state_id = self.set_block_state(pos, state_id, flags);
        let nbt_affected = input
            .nbt
            .as_ref()
            .is_some_and(|tag| self.load_block_entity_nbt(*pos, tag) == Some(true));

        replaced_state_id != state_id || nbt_affected
    }

    pub fn replace_with_state_for_neighbor_update(
        self: &Arc<Self>,
        block_pos: &BlockPos,
        direction: BlockDirection,
        flags: BlockFlags,
    ) {
        neighbor_updater::update_shape(self, block_pos, direction, flags);
    }

    fn execute_shape_update(
        self: &Arc<Self>,
        block_pos: &BlockPos,
        direction: BlockDirection,
        neighbor_pos: &BlockPos,
        neighbor_state_id: BlockStateId,
        flags: BlockFlags,
    ) {
        let (block, block_state_id) = self.get_block_and_state_id(block_pos);

        if flags.contains(BlockFlags::SKIP_REDSTONE_WIRE_STATE_REPLACEMENT)
            && *block == Block::REDSTONE_WIRE
        {
            return;
        }

        let new_state_id = self.block_registry.get_state_for_neighbor_update(
            self,
            block,
            block_state_id,
            block_pos,
            direction,
            neighbor_pos,
            neighbor_state_id,
        );

        if new_state_id != block_state_id {
            if is_air(new_state_id) {
                // Vanilla `updateOrDestroy` -> `destroyBlock`, which sets with flag 3.
                let mut break_flags = flags | BlockFlags::NOTIFY_ALL;
                break_flags.remove(BlockFlags::MOVED);
                self.break_block(block_pos, None, break_flags);
            } else {
                self.set_block_state(block_pos, new_state_id, flags);
            }
        }
    }

    /// Returns whether monsters can be spawned in the world
    pub fn should_spawn_monsters(&self) -> bool {
        let level_data = self.level_info.load();
        level_data.game_rules.spawn_mobs
            && level_data.game_rules.spawn_monsters
            && level_data.difficulty != Difficulty::Peaceful
    }

    /// The saved NBT of the block entity at the position, if any.
    pub fn get_block_entity_nbt(&self, block_pos: &BlockPos) -> Option<NbtCompound> {
        self.get_block_entity(block_pos)
            .map(|be| self.full_block_entity_nbt(be.as_ref()))
    }

    /// Like [`Self::get_block_entity_nbt`], for a caller already inside `read_chunk_sync`
    /// of the chunk holding `block_pos`. Reading that chunk again could deadlock.
    pub fn get_block_entity_nbt_in_chunk(
        &self,
        chunk: &ChunkData,
        block_pos: &BlockPos,
    ) -> Option<NbtCompound> {
        if let Some(nbt) = self
            .block_entities
            .get(&block_pos.chunk_position())
            .and_then(|m| {
                m.get(block_pos)
                    .map(|be| self.full_block_entity_nbt(be.as_ref()))
            })
        {
            return Some(nbt);
        }
        chunk
            .pending_block_entities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(block_pos)
            .cloned()
    }

    /// This world's own `Arc`, for code that only holds `&World` (plugin events carry it).
    #[must_use]
    pub fn arc_self(&self) -> Option<Arc<Self>> {
        self.weak_self().and_then(|weak| weak.upgrade())
    }

    fn weak_self(&self) -> Option<Weak<Self>> {
        self.server.upgrade().and_then(|server| {
            server
                .worlds
                .load()
                .iter()
                .find(|world| world.uuid == self.uuid)
                .map(Arc::downgrade)
        })
    }

    /// Vanilla `level.dimension()` as a key: see [`Server::world_key`]. Cached once the world
    /// is among the server's worlds; before that the dimension's key.
    pub fn level_key(&self) -> &'static str {
        if let Some(key) = self.level_key.get() {
            return key;
        }
        let Some(server) = self.server.upgrade() else {
            return self.dimension.minecraft_name;
        };
        if !server
            .worlds
            .load()
            .iter()
            .any(|world| std::ptr::eq(world.as_ref(), self))
        {
            return self.dimension.minecraft_name;
        }
        let key =
            crate::entity::ai::brain::memory::global_pos::intern_level_key(&server.world_key(self));
        self.level_key.get_or_init(|| key)
    }

    pub fn get_block_entity(&self, block_pos: &BlockPos) -> Option<Arc<dyn BlockEntity>> {
        let chunk_pos = block_pos.chunk_position();
        if let Some(entity) = self
            .block_entities
            .get(&chunk_pos)
            .and_then(|m| m.get(block_pos).cloned())
        {
            return Some(entity);
        }

        let nbt = self
            .level
            .read_chunk_sync(&chunk_pos, |chunk| {
                chunk
                    .pending_block_entities
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(block_pos)
                    .cloned()
            })
            .flatten();
        let Some(nbt) = nbt else {
            return self.create_missing_block_entity(block_pos);
        };
        if let Some(custom_data) = nbt
            .get_compound("PumpkinCustomData")
            .or_else(|| nbt.get_compound("BukkitValues"))
        {
            self.custom_block_entity_data
                .insert(*block_pos, custom_data.clone());
        }
        let entity = block_entity_from_nbt(&nbt)?;
        self.load_block_entity_components(entity.as_ref(), &nbt);
        if let Some(weak) = self.weak_self() {
            entity.set_world(weak);
        }
        self.block_entities
            .entry(chunk_pos)
            .or_default()
            .insert(*block_pos, entity.clone());
        Some(entity)
    }

    /// Vanilla `LevelChunk.getBlockEntity` with `EntityCreationType.IMMEDIATE`: a block entity
    /// block without saved data gets a new one. A moving piston has none until it is set
    /// (`MovingPistonBlock.newBlockEntity` returns `null`).
    fn create_missing_block_entity(&self, block_pos: &BlockPos) -> Option<Arc<dyn BlockEntity>> {
        let state_id = self.get_block_state_id(block_pos);
        if Block::from_state_id(state_id) == &Block::MOVING_PISTON {
            return None;
        }
        let entity = crate::block::entities::create_block_entity_for_state(state_id, *block_pos)?;
        self.add_block_entity(entity.clone());
        Some(entity)
    }

    fn bedrock_block_entity_data(
        &self,
        state_id: BlockStateId,
        position: BlockPos,
    ) -> Option<NbtCompound> {
        self.get_block_entity(&position)?
            .bedrock_block_actor_data(state_id)
    }

    /// Builds Bedrock block actor tags that are not represented by Java block states alone.
    pub fn bedrock_chunk_block_actors(&self, chunk: &ChunkData) -> Vec<NbtCompound> {
        let chunk_pos = Vector2::new(chunk.x, chunk.z);
        let live_entities: FxHashMap<_, _> = self
            .block_entities
            .get(&chunk_pos)
            .map(|entities| {
                entities
                    .iter()
                    .map(|(position, entity)| (*position, entity.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let pending = chunk
            .pending_block_entities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        live_entities
            .iter()
            .filter_map(|(position, entity)| {
                let relative = position.chunk_relative_position();
                chunk
                    .section
                    .get_block_absolute_y(relative.x as usize, relative.y, relative.z as usize)
                    .and_then(|state_id| {
                        bedrock_chest_block_actor(state_id, *position)
                            .or_else(|| entity.bedrock_block_actor_data(state_id))
                    })
            })
            .chain(
                pending
                    .iter()
                    .filter(|(position, _)| !live_entities.contains_key(position))
                    .filter_map(|(position, nbt)| {
                        let relative = position.chunk_relative_position();
                        let state_id = chunk.section.get_block_absolute_y(
                            relative.x as usize,
                            relative.y,
                            relative.z as usize,
                        )?;
                        bedrock_chest_block_actor(state_id, *position).or_else(|| {
                            block_entity_from_nbt(nbt)?.bedrock_block_actor_data(state_id)
                        })
                    }),
            )
            .collect()
    }

    pub fn add_block_entity(&self, block_entity: Arc<dyn BlockEntity>) {
        if let Some(weak) = self.weak_self() {
            block_entity.set_world(weak);
        }
        let block_pos = block_entity.get_position();
        let chunk_pos = block_pos.chunk_position();
        let block_entity_nbt = block_entity.chunk_data_nbt();
        let saved_nbt = self.saved_block_entity_nbt(block_entity.as_ref());

        if let Some(nbt) = &block_entity_nbt {
            let bytes = pumpkin_nbt::Nbt::from(nbt.clone()).write_unnamed();
            self.broadcast_to_chunk(
                chunk_pos,
                &CBlockEntityData::new(
                    block_entity.get_position(),
                    VarInt(block_entity.get_id() as i32),
                    bytes.as_ref().into(),
                ),
            );
        }

        let state = self.get_block_state(&block_pos);
        if let Some(data) = bedrock_chest_block_actor(state.id, block_pos)
            .or_else(|| block_entity.bedrock_block_actor_data(state.id))
        {
            self.broadcast_to_chunk_bedrock(chunk_pos, &CBlockActorData::new(block_pos, data));
        }

        {
            let mut chunk_block_entities = self.block_entities.entry(chunk_pos).or_default();
            // Vanilla appends the ticker of a replacing block entity at the end.
            chunk_block_entities.shift_remove(&block_pos);
            chunk_block_entities.insert(block_pos, block_entity)
        };

        self.store_block_entity_nbt_if_changed(block_pos, &saved_nbt);

        self.level.read_chunk_sync(&chunk_pos, |chunk| {
            chunk.mark_dirty(true);
        });
    }

    pub fn add_block_entity_nbt(&self, block_pos: BlockPos, nbt: &NbtCompound) {
        if self
            .level
            .read_chunk_sync(&block_pos.chunk_position(), |chunk| {
                chunk
                    .pending_block_entities
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(block_pos, nbt.clone());
                chunk.mark_dirty(true);
            })
            .is_some()
        {
            self.pending_block_entity_migrations
                .push(block_pos.chunk_position());
        }
    }

    /// Removes the block entity of a block that was replaced.
    fn remove_replaced_block_entity(
        self: &Arc<Self>,
        entity: Arc<dyn BlockEntity>,
        position: &BlockPos,
        flags: BlockFlags,
        old_state: BlockStateId,
    ) {
        if let Some(custom) = entity
            .as_any()
            .downcast_ref::<crate::block::entities::custom::CustomBlockEntity>()
        {
            custom.removed();
        }
        if !flags.contains(BlockFlags::SKIP_BLOCK_ENTITY_REPLACED_CALLBACK) {
            // Vanilla `Containers.dropContents` reads the slots, which rolls a loot table nobody
            // opened yet. A shulker box keeps its table in the dropped item instead.
            if entity.has_loot_table()
                && !entity
                    .as_any()
                    .is::<crate::block::entities::shulker_box::ShulkerBoxBlockEntity>()
            {
                crate::block::blocks::chests::unpack_chest_loot(&entity, self, position, None);
            }
            entity.on_block_replaced_with_state(self, position, old_state);
        }
        self.remove_block_entity(position);
    }

    pub fn remove_block_entity(&self, block_pos: &BlockPos) {
        let chunk_pos = block_pos.chunk_position();
        // The NBT copy also serves lazy loading; leaving it revives removed entities.
        let removed_pending = self
            .level
            .read_chunk_sync(&chunk_pos, |chunk| {
                let removed = chunk
                    .pending_block_entities
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(block_pos)
                    .is_some();
                if removed {
                    chunk.mark_dirty(true);
                }
                removed
            })
            .unwrap_or(false);
        let removed =
            self.block_entities
                .get_mut(&chunk_pos)
                .is_some_and(|mut chunk_block_entities| {
                    chunk_block_entities.shift_remove(block_pos).is_some()
                });
        if removed || removed_pending {
            self.custom_block_entity_data.remove(block_pos);
            if let Some((_, components)) = self.block_entity_components.remove(block_pos) {
                self.removed_block_entity_components
                    .insert(*block_pos, components);
            }
            // Drop the chunk's map once its last block entity is gone.
            self.block_entities
                .remove_if(&chunk_pos, |_, entities| entities.is_empty());
            self.level.read_chunk_sync(&chunk_pos, |chunk| {
                chunk.mark_dirty(true);
            });
        }
    }

    fn migrate_pending_block_entities(&self, chunk_pos: Vector2<i32>) {
        let positions: Vec<BlockPos> = self
            .level
            .read_chunk_sync(&chunk_pos, |chunk| {
                chunk
                    .pending_block_entities
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .keys()
                    .copied()
                    .collect()
            })
            .unwrap_or_default();
        for pos in positions {
            let already_loaded = self
                .block_entities
                .get(&chunk_pos)
                .is_some_and(|m| m.contains_key(&pos));
            if !already_loaded && let Some(entity) = self.get_block_entity(&pos) {
                self.update_block_entity(&entity);
            }
        }
    }

    pub fn update_block_entity(&self, block_entity: &Arc<dyn BlockEntity>) {
        let block_pos = block_entity.get_position();
        let chunk_pos = block_pos.chunk_position();
        let block_entity_nbt = block_entity.chunk_data_nbt();

        if let Some(nbt) = &block_entity_nbt {
            let bytes = pumpkin_nbt::Nbt::from(nbt.clone()).write_unnamed();
            self.broadcast_to_chunk(
                chunk_pos,
                &CBlockEntityData::new(
                    block_entity.get_position(),
                    VarInt(block_entity.get_id() as i32),
                    bytes.as_ref().into(),
                ),
            );
        }
        // The client copy above leaves out `Items` and `LootTable`, so the chunk keeps the
        // full one (an unopened structure chest stays unrolled).
        let saved_nbt = self.saved_block_entity_nbt(block_entity.as_ref());
        self.store_block_entity_nbt_if_changed(block_pos, &saved_nbt);

        let state = self.get_block_state(&block_pos);
        if let Some(data) = bedrock_chest_block_actor(state.id, block_pos)
            .or_else(|| block_entity.bedrock_block_actor_data(state.id))
        {
            self.broadcast_to_chunk_bedrock(chunk_pos, &CBlockActorData::new(block_pos, data));
        }

        self.level.read_chunk_sync(&chunk_pos, |chunk| {
            chunk.mark_dirty(true);
        });
    }

    #[must_use]
    pub fn intersects_aabb_with_hit(
        from: Vector3<f64>,
        to: Vector3<f64>,
        min: Vector3<f64>,
        max: Vector3<f64>,
    ) -> Option<(f64, BlockDirection, Vector3<f64>)> {
        let dir = to.sub(&from);
        let mut tmin: f64 = 0.0;
        let mut tmax: f64 = 1.0;

        let mut hit_axis = None;
        let mut hit_is_min = false;

        macro_rules! check_axis {
            ($axis:ident, $dir_axis:ident, $min_axis:ident, $max_axis:ident) => {{
                if dir.$dir_axis.abs() < 1e-8 {
                    if from.$dir_axis < min.$min_axis || from.$dir_axis > max.$max_axis {
                        return None;
                    }
                } else {
                    let inv_d = 1.0 / dir.$dir_axis;
                    let t_near = (min.$min_axis - from.$dir_axis) * inv_d;
                    let t_far = (max.$max_axis - from.$dir_axis) * inv_d;

                    let (t_entry, t_exit, is_min_face) = if inv_d >= 0.0 {
                        (t_near, t_far, true)
                    } else {
                        (t_far, t_near, false)
                    };

                    if t_entry > tmin {
                        tmin = t_entry;
                        hit_axis = Some(stringify!($axis));
                        hit_is_min = is_min_face;
                    }
                    tmax = tmax.min(t_exit);
                    if tmax < tmin {
                        return None;
                    }
                }
            }};
        }

        check_axis!(x, x, x, x);
        check_axis!(y, y, y, y);
        check_axis!(z, z, z, z);

        if tmax < 0.0 || tmin > 1.0 {
            return None;
        }

        let direction = match (hit_axis, hit_is_min) {
            (Some("x"), true) => BlockDirection::West,
            (Some("x"), false) => BlockDirection::East,
            (Some("y"), true) => BlockDirection::Down,
            (Some("y"), false) => BlockDirection::Up,
            (Some("z"), true) => BlockDirection::North,
            (Some("z"), false) => BlockDirection::South,
            _ => {
                if dir.y < 0.0 {
                    BlockDirection::Up
                } else if dir.y > 0.0 {
                    BlockDirection::Down
                } else {
                    BlockDirection::North
                }
            }
        };

        let t_hit = tmin.max(0.0);
        let hit_pos = from + dir * t_hit;
        Some((t_hit, direction, hit_pos))
    }

    /// Clips the segment against the outline shapes of `state`. A shapeless block,
    /// air above all, cannot be hit.
    fn clip_outline_shapes(
        state: &BlockState,
        block_pos: &BlockPos,
        from: Vector3<f64>,
        to: Vector3<f64>,
    ) -> Option<(BlockDirection, Vector3<f64>)> {
        let mut closest_hit: Option<(f64, BlockDirection, Vector3<f64>)> = None;

        for shape in state.get_block_outline_shapes_at(block_pos) {
            let world_min = shape.min.add(&block_pos.0.to_f64());
            let world_max = shape.max.add(&block_pos.0.to_f64());

            if let Some((t, dir, hit_pos)) =
                Self::intersects_aabb_with_hit(from, to, world_min, world_max)
                && closest_hit
                    .as_ref()
                    .is_none_or(|(closest_t, _, _)| t < *closest_t)
            {
                closest_hit = Some((t, dir, hit_pos));
            }
        }

        closest_hit.map(|(_, dir, hit_pos)| (dir, hit_pos))
    }

    pub fn ray_outline_check_detailed(
        &self,
        block_pos: &BlockPos,
        from: Vector3<f64>,
        to: Vector3<f64>,
    ) -> Option<(BlockDirection, Vector3<f64>)> {
        Self::clip_outline_shapes(self.get_block_state(block_pos), block_pos, from, to)
    }

    fn ray_outline_check(
        &self,
        block_pos: &BlockPos,
        from: Vector3<f64>,
        to: Vector3<f64>,
    ) -> (bool, Option<BlockDirection>) {
        if let Some((dir, _)) = self.ray_outline_check_detailed(block_pos, from, to) {
            (true, Some(dir))
        } else {
            let state = self.get_block_state(block_pos);
            if state.outline_shapes.is_empty() {
                (true, None)
            } else {
                (false, None)
            }
        }
    }

    /// Traces a ray through the world, testing blocks and fluids according to `context`.
    /// Vanilla: `BlockGetter.clip(ClipContext)`.
    pub fn clip(
        &self,
        context: &pumpkin_world::clip::ClipContext,
    ) -> pumpkin_world::clip::BlockHitResult {
        pumpkin_world::clip::clip(self, context)
    }

    /// Like [`Self::clip`], but a ray leaving the world border stops at it. The flag says whether
    /// the hit is the border rather than a block.
    pub fn clip_including_border(
        &self,
        context: &pumpkin_world::clip::ClipContext,
    ) -> (pumpkin_world::clip::BlockHitResult, bool) {
        let hit = self.clip(context);
        let Ok(border) = self.worldborder.lock() else {
            return (hit, false);
        };
        let from = context.from;
        if !border.is_within_bounds(from.x, from.z, 0.0)
            || border.is_within_bounds(hit.location.x, hit.location.z, 0.0)
        {
            return (hit, false);
        }
        let delta = hit.location - from;
        let location = border.clamp_to_bounds(hit.location);
        let border_hit = pumpkin_world::clip::BlockHitResult::hit(
            location,
            BlockDirection::get_nearest(delta.x, delta.y, delta.z),
            BlockPos::floored(location.x, location.y, location.z),
            false,
        );
        (border_hit, true)
    }

    pub fn ray_trace_block(
        &self,
        start_pos: Vector3<f64>,
        end_pos: Vector3<f64>,
        include_fluids: bool,
    ) -> Option<(BlockPos, BlockDirection, Vector3<f64>)> {
        let fluid = if include_fluids {
            pumpkin_world::clip::ClipFluid::Any
        } else {
            pumpkin_world::clip::ClipFluid::None
        };
        let hit = self.clip(&pumpkin_world::clip::ClipContext::new(
            start_pos,
            end_pos,
            pumpkin_world::clip::ClipBlock::Outline,
            fluid,
        ));
        if hit.is_miss {
            None
        } else {
            Some((hit.block_pos, hit.direction, hit.location))
        }
    }

    pub fn ray_trace_entities(
        &self,
        start: Vector3<f64>,
        end: Vector3<f64>,
    ) -> Vec<(Arc<dyn EntityBase>, Vector3<f64>, f64)> {
        if start == end {
            return Vec::new();
        }

        let min_x = start.x.min(end.x) - 1.0;
        let max_x = start.x.max(end.x) + 1.0;
        let min_y = start.y.min(end.y) - 1.0;
        let max_y = start.y.max(end.y) + 1.0;
        let min_z = start.z.min(end.z) - 1.0;
        let max_z = start.z.max(end.z) + 1.0;
        let ray_box = BoundingBox::new(
            Vector3::new(min_x, min_y, min_z),
            Vector3::new(max_x, max_y, max_z),
        );

        let mut hits = Vec::new();

        for entity in self.entity_index.query(self.entities.load_full(), ray_box) {
            let bb = entity.get_entity().bounding_box.load();
            if let Some((t, _, hit_pos)) =
                Self::intersects_aabb_with_hit(start, end, bb.min, bb.max)
            {
                let distance = (hit_pos - start).length();
                hits.push((entity, hit_pos, distance, t));
            }
        }

        for player in self
            .entity_index
            .query_players(self.players.load_full(), ray_box)
        {
            let bb = player.get_entity().bounding_box.load();
            if let Some((t, _, hit_pos)) =
                Self::intersects_aabb_with_hit(start, end, bb.min, bb.max)
            {
                let distance = (hit_pos - start).length();
                hits.push((player as Arc<dyn EntityBase>, hit_pos, distance, t));
            }
        }

        hits.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal));
        hits.into_iter()
            .map(|(ent, hit_pos, dist, _)| (ent, hit_pos, dist))
            .collect()
    }

    /// Returns the closest entity the segment from `start` to `end` hits, or
    /// `None`. Convenience wrapper over [`Self::ray_trace_entities`].
    pub fn ray_trace_entity(
        &self,
        start: Vector3<f64>,
        end: Vector3<f64>,
    ) -> Option<(Arc<dyn EntityBase>, Vector3<f64>, f64)> {
        self.ray_trace_entities(start, end).into_iter().next()
    }

    /// Traces the block grid from `start_pos` to `end_pos` (vanilla
    /// `Block.clip` semantics) and returns the first block the ray actually
    /// passes through whose outline collides and whose `hit_check` returns
    /// true, together with the direction reported for that hit. The start
    /// block is tested like any other; since the ray begins inside it, the
    /// reported direction there is a fallback rather than a true entry face.
    /// Returns `None` when nothing is hit or the ray starts and ends in the
    /// same block.
    pub fn raycast(
        self: &Arc<Self>,
        start_pos: Vector3<f64>,
        end_pos: Vector3<f64>,
        hit_check: impl Fn(&BlockPos, &Arc<Self>) -> bool,
    ) -> Option<(BlockPos, BlockDirection)> {
        if start_pos == end_pos {
            return None;
        }

        let adjust = -1.0e-7f64;
        let to = end_pos.lerp(&start_pos, adjust);
        let from = start_pos.lerp(&end_pos, adjust);

        let mut block = BlockPos::floored(from.x, from.y, from.z);

        if hit_check(&block, self) {
            let (collision, direction) = self.ray_outline_check(&block, from, to);
            if let Some(dir) = direction
                && collision
            {
                return Some((block, dir));
            }
        }

        let difference = to.sub(&from);

        let step = difference.sign();

        let delta = Vector3::new(
            if step.x == 0 {
                f64::MAX
            } else {
                (f64::from(step.x)) / difference.x
            },
            if step.y == 0 {
                f64::MAX
            } else {
                (f64::from(step.y)) / difference.y
            },
            if step.z == 0 {
                f64::MAX
            } else {
                (f64::from(step.z)) / difference.z
            },
        );

        let mut next = Vector3::new(
            delta.x
                * (if step.x > 0 {
                    1.0 - (from.x - from.x.floor())
                } else {
                    from.x - from.x.floor()
                }),
            delta.y
                * (if step.y > 0 {
                    1.0 - (from.y - from.y.floor())
                } else {
                    from.y - from.y.floor()
                }),
            delta.z
                * (if step.z > 0 {
                    1.0 - (from.z - from.z.floor())
                } else {
                    from.z - from.z.floor()
                }),
        );

        while next.x <= 1.0 || next.y <= 1.0 || next.z <= 1.0 {
            let block_direction = match (next.x, next.y, next.z) {
                (x, y, z) if x < y && x < z => {
                    block.0.x += step.x;
                    next.x += delta.x;
                    if step.x > 0 {
                        BlockDirection::West
                    } else {
                        BlockDirection::East
                    }
                }
                (_, y, z) if y < z => {
                    block.0.y += step.y;
                    next.y += delta.y;
                    if step.y > 0 {
                        BlockDirection::Down
                    } else {
                        BlockDirection::Up
                    }
                }
                _ => {
                    block.0.z += step.z;
                    next.z += delta.z;
                    if step.z > 0 {
                        BlockDirection::North
                    } else {
                        BlockDirection::South
                    }
                }
            };

            if hit_check(&block, self) {
                let (collision, direction) = self.ray_outline_check(&block, from, to);
                if collision {
                    if let Some(dir) = direction {
                        return Some((block, dir));
                    }
                    return Some((block, block_direction));
                }
            }
        }

        None
    }

    /// Broadcasts a packet to all players who currently have the target chunk loaded.
    pub fn broadcast_to_chunk<P: ClientPacket>(&self, chunk_pos: Vector2<i32>, packet: &P) {
        let players = self.players.load();

        let recipients = players.iter().filter(|p| {
            p.watched_section
                .load()
                .is_within_distance(chunk_pos.x, chunk_pos.y)
        });

        Self::broadcast_java_players(packet, recipients);
    }

    pub fn broadcast_to_chunk_bedrock<P: BClientPacket>(
        &self,
        chunk_pos: Vector2<i32>,
        packet: &P,
    ) {
        let players = self.players.load();
        let recipients = players.iter().filter_map(|player| {
            if player
                .watched_section
                .load()
                .is_within_distance(chunk_pos.x, chunk_pos.y)
                && let ClientPlatform::Bedrock(client) = player.client.as_ref()
            {
                return Some(client);
            }
            None
        });
        Self::broadcast_bedrock_grouped(packet, recipients);
    }

    pub fn broadcast_to_chunk_editioned<J: ClientPacket, B: BClientPacket>(
        &self,
        chunk_pos: Vector2<i32>,
        je_packet: &J,
        be_packet: &B,
    ) {
        let players = self.players.load();
        let mut java_recipients = Vec::new();
        let mut bedrock_recipients = Vec::new();

        let recipients = players.iter().filter(|p| {
            p.watched_section
                .load()
                .is_within_distance(chunk_pos.x, chunk_pos.y)
        });

        for p in recipients {
            match p.client.as_ref() {
                ClientPlatform::Java(java_client) => java_recipients.push(java_client),
                ClientPlatform::Bedrock(be_client) => bedrock_recipients.push(be_client),
            }
        }

        Self::broadcast_java_clients(je_packet, java_recipients.into_iter());
        Self::broadcast_bedrock_grouped(be_packet, bedrock_recipients.into_iter());
    }

    /// Broadcasts a packet to chunk watchers, excluding specific players.
    /// Sends every chunk players in this world already hold again (Bedrock players through
    /// their own encoder), for example after
    /// [`pumpkin_protocol::block_remap`] changed. The client replaces the chunk in place; entities
    /// and the chunk tracking state are untouched. Returns how many chunks were resent.
    pub fn resend_chunks_to_players(&self) -> usize {
        let mut positions = FxHashSet::default();
        for player in self.players.load().iter() {
            let held = player
                .chunk_sender
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .sent_chunk_positions();
            // Bedrock chunks go through the Bedrock encoder, one player at a time.
            if let ClientPlatform::Bedrock(_) = player.client.as_ref() {
                let chunks: Vec<_> = held
                    .iter()
                    .filter_map(|pos| self.level.read_chunk_sync(pos, Clone::clone))
                    .collect();
                if let Some(server) = self.server.upgrade()
                    && !chunks.is_empty()
                {
                    let player = player.clone();
                    server.spawn_task(async move {
                        if let ClientPlatform::Bedrock(bedrock) = player.client.as_ref() {
                            let _ = bedrock.send_chunks(&chunks, None).await;
                        }
                    });
                }
                continue;
            }
            positions.extend(held);
        }
        let mut resent = 0;
        for pos in positions {
            if let Some(chunk) = self.level.read_chunk_sync(&pos, Clone::clone) {
                self.broadcast_to_chunk_except(
                    pos,
                    &[],
                    &crate::net::java::chunk_data::CChunkData(&chunk),
                );
                resent += 1;
            }
        }
        resent
    }

    pub fn broadcast_to_chunk_except<P: ClientPacket>(
        &self,
        chunk_pos: Vector2<i32>,
        except: &[uuid::Uuid],
        packet: &P,
    ) {
        let players = self.players.load();

        let recipients = players.iter().filter(|p| {
            if except.contains(&p.get_entity().entity_uuid) {
                return false;
            }
            p.watched_section
                .load()
                .is_within_distance(chunk_pos.x, chunk_pos.y)
        });

        Self::broadcast_java_players(packet, recipients);
    }

    pub fn broadcast_to_chunk_except_editioned<J: ClientPacket, B: BClientPacket>(
        &self,
        chunk_pos: Vector2<i32>,
        except: &[uuid::Uuid],
        je_packet: &J,
        be_packet: &B,
    ) {
        let players = self.players.load();
        let recipients = players.iter().filter(|p| {
            if except.contains(&p.get_entity().entity_uuid) {
                return false;
            }
            p.watched_section
                .load()
                .is_within_distance(chunk_pos.x, chunk_pos.y)
        });

        let mut java_recipients = Vec::new();
        let mut bedrock_recipients = Vec::new();

        for p in recipients {
            match p.client.as_ref() {
                ClientPlatform::Java(java_client) => java_recipients.push(java_client),
                ClientPlatform::Bedrock(be_client) => bedrock_recipients.push(be_client),
            }
        }

        Self::broadcast_java_clients(je_packet, java_recipients.into_iter());
        Self::broadcast_bedrock_grouped(be_packet, bedrock_recipients.into_iter());
    }

    pub fn emit_game_event(&self, event_key: impl Into<String>, position: Vector3<f64>) {
        self.emit_game_event_with_context(
            event_key,
            position,
            &game_event::GameEventContext {
                source_entity: None,
            },
        );
    }

    /// Vanilla `Level.gameEvent(source, event, pos)`: `source` is who a warden hunts and who a
    /// shrieker reacts to.
    pub fn emit_game_event_by<'a>(
        &self,
        source: impl Into<Option<&'a dyn crate::entity::EntityBase>>,
        event_key: impl Into<String>,
        position: Vector3<f64>,
    ) {
        self.emit_game_event_with_context(
            event_key,
            position,
            &game_event::GameEventContext {
                source_entity: source.into(),
            },
        );
    }

    /// Vanilla `Entity.gameEvent(event)`: the entity itself is the source.
    pub fn emit_entity_game_event(
        &self,
        entity: &crate::entity::Entity,
        event: pumpkin_data::game_event::GameEvent,
    ) {
        self.emit_game_event_by(
            self.get_entity_by_id(entity.entity_id).as_deref(),
            event.name(),
            entity.pos.load(),
        );
    }

    /// Vanilla `Level.gameEvent` with the affected block in the context: vibrations from wool and
    /// carpets are dampened.
    pub fn emit_game_event_on_block(
        &self,
        source: Option<&dyn crate::entity::EntityBase>,
        game_event: pumpkin_data::game_event::GameEvent,
        position: Vector3<f64>,
        state: &pumpkin_data::BlockState,
    ) {
        let context = game_event::GameEventContext {
            source_entity: source,
        };
        if let Some((kind, position)) = self.fire_game_event(game_event.name(), position)
            && !state
                .id
                .to_block()
                .has_tag(&tag::Block::MINECRAFT_DAMPENS_VIBRATIONS)
        {
            self.post_game_event(kind, position, &context);
        }
    }

    /// Lets plugins change or cancel a game event before anything hears it.
    fn fire_game_event(
        &self,
        event_key: impl Into<String>,
        position: Vector3<f64>,
    ) -> Option<(pumpkin_data::game_event::GameEvent, Vector3<f64>)> {
        let mut event = crate::plugin::api::events::world::generic_game::GenericGameEvent::new(
            event_key.into(),
            position,
        );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        if event.cancelled {
            return None;
        }
        pumpkin_data::game_event::GameEvent::from_name(&event.event_key)
            .map(|kind| (kind, event.position))
    }

    pub fn emit_game_event_with_context(
        &self,
        event_key: impl Into<String>,
        position: Vector3<f64>,
        context: &game_event::GameEventContext<'_>,
    ) {
        if let Some((kind, position)) = self.fire_game_event(event_key, position) {
            self.post_game_event(kind, position, context);
        }
    }

    pub async fn unload(self: &Arc<Self>) {
        let mut event =
            crate::plugin::api::events::world::world_load::WorldUnloadEvent::new(self.clone());
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire(&server, &mut event).await;
        }
    }

    pub async fn save(&self) {
        self.save_world_border();
        self.save_raids();
        self.save_chunk_tickets();
        self.save_dragon_fight();
        self.save_structure_references();
        self.save_scoreboard();
        let entities = self.entities.load_full();
        self.save_entities_by_chunk(&entities, self.level.live_entity_chunk_positions())
            .await;

        let chunks: Vec<Vector2<i32>> = self
            .block_entities
            .iter()
            .map(|chunk_block_entities| *chunk_block_entities.key())
            .collect();
        for chunk_pos in chunks {
            self.save_block_entities(chunk_pos);
        }

        if let Ok(mut portal_poi) = self.portal_poi.try_lock() {
            let _ = portal_poi.save_all();
        }

        {
            let custom_data = self
                .custom_data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !custom_data.is_empty() {
                let custom_data_path = self
                    .level
                    .level_folder
                    .root_folder
                    .join("pumpkin_custom_data.nbt");
                let nbt = pumpkin_nbt::Nbt::from(custom_data.clone());
                let _ = std::fs::write(custom_data_path, nbt.write());
            }
        }

        self.level
            .should_save
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.level.level_channel.notify();

        let mut save_event = crate::plugin::api::events::world::world_save::WorldSaveEvent::new(
            format!("{:?}", self.dimension),
        );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire(&server, &mut save_event).await;
        }
    }

    pub fn set_custom_data(&self, namespace: &str, key: &str, value: pumpkin_nbt::tag::NbtTag) {
        let mut custom_data = self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let mut namespace_data = custom_data
            .child_tags
            .remove(namespace)
            .and_then(|tag| match tag {
                pumpkin_nbt::tag::NbtTag::Compound(compound) => Some(compound),
                _ => None,
            })
            .unwrap_or_default();

        namespace_data.child_tags.insert(key.into(), value);
        custom_data.child_tags.insert(
            namespace.into(),
            pumpkin_nbt::tag::NbtTag::Compound(namespace_data),
        );
    }

    pub fn get_custom_data(&self, namespace: &str, key: &str) -> Option<pumpkin_nbt::tag::NbtTag> {
        let custom_data = self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        custom_data
            .get(namespace)?
            .extract_compound()?
            .get(key)
            .cloned()
    }

    pub fn remove_custom_data(&self, namespace: &str, key: &str) {
        let mut custom_data = self
            .custom_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let Some(pumpkin_nbt::tag::NbtTag::Compound(mut namespace_data)) =
            custom_data.child_tags.remove(namespace)
        else {
            return;
        };

        namespace_data.child_tags.remove(key);
        if !namespace_data.is_empty() {
            custom_data.child_tags.insert(
                namespace.into(),
                pumpkin_nbt::tag::NbtTag::Compound(namespace_data),
            );
        }
    }

    pub fn has_custom_data(&self, namespace: &str, key: &str) -> bool {
        self.get_custom_data(namespace, key).is_some()
    }

    /// Vanilla `BlockEntity.saveWithFullMetadata`.
    #[must_use]
    pub fn full_block_entity_nbt(&self, block_entity: &dyn BlockEntity) -> NbtCompound {
        let mut nbt = NbtCompound::new();
        block_entity.write_internal(&mut nbt);
        self.put_block_entity_components(block_entity, &mut nbt);
        nbt
    }

    /// Vanilla `BlockEntity.saveWithoutMetadata`: the data and components without id and position.
    #[must_use]
    pub fn block_entity_data_nbt(&self, block_entity: &dyn BlockEntity) -> NbtCompound {
        let mut nbt = NbtCompound::new();
        block_entity.write_nbt(&mut nbt);
        self.put_block_entity_components(block_entity, &mut nbt);
        nbt
    }

    fn put_block_entity_components(&self, block_entity: &dyn BlockEntity, nbt: &mut NbtCompound) {
        // The copper golem statue writes the name it keeps itself.
        let mut components = nbt.get_compound("components").cloned().unwrap_or_default();
        if let Some(kept) = self
            .block_entity_components
            .get(&block_entity.get_position())
        {
            for (name, value) in &kept.child_tags {
                components.child_tags.insert(name.clone(), value.clone());
            }
        }
        nbt.put_compound("components", components);
    }

    /// The `components` part of vanilla `BlockEntity.loadWithComponents`.
    pub fn load_block_entity_components(&self, block_entity: &dyn BlockEntity, nbt: &NbtCompound) {
        let kept = nbt
            .get_compound("components")
            .map(|components| {
                crate::block::entities::kept_components(
                    block_entity.resource_location(),
                    components,
                )
            })
            .unwrap_or_default();
        self.set_block_entity_components(block_entity.get_position(), kept);
    }

    fn set_block_entity_components(&self, pos: BlockPos, components: NbtCompound) {
        if components.is_empty() {
            self.block_entity_components.remove(&pos);
        } else {
            self.block_entity_components.insert(pos, components);
        }
    }

    /// Vanilla `BlockEntity.applyComponentsFromItemStack`: the block entity takes the components
    /// it knows and keeps the others of the item's patch.
    pub fn apply_item_components(&self, block_entity: &dyn BlockEntity, stack: &ItemStack) {
        block_entity.apply_item_components(stack);
        self.set_block_entity_components(
            block_entity.get_position(),
            crate::block::entities::leftover_item_components(
                block_entity.resource_location(),
                stack,
            ),
        );
    }

    /// The first half of vanilla `BlockEntity.collectComponents`: the kept components, which the
    /// block entity's own ones are set over.
    pub fn collect_kept_components(&self, pos: &BlockPos, stack: &mut ItemStack) {
        let Some(kept) = self
            .block_entity_components
            .get(pos)
            .or_else(|| self.removed_block_entity_components.get(pos))
            .map(|components| components.clone())
        else {
            return;
        };
        for (name, value) in &kept.child_tags {
            let Some(id) = pumpkin_data::data_component::DataComponent::try_from_name(name) else {
                continue;
            };
            let Some(component) = pumpkin_data::data_component_impl::read_data(id, value) else {
                continue;
            };
            if let Some((_, old)) = stack.patch.iter_mut().find(|(patched, _)| *patched == id) {
                *old = Some(component);
            } else {
                stack.patch.push((id, Some(component)));
            }
        }
    }

    pub fn set_block_entity_custom_data(
        &self,
        pos: &BlockPos,
        namespace: &str,
        key: &str,
        value: pumpkin_nbt::tag::NbtTag,
    ) {
        let mut entry = self.custom_block_entity_data.entry(*pos).or_default();
        let mut namespace_data = entry
            .child_tags
            .remove(namespace)
            .and_then(|tag| match tag {
                pumpkin_nbt::tag::NbtTag::Compound(compound) => Some(compound),
                _ => None,
            })
            .unwrap_or_default();

        namespace_data.child_tags.insert(key.into(), value);
        entry.child_tags.insert(
            namespace.into(),
            pumpkin_nbt::tag::NbtTag::Compound(namespace_data),
        );
    }

    pub fn get_block_entity_custom_data(
        &self,
        pos: &BlockPos,
        namespace: &str,
        key: &str,
    ) -> Option<pumpkin_nbt::tag::NbtTag> {
        self.custom_block_entity_data
            .get(pos)?
            .get(namespace)?
            .extract_compound()?
            .get(key)
            .cloned()
    }

    pub fn remove_block_entity_custom_data(&self, pos: &BlockPos, namespace: &str, key: &str) {
        if let Some(mut entry) = self.custom_block_entity_data.get_mut(pos) {
            let Some(pumpkin_nbt::tag::NbtTag::Compound(mut namespace_data)) =
                entry.child_tags.remove(namespace)
            else {
                return;
            };

            namespace_data.child_tags.remove(key);
            if !namespace_data.is_empty() {
                entry.child_tags.insert(
                    namespace.into(),
                    pumpkin_nbt::tag::NbtTag::Compound(namespace_data),
                );
            }
        }
    }

    pub fn has_block_entity_custom_data(&self, pos: &BlockPos, namespace: &str, key: &str) -> bool {
        self.get_block_entity_custom_data(pos, namespace, key)
            .is_some()
    }

    /// Bukkit `ChunkLoadEvent` (with `isNewChunk`), `ChunkPopulateEvent` (after a new chunk
    /// finished generating, right after its load event), `ChunkUnloadEvent` and Pumpkin's
    /// `ChunkSave`, in the order the chunk system reported them. All are notifications:
    /// cancelling does not stop the load, unload or save (Paper's are not cancellable).
    fn fire_chunk_lifecycle_events(self: &Arc<Self>, server: &Arc<Server>) {
        use pumpkin_world::level::LoadedChunkChange;
        while let Some(change) = self.pending_chunk_events.pop() {
            match change {
                LoadedChunkChange::Loaded(pos) => {
                    server
                        .plugin_manager
                        .fire_blocking(server, &mut ChunkLoad::new(self.clone(), pos, false));
                }
                LoadedChunkChange::Generated(pos) => {
                    server
                        .plugin_manager
                        .fire_blocking(server, &mut ChunkLoad::new(self.clone(), pos, true));
                    server
                        .plugin_manager
                        .fire_blocking(server, &mut ChunkPopulateEvent::new(pos));
                }
                LoadedChunkChange::Unloaded(pos) => {
                    server
                        .plugin_manager
                        .fire_blocking(server, &mut ChunkUnloadEvent::new(pos));
                }
                LoadedChunkChange::Saved(pos) => {
                    server
                        .plugin_manager
                        .fire_blocking(server, &mut ChunkSave::new(self.clone(), pos));
                }
            }
        }
    }

    pub fn load_entities(self: &Arc<Self>, chunk_pos: Vector2<i32>, entity_count: usize) {
        let mut load_event =
            crate::plugin::api::events::world::entities_load::EntitiesLoadEvent::new(
                self.clone(),
                chunk_pos,
                entity_count,
            );
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut load_event);
        }
    }

    pub fn unload_entities(self: &Arc<Self>, chunk_pos: Vector2<i32>, entity_count: usize) {
        let mut unload_event =
            crate::plugin::api::events::world::entities_unload::EntitiesUnloadEvent::new(
                self.clone(),
                chunk_pos,
                entity_count,
            );
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut unload_event);
        }
    }

    #[must_use]
    pub fn get_loot_table(&self, key: &str) -> Option<crate::world::loot::LootTableHandle> {
        self.server.upgrade().map_or_else(
            || {
                let full_key = if key.contains(':') {
                    key.to_string()
                } else {
                    format!("minecraft:{key}")
                };
                pumpkin_data::loot_table::get_loot_table(key)
                    .or_else(|| pumpkin_data::loot_table::get_loot_table(&full_key))
                    .map(|table| crate::world::loot::LootTableHandle::vanilla(table, &full_key))
            },
            |server| server.datapack_manager.get_loot_table(key),
        )
    }

    pub fn generate_loot(&self, loot_table: String) {
        let mut loot_event =
            crate::plugin::api::events::world::loot_generate::LootGenerateEvent::new(loot_table);
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut loot_event);
        }
    }

    pub fn skip_time(&self, skip_amount: i64) {
        let mut time_event =
            crate::plugin::api::events::world::time_skip::TimeSkipEvent::new(skip_amount);
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut time_event);
        }
    }

    pub fn trigger_raid(&self, pos: BlockPos) {
        let mut raid_event =
            crate::plugin::api::events::raid::raid_trigger::RaidTriggerEvent::new(pos);
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut raid_event);
        }
    }

    pub fn spawn_raid_wave(&self, wave: u32, pos: BlockPos) {
        let mut wave_event =
            crate::plugin::api::events::raid::raid_spawn_wave::RaidSpawnWaveEvent::new(wave, pos);
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut wave_event);
        }
    }

    pub fn finish_raid(&self, victory: bool) {
        let mut raid_event =
            crate::plugin::api::events::raid::raid_finish::RaidFinishEvent::new(victory);
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut raid_event);
        }
    }

    pub fn stop_raid(&self, reason: String) {
        let mut raid_event =
            crate::plugin::api::events::raid::raid_stop::RaidStopEvent::new(reason);
        if let Some(server) = self.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut raid_event);
        }
    }

    pub fn async_structure_generate(
        &self,
        world_name: String,
        structure_name: String,
        pos: BlockPos,
    ) {
        let mut event = crate::plugin::api::events::world::async_structure_generate::AsyncStructureGenerateEvent::new(
            world_name,
            structure_name,
            pos,
        );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
    }

    pub fn async_structure_spawn(&self, world_name: String, structure_name: String, pos: BlockPos) {
        let mut event =
            crate::plugin::api::events::world::async_structure_spawn::AsyncStructureSpawnEvent::new(
                world_name,
                structure_name,
                pos,
            );
        if let Some(server) = self.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
    }
}

impl BlockAccessor for World {
    fn get_block(&self, position: &BlockPos) -> &'static Block {
        self.get_block_state_id_if_loaded(position)
            .map_or(&Block::AIR, Block::from_state_id)
    }
    fn get_block_state(&self, position: &BlockPos) -> &'static BlockState {
        self.get_block_state_id_if_loaded(position)
            .map_or(Block::AIR.default_state, BlockState::from_id)
    }

    fn get_block_state_id(&self, position: &BlockPos) -> BlockStateId {
        self.get_block_state_id_if_loaded(position)
            .unwrap_or(Block::AIR.default_state.id)
    }

    fn get_block_and_state(&self, position: &BlockPos) -> (&'static Block, &'static BlockState) {
        let id = self
            .get_block_state_id_if_loaded(position)
            .unwrap_or(Block::AIR.default_state.id);
        BlockState::from_id_with_block(id)
    }

    fn is_face_sturdy(&self, position: &BlockPos, direction: BlockDirection) -> bool {
        Self::is_face_sturdy(self, position, direction)
    }

    fn is_face_sturdy_center(&self, position: &BlockPos, direction: BlockDirection) -> bool {
        Self::is_face_sturdy_center(self, position, direction)
    }
}

impl World {
    /// Vanilla `BlockState.isFaceSturdy` at a position (moving pistons included).
    #[must_use]
    pub fn is_face_sturdy(&self, position: &BlockPos, direction: BlockDirection) -> bool {
        self.open_shulker_box_support(position).map_or_else(
            || {
                self.support_state(position)
                    .is_some_and(|state| state.is_side_solid(direction))
            },
            |support| support == direction,
        )
    }

    /// Vanilla `Block.isFaceFull(state.getCollisionShape(level, pos), UP)`, with the shapes that
    /// open shulker boxes and moving pistons take from their block entity.
    pub(crate) fn is_collision_top_full(&self, position: &BlockPos) -> bool {
        let state = self.get_block_state(position);
        let block = Block::from_state_id(state.id);
        let shapes = if block == &Block::MOVING_PISTON {
            self.get_block_entity(position)
                .and_then(|block_entity| {
                    block_entity
                        .as_any()
                        .downcast_ref::<crate::block::entities::piston::PistonBlockEntity>()
                        .map(crate::block::entities::piston::PistonBlockEntity::collision_shapes)
                })
                .unwrap_or_default()
        } else if block.has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES)
            && let Some(shape) = self.shulker_box_shape(position)
        {
            vec![shape]
        } else {
            return state.is_side_solid(BlockDirection::Up);
        };
        top_slice_is_full(&shapes, position)
    }

    /// `isFaceSturdy` with `SupportType.CENTER` at a position (moving pistons included).
    #[must_use]
    pub fn is_face_sturdy_center(&self, position: &BlockPos, direction: BlockDirection) -> bool {
        self.open_shulker_box_support(position).map_or_else(
            || {
                self.support_state(position)
                    .is_some_and(|state| state.is_center_solid(direction))
            },
            |support| support == direction,
        )
    }

    /// Vanilla `ShulkerBoxBlock.getBlockSupportShape`: a box that is not closed only supports
    /// blocks with the face opposite its lid.
    fn open_shulker_box_support(&self, position: &BlockPos) -> Option<BlockDirection> {
        let (block, state) = self.get_block_and_state(position);
        if !block.has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES) {
            return None;
        }
        let block_entity = self.get_block_entity(position)?;
        let shulker_box = block_entity
            .as_any()
            .downcast_ref::<crate::block::entities::shulker_box::ShulkerBoxBlockEntity>(
        )?;
        (!shulker_box.is_closed()).then(|| {
            use pumpkin_data::FacingExt;
            pumpkin_data::block_properties::EndRodLikeProperties::from_state_id(state.id)
                .facing
                .to_block_direction()
                .opposite()
        })
    }

    /// The state whose shape supports blocks at `position`. Vanilla
    /// `PistonMovingBlockEntity.getCollisionShape` gives a moving piston the moved block's shape,
    /// offset by the remaining progress, so only a block that has arrived (progress 1) fills a face.
    fn support_state(&self, position: &BlockPos) -> Option<&'static BlockState> {
        let state = self.get_block_state(position);
        if Block::from_state_id(state.id) != &Block::MOVING_PISTON {
            return Some(state);
        }
        let block_entity = self.get_block_entity(position)?;
        let piston = block_entity
            .as_any()
            .downcast_ref::<crate::block::entities::piston::PistonBlockEntity>()?;
        (piston.current_progress.load() >= 1.0).then_some(piston.pushed_block_state)
    }
}

/// Whether the world-space `shapes`, cut just below the top of the block at `position`, are
/// exactly the block's full square. A shape reaching past the square is not full either.
fn top_slice_is_full(shapes: &[BoundingBox], position: &BlockPos) -> bool {
    const EPSILON: f64 = 1.0e-7;
    let (x, y, z) = (
        f64::from(position.0.x),
        f64::from(position.0.y),
        f64::from(position.0.z),
    );
    let cut = y + 1.0 - EPSILON;
    let mut slice = shapes
        .iter()
        .filter(|shape| shape.min.y <= cut && shape.max.y >= cut);
    let near = |a: f64, b: f64| (a - b).abs() <= EPSILON;
    let inside = |shape: &BoundingBox| {
        shape.min.x >= x - EPSILON
            && shape.max.x <= x + 1.0 + EPSILON
            && shape.min.z >= z - EPSILON
            && shape.max.z <= z + 1.0 + EPSILON
    };
    let covers = |shape: &BoundingBox| {
        near(shape.min.x, x)
            && near(shape.max.x, x + 1.0)
            && near(shape.min.z, z)
            && near(shape.max.z, z + 1.0)
    };
    let mut full = false;
    slice.all(|shape| {
        full |= covers(shape);
        inside(shape)
    }) && full
}

fn bedrock_block_breaking_rate(speed: f32) -> i32 {
    (speed.clamp(0.0, 1.0) * f32::from(u16::MAX)) as i32
}

/// Fixed radius-8 spawning footprint around every player that loads chunks,
/// independent of simulation distance.
fn natural_spawn_chunk_count(player_chunks: impl Iterator<Item = Vector2<i32>>) -> i32 {
    let offsets =
        pumpkin_data::chunk_view_lut::get_chebyshev_square(natural_spawner::SPAWN_DISTANCE_CHUNK);
    let mut chunks = FxHashSet::default();
    for center in player_chunks {
        for &(dx, dz) in offsets {
            chunks.insert(center.add_raw(i32::from(dx), i32::from(dz)));
        }
    }
    chunks.len() as i32
}

#[derive(Default)]
struct NaturalSpawnChunkCache {
    player_chunks: Vec<Vector2<i32>>,
    count: i32,
}

impl NaturalSpawnChunkCache {
    fn count(&mut self, mut player_chunks: Vec<Vector2<i32>>) -> i32 {
        player_chunks.sort_unstable_by_key(|pos| (pos.x, pos.y));
        player_chunks.dedup();
        if self.player_chunks != player_chunks {
            self.count = natural_spawn_chunk_count(player_chunks.iter().copied());
            self.player_chunks = player_chunks;
        }
        self.count
    }
}

/// Vanilla `ServerChunkCache.tickChunks` gates persistent categories on game
/// time, so daylight changes do not shift the 400-tick schedule. Bukkit replaces the 400 with
/// the animal (creature) `ticks-per-spawns`.
fn spawn_persistent(world: &World) -> bool {
    world.spawns_category_this_tick(&MobCategory::CREATURE)
}

fn spawn_list_for_tick(
    world: &World,
    spawn_state: &SpawnState,
    spawn_mobs: bool,
    spawn_enemies: bool,
) -> Vec<&'static MobCategory> {
    let spawn_passives = spawn_persistent(world) && spawn_mobs;
    natural_spawner::get_filtered_spawning_categories(
        world,
        spawn_state,
        spawn_mobs,
        spawn_enemies,
        spawn_passives,
    )
}

pub struct WorldPortal(pub Arc<World>);

// Pure Beauty :cap:
impl WorldPortalExt for WorldPortal {
    fn world_name(&self) -> &str {
        self.0.plugin_name()
    }

    fn can_place_at(
        &self,
        block: &pumpkin_data::Block,
        state: &BlockState,
        block_accessor: &dyn BlockAccessor,
        block_pos: &BlockPos,
    ) -> bool {
        self.0.block_registry.can_place_at(
            None,
            None,
            block_accessor,
            None,
            block,
            state,
            block_pos,
            None,
            None,
        )
    }

    fn mirror(&self, block: &Block, state_id: BlockStateId, mirror: Mirror) -> &'static BlockState {
        self.0.block_registry.mirror(block, state_id, mirror)
    }

    fn rotate(
        &self,
        block: &Block,
        state_id: BlockStateId,
        rotation: Rotation,
    ) -> &'static BlockState {
        self.0.block_registry.rotate(block, state_id, rotation)
    }

    fn spawn_mobs_for_chunk_generation(
        &self,
        cache: &mut dyn GenerationCache,
        biome: &'static Biome,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        natural_spawner::spawn_mobs_for_chunk_generation(&self.0, cache, biome, chunk_x, chunk_z);
    }

    fn spawn_structure_entities(&self, entities: Vec<(NbtCompound, &'static Biome, bool)>) {
        for (mut nbt, biome, finalize) in entities {
            nbt.child_tags.remove("UUID");
            if let Some(entity) = load_static_entity_from_nbt(&nbt, Vector3::default(), &self.0) {
                // Vanilla's `finalizeEntities`: data-marker mobs and templates placed with it
                // run `finalizeSpawn`; igloo, end city and mineshaft entities do not.
                if finalize {
                    crate::entity::mob::spawn::finalize_spawn(
                        &entity,
                        &self.0,
                        crate::entity::mob::spawn::EntitySpawnReason::Structure,
                        None,
                    );
                    // The chunk's own biome, which the world cannot see yet.
                    if let Some(mob) = entity.get_mob() {
                        mob.finalize_spawn_in_biome(biome);
                    }
                }
                self.0.spawn_entity(entity);
            }
        }
    }
}

struct CubicCurve {
    a: f32,
    b: f32,
    c: f32,
}

impl CubicCurve {
    fn new(v1: f32, v2: f32) -> Self {
        Self {
            a: 3.0 * v1 - 3.0 * v2 + 1.0,
            b: -6.0 * v1 + 3.0 * v2,
            c: 3.0 * v1,
        }
    }

    fn sample(&self, t: f32) -> f32 {
        ((self.a * t + self.b) * t + self.c) * t
    }

    fn sample_gradient(&self, t: f32) -> f32 {
        (3.0 * self.a * t + 2.0 * self.b) * t + self.c
    }
}

/// Calculates the celestial (sun) angle fraction in `[0.0, 1.0]`.
/// Matches vanilla 26.2 `EnvironmentAttributes.SUN_ANGLE` easing with `symmetricCubicBezier(0.362, 0.241)`.
#[must_use]
pub fn calculate_celestial_angle(time_of_day: i64) -> f32 {
    let ticks = time_of_day.rem_euclid(24000);
    let alpha = if ticks < 6000 {
        (ticks + 18000) as f32 / 24000.0
    } else {
        (ticks - 6000) as f32 / 24000.0
    };

    let x_curve = CubicCurve::new(0.362, 0.638);
    let y_curve = CubicCurve::new(0.241, 0.759);

    let mut t = alpha;
    let mut solved = false;
    for _ in 0..4 {
        let error = x_curve.sample(t) - alpha;
        if error.abs() < 1e-5 {
            solved = true;
            break;
        }
        let gradient = x_curve.sample_gradient(t);
        if gradient < 1e-5 {
            break;
        }
        t -= (error / gradient).clamp(-0.25, 0.25);
    }

    if !solved {
        let mut t0 = 0.0f32;
        let mut t1 = 1.0f32;
        for _ in 0..64 {
            if t0 >= t1 {
                break;
            }
            let error = x_curve.sample(t) - alpha;
            if error.abs() < 1e-5 {
                break;
            }
            if error < 0.0 {
                t0 = t;
            } else {
                t1 = t;
            }
            t = f32::midpoint(t1, t0);
        }
    }

    y_curve.sample(t)
}

fn saving_vehicle(entity: &dyn EntityBase) -> Option<Arc<dyn EntityBase>> {
    entity
        .get_entity()
        .get_vehicle()
        .filter(|vehicle| vehicle.get_player().is_none() && !vehicle.get_entity().is_removed())
}

fn is_saved_as_passenger(entity: &dyn EntityBase) -> bool {
    saving_vehicle(entity).is_some()
}

fn saved_chunk_pos(entity: &dyn EntityBase) -> Vector2<i32> {
    saving_vehicle(entity).map_or_else(
        || entity.get_entity().chunk_pos.load(),
        |vehicle| saved_chunk_pos(vehicle.as_ref()),
    )
}

/// A live chunk's records were already spawned, so `fresh` replaces them. Otherwise the
/// records are the only copy of unspawned entities, so they stay and are only replaced by UUID.
fn merge_entity_records(data: &mut Vec<NbtCompound>, live: bool, fresh: Vec<NbtCompound>) {
    if live {
        *data = fresh;
        return;
    }

    for record in fresh {
        if let Some(uuid) = record.get_uuid("UUID") {
            data.retain(|existing| existing.get_uuid("UUID") != Some(uuid));
        }
        data.push(record);
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_data::{
        Block,
        block_properties::{ChestLikeProperties, ChestType, HorizontalFacing},
    };
    use pumpkin_nbt::compound::NbtCompound;
    use pumpkin_util::math::position::BlockPos;
    use pumpkin_util::math::vector2::Vector2;
    use uuid::Uuid;

    use super::{
        NaturalSpawnChunkCache, bedrock_block_breaking_rate, bedrock_chest_block_actor,
        merge_entity_records, natural_spawn_chunk_count, spawn_list_for_tick,
    };

    fn record(uuid: Option<Uuid>, id: &str) -> NbtCompound {
        let mut nbt = NbtCompound::new();
        nbt.put_string("id", id.to_string());
        if let Some(uuid) = uuid {
            nbt.put_uuid("UUID", uuid);
        }
        nbt
    }

    fn ids(data: &[NbtCompound]) -> Vec<&str> {
        data.iter()
            .filter_map(|record| record.get_string("id"))
            .collect()
    }

    /// Sky light under a new roof spreads in from the open side (vanilla 14, 13, ...), and a
    /// one-layer snow block lets full sky light straight through.
    #[tokio::test]
    async fn sky_light_fills_in_under_a_roof_and_passes_thin_snow()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::ai::test_support::world;
        use pumpkin_util::math::vector2::Vector2;
        use pumpkin_world::chunk::{ChunkData, ChunkLight, format::LightContainer};
        use pumpkin_world::world::BlockFlags;

        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        for x in -1..=0 {
            for z in -1..=0 {
                let chunk = ChunkData::empty_sync(x, z);
                // An empty open-air chunk: full sky light everywhere.
                let sections = chunk.section.count;
                *chunk
                    .light_engine
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = ChunkLight {
                    sky_light: (0..sections)
                        .map(|_| LightContainer::new_filled(15))
                        .collect(),
                    block_light: (0..sections)
                        .map(|_| LightContainer::new_empty(0))
                        .collect(),
                };
                world.level.loaded_chunks.insert(Vector2::new(x, z), chunk);
            }
        }
        for x in 0..=8 {
            for z in -3..=3 {
                world.set_block_state(
                    &BlockPos::new(x, 70, z),
                    Block::STONE.default_state.id,
                    BlockFlags::NOTIFY_ALL,
                );
            }
        }
        world.set_block_state(
            &BlockPos::new(-6, 63, 0),
            Block::STONE.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        world.set_block_state(
            &BlockPos::new(-6, 64, 0),
            Block::SNOW.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );

        let under_roof: Vec<u8> = (-1..=2)
            .map(|x| world.get_sky_light_level(&BlockPos::new(x, 68, 0)))
            .collect();
        let in_snow = world.get_sky_light_level(&BlockPos::new(-6, 64, 0));
        world.level.shutdown().await;

        assert_eq!(under_roof, [15, 14, 13, 12]);
        assert_eq!(in_snow, 15);
        Ok(())
    }

    #[test]
    fn merge_entity_records_replaces_everything_in_a_live_chunk() {
        let stale = Uuid::from_u128(1);
        let fresh = Uuid::from_u128(2);
        let mut data = vec![record(Some(stale), "minecraft:piglin")];

        merge_entity_records(
            &mut data,
            true,
            vec![record(Some(fresh), "minecraft:zombie")],
        );

        assert_eq!(ids(&data), ["minecraft:zombie"]);
        assert_eq!(data[0].get_uuid("UUID"), Some(fresh));
    }

    #[test]
    fn merge_entity_records_empties_a_live_chunk_with_no_entities_left() {
        let mut data = vec![
            record(Some(Uuid::from_u128(1)), "minecraft:piglin"),
            record(Some(Uuid::from_u128(2)), "minecraft:zombie"),
        ];

        merge_entity_records(&mut data, true, Vec::new());

        assert!(data.is_empty());
    }

    #[test]
    fn merge_entity_records_keeps_unspawned_records_of_a_dormant_chunk() {
        let dormant = Uuid::from_u128(1);
        let mut data = vec![record(Some(dormant), "minecraft:piglin")];

        merge_entity_records(
            &mut data,
            false,
            vec![record(Some(Uuid::from_u128(2)), "minecraft:zombie")],
        );

        assert_eq!(ids(&data), ["minecraft:piglin", "minecraft:zombie"]);
    }

    #[test]
    fn merge_entity_records_replaces_a_same_uuid_record_of_a_dormant_chunk() {
        let shared = Uuid::from_u128(1);
        let mut data = vec![
            record(Some(shared), "minecraft:piglin"),
            record(Some(Uuid::from_u128(2)), "minecraft:zombie"),
        ];

        merge_entity_records(
            &mut data,
            false,
            vec![record(Some(shared), "minecraft:hoglin")],
        );

        assert_eq!(ids(&data), ["minecraft:zombie", "minecraft:hoglin"]);
        assert_eq!(
            data.iter()
                .filter(|r| r.get_uuid("UUID") == Some(shared))
                .count(),
            1
        );
    }

    #[test]
    fn merge_entity_records_never_matches_a_record_without_a_uuid() {
        let mut data = vec![record(None, "minecraft:piglin")];

        merge_entity_records(&mut data, false, vec![record(None, "minecraft:zombie")]);

        assert_eq!(ids(&data), ["minecraft:piglin", "minecraft:zombie"]);
    }

    #[test]
    fn merge_entity_records_is_idempotent_on_a_dormant_chunk() {
        let uuid = Uuid::from_u128(1);
        let mut data = Vec::new();

        for _ in 0..3 {
            merge_entity_records(
                &mut data,
                false,
                vec![record(Some(uuid), "minecraft:piglin")],
            );
        }

        assert_eq!(ids(&data), ["minecraft:piglin"]);
    }

    #[test]
    fn a_shapeless_block_never_stops_a_ray() {
        // The ray always starts inside a block, usually air, and that block must not
        // count as a hit or every raycast would stop where it began.
        let pos = BlockPos::new(10, 64, 10);
        let from = pumpkin_util::math::vector3::Vector3::new(10.5, 64.5, 10.5);
        let to = pumpkin_util::math::vector3::Vector3::new(20.5, 64.5, 10.5);

        assert!(
            super::World::clip_outline_shapes(Block::AIR.default_state, &pos, from, to).is_none()
        );
        assert!(
            super::World::clip_outline_shapes(Block::STONE.default_state, &pos, from, to).is_some()
        );
    }

    #[test]
    fn bedrock_block_breaking_rate_uses_progress_per_tick() {
        assert_eq!(bedrock_block_breaking_rate(0.0), 0);
        assert_eq!(bedrock_block_breaking_rate(1.0 / 30.0), 2_184);
        assert_eq!(bedrock_block_breaking_rate(1.0), 65_535);
    }

    #[test]
    fn bedrock_double_chest_block_actor_identifies_pair_and_lead() {
        let position = BlockPos::new(5, 64, 7);
        let properties = ChestLikeProperties {
            facing: HorizontalFacing::North,
            r#type: ChestType::Right,
            waterlogged: false,
        };
        let actor =
            bedrock_chest_block_actor(properties.to_state_id(&Block::CHEST), position).unwrap();

        assert_eq!(actor.get_int("pairx"), Some(4));
        assert_eq!(actor.get_int("pairz"), Some(7));
        assert_eq!(actor.get_bool("pairlead"), Some(true));
    }

    #[test]
    fn game_rules_registry() {
        use pumpkin_data::game_rules::{GameRule, GameRuleRegistry, GameRuleValue};

        let mut registry = GameRuleRegistry::default();
        match registry.get(&GameRule::KeepInventory) {
            GameRuleValue::Bool(v) => assert!(!v),
            GameRuleValue::Int(_) => panic!("expected bool"),
        }

        match registry.get_mut(&GameRule::KeepInventory) {
            GameRuleValue::Bool(v) => *v = true,
            GameRuleValue::Int(_) => panic!("expected bool"),
        }

        match registry.get(&GameRule::KeepInventory) {
            GameRuleValue::Bool(v) => assert!(v),
            GameRuleValue::Int(_) => panic!("expected bool"),
        }

        match registry.get(&GameRule::RandomTickSpeed) {
            GameRuleValue::Int(v) => assert_eq!(*v, 3),
            GameRuleValue::Bool(_) => panic!("expected int"),
        }

        match registry.get_mut(&GameRule::RandomTickSpeed) {
            GameRuleValue::Int(v) => *v = 20,
            GameRuleValue::Bool(_) => panic!("expected int"),
        }

        match registry.get(&GameRule::RandomTickSpeed) {
            GameRuleValue::Int(v) => assert_eq!(*v, 20),
            GameRuleValue::Bool(_) => panic!("expected int"),
        }
    }

    #[tokio::test]
    async fn listener_collision_changes_in_ticking_chunks_invalidate_nearby_routes()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::{
            Entity,
            ai::{
                pathfinder::{Navigator, node::Node, path::Path},
                test_support::world,
            },
            passive::cow::CowEntity,
        };
        use pumpkin_data::entity::EntityType;
        use pumpkin_util::math::{vector2::Vector2, vector3::Vector3};
        use pumpkin_world::{chunk::ChunkData, world::BlockFlags};
        use std::sync::Arc;

        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .world_age = 21;
        let chunk = Vector2::new(0, 0);
        world
            .level
            .loaded_chunks
            .insert(chunk, ChunkData::empty_sync(0, 0));
        let cow = CowEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::COW,
        ));
        cow.mob_entity.set_no_ai(true);
        let mut route = Path::new(
            vec![
                Node::new(BlockPos::new(0, 64, 0)),
                Node::new(BlockPos::new(4, 64, 0)),
                Node::new(BlockPos::new(8, 64, 0)),
            ],
            BlockPos::new(8, 64, 0),
            true,
        );
        route.set_next_node_index(1);
        {
            let mut nav = cow
                .mob_entity
                .navigator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *nav = Navigator::flying();
            nav.move_to_path(Some(route), 1.0, &cow.mob_entity.living_entity)
        };
        world.entities.store(Arc::new(vec![cow.clone()]));
        let next_node_index = || {
            cow.mob_entity
                .navigator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_path()
                .map(Path::get_next_node_index)
        };
        let near = BlockPos::new(4, 64, 0);
        let flags = BlockFlags::NOTIFY_LISTENERS
            | BlockFlags::SKIP_BLOCK_ADDED_CALLBACK
            | BlockFlags::UPDATE_KNOWN_SHAPE;
        world.set_block_state(&near, Block::STONE.default_state.id, flags);
        assert_eq!(next_node_index(), Some(1));
        world
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(chunk);
        world.update_active_chunks();
        world.set_block_state(&near, Block::DIRT.default_state.id, flags);
        world.set_block_state(
            &near,
            Block::AIR.default_state.id,
            flags & !BlockFlags::NOTIFY_LISTENERS,
        );
        world.set_block_state(
            &BlockPos::new(15, 64, 0),
            Block::STONE.default_state.id,
            flags,
        );
        assert_eq!(next_node_index(), Some(1));
        world.set_block_state(&near, Block::STONE.default_state.id, flags);
        let index = next_node_index();
        world.level.shutdown().await;
        assert_eq!(index, Some(0));
        assert!(cow.mob_entity.is_no_ai());
        Ok(())
    }
    #[tokio::test]
    async fn removal_clears_brain_memories_after_unload_serialization()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::{
            Entity, EntityBase, RemovalReason,
            ai::{
                brain::memory::{GlobalPos, types},
                test_support::world,
            },
            passive::cow::CowEntity,
        };
        use pumpkin_data::{dimension::Dimension, entity::EntityType};
        use pumpkin_util::math::{vector2::Vector2, vector3::Vector3};
        use std::sync::Arc;
        for unload in [false, true] {
            let folder = tempfile::tempdir()?;
            let world = world(&folder);
            let cow = CowEntity::new(Entity::new(
                world.clone(),
                Vector3::new(0.5, 64.0, 0.5),
                &EntityType::COW,
            ));
            cow.mob_entity.with_brain(cow.as_ref(), |brain| {
                brain.register_memory(types::HOME.id());
                brain.set(
                    types::HOME,
                    GlobalPos::new(&Dimension::OVERWORLD, BlockPos::new(3, 64, 4)),
                );
            });
            world.entities.store(Arc::new(vec![cow.clone()]));
            if unload {
                world.remove_entities_in_chunks([Vector2::new(0, 0)]).await;
                let chunk = world.level.get_entity_chunk(Vector2::new(0, 0)).await;
                let saved_home = {
                    let records = chunk
                        .data
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    records
                        .first()
                        .and_then(|record| record.get_compound("Brain"))
                        .and_then(|brain| brain.get_compound("memories"))
                        .is_some_and(|memories| memories.get(types::HOME.id().name()).is_some())
                };
                assert!(saved_home);
                assert!(
                    cow.get_entity().removal_reason.load() == Some(RemovalReason::UnloadedToChunk)
                );
                cow.get_entity().remove();
                assert!(
                    cow.get_entity().removal_reason.load() == Some(RemovalReason::UnloadedToChunk)
                );
            } else {
                cow.get_entity().remove();
            }
            let retained_memory = cow.mob_entity.with_brain(cow.as_ref(), |brain| {
                brain.has_memory_value(types::HOME.id())
            });
            assert!(!retained_memory);
            assert!(cow.get_entity().is_removed());
            assert!(world.get_entity_by_id(cow.get_entity().entity_id).is_none());
            world.level.shutdown().await;
        }
        Ok(())
    }
    #[tokio::test]
    async fn removing_a_wither_clears_its_bossbar_registration_without_dropping_loot()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::{
            Entity, EntityBase, ai::test_support::world, boss::wither::WitherEntity,
        };
        use pumpkin_data::entity::EntityType;
        use pumpkin_util::math::vector3::Vector3;
        use std::sync::Arc;
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let wither = WitherEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::WITHER,
        ));
        wither
            .bossbar_players
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(uuid::Uuid::new_v4());
        world.entities.store(Arc::new(vec![wither.clone()]));
        wither.get_entity().remove();
        let empty = wither
            .bossbar_players
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty();
        let no_entities = world.entities.load().is_empty();
        world.level.shutdown().await;
        assert!(empty);
        assert!(no_entities);
        Ok(())
    }

    #[test]
    fn natural_spawn_cap_uses_fixed_eight_chunk_radius() {
        assert_eq!(
            natural_spawn_chunk_count([Vector2::new(0, 0)].into_iter()),
            289
        );
        assert_eq!(
            natural_spawn_chunk_count([Vector2::new(0, 0), Vector2::new(1, 0)].into_iter()),
            306
        );
    }

    #[test]
    fn natural_spawn_chunk_cache_invalidates_when_players_move() {
        let mut cache = NaturalSpawnChunkCache::default();
        assert_eq!(cache.count(vec![Vector2::new(0, 0)]), 289);
        assert_eq!(
            cache.count(vec![Vector2::new(0, 0), Vector2::new(1, 0)]),
            306
        );
        assert_eq!(cache.count(vec![Vector2::new(1, 0)]), 289);
    }

    #[tokio::test]
    async fn passive_cadence_selects_persistent_categories_by_world_age()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::world::natural_spawner::SpawnState;
        use pumpkin_data::entity::MobCategory;

        let folder = tempfile::tempdir()?;
        let world = crate::entity::ai::test_support::world(&folder);
        let mut state = SpawnState::empty();
        state.set_spawnable_chunk_count(289);

        world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .load_from(400, 1);
        let categories = spawn_list_for_tick(&world, &state, true, false);
        assert!(
            !categories
                .iter()
                .any(|category| category.id == MobCategory::CREATURE.id)
        );

        world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .load_from(1, 400);
        let categories = spawn_list_for_tick(&world, &state, true, false);
        assert!(
            categories
                .iter()
                .any(|category| category.id == MobCategory::CREATURE.id)
        );

        world.level.shutdown().await;
        Ok(())
    }
}
