use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use uuid::Uuid;

use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;

use pumpkin_data::Block;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::entity::EntityType;
use pumpkin_data::potion::Effect;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_util::difficulty::Difficulty;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;
use pumpkin_world::poi::SectionPos;

use crate::entity::EntityBase;
use crate::entity::mob::equipment::equip_mob_on_spawn;
use crate::entity::mob::raider::Raider;
use crate::entity::mob::spawn::{EntitySpawnReason, finalize_spawn};
use crate::entity::r#type::from_type;
use crate::world::World;
use crate::world::bossbar::{Bossbar, BossbarColor, BossbarDivisions};
use crate::world::natural_spawner::is_spawn_position_ok;
use pumpkin_world::chunk::ChunkHeightmapType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaidStatus {
    Ongoing,
    Victory,
    Loss,
    Stopped,
}

impl RaidStatus {
    #[must_use]
    pub const fn get_serialized_name(self) -> &'static str {
        match self {
            Self::Ongoing => "ongoing",
            Self::Victory => "victory",
            Self::Loss => "loss",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaiderType {
    Vindicator,
    Evoker,
    Pillager,
    Witch,
    Ravager,
}

impl RaiderType {
    pub const VALUES: [Self; 5] = [
        Self::Vindicator,
        Self::Evoker,
        Self::Pillager,
        Self::Witch,
        Self::Ravager,
    ];

    #[must_use]
    pub const fn entity_type(self) -> &'static EntityType {
        match self {
            Self::Vindicator => &EntityType::VINDICATOR,
            Self::Evoker => &EntityType::EVOKER,
            Self::Pillager => &EntityType::PILLAGER,
            Self::Witch => &EntityType::WITCH,
            Self::Ravager => &EntityType::RAVAGER,
        }
    }

    #[must_use]
    pub const fn spawns_per_wave(self) -> &'static [i32; 8] {
        match self {
            Self::Vindicator => &[0, 0, 2, 0, 1, 4, 2, 5],
            Self::Evoker => &[0, 0, 0, 0, 0, 1, 1, 2],
            Self::Pillager => &[0, 4, 3, 3, 4, 4, 4, 2],
            Self::Witch => &[0, 0, 0, 0, 3, 0, 0, 1],
            Self::Ravager => &[0, 0, 0, 1, 0, 1, 0, 2],
        }
    }
}

pub struct Raid {
    pub id: i32,
    pub center: BlockPos,
    pub status: RaidStatus,
    pub active: bool,
    pub started: bool,
    pub ticks_active: u64,
    pub raid_omen_level: i32,
    pub groups_spawned: i32,
    pub num_groups: i32,
    pub raid_cooldown_ticks: i32,
    pub post_raid_ticks: i32,
    pub celebration_ticks: u32,
    pub total_health: f32,
    pub bossbar: Bossbar,
    /// Vanilla `ServerBossEvent.isVisible`: hidden while the raid's centre chunk is unloaded.
    pub bossbar_visible: bool,
    pub group_to_leader_map: HashMap<i32, Uuid>,
    pub group_raider_map: HashMap<i32, HashSet<Uuid>>,
    /// Each raider's health when last seen loaded: vanilla keeps the `Raider` object, so an
    /// unloaded raider still counts its last health on the bar until `updateRaiders` drops it.
    last_raider_health: HashMap<Uuid, f32>,
    pub heroes_of_the_village: HashSet<Uuid>,
    pub players_in_raid: HashSet<Uuid>,
    pub wave_spawn_pos: Option<BlockPos>,
}

/// The raider behind an entity, if it is one.
fn raider_of(entity: &Arc<dyn EntityBase>) -> Option<&dyn Raider> {
    entity.get_mob().and_then(|mob| mob.as_raider())
}

impl Raid {
    pub const VALID_RAID_RADIUS: f64 = 96.0;
    pub const VALID_RAID_RADIUS_SQR: f64 = 9216.0;
    pub const RAID_REMOVAL_THRESHOLD_SQR: f64 = 12544.0;
    pub const MAX_RAID_OMEN_LEVEL: i32 = 5;
    const PRE_RAID_TICKS: i32 = 300;
    const MAX_NO_ACTION_TIME: i32 = 2400;
    const MAX_CELEBRATION_TICKS: u32 = 600;
    const OUTSIDE_RAID_BOUNDS_TIMEOUT: i32 = 30;
    const DEFAULT_MAX_RAID_TICKS: u64 = 48000;
    const POST_RAID_TICK_LIMIT: i32 = 40;
    const MAX_SPAWN_ATTEMPTS: i32 = 5;

    #[must_use]
    pub fn new(id: i32, center: BlockPos, difficulty: Difficulty) -> Self {
        let mut bossbar = Bossbar::new(Self::raid_name());
        bossbar.color = BossbarColor::Red;
        bossbar.division = BossbarDivisions::Notches10;
        bossbar.health = 0.0;

        let num_groups = Self::get_num_groups(difficulty);

        Self {
            id,
            center,
            status: RaidStatus::Ongoing,
            active: true,
            started: false,
            ticks_active: 0,
            raid_omen_level: 0,
            groups_spawned: 0,
            num_groups,
            raid_cooldown_ticks: Self::PRE_RAID_TICKS,
            post_raid_ticks: 0,
            celebration_ticks: 0,
            total_health: 0.0,
            bossbar,
            bossbar_visible: true,
            group_to_leader_map: HashMap::new(),
            group_raider_map: HashMap::new(),
            last_raider_health: HashMap::new(),
            heroes_of_the_village: HashSet::new(),
            players_in_raid: HashSet::new(),
            wave_spawn_pos: None,
        }
    }

    fn raid_name() -> TextComponent {
        TextComponent::translate("event.minecraft.raid", [])
    }

