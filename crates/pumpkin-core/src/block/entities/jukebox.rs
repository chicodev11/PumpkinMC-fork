use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use pumpkin_data::data_component_impl::JukeboxPlayableImpl;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::Taggable;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::position::BlockPos;
use rand::RngExt;

use crate::block::entities::BlockEntity;
use crate::world::World;
use pumpkin_inventory::{Clearable, Inventory};

/// Matches vanilla's `JukeboxBlockEntity`
pub struct JukeboxBlockEntity {
    position: BlockPos,
    world: OnceLock<Weak<World>>,
    /// The record item stored in the jukebox (`RecordItem` in NBT)
    record_stack: Arc<Mutex<ItemStack>>,
    /// Serializes record snapshots, storage, playback, and `has_record` updates.
    record_transition: Mutex<()>,
    /// Ticks since the current song started playing
    ticks_since_song_started: AtomicU64,
    /// Length of the current song in ticks (0 if not playing)
    song_length_ticks: AtomicU64,
    dirty: AtomicBool,
    comparator_dirty: AtomicBool,
    /// 26.4 `playlistPosition`: the slot of the container above the last disc came from.
    playlist_position: Mutex<Option<i32>>,
}

const RECORD_ITEM_NBT_KEY: &str = "RecordItem";
const TICKS_SINCE_SONG_STARTED_NBT_KEY: &str = "ticks_since_song_started";
const PLAYLIST_POSITION_NBT_KEY: &str = "playlist_position";

impl BlockEntity for JukeboxBlockEntity {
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
        let record_stack = nbt
            .get_compound(RECORD_ITEM_NBT_KEY)
            .and_then(ItemStack::read_item_stack)
            .unwrap_or_else(|| ItemStack::EMPTY.clone());

        let (ticks_since_song_started, song_length_ticks) = if let Some(raw_ticks) =
            nbt.get_long(TICKS_SINCE_SONG_STARTED_NBT_KEY)
            && raw_ticks >= 0
            && let Some(song) = record_stack
                .get_data_component::<JukeboxPlayableImpl>()
                .and_then(|p| crate::block::blocks::jukebox::SongInfo::resolve(p.song))
        {
            let ticks = raw_ticks as u64;
            let end_ticks = song.length_in_ticks + Self::SONG_END_PADDING_TICKS;
            if ticks < end_ticks {
                (ticks, end_ticks)
            } else {
                (0, 0)
            }
        } else {
            (0, 0)
        };

        Self {
            position,
            world: OnceLock::new(),
            record_stack: Arc::new(Mutex::new(record_stack)),
            record_transition: Mutex::new(()),
            ticks_since_song_started: AtomicU64::new(ticks_since_song_started),
            song_length_ticks: AtomicU64::new(song_length_ticks),
            dirty: AtomicBool::new(false),
            comparator_dirty: AtomicBool::new(false),
            playlist_position: Mutex::new(nbt.get_int(PLAYLIST_POSITION_NBT_KEY)),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        let record = self
            .record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(record_nbt) = record.to_nbt() {
            nbt.put(RECORD_ITEM_NBT_KEY, record_nbt);
        }

        if self.song_length_ticks.load(Ordering::Relaxed) > 0 {
            let ticks = self.ticks_since_song_started.load(Ordering::Relaxed);
            nbt.put_long(TICKS_SINCE_SONG_STARTED_NBT_KEY, ticks as i64);
        }

        if let Some(position) = self.get_playlist_position() {
            nbt.put_int(PLAYLIST_POSITION_NBT_KEY, position);
        }
    }

