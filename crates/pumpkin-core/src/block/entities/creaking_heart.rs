use pumpkin_data::damage::DamageType;
use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use crossbeam::atomic::AtomicCell;
use pumpkin_data::block_properties::{
    CreakingHeartLikeProperties, CreakingHeartState, GlowLichenLikeProperties,
};
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::particle::Particle;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockDirection, BlockStateId};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::VarInt;
use pumpkin_protocol::java::client::play::CEntityStatus;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;
use rand::seq::SliceRandom;
use uuid::Uuid;

use crate::block::blocks::creaking_heart::CreakingHeartBlock;
use crate::entity::EntityBase;
use crate::entity::mob::Mob;
use crate::entity::mob::creaking::CreakingEntity;
use crate::entity::player::Player;
use crate::entity::spawn_util::{SpawnStrategy, try_spawn_mob};
use crate::world::World;

use super::BlockEntity;

const PLAYER_DETECTION_RANGE: f64 = 32.0;
const DISTANCE_CREAKING_TOO_FAR: f64 = 34.0;
const SPAWN_RANGE_XZ: i32 = 16;
const SPAWN_RANGE_Y: i32 = 8;
const ATTEMPTS_PER_SPAWN: i32 = 5;
const UPDATE_TICKS: i32 = 20;
const UPDATE_TICKS_VARIANCE: i32 = 5;
const HURT_CALL_TOTAL_TICKS: i32 = 100;
const HURT_CALL_INTERVAL: i32 = 10;
const HURT_CALL_PARTICLE_TICKS: i32 = 50;
const MAX_DEPTH: i32 = 2;
const MAX_COUNT: i32 = 64;
const TICKS_GRACE_PERIOD: i64 = 30;

/// Vanilla `CreakingHeartBlockEntity.creakingInfo`: the bound creaking, or only its UUID until
/// it is found in the world again.
enum CreakingInfo {
    Creaking(Arc<dyn EntityBase>),
    Uuid(Uuid),
}

/// A creaking's death cause: damage type, direct source and causing entity.
pub type ProtectorKill<'a> = (
    DamageType,
    Option<&'a dyn crate::entity::EntityBase>,
    Option<&'a dyn crate::entity::EntityBase>,
);

pub struct CreakingHeartBlockEntity {
    pub position: BlockPos,
    creaking_info: Mutex<Option<CreakingInfo>>,
    ticks_existed: AtomicI64,
    ticker: AtomicI32,
    emitter: AtomicI32,
    emitter_target: AtomicCell<Option<Vector3<f64>>>,
    output_signal: AtomicI32,
}

fn as_creaking(entity: &Arc<dyn EntityBase>) -> Option<&CreakingEntity> {
    entity.cast_any().downcast_ref::<CreakingEntity>()
}