    #[must_use]
    pub const fn get_num_groups(difficulty: Difficulty) -> i32 {
        match difficulty {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => 3,
            Difficulty::Normal => 5,
            Difficulty::Hard => 7,
        }
    }

    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.is_victory() || self.is_loss()
    }

    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        matches!(self.status, RaidStatus::Stopped)
    }

    #[must_use]
    pub const fn is_victory(&self) -> bool {
        matches!(self.status, RaidStatus::Victory)
    }

    #[must_use]
    pub const fn is_loss(&self) -> bool {
        matches!(self.status, RaidStatus::Loss)
    }

    #[must_use]
    pub const fn is_started(&self) -> bool {
        self.started
    }

    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    #[must_use]
    pub const fn get_groups_spawned(&self) -> i32 {
        self.groups_spawned
    }

    #[must_use]
    pub const fn get_raid_omen_level(&self) -> i32 {
        self.raid_omen_level
    }

    pub fn set_raid_omen_level(&mut self, level: i32) {
        self.raid_omen_level = level.clamp(0, Self::MAX_RAID_OMEN_LEVEL);
    }

    /// Vanilla `Raid.getEnchantOdds`.
    #[must_use]
    pub const fn get_enchant_odds(&self) -> f32 {
        match self.raid_omen_level {
            2 => 0.1,
            3 => 0.25,
            4 => 0.5,
            5 => 0.75,
            _ => 0.0,
        }
    }

    #[must_use]
    pub const fn has_more_waves(&self) -> bool {
        if self.has_bonus_wave() {
            !self.has_spawned_bonus_wave()
        } else {
            !self.is_final_wave()
        }
    }

    #[must_use]
    pub const fn is_final_wave(&self) -> bool {
        self.groups_spawned == self.num_groups
    }

    #[must_use]
    pub const fn has_bonus_wave(&self) -> bool {
        self.raid_omen_level > 1
    }

    #[must_use]
    pub const fn has_spawned_bonus_wave(&self) -> bool {
        self.groups_spawned > self.num_groups
    }

    #[must_use]
    pub fn should_spawn_bonus_group(&self) -> bool {
        self.is_final_wave() && self.get_total_raiders_alive() == 0 && self.has_bonus_wave()
    }

    #[must_use]
    pub fn should_spawn_group(&self) -> bool {
        self.raid_cooldown_ticks == 0
            && (self.groups_spawned < self.num_groups || self.should_spawn_bonus_group())
            && self.get_total_raiders_alive() == 0
    }

    #[must_use]
    pub fn get_total_raiders_alive(&self) -> usize {
        self.group_raider_map.values().map(HashSet::len).sum()
    }

    #[must_use]
    pub fn get_all_raiders(&self) -> HashSet<Uuid> {
        let mut set = HashSet::new();
        for wave_set in self.group_raider_map.values() {
            set.extend(wave_set);
        }
        set
    }

    /// Vanilla `Raid.stop`: inactive, bar removed from everyone, status `STOPPED`.
    pub fn stop(&mut self, world: &World) {
        self.active = false;
        self.remove_all_players(world);
        self.status = RaidStatus::Stopped;
    }

    pub fn remove_all_players(&mut self, world: &World) {
        if self.bossbar_visible {
            for id in &self.players_in_raid {
                if let Some(player) = world.get_player_by_uuid(*id) {
                    player.remove_bossbar(self.bossbar.uuid);
                }
            }
        }
        self.players_in_raid.clear();
    }

    /// Vanilla `ServerBossEvent.setVisible`: shows or hides the bar for its players.
    fn set_bossbar_visible(&mut self, world: &World, visible: bool) {
        if self.bossbar_visible == visible {
            return;
        }
        self.bossbar_visible = visible;
        for id in &self.players_in_raid {
            if let Some(player) = world.get_player_by_uuid(*id) {
                if visible {
                    player.send_bossbar(&self.bossbar);
                } else {
                    player.remove_bossbar(self.bossbar.uuid);
                }
            }
        }
    }

    /// Vanilla `ServerBossEvent.setProgress`: sent only when it changes.
    fn set_bossbar_progress(&mut self, world: &World, progress: f32) {
        if self.bossbar.health.to_bits() == progress.to_bits() {
            return;
        }
        self.bossbar.health = progress;
        if self.bossbar_visible {
            for id in &self.players_in_raid {
                if let Some(player) = world.get_player_by_uuid(*id) {
                    player.update_bossbar_health(&self.bossbar.uuid, progress);
                }
            }
        }
    }

    /// Vanilla `ServerBossEvent.setName`: sent only when it changes.
    fn set_bossbar_name(&mut self, world: &World, name: TextComponent) {
        if self.bossbar.title == name {
            return;
        }
        self.bossbar.title = name;
        if self.bossbar_visible {
            for id in &self.players_in_raid {
                if let Some(player) = world.get_player_by_uuid(*id) {
                    player.update_bossbar_title(&self.bossbar.uuid, self.bossbar.title.clone());
                }
            }
        }
    }

    /// Vanilla `Raid.absorbRaidOmen`: the omen effect's level adds up, capped at the max.
    /// Returns whether the absorbing player earns the raid stat and `raid_omen` trigger,
    /// which only happens before the first wave.
    pub fn absorb_raid_omen(&mut self, omen_amplifier: u8) -> bool {
        self.raid_omen_level = (self.raid_omen_level + i32::from(omen_amplifier) + 1)
            .clamp(0, Self::MAX_RAID_OMEN_LEVEL);
        self.groups_spawned <= 0
    }

    pub fn add_hero_of_the_village(&mut self, killer_uuid: Uuid) {
        self.heroes_of_the_village.insert(killer_uuid);
    }

    const fn get_default_num_spawns(
        &self,
        raider_type: RaiderType,
        wave: i32,
        is_bonus_wave: bool,
    ) -> i32 {
        let spawns = raider_type.spawns_per_wave();
        if is_bonus_wave {
            spawns[self.num_groups as usize]
        } else {
            spawns[wave as usize]
        }
    }

    fn get_potential_bonus_spawns(
        raider_type: RaiderType,
        wave: i32,
        difficulty: Difficulty,
        is_bonus_wave: bool,
    ) -> i32 {
        let is_easy = difficulty == Difficulty::Easy;
        let is_normal = difficulty == Difficulty::Normal;
        let bonus_spawns = match raider_type {
            RaiderType::Vindicator | RaiderType::Pillager => {
                if is_easy {
                    rand::random_range(0..2)
                } else if is_normal {
                    1
                } else {
                    2
                }
            }
            RaiderType::Evoker => return 0,
            RaiderType::Witch => {
                if is_easy || wave <= 2 || wave == 4 {
                    return 0;
                }
                1
            }
            RaiderType::Ravager => i32::from(!is_easy && is_bonus_wave),
        };
        if bonus_spawns > 0 {
            rand::random_range(0..=bonus_spawns)
        } else {
            0
        }
    }

    /// Vanilla `Raid.spawnGroup`.
    pub fn spawn_group(&mut self, world: &Arc<World>, pos: BlockPos) {
        let mut leader_set = false;
        let group_number = self.groups_spawned + 1;
        self.total_health = 0.0;
        let difficulty = world.level_info.load().difficulty;
        let is_bonus_group = self.should_spawn_bonus_group();

        for raider_type in RaiderType::VALUES {
            let num_spawns = self.get_default_num_spawns(raider_type, group_number, is_bonus_group)
                + Self::get_potential_bonus_spawns(
                    raider_type,
                    group_number,
                    difficulty,
                    is_bonus_group,
                );
            let mut ravagers_spawned = 0;

            for _ in 0..num_spawns {
                let entity = from_type(
                    raider_type.entity_type(),
                    pos.to_centered_f64(),
                    world,
                    Uuid::new_v4(),
                );
                let Some(raider) = raider_of(&entity) else {
                    break;
                };
                if !leader_set && raider.can_be_leader() {
                    raider.set_patrol_leader(true);
                    self.set_leader(group_number, &entity);
                    leader_set = true;
                }
                self.join_raid(world, group_number, &entity, Some(pos), false);

                if *raider_type.entity_type() == EntityType::RAVAGER {
                    let riding_type = if group_number == Self::get_num_groups(Difficulty::Normal) {
                        Some(&EntityType::PILLAGER)
                    } else if group_number >= Self::get_num_groups(Difficulty::Hard) {
                        if ravagers_spawned == 0 {
                            Some(&EntityType::EVOKER)
                        } else {
                            Some(&EntityType::VINDICATOR)
                        }
                    } else {
                        None
                    };
                    ravagers_spawned += 1;

                    if let Some(riding_type) = riding_type {
                        let rider =
                            from_type(riding_type, pos.to_centered_f64(), world, Uuid::new_v4());
                        if raider_of(&rider).is_some() {
                            self.join_raid(world, group_number, &rider, Some(pos), false);
                            // Vanilla `snapTo(pos, 0, 0)`, then `startRiding(ravager)`.
                            let rider_entity = rider.get_entity();
                            rider_entity.set_pos(Vector3::new(
                                f64::from(pos.0.x),
                                f64::from(pos.0.y),
                                f64::from(pos.0.z),
                            ));
                            rider_entity.set_rotation(0.0, 0.0);
                            crate::entity::start_riding(&rider, &entity, true);
                        }
                    }
                }
            }
        }

        self.wave_spawn_pos = None;
        self.groups_spawned += 1;
        self.update_bossbar(world);
    }

    /// Vanilla `Raid.setLeader`: the ominous banner on the head, always dropped.
    pub fn set_leader(&mut self, wave: i32, entity: &Arc<dyn EntityBase>) {
        self.group_to_leader_map
            .insert(wave, entity.get_entity().entity_uuid);
        if let Some(mob) = entity.get_mob() {
            crate::entity::mob::patrol::equip_leader_banner(mob.get_mob_entity());
        }
    }

    pub fn remove_leader(&mut self, wave: i32) {
        self.group_to_leader_map.remove(&wave);
    }

    /// Vanilla `Raid.joinRaid`. `pos` set and not `existing`: a fresh raider, placed at the
    /// block, finalized and added to the world.
    pub fn join_raid(
        &mut self,
        world: &Arc<World>,
        wave: i32,
        entity: &Arc<dyn EntityBase>,
        pos: Option<BlockPos>,
        existing: bool,
    ) {
        let Some(raider) = raider_of(entity) else {
            return;
        };
        let health = entity
            .get_living_entity()
            .map_or(0.0, |living| living.health.load());
        self.add_wave_mob(world, wave, entity.get_entity().entity_uuid, health, true);

        let data = raider.get_raider_data();
        data.raid_id.store(Some(self.id));
        raider.set_wave(wave);
        raider.set_can_join_raid(true);
        data.ticks_outside_raid.store(0, Ordering::Relaxed);

        if !existing && let Some(pos) = pos {
            let base = entity.get_entity();
            base.set_pos(Vector3::new(
                f64::from(pos.0.x) + 0.5,
                f64::from(pos.0.y) + 1.0,
                f64::from(pos.0.z) + 0.5,
            ));
            finalize_spawn(entity, world, EntitySpawnReason::Event, None);
            // The default weapon goes first, the buffs replace it.
            equip_mob_on_spawn(entity.as_ref(), world);
            raider.apply_raid_buffs(wave, self.get_enchant_odds(), false);
            base.on_ground.store(true, Ordering::Relaxed);
            world.spawn_entity(entity.clone());
        }
    }

    /// Vanilla `Raid.addWaveMob`.
    fn add_wave_mob(&mut self, world: &World, wave: i32, uuid: Uuid, health: f32, update: bool) {
        self.group_raider_map.entry(wave).or_default().insert(uuid);
        if update {
            self.total_health += health;
        }
        self.update_bossbar(world);
    }

    /// Vanilla `Raid.removeFromRaid`.
    pub fn remove_from_raid(
        &mut self,
        world: &World,
        wave: i32,
        uuid: Uuid,
        entity: Option<&Arc<dyn EntityBase>>,
        update: bool,
    ) {
        let Some(set) = self.group_raider_map.get_mut(&wave) else {
            return;
        };
        if !set.remove(&uuid) {
            return;
        }
        if update {
            // An unloaded raider counts the health it had when last seen (vanilla keeps the
            // `Raider` object).
            self.total_health -= entity
                .and_then(|e| e.get_living_entity())
                .map(|living| living.health.load())
                .or_else(|| self.last_raider_health.get(&uuid).copied())
                .unwrap_or(0.0);
        }
        self.last_raider_health.remove(&uuid);
        if let Some(raider) = entity.and_then(raider_of) {
            raider.get_raider_data().raid_id.store(None);
        }
        self.update_bossbar(world);
    }

    /// Vanilla `Raid.findRandomSpawnPos`.
    #[must_use]
    pub fn find_random_spawn_pos(&self, world: &Arc<World>, max_tries: i32) -> Option<BlockPos> {
        let seconds_remaining = self.raid_cooldown_ticks / 20;
        let how_far = 0.22 * seconds_remaining as f32 - 0.24;
        let start_angle = rand::random::<f32>() * 6.283_185_5;

        for i in 0..max_tries {
            let angle = start_angle + std::f32::consts::PI * i as f32 / 8.0;
            let x = self.center.0.x
                + (pumpkin_util::math::cos(angle) * 32.0 * how_far).floor() as i32
                + rand::random_range(0..3) * how_far.floor() as i32;
            let z = self.center.0.z
                + (pumpkin_util::math::sin(angle) * 32.0 * how_far).floor() as i32
                + rand::random_range(0..3) * how_far.floor() as i32;
            let y = world.get_heightmap_height(ChunkHeightmapType::WorldSurface, x, z) + 1;
            if (y - self.center.0.y).abs() > 96 {
                continue;
            }
            let pos = BlockPos(Vector3::new(x, y, z));
            if world.is_village(&pos) && seconds_remaining > 7 {
                continue;
            }
            if !world.has_chunks_at(x - 10, z - 10, x + 10, z + 10) {
                continue;
            }
            if !world.is_position_entity_ticking(&pos) {
                continue;
            }
            if is_spawn_position_ok(world, &pos, &EntityType::RAVAGER)
                || (world.get_block_state(&pos.down()).id == Block::SNOW.default_state.id
                    && world.get_block_state(&pos).is_air())
            {
                return Some(pos);
            }
        }
        None
    }

    /// Vanilla `Raid.playSound`: the horn is sent to each player from 13 blocks away in the
    /// direction of the wave, to everyone within 64 blocks and every player of the bar.
    pub fn play_sound(&self, world: &World, pos: BlockPos) {
        let seed = rand::random::<i64>();
        let sound_pos = pos.to_centered_f64();
        for player in world.players.load().iter() {
            let player_pos = player.position();
            let dx = sound_pos.x - player_pos.x;
            let dz = sound_pos.z - player_pos.z;
            let distance = dx.mul_add(dx, dz * dz).sqrt();
            let x = (13.0 / distance).mul_add(dx, player_pos.x);
            let z = (13.0 / distance).mul_add(dz, player_pos.z);
            if distance <= 64.0 || self.players_in_raid.contains(&player.gameprofile.id) {
                player.play_sound(
                    Sound::EventRaidHorn as u16,
                    SoundCategory::Neutral,
                    &Vector3::new(x, player_pos.y, z),
                    64.0,
                    1.0,
                    seed,
                );
            }
        }
    }

    /// Vanilla `Raid.updatePlayers`: the bar goes to living players whose nearest raid is
    /// this one.
    fn update_players(&mut self, world: &World, raid_at: &dyn Fn(&BlockPos, &Self) -> bool) {
        let valid: Vec<Uuid> = world
            .players
            .load()
            .iter()
            .filter(|player| {
                player.living_entity.health.load() > 0.0
                    && !player.living_entity.dead.load(Ordering::Relaxed)
                    && raid_at(&player.get_entity().block_pos.load(), self)
            })
            .map(|player| player.gameprofile.id)
            .collect();
        for id in &valid {
            if self.players_in_raid.insert(*id)
                && self.bossbar_visible
                && let Some(player) = world.get_player_by_uuid(*id)
            {
                player.send_bossbar(&self.bossbar);
            }
        }
        let gone: Vec<Uuid> = self
            .players_in_raid
            .iter()
            .filter(|id| !valid.contains(id))
            .copied()
            .collect();
        for id in gone {
            self.players_in_raid.remove(&id);
            if self.bossbar_visible
                && let Some(player) = world.get_player_by_uuid(id)
            {
                player.remove_bossbar(self.bossbar.uuid);
            }
        }
    }

    /// Vanilla `Raid.updateRaiders`: raiders that left (unloaded, another dimension, too
    /// far, or idle outside the village for 30 checks) are dropped from the raid.
    fn update_raiders(&mut self, world: &Arc<World>) {
        let center = self.center.to_f64();
        let mut dropped = Vec::new();
        for (&wave, raiders) in &self.group_raider_map {
            for &uuid in raiders {
                let Some(entity) = world.get_entity_by_uuid(uuid) else {
                    dropped.push((wave, uuid, None));
                    continue;
                };
                let base = entity.get_entity();
                let block_pos = base.block_pos.load();
                if base.is_removed()
                    || block_pos.to_f64().squared_distance_to_vec(&center)
                        >= Self::RAID_REMOVAL_THRESHOLD_SQR
                {
                    dropped.push((wave, uuid, Some(entity)));
                    continue;
                }
                if base.tick_count.load(Ordering::Relaxed) <= 600 {
                    continue;
                }
                let Some(raider) = raider_of(&entity) else {
                    continue;
                };
                let data = raider.get_raider_data();
                let no_action_time = entity
                    .get_living_entity()
                    .map_or(0, |living| living.no_action_time.load(Ordering::Relaxed));
                if !world.is_village(&block_pos) && no_action_time > Self::MAX_NO_ACTION_TIME {
                    data.ticks_outside_raid.fetch_add(1, Ordering::Relaxed);
                }
                if data.ticks_outside_raid.load(Ordering::Relaxed)
                    >= Self::OUTSIDE_RAID_BOUNDS_TIMEOUT
                {
                    dropped.push((wave, uuid, Some(entity.clone())));
                }
            }
        }
        for (wave, uuid, entity) in dropped {
            self.remove_from_raid(world, wave, uuid, entity.as_ref(), true);
            let leader = entity
                .as_ref()
                .and_then(raider_of)
                .map_or(self.group_to_leader_map.get(&wave) == Some(&uuid), |r| {
                    r.is_patrol_leader()
                });
            if leader {
                self.remove_leader(wave);
            }
        }
    }

    /// Vanilla `Raid.updateBossbar`.
    pub fn update_bossbar(&mut self, world: &World) {
        for raiders in self.group_raider_map.values() {
            for &uuid in raiders {
                if let Some(entity) = world.get_entity_by_uuid(uuid)
                    && let Some(living) = entity.get_living_entity()
                {
                    self.last_raider_health.insert(uuid, living.health.load());
                }
            }
        }
        let progress = if self.total_health > 0.0 {
            (self.get_health_of_living_raiders(world) / self.total_health).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.set_bossbar_progress(world, progress);
    }

    #[must_use]
    pub fn get_health_of_living_raiders(&self, world: &World) -> f32 {
        let mut health = 0.0;
        for raiders in self.group_raider_map.values() {
            for &uuid in raiders {
                if let Some(e) = world.get_entity_by_uuid(uuid)
                    && let Some(living) = e.get_living_entity()
                {
                    health += living.health.load();
                } else if let Some(last) = self.last_raider_health.get(&uuid) {
                    health += last;
                }
            }
        }
        health
    }

    /// Vanilla `Raid.moveRaidCenterToNearbyVillageSection`: the closest village section
    /// within 2 sections becomes the centre.
    fn move_raid_center_to_nearby_village_section(&mut self, world: &World) {
        let section = SectionPos::of(&self.center);
        let mut best: Option<(f64, BlockPos)> = None;
        // `SectionPos.cube` streams x fastest, then y, then z; the first closest wins.
        for dz in -2..=2 {
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let candidate = SectionPos::new(section.x + dx, section.y + dy, section.z + dz);
                    let pos = BlockPos(Vector3::new(
                        (candidate.x << 4) + 8,
                        (candidate.y << 4) + 8,
                        (candidate.z << 4) + 8,
                    ));
                    if !world.is_village(&pos) {
                        continue;
                    }
                    let distance = pos.to_f64().squared_distance_to_vec(&self.center.to_f64());
                    if best.is_none_or(|(d, _)| distance < d) {
                        best = Some((distance, pos));
                    }
                }
            }
        }
        if let Some((_, pos)) = best {
            self.center = pos;
        }
    }

    /// Vanilla `Raid.tick`. `raid_at(pos, raid)` is vanilla `getRaidAt(pos) == raid`.
    #[allow(clippy::too_many_lines)]
    pub fn tick(&mut self, world: &Arc<World>, raid_at: &dyn Fn(&BlockPos, &Self) -> bool) {
        if self.is_stopped() {
            return;
        }

        if self.status == RaidStatus::Ongoing {
            let was_active = self.active;
            self.active = world.is_loaded(&self.center);
            if world.level_info.load().difficulty == Difficulty::Peaceful {
                self.stop(world);
                return;
            }
            if was_active != self.active {
                self.set_bossbar_visible(world, self.active);
            }
            if !self.active {
                return;
            }

            if !world.is_village(&self.center) {
                self.move_raid_center_to_nearby_village_section(world);
            }
            if !world.is_village(&self.center) {
                if self.groups_spawned > 0 {
                    self.status = RaidStatus::Loss;
                } else {
                    self.stop(world);
                }
            }

            self.ticks_active += 1;
            if self.ticks_active >= Self::DEFAULT_MAX_RAID_TICKS {
                self.stop(world);
                return;
            }

            let raiders_alive = self.get_total_raiders_alive();
            if raiders_alive == 0 && self.has_more_waves() {
                if self.raid_cooldown_ticks > 0 {
                    let find = self.wave_spawn_pos.map_or_else(
                        || self.raid_cooldown_ticks % 5 == 0,
                        |pos| !world.is_position_entity_ticking(&pos),
                    );
                    if find {
                        self.wave_spawn_pos = self.find_random_spawn_pos(world, 8);
                    }
                    if self.raid_cooldown_ticks == Self::PRE_RAID_TICKS
                        || self.raid_cooldown_ticks % 20 == 0
                    {
                        self.update_players(world, raid_at);
                    }
                    self.raid_cooldown_ticks -= 1;
                    let progress = ((Self::PRE_RAID_TICKS - self.raid_cooldown_ticks) as f32
                        / Self::PRE_RAID_TICKS as f32)
                        .clamp(0.0, 1.0);
                    self.set_bossbar_progress(world, progress);
                } else if self.raid_cooldown_ticks == 0 && self.groups_spawned > 0 {
                    self.raid_cooldown_ticks = Self::PRE_RAID_TICKS;
                    self.set_bossbar_name(world, Self::raid_name());
                    return;
                }
            }

            if self.ticks_active.is_multiple_of(20) {
                self.update_players(world, raid_at);
                self.update_raiders(world);
                let name = if raiders_alive > 0 && raiders_alive <= 2 {
                    Self::raid_name()
                        .add_text(" - ")
                        .add_child(TextComponent::translate(
                            "event.minecraft.raid.raiders_remaining",
                            [TextComponent::text(raiders_alive.to_string())],
                        ))
                } else {
                    Self::raid_name()
                };
                self.set_bossbar_name(world, name);
            }

            let mut sound_played = false;
            let mut failed_attempts = 0;
            while self.should_spawn_group() {
                let spawn_pos = self
                    .wave_spawn_pos
                    .or_else(|| self.find_random_spawn_pos(world, 20));
                if let Some(spawn_pos) = spawn_pos {
                    self.started = true;
                    self.spawn_group(world, spawn_pos);
                    if !sound_played {
                        self.play_sound(world, spawn_pos);
                        sound_played = true;
                    }
                } else {
                    failed_attempts += 1;
                }
                if failed_attempts > Self::MAX_SPAWN_ATTEMPTS {
                    self.stop(world);
                    break;
                }
            }

            if self.is_started() && !self.has_more_waves() && raiders_alive == 0 {
                if self.post_raid_ticks < Self::POST_RAID_TICK_LIMIT {
                    self.post_raid_ticks += 1;
                } else {
                    self.status = RaidStatus::Victory;
                    self.reward_heroes(world);
                }
            }
        } else if self.is_over() {
            self.celebration_ticks += 1;
            if self.celebration_ticks >= Self::MAX_CELEBRATION_TICKS {
                self.stop(world);
                return;
            }

            if self.celebration_ticks.is_multiple_of(20) {
                self.update_players(world, raid_at);
                self.set_bossbar_visible(world, true);
                if self.is_victory() {
                    self.set_bossbar_progress(world, 0.0);
                    self.set_bossbar_name(
                        world,
                        TextComponent::translate("event.minecraft.raid.victory.full", []),
                    );
                } else {
                    self.set_bossbar_name(
                        world,
                        TextComponent::translate("event.minecraft.raid.defeat.full", []),
                    );
                }
            }
        }
    }

    /// Hero of the Village for every living, non-spectator hero; players also get the stat
    /// and the `hero_of_the_village` trigger.
    fn reward_heroes(&self, world: &World) {
        let effect = Effect {
            effect_type: &StatusEffect::HERO_OF_THE_VILLAGE,
            duration: 48000,
            amplifier: (self.raid_omen_level - 1).clamp(0, 255) as u8,
            ambient: false,
            show_particles: false,
            show_icon: true,
            blend: true,
        };
        for &uuid in &self.heroes_of_the_village {
            if let Some(player) = world.get_player_by_uuid(uuid) {
                if player.is_spectator() {
                    continue;
                }
                player.add_effect(effect.clone());
                player.increment_stat(
                    pumpkin_data::statistic::StatisticCategory::Custom,
                    pumpkin_data::statistic::CustomStatistic::RaidWin as i32,
                    1,
                );
                player.trigger_advancement(
                    crate::entity::player::advancement::trigger::AdvancementTrigger::HeroOfTheVillage,
                );
            } else if let Some(entity) = world.get_entity_by_uuid(uuid)
                && let Some(living) = entity.get_living_entity()
            {
                living.add_effect(effect.clone());
            }
        }
    }
}

