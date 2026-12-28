use std::sync::Arc;

use pumpkin_data::{
    Block, BlockState, BlockStateId,
    biome::Biome,
    block_properties::blocks_movement,
    fluid::{Fluid, FluidState},
};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::{
    HeightMap,
    math::{position::BlockPos, vector2::Vector2, vector3::Vector3},
};
use pumpkin_world::{
    ProtoChunk,
    chunk::ChunkHeightmapType,
    generation::{
        blender::blending_data::BlendingData, height_limit::HeightLimitView,
        proto_chunk::GenerationCache,
    },
    world::{BlockAccessor, BlockFlags},
};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::block::entities::block_entity_from_nbt;
use crate::world::World;

/// Runs generation code (features, structure pieces, templates) against the running world.
///
/// Writes are collected and reach the world with [`Self::apply`] or [`Self::apply_structure`].
pub struct WorldGenerationCache {
    world: Arc<World>,
    center: ProtoChunk,
    /// The center chunk's blocks when it was copied from the world, for a cache whose center
    /// holds the real chunk.
    copied: Option<Vec<BlockStateId>>,
    /// Positions that take the shape their neighbours give them once everything is placed.
    marks: Vec<BlockPos>,
    pending: Vec<(BlockPos, BlockStateId)>,
    /// The entries of `pending` that break the block there and drop it.
    destroyed: FxHashSet<usize>,
    overlay: FxHashMap<BlockPos, BlockStateId>,
    block_entities: Vec<NbtCompound>,
}

impl WorldGenerationCache {
    #[must_use]
    pub fn new(world: Arc<World>, pos: &BlockPos) -> Self {
        let generator = world.level.world_gen.load();
        let center = ProtoChunk::new(pos.0.x >> 4, pos.0.z >> 4, &generator);
        Self {
            world,
            center,
            copied: None,
            marks: Vec::new(),
            pending: Vec::new(),
            destroyed: FxHashSet::default(),
            overlay: FxHashMap::default(),
            block_entities: Vec::new(),
        }
    }

    /// A cache whose center chunk holds the world's chunk, for code that works on the chunk
    /// itself, as structure pieces do. `None` when the chunk is not loaded.
    #[must_use]
    pub fn with_chunk(world: Arc<World>, chunk_pos: Vector2<i32>) -> Option<Self> {
        let generator = world.level.world_gen.load();
        let mut center = world.level.read_chunk_sync(&chunk_pos, |chunk| {
            ProtoChunk::from_chunk_data(chunk, &generator)
        })?;
        // These belong to the chunk already; only what is placed from here on counts.
        center.fluid_ticks.clear();
        center.block_ticks.clear();
        center.post_processing.iter_mut().for_each(Vec::clear);
        center.take_pending_block_entities();
        center.take_pending_structure_entities();
        let copied = center_positions(&center)
            .map(|pos| center.get_block_state(&pos.0))
            .collect();
        Some(Self {
            world,
            center,
            copied: Some(copied),
            marks: Vec::new(),
            pending: Vec::new(),
            destroyed: FxHashSet::default(),
            overlay: FxHashMap::default(),
            block_entities: Vec::new(),
        })
    }

    /// Whether the center chunk holds the world's blocks and the column is in it.
    const fn in_center(&self, x: i32, z: i32) -> bool {
        self.copied.is_some() && x >> 4 == self.center.x && z >> 4 == self.center.z
    }

    fn read(&self, pos: &BlockPos) -> BlockStateId {
        if self.in_center(pos.0.x, pos.0.z) {
            return self.center.get_block_state(&pos.0);
        }
        self.overlay
            .get(pos)
            .copied()
            .unwrap_or_else(|| self.world.get_block_state_id(pos))
    }

    fn heightmap(&self, heightmap: ChunkHeightmapType, x: i32, z: i32) -> i32 {
        let min_y = self.world.dimension.min_y;
        self.world
            .level
            .loaded_chunks
            .get(&Vector2::new(x >> 4, z >> 4))
            .map_or(min_y, |chunk| {
                chunk
                    .heightmap
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(heightmap, x & 15, z & 15, min_y)
                    + 1
            })
    }