    fn tick(&self, world: &Arc<World>) {
        self.world.get_or_init(|| Arc::downgrade(world));
        let song_length = self.song_length_ticks.load(Ordering::Relaxed);
        if song_length == 0 {
            // 26.4 `tickWithRecord` without a song / `tickWithoutRecord`.
            let (block, state) = world.get_block_and_state(&self.position);
            if block != &pumpkin_data::Block::JUKEBOX {
                return;
            }
            let props =
                pumpkin_data::block_properties::JukeboxLikeProperties::from_state_id(state.id);
            if props.has_record {
                if self.should_loop(world) {
                    self.try_to_advance_playlist(world, true);
                }
            } else if props.playlist_mode {
                self.try_to_advance_playlist(world, false);
            }
            return;
        }
        {
            let ticks = self.ticks_since_song_started.load(Ordering::Relaxed);
            if ticks >= song_length {
                self.stop_playing();
                // `onSongChanged`: a finished song in a playlist moves on right away.
                if self.should_loop(world) {
                    self.try_to_advance_playlist(world, true);
                }
            } else {
                if ticks.is_multiple_of(20) {
                    world.emit_game_event(
                        pumpkin_data::game_event::GameEvent::JukeboxPlay.name(),
                        self.position.to_centered_f64(),
                    );
                    let random_color = rand::rng().random_range(0..4) as f32 / 24.0;
                    // 26.4: notes rise above the container on top in playlist mode.
                    let y = if self.should_loop(world) { 2.2 } else { 1.2 };
                    world.spawn_particle(
                        pumpkin_util::math::vector3::Vector3::new(
                            f64::from(self.position.0.x) + 0.5,
                            f64::from(self.position.0.y) + y,
                            f64::from(self.position.0.z) + 0.5,
                        ),
                        pumpkin_util::math::vector3::Vector3::new(random_color, 0.0, 0.0),
                        1.0,
                        0,
                        pumpkin_data::particle::Particle::Note,
                    );
                }
                self.ticks_since_song_started
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn is_comparator_dirty(&self) -> bool {
        self.comparator_dirty.load(Ordering::Relaxed)
    }

    fn clear_comparator_dirty(&self) {
        self.comparator_dirty.store(false, Ordering::Relaxed);
    }

    fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Relaxed)
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        if let Ok(record) = self.record_stack.try_lock()
            && let Some(record_nbt) = record.to_nbt()
        {
            nbt.put("RecordItem", NbtTag::Compound(record_nbt));
        }
        nbt.put_long(
            "ticks_since_song_started",
            self.ticks_since_song_started.load(Ordering::Relaxed) as i64,
        );
        Some(nbt)
    }

    fn bedrock_block_actor_data(
        &self,
        _state_id: pumpkin_data::BlockStateId,
    ) -> Option<NbtCompound> {
        let record_guard = self.record_stack.lock().ok();
        let record = record_guard.as_deref();
        Some(build_jukebox_actor(
            self.position,
            record,
            self.ticks_since_song_started.load(Ordering::Relaxed),
        ))
    }

    fn set_world(&self, world: Weak<World>) {
        let _ = self.world.set(world);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_inventory(self: Arc<Self>) -> Option<Arc<dyn Inventory>> {
        Some(self)
    }

    fn on_block_replaced(self: Arc<Self>, world: &Arc<World>, position: &BlockPos) {
        self.world.get_or_init(|| Arc::downgrade(world));
        let record = self.clear_record();
        if !record.is_empty() {
            let spawn_pos = Self::pop_out_position(world, position);
            let entity = crate::entity::Entity::new(
                world.clone(),
                spawn_pos,
                &pumpkin_data::entity::EntityType::ITEM,
            );
            let item_entity = Arc::new(crate::entity::item::ItemEntity::new(entity, record));
            world.spawn_entity(item_entity);
        }
        world.emit_game_event(
            pumpkin_data::game_event::GameEvent::JukeboxStopPlay.name(),
            position.to_centered_f64(),
        );
        world.sync_world_event(
            pumpkin_data::world::WorldEvent::SoundStopJukeboxSong,
            *position,
            0,
        );
    }
}

impl JukeboxBlockEntity {
    pub const ID: &'static str = "minecraft:jukebox";
    pub const SONG_END_PADDING_TICKS: u64 = 20;

    #[must_use]
    pub fn new(position: BlockPos) -> Self {
        Self {
            position,
            world: OnceLock::new(),
            record_stack: Arc::new(Mutex::new(ItemStack::EMPTY.clone())),
            record_transition: Mutex::new(()),
            ticks_since_song_started: AtomicU64::new(0),
            song_length_ticks: AtomicU64::new(0),
            dirty: AtomicBool::new(false),
            comparator_dirty: AtomicBool::new(false),
            playlist_position: Mutex::new(None),
        }
    }

    /// 26.4 `popOutTheItem`: above the container in playlist mode, else just above the jukebox.
    #[must_use]
    pub fn pop_out_position(
        world: &World,
        position: &BlockPos,
    ) -> pumpkin_util::math::vector3::Vector3<f64> {
        if Self::is_in_playlist_mode(world, position) {
            return pumpkin_util::math::vector3::Vector3::new(
                f64::from(position.0.x) + 0.5,
                f64::from(position.0.y) + 2.2,
                f64::from(position.0.z) + 0.5,
            );
        }
        pumpkin_util::math::vector3::Vector3::new(
            f64::from(position.0.x) + 0.5 + rand::rng().random_range(-0.35..0.35),
            f64::from(position.0.y) + 1.01,
            f64::from(position.0.z) + 0.5 + rand::rng().random_range(-0.35..0.35),
        )
    }

    /// 26.4 `JukeboxBlockEntity.isInPlaylistMode`: a single container from
    /// `#jukebox_containers` sits on top.
    pub fn is_in_playlist_mode(world: &World, position: &BlockPos) -> bool {
        let above = position.up();
        let (block, state) = world.get_block_and_state(&above);
        if !block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_JUKEBOX_CONTAINERS) {
            return false;
        }
        if world
            .get_block_entity(&above)
            .and_then(BlockEntity::get_inventory)
            .is_none()
        {
            return false;
        }
        let is_chest = block == &pumpkin_data::Block::CHEST
            || block == &pumpkin_data::Block::TRAPPED_CHEST
            || block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_COPPER_CHESTS);
        !is_chest
            || pumpkin_data::block_properties::ChestLikeProperties::from_state_id(state.id).r#type
                == pumpkin_data::block_properties::ChestType::Single
    }