impl World {
    /// Vanilla `ServerLevel.isPositionEntityTicking`: the block's chunk is loaded and its
    /// entities tick.
    #[must_use]
    pub fn is_position_entity_ticking(&self, pos: &BlockPos) -> bool {
        let chunk = pumpkin_util::math::vector2::Vector2::new(pos.0.x >> 4, pos.0.z >> 4);
        self.active_chunks
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&chunk)
            && self.level.is_chunk_loaded(&chunk)
    }
}

pub struct Raids {
    pub raid_map: HashMap<i32, Raid>,
    pub next_id: i32,
    pub tick_counter: u64,
}

impl Default for Raids {
    /// Vanilla `Raids()` starts `nextId` at 1 and `getUniqueId` pre-increments, so the first
    /// raid gets id 2.
    fn default() -> Self {
        Self {
            raid_map: HashMap::new(),
            next_id: 1,
            tick_counter: 0,
        }
    }
}

impl Raids {
    #[must_use]
    pub fn get(&self, raid_id: i32) -> Option<&Raid> {
        self.raid_map.get(&raid_id)
    }

    pub fn get_mut(&mut self, raid_id: i32) -> Option<&mut Raid> {
        self.raid_map.get_mut(&raid_id)
    }

    /// Vanilla `ServerLevel.getRaidAt`: the nearest active raid strictly within 96 blocks.
    #[must_use]
    pub fn get_raid_at(&self, pos: &BlockPos) -> Option<&Raid> {
        self.get_nearby_raid(pos, Raid::VALID_RAID_RADIUS_SQR)
    }

