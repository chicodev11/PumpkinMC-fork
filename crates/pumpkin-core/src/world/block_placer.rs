use pumpkin_data::block_properties::blocks_movement;
use pumpkin_data::{BlockState, BlockStateId};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::chunk::ChunkHeightmapType;
use pumpkin_world::generation::structure::template::BlockPlacer;
use pumpkin_world::generation::structure::template::processor::HeightmapType;
use pumpkin_world::level::Level;

use crate::world::World;

impl World {
    pub fn clear_synced_block_events_in_box(&self, min: &BlockPos, max: &BlockPos) {
        let mut events = self
            .synced_block_event_queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        events.retain(|event| {
            let pos = event.pos;
            pos.0.x < min.0.x
                || pos.0.x >= max.0.x
                || pos.0.y < min.0.y
                || pos.0.y >= max.0.y
                || pos.0.z < min.0.z
                || pos.0.z >= max.0.z
        });
    }
}

pub struct WorldBlockPlacer<'a> {
    world: &'a World,
    pub block_entity_nbts: Vec<NbtCompound>,
    pub changed_positions: Vec<(BlockPos, BlockStateId)>,
}

impl<'a> WorldBlockPlacer<'a> {
    #[must_use]
    pub const fn new(world: &'a World) -> Self {
        Self {
            world,
            block_entity_nbts: Vec::new(),
            changed_positions: Vec::new(),
        }
    }

    #[allow(clippy::unused_async)]
    pub fn finalize(&self) {
        for nbt in &self.block_entity_nbts {
            if let Some(block_entity) = crate::block::entities::block_entity_from_nbt(nbt) {
                self.world.add_block_entity(block_entity);
            }
        }
    }
}

impl BlockPlacer for WorldBlockPlacer<'_> {
    fn get_block_state(&self, pos: &Vector3<i32>) -> BlockStateId {
        self.world
            .get_block_state_id(&BlockPos::new(pos.x, pos.y, pos.z))
    }

    fn set_block_state(&mut self, pos: &Vector3<i32>, state: &BlockState) {
        let block_pos = BlockPos::new(pos.x, pos.y, pos.z);
        Level::set_block_state(&self.world.level, &block_pos, state.id);
        self.changed_positions.push((block_pos, state.id));
    }

    fn add_block_entity(&mut self, _pos: &Vector3<i32>, nbt: NbtCompound) {
        self.block_entity_nbts.push(nbt);
    }

    /// Vanilla `LevelReader.getHeight` (first free Y) on the live world, for the gravity
    /// processor of terrain-matching pieces. A full chunk primes the `_WG` maps like the
    /// others, so they read the same as their non-`_WG` counterpart.
    fn get_height(&self, heightmap: HeightmapType, x: i32, z: i32) -> Option<i32> {
        let kind = match heightmap {
            HeightmapType::WorldSurfaceWg | HeightmapType::WorldSurface => {
                ChunkHeightmapType::WorldSurface
            }
            HeightmapType::MotionBlocking => ChunkHeightmapType::MotionBlocking,
            HeightmapType::MotionBlockingNoLeaves => ChunkHeightmapType::MotionBlockingNoLeaves,
            HeightmapType::OceanFloorWg | HeightmapType::OceanFloor => {
                // Not stored for live chunks: the first block below the surface that blocks
                // motion (`Heightmap.Types.OCEAN_FLOOR`).
                let top = self
                    .world
                    .get_heightmap_height(ChunkHeightmapType::WorldSurface, x, z);
                let bottom = self.world.min_y;
                let mut y = top;
                while y >= bottom {
                    let state = self
                        .world
                        .get_block_state_id(&BlockPos::new(x, y, z))
                        .to_state();
                    if blocks_movement(state, state.id.to_block_id()) {
                        return Some(y + 1);
                    }
                    y -= 1;
                }
                return Some(bottom);
            }
        };
        Some(self.world.get_heightmap_height(kind, x, z) + 1)
    }
}