    /// 26.4 `shouldLoop`.
    fn should_loop(&self, world: &World) -> bool {
        is_music_disc(&self.get_record()) && Self::is_in_playlist_mode(world, &self.position)
    }

    #[must_use]
    pub fn get_playlist_position(&self) -> Option<i32> {
        *self
            .playlist_position
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_playlist_position(&self, position: Option<i32>) {
        *self
            .playlist_position
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = position;
        self.mark_dirty();
    }

    /// 26.4 `tryToAdvancePlaylist`: swaps the record for the next disc in the container above,
    /// or replays the current one when there is none.
    fn try_to_advance_playlist(&self, world: &World, replay_current_song_otherwise: bool) {
        let Some(container) = world
            .get_block_entity(&self.position.up())
            .and_then(BlockEntity::get_inventory)
        else {
            return;
        };
        let next = find_next_playlist_position(
            container.as_ref(),
            self.get_playlist_position().unwrap_or(-1),
        );
        self.set_playlist_position(next);
        match next {
            Some(slot) => {
                // `advancePlaylist`
                let slot = slot as usize;
                let record = container.get_stack(slot);
                container.set_stack(slot, self.get_record());
                self.set_stack(0, record);
            }
            None if replay_current_song_otherwise => self.set_stack(0, self.get_record()),
            None => {}
        }
    }

    /// Get the current record stack
    pub fn get_record(&self) -> ItemStack {
        self.record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Set the record stack - matches vanilla's `setStack()`
    /// Note: The caller is responsible for updating block state and playing music
    // Vanilla `tryInsertIntoJukebox` goes through `setTheItem` (item, HAS_RECORD, play); here the
    // block applies HAS_RECORD and playback right after, in the same call, so the end state matches.
    pub fn set_record(&self, stack: ItemStack) {
        let _transition = self.lock_record_transition();
        *self
            .record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = stack;
        self.mark_dirty();
    }

    /// Clear the stack and return what was there - used for dropping
    pub fn clear_record(&self) -> ItemStack {
        let _transition = self.lock_record_transition();
        self.stop_playing();
        let mut record = self
            .record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let taken = record.clone();
        *record = ItemStack::EMPTY.clone();
        self.mark_dirty();
        taken
    }

    fn lock_record_transition(&self) -> std::sync::MutexGuard<'_, ()> {
        self.record_transition
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Start playing a song with the given length in ticks
    pub fn start_playing(&self, length_in_ticks: u64) {
        self.ticks_since_song_started.store(0, Ordering::Relaxed);
        self.song_length_ticks
            .store(length_in_ticks, Ordering::Relaxed);
        self.mark_dirty();
    }

    /// Block state, song and world events for the record now in the slot.
    fn sync_record_state(&self, record: &ItemStack) {
        let inserted = !record.is_empty();
        let playable_song = record
            .get_data_component::<pumpkin_data::data_component_impl::JukeboxPlayableImpl>()
            .and_then(|playable| crate::block::blocks::jukebox::SongInfo::resolve(playable.song));
        if let Some(world) = self.world.get().and_then(Weak::upgrade) {
            let (block, state) = world.get_block_and_state(&self.position);
            if block == &pumpkin_data::Block::JUKEBOX {
                let mut props =
                    pumpkin_data::block_properties::JukeboxLikeProperties::from_state_id(state.id);
                props.has_record = inserted;
                let state_id = props.to_state_id(block);
                world.set_block_state(
                    &self.position,
                    state_id,
                    pumpkin_world::world::BlockFlags::NOTIFY_ALL,
                );
                // 26.4: a disc swapped in by a playlist is not a block change.
                if !inserted || !Self::is_in_playlist_mode(&world, &self.position) {
                    world.emit_game_event(
                        pumpkin_data::game_event::GameEvent::BlockChange.name(),
                        self.position.to_centered_f64(),
                    );
                }
                if inserted && let Some(song) = playable_song {
                    self.start_playing(song.length_in_ticks + Self::SONG_END_PADDING_TICKS);
                    world.sync_world_event(
                        pumpkin_data::world::WorldEvent::SoundPlayJukeboxSong,
                        self.position,
                        song.id as i32,
                    );
                    world.update_neighbors(&self.position, None);
                } else {
                    self.stop_playing();
                    world.sync_world_event(
                        pumpkin_data::world::WorldEvent::SoundStopJukeboxSong,
                        self.position,
                        0,
                    );
                }
            }
        } else if inserted && let Some(song) = playable_song {
            self.start_playing(song.length_in_ticks + Self::SONG_END_PADDING_TICKS);
        } else {
            self.stop_playing();
        }
    }

    /// Stop playing the current song
    pub fn stop_playing(&self) {
        self.ticks_since_song_started.store(0, Ordering::Relaxed);
        let playing = self.song_length_ticks.swap(0, Ordering::Relaxed) != 0;
        if playing && let Some(world) = self.world.get().and_then(Weak::upgrade) {
            world.emit_game_event(
                pumpkin_data::game_event::GameEvent::JukeboxStopPlay.name(),
                self.position.to_centered_f64(),
            );
            world.sync_world_event(
                pumpkin_data::world::WorldEvent::SoundStopJukeboxSong,
                self.position,
                0,
            );
            world.update_neighbors(&self.position, None);
        }
        self.mark_dirty();
    }

    /// Check if a song is currently playing
    pub fn is_playing(&self) -> bool {
        let song_length = self.song_length_ticks.load(Ordering::Relaxed);
        if song_length == 0 {
            return false;
        }
        let ticks = self.ticks_since_song_started.load(Ordering::Relaxed);
        ticks < song_length
    }

    fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Relaxed);
        self.comparator_dirty.store(true, Ordering::Relaxed);
    }
}