    pub fn get_raid_at_mut(&mut self, pos: &BlockPos) -> Option<&mut Raid> {
        let id = self.get_raid_at(pos)?.id;
        self.raid_map.get_mut(&id)
    }

    /// Vanilla `Raids.getNearbyRaid`.
    #[must_use]
    pub fn get_nearby_raid(&self, pos: &BlockPos, max_dist_sqr: f64) -> Option<&Raid> {
        let pos_f64 = pos.to_f64();
        let mut closest = None;
        let mut closest_dist = max_dist_sqr;

        for raid in self.raid_map.values() {
            let dist = raid.center.to_f64().squared_distance_to_vec(&pos_f64);
            if raid.is_active() && dist < closest_dist {
                closest = Some(raid);
                closest_dist = dist;
            }
        }
        closest
    }

    /// Vanilla `Raids.createOrExtendRaid` for a player whose Raid Omen ran out: the centre
    /// is the middle of the occupied village POIs within 64 blocks, else the omen position.
    pub fn create_or_extend_raid_for_player(
        &mut self,
        player: &crate::entity::player::Player,
        omen_position: BlockPos,
        world: &Arc<World>,
    ) -> Option<i32> {
        use pumpkin_data::tag::Taggable;
        if player.is_spectator() || !world.level_info.load().game_rules.raids {
            return None;
        }
        if !world.dimension.can_start_raid {
            return None;
        }
        let village_pois = world
            .portal_poi
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_records_in_range(
                &|poi_type| {
                    poi_type.has_tag(&pumpkin_data::tag::PointOfInterestType::MINECRAFT_VILLAGE)
                },
                omen_position,
                64,
                pumpkin_world::poi::Occupancy::IsOccupied,
            );
        let center = if village_pois.is_empty() {
            omen_position
        } else {
            let sum = village_pois
                .iter()
                .fold(Vector3::new(0.0, 0.0, 0.0), |acc: Vector3<f64>, r| {
                    acc + r.pos.0.to_f64()
                });
            let avg = sum * (1.0 / village_pois.len() as f64);
            BlockPos::floored(avg.x, avg.y, avg.z)
        };
        let id = self.get_or_create_raid(center, world);
        let raid = self.raid_map.get_mut(&id)?;
        if !raid.is_started() || raid.get_raid_omen_level() < Raid::MAX_RAID_OMEN_LEVEL {
            let amplifier = player
                .living_entity
                .get_effect(&StatusEffect::RAID_OMEN)
                .map(|e| e.amplifier);
            if let Some(amplifier) = amplifier
                && raid.absorb_raid_omen(amplifier)
            {
                player.increment_stat(
                    pumpkin_data::statistic::StatisticCategory::Custom,
                    pumpkin_data::statistic::CustomStatistic::RaidTrigger as i32,
                    1,
                );
                player.trigger_advancement(
                    crate::entity::player::advancement::trigger::AdvancementTrigger::RaidOmen,
                );
            }
        }
        Some(id)
    }