    /// Vanilla's `OCEAN_FLOOR`, which live chunks do not store: above the highest block that
    /// blocks movement.
    fn ocean_floor(&self, x: i32, z: i32) -> i32 {
        let min_y = self.world.dimension.min_y;
        (min_y..self.heightmap(ChunkHeightmapType::WorldSurface, x, z))
            .rev()
            .find(|&y| {
                let state = self.read(&BlockPos::new(x, y, z)).to_state();
                blocks_movement(state, state.id.to_block_id())
            })
            .map_or(min_y, |y| y + 1)
    }

    /// The blocks written into the center chunk itself, from the bottom up.
    fn center_changes(&self) -> Vec<(BlockPos, BlockStateId)> {
        let Some(copied) = &self.copied else {
            return Vec::new();
        };
        center_positions(&self.center)
            .zip(copied)
            .filter_map(|(pos, &before)| {
                let state_id = self.center.get_block_state(&pos.0);
                (state_id != before).then_some((pos, state_id))
            })
            .collect()
    }

    /// Places a feature's blocks in the order it set them, like vanilla's `setBlock` with
    /// `UPDATE_ALL`.
    pub fn apply(mut self) {
        let mut last: FxHashMap<BlockPos, BlockStateId> = FxHashMap::default();
        let pending = std::mem::take(&mut self.pending);
        for (index, (pos, state_id)) in pending.into_iter().enumerate() {
            if self.destroyed.contains(&index) {
                self.world.break_block(&pos, None, BlockFlags::NOTIFY_ALL);
            } else {
                self.world
                    .set_block_state(&pos, state_id, BlockFlags::NOTIFY_ALL);
            }
            last.insert(pos, state_id);
        }
        for (pos, state_id) in self.center_changes() {
            if last.get(&pos) != Some(&state_id) {
                self.world
                    .set_block_state(&pos, state_id, BlockFlags::NOTIFY_ALL);
            }
        }
        self.apply_contents();
    }

    /// Places a structure's or a template's blocks like vanilla's pieces on the running world.
    ///
    /// Every write is replayed in the order it was made, with `UPDATE_CLIENTS`, so each block
    /// updates its neighbours' shapes as it lands; the blocks written straight into the chunk
    /// follow. `known_shape` adds `UPDATE_KNOWN_SHAPE` (jigsaw pieces, `strict`), which leaves
    /// the shape updates out, and `strict` is `/place template ... strict`, which also skips the
    /// blocks' placing and removal effects. The marked positions then take their shapes.
    pub fn apply_structure(mut self, known_shape: bool, strict: bool) {
        let mut flags = BlockFlags::NOTIFY_LISTENERS;
        if known_shape {
            flags |= BlockFlags::UPDATE_KNOWN_SHAPE;
        }
        if strict {
            flags |= BlockFlags::SKIP_DROPS
                | BlockFlags::SKIP_BLOCK_ENTITY_REPLACED_CALLBACK
                | BlockFlags::SKIP_BLOCK_ADDED_CALLBACK;
        }
        let mut last: FxHashMap<BlockPos, BlockStateId> = FxHashMap::default();
        let mut changes: Vec<BlockPos> = Vec::new();
        for (pos, state_id) in std::mem::take(&mut self.pending) {
            self.world.set_block_state(&pos, state_id, flags);
            if last.insert(pos, state_id).is_none() {
                changes.push(pos);
            }
        }
        for (pos, state_id) in self.center_changes() {
            if last.get(&pos) != Some(&state_id) {
                self.world.set_block_state(&pos, state_id, flags);
                if last.insert(pos, state_id).is_none() {
                    changes.push(pos);
                }
            }
        }

        let marks = self.take_marks();
        let world = self.world.clone();
        self.apply_contents();

        let marked: FxHashSet<BlockPos> = marks.iter().copied().collect();
        for pos in &marks {
            world.post_process_block(pos);
        }
        if known_shape {
            return;
        }
        for pos in &changes {
            if marked.contains(pos) {
                world.update_neighbors(pos, None);
            } else {
                world
                    .block_registry
                    .update_neighbors(&world, pos, BlockFlags::NOTIFY_LISTENERS);
            }
        }
    }