/// Implements single-slot inventory for jukebox (matches vanilla's `SingleStackInventory`)
// Vanilla `splitTheItem` is `setTheItem(EMPTY)` (`HAS_RECORD`, then the song stops); `remove_stack`
// stops first, and `update_stack` only syncs when emptiness flips. Same state at the end of the call
// (the jukebox redstone-compare scenarios match vanilla).
impl Inventory for JukeboxBlockEntity {
    /// Vanilla `JukeboxBlockEntity.canPlaceItem`: a playable disc into an empty jukebox.
    fn is_valid_slot_for(&self, slot: usize, stack: &ItemStack) -> bool {
        stack
            .get_data_component::<pumpkin_data::data_component_impl::JukeboxPlayableImpl>()
            .is_some()
            && self.get_stack(slot).is_empty()
    }

    /// Vanilla `JukeboxBlockEntity.canTakeItem`: only into a container with an empty slot.
    fn can_transfer_to(&self, target: &dyn Inventory, _slot: usize, _stack: &ItemStack) -> bool {
        target.has_any_matching(&ItemStack::is_empty)
    }

    fn size(&self) -> usize {
        1
    }

    fn is_empty(&self) -> bool {
        self.record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
    }

    fn get_stack(&self, _slot: usize) -> ItemStack {
        self.record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn remove_stack(&self, _slot: usize) -> ItemStack {
        let _transition = self.lock_record_transition();
        self.stop_playing();
        let taken = {
            let mut record = self
                .record_stack
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let taken = record.clone();
            *record = ItemStack::EMPTY.clone();
            taken
        };
        if !taken.is_empty()
            && let Some(world) = self.world.get().and_then(Weak::upgrade)
        {
            let (block, state) = world.get_block_and_state(&self.position);
            if block == &pumpkin_data::Block::JUKEBOX {
                let mut props =
                    pumpkin_data::block_properties::JukeboxLikeProperties::from_state_id(state.id);
                props.has_record = false;
                let state_id = props.to_state_id(block);
                world.set_block_state(
                    &self.position,
                    state_id,
                    pumpkin_world::world::BlockFlags::NOTIFY_ALL,
                );
                world.sync_world_event(
                    pumpkin_data::world::WorldEvent::SoundStopJukeboxSong,
                    self.position,
                    0,
                );
                world.emit_game_event(
                    pumpkin_data::game_event::GameEvent::BlockChange.name(),
                    self.position.to_centered_f64(),
                );
            }
        }
        self.mark_dirty();
        taken
    }

    fn remove_stack_specific(&self, _slot: usize, _amount: u8) -> ItemStack {
        // Jukebox only holds one item, so remove the whole stack
        self.remove_stack(0)
    }

    fn set_stack(&self, _slot: usize, stack: ItemStack) {
        let _transition = self.lock_record_transition();
        let record = stack.clone();
        *self
            .record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = stack;
        self.sync_record_state(&record);
        self.mark_dirty();
    }

    fn update_stack(&self, slot: usize, update: &mut dyn FnMut(&mut ItemStack) -> bool) -> bool {
        if slot >= self.size() {
            return false;
        }
        let _transition = self.lock_record_transition();
        let (updated, inserted_or_removed, record) = {
            let mut record = self
                .record_stack
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let had_record = !record.is_empty();
            let updated = update(&mut record);
            let changed = updated && had_record == record.is_empty();
            (updated, changed, record.clone())
        };
        if inserted_or_removed {
            // Taking the record out stops the song, like `remove_stack`.
            if record.is_empty() {
                self.stop_playing();
            }
            self.sync_record_state(&record);
        }
        updated
    }

    fn get_max_count_per_stack(&self) -> u8 {
        1
    }

    fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Relaxed);
        self.comparator_dirty.store(true, Ordering::Relaxed);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Clearable for JukeboxBlockEntity {
    fn clear(&self) {
        let _transition = self.lock_record_transition();
        self.stop_playing();
        *self
            .record_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = ItemStack::EMPTY.clone();
        self.mark_dirty();
    }
}

/// 26.4 `JukeboxBlockEntity.isMusicDisc`.
fn is_music_disc(stack: &ItemStack) -> bool {
    stack.get_data_component::<JukeboxPlayableImpl>().is_some()
}

/// 26.4 `JukeboxBlockEntity.findNextPlaylistPosition`: the next slot after `start` holding a
/// disc, wrapping around.
#[must_use]
pub fn find_next_playlist_position(container: &dyn Inventory, start: i32) -> Option<i32> {
    let size = container.size() as i32;
    if size == 0 {
        return None;
    }
    let start = start.clamp(-1, size);
    (1..=size)
        .map(|offset| (start + offset) % size)
        .find(|&slot| is_music_disc(&container.get_stack(slot as usize)))
}

/// 26.4 `JukeboxBlockEntity.dataAccess`: the playlist slot the `JukeboxMenu` highlights.
pub struct JukeboxPlaylistData(pub Arc<dyn BlockEntity>);

impl pumpkin_inventory::window_property::PropertyDelegate for JukeboxPlaylistData {
    fn get_property(&self, index: i32) -> i32 {
        let Some(jukebox) = self.0.as_any().downcast_ref::<JukeboxBlockEntity>() else {
            return 0;
        };
        if index == 0 {
            jukebox.get_playlist_position().unwrap_or(-1)
        } else {
            0
        }
    }

