//! Vanilla `NewMinecartBehavior`: the movement of the `minecart_improvements` experiment. A cart
//! covers its whole speed in steps from block to block, so `max_minecart_speed` can go past the
//! old limit, and clients get every step to follow the track with.

use std::f64::consts::PI;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use pumpkin_data::block_properties::{PoweredRailLikeProperties, RailShape};
use pumpkin_data::entity::EntityType;
use pumpkin_data::{Block, BlockStateId};
use pumpkin_protocol::java::client::play::MinecartStep;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use super::{MinecartEntity, MinecartKind, get_exits, is_minecart, is_rail, rail_shape};
use crate::entity::EntityBase;

const ZERO: Vector3<f64> = Vector3::new(0.0, 0.0, 0.0);
/// Vanilla `1.0E-5F`, below which a cart counts as not moving.
const EPSILON: f64 = 1.0e-5;
const ON_RAIL_Y_OFFSET: f64 = 0.1;

#[derive(Default)]
pub(super) struct NewMovement {
    on_rails: AtomicBool,
    /// The steps since the last update sent to clients.
    steps: Mutex<Vec<MinecartStep>>,
}

impl NewMovement {
    fn push_step(&self, step: MinecartStep) {
        self.steps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(step);
    }

    pub(super) fn take_steps(&self) -> Vec<MinecartStep> {
        std::mem::take(
            &mut *self
                .steps
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
}

/// Vanilla `TrackIteration`: what already happened in this tick's steps.
struct TrackIteration {
    movement_left: f64,
    first: bool,
    gained_slope_speed: bool,
    halted: bool,
    boosted: bool,
}

/// The rail a step starts on.
#[derive(Clone, Copy)]
struct Rail {
    pos: BlockPos,
    block: &'static Block,
    state_id: BlockStateId,
    shape: RailShape,
}

impl Rail {
    fn powered(self) -> bool {
        PoweredRailLikeProperties::from_state_id(self.state_id).powered
    }
}

const fn horizontal(v: Vector3<f64>) -> Vector3<f64> {
    Vector3::new(v.x, 0.0, v.z)
}

/// Vanilla `Vec3.normalize`, which gives zero for a near-zero vector.
fn unit(v: Vector3<f64>) -> Vector3<f64> {
    if v.length() < EPSILON {
        ZERO
    } else {
        v.normalize()
    }
}

fn exit_vector(exit: [i32; 3]) -> Vector3<f64> {
    Vector3::new(
        f64::from(exit[0]) * 0.5,
        f64::from(exit[1]) * 0.5,
        f64::from(exit[2]) * 0.5,
    )
}

fn bottom_center(pos: BlockPos) -> Vector3<f64> {
    Vector3::new(
        f64::from(pos.0.x) + 0.5,
        f64::from(pos.0.y),
        f64::from(pos.0.z) + 0.5,
    )
}

/// The yaw of a cart facing along `direction`.
fn yaw_along(direction: Vector3<f64>) -> f32 {
    180.0 - (direction.z.atan2(direction.x) * 180.0 / PI) as f32
}

const fn is_slope(shape: RailShape) -> bool {
    matches!(
        shape,
        RailShape::AscendingEast
            | RailShape::AscendingWest
            | RailShape::AscendingNorth
            | RailShape::AscendingSouth
    )
}

/// Vanilla `isDecending`.
fn is_descending(movement: Vector3<f64>, shape: RailShape) -> bool {
    match shape {
        RailShape::AscendingEast => movement.x < 0.0,
        RailShape::AscendingWest => movement.x > 0.0,
        RailShape::AscendingNorth => movement.z > 0.0,
        RailShape::AscendingSouth => movement.z < 0.0,
        _ => false,
    }
}

impl MinecartEntity {
    /// Vanilla `NewMinecartBehavior.tick` on the server.
    pub(super) fn new_behavior_tick(&self, movement: &NewMovement, caller: &dyn EntityBase) {
        let entity = &self.vehicle.entity;
        if entity.first_tick.load(Ordering::Relaxed) {
            let on_rails = self.adjust_to_rails(movement, true);
            movement.on_rails.store(on_rails, Ordering::Relaxed);
        }
        self.apply_cart_gravity();
        self.new_move_along_track(movement, caller);
    }

    /// The rail the cart is on, if any (`getCurrentBlockPosOrRailBelow`).
    fn current_rail(&self) -> Option<Rail> {
        let pos = self.current_block_pos_or_rail_below();
        let world = self.vehicle.entity.world.load();
        let (block, state_id) = world.get_block_and_state_id(&pos);
        is_rail(block).then(|| Rail {
            pos,
            block,
            state_id,
            shape: rail_shape(block, state_id),
        })
    }

    /// Vanilla `adjustToRails` at the current position: puts the cart on the rail there, facing
    /// along it. Returns whether there is one.
    pub(super) fn adjust_to_rails(&self, movement: &NewMovement, instant: bool) -> bool {
        let Some(rail) = self.current_rail() else {
            return false;
        };
        let entity = &self.vehicle.entity;
        let velocity = entity.velocity.load();
        let (exit0, exit1) = get_exits(rail.shape);
        let (exit0, exit1) = (exit_vector(exit0), exit_vector(exit1));
        let mut out_direction = horizontal(exit0);
        let mut in_direction = horizontal(exit1);
        if (velocity.length() > EPSILON
            && velocity.dot(&out_direction) < velocity.dot(&in_direction))
            || is_descending(in_direction, rail.shape)
        {
            std::mem::swap(&mut out_direction, &mut in_direction);
        }

        let flip = if self.flipped.load(Ordering::Relaxed) {
            180.0
        } else {
            0.0
        };
        let mut yaw = yaw_along(out_direction) + flip;
        let previous = entity.pos.load();
        let center = bottom_center(rail.pos);
        let in_corner = exit0.x != exit1.x && exit0.z != exit1.z;
        let mut target = if in_corner {
            let along = exit1 - exit0;
            let from_exit = previous - center - exit0;
            let travel = along * (along.dot(&from_exit) / along.dot(&along));
            yaw = yaw_along(travel) + flip;
            center + exit0 + travel
        } else {
            Vector3::new(
                if exit0.z == exit1.z {
                    previous.x
                } else {
                    center.x
                },
                center.y,
                if exit0.x == exit1.x {
                    previous.z
                } else {
                    center.z
                },
            )
        };

        let pitch = if exit0.y == exit1.y {
            0.0
        } else {
            target.y += (center + in_direction - target).length();
            if flip == 0.0 { -45.0 } else { 45.0 }
        };
        target.y += ON_RAIL_Y_OFFSET;
        entity.set_pos(target);
        self.set_cart_rotation(yaw, pitch);

        let distance = (previous - target).length();
        if distance > 0.0 {
            movement.push_step(self.step(if instant { 0.0 } else { distance as f32 }));
        }
        true
    }

    /// Vanilla `NewMinecartBehavior.setRotation`: a half turn flips the cart instead.
    fn set_cart_rotation(&self, mut yaw: f32, mut pitch: f32) {
        let entity = &self.vehicle.entity;
        if (175.0..=185.0).contains(&(yaw - entity.yaw.load()).abs()) {
            self.flipped.fetch_xor(true, Ordering::Relaxed);
            yaw -= 180.0;
            pitch = -pitch;
        }
        entity.pitch.store(pitch.clamp(-45.0, 45.0));
        entity.yaw.store(yaw % 360.0);
    }

    fn step(&self, weight: f32) -> MinecartStep {
        let entity = &self.vehicle.entity;
        MinecartStep {
            position: entity.pos.load(),
            movement: entity.velocity.load(),
            yaw: entity.yaw.load(),
            pitch: entity.pitch.load(),
            weight,
        }
    }

    /// Vanilla `NewMinecartBehavior.moveAlongTrack`.
    fn new_move_along_track(&self, movement: &NewMovement, caller: &dyn EntityBase) {
        let entity = &self.vehicle.entity;
        let mut old_position = entity.last_pos.load();
        let mut iteration = TrackIteration {
            movement_left: 0.0,
            first: true,
            gained_slope_speed: false,
            halted: false,
            boosted: false,
        };
        while (iteration.first || iteration.movement_left > EPSILON) && !entity.is_removed() {
            let initial_velocity = entity.velocity.load();
            let rail = self.current_rail();
            if movement.on_rails.swap(rail.is_some(), Ordering::Relaxed) != rail.is_some() {
                self.adjust_to_rails(movement, false);
            }

            if let Some(rail) = rail {
                crate::entity::reset_fall_distance(caller);
                old_position = entity.pos.load();
                if rail.block == &Block::ACTIVATOR_RAIL {
                    self.activate_minecart(rail.powered());
                    if entity.is_removed() {
                        return;
                    }
                }
                let velocity = self.track_speed(horizontal(initial_velocity), &mut iteration, rail);
                if iteration.first {
                    iteration.movement_left = velocity.horizontal_length();
                } else {
                    iteration.movement_left +=
                        velocity.horizontal_length() - initial_velocity.horizontal_length();
                }
                entity.velocity.store(velocity);
                iteration.movement_left =
                    self.step_along_track(caller, rail, iteration.movement_left);
            } else {
                self.come_off_track(caller);
                iteration.movement_left = 0.0;
            }
            if entity.is_removed() {
                return;
            }

            let moved = entity.pos.load() - old_position;
            let length = moved.length();
            if length > EPSILON {
                self.face_movement(movement, moved);
                movement.push_step(self.step(length.min(self.max_speed()) as f32));
            } else if initial_velocity.horizontal_length_squared() > 0.0 {
                movement.push_step(self.step(1.0));
            }

            if length > EPSILON || iteration.first {
                // Vanilla applies them twice; the fall only counts once.
                entity.tick_block_collisions_from(caller, old_position, true);
                if !entity.is_removed() {
                    entity.tick_block_collisions_from(caller, old_position, false);
                }
            }
            iteration.first = false;
        }
    }

    /// Turns the cart along the movement of a step.
    fn face_movement(&self, movement: &NewMovement, moved: Vector3<f64>) {
        let entity = &self.vehicle.entity;
        let on_rails = movement.on_rails.load(Ordering::Relaxed);
        let on_ground = entity.on_ground.load(Ordering::Relaxed);
        if moved.horizontal_length_squared() > EPSILON {
            let flipped = self.flipped.load(Ordering::Relaxed);
            let yaw = yaw_along(moved) + if flipped { 180.0 } else { 0.0 };
            let pitch = if on_ground && !on_rails {
                0.0
            } else {
                90.0 - (moved.horizontal_length().atan2(moved.y) * 180.0 / PI) as f32
            };
            self.set_cart_rotation(yaw, if flipped { -pitch } else { pitch });
        } else if !on_rails {
            let pitch = entity.pitch.load();
            entity.pitch.store(if on_ground {
                0.0
            } else {
                pitch + 0.2 * pumpkin_util::math::wrap_degrees(-pitch)
            });
        }
    }

    /// Vanilla `calculateTrackSpeed`.
    fn track_speed(
        &self,
        mut velocity: Vector3<f64>,
        iteration: &mut TrackIteration,
        rail: Rail,
    ) -> Vector3<f64> {
        let apply = |new: Vector3<f64>, velocity: &mut Vector3<f64>| {
            let changed = new.horizontal_length_squared() != velocity.horizontal_length_squared();
            if changed {
                *velocity = new;
            }
            changed
        };

        if !iteration.gained_slope_speed {
            iteration.gained_slope_speed =
                apply(self.slope_speed(velocity, rail.shape), &mut velocity);
        }
        if iteration.first && apply(self.rider_speed(velocity), &mut velocity) {
            iteration.halted = true;
        }
        if !iteration.halted {
            iteration.halted = apply(halt_speed(velocity, rail), &mut velocity);
        }
        if iteration.first {
            velocity = self.apply_natural_slowdown(velocity);
            if velocity.length_squared() > 0.0 {
                velocity = unit(velocity) * velocity.length().min(self.max_speed());
            }
        }
        if !iteration.boosted {
            iteration.boosted = apply(self.boost_speed(velocity, rail), &mut velocity);
        }
        velocity
    }

    /// Vanilla `calculateSlopeSpeed`.
    fn slope_speed(&self, velocity: Vector3<f64>, shape: RailShape) -> Vector3<f64> {
        let mut slide = (velocity.horizontal_length() * 0.02).max(0.0078125);
        if self.vehicle.entity.is_in_water() {
            slide *= 0.2;
        }
        match shape {
            RailShape::AscendingEast => velocity.add_raw(-slide, 0.0, 0.0),
            RailShape::AscendingWest => velocity.add_raw(slide, 0.0, 0.0),
            RailShape::AscendingNorth => velocity.add_raw(0.0, 0.0, slide),
            RailShape::AscendingSouth => velocity.add_raw(0.0, 0.0, -slide),
            _ => velocity,
        }
    }

    /// Vanilla `calculatePlayerInputSpeed`: a rider only nudges a nearly stopped cart.
    fn rider_speed(&self, velocity: Vector3<f64>) -> Vector3<f64> {
        match self.rider_intent() {
            Some(intent)
                if intent.length_squared() > 0.0 && velocity.horizontal_length_squared() < 0.01 =>
            {
                velocity + unit(horizontal(intent)) * 0.001
            }
            _ => velocity,
        }
    }

    /// Vanilla `calculateBoostTrackSpeed`.
    fn boost_speed(&self, velocity: Vector3<f64>, rail: Rail) -> Vector3<f64> {
        if rail.block != &Block::POWERED_RAIL || !rail.powered() {
            return velocity;
        }
        let speed = velocity.length();
        if speed > 0.01 {
            return unit(velocity) * (speed + 0.06);
        }
        self.redstone_direction(rail.pos, rail.shape)
            .map_or(velocity, |direction| direction * (speed + 0.2))
    }

    /// Vanilla `stepAlongTrack`: moves to the end of this rail at most, and returns how much of
    /// `movement_left` remains.
    fn step_along_track(&self, caller: &dyn EntityBase, rail: Rail, movement_left: f64) -> f64 {
        if movement_left < EPSILON {
            return 0.0;
        }
        let entity = &self.vehicle.entity;
        let old_position = entity.pos.load();
        let (exit0, exit1) = get_exits(rail.shape);
        let in_hill = exit0[1] != exit1[1];
        let mut velocity = horizontal(entity.velocity.load());
        if velocity.length() < EPSILON {
            entity.velocity.store(ZERO);
            return 0.0;
        }
        let in_direction = horizontal(exit_vector(exit1));
        let mut out_direction = horizontal(exit_vector(exit0));
        if velocity.dot(&out_direction) < velocity.dot(&in_direction) {
            out_direction = in_direction;
        }

        let mut out_position = bottom_center(rail.pos)
            + out_direction
            + Vector3::new(0.0, ON_RAIL_Y_OFFSET, 0.0)
            + unit(out_direction) * EPSILON;
        if in_hill && !is_descending(velocity, rail.shape) {
            out_position.y += 1.0;
        }
        let towards_out = unit(out_position - old_position);
        velocity = towards_out * (velocity.length() / towards_out.horizontal_length());
        let slope_factor = if in_hill {
            std::f64::consts::SQRT_2
        } else {
            1.0
        };
        let mut new_position = old_position + unit(velocity) * (movement_left * slope_factor);
        let mut remaining = 0.0;
        if old_position.squared_distance_to_vec(&out_position)
            <= old_position.squared_distance_to_vec(&new_position)
        {
            remaining = (out_position - new_position).horizontal_length();
            new_position = out_position;
        }

        self.move_cart(caller, new_position - old_position);
        if entity.is_removed() {
            return 0.0;
        }
        if in_hill {
            let world = entity.world.load();
            let (block, state_id) =
                world.get_block_and_state_id(&BlockPos::floored_v(new_position));
            if is_rail(block) && self.rest_at_v_shape(rail.shape, rail_shape(block, state_id)) {
                return 0.0;
            }
            let position = entity.pos.load();
            let from_out = horizontal(out_position - position).length();
            let track_y = if is_descending(velocity, rail.shape) {
                out_position.y + from_out
            } else {
                out_position.y - from_out
            };
            if position.y < track_y {
                entity.set_pos(Vector3::new(position.x, track_y, position.z));
            }
        }

        if (entity.pos.load() - old_position).length() < EPSILON
            && (new_position - old_position).length() > EPSILON
        {
            entity.velocity.store(ZERO);
            return 0.0;
        }
        entity.velocity.store(velocity);
        remaining
    }

    /// Vanilla `restAtVShape`: a slow cart stops between two slopes.
    fn rest_at_v_shape(&self, current: RailShape, next: RailShape) -> bool {
        let entity = &self.vehicle.entity;
        let velocity = entity.velocity.load();
        let rests = velocity.length_squared() < 0.005
            && is_slope(next)
            && is_descending(velocity, current)
            && !is_descending(velocity, next);
        if rests {
            entity.velocity.store(ZERO);
        }
        rests
    }

    /// Vanilla `NewMinecartBehavior.pushAndPickupEntities`: whether the cart took a rider that
    /// was in its way and can move on.
    pub(super) fn new_push_and_pickup_entities(&self) -> bool {
        let entity = &self.vehicle.entity;
        let area = entity.bounding_box.load();
        let picked_up = self.pickup_entities(&area.expand(0.2, 0.0, 0.2));
        if !entity.horizontal_collision.load(Ordering::Relaxed)
            && !entity.vertical_collision.load(Ordering::Relaxed)
        {
            return false;
        }
        let pushed = self.push_entities(&area.expand(1.0e-7, 1.0e-7, 1.0e-7));
        picked_up && !pushed
    }

    /// Vanilla `pickupEntities`.
    fn pickup_entities(&self, area: &BoundingBox) -> bool {
        let entity = &self.vehicle.entity;
        if !matches!(self.kind, MinecartKind::Rideable(_)) || entity.has_passengers() {
            return false;
        }
        let world = entity.world.load();
        let Some(me) = world.get_entity_by_id(entity.entity_id) else {
            return false;
        };
        for other in self.pushable_entities(area) {
            let other_type = other.get_entity().entity_type;
            if other.get_player().is_none()
                && other_type != &EntityType::IRON_GOLEM
                && !is_minecart(other_type)
                && !other.is_passenger()
            {
                crate::entity::start_riding(&other, &me, true);
                if entity.has_passengers() {
                    return true;
                }
            }
        }
        false
    }

    /// Vanilla `pushEntities`.
    fn push_entities(&self, area: &BoundingBox) -> bool {
        let entity = &self.vehicle.entity;
        let mut pushed = false;
        if matches!(self.kind, MinecartKind::Rideable(_)) {
            for other in self.pushable_entities(area) {
                let other_type = other.get_entity().entity_type;
                if other.get_player().is_some()
                    || other_type == &EntityType::IRON_GOLEM
                    || is_minecart(other_type)
                    || entity.has_passengers()
                    || other.is_passenger()
                {
                    other.push(self);
                    pushed = true;
                }
            }
        } else {
            for other in entity.world.load().get_entities_at_box(area) {
                if other.get_entity().entity_id != entity.entity_id
                    && !self.has_passenger(other.as_ref())
                    && other.is_pushable()
                    && is_minecart(other.get_entity().entity_type)
                {
                    other.push(self);
                    pushed = true;
                }
            }
        }
        pushed
    }

    /// Vanilla `MinecartCollisionContext`: the blocks a cart on a rail does not collide with, the
    /// one under the rail and the one a slope leans on.
    pub(super) fn ignored_rail_supports(&self) -> [Option<BlockPos>; 2] {
        let Some(rail) = self.current_rail() else {
            return [None; 2];
        };
        let slope = match rail.shape {
            RailShape::AscendingEast => Some(rail.pos.east()),
            RailShape::AscendingWest => Some(rail.pos.west()),
            RailShape::AscendingNorth => Some(rail.pos.north()),
            RailShape::AscendingSouth => Some(rail.pos.south()),
            _ => None,
        };
        [Some(rail.pos.down()), slope]
    }
}

/// Vanilla `calculateHaltTrackSpeed`.
fn halt_speed(velocity: Vector3<f64>, rail: Rail) -> Vector3<f64> {
    if rail.block != &Block::POWERED_RAIL || rail.powered() {
        velocity
    } else if velocity.length() < 0.03 {
        ZERO
    } else {
        velocity * 0.5
    }
}