    /// The marked positions, each once, with those marked on the center chunk itself.
    fn take_marks(&mut self) -> Vec<BlockPos> {
        let (chunk_x, chunk_z) = (self.center.x << 4, self.center.z << 4);
        let bottom_y = i32::from(self.center.bottom_y());
        let mut marks = Vec::new();
        for (section, offsets) in self.center.post_processing.iter_mut().enumerate() {
            for packed in std::mem::take(offsets) {
                marks.push(BlockPos::new(
                    chunk_x + i32::from(packed & 15),
                    bottom_y + ((section as i32) << 4) + i32::from((packed >> 4) & 15),
                    chunk_z + i32::from((packed >> 8) & 15),
                ));
            }
        }
        marks.append(&mut self.marks);
        let mut seen = FxHashSet::default();
        marks.retain(|pos| seen.insert(*pos));
        marks
    }

    /// The block entities, scheduled ticks and entities that came with the blocks.
    fn apply_contents(mut self) {
        let mut block_entities = self.center.take_pending_block_entities();
        block_entities.append(&mut self.block_entities);
        // The last one for a position wins: the empty ones a block is set with come first.
        let mut latest: FxHashMap<BlockPos, NbtCompound> = FxHashMap::default();
        for nbt in block_entities {
            if let (Some(x), Some(y), Some(z)) =
                (nbt.get_int("x"), nbt.get_int("y"), nbt.get_int("z"))
            {
                latest.insert(BlockPos::new(x, y, z), nbt);
            }
        }
        for (pos, nbt) in latest {
            // A later block may have replaced the one the data was for.
            if self.world.get_block_state(&pos).block_entity_type == u16::MAX {
                continue;
            }
            if let Some(block_entity) = block_entity_from_nbt(&nbt) {
                self.world.add_block_entity(block_entity.clone());
                self.world.update_block_entity(&block_entity);
            }
        }

        for tick in std::mem::take(&mut self.center.fluid_ticks) {
            self.world
                .schedule_fluid_tick(tick.value, tick.position, tick.delay, tick.priority);
        }
        for tick in std::mem::take(&mut self.center.block_ticks) {
            self.world
                .schedule_block_tick(tick.value, tick.position, tick.delay, tick.priority);
        }

        let entities = self.center.take_pending_structure_entities();
        let portal = self.world.level.world_portal.load_full();
        if let Some(portal) = portal.as_ref()
            && !entities.is_empty()
        {
            let entities = entities
                .into_iter()
                .map(|(nbt, finalize)| {
                    let coordinate = |index: usize| {
                        nbt.get_list("Pos")
                            .and_then(|pos| pos.get(index)?.extract_double())
                            .unwrap_or_default()
                    };
                    let pos = BlockPos::floored(coordinate(0), coordinate(1), coordinate(2));
                    let biome = self.world.get_biome(&pos);
                    (nbt, biome, finalize)
                })
                .collect();
            portal.spawn_structure_entities(entities);
        }
    }
}

/// Every position of the chunk, from the bottom up.
fn center_positions(chunk: &ProtoChunk) -> impl Iterator<Item = BlockPos> + use<> {
    let (start_x, start_z) = (chunk.x << 4, chunk.z << 4);
    let bottom_y = i32::from(chunk.bottom_y());
    (bottom_y..bottom_y + i32::from(chunk.height())).flat_map(move |y| {
        (0..256)
            .map(move |column| BlockPos::new(start_x + (column & 15), y, start_z + (column >> 4)))
    })
}

impl HeightLimitView for WorldGenerationCache {
    fn height(&self) -> u16 {
        self.world.dimension.height as u16
    }

    fn bottom_y(&self) -> i16 {
        self.world.dimension.min_y as i16
    }
}

impl BlockAccessor for WorldGenerationCache {
    fn get_block(&self, position: &BlockPos) -> &'static Block {
        Block::from_state_id(self.read(position))
    }

    fn get_block_state(&self, position: &BlockPos) -> &'static BlockState {
        BlockState::from_id(self.read(position))
    }

    fn get_block_state_id(&self, position: &BlockPos) -> BlockStateId {
        self.read(position)
    }

    fn get_block_and_state(&self, position: &BlockPos) -> (&'static Block, &'static BlockState) {
        BlockState::from_id_with_block(self.read(position))
    }
}

impl GenerationCache for WorldGenerationCache {
    fn get_center_chunk_mut(&mut self) -> &mut ProtoChunk {
        &mut self.center
    }

    fn get_center_chunk(&self) -> &ProtoChunk {
        &self.center
    }

    fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut ProtoChunk> {
        self.in_center(chunk_x << 4, chunk_z << 4)
            .then_some(&mut self.center)
    }

    fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&ProtoChunk> {
        self.in_center(chunk_x << 4, chunk_z << 4)
            .then_some(&self.center)
    }

