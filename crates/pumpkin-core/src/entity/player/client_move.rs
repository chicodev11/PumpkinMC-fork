use std::sync::Arc;
use std::sync::atomic::Ordering;

use pumpkin_data::translation;
use pumpkin_protocol::bedrock::client::CMovePlayer;
use pumpkin_protocol::java::client::play::CPlayerPosition;
use pumpkin_protocol::java::server::play::SPlayerInput;
use pumpkin_util::GameMode;
use pumpkin_util::math::{vector3::Vector3, wrap_degrees};
use pumpkin_util::text::TextComponent;

use crate::entity::EntityBase;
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
    /// `clientIsFloating` / `aboveGroundTickCount`
    client_is_floating: bool,
    above_ground_ticks: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientMoveOutcome {
    Applied,
    Rejected,
    Ignored,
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
        if !self.has_client_loaded() {
            return ClientMoveOutcome::Ignored;
        }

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

        // Vanilla `absSnapRotationTo` while awaiting a teleport: look only.
        if self
            .awaiting_teleport
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
        {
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

        // Vanilla handlePlayerPositionChange ignores every move from a sleeping player and only
        // teleports it back when it is more than one block off.
        if self.sleeping_since.load().is_some()
            && let Some(pos) = target
        {
            if (pos - last_pos).length_squared() > 1.0 {
                self.reject_client_move();
            }
            return ClientMoveOutcome::Rejected;
        }

        if let Some(pos) = target
            && self.refuse_client_move(server, last_pos, pos, requested)
        {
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

        // Vanilla runs `player.move` with the client's delta first, which casts the fall
        // resetting ray along it.
        if pos_changed {
            entity.reset_fall_distance_through_move(self, last_pos, delta);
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
        self.update_client_floating(server, last_pos, pos, was_on_ground);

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
        let collided = entity.adjust_movement_for_collisions(pos - last_pos, self);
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
        if !entity.no_physics.load(Ordering::Relaxed)
            && !sleeping
            && ((moved_wrongly && world.no_collision(self, old_box))
                || self.is_colliding_with_anything_new(&world, old_box, pos - last_pos))
        {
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

    /// Vanilla `isEntityCollidingWithAnythingNew`: the box at the new position hits a shape the
    /// old box was not already inside.
    fn is_colliding_with_anything_new(
        &self,
        world: &crate::world::World,
        old_box: pumpkin_util::math::boundingbox::BoundingBox,
        delta: Vector3<f64>,
    ) -> bool {
        let new_box = old_box.shift(delta).contract_all(1.0E-5);
        let old_box = old_box.contract_all(1.0E-5);
        let (shapes, _) = world.get_block_collisions(new_box, self);
        shapes.iter().any(|shape| !shape.intersects(&old_box))
    }

    /// Vanilla `clientIsFloating` after a taken move: rising or level, nothing below, no
    /// blocks around and nothing that lets the player fly.
    fn update_client_floating(
        &self,
        server: &Server,
        last_pos: Vector3<f64>,
        pos: Vector3<f64>,
        was_on_ground: bool,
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
            && !was_on_ground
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
            && self.no_blocks_around();
        self.move_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .client_is_floating = floating;
    }

    /// Vanilla `noBlocksAround`: only air in the box grown by 1/16 and 0.55 down.
    fn no_blocks_around(&self) -> bool {
        let entity = self.get_entity();
        let area = entity
            .bounding_box
            .load()
            .expand_all(0.0625)
            .expand_towards(0.0, -0.55, 0.0);
        let world = self.world();
        let min = pumpkin_util::math::position::BlockPos::floored_v(area.min);
        let max = pumpkin_util::math::position::BlockPos::floored_v(area.max);
        pumpkin_util::math::position::BlockPos::iterate(min, max)
            .all(|pos| world.get_block_state(&pos).is_air())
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
        let max_ticks = {
            let gravity = self
                .living_entity
                .get_attribute_value(&pumpkin_data::attributes::Attributes::GRAVITY);
            if gravity < 1.0E-5 {
                i32::MAX
            } else {
                #[allow(clippy::cast_possible_truncation)]
                let ticks = (80.0 * (0.08 / gravity).max(1.0)).ceil() as i32;
                ticks
            }
        };
        let mut check = self
            .move_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        check.first_good = Some(entity.pos.load());
        check.known = check.received;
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
                self.client.try_kick(
                    DisconnectReason::Kicked,
                    &TextComponent::translate_cross(
                        translation::java::MULTIPLAYER_DISCONNECT_FLYING,
                        translation::java::MULTIPLAYER_DISCONNECT_FLYING,
                        [],
                    ),
                );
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
