//! Vanilla `EnderDragonFight` and `DragonRespawnStage`: the dragon's lifecycle, its boss bar,
//! the crystals on the spikes, gateways, the exit portal and the respawn ritual.

use std::sync::{Arc, Mutex};
use tracing::{debug, info};
use uuid::Uuid;

use pumpkin_data::fluid::Fluid;
use pumpkin_data::{Block, entity::EntityType, world::WorldEvent};
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::{
    math::{boundingbox::BoundingBox, position::BlockPos, vector2::Vector2, vector3::Vector3},
    text::TextComponent,
};
use pumpkin_world::chunk::ChunkHeightmapType;
use pumpkin_world::chunk_system::ChunkLoading;
use pumpkin_world::generation::feature::features::end_spike::JavaRandom;
use pumpkin_world::world::BlockFlags;

use super::{
    World,
    bossbar::{Bossbar, BossbarColor, BossbarDivisions, BossbarFlags},
};
use crate::entity::boss::ender_dragon::EnderDragonEntity;
use crate::entity::boss::ender_dragon::phase::EnderDragonPhase;
use crate::entity::{Entity, EntityBase, decoration::end_crystal::EndCrystalEntity};

pub const MAX_TICKS_BEFORE_DRAGON_RESPAWN: i32 = 1200;
pub const TIME_BETWEEN_CRYSTAL_SCANS: i32 = 100;
pub const TIME_BETWEEN_PLAYER_SCANS: i32 = 20;
pub const ARENA_SIZE_CHUNKS: i32 = 8;
pub const ARENA_TICKET_LEVEL: i32 = 9;
pub const GATEWAY_COUNT: usize = 20;
pub const GATEWAY_DISTANCE: f64 = 96.0;
pub const GATEWAY_Y: i32 = 75;
pub const DRAGON_SPAWN_Y: i32 = 128;
pub const ARENA_RADIUS: f64 = 192.0;
pub const EVENT_DISPLAY_NAME: &str = "entity.minecraft.ender_dragon";
/// The saved data the fight is kept in (`data/minecraft/ender_dragon_fight.dat` of the End).
pub const SAVED_DATA: &str = "ender_dragon_fight";
/// `DragonRespawnStage`'s beam and roar target, which ignores the fight's origin.
const RESPAWN_TARGET: BlockPos = BlockPos::new(0, 128, 0);

pub use pumpkin_world::generation::feature::features::end_spike::Spike as EndSpike;

/// Vanilla `DragonRespawnStage`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragonRespawnStage {
    Start,
    PreparingToSummonPillars,
    SummoningPillars,
    SummoningDragon,
    End,
}

impl DragonRespawnStage {
    const NAMES: [(Self, &'static str); 5] = [
        (Self::Start, "start"),
        (
            Self::PreparingToSummonPillars,
            "preparing_to_summon_pillars",
        ),
        (Self::SummoningPillars, "summoning_pillars"),
        (Self::SummoningDragon, "summoning_dragon"),
        (Self::End, "end"),
    ];

    #[must_use]
    pub fn serialized_name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(stage, _)| *stage == self)
            .map_or("start", |(_, name)| name)
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(stage, _)| *stage)
    }
}

pub struct DragonFight {
    // Saved (vanilla `EnderDragonFight.CODEC`).
    pub needs_state_scanning: bool,
    pub dragon_killed: bool,
    pub previously_killed: bool,
    pub respawn_stage: Option<DragonRespawnStage>,
    pub respawn_time: i32,
    pub dragon_uuid: Option<Uuid>,
    pub exit_portal_location: Option<BlockPos>,
    pub gateways: Vec<i32>,
    pub respawn_crystals: Vec<Uuid>,

    pub origin: BlockPos,
    pub skip_arena_loaded_check: bool,
    pub alive_crystals: i32,
    ticks_since_dragon_seen: i32,
    ticks_since_crystals_scanned: i32,
    ticks_since_last_player_scan: i32,
    /// Whether the `DRAGON` chunk ticket at the origin is held.
    arena_ticket: bool,

    // Vanilla `ServerBossEvent`.
    bossbar_uuid: Uuid,
    bossbar_players: Vec<Uuid>,
    bossbar_visible: bool,
    bossbar_progress: f32,
    bossbar_name: TextComponent,
}

impl Default for DragonFight {
    fn default() -> Self {
        Self::new()
    }
}

fn uuid_to_ints(uuid: Uuid) -> Vec<i32> {
    let (most, least) = uuid.as_u64_pair();
    vec![
        (most >> 32) as i32,
        most as i32,
        (least >> 32) as i32,
        least as i32,
    ]
}

fn uuid_from_ints(ints: &[i32]) -> Option<Uuid> {
    let [a, b, c, d] = ints else {
        return None;
    };
    let most = (u64::from(*a as u32) << 32) | u64::from(*b as u32);
    let least = (u64::from(*c as u32) << 32) | u64::from(*d as u32);
    Some(Uuid::from_u64_pair(most, least))
}

