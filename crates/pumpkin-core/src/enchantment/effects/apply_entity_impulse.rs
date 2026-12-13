use std::sync::Arc;

use pumpkin_data::enchantment::LevelBasedValue;
use pumpkin_util::math::vector3::Vector3;

use super::EnchantmentEntityEffectExt;
use crate::entity::Entity;
use crate::entity::player::Player;
use crate::world::World;

/// Vanilla `ApplyEntityImpulse` grace time before the impulse context may reset.
const IMPULSE_GRACE_TIME: i32 = 10;

/// Enchantment entity effect that applies a velocity impulse to an entity.
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyEntityImpulse {
    pub direction: Vector3<f64>,
    pub coordinate_scale: Vector3<f64>,
    pub magnitude: LevelBasedValue,
}

impl ApplyEntityImpulse {
    #[must_use]
    pub const fn new(
        direction: Vector3<f64>,
        coordinate_scale: Vector3<f64>,
        magnitude: LevelBasedValue,
    ) -> Self {
        Self {
            direction,
            coordinate_scale,
            magnitude,
        }
    }

    /// Vanilla `Entity.getLookQuaternion().transform(direction)`: the quaternion
    /// `rotationY(-yRot).rotateX(xRot)` (float components, JOML `Quaternionf`) applied to
    /// `local`.
    #[must_use]
    pub fn compute_local_direction(yaw: f32, pitch: f32, local: Vector3<f64>) -> Vector3<f64> {
        let half_y = -yaw.to_radians() * 0.5;
        let half_x = pitch.to_radians() * 0.5;
        let (sy, cy) = (half_y.sin(), half_y.cos());
        let (sx, cx) = (half_x.sin(), half_x.cos());
        // rotationY: (0, sy, 0, cy); rotateX multiplies by (sx, 0, 0, cx).
        let (qx, qy, qz, qw) = (cy * sx, sy * cx, -sy * sx, cy * cx);
        let (xx, yy, zz, ww) = (qx * qx, qy * qy, qz * qz, qw * qw);
        let (xy, xz, yz, xw) = (qx * qy, qx * qz, qy * qz, qx * qw);
        let (zw, yw) = (qz * qw, qy * qw);
        let k = 1.0 / (xx + yy + zz + ww);
        let c = |v: f32| f64::from(v);
        let (x, y, z) = (local.x, local.y, local.z);
        Vector3::new(
            c((xx - yy - zz + ww) * k).mul_add(
                x,
                c(2.0 * (xy - zw) * k).mul_add(y, c(2.0 * (xz + yw) * k) * z),
            ),
            c(2.0 * (xy + zw) * k).mul_add(
                x,
                c((yy - xx - zz + ww) * k).mul_add(y, c(2.0 * (yz - xw) * k) * z),
            ),
            c(2.0 * (xz - yw) * k).mul_add(
                x,
                c(2.0 * (yz + xw) * k).mul_add(y, c((zz - xx - yy + ww) * k) * z),
            ),
        )
    }

    pub fn apply(
        &self,
        world: &Arc<World>,
        enchantment_level: i32,
        owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
    ) {
        let Some(entity) = entity else {
            return;
        };

        let yaw = entity.yaw.load();
        let pitch = entity.pitch.load();
        let local_dir = Self::compute_local_direction(yaw, pitch, self.direction);

        let scale = self.coordinate_scale;
        let mag = f64::from(self.magnitude.calculate(enchantment_level));

        let impulse = Vector3::new(
            local_dir.x * scale.x * mag,
            local_dir.y * scale.y * mag,
            local_dir.z * scale.z * mag,
        );

        // Vanilla: `addDeltaMovement`, then a motion packet to the player itself (through
        // `PlayerVelocityEvent` here) with `hurtMarked` cleared, or `hurtMarked` for others.
        entity.velocity.store(entity.velocity.load() + impulse);
        if let Some(player) = world.get_player_by_id(entity.entity_id) {
            entity
                .sync_velocity
                .store(false, std::sync::atomic::Ordering::SeqCst);
            if let Some(velocity) = player.fire_velocity_event(entity.velocity.load()) {
                entity.velocity.store(velocity);
                player.send_own_velocity(velocity);
            }
        } else {
            entity.mark_hurt();
        }
        if let Some(owner) = owner
            && owner.entity_id() == entity.entity_id
        {
            owner
                .living_entity
                .apply_post_impulse_grace_time(IMPULSE_GRACE_TIME);
        } else if let Some(entity_base) = world.get_entity_by_id(entity.entity_id)
            && let Some(living) = entity_base.get_living_entity()
        {
            living.apply_post_impulse_grace_time(IMPULSE_GRACE_TIME);
        }
    }
}

impl EnchantmentEntityEffectExt for ApplyEntityImpulse {
    fn apply(
        &self,
        world: &Arc<World>,
        enchantment_level: i32,
        owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
        _position: Vector3<f64>,
    ) {
        self.apply(world, enchantment_level, owner, entity);
    }
}
