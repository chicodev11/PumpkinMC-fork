use std::sync::Arc;
use std::sync::atomic::Ordering;

use pumpkin_data::translation;
use pumpkin_protocol::bedrock::client::CMovePlayer;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::client::play::{CBlockEntityData, CMoveVehicle, CPlayerPosition};
use pumpkin_protocol::java::server::play::SPlayerInput;
use pumpkin_util::GameMode;
use pumpkin_util::math::{
    boundingbox::BoundingBox, position::BlockPos, vector3::Vector3, wrap_degrees,
};
use pumpkin_util::text::TextComponent;

use crate::entity::{Entity, EntityBase};
use crate::net::{ClientPlatform, DisconnectReason};
use crate::plugin::player::player_input::PlayerInputEvent;
use crate::plugin::player::player_jump::PlayerJumpEvent;
use crate::plugin::player::player_move::PlayerMoveEvent;
use crate::plugin::player::player_toggle_flight_event::PlayerToggleFlightEvent;
use crate::plugin::player::player_toggle_sneak_event::PlayerToggleSneakEvent;
use crate::plugin::player::player_toggle_sprint_event::PlayerToggleSprintEvent;
use crate::server::Server;
use crate::world::chunker;

use super::Player;

/// One client move this tick, from Java `ServerboundMovePlayerPacket` or Bedrock `PlayerAuthInput`.
#[derive(Clone, Copy)]
pub struct ClientMove {
    pub position: Option<Vector3<f64>>,
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    pub head_yaw: Option<f32>,
    pub on_ground: bool,
    pub horizontal_collision: bool,
}

/// Vanilla `ServerGamePacketListenerImpl` movement check state.
#[derive(Default)]
pub struct MoveCheck {
    /// `firstGoodX/Y/Z`: where the player was when the last tick ended.
    first_good: Option<Vector3<f64>>,
    /// `receivedMovePacketCount` / `knownMovePacketCount`
    received: i32,
    known: i32,
    /// `tickCount`, and what `awaitingTeleportTime` / `lastSupportedBlocksSend` were set from it
    ticks: i32,
    awaiting_teleport_since: i32,
    support_blocks_sent_at: i32,
    /// `verticalCollisionBelow` of the player's last move
    rests_on_something: bool,
    /// `clientIsFloating` / `aboveGroundTickCount`
    client_is_floating: bool,
    above_ground_ticks: i32,
    vehicle: VehicleMoveCheck,
}

/// The same for the vehicle the player steers.
#[derive(Default)]
struct VehicleMoveCheck {
    /// `lastVehicle`: what the player steered when the last tick ended.
    last_vehicle: Option<i32>,
    first_good: Vector3<f64>,
    last_good: Vector3<f64>,
    /// `verticalCollisionBelow` of the vehicle's last move.
    rests_on_something: bool,
    /// `clientVehicleIsFloating` / `aboveGroundVehicleTickCount`
    is_floating: bool,
    above_ground_ticks: i32,
    /// `tickCount` / `vehiclePositionLastResetAt`
    ticks: i32,
    last_reset_at: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientMoveOutcome {
    Applied,
    Rejected,
    Ignored,
}

/// Vanilla `isEntityCollidingWithAnythingNew`: the box at the new position hits a block or an
/// entity the old box was not already inside.
fn is_colliding_with_anything_new(
    source: &dyn EntityBase,
    old_box: BoundingBox,
    new_box: BoundingBox,
) -> bool {
    let entity = source.get_entity();
    let new_box = new_box.contract_all(1.0E-5);
    let old_box = old_box.contract_all(1.0E-5);
    let (mut shapes, _) = entity.world.load().get_block_collisions(new_box, source);
    shapes.extend(entity.entity_collisions(new_box, source));
    shapes.iter().any(|shape| !shape.intersects(&old_box))
}

/// Vanilla `noBlocksAround`: only air in the box grown by 1/16 and 0.55 down.
fn no_blocks_around(entity: &Entity) -> bool {
    let area = entity
        .bounding_box
        .load()
        .expand_all(0.0625)
        .expand_towards(0.0, -0.55, 0.0);
    let world = entity.world.load();
    BlockPos::iterate(BlockPos::floored_v(area.min), BlockPos::floored_v(area.max))
        .all(|pos| world.get_block_state(&pos).is_air())
}

/// Vanilla `getMaximumFlyingTicks`: slower falls may float for longer.
fn maximum_flying_ticks(gravity: f64) -> i32 {
    if gravity < 1.0E-5 {
        return i32::MAX;
    }
    #[allow(clippy::cast_possible_truncation)]
    let ticks = (80.0 * (0.08 / gravity).max(1.0)).ceil() as i32;
    ticks
}

impl Player {
    const fn clamp_horizontal(pos: f64) -> f64 {
        pos.clamp(-3.0E7, 3.0E7)
    }

    const fn clamp_vertical(pos: f64) -> f64 {
        pos.clamp(-2.0E7, 2.0E7)
    }