    /// Vanilla `Raids.getOrCreateRaid`: the active raid around `center`, or a new one.
    pub fn get_or_create_raid(&mut self, center: BlockPos, world: &Arc<World>) -> i32 {
        let raid_center_pos = center;

        let existing_id = self.raid_map.iter().find_map(|(&id, r)| {
            let dist = r
                .center
                .to_f64()
                .squared_distance_to_vec(&raid_center_pos.to_f64());
            (r.is_active() && dist <= Raid::VALID_RAID_RADIUS_SQR).then_some(id)
        });

        if let Some(id) = existing_id {
            id
        } else {
            self.next_id += 1;
            let id = self.next_id;
            let raid = Raid::new(id, raid_center_pos, world.level_info.load().difficulty);
            self.raid_map.insert(id, raid);
            id
        }
    }

    /// Vanilla `Raids.tick`: the `raids` game rule stops every raid; stopped raids are
    /// dropped before they tick.
    pub fn tick(&mut self, world: &Arc<World>) {
        self.tick_counter += 1;
        let raids_rule = world.level_info.load().game_rules.raids;
        let mut ids: Vec<i32> = self.raid_map.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let Some(mut raid) = self.raid_map.remove(&id) else {
                continue;
            };
            if !raids_rule {
                raid.stop(world);
            }
            if raid.is_stopped() {
                continue;
            }
            let others: Vec<(i32, BlockPos, bool)> = self
                .raid_map
                .values()
                .map(|r| (r.id, r.center, r.is_active()))
                .collect();
            let raid_at = |pos: &BlockPos, me: &Raid| {
                let pos = pos.to_f64();
                let mut best: Option<i32> = None;
                let mut best_dist = Raid::VALID_RAID_RADIUS_SQR;
                let mine = std::iter::once((me.id, me.center, me.is_active()));
                for (rid, center, active) in others.iter().copied().chain(mine) {
                    let dist = center.to_f64().squared_distance_to_vec(&pos);
                    if active && dist < best_dist {
                        best = Some(rid);
                        best_dist = dist;
                    }
                }
                best == Some(me.id)
            };
            raid.tick(world, &raid_at);
            self.raid_map.insert(id, raid);
        }
    }
}

