use std::sync::Arc;

use pumpkin_data::Block;
use pumpkin_data::block_properties::HorizontalAxis;
use pumpkin_data::dimension::Dimension;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::BlockFlags;

use super::World;

pub mod end;
pub mod nether;
pub mod poi;

pub use nether::{NetherPortal, PortalSearchResult};
pub use poi::PortalPoiStorage;

#[derive(Clone)]
pub struct SourcePortalInfo {
    pub lower_corner: BlockPos,
    pub axis: HorizontalAxis,
    pub width: u32,
    pub height: u32,
}

impl From<&PortalSearchResult> for SourcePortalInfo {
    fn from(result: &PortalSearchResult) -> Self {
        Self {
            lower_corner: result.lower_corner,
            axis: result.axis,
            width: result.width,
            height: result.height,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PortalType {
    Nether,
    End,
}

impl PortalType {
    pub fn get_portal_transition_time(
        &self,
        current_world: &World,
        entity: &dyn crate::entity::EntityBase,
    ) -> u32 {
        match self {
            Self::End => 0,
            Self::Nether => {
                let entity_type = entity.get_entity().entity_type;
                let level_info = current_world.level_info.load();
                match entity_type.id {
                    id if id == pumpkin_data::entity::EntityType::PLAYER.id => (current_world
                        .get_player_by_id(entity.get_entity().entity_id))
                    .map_or(80, |player| {
                        // Creative and spectator mode are invulnerable
                        if player
                            .abilities
                            .lock()
                            .is_ok_and(|abilities| abilities.invulnerable)
                        {
                            level_info.game_rules.players_nether_portal_creative_delay as u32
                        } else {
                            level_info.game_rules.players_nether_portal_default_delay as u32
                        }
                    }),
                    _ => 0,
                }
            }
        }
    }

    #[expect(clippy::too_many_lines)]
    pub async fn get_portal_destination(
        &self,
        current_level: &World,
        dest_world: Arc<World>,
        caller: &dyn crate::entity::EntityBase,
        source_portal: Option<&SourcePortalInfo>,
    ) -> Option<TeleportTransition> {
        match self {
            Self::End => {
                let is_end_portal = dest_world.dimension == Dimension::THE_END
                    || current_level.dimension == Dimension::THE_END;

                if is_end_portal {
                    if dest_world.dimension == Dimension::THE_END {
                        // Entering the End: spawn on the obsidian platform at (100, 49, 0) for players, or (100, 50, 0) for other entities
                        let is_player = caller
                            .get_living_entity()
                            .is_some_and(crate::entity::living::LivingEntity::is_player);
                        let y = if is_player { 49.0 } else { 50.0 };

                        let platform_pos = BlockPos::new(100, 49, 0);

                        // Ensure chunks covering the platform are loaded/generated
                        let center_chunk =
                            Vector2::new(platform_pos.0.x >> 4, platform_pos.0.z >> 4);
                        dest_world
                            .level
                            .get_or_fetch_chunk(center_chunk, |_| ())
                            .await;

                        // `EndPlatformFeature.createEndPlatform`: only what differs is replaced,
                        // with its drops.
                        if !caller.is_spectator() {
                            for dz in -2..=2 {
                                for dx in -2..=2 {
                                    for dy in -1..3 {
                                        let block = if dy == -1 {
                                            &Block::OBSIDIAN
                                        } else {
                                            &Block::AIR
                                        };
                                        let target_pos = BlockPos::new(
                                            platform_pos.0.x + dx,
                                            platform_pos.0.y + dy,
                                            platform_pos.0.z + dz,
                                        );
                                        if dest_world.get_block(&target_pos) == block {
                                            continue;
                                        }
                                        dest_world.break_block(
                                            &target_pos,
                                            None,
                                            BlockFlags::NOTIFY_ALL,
                                        );
                                        dest_world.set_block_state(
                                            &target_pos,
                                            block.default_state.id,
                                            BlockFlags::NOTIFY_ALL,
                                        );
                                    }
                                }
                            }
                        }

                        Some(TeleportTransition {
                            new_world: dest_world,
                            position: Vector3::new(100.5f64, y, 0.5f64),
                            yaw: Some(90.0f32),
                            pitch: None,
                        })
                    } else {
                        // Leaving the End through the exit portal: a player goes where they
                        // would respawn, anything else to the world spawn.
                        let (spawn, spawn_yaw, spawn_pitch) = {
                            let info = dest_world.level_info.load();
                            (
                                BlockPos::new(info.spawn_x, info.spawn_y, info.spawn_z),
                                info.spawn_yaw,
                                info.spawn_pitch,
                            )
                        };
                        let entity = caller.get_entity();
                        if let Some(player) = current_level.get_player_by_id(entity.entity_id) {
                            // Java players saw the credits before (`EndPortalBlock.entityInside`).
                            if let crate::net::ClientPlatform::Bedrock(client) =
                                player.client.as_ref()
                                && !player
                                    .seen_credits
                                    .swap(true, std::sync::atomic::Ordering::Relaxed)
                                && let Ok(data) = client.serialize_packet(
                                    &pumpkin_protocol::bedrock::client::CShowCredits {
                                        player_runtime_id: (entity.entity_id as u64).into(),
                                        credits_state: 0.into(),
                                    },
                                )
                            {
                                client.try_enqueue_packet(data);
                            }
                            if let Some(respawn) = player.calculate_respawn_point(false).await {
                                let new_world = dest_world.server.upgrade().map_or_else(
                                    || dest_world.clone(),
                                    |server| server.get_world_from_dimension(&respawn.dimension),
                                );
                                return Some(TeleportTransition {
                                    new_world,
                                    position: respawn.position,
                                    yaw: Some(respawn.yaw),
                                    pitch: Some(respawn.pitch),
                                });
                            }
                            let position =
                                crate::world::spawn_finder::find_player_spawn(&dest_world, spawn)
                                    .await;
                            return Some(TeleportTransition {
                                new_world: dest_world,
                                position,
                                yaw: Some(spawn_yaw),
                                pitch: Some(spawn_pitch),
                            });
                        }
                        let position =
                            crate::world::spawn_finder::entity_spawn_position(&dest_world, spawn)
                                .await;
                        Some(TeleportTransition {
                            new_world: dest_world,
                            position,
                            yaw: Some(entity.yaw.load() + spawn_yaw),
                            pitch: Some(entity.pitch.load() + spawn_pitch),
                        })
                    }
                } else {
                    None
                }
            }
            Self::Nether => {
                let pos = caller.get_entity().pos.load();
                let current_yaw = caller.get_entity().yaw.load();
                let dimensions = caller.get_entity().entity_dimension.load();
                let scale_factor_new = dest_world.dimension.coordinate_scale;
                let scale_factor_current = current_level.dimension.coordinate_scale;

                let teleportation_scale = scale_factor_current / scale_factor_new;
                let (clamped_x, clamped_z) = {
                    let worldborder = dest_world
                        .worldborder
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let (x, z) = worldborder
                        .clamp_to_bound(pos.x * teleportation_scale, pos.z * teleportation_scale);
                    (x.floor() as i32, z.floor() as i32)
                };

                let approximate_exit_pos =
                    BlockPos::new(clamped_x, pos.y.floor() as i32, clamped_z);
                let source_portal_axis = source_portal.map_or(HorizontalAxis::X, |p| p.axis);

                let mut exit_portal =
                    NetherPortal::search_for_portal(&dest_world, approximate_exit_pos).await;

                if exit_portal.is_none() {
                    // Vanilla `getExitPortal`: a spectator never creates a portal.
                    if caller.is_spectator() {
                        return None;
                    }
                    // The search radius of 16 and the two blocks a frame reaches past it.
                    let chunks_around = |center: i32| (center - 18) >> 4..=(center + 18) >> 4;
                    for chunk_x in chunks_around(approximate_exit_pos.0.x) {
                        for chunk_z in chunks_around(approximate_exit_pos.0.z) {
                            let chunk_pos = Vector2::new(chunk_x, chunk_z);
                            dest_world.level.get_or_fetch_chunk(chunk_pos, |_| ()).await;
                        }
                    }

                    if let Some((build_pos, axis, is_fallback)) = NetherPortal::find_safe_location(
                        &dest_world,
                        approximate_exit_pos,
                        source_portal_axis,
                    ) {
                        NetherPortal::build_portal_frame(&dest_world, build_pos, axis, is_fallback);
                        exit_portal = Some(PortalSearchResult {
                            lower_corner: build_pos,
                            axis,
                            width: 2,
                            height: 3,
                        });
                    }
                }

                // Vanilla: no exit portal and no room to create one means no teleport.
                let exit_portal = exit_portal?;
                let relative_offset = source_portal.map_or_else(
                    || Vector3::new(0.5, 0.0, 0.0),
                    |source| {
                        let source_result = PortalSearchResult {
                            lower_corner: source.lower_corner,
                            axis: source.axis,
                            width: source.width,
                            height: source.height,
                        };
                        source_result.entity_pos_in_portal(pos, &dimensions)
                    },
                );
                let target_pos = exit_portal.calculate_exit_position(relative_offset, &dimensions);
                let position = PortalSearchResult::find_collision_free_position(
                    &dest_world,
                    target_pos,
                    caller,
                    &dimensions,
                );
                let yaw = exit_portal.calculate_teleport_yaw(current_yaw, Some(source_portal_axis));

                Some(TeleportTransition {
                    new_world: dest_world,
                    position,
                    yaw: Some(yaw),
                    pitch: None,
                })
            }
        }
    }
}

pub struct TeleportTransition {
    pub new_world: Arc<World>,
    pub position: Vector3<f64>,
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
}

pub struct PortalProcessor {
    pub portal_type: PortalType,
    pub entry_position: BlockPos,
    pub portal_time: u32,
    pub inside_portal_this_tick: bool,
    pub destination_world: Arc<World>,
    pub source_portal: Option<SourcePortalInfo>,
}

impl PortalProcessor {
    pub const fn new(
        portal_type: PortalType,
        entry_position: BlockPos,
        destination_world: Arc<World>,
    ) -> Self {
        Self {
            portal_type,
            entry_position,
            portal_time: 0,
            inside_portal_this_tick: true,
            destination_world,
            source_portal: None,
        }
    }

    pub const fn set_source_portal(&mut self, info: SourcePortalInfo) {
        self.source_portal = Some(info);
    }

    pub fn process_portal_teleportation(
        &mut self,
        current_world: &World,
        entity: &dyn crate::entity::EntityBase,
        allowed_to_teleport: bool,
    ) -> bool {
        if self.inside_portal_this_tick {
            self.inside_portal_this_tick = false;
            if allowed_to_teleport {
                // Vanilla `portalTime++ >= transitionTime` compares the old value.
                let transition_time = self
                    .portal_type
                    .get_portal_transition_time(current_world, entity);
                let ready = self.portal_time >= transition_time;
                self.portal_time += 1;
                ready
            } else {
                false
            }
        } else {
            self.decay_tick();
            false
        }
    }

    pub const fn decay_tick(&mut self) {
        self.portal_time = self.portal_time.saturating_sub(4);
    }

    #[must_use]
    pub const fn has_expired(&self) -> bool {
        self.portal_time == 0
    }
}
