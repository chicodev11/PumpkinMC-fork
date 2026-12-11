use std::sync::Arc;

use pumpkin_data::BlockDirection;
use pumpkin_macros::{Event, cancellable};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use uuid::Uuid;

use crate::world::World;

/// Fired when any projectile hits an entity or block, before the hit does anything. Cancelling
/// it makes the projectile go on as if nothing was hit.
#[cancellable]
#[derive(Event, Clone)]
pub struct ProjectileHitEvent {
    /// The ID of the projectile entity.
    pub entity_id: i32,
    /// Hit position.
    pub hit_position: Vector3<f64>,
    /// ID of hit entity if applicable.
    pub hit_entity_id: Option<i32>,
    /// The world the projectile is in.
    pub world: Arc<World>,
    /// The block that was hit (Paper `getHitBlock`).
    pub hit_block: Option<BlockPos>,
    /// The side of the block that was hit (Paper `getHitBlockFace`).
    pub hit_block_face: Option<BlockDirection>,
    /// The UUID of the entity that shot it.
    pub shooter: Option<Uuid>,
}