fn int_list(tag: &NbtTag) -> Option<Vec<i32>> {
    match tag {
        NbtTag::IntArray(ints) => Some(ints.clone()),
        NbtTag::List(list) => list
            .iter()
            .map(|tag| match tag {
                NbtTag::Int(value) => Some(*value),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// Vanilla `Util.shuffle` with a `RandomSource.createThreadLocalInstance(seed)`.
fn shuffled_gateways(seed: u64) -> Vec<i32> {
    let mut gateways: Vec<i32> = (0..GATEWAY_COUNT as i32).collect();
    let mut random = JavaRandom::new(seed);
    for i in (2..=gateways.len()).rev() {
        let swap_to = random.next_i32(i as i32) as usize;
        gateways.swap(i - 1, swap_to);
    }
    gateways
}

/// Vanilla `Level.removeBlock`: the block's fluid stays.
fn remove_block(world: &Arc<World>, pos: &BlockPos) {
    let left = Fluid::fluid_state_of(world.get_block_state_id(pos))
        .1
        .block_state_id;
    world.set_block_state(pos, left, BlockFlags::NOTIFY_ALL);
}

impl DragonFight {
    #[must_use]
    pub fn new() -> Self {
        Self {
            needs_state_scanning: true,
            dragon_killed: false,
            previously_killed: false,
            respawn_stage: None,
            respawn_time: 0,
            dragon_uuid: None,
            exit_portal_location: None,
            gateways: Vec::new(),
            respawn_crystals: Vec::new(),
            origin: BlockPos::new(0, 0, 0),
            skip_arena_loaded_check: false,
            alive_crystals: 0,
            ticks_since_dragon_seen: 0,
            ticks_since_crystals_scanned: 0,
            ticks_since_last_player_scan: 21,
            arena_ticket: false,
            bossbar_uuid: Uuid::new_v4(),
            bossbar_players: Vec::new(),
            bossbar_visible: true,
            bossbar_progress: 1.0,
            bossbar_name: TextComponent::translate(EVENT_DISPLAY_NAME, Vec::<TextComponent>::new()),
        }
    }

    /// Vanilla `EnderDragonFight.CODEC`, with its defaults for what is missing.
    #[must_use]
    pub fn from_nbt(nbt: Option<&NbtCompound>) -> Self {
        let mut fight = Self::new();
        let Some(nbt) = nbt else {
            return fight;
        };
        fight.needs_state_scanning = nbt.get_bool("needs_state_scanning").unwrap_or(true);
        fight.dragon_killed = nbt.get_bool("dragon_killed").unwrap_or(false);
        fight.previously_killed = nbt.get_bool("previously_killed").unwrap_or(false);
        fight.respawn_stage = nbt
            .get_string("respawn_stage")
            .and_then(DragonRespawnStage::from_name);
        fight.respawn_time = nbt.get_int("respawn_time").unwrap_or(0);
        fight.dragon_uuid = nbt.get_int_array("dragon_uuid").and_then(uuid_from_ints);
        fight.exit_portal_location =
            nbt.get_int_array("exit_portal_location")
                .and_then(|pos| match pos {
                    [x, y, z] => Some(BlockPos::new(*x, *y, *z)),
                    _ => None,
                });
        fight.gateways = nbt.get("gateways").and_then(int_list).unwrap_or_default();
        fight.respawn_crystals = nbt
            .get_list("respawn_crystals")
            .unwrap_or_default()
            .iter()
            .filter_map(|tag| int_list(tag).as_deref().and_then(uuid_from_ints))
            .collect();
        fight
    }

    #[must_use]
    pub fn to_nbt(&self) -> NbtCompound {
        let mut nbt = NbtCompound::new();
        nbt.put_bool("needs_state_scanning", self.needs_state_scanning);
        nbt.put_bool("dragon_killed", self.dragon_killed);
        nbt.put_bool("previously_killed", self.previously_killed);
        if let Some(stage) = self.respawn_stage {
            nbt.put_string("respawn_stage", stage.serialized_name().to_string());
        }
        nbt.put_int("respawn_time", self.respawn_time);
        if let Some(uuid) = self.dragon_uuid {
            nbt.put("dragon_uuid", NbtTag::IntArray(uuid_to_ints(uuid)));
        }
        if let Some(pos) = self.exit_portal_location {
            nbt.put(
                "exit_portal_location",
                NbtTag::IntArray(vec![pos.0.x, pos.0.y, pos.0.z]),
            );
        }
        nbt.put("gateways", NbtTag::IntArray(self.gateways.clone()));
        if !self.respawn_crystals.is_empty() {
            nbt.put_list(
                "respawn_crystals",
                self.respawn_crystals
                    .iter()
                    .map(|uuid| NbtTag::IntArray(uuid_to_ints(*uuid)))
                    .collect(),
            );
        }
        nbt
    }

    /// The End's fight from its saved data, inited with the world seed (vanilla `ServerLevel`).
    #[must_use]
    pub fn load(level: &pumpkin_world::level::Level) -> Self {
        let saved = pumpkin_world::world_info::data_files::read_saved_data(
            &level.level_folder.dim_folder,
            SAVED_DATA,
        )
        .map(|(data, _)| data);
        let mut fight = Self::from_nbt(saved.as_ref());
        fight.init(level.seed.0, BlockPos::new(0, 0, 0));
        fight
    }

    /// Vanilla `init`: the gateways are shuffled once, from the world seed.
    pub fn init(&mut self, seed: u64, origin: BlockPos) {
        self.origin = origin;
        if self.gateways.is_empty() {
            self.gateways = shuffled_gateways(seed);
        }
    }

    pub const fn skip_arena_loaded_check(&mut self) {
        self.skip_arena_loaded_check = true;
    }

    #[must_use]
    pub fn get_spikes(world: &World) -> [EndSpike; 10] {
        pumpkin_world::generation::feature::features::end_spike::EndSpikeFeature::get_spikes_for_seed(
            world.level.seed.0,
        )
    }

    /// Vanilla `EndSpike.getTopBoundingBox`.
    fn spike_box(spike: &EndSpike) -> BoundingBox {
        BoundingBox::new(
            Vector3::new(
                f64::from(spike.center_x - spike.radius),
                -2032.0,
                f64::from(spike.center_z - spike.radius),
            ),
            Vector3::new(
                f64::from(spike.center_x + spike.radius),
                2031.0,
                f64::from(spike.center_z + spike.radius),
            ),
        )
    }

    fn crystals_in(world: &World, area: &BoundingBox) -> Vec<Arc<dyn EntityBase>> {
        world
            .get_all_at_box(area)
            .into_iter()
            .filter(|entity| {
                entity.get_entity().entity_type == &EntityType::END_CRYSTAL
                    && !entity.get_entity().is_removed()
            })
            .collect()
    }

    /// The living dragons of the world, vanilla `ServerLevel.getDragons`.
    fn dragons(world: &World) -> Vec<Arc<dyn EntityBase>> {
        world
            .entities
            .load()
            .iter()
            .filter(|entity| {
                entity.get_entity().entity_type == &EntityType::ENDER_DRAGON
                    && !entity.get_entity().is_removed()
                    && entity
                        .get_living_entity()
                        .is_some_and(|living| !living.is_dead_or_dying())
            })
            .cloned()
            .collect()
    }

    // ── Tick ─────────────────────────────────────────────────────────────────

    /// Vanilla `tick`. Crystals the fight itself blew up while it held its lock are counted first.
    pub fn tick(fight_mutex: &Mutex<Self>, world: &Arc<World>) {
        let pending = std::mem::take(
            &mut *world
                .dragon_fight_pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        let mut fight = fight_mutex
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for crystal in pending {
            fight.on_crystal_destroyed(world, crystal);
        }

        let visible = !fight.dragon_killed;
        fight.set_bossbar_visible(world, visible);
        fight.ticks_since_last_player_scan += 1;
        if fight.ticks_since_last_player_scan >= TIME_BETWEEN_PLAYER_SCANS {
            fight.update_players(world);
            fight.ticks_since_last_player_scan = 0;
        }

        if fight.bossbar_players.is_empty() {
            fight.set_arena_ticket(world, false);
            return;
        }
        fight.set_arena_ticket(world, true);
        if !fight.is_arena_loaded(world) {
            return;
        }
        if fight.needs_state_scanning {
            fight.scan_state(world);
            fight.needs_state_scanning = false;
        }

        if let Some(stage) = fight.respawn_stage {
            let crystals: Vec<Arc<dyn EntityBase>> = fight
                .respawn_crystals
                .iter()
                .filter_map(|uuid| world.get_entity_by_uuid(*uuid))
                .filter(|entity| entity.get_entity().entity_type == &EntityType::END_CRYSTAL)
                .collect();
            if crystals.is_empty() {
                fight.abort_respawn_sequence(world);
                return;
            }
            // Vanilla `respawnStage.tick(..., this.respawnTime++)`: a stage change inside resets
            // the time to 0 after the increment.
            let time = fight.respawn_time;
            fight.respawn_time += 1;
            fight.tick_respawn_stage(world, stage, &crystals, time);
        }

        if !fight.dragon_killed {
            fight.ticks_since_dragon_seen += 1;
            if fight.dragon_uuid.is_none()
                || fight.ticks_since_dragon_seen >= MAX_TICKS_BEFORE_DRAGON_RESPAWN
            {
                fight.find_or_create_dragon(world);
                fight.ticks_since_dragon_seen = 0;
            }
            fight.ticks_since_crystals_scanned += 1;
            if fight.ticks_since_crystals_scanned >= TIME_BETWEEN_CRYSTAL_SCANS {
                fight.update_crystal_count(world);
                fight.ticks_since_crystals_scanned = 0;
            }
        }
    }

    /// Vanilla's `DRAGON` ticket, radius 9 around chunk (0, 0), while players are near.
    fn set_arena_ticket(&mut self, world: &World, held: bool) {
        if self.arena_ticket == held {
            return;
        }
        self.arena_ticket = held;
        let level = ChunkLoading::FULL_CHUNK_LEVEL - ARENA_TICKET_LEVEL as i8;
        let mut loading = world
            .level
            .chunk_loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held {
            loading.add_ticket(Vector2::new(0, 0), level);
        } else {
            loading.remove_ticket(Vector2::new(0, 0), level);
        }
        loading.send_change();
    }

    // ── State scanning ────────────────────────────────────────────────────────

    /// Vanilla `scanState`: works out a world's fight from what is in it.
    pub fn scan_state(&mut self, world: &Arc<World>) {
        info!("Scanning for legacy world dragon fight...");
        let active_portal_exists = Self::has_active_exit_portal(world);
        if active_portal_exists {
            info!("Found that the dragon has been killed in this world already.");
            self.previously_killed = true;
        } else {
            info!("Found that the dragon has not yet been killed in this world.");
            self.previously_killed = false;
            if self.find_exit_portal(world).is_none() {
                self.spawn_exit_portal(world, false);
            }
        }

        let dragons = Self::dragons(world);
        if let Some(dragon) = dragons.first() {
            self.dragon_uuid = Some(dragon.get_entity().entity_uuid);
            info!(
                "Found that there's a dragon still alive ({:?})",
                self.dragon_uuid
            );
            self.dragon_killed = false;
            if !active_portal_exists {
                info!("But we didn't have a portal, let's remove it.");
                dragon.get_entity().remove();
                self.dragon_uuid = None;
            }
        } else {
            self.dragon_killed = true;
        }

        if !self.previously_killed && self.dragon_killed {
            self.dragon_killed = false;
        }
    }

    /// Vanilla `hasActiveExitPortal`: an end portal block entity in the chunks around (0, 0).
    pub fn has_active_exit_portal(world: &Arc<World>) -> bool {
        for cx in -8i32..=8 {
            for cz in -8i32..=8 {
                let entities = world
                    .block_entities
                    .get(&Vector2::new(cx, cz))
                    .map(|m| m.values().cloned().collect::<Vec<_>>());
                if entities.is_some_and(|list| {
                    list.iter().any(|be| {
                        be.as_any()
                            .is::<crate::block::entities::end_portal::EndPortalBlockEntity>()
                    })
                }) {
                    return true;
                }
            }
        }
        false
    }

    /// The exit portal pattern (`exitPortalPattern`), at the centre of its rim layer.
    fn matches_exit_portal_pattern(world: &Arc<World>, pos: BlockPos) -> bool {
        let check = |dx: i32, dy: i32, dz: i32| -> bool {
            let p = BlockPos::new(pos.0.x + dx, pos.0.y + dy, pos.0.z + dz);
            world.get_block(&p) == &Block::BEDROCK
        };
        for dy in 0..=3 {
            if !check(0, dy, 0) {
                return false;
            }
        }
        for dx in -1..=1 {
            if !check(dx, 0, -3) || !check(dx, 0, 3) || !check(-3, 0, dx) || !check(3, 0, dx) {
                return false;
            }
        }
        if !check(-2, 0, -2) || !check(2, 0, -2) || !check(-2, 0, 2) || !check(2, 0, 2) {
            return false;
        }
        for dx in -1..=1 {
            if !check(dx, -1, -2) || !check(dx, -1, 2) {
                return false;
            }
        }
        for dz in -1..=1 {
            for dx in -2..=2 {
                if !check(dx, -1, dz) {
                    return false;
                }
            }
        }
        true
    }

    /// Vanilla `findExitPortal`: by the end portals around the origin, else down the column of
    /// the podium. The location is only taken when none was known.
    pub fn find_exit_portal(&mut self, world: &Arc<World>) -> Option<BlockPos> {
        let origin_chunk_x = self.origin.0.x >> 4;
        let origin_chunk_z = self.origin.0.z >> 4;
        for cx in (-8 + origin_chunk_x)..=(8 + origin_chunk_x) {
            for cz in (-8 + origin_chunk_z)..=(8 + origin_chunk_z) {
                let positions = world.block_entities.get(&Vector2::new(cx, cz)).map(|m| {
                    m.iter()
                        .filter(|(_, be)| {
                            be.as_any()
                                .is::<crate::block::entities::end_portal::EndPortalBlockEntity>()
                        })
                        .map(|(p, _)| *p)
                        .collect::<Vec<_>>()
                });
                for pos in positions.unwrap_or_default() {
                    // The portal tiles lie in the rim layer, up to 2 from its centre.
                    for dx in -2..=2 {
                        for dz in -2..=2 {
                            let candidate = BlockPos::new(pos.0.x + dx, pos.0.y, pos.0.z + dz);
                            if Self::matches_exit_portal_pattern(world, candidate) {
                                self.exit_portal_location.get_or_insert(candidate);
                                return Some(candidate);
                            }
                        }
                    }
                }
            }
        }

        let (x, z) = (self.origin.0.x, self.origin.0.z);
        let max_y = world.get_heightmap_height(ChunkHeightmapType::MotionBlocking, x, z) + 1;
        for y in (world.min_y..=max_y).rev() {
            let candidate = BlockPos::new(x, y, z);
            if Self::matches_exit_portal_pattern(world, candidate) {
                self.exit_portal_location.get_or_insert(candidate);
                return Some(candidate);
            }
        }
        None
    }

    /// Vanilla `isArenaLoaded`, with its loop that only looks at the row of chunks at z + 8,
    /// and the entities of the chunks around the origin.
    #[must_use]
    pub fn is_arena_loaded(&self, world: &Arc<World>) -> bool {
        if self.skip_arena_loaded_check {
            return true;
        }
        let center_x = self.origin.0.x >> 4;
        let center_z = self.origin.0.z >> 4;
        for x in (center_x - 8)..=(center_x + 8) {
            if !world.level.is_chunk_loaded(&Vector2::new(x, center_z + 8)) {
                return false;
            }
        }
        for dx in -1..=1 {
            for dz in -1..=1 {
                if !world
                    .level
                    .is_chunk_loaded(&Vector2::new(center_x + dx, center_z + dz))
                {
                    return false;
                }
            }
        }
        true
    }

    // ── Dragon lifecycle ──────────────────────────────────────────────────────

    pub fn find_or_create_dragon(&mut self, world: &Arc<World>) {
        if let Some(dragon) = Self::dragons(world).first() {
            debug!("Haven't seen our dragon, but found another one to use.");
            self.dragon_uuid = Some(dragon.get_entity().entity_uuid);
        } else {
            debug!("Haven't seen the dragon, respawning it");
            self.create_new_dragon(world);
        }
    }

    /// Vanilla `createNewDragon`: holding its pattern 128 above the origin, facing anywhere.
    pub fn create_new_dragon(&mut self, world: &Arc<World>) -> Option<Arc<dyn EntityBase>> {
        let position = Vector3::new(
            f64::from(self.origin.0.x),
            f64::from(self.origin.0.y + DRAGON_SPAWN_Y),
            f64::from(self.origin.0.z),
        );
        let uuid = Uuid::new_v4();
        let dragon =
            crate::entity::r#type::from_type(&EntityType::ENDER_DRAGON, position, world, uuid);
        if let Some(ender_dragon) = dragon.cast_any().downcast_ref::<EnderDragonEntity>() {
            ender_dragon.set_fight_origin(self.origin);
            ender_dragon.set_phase(EnderDragonPhase::HoldingPattern);
        }
        dragon
            .get_entity()
            .set_rotation(rand::random::<f32>() * 360.0, 0.0);
        self.dragon_uuid = Some(uuid);
        world.spawn_entity(dragon.clone());
        Some(dragon)
    }

    /// Vanilla `updateDragon`: the boss bar follows the dragon's health and name.
    pub fn update_dragon(
        &mut self,
        world: &Arc<World>,
        dragon_uuid: Uuid,
        health: f32,
        max_health: f32,
        custom_name: Option<&TextComponent>,
    ) {
        if Some(dragon_uuid) != self.dragon_uuid {
            return;
        }
        self.set_bossbar_progress(world, health / max_health);
        self.ticks_since_dragon_seen = 0;
        if let Some(name) = custom_name {
            self.set_bossbar_name(world, name);
        }
    }

    /// Vanilla `setDragonKilled`.
    pub fn set_dragon_killed(&mut self, world: &Arc<World>, killed_uuid: Uuid) {
        if Some(killed_uuid) != self.dragon_uuid {
            return;
        }
        self.set_bossbar_progress(world, 0.0);
        self.set_bossbar_visible(world, false);
        self.spawn_exit_portal(world, true);
        self.spawn_new_gateway(world);
        if !self.previously_killed {
            let (x, z) = (self.origin.0.x, self.origin.0.z);
            let y = world.get_heightmap_height(ChunkHeightmapType::MotionBlocking, x, z) + 1;
            let egg_pos = BlockPos::new(x, y, z);
            // Paper `DragonEggFormEvent`
            if !world
                .plugin_event(|| {
                    crate::plugin::api::events::block::dragon_egg_form::DragonEggFormEvent {
                        block: egg_pos,
                        cancelled: false,
                    }
                })
                .is_some_and(|event| event.cancelled)
            {
                world.set_block_state(
                    &egg_pos,
                    Block::DRAGON_EGG.default_state.id,
                    BlockFlags::NOTIFY_ALL,
                );
            }
        }
        self.previously_killed = true;
        self.dragon_killed = true;
    }

    /// Vanilla `updateCrystalCount`: the crystals on the spikes.
    pub fn update_crystal_count(&mut self, world: &Arc<World>) {
        self.ticks_since_crystals_scanned = 0;
        self.alive_crystals = Self::get_spikes(world)
            .iter()
            .map(|spike| Self::crystals_in(world, &Self::spike_box(spike)).len() as i32)
            .sum();
        debug!("Found {} end crystals still alive", self.alive_crystals);
    }

    /// Vanilla `onCrystalDestroyed`: a crystal of the respawn stops it; any other is counted,
    /// and the fight's dragon is returned to be told.
    pub fn on_crystal_destroyed(&mut self, world: &Arc<World>, crystal_uuid: Uuid) -> Option<Uuid> {
        if self.respawn_stage.is_some() && self.respawn_crystals.contains(&crystal_uuid) {
            self.abort_respawn_sequence(world);
            None
        } else {
            self.update_crystal_count(world);
            self.dragon_uuid
        }
    }

    pub fn abort_respawn_sequence(&mut self, world: &Arc<World>) {
        debug!("Aborting respawn sequence");
        self.respawn_stage = None;
        self.respawn_time = 0;
        self.reset_spike_crystals(world);
        self.spawn_exit_portal(world, true);
    }

    // ── Respawn ───────────────────────────────────────────────────────────────

    /// Vanilla `tryRespawn`: four crystals beside the exit portal, one on each side.
    pub fn try_respawn(&mut self, world: &Arc<World>) {
        if !self.dragon_killed || self.respawn_stage.is_some() {
            return;
        }
        if self.exit_portal_location.is_none() {
            debug!("Tried to respawn, but need to find the portal first.");
            if self.find_exit_portal(world).is_none() {
                debug!("Couldn't find a portal, so we made one.");
                self.spawn_exit_portal(world, true);
            } else {
                debug!("Found the exit portal & saved its location for next time.");
            }
        }
        let Some(location) = self.exit_portal_location else {
            return;
        };

        let center = BlockPos::new(location.0.x, location.0.y + 1, location.0.z);
        let mut crystals = Vec::new();
        // `Direction.Plane.HORIZONTAL`: north, east, south, west.
        for (dx, dz) in [(0, -3), (3, 0), (0, 3), (-3, 0)] {
            let at = BlockPos::new(center.0.x + dx, center.0.y, center.0.z + dz);
            let found = Self::crystals_in(world, &BoundingBox::from_block(&at));
            if found.is_empty() {
                return;
            }
            crystals.extend(found.iter().map(|crystal| crystal.get_entity().entity_uuid));
        }
        debug!("Found all crystals, respawning dragon.");
        self.respawn_dragon(world, crystals);
    }

    /// Vanilla `respawnDragon`: the old portal goes to end stone and the ritual starts.
    pub fn respawn_dragon(&mut self, world: &Arc<World>, crystals: Vec<Uuid>) {
        if !self.dragon_killed || self.respawn_stage.is_some() {
            return;
        }
        // Vanilla repeats while a portal is found; every pass turns one into end stone.
        for _ in 0..16 {
            let Some(portal) = self.find_exit_portal(world) else {
                break;
            };
            for dy in -1..=3 {
                for dx in -3..=3 {
                    for dz in -3..=3 {
                        let pos = BlockPos::new(portal.0.x + dx, portal.0.y + dy, portal.0.z + dz);
                        let block = world.get_block(&pos);
                        if block == &Block::BEDROCK || block == &Block::END_PORTAL {
                            world.set_block_state(
                                &pos,
                                Block::END_STONE.default_state.id,
                                BlockFlags::NOTIFY_ALL,
                            );
                        }
                    }
                }
            }
        }
        self.respawn_stage = Some(DragonRespawnStage::Start);
        self.respawn_time = 0;
        self.spawn_exit_portal(world, false);
        self.respawn_crystals = crystals;
    }

    /// Vanilla `setRespawnStage`.
    pub fn set_respawn_stage(&mut self, world: &Arc<World>, stage: DragonRespawnStage) {
        if self.respawn_stage.is_none() {
            tracing::warn!("Dragon respawn isn't in progress, can't skip ahead in the animation.");
            return;
        }
        self.respawn_time = 0;
        if stage == DragonRespawnStage::End {
            self.respawn_stage = None;
            self.dragon_killed = false;
            if let Some(dragon) = self.create_new_dragon(world) {
                for player in world.players.load().iter() {
                    if self.bossbar_players.contains(&player.gameprofile.id) {
                        player.trigger_summoned_entity(dragon.as_ref());
                    }
                }
            }
        } else {
            self.respawn_stage = Some(stage);
        }
    }

    fn set_beams(crystals: &[Arc<dyn EntityBase>], target: Option<BlockPos>) {
        for crystal in crystals {
            if let Some(crystal) = crystal.cast_any().downcast_ref::<EndCrystalEntity>() {
                crystal.set_beam_target(target);
            }
        }
    }

    /// Vanilla `DragonRespawnStage.tick`.
    fn tick_respawn_stage(
        &mut self,
        world: &Arc<World>,
        stage: DragonRespawnStage,
        crystals: &[Arc<dyn EntityBase>],
        time: i32,
    ) {
        match stage {
            DragonRespawnStage::Start => {
                Self::set_beams(crystals, Some(RESPAWN_TARGET));
                self.set_respawn_stage(world, DragonRespawnStage::PreparingToSummonPillars);
            }
            DragonRespawnStage::PreparingToSummonPillars => {
                if time < 100 {
                    if matches!(time, 0 | 50 | 51 | 52) || time >= 95 {
                        world.sync_world_event(
                            WorldEvent::AnimationDragonSummonRoar,
                            RESPAWN_TARGET,
                            0,
                        );
                    }
                } else {
                    self.set_respawn_stage(world, DragonRespawnStage::SummoningPillars);
                }
            }
            DragonRespawnStage::SummoningPillars => {
                let start_of_beam = time % 40 == 0;
                let end_of_beam = time % 40 == 39;
                if !start_of_beam && !end_of_beam {
                    return;
                }
                let spikes = Self::get_spikes(world);
                if let Some(spike) = spikes.get((time / 40) as usize) {
                    if start_of_beam {
                        Self::set_beams(
                            crystals,
                            Some(BlockPos::new(
                                spike.center_x,
                                spike.height + 1,
                                spike.center_z,
                            )),
                        );
                    } else {
                        for dx in -10..=10 {
                            for dy in -10..=10 {
                                for dz in -10..=10 {
                                    remove_block(
                                        world,
                                        &BlockPos::new(
                                            spike.center_x + dx,
                                            spike.height + dy,
                                            spike.center_z + dz,
                                        ),
                                    );
                                }
                            }
                        }
                        world.explode(
                            Vector3::new(
                                f64::from(spike.center_x as f32 + 0.5),
                                f64::from(spike.height),
                                f64::from(spike.center_z as f32 + 0.5),
                            ),
                            5.0,
                            crate::world::ExplosionInteraction::Block,
                        );
                        Self::place_spike(world, spike, true, Some(RESPAWN_TARGET));
                    }
                } else if start_of_beam {
                    self.set_respawn_stage(world, DragonRespawnStage::SummoningDragon);
                }
            }
            DragonRespawnStage::SummoningDragon => {
                if time >= 100 {
                    self.set_respawn_stage(world, DragonRespawnStage::End);
                    self.reset_spike_crystals(world);
                    for crystal in crystals {
                        Self::set_beams(std::slice::from_ref(crystal), None);
                        let pos = crystal.get_entity().pos.load();
                        world.explode_from(
                            crystal.as_ref(),
                            pos,
                            6.0,
                            crate::world::ExplosionInteraction::None,
                        );
                        crystal.get_entity().remove();
                    }
                } else if time >= 80 {
                    world.sync_world_event(
                        WorldEvent::AnimationDragonSummonRoar,
                        RESPAWN_TARGET,
                        0,
                    );
                } else if time == 0 {
                    Self::set_beams(crystals, Some(RESPAWN_TARGET));
                } else if time < 5 {
                    world.sync_world_event(
                        WorldEvent::AnimationDragonSummonRoar,
                        RESPAWN_TARGET,
                        0,
                    );
                }
            }
            DragonRespawnStage::End => {}
        }
    }

    /// Vanilla `EndSpikeFeature.placeSpike` on a live world: the obsidian, the cage of a
    /// guarded spike, and a crystal on bedrock in fire.
    fn place_spike(
        world: &Arc<World>,
        spike: &EndSpike,
        crystal_invulnerable: bool,
        beam_target: Option<BlockPos>,
    ) {
        let radius = spike.radius;
        for y in world.min_y..=(spike.height + 10) {
            for x in (spike.center_x - radius)..=(spike.center_x + radius) {
                for z in (spike.center_z - radius)..=(spike.center_z + radius) {
                    let pos = BlockPos::new(x, y, z);
                    let (dx, dz) = (x - spike.center_x, z - spike.center_z);
                    if dx * dx + dz * dz <= radius * radius + 1 && y < spike.height {
                        world.set_block_state(
                            &pos,
                            Block::OBSIDIAN.default_state.id,
                            BlockFlags::NOTIFY_ALL,
                        );
                    } else if y > 65 {
                        world.set_block_state(
                            &pos,
                            Block::AIR.default_state.id,
                            BlockFlags::NOTIFY_ALL,
                        );
                    }
                }
            }
        }

        if spike.guarded {
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    for dy in 0i32..=3 {
                        let x_side = dx.abs() == 2;
                        let z_side = dz.abs() == 2;
                        let top = dy == 3;
                        if !x_side && !z_side && !top {
                            continue;
                        }
                        let x_edge = x_side || top;
                        let z_edge = z_side || top;
                        let mut props =
                            pumpkin_data::block_properties::OakFenceLikeProperties::default(
                                &Block::IRON_BARS,
                            );
                        props.north = x_edge && dz != -2;
                        props.south = x_edge && dz != 2;
                        props.west = z_edge && dx != -2;
                        props.east = z_edge && dx != 2;
                        world.set_block_state(
                            &BlockPos::new(
                                spike.center_x + dx,
                                spike.height + dy,
                                spike.center_z + dz,
                            ),
                            props.to_state_id(&Block::IRON_BARS),
                            BlockFlags::NOTIFY_ALL,
                        );
                    }
                }
            }
        }

        let entity = Entity::new(
            world.clone(),
            Vector3::new(
                f64::from(spike.center_x) + 0.5,
                f64::from(spike.height + 1),
                f64::from(spike.center_z) + 0.5,
            ),
            &EntityType::END_CRYSTAL,
        );
        entity.set_rotation(rand::random::<f32>() * 360.0, 0.0);
        let crystal = Arc::new(EndCrystalEntity::new(entity));
        crystal.set_beam_target(beam_target);
        crystal.set_invulnerable(crystal_invulnerable);
        let crystal_pos = crystal.get_entity().block_pos.load();
        world.spawn_entity(crystal);
        world.set_block_state(
            &BlockPos::new(crystal_pos.0.x, crystal_pos.0.y - 1, crystal_pos.0.z),
            Block::BEDROCK.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        let fire = crate::block::blocks::fire::FireBlockBase::get_state(world, &crystal_pos);
        world.set_block_state(&crystal_pos, fire, BlockFlags::NOTIFY_ALL);
    }

    /// Vanilla `resetSpikeCrystals`.
    pub fn reset_spike_crystals(&self, world: &Arc<World>) {
        for spike in &Self::get_spikes(world) {
            for crystal in Self::crystals_in(world, &Self::spike_box(spike)) {
                if let Some(crystal) = crystal.cast_any().downcast_ref::<EndCrystalEntity>() {
                    crystal.set_invulnerable(false);
                    crystal.set_beam_target(None);
                }
            }
        }
    }

    // ── Gateways and the exit portal ──────────────────────────────────────────

    pub fn remove_all_gateways(&mut self) {
        self.gateways.clear();
    }

    /// Vanilla `spawnNewGateway`: the next of the 20, none once they are used up.
    pub fn spawn_new_gateway(&mut self, world: &Arc<World>) {
        if let Some(gateway) = self.gateways.pop() {
            let angle =
                2.0 * (-std::f64::consts::PI + 0.157_079_632_679_489_66 * f64::from(gateway));
            let x = (GATEWAY_DISTANCE * angle.cos()).floor() as i32;
            let z = (GATEWAY_DISTANCE * angle.sin()).floor() as i32;
            Self::spawn_new_gateway_at(world, BlockPos::new(x, GATEWAY_Y, z));
        }
    }

    /// Vanilla `EndGatewayFeature` of `end_gateway_delayed`, after the spawn animation.
    pub fn spawn_new_gateway_at(world: &Arc<World>, pos: BlockPos) {
        world.sync_world_event(WorldEvent::AnimationEndGatewaySpawn, pos, 0);
        for dz in -1i32..=1 {
            for dy in -2i32..=2 {
                for dx in -1i32..=1 {
                    let same_x = dx == 0;
                    let same_y = dy == 0;
                    let same_z = dz == 0;
                    let is_end = dy.abs() == 2;
                    let block = if same_x && same_y && same_z {
                        &Block::END_GATEWAY
                    } else if same_y {
                        &Block::AIR
                    } else if (is_end && same_x && same_z) || ((same_x || same_z) && !is_end) {
                        &Block::BEDROCK
                    } else {
                        &Block::AIR
                    };
                    world.set_block_state(
                        &BlockPos::new(pos.0.x + dx, pos.0.y + dy, pos.0.z + dz),
                        block.default_state.id,
                        BlockFlags::NOTIFY_ALL,
                    );
                }
            }
        }
    }

    /// Vanilla `spawnExitPortal`: found below the podium's top, past any bedrock down to 63.
    pub fn spawn_exit_portal(&mut self, world: &Arc<World>, active: bool) {
        let location = *self.exit_portal_location.get_or_insert_with(|| {
            let (x, z) = (self.origin.0.x, self.origin.0.z);
            let mut y =
                world.get_heightmap_height(ChunkHeightmapType::MotionBlockingNoLeaves, x, z);
            while world.get_block(&BlockPos::new(x, y, z)) == &Block::BEDROCK && y > 63 {
                y -= 1;
            }
            BlockPos::new(x, y.max(world.min_y + 1), z)
        });
        super::end_podium::place(world, location, active);
    }

    // ── Boss bar (vanilla `ServerBossEvent`) ──────────────────────────────────

    fn make_bossbar(&self) -> Bossbar {
        Bossbar {
            uuid: self.bossbar_uuid,
            title: self.bossbar_name.clone(),
            health: self.bossbar_progress,
            color: BossbarColor::Pink,
            division: BossbarDivisions::NoDivision,
            // `setPlayBossMusic(true).setCreateWorldFog(true)`: no darkened sky.
            flags: BossbarFlags::DRAGON_BAR | BossbarFlags::CREATE_FOG,
        }
    }

    fn for_bossbar_players(&self, world: &World, action: impl Fn(&crate::entity::player::Player)) {
        for player in world.players.load().iter() {
            if self.bossbar_players.contains(&player.gameprofile.id) {
                action(player);
            }
        }
    }

    fn set_bossbar_visible(&mut self, world: &World, visible: bool) {
        if visible == self.bossbar_visible {
            return;
        }
        self.bossbar_visible = visible;
        if visible {
            let bar = self.make_bossbar();
            self.for_bossbar_players(world, |player| player.send_bossbar(&bar));
        } else {
            let uuid = self.bossbar_uuid;
            self.for_bossbar_players(world, |player| player.remove_bossbar(uuid));
        }
    }

    fn set_bossbar_progress(&mut self, world: &World, progress: f32) {
        if progress == self.bossbar_progress {
            return;
        }
        self.bossbar_progress = progress;
        if self.bossbar_visible {
            let uuid = self.bossbar_uuid;
            self.for_bossbar_players(world, |player| {
                player.update_bossbar_health(&uuid, progress);
            });
        }
    }

    fn set_bossbar_name(&mut self, world: &World, name: &TextComponent) {
        if *name == self.bossbar_name {
            return;
        }
        self.bossbar_name = name.clone();
        if self.bossbar_visible {
            let uuid = self.bossbar_uuid;
            self.for_bossbar_players(world, |player| {
                player.update_bossbar_title(&uuid, name.clone());
            });
        }
    }

    /// Vanilla `updatePlayers`: the living players within 192 blocks of the spawn point above
    /// the origin.
    fn update_players(&mut self, world: &Arc<World>) {
        let players = world.players.load();
        let center = Vector3::new(
            f64::from(self.origin.0.x),
            f64::from(self.origin.0.y + DRAGON_SPAWN_Y),
            f64::from(self.origin.0.z),
        );
        let current: Vec<Uuid> = players
            .iter()
            .filter(|player| {
                let entity = &player.living_entity.entity;
                !entity.is_removed()
                    && !player.living_entity.is_dead_or_dying()
                    && entity.pos.load().squared_distance_to_vec(&center)
                        <= ARENA_RADIUS * ARENA_RADIUS
            })
            .map(|player| player.gameprofile.id)
            .collect();

        let bar = self.make_bossbar();
        for player in players.iter() {
            let id = player.gameprofile.id;
            if current.contains(&id) && !self.bossbar_players.contains(&id) {
                if self.bossbar_visible {
                    player.send_bossbar(&bar);
                }
                self.bossbar_players.push(id);
            }
        }
        let gone: Vec<Uuid> = self
            .bossbar_players
            .iter()
            .filter(|id| !current.contains(id))
            .copied()
            .collect();
        for id in gone {
            if self.bossbar_visible
                && let Some(player) = players.iter().find(|player| player.gameprofile.id == id)
            {
                player.remove_bossbar(self.bossbar_uuid);
            }
            self.bossbar_players.retain(|other| *other != id);
        }
    }

    // ── Queries ───────────────────────────────────────────────────────────────

    #[must_use]
    pub const fn alive_crystals(&self) -> i32 {
        self.alive_crystals
    }

    #[must_use]
    pub const fn has_previously_killed_dragon(&self) -> bool {
        self.previously_killed
    }

    #[must_use]
    pub const fn is_respawning(&self) -> bool {
        self.respawn_stage.is_some()
    }

    #[must_use]
    pub const fn dragon_uuid(&self) -> Option<Uuid> {
        self.dragon_uuid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_data_round_trips() {
        let mut fight = DragonFight::new();
        fight.needs_state_scanning = false;
        fight.dragon_killed = true;
        fight.previously_killed = true;
        fight.respawn_stage = Some(DragonRespawnStage::SummoningPillars);
        fight.respawn_time = 42;
        fight.dragon_uuid = Some(Uuid::from_u128(0x0123_4567_89ab_cdef_fedc_ba98_7654_3210));
        fight.exit_portal_location = Some(BlockPos::new(0, 61, 0));
        fight.gateways = vec![3, 1, 2];
        fight.respawn_crystals = vec![Uuid::from_u128(7)];
        let read = DragonFight::from_nbt(Some(&fight.to_nbt()));
        assert!(!read.needs_state_scanning);
        assert!(read.dragon_killed && read.previously_killed);
        assert_eq!(
            read.respawn_stage,
            Some(DragonRespawnStage::SummoningPillars)
        );
        assert_eq!(read.respawn_time, 42);
        assert_eq!(read.dragon_uuid, fight.dragon_uuid);
        assert_eq!(read.exit_portal_location, fight.exit_portal_location);
        assert_eq!(read.gateways, vec![3, 1, 2]);
        assert_eq!(read.respawn_crystals, fight.respawn_crystals);
    }

    #[test]
    fn missing_saved_data_scans_the_world() {
        let fight = DragonFight::from_nbt(Some(&NbtCompound::new()));
        assert!(fight.needs_state_scanning);
        assert!(fight.gateways.is_empty());
    }

    #[test]
    fn gateways_are_a_seeded_shuffle_of_all_twenty() {
        let gateways = shuffled_gateways(12345);
        let mut sorted = gateways.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..20).collect::<Vec<_>>());
        assert_eq!(gateways, shuffled_gateways(12345));
        assert_ne!(gateways, shuffled_gateways(54321));
    }
}