/// Vanilla `Raids.canJoinRaid`.
pub(crate) fn can_join_raid(raider: &dyn Raider) -> bool {
    let living = &raider.get_mob_entity().living_entity;
    living.health.load() > 0.0
        && !living.dead.load(Ordering::Relaxed)
        && raider.can_join_raid()
        && living.no_action_time.load(Ordering::Relaxed) <= Raid::MAX_NO_ACTION_TIME
}

/// Vanilla `Raider.hurtServer`: a raider in an active raid refreshes the raid bar before the
/// damage is applied, so the bar shows the health from before this hit.
pub fn raider_hurt(raider: &dyn Raider) {
    let Some(id) = raider.get_raider_data().raid_id.load() else {
        return;
    };
    let world = raider
        .get_mob_entity()
        .living_entity
        .entity
        .world
        .load_full();
    let mut raids = world
        .raids
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(raid) = raids.get_mut(id)
        && raid.is_active()
    {
        raid.update_bossbar(&world);
    }
}

/// Vanilla `Raider.aiStep` before the patrolling monster step: a raider that may join
/// raids looks for one around it every second; one in a raid stays busy while it targets a
/// player or an iron golem.
pub fn raider_ai_step(raider: &dyn Raider) {
    let living = &raider.get_mob_entity().living_entity;
    let entity = &living.entity;
    if living.health.load() <= 0.0 || living.dead.load(Ordering::Relaxed) {
        return;
    }
    let world = entity.world.load_full();
    let data = raider.get_raider_data();
    let mut raids = world
        .raids
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Vanilla links a loaded raider to its saved raid in `readAdditionalSaveData`; here that
    // happens on its first tick. A raid id whose raid is gone is no raid.
    if let Some(id) = data.raid_id.load() {
        match raids.get_mut(id) {
            None => data.raid_id.store(None),
            Some(raid) => {
                let wave = raider.get_wave();
                let known = raid
                    .group_raider_map
                    .get(&wave)
                    .is_some_and(|set| set.contains(&entity.entity_uuid));
                if !known && let Some(dyn_self) = world.get_entity_by_id(entity.entity_id) {
                    raid.add_wave_mob(&world, wave, entity.entity_uuid, 0.0, false);
                    if raider.is_patrol_leader() {
                        raid.set_leader(wave, &dyn_self);
                    }
                }
            }
        }
    }
    if !raider.can_join_raid() {
        return;
    }
    if data.raid_id.load().is_none() {
        let game_time = world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .world_age;
        if game_time % 20 != 0 {
            return;
        }
        let Some(raid) = raids.get_raid_at_mut(&entity.block_pos.load()) else {
            return;
        };
        if !can_join_raid(raider) {
            return;
        }
        let Some(dyn_self) = world.get_entity_by_id(entity.entity_id) else {
            return;
        };
        let wave = raid.get_groups_spawned();
        raid.join_raid(&world, wave, &dyn_self, None, true);
    } else if let Some(target) = raider.get_mob_entity().get_target() {
        let target_type = target.get_entity().entity_type;
        if target_type == &EntityType::PLAYER || target_type == &EntityType::IRON_GOLEM {
            living.no_action_time.store(0, Ordering::Relaxed);
        }
    }
}