    /// Vanilla `ServerGamePacketListenerImpl.handlePlayerInput`
    pub fn apply_client_input(&self, server: &Arc<Server>, input: i8) {
        let Some(player) = self.world().get_player_by_uuid(self.gameprofile.id) else {
            return;
        };
        let mut input_event = PlayerInputEvent::new(player.clone(), format!("{input:b}"));
        server
            .plugin_manager
            .fire_blocking(server, &mut input_event);
        if input_event.cancelled {
            return;
        }

        self.last_input.store(input, Ordering::Relaxed);

        let sneak = input & SPlayerInput::SNEAK != 0;
        if sneak
            && self.gamemode.load() == GameMode::Spectator
            && self.camera_target_id.load().is_some()
        {
            self.set_camera_entity_id(self.entity_id());
        }

        let entity = self.get_entity();
        if entity.is_sneaking() != sneak {
            send_cancellable_blocking! {{
                server;
                PlayerToggleSneakEvent::new(player, sneak);
                'after: {
                    entity.set_sneaking(event.is_sneaking);
                    if event.is_sneaking {
                        dismount_if_riding(entity);
                    }
                }
            }}
        } else if sneak {
            dismount_if_riding(entity);
        }
    }

    /// Vanilla `ServerboundPlayerCommandPacket` start/stop sprinting
    pub fn apply_sprint_input(&self, server: &Arc<Server>, sprinting: bool) {
        if self.get_entity().is_sprinting() == sprinting {
            return;
        }
        let Some(player) = self.world().get_player_by_uuid(self.gameprofile.id) else {
            return;
        };
        send_cancellable_blocking! {{
            server;
            PlayerToggleSprintEvent::new(player, sprinting);
            'after: {
                self.set_sprinting(event.is_sprinting);
                self.update_player_pose();
            }
        }}
    }

    /// Vanilla `ServerboundPlayerAbilitiesPacket` flying bit
    pub fn apply_flight_input(&self, server: &Arc<Server>, flying: bool) {
        let (is_flying, allow_flying) = {
            let abilities = self
                .abilities
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (abilities.flying, abilities.allow_flying)
        };
        let new_flying = flying && allow_flying;
        if is_flying == new_flying {
            return;
        }
        let Some(player) = self.world().get_player_by_uuid(self.gameprofile.id) else {
            return;
        };
        send_cancellable_blocking! {{
            server;
            PlayerToggleFlightEvent::new(player, new_flying);
            'after: {
                if event.is_flying {
                    self.living_entity.fall_distance.store(0.0);
                }
                self.abilities.lock().unwrap_or_else(std::sync::PoisonError::into_inner).flying = event.is_flying;
                self.send_abilities_update();
            }
            'cancelled: {
                self.send_abilities_update();
            }
        }}
    }

    /// Snap the client back. Vanilla `ServerGamePacketListenerImpl.teleport` used when a move is refused.
    pub fn reject_client_move(&self) {
        self.restart_teleport_wait();
        let entity = self.get_entity();
        let position = entity.pos.load();
        let teleport_id = self.teleport_id_count.fetch_add(1, Ordering::Relaxed) + 1;
        if !matches!(
            self.client.as_ref(),
            ClientPlatform::Java(c)
                if c.version.load() < pumpkin_util::version::JavaMinecraftVersion::V_1_9
        ) {
            *self
                .awaiting_teleport
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some((teleport_id.into(), position));
        }
        match self.client.as_ref() {
            ClientPlatform::Java(_) => {
                self.try_send_client_packet(&CPlayerPosition::new(
                    teleport_id.into(),
                    position,
                    Vector3::new(0.0, 0.0, 0.0),
                    entity.yaw.load(),
                    entity.pitch.load(),
                    Vec::new(),
                ));
            }
            ClientPlatform::Bedrock(client) => {
                self.send_bedrock_teleport(client);
            }
        }
    }

    /// Vanilla `handlePlayerPositionChange`. Does not write `Entity.velocity`; that stays server
    /// owned (`deltaMovement`). Client motion this tick is `Entity.movement`.
    #[allow(clippy::too_many_lines)]
    pub fn apply_client_move(
        &self,
        server: &Arc<Server>,
        requested: ClientMove,
    ) -> ClientMoveOutcome {
        if requested
            .position
            .is_some_and(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()))
            || requested.yaw.is_some_and(|yaw| !yaw.is_finite())
            || requested.pitch.is_some_and(|pitch| !pitch.is_finite())
            || requested.head_yaw.is_some_and(|yaw| !yaw.is_finite())
        {
            self.kick_invalid_movement();
            return ClientMoveOutcome::Rejected;
        }
        // Nothing moves behind the credits.
        if self.won_game.load(Ordering::Relaxed) || !self.has_client_loaded() {
            return ClientMoveOutcome::Ignored;
        }

        // Vanilla `absSnapRotationTo` while awaiting a teleport: look only.
        if self.update_awaiting_teleport() {
            self.apply_and_broadcast_look(requested);
            return ClientMoveOutcome::Ignored;
        }

        let entity = self.get_entity();
        let last_pos = entity.pos.load();
        let mut target = requested.position.map(|pos| {
            Vector3::new(
                Self::clamp_horizontal(pos.x),
                Self::clamp_vertical(pos.y),
                Self::clamp_horizontal(pos.z),
            )
        });

        if self.is_movement_locked.load(Ordering::Relaxed) {
            self.apply_and_broadcast_look(requested);
            self.reject_client_move();
            return ClientMoveOutcome::Rejected;
        }

        if entity.has_vehicle() {
            // Vanilla passenger: rotation only, keep the vehicle's position.
            entity.on_ground.store(false, Ordering::Relaxed);
            entity.horizontal_collision.store(false, Ordering::Relaxed);
            self.apply_and_broadcast_look(requested);
            entity.movement.store(Vector3::default());
            return ClientMoveOutcome::Applied;
        }

        // Vanilla handlePlayerPositionChange ignores every move from a sleeping player, its look
        // included, and only teleports it back when it is more than one block off.
        if self.sleeping_since.load().is_some() {
            if target.is_some_and(|pos| (pos - last_pos).length_squared() > 1.0) {
                self.apply_look(requested);
                self.reject_client_move();
            }
            return ClientMoveOutcome::Rejected;
        }

        let rested = self.lock_move_check().rests_on_something;
        if self.refuse_client_move(server, last_pos, target.unwrap_or(last_pos), requested) {
            return ClientMoveOutcome::Rejected;
        }

        if let Some(pos) = target
            && pos != last_pos
            && server.plugin_manager.has_handlers::<PlayerMoveEvent>()
        {
            let Some(player) = self.world().get_player_by_uuid(self.gameprofile.id) else {
                return ClientMoveOutcome::Ignored;
            };
            let mut cancelled = false;
            send_cancellable_blocking! {{
                server;
                PlayerMoveEvent::new(player, last_pos, pos);
                'after: {
                    target = Some(event.to);
                }
                'cancelled: {
                    cancelled = true;
                }
            }}
            if cancelled {
                self.reject_client_move();
                return ClientMoveOutcome::Rejected;
            }
        }

        let pos = target.unwrap_or(last_pos);
        let was_on_ground = entity.on_ground.load(Ordering::Relaxed);
        // Vanilla `onGround && !isOnGround && movedUpwards` -> `jumpFromGround`
        let jumped = was_on_ground && !requested.on_ground && pos.y - last_pos.y > 0.0;
        // Paper `PlayerJumpEvent`: cancelling sends the player back to where they jumped from.
        if jumped
            && server.plugin_manager.has_handlers::<PlayerJumpEvent>()
            && let Some(player) = self.world().get_player_by_uuid(self.gameprofile.id)
        {
            let mut event = PlayerJumpEvent::new(player, last_pos, pos);
            server.plugin_manager.fire_blocking(server, &mut event);
            if event.cancelled {
                self.reject_client_move();
                return ClientMoveOutcome::Rejected;
            }
        }
        entity.set_pos(pos);
        if requested.on_ground && !rested {
            self.send_support_blocks();
        }

        let delta = Vector3::new(pos.x - last_pos.x, pos.y - last_pos.y, pos.z - last_pos.z);

        if jumped {
            self.jump();
        }

        entity
            .on_ground
            .store(requested.on_ground, Ordering::Relaxed);
        entity
            .horizontal_collision
            .store(requested.horizontal_collision, Ordering::Relaxed);
        if requested.on_ground && entity.is_fall_flying() && self.glide_stop_allowed() {
            entity.set_fall_flying(false);
        }

        let pos_changed = delta.length_squared() > 0.0;
        let rot_changed = self.look_changed(requested);
        self.apply_look(requested);

        if pos_changed || rot_changed {
            self.broadcast_client_move(
                last_pos,
                pos,
                requested.on_ground,
                pos_changed,
                rot_changed,
            );
        }

        self.do_check_fall_damage(delta, requested.on_ground, requested.horizontal_collision);
        if delta.y > 0.0 {
            crate::entity::reset_fall_distance(self);
        }
        if requested.on_ground
            || self.living_entity.has_landed_in_liquid()
            || self.on_climbable()
            || self.is_spectator()
            || entity.is_fall_flying()
            || self.living_entity.is_auto_spin_attack()
        {
            self.living_entity.try_reset_current_impulse_context();
        }

        if pos_changed && let Some(player) = self.world().get_player_by_uuid(self.gameprofile.id) {
            chunker::update_position(&player);
        }
        if delta.length_squared() > 1.0E-5 {
            self.update_last_action_time();
        }
        entity.emit_client_movement(self, delta);
        self.check_movement_statistics(delta);
        self.update_client_floating(server, last_pos, pos, rested);

        ClientMoveOutcome::Applied
    }

    /// Vanilla `ServerGamePacketListenerImpl.handlePlayerPositionChange` checks before a move is
    /// taken: "moved too quickly" (against where the last tick ended) and "moved wrongly" (the
    /// server's collision result for the same move). True when the player was sent back.
    fn refuse_client_move(
        &self,
        server: &Server,
        last_pos: Vector3<f64>,
        pos: Vector3<f64>,
        requested: ClientMove,
    ) -> bool {
        // Bedrock clients run their own collision shapes; the checks are Java's.
        if !matches!(self.client.as_ref(), ClientPlatform::Java(_)) {
            return false;
        }
        let entity = self.get_entity();
        let world = self.world();
        let fall_flying = entity.is_fall_flying();
        if server.tick_rate_manager.runs_normally() {
            let (first_good, mut packets) = {
                let mut check = self
                    .move_check
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let first_good = *check.first_good.get_or_insert(last_pos);
                check.received += 1;
                (first_good, check.received - check.known)
            };
            if packets > 5 {
                tracing::debug!(
                    "{} is sending move packets too frequently ({packets} packets since last tick)",
                    self.gameprofile.name
                );
                packets = 1;
            }
            if self.should_check_player_movement(fall_flying) {
                let moved = pos - first_good;
                let expected = entity.velocity.load().length_squared();
                let limit = if fall_flying { 300.0f32 } else { 100.0 };
                #[allow(clippy::cast_precision_loss)]
                if moved.length_squared() - expected > f64::from(limit * packets as f32) {
                    tracing::warn!(
                        "{} moved too quickly! {},{},{}",
                        self.gameprofile.name,
                        moved.x,
                        moved.y,
                        moved.z
                    );
                    self.reject_client_move();
                    return true;
                }
            }
        }

        // `player.move(MoverType.PLAYER, delta)` only for where the server's collisions end up;
        // the move's side effects (fall damage, block stepping, statistics) run below for the
        // client's position, as they do in vanilla after `absSnapTo`.
        let old_box = entity.bounding_box.load();
        let step = pos - last_pos;
        let no_physics = entity.no_physics.load(Ordering::Relaxed);
        let collided = if no_physics {
            step
        } else {
            entity.adjust_movement_for_collisions(step, self)
        };
        if no_physics || step.y != 0.0 {
            self.lock_move_check().rests_on_something =
                !no_physics && step.y < 0.0 && step.y != collided.y;
        }
        let server_pos = last_pos + collided;
        // Vanilla `if (dy > -0.5 || dy < 0.5) dy = 0`: the vertical error never counts.
        let error_x = pos.x - server_pos.x;
        let error_z = pos.z - server_pos.z;
        let sleeping = self.is_sleeping();
        let moved_wrongly = !self.is_changing_dimension.load(Ordering::Relaxed)
            && error_x.mul_add(error_x, error_z * error_z) > 0.0625
            && !sleeping
            && !self.is_creative()
            && !self.is_spectator()
            && !self.living_entity.is_in_post_impulse_grace_time();
        if moved_wrongly {
            tracing::warn!("{} moved wrongly!", self.gameprofile.name);
        }
        if !no_physics
            && !sleeping
            && ((moved_wrongly && world.no_collision(self, old_box))
                || is_colliding_with_anything_new(self, old_box, old_box.shift(pos - last_pos)))
        {
            self.apply_look(requested);
            self.reject_client_move();
            self.do_check_fall_damage(Vector3::default(), requested.on_ground, false);
            return true;
        }
        false
    }

    /// Vanilla `shouldCheckPlayerMovement`: the `player_movement_check` and
    /// `elytra_movement_check` game rules (no single player owner on a dedicated server).
    fn should_check_player_movement(&self, fall_flying: bool) -> bool {
        if self.is_changing_dimension.load(Ordering::Relaxed) {
            return false;
        }
        let level_info = self.world().level_info.load();
        let rules = &level_info.game_rules;
        rules.player_movement_check && (!fall_flying || rules.elytra_movement_check)
    }

    /// Vanilla `clientIsFloating` after a taken move: rising or level, nothing below, no
    /// blocks around and nothing that lets the player fly.
    fn update_client_floating(
        &self,
        server: &Server,
        last_pos: Vector3<f64>,
        pos: Vector3<f64>,
        rested: bool,
    ) {
        if !matches!(self.client.as_ref(), ClientPlatform::Java(_)) {
            return;
        }
        let entity = self.get_entity();
        let may_fly = self
            .abilities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .allow_flying;
        let floating = pos.y - last_pos.y >= -0.031_25
            && !rested
            && !self.is_spectator()
            && !server
                .management_hub
                .settings
                .allow_flight
                .load(Ordering::Relaxed)
            && !may_fly
            && !self
                .living_entity
                .has_effect(&pumpkin_data::effect::StatusEffect::LEVITATION)
            && !entity.is_fall_flying()
            && !self.living_entity.is_auto_spin_attack()
            && no_blocks_around(entity);
        self.move_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .client_is_floating = floating;
    }

    /// Vanilla `ServerGamePacketListenerImpl.handleMoveVehicle`. True when the vehicle moved.
    #[expect(clippy::too_many_lines, reason = "one vanilla packet handler")]
    pub fn apply_vehicle_move(
        &self,
        server: &Server,
        pos: Vector3<f64>,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    ) -> bool {
        if ![pos.x, pos.y, pos.z].iter().all(|value| value.is_finite())
            || !yaw.is_finite()
            || !pitch.is_finite()
        {
            self.client.try_kick(
                DisconnectReason::Kicked,
                &TextComponent::translate_cross(
                    translation::java::MULTIPLAYER_DISCONNECT_INVALID_VEHICLE_MOVEMENT,
                    translation::java::MULTIPLAYER_DISCONNECT_INVALID_VEHICLE_MOVEMENT,
                    [],
                ),
            );
            return false;
        }
        if self.update_awaiting_teleport() || !self.has_client_loaded() {
            return false;
        }
        let Some(vehicle) = self.get_entity().get_root_vehicle() else {
            return false;
        };
        let entity = vehicle.get_entity();
        if !self.steers(vehicle.as_ref()) {
            let mut check = self.lock_move_check();
            if check.vehicle.ticks - check.vehicle.last_reset_at > 20
                || (entity.pos.load() - pos).length_squared() > 1.0
            {
                check.vehicle.last_reset_at = check.vehicle.ticks;
                drop(check);
                tracing::warn!(
                    "{} was expected to be controlling vehicle {} but was not. Resetting vehicle position.",
                    self.gameprofile.name,
                    entity.entity_type.resource_name
                );
                self.send_vehicle_position(entity);
            }
            return false;
        }
        let (first_good, last_good, rested) = {
            let check = self.lock_move_check();
            if check.vehicle.last_vehicle != Some(entity.entity_id) {
                return false;
            }
            (
                check.vehicle.first_good,
                check.vehicle.last_good,
                check.vehicle.rests_on_something,
            )
        };

        let old_pos = entity.pos.load();
        let target = Vector3::new(
            Self::clamp_horizontal(pos.x),
            Self::clamp_vertical(pos.y),
            Self::clamp_horizontal(pos.z),
        );
        let (yaw, pitch) = (wrap_degrees(yaw), wrap_degrees(pitch));
        let moved = target - first_good;
        if moved.length_squared() - entity.velocity.load().length_squared() > 100.0 {
            tracing::warn!(
                "{} (vehicle of {}) moved too quickly! {},{},{}",
                entity.entity_type.resource_name,
                self.gameprofile.name,
                moved.x,
                moved.y,
                moved.z
            );
            self.send_vehicle_position(entity);
            return false;
        }

        let old_box = entity.bounding_box.load();
        let step = target - last_good;
        if vehicle.on_climbable() {
            crate::entity::reset_fall_distance(vehicle.as_ref());
        }
        // `vehicle.move(MoverType.PLAYER, delta)` for where the server's collisions end up; its
        // sounds and steps follow below for the client's position.
        let no_physics = entity.no_physics.load(Ordering::Relaxed);
        let collided = if no_physics {
            step
        } else {
            entity.adjust_movement_for_collisions(step, vehicle.as_ref())
        };
        self.lock_move_check().vehicle.rests_on_something =
            !no_physics && step.y < 0.0 && step.y != collided.y;
        let server_pos = old_pos + collided;
        // As for players, the vertical error never counts.
        let error_x = target.x - server_pos.x;
        let error_z = target.z - server_pos.z;
        let error = error_x.mul_add(error_x, error_z * error_z);
        let moved_wrongly = error > 0.0625;
        if moved_wrongly {
            tracing::warn!(
                "{} (vehicle of {}) moved wrongly! {}",
                entity.entity_type.resource_name,
                self.gameprofile.name,
                error.sqrt()
            );
        }
        if (moved_wrongly && self.world().no_collision(vehicle.as_ref(), old_box))
            || is_colliding_with_anything_new(
                vehicle.as_ref(),
                old_box,
                old_box.shift(target - old_pos),
            )
        {
            entity.set_rotation(yaw, pitch);
            self.send_vehicle_position(entity);
            return false;
        }

        entity.set_pos(target);
        entity.set_rotation(yaw, pitch);
        let delta = target - old_pos;
        if delta.length_squared() > 1.0E-5 {
            self.update_last_action_time();
        }
        self.get_entity().movement.store(delta);
        entity.on_ground.store(on_ground, Ordering::Relaxed);
        entity.emit_client_movement(vehicle.as_ref(), delta);
        entity.update_fall_distance_and_check_fall_damage(vehicle.as_ref(), delta.y, on_ground);

        let floating = step.y >= -0.031_25
            && !rested
            && !server
                .management_hub
                .settings
                .allow_flight
                .load(Ordering::Relaxed)
            // Vanilla `isFlyingVehicle`; a baby cannot be steered.
            && entity.entity_type != &pumpkin_data::entity::EntityType::HAPPY_GHAST
            && !entity.has_no_gravity()
            && no_blocks_around(entity);
        let mut check = self.lock_move_check();
        check.vehicle.is_floating = floating;
        check.vehicle.last_good = target;
        true
    }

    /// Vanilla `updateAwaitingTeleport`: whether the client still has to accept a teleport. One it
    /// has not answered for a second is sent again.
    fn update_awaiting_teleport(&self) -> bool {
        let awaited = self
            .awaiting_teleport
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map(|(_, position)| *position);
        let mut check = self.lock_move_check();
        let Some(position) = awaited else {
            check.awaiting_teleport_since = check.ticks;
            return false;
        };
        if check.ticks.wrapping_sub(check.awaiting_teleport_since) > 20 {
            check.awaiting_teleport_since = check.ticks;
            drop(check);
            self.get_entity().set_pos(position);
            self.reject_client_move();
        }
        true
    }

    /// Vanilla `awaitingTeleportTime = tickCount`, on every teleport.
    pub(crate) fn restart_teleport_wait(&self) {
        let mut check = self.lock_move_check();
        check.awaiting_teleport_since = check.ticks;
    }

    /// Vanilla `forceSendPlayerSupportBlocks`: the client stands on blocks the server has no
    /// collision for, so it gets the ones below its feet again, at most every 200 ticks.
    fn send_support_blocks(&self) {
        if !matches!(self.client.as_ref(), ClientPlatform::Java(_)) {
            return;
        }
        {
            let mut check = self.lock_move_check();
            if check.ticks < check.support_blocks_sent_at.saturating_add(200) {
                return;
            }
            check.support_blocks_sent_at = check.ticks;
        }
        tracing::info!(
            "Player {} standing on air - force-sending blocks below",
            self.gameprofile.name
        );
        let feet = self.get_entity().bounding_box.load();
        let below = feet.min.y - f64::from(1.0E-5f32);
        let mut sent: Vec<BlockPos> = Vec::with_capacity(4);
        let world = self.world();
        for (x, z) in [
            (feet.min.x, feet.min.z),
            (feet.max.x, feet.min.z),
            (feet.min.x, feet.max.z),
            (feet.max.x, feet.max.z),
        ] {
            let pos = BlockPos::floored(x, below, z);
            if sent.contains(&pos) {
                continue;
            }
            sent.push(pos);
            self.send_block_change(pos, world.get_block_state_id(&pos).as_u16());
            if let Some(block_entity) = world.get_block_entity(&pos)
                && let Some(nbt) = block_entity.chunk_data_nbt()
            {
                let bytes = pumpkin_nbt::Nbt::from(nbt).write_unnamed();
                self.try_send_client_packet(&CBlockEntityData::new(
                    pos,
                    VarInt(block_entity.get_id() as i32),
                    bytes.as_ref().into(),
                ));
            }
        }
    }

    fn lock_move_check(&self) -> std::sync::MutexGuard<'_, MoveCheck> {
        self.move_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn steers(&self, vehicle: &dyn EntityBase) -> bool {
        vehicle
            .get_controlling_passenger()
            .is_some_and(|rider| rider.get_entity().entity_id == self.entity_id())
    }

    fn send_vehicle_position(&self, vehicle: &Entity) {
        let pos = vehicle.pos.load();
        self.try_send_client_packet(&CMoveVehicle::new(
            pos.x,
            pos.y,
            pos.z,
            vehicle.yaw.load(),
            vehicle.pitch.load(),
        ));
    }

    /// The vehicle half of vanilla `tickPlayer`, after the vehicle's own tick: its next moves
    /// are measured from here, and floating it for too long is a kick.
    pub(crate) fn tick_vehicle_move_check(&self) {
        let vehicle = self
            .get_entity()
            .get_root_vehicle()
            .filter(|vehicle| self.steers(vehicle.as_ref()));
        let mut check = self.lock_move_check();
        let state = &mut check.vehicle;
        state.ticks = state.ticks.wrapping_add(1);
        let Some(vehicle) = vehicle else {
            state.last_vehicle = None;
            state.is_floating = false;
            state.above_ground_ticks = 0;
            return;
        };
        let entity = vehicle.get_entity();
        if state.last_vehicle != Some(entity.entity_id) {
            state.last_vehicle = Some(entity.entity_id);
            state.rests_on_something = entity.on_ground.load(Ordering::Relaxed);
        }
        state.first_good = entity.pos.load();
        state.last_good = state.first_good;
        if !state.is_floating {
            state.above_ground_ticks = 0;
            return;
        }
        state.above_ground_ticks += 1;
        if state.above_ground_ticks > maximum_flying_ticks(vehicle.get_gravity()) {
            drop(check);
            tracing::warn!(
                "{} was kicked for floating a vehicle too long!",
                self.gameprofile.name
            );
            self.kick_flying();
        }
    }

    /// Vanilla `resetFlyingTicks`, on every teleport.
    pub(crate) fn reset_flying_ticks(&self) {
        let mut check = self.lock_move_check();
        check.above_ground_ticks = 0;
        check.vehicle.above_ground_ticks = 0;
    }

    fn kick_flying(&self) {
        self.client.try_kick(
            DisconnectReason::Kicked,
            &TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_FLYING,
                translation::java::MULTIPLAYER_DISCONNECT_FLYING,
                [],
            ),
        );
    }

    /// A confirmed teleport: the next moves are measured from where it put the player.
    pub(crate) fn reset_move_check_position(&self, pos: Vector3<f64>) {
        self.move_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .first_good = Some(pos);
    }

    /// Vanilla `tickPlayer` after the player's tick: the next moves are measured from here, and
    /// a player floating for too long without being allowed to fly is kicked
    /// (`multiplayer.disconnect.flying`). True when the player was kicked.
    pub(crate) fn tick_move_check(&self) -> bool {
        let entity = self.get_entity();
        let max_ticks = maximum_flying_ticks(
            self.living_entity
                .get_attribute_value(&pumpkin_data::attributes::Attributes::GRAVITY),
        );
        let mut check = self
            .move_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        check.first_good = Some(entity.pos.load());
        check.known = check.received;
        check.ticks = check.ticks.wrapping_add(1);
        if check.client_is_floating
            && !self.is_sleeping()
            && !entity.has_vehicle()
            && !self.living_entity.dead.load(Ordering::Relaxed)
        {
            check.above_ground_ticks += 1;
            if check.above_ground_ticks > max_ticks {
                drop(check);
                tracing::warn!(
                    "{} was kicked for floating too long!",
                    self.gameprofile.name
                );
                self.kick_flying();
                return true;
            }
        } else {
            check.client_is_floating = false;
            check.above_ground_ticks = 0;
        }
        false
    }

    fn look_changed(&self, requested: ClientMove) -> bool {
        let entity = self.get_entity();
        requested
            .yaw
            .is_some_and(|yaw| (wrap_degrees(yaw) % 360.0 - entity.yaw.load()).abs() > f32::EPSILON)
            || requested.pitch.is_some_and(|pitch| {
                (wrap_degrees(pitch).clamp(-90.0, 90.0) - entity.pitch.load()).abs() > f32::EPSILON
            })
            || requested.head_yaw.is_some_and(|head_yaw| {
                (wrap_degrees(head_yaw) % 360.0 - entity.head_yaw.load()).abs() > f32::EPSILON
            })
    }

    /// Look without position: teleport pending, movement locked or riding.
    fn apply_and_broadcast_look(&self, requested: ClientMove) {
        let rot_changed = self.look_changed(requested);
        self.apply_look(requested);
        if rot_changed {
            let entity = self.get_entity();
            let pos = entity.pos.load();
            let on_ground = entity.on_ground.load(Ordering::Relaxed);
            self.broadcast_client_move(pos, pos, on_ground, false, true);
        }
    }

    fn apply_look(&self, requested: ClientMove) {
        let entity = self.get_entity();
        match (requested.yaw, requested.pitch) {
            (Some(yaw), Some(pitch)) => {
                entity.set_rotation(wrap_degrees(yaw) % 360.0, wrap_degrees(pitch));
            }
            (Some(yaw), None) => {
                entity.set_rotation(wrap_degrees(yaw) % 360.0, entity.pitch.load());
            }
            (None, Some(pitch)) => {
                entity.set_rotation(entity.yaw.load(), wrap_degrees(pitch));
            }
            (None, None) => {}
        }
        if let Some(head_yaw) = requested.head_yaw {
            entity.head_yaw.store(wrap_degrees(head_yaw) % 360.0);
        }
    }

    fn kick_invalid_movement(&self) {
        self.client.try_kick(
            DisconnectReason::Kicked,
            &TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_PLAYER_MOVEMENT,
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_PLAYER_MOVEMENT,
                [],
            ),
        );
    }

    /// Bedrock watchers get a player's move as it arrives. Java watchers get it from the
    /// entity tracker every update interval, like vanilla `ServerEntity.sendChanges`.
    fn broadcast_client_move(
        &self,
        last_pos: Vector3<f64>,
        pos: Vector3<f64>,
        on_ground: bool,
        pos_changed: bool,
        rot_changed: bool,
    ) {
        if !pos_changed && !rot_changed {
            return;
        }
        let entity = self.get_entity();
        let world = entity.world.load_full();
        if pos_changed && (pos - last_pos).length_squared() >= 64.0 {
            world.send_to_tracking_players_bedrock(
                entity,
                &self.bedrock_move_packet(CMovePlayer::MODE_TELEPORT, on_ground, 0),
            );
        }
        // Bedrock ignores head yaw on teleport -> a normal move re-asserts it
        world.send_to_tracking_players_bedrock(
            entity,
            &self.bedrock_move_packet(CMovePlayer::MODE_NORMAL, on_ground, 0),
        );
    }
}