    fn set_property(&self, index: i32, value: i32) {
        if index == 0
            && let Some(jukebox) = self.0.as_any().downcast_ref::<JukeboxBlockEntity>()
        {
            jukebox.set_playlist_position(Some(value));
        }
    }

    fn get_properties_size(&self) -> i32 {
        1
    }
}

/// Builds the Bedrock block-actor NBT for jukeboxes.
#[must_use]
pub fn build_jukebox_actor(
    position: BlockPos,
    record: Option<&ItemStack>,
    ticks_since_song_started: u64,
) -> NbtCompound {
    let mut builder = super::bedrock::BedrockBlockActorBuilder::new("Jukebox", position)
        .put_long("TicksSinceSongStarted", ticks_since_song_started as i64);

    if let Some(record_stack) = record
        && !record_stack.is_empty()
    {
        let mut rec_nbt = NbtCompound::new();
        rec_nbt.put_string(
            "Name",
            super::bedrock::bedrock_item_name(record_stack.item.registry_key),
        );
        rec_nbt.put_byte("Count", 1);
        builder = builder.put_compound("RecordItem", rec_nbt);
    }

    builder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{Entity, ai::test_support::world, passive::allay::AllayEntity};
    use pumpkin_data::{entity::EntityType, item::Item};
    use pumpkin_util::math::{vector2::Vector2, vector3::Vector3};

    #[test]
    fn jukebox_actor_builder() {
        let pos = BlockPos::new(8, 64, 8);
        let record = ItemStack::new(1, &Item::MUSIC_DISC_CAT);
        let nbt = build_jukebox_actor(pos, Some(&record), 100);
        assert_eq!(nbt.get_string("id"), Some("Jukebox"));
        assert_eq!(nbt.get_long("TicksSinceSongStarted"), Some(100));
        let rec = nbt.get_compound("RecordItem").expect("RecordItem missing");
        assert_eq!(rec.get_string("Name"), Some("minecraft:music_disc_cat"));
    }

    #[tokio::test]
    async fn removing_the_record_through_inventory_stops_allay_dancing()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        world.level.loaded_chunks.insert(
            Vector2::new(0, 0),
            pumpkin_world::chunk::ChunkData::empty_sync(0, 0),
        );
        let allay = AllayEntity::new(Entity::new(
            world.clone(),
            Vector3::new(1.5, 64.0, 0.5),
            &EntityType::ALLAY,
        ));
        world.add_entity_silent(allay.clone());
        let jukebox = JukeboxBlockEntity::new(BlockPos::new(0, 64, 0));
        jukebox.start_playing(100);
        jukebox.tick(&world);
        assert!(allay.is_dancing());
        jukebox.remove_stack(0);
        assert!(!allay.is_dancing());

        // A hopper takes the record through `update_stack`.
        jukebox.set_stack(0, ItemStack::new(1, &Item::MUSIC_DISC_CAT));
        jukebox.start_playing(100);
        jukebox.tick(&world);
        assert!(allay.is_dancing());
        assert!(jukebox.update_stack(0, &mut |stack| {
            stack.decrement(1);
            true
        }));
        assert!(!allay.is_dancing());
        world.level.shutdown().await;
        Ok(())
    }
}