/// Vanilla `Raider.die`: the raid loses the raider (and its leader); a player killer becomes
/// a hero of the village.
pub fn on_raider_death(raider: &dyn Raider, killer: Option<&dyn EntityBase>) {
    let entity = &raider.get_mob_entity().living_entity.entity;
    let Some(raid_id) = raider.get_raider_data().raid_id.load() else {
        return;
    };
    let world = entity.world.load_full();
    let mut raids = world
        .raids
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(raid) = raids.get_mut(raid_id) else {
        return;
    };
    let wave = raider.get_wave();
    if raider.is_patrol_leader() {
        raid.remove_leader(wave);
    }
    if let Some(killer) = killer
        && killer.get_entity().entity_type == &EntityType::PLAYER
    {
        raid.add_hero_of_the_village(killer.get_entity().entity_uuid);
    }
    let dyn_self = world.get_entity_by_id(entity.entity_id);
    raid.remove_from_raid(&world, wave, entity.entity_uuid, dyn_self.as_ref(), false);
    raider.get_raider_data().raid_id.store(None);
}

fn uuid_tag(uuid: Uuid) -> NbtTag {
    let v = uuid.as_u128();
    NbtTag::IntArray(vec![
        (v >> 96) as u32 as i32,
        (v >> 64) as u32 as i32,
        (v >> 32) as u32 as i32,
        v as u32 as i32,
    ])
}