fn dismount_if_riding(entity: &crate::entity::Entity) {
    if let Some(vehicle) = entity.get_vehicle() {
        vehicle.get_entity().remove_passenger(entity.entity_id);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, atomic::Ordering};

    use arc_swap::ArcSwap;
    use pumpkin_config::{AdvancedConfiguration, BasicConfiguration, TelemetryConfig};
    use pumpkin_data::entity::EntityType;
    use pumpkin_protocol::ConnectionState;
    use pumpkin_util::{GameMode, math::vector3::Vector3};
    use pumpkin_world::chunk::ChunkData;
    use uuid::Uuid;

    use super::maximum_flying_ticks;
    use crate::{
        data::VanillaData,
        entity::{
            Entity, EntityBase, common_tick, player::Player, tick_passengers, r#type::from_type,
        },
        net::{
            ClientPlatform, GameProfile, PacketRateLimiter, PlayerConfig,
            java::{JavaClient, pending::PendingConnection},
        },
        server::Server,
    };

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn server(directory: &tempfile::TempDir) -> Result<Arc<Server>, Box<dyn std::error::Error>> {
        let basic = BasicConfiguration {
            default_level_name: directory
                .path()
                .join("world")
                .to_string_lossy()
                .into_owned(),
            allow_nether: false,
            allow_end: false,
            ..Default::default()
        };
        let mut advanced = AdvancedConfiguration::default();
        advanced.networking.bedrock.online_mode = false;
        let server = Server::new(
            basic,
            advanced,
            TelemetryConfig::default(),
            VanillaData::default(),
            vec![],
        )?;
        let world = server.worlds.load().first().cloned().ok_or("No world")?;
        for x in -2..=2 {
            for z in -2..=2 {
                world.level.loaded_chunks.insert(
                    pumpkin_util::math::vector2::Vector2::new(x, z),
                    ChunkData::empty_sync(x, z),
                );
            }
        }
        Ok(server)
    }

    /// The boat's floating limit is 160 ticks (gravity 0.04), a player's 80.
    #[test]
    fn slower_falls_float_longer() {
        assert_eq!(maximum_flying_ticks(0.08), 80);
        assert_eq!(maximum_flying_ticks(0.04), 160);
        assert_eq!(maximum_flying_ticks(0.16), 80);
        assert_eq!(maximum_flying_ticks(0.0), i32::MAX);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_steered_boat_is_checked_and_its_rider_follows_in_its_tick() -> TestResult {
        let directory = tempfile::tempdir()?;
        let server = server(&directory)?;
        let world = server.worlds.load().first().cloned().ok_or("No world")?;
        let (transport, _peer) = tokio::io::duplex(1 << 20);
        let (read, write) = tokio::io::split(transport);
        let pending = PendingConnection::from_transport(
            Box::new(read),
            Box::new(write),
            "127.0.0.1:25565".parse()?,
            0,
            PacketRateLimiter::new(false, 0.0, 0.0),
            Arc::downgrade(&server),
        );
        let profile = GameProfile {
            id: Uuid::new_v4(),
            name: "BoatTest".into(),
            properties: ArcSwap::from_pointee(vec![]),
            profile_actions: None,
        };
        let mut client =
            JavaClient::from_pending(pending, profile.clone(), PlayerConfig::default());
        client.connection_state.store(ConnectionState::Play);
        client.start_outgoing_packet_task();
        let player = Arc::new(Player::new(
            Arc::new(ClientPlatform::Java(client)),
            profile,
            PlayerConfig::default(),
            &world,
            GameMode::Survival,
        ));
        world.add_player(&player)?;
        player.set_client_loaded(true);
        let start = Vector3::new(8.5, 200.0, 8.5);
        player.get_entity().set_pos(start);
        let boat = from_type(&EntityType::OAK_BOAT, start, &world, Uuid::new_v4());
        boat.get_entity()
            .add_passenger(boat.clone(), player.clone());
        let mv = |pos| player.apply_vehicle_move(&server, pos, 0.0, 0.0, false);
        let step = start + Vector3::new(0.5, 0.0, 0.0);

        assert!(!mv(step), "not the vehicle of the last tick");
        player.tick_vehicle_move_check();
        assert!(!mv(start + Vector3::new(20.0, 0.0, 0.0)), "too quick");
        assert_eq!(boat.get_entity().pos.load(), start);

        let before = player.get_entity().pos.load();
        assert!(mv(step));
        assert_eq!(boat.get_entity().pos.load(), step);
        assert_eq!(player.get_entity().pos.load(), before);
        tick_passengers(boat.as_ref(), &|_: &Entity| true, &server);
        assert!((player.get_entity().pos.load().x - before.x - 0.5).abs() < 1.0e-6);

        for ticks in 1..=160 {
            player.tick_vehicle_move_check();
            assert_eq!(player.lock_move_check().vehicle.above_ground_ticks, ticks);
        }
        // Sinking is not floating.
        assert!(mv(step - Vector3::new(0.0, 0.5, 0.0)));
        player.tick_vehicle_move_check();
        assert_eq!(player.lock_move_check().vehicle.above_ground_ticks, 0);
        Ok(())
    }

    /// Vanilla `tickPassenger`: riders tick once, right after their vehicle and only where
    /// entities tick, and end on its seat.
    #[tokio::test(flavor = "multi_thread")]
    async fn riders_tick_after_their_vehicle() -> TestResult {
        let directory = tempfile::tempdir()?;
        let server = server(&directory)?;
        let world = server.worlds.load().first().cloned().ok_or("No world")?;
        let start = Vector3::new(8.5, 200.0, 8.5);
        let spawn = |entity_type| from_type(entity_type, start, &world, Uuid::new_v4());
        let boat = spawn(&EntityType::OAK_BOAT);
        let armor_stand = spawn(&EntityType::ARMOR_STAND);
        let marker = spawn(&EntityType::MARKER);
        boat.get_entity()
            .add_passenger(boat.clone(), armor_stand.clone());
        armor_stand
            .get_entity()
            .add_passenger(armor_stand.clone(), marker.clone());
        let ticks =
            |entity: &Arc<dyn EntityBase>| entity.get_entity().tick_count.load(Ordering::Relaxed);

        common_tick(boat.as_ref(), &server);
        tick_passengers(boat.as_ref(), &|_: &Entity| true, &server);
        assert_eq!(
            (ticks(&boat), ticks(&armor_stand), ticks(&marker)),
            (1, 1, 1)
        );
        let seat = armor_stand.get_entity().pos.load();
        assert!((seat.y - boat.get_entity().pos.load().y).abs() < 1.0);

        tick_passengers(boat.as_ref(), &|_: &Entity| false, &server);
        assert_eq!((ticks(&armor_stand), ticks(&marker)), (1, 1));
        Ok(())
    }
}