impl BlockEntity for CreakingHeartBlockEntity {
    fn resource_location(&self) -> &'static str {
        Self::ID
    }

    fn get_position(&self) -> BlockPos {
        self.position
    }

    fn from_nbt(nbt: &NbtCompound, position: BlockPos) -> Self
    where
        Self: Sized,
    {
        let entity = Self::new(position);
        // Vanilla `loadAdditional`: `setCreakingInfo(uuid)` or `clearCreakingInfo`.
        if let Some(uuid) = nbt.get_uuid("creaking") {
            *entity.info() = Some(CreakingInfo::Uuid(uuid));
        }
        entity
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        if let Some(uuid) = self.creaking_uuid() {
            nbt.put_uuid("creaking", uuid);
        }
    }

    /// Vanilla `getUpdateTag` is `saveCustomOnly`.
    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        self.write_nbt(&mut nbt);
        Some(nbt)
    }

    /// Vanilla `serverTick`; the ticker only exists while the heart is not uprooted.
    fn tick(&self, world: &Arc<World>) {
        let state_id = world.get_block_state_id(&self.position);
        if Block::from_state_id(state_id) != &Block::CREAKING_HEART
            || CreakingHeartLikeProperties::from_state_id(state_id).creaking_heart_state
                == CreakingHeartState::Uprooted
        {
            return;
        }
        self.ticks_existed.fetch_add(1, Ordering::Relaxed);

        let signal = self.compute_analog_output_signal(world);
        if self.output_signal.swap(signal, Ordering::Relaxed) != signal {
            world.update_neighbour_for_output_signal(&self.position, &Block::CREAKING_HEART);
        }

        self.tick_emitter(world);

        if self.ticker.fetch_sub(1, Ordering::Relaxed) >= 0 {
            return;
        }
        self.ticker.store(
            UPDATE_TICKS + rand::rng().random_range(0..UPDATE_TICKS_VARIANCE),
            Ordering::Relaxed,
        );

        let new_state = self.update_creaking_state(world, state_id);
        if new_state != state_id {
            world.set_block_state(&self.position, new_state, BlockFlags::NOTIFY_ALL);
            if CreakingHeartLikeProperties::from_state_id(new_state).creaking_heart_state
                == CreakingHeartState::Uprooted
            {
                return;
            }
        }

        let has_info = self.info().is_some();
        if has_info {
            if let Some(creaking) = self.get_creaking_protector(world) {
                let Some(c) = as_creaking(&creaking) else {
                    return;
                };
                let active = CreakingHeartBlock::creaking_active(world, &self.position);
                let persistent = c
                    .get_mob_entity()
                    .persistence_required
                    .load(Ordering::Relaxed);
                if (!active && !persistent)
                    || self.distance_to_creaking(world) > DISTANCE_CREAKING_TOO_FAR
                    || c.player_is_stuck_in_you_nearby()
                {
                    self.remove_protector(world, None);
                }
            }
            return;
        }

        if CreakingHeartLikeProperties::from_state_id(new_state).creaking_heart_state
            != CreakingHeartState::Awake
            || !world.should_spawn_monsters()
        {
            return;
        }
        let corner = self.position.to_f64();
        if world
            .get_nearest_player(corner, PLAYER_DETECTION_RANGE, |player| {
                !player.is_spectator()
            })
            .is_none()
        {
            return;
        }
        if let Some(creaking) = self.spawn_protector(world) {
            *self.info() = Some(CreakingInfo::Creaking(creaking.clone()));
            creaking.make_sound(Sound::EntityCreakingSpawn);
            world.play_sound_fine(
                Sound::BlockCreakingHeartSpawn,
                SoundCategory::Blocks,
                &self.position.to_centered_f64(),
                1.0,
                1.0,
            );
        }
    }

    /// Vanilla `preRemoveSideEffects`.
    fn on_block_replaced(self: Arc<Self>, world: &Arc<World>, _position: &BlockPos) {
        self.remove_protector(world, None);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl CreakingHeartBlockEntity {
    pub const ID: &'static str = "minecraft:creaking_heart";

    #[must_use]
    pub const fn new(position: BlockPos) -> Self {
        Self {
            position,
            creaking_info: Mutex::new(None),
            ticks_existed: AtomicI64::new(0),
            ticker: AtomicI32::new(0),
            emitter: AtomicI32::new(0),
            emitter_target: AtomicCell::new(None),
            output_signal: AtomicI32::new(0),
        }
    }

    fn info(&self) -> std::sync::MutexGuard<'_, Option<CreakingInfo>> {
        self.creaking_info
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The bound creaking's UUID, as saved under `creaking`.
    pub fn creaking_uuid(&self) -> Option<Uuid> {
        match &*self.info() {
            Some(CreakingInfo::Creaking(creaking)) => Some(creaking.get_entity().entity_uuid),
            Some(CreakingInfo::Uuid(uuid)) => Some(*uuid),
            None => None,
        }
    }

    /// Vanilla `setCreakingInfo(UUID)`: restarts the grace period for finding it.
    fn set_creaking_uuid(&self, uuid: Uuid) {
        *self.info() = Some(CreakingInfo::Uuid(uuid));
        self.ticks_existed.store(0, Ordering::Relaxed);
    }

    /// Vanilla `getCreakingProtector`.
    fn get_creaking_protector(&self, world: &World) -> Option<Arc<dyn EntityBase>> {
        let uuid = match &*self.info() {
            None => return None,
            Some(CreakingInfo::Creaking(creaking)) => {
                if !creaking.get_entity().is_removed() {
                    return Some(creaking.clone());
                }
                creaking.get_entity().entity_uuid
            }
            Some(CreakingInfo::Uuid(uuid)) => *uuid,
        };
        let was_bound = matches!(&*self.info(), Some(CreakingInfo::Creaking(_)));
        if was_bound {
            self.set_creaking_uuid(uuid);
        }
        if let Some(entity) = world.get_entity_by_uuid(uuid)
            && as_creaking(&entity).is_some()
        {
            *self.info() = Some(CreakingInfo::Creaking(entity.clone()));
            return Some(entity);
        }
        if self.ticks_existed.load(Ordering::Relaxed) >= TICKS_GRACE_PERIOD {
            *self.info() = None;
        }
        None
    }

    /// Vanilla `isProtector`: only the creaking this heart currently has.
    pub fn is_protector(&self, world: &World, creaking_uuid: Uuid) -> bool {
        self.get_creaking_protector(world)
            .is_some_and(|creaking| creaking.get_entity().entity_uuid == creaking_uuid)
    }

    fn distance_to_creaking(&self, world: &World) -> f64 {
        self.get_creaking_protector(world).map_or(0.0, |creaking| {
            let pos = creaking.get_entity().pos.load();
            let bottom = Vector3::new(
                f64::from(self.position.0.x) + 0.5,
                f64::from(self.position.0.y),
                f64::from(self.position.0.z) + 0.5,
            );
            pos.squared_distance_to_vec(&bottom).sqrt()
        })
    }

    /// Vanilla `computeAnalogOutputSignal`.
    fn compute_analog_output_signal(&self, world: &World) -> i32 {
        let has_info = self.info().is_some();
        if !has_info || self.get_creaking_protector(world).is_none() {
            return 0;
        }
        let distance = self.distance_to_creaking(world).clamp(0.0, 32.0) / 32.0;
        15 - (distance * 15.0).floor() as i32
    }

    /// Vanilla `getAnalogOutputSignal`.
    #[must_use]
    pub fn analog_output_signal(&self) -> u8 {
        self.output_signal.load(Ordering::Relaxed) as u8
    }

    /// Vanilla `updateCreakingState`.
    fn update_creaking_state(&self, world: &World, state_id: BlockStateId) -> BlockStateId {
        let mut props = CreakingHeartLikeProperties::from_state_id(state_id);
        let has_info = self.info().is_some();
        props.creaking_heart_state =
            if !CreakingHeartBlock::has_required_logs(world, &self.position, props.axis)
                && !has_info
            {
                CreakingHeartState::Uprooted
            } else if CreakingHeartBlock::creaking_active(world, &self.position) {
                CreakingHeartState::Awake
            } else {
                CreakingHeartState::Dormant
            };
        props.to_state_id(&Block::CREAKING_HEART)
    }

    /// Vanilla `spawnProtector`.
    fn spawn_protector(&self, world: &Arc<World>) -> Option<Arc<CreakingEntity>> {
        let creaking = try_spawn_mob(
            &pumpkin_data::entity::EntityType::CREAKING,
            CreakingEntity::new,
            world,
            &self.position,
            ATTEMPTS_PER_SPAWN,
            SPAWN_RANGE_XZ,
            SPAWN_RANGE_Y,
            SpawnStrategy::OnTopOfColliderNoLeaves,
            true,
        )?;
        let entity = creaking.get_entity();
        world.emit_game_event_by(
            Some(creaking.as_ref() as &dyn EntityBase),
            GameEvent::EntityPlace.name(),
            entity.pos.load(),
        );
        // Entity event 60: `LivingEntity.makePoofParticles`.
        world.broadcast_to_chunk(
            entity.chunk_pos.load(),
            &CEntityStatus::new(entity.entity_id, 60),
        );
        creaking.set_transient(self.position);
        Some(creaking)
    }

    /// Hurt sounds and the particle trail between the heart and its creaking.
    fn tick_emitter(&self, world: &Arc<World>) {
        let emitter = self.emitter.load(Ordering::Relaxed);
        if emitter <= 0 {
            return;
        }
        if emitter > HURT_CALL_PARTICLE_TICKS {
            self.emit_particles(world, 1, true);
            self.emit_particles(world, 1, false);
        }
        if emitter % HURT_CALL_INTERVAL == 0
            && let Some(target) = self.emitter_target.load()
        {
            if let Some(creaking) = self.get_creaking_protector(world) {
                self.emitter_target
                    .store(Some(creaking.get_entity().bounding_box.load().get_center()));
            }
            let center = self.position.to_centered_f64();
            let t = 0.2 + 0.8 * (HURT_CALL_TOTAL_TICKS - emitter) as f32 / 100.0;
            let pos = (center - target) * f64::from(t) + target;
            let volume = emitter as f32 / 2.0 / 100.0 + 0.5;
            world.play_sound_fine(
                Sound::BlockCreakingHeartHurt,
                SoundCategory::Blocks,
                &BlockPos::floored_v(pos).to_centered_f64(),
                volume,
                1.0,
            );
        }
        self.emitter.fetch_sub(1, Ordering::Relaxed);
    }

    /// Vanilla `creakingHurt`: called when the bound creaking is hit.
    pub fn creaking_hurt(&self, world: &Arc<World>) {
        let Some(creaking) = self.get_creaking_protector(world) else {
            return;
        };
        if self.emitter.load(Ordering::Relaxed) > 0 {
            return;
        }
        self.emit_particles(world, 20, false);
        let state_id = world.get_block_state_id(&self.position);
        if CreakingHeartLikeProperties::from_state_id(state_id).creaking_heart_state
            == CreakingHeartState::Awake
        {
            let count = rand::rng().random_range(2..=3);
            for _ in 0..count {
                if let Some(pos) = self.spread_resin(world) {
                    world.play_sound_fine(
                        Sound::BlockResinPlace,
                        SoundCategory::Blocks,
                        &pos.to_centered_f64(),
                        1.0,
                        1.0,
                    );
                    world.emit_game_event(GameEvent::BlockPlace.name(), pos.to_centered_f64());
                }
            }
        }
        self.emitter.store(HURT_CALL_TOTAL_TICKS, Ordering::Relaxed);
        self.emitter_target
            .store(Some(creaking.get_entity().bounding_box.load().get_center()));
    }

    /// Vanilla `spreadResin`: a breadth-first walk over the attached pale oak logs that puts
    /// one resin clump face on the first free side it finds.
    fn spread_resin(&self, world: &Arc<World>) -> Option<BlockPos> {
        let is_log = |pos: &BlockPos| {
            world
                .get_block(pos)
                .has_tag(&tag::Block::MINECRAFT_PALE_OAK_LOGS)
        };
        let mut placed = None;
        breadth_first_traversal(
            self.position,
            MAX_DEPTH,
            MAX_COUNT,
            |pos, add| {
                for direction in shuffled_directions() {
                    let neighbour = pos.offset(direction.to_offset());
                    if is_log(&neighbour) {
                        add(neighbour);
                    }
                }
            },
            |pos| {
                if !is_log(&pos) {
                    return Traversal::Accept;
                }
                for direction in shuffled_directions() {
                    let neighbour = pos.offset(direction.to_offset());
                    let state_id = world.get_block_state_id(&neighbour);
                    let clump = if state_id.to_state().is_air() {
                        Some(GlowLichenLikeProperties::default(&Block::RESIN_CLUMP))
                    } else if state_id == Block::WATER.default_state.id {
                        let mut props = GlowLichenLikeProperties::default(&Block::RESIN_CLUMP);
                        props.waterlogged = true;
                        Some(props)
                    } else if Block::from_state_id(state_id) == &Block::RESIN_CLUMP {
                        Some(GlowLichenLikeProperties::from_state_id(state_id))
                    } else {
                        None
                    };
                    let Some(mut clump) = clump else {
                        continue;
                    };
                    let face = face_mut(&mut clump, direction.opposite());
                    if *face {
                        continue;
                    }
                    *face = true;
                    world.set_block_state(
                        &neighbour,
                        clump.to_state_id(&Block::RESIN_CLUMP),
                        BlockFlags::NOTIFY_ALL,
                    );
                    placed = Some(neighbour);
                    return Traversal::Stop;
                }
                Traversal::Accept
            },
        );
        placed
    }

    /// Vanilla `emitParticles`: trails between the heart and the creaking's bounding box.
    fn emit_particles(&self, world: &World, count: i32, toward_creaking: bool) {
        let Some(creaking) = self.get_creaking_protector(world) else {
            return;
        };
        let color: i32 = if toward_creaking {
            16_545_810
        } else {
            6_250_335
        };
        let mut random = rand::rng();
        for _ in 0..count {
            let bbox = creaking.get_entity().bounding_box.load();
            let mut start = Vector3::new(
                bbox.min.x + random.random::<f64>() * (bbox.max.x - bbox.min.x),
                bbox.min.y + random.random::<f64>() * (bbox.max.y - bbox.min.y),
                bbox.min.z + random.random::<f64>() * (bbox.max.z - bbox.min.z),
            );
            let mut target = self.position.to_f64()
                + Vector3::new(random.random(), random.random(), random.random());
            if toward_creaking {
                std::mem::swap(&mut start, &mut target);
            }
            let mut data = Vec::with_capacity(29);
            for v in [target.x, target.y, target.z] {
                data.extend_from_slice(&v.to_be_bytes());
            }
            data.extend_from_slice(&color.to_be_bytes());
            if VarInt(random.random_range(0..40) + 10)
                .encode(&mut data)
                .is_err()
            {
                return;
            }
            world.spawn_particle_with_data(
                Particle::Trail,
                start,
                Vector3::new(0.0, 0.0, 0.0),
                0.0,
                1,
                &data,
            );
        }
    }

    /// Vanilla `removeProtector`: without a cause the creaking crumbles at once, otherwise it
    /// twitches and dies.
    /// `killed` is vanilla's non-null `DamageSource`: its type, direct source and causing entity
    /// (a player or an explosion broke the heart).
    pub fn remove_protector(&self, world: &World, killed: Option<ProtectorKill<'_>>) {
        if let Some(creaking) = self.get_creaking_protector(world)
            && let Some(c) = as_creaking(&creaking)
        {
            if let Some((damage_type, source, cause)) = killed {
                c.creaking_death_effects(damage_type, source, cause);
                c.set_tearing_down();
                c.get_mob_entity().living_entity.health.store(0.0);
            } else {
                c.tear_down();
            }
            *self.info() = None;
        }
    }

    /// Vanilla `CreakingHeartBlock.playerWillDestroy`: breaking the heart kills its creaking
    /// and a natural heart drops 20-24 experience.
    pub fn player_will_destroy(
        world: &Arc<World>,
        position: &BlockPos,
        state_id: BlockStateId,
        player: Option<&Player>,
    ) {
        let Some(player) = player else {
            return;
        };
        if let Some(be) = world.get_block_entity(position)
            && let Some(heart) = be.as_any().downcast_ref::<Self>()
        {
            // `damageSources().playerAttack(player)`.
            let attacker = player as &dyn crate::entity::EntityBase;
            heart.remove_protector(
                world,
                Some((DamageType::PLAYER_ATTACK, Some(attacker), Some(attacker))),
            );
            Self::try_award_experience(world, position, state_id, Some(player));
        }
    }

    /// Vanilla `CreakingHeartBlock.onExplosionHit` for block-destroying explosions.
    pub fn explosion_hit(
        world: &Arc<World>,
        position: &BlockPos,
        state_id: BlockStateId,
        damage_source: ProtectorKill<'_>,
        indirect_player: Option<&Player>,
    ) {
        if let Some(be) = world.get_block_entity(position)
            && let Some(heart) = be.as_any().downcast_ref::<Self>()
        {
            // `removeProtector(explosion.getDamageSource())`.
            heart.remove_protector(world, Some(damage_source));
            if indirect_player.is_some() {
                Self::try_award_experience(world, position, state_id, indirect_player);
            }
        }
    }

    /// Vanilla `CreakingHeartBlock.tryAwardExperience`.
    fn try_award_experience(
        world: &Arc<World>,
        position: &BlockPos,
        state_id: BlockStateId,
        player: Option<&Player>,
    ) {
        let Some(player) = player else {
            return;
        };
        if player.gamemode.load() == pumpkin_util::GameMode::Creative
            || player.is_spectator()
            || Block::from_state_id(state_id) != &Block::CREAKING_HEART
            || !CreakingHeartLikeProperties::from_state_id(state_id).natural
        {
            return;
        }
        let amount = rand::rng().random_range(20..=24);
        crate::entity::experience_orb::ExperienceOrbEntity::spawn(
            world,
            position.to_centered_f64(),
            amount,
        );
    }
}

fn shuffled_directions() -> [BlockDirection; 6] {
    let mut directions = BlockDirection::all();
    directions.shuffle(&mut rand::rng());
    directions
}

const fn face_mut(props: &mut GlowLichenLikeProperties, direction: BlockDirection) -> &mut bool {
    match direction {
        BlockDirection::Down => &mut props.down,
        BlockDirection::Up => &mut props.up,
        BlockDirection::North => &mut props.north,
        BlockDirection::South => &mut props.south,
        BlockDirection::West => &mut props.west,
        BlockDirection::East => &mut props.east,
    }
}

#[derive(PartialEq, Eq)]
enum Traversal {
    Accept,
    Stop,
}

/// Vanilla `BlockPos.breadthFirstTraversal` (without `SKIP`, which the heart never returns).
fn breadth_first_traversal(
    start: BlockPos,
    max_depth: i32,
    max_count: i32,
    mut children: impl FnMut(BlockPos, &mut dyn FnMut(BlockPos)),
    mut visitor: impl FnMut(BlockPos) -> Traversal,
) -> i32 {
    let mut queue = std::collections::VecDeque::from([(start, 0)]);
    let mut visited = std::collections::HashSet::new();
    let mut count = 0;
    while let Some((pos, depth)) = queue.pop_front() {
        if !visited.insert(pos) {
            continue;
        }
        if visitor(pos) == Traversal::Stop {
            break;
        }
        count += 1;
        if count >= max_count {
            return count;
        }
        if depth < max_depth {
            children(pos, &mut |child| queue.push_back((child, depth + 1)));
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use pumpkin_util::math::position::BlockPos;

    use super::{Traversal, breadth_first_traversal};

    #[tokio::test]
    async fn heart_uproots_only_without_logs_and_creaking() {
        use pumpkin_data::Block;
        use pumpkin_data::block_properties::{
            Axis, CreakingHeartLikeProperties, CreakingHeartState, PaleOakWoodLikeProperties,
        };
        use pumpkin_world::world::BlockFlags;

        use crate::block::blocks::creaking_heart::CreakingHeartBlock;
        use crate::block::entities::BlockEntity;

        let folder = tempfile::tempdir().expect("tempdir");
        let world = crate::entity::ai::test_support::world(&folder);
        world.level.loaded_chunks.insert(
            pumpkin_util::math::vector2::Vector2::new(0, 0),
            pumpkin_world::chunk::ChunkData::empty_sync(0, 0),
        );
        let pos = BlockPos::new(0, 64, 0);
        let mut log = PaleOakWoodLikeProperties::default(&Block::PALE_OAK_LOG);
        log.axis = Axis::Y;
        let log = log.to_state_id(&Block::PALE_OAK_LOG);
        world.set_block_state(&pos.down(), log, BlockFlags::FORCE_STATE);
        world.set_block_state(&pos.up(), log, BlockFlags::FORCE_STATE);
        let mut heart = CreakingHeartLikeProperties::default(&Block::CREAKING_HEART);
        heart.axis = Axis::Y;
        heart.creaking_heart_state = CreakingHeartState::Dormant;
        world.set_block_state(
            &pos,
            heart.to_state_id(&Block::CREAKING_HEART),
            BlockFlags::FORCE_STATE,
        );
        assert!(CreakingHeartBlock::has_required_logs(
            world.as_ref(),
            &pos,
            Axis::Y
        ));

        let state = || {
            CreakingHeartLikeProperties::from_state_id(world.get_block_state_id(&pos))
                .creaking_heart_state
        };
        let be = super::CreakingHeartBlockEntity::new(pos);
        world.set_block_state(
            &pos.up(),
            Block::AIR.default_state.id,
            BlockFlags::FORCE_STATE,
        );
        assert!(!CreakingHeartBlock::has_required_logs(
            world.as_ref(),
            &pos,
            Axis::Y
        ));

        // A bound creaking (not found yet) keeps the heart rooted during the grace period.
        be.set_creaking_uuid(uuid::Uuid::new_v4());
        be.tick(&world);
        be.tick(&world);
        assert_ne!(state(), CreakingHeartState::Uprooted);
        assert_eq!(be.analog_output_signal(), 0);

        // Without one, the next update uproots it.
        for _ in 0..60 {
            be.tick(&world);
        }
        assert_eq!(state(), CreakingHeartState::Uprooted);
        assert_eq!(
            be.creaking_uuid(),
            None,
            "an unfound creaking is forgotten after 30 ticks"
        );
    }

    #[test]
    fn traversal_counts_and_depth_like_vanilla() {
        // A line of positions along x: depth 2 reaches x = 2 and visits 3 nodes.
        let visited = std::cell::RefCell::new(Vec::new());
        let count = breadth_first_traversal(
            BlockPos::new(0, 0, 0),
            2,
            64,
            |pos, add| add(BlockPos::new(pos.0.x + 1, 0, 0)),
            |pos| {
                visited.borrow_mut().push(pos.0.x);
                Traversal::Accept
            },
        );
        assert_eq!(count, 3);
        assert_eq!(*visited.borrow(), vec![0, 1, 2]);
        // STOP ends the walk before counting the node.
        let count = breadth_first_traversal(
            BlockPos::new(0, 0, 0),
            2,
            64,
            |pos, add| add(BlockPos::new(pos.0.x + 1, 0, 0)),
            |pos| {
                if pos.0.x == 1 {
                    Traversal::Stop
                } else {
                    Traversal::Accept
                }
            },
        );
        assert_eq!(count, 1);
    }
}