fn tag_uuid(tag: &NbtTag) -> Option<Uuid> {
    let NbtTag::IntArray(ints) = tag else {
        return None;
    };
    let [a, b, c, d] = ints[..] else {
        return None;
    };
    Some(Uuid::from_u128(
        (u128::from(a as u32) << 96)
            | (u128::from(b as u32) << 64)
            | (u128::from(c as u32) << 32)
            | u128::from(d as u32),
    ))
}

impl Raid {
    /// Vanilla `Raid.MAP_CODEC` (with the `id` of `Raids.RaidWithId`).
    fn to_nbt(&self) -> NbtCompound {
        let mut nbt = NbtCompound::new();
        nbt.put_int("id", self.id);
        nbt.put_bool("started", self.started);
        nbt.put_bool("active", self.active);
        nbt.put_long("ticks_active", self.ticks_active as i64);
        nbt.put_int("raid_omen_level", self.raid_omen_level);
        nbt.put_int("groups_spawned", self.groups_spawned);
        nbt.put_int("cooldown_ticks", self.raid_cooldown_ticks);
        nbt.put_int("post_raid_ticks", self.post_raid_ticks);
        nbt.put_float("total_health", self.total_health);
        nbt.put_int("group_count", self.num_groups);
        nbt.put_string("status", self.status.get_serialized_name().to_string());
        nbt.put(
            "center",
            NbtTag::IntArray(vec![self.center.0.x, self.center.0.y, self.center.0.z]),
        );
        nbt.put_list(
            "heroes_of_the_village",
            self.heroes_of_the_village
                .iter()
                .copied()
                .map(uuid_tag)
                .collect(),
        );
        nbt
    }

    fn from_nbt(nbt: &NbtCompound, difficulty: Difficulty) -> Option<Self> {
        let id = nbt.get_int("id")?;
        let center = nbt.get_int_array("center")?;
        let [x, y, z] = center[..] else {
            return None;
        };
        let mut raid = Self::new(id, BlockPos(Vector3::new(x, y, z)), difficulty);
        raid.started = nbt.get_bool("started").unwrap_or(false);
        raid.active = nbt.get_bool("active").unwrap_or(false);
        raid.ticks_active = nbt.get_long("ticks_active").unwrap_or(0).max(0) as u64;
        raid.raid_omen_level = nbt.get_int("raid_omen_level").unwrap_or(0);
        raid.groups_spawned = nbt.get_int("groups_spawned").unwrap_or(0);
        raid.raid_cooldown_ticks = nbt.get_int("cooldown_ticks").unwrap_or(0);
        raid.post_raid_ticks = nbt.get_int("post_raid_ticks").unwrap_or(0);
        raid.total_health = nbt.get_float("total_health").unwrap_or(0.0);
        raid.num_groups = nbt.get_int("group_count").unwrap_or(raid.num_groups);
        raid.status = match nbt.get_string("status").unwrap_or("ongoing") {
            "victory" => RaidStatus::Victory,
            "loss" => RaidStatus::Loss,
            "stopped" => RaidStatus::Stopped,
            _ => RaidStatus::Ongoing,
        };
        raid.heroes_of_the_village = nbt
            .get_list("heroes_of_the_village")
            .unwrap_or_default()
            .iter()
            .filter_map(tag_uuid)
            .collect();
        Some(raid)
    }
}

impl Raids {
    /// Vanilla `Raids` saved data (`data/minecraft/raids.dat` of the dimension).
    #[must_use]
    pub fn to_nbt(&self) -> NbtCompound {
        let mut ids: Vec<&i32> = self.raid_map.keys().collect();
        ids.sort_unstable();
        let mut nbt = NbtCompound::new();
        nbt.put_list(
            "raids",
            ids.into_iter()
                .map(|id| NbtTag::Compound(self.raid_map[id].to_nbt()))
                .collect(),
        );
        nbt.put_int("next_id", self.next_id);
        nbt.put_int("tick", self.tick_counter as i32);
        nbt
    }

    #[must_use]
    pub fn from_nbt(nbt: &NbtCompound, difficulty: Difficulty) -> Self {
        let mut raids = Self {
            next_id: nbt.get_int("next_id").unwrap_or(1),
            tick_counter: nbt.get_int("tick").unwrap_or(0).max(0) as u64,
            ..Self::default()
        };
        for tag in nbt.get_list("raids").unwrap_or_default() {
            if let NbtTag::Compound(c) = tag
                && let Some(raid) = Raid::from_nbt(c, difficulty)
            {
                raids.raid_map.insert(raid.id, raid);
            }
        }
        raids
    }
}