    fn mark_pos_for_post_processing(&mut self, pos: &Vector3<i32>) {
        self.marks.push(BlockPos(*pos));
    }

    fn schedule_fluid_tick_at(&mut self, pos: &Vector3<i32>, fluid: &'static Fluid, delay: u8) {
        self.center
            .schedule_fluid_tick(pos.x, pos.y, pos.z, fluid, delay);
    }

    fn schedule_block_tick_at(&mut self, pos: &Vector3<i32>, block: &'static Block, delay: u8) {
        self.center
            .schedule_block_tick(pos.x, pos.y, pos.z, block, delay);
    }

    fn try_get_proto_chunk(&self, _chunk_x: i32, _chunk_z: i32) -> Option<&ProtoChunk> {
        None
    }

    fn get_block_state(&self, pos: &Vector3<i32>) -> BlockStateId {
        self.read(&BlockPos(*pos))
    }

    fn get_fluid_and_fluid_state(&self, position: &Vector3<i32>) -> (&'static Fluid, FluidState) {
        Fluid::fluid_state_of(self.read(&BlockPos(*position)))
    }

    fn set_block_state_raw(&mut self, pos: &Vector3<i32>, block_state: &BlockState) {
        let position = BlockPos(*pos);
        if self.in_center(pos.x, pos.z) {
            self.center
                .set_block_state(pos.x, pos.y, pos.z, block_state);
        } else {
            self.overlay.insert(position, block_state.id);
        }
        self.pending.push((position, block_state.id));
    }

    fn destroy_block(&mut self, pos: &Vector3<i32>) {
        let state_id = self.read(&BlockPos(*pos));
        if !state_id.to_state().is_air() {
            let left = Fluid::fluid_state_of(state_id).1.block_state_id;
            self.destroyed.insert(self.pending.len());
            self.set_block_state_raw(pos, left.to_state());
        }
    }

    fn add_block_entity(&mut self, pos: &Vector3<i32>, mut nbt: NbtCompound) {
        nbt.put_int("x", pos.x);
        nbt.put_int("y", pos.y);
        nbt.put_int("z", pos.z);
        self.block_entities.push(nbt);
    }

    fn top_motion_blocking_block_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if self.in_center(x, z) {
            return self.center.top_motion_blocking_block_height_exclusive(x, z);
        }
        self.heightmap(ChunkHeightmapType::MotionBlocking, x, z)
    }

    fn top_motion_blocking_block_no_leaves_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if self.in_center(x, z) {
            return self
                .center
                .top_motion_blocking_block_no_leaves_height_exclusive(x, z);
        }
        self.heightmap(ChunkHeightmapType::MotionBlockingNoLeaves, x, z)
    }

    fn get_top_y(&self, heightmap: &HeightMap, x: i32, z: i32) -> i32 {
        // A full chunk's `_WG` maps read the same as the others.
        match heightmap {
            HeightMap::WorldSurfaceWg | HeightMap::WorldSurface => {
                self.top_block_height_exclusive(x, z)
            }
            HeightMap::OceanFloorWg | HeightMap::OceanFloor => {
                self.ocean_floor_height_exclusive(x, z)
            }
            HeightMap::MotionBlocking => self.top_motion_blocking_block_height_exclusive(x, z),
            HeightMap::MotionBlockingNoLeaves => {
                self.top_motion_blocking_block_no_leaves_height_exclusive(x, z)
            }
        }
    }

    fn top_block_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if self.in_center(x, z) {
            return self.center.top_block_height_exclusive(x, z);
        }
        self.heightmap(ChunkHeightmapType::WorldSurface, x, z)
    }

    fn ocean_floor_height_exclusive(&self, x: i32, z: i32) -> i32 {
        if self.in_center(x, z) {
            return self.center.ocean_floor_height_exclusive(x, z);
        }
        self.ocean_floor(x, z)
    }

    fn is_air(&self, local_pos: &Vector3<i32>) -> bool {
        BlockState::from_id(self.read(&BlockPos(*local_pos))).is_air()
    }

    fn get_biome_for_terrain_gen(&self, x: i32, y: i32, z: i32) -> &'static Biome {
        self.world.get_biome(&BlockPos::new(x, y, z))
    }

    fn get_blending_data(&self, _chunk_x: i32, _chunk_z: i32) -> Option<&BlendingData> {
        None
    }
}
