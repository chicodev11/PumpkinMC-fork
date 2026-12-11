use std::sync::Arc;

use pumpkin_macros::{Event, cancellable};
use pumpkin_util::math::vector2::Vector2;

use crate::world::World;

/// An event that occurs when entities in a chunk are unloaded.
#[cancellable]
#[derive(Event, Clone)]
pub struct EntitiesUnloadEvent {
    /// The chunk's world.
    pub world: Arc<World>,
    /// Chunk coordinates.
    pub chunk_pos: Vector2<i32>,
    /// Entity count.
    pub entity_count: usize,
}

impl EntitiesUnloadEvent {
    #[must_use]
    pub const fn new(world: Arc<World>, chunk_pos: Vector2<i32>, entity_count: usize) -> Self {
        Self {
            world,
            chunk_pos,
            entity_count,
            cancelled: false,
        }
    }
}
