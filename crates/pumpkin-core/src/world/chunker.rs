use pumpkin_util::math::vector2::Vector2;
use std::{num::NonZero, sync::Arc};

use pumpkin_protocol::{
    bedrock::client::network_chunk_publisher_update::CNetworkChunkPublisherUpdate,
    java::client::play::CCenterChunk,
};
use pumpkin_world::cylindrical_chunk_iterator::Cylindrical;

use crate::{
    entity::{EntityBase, player::Player},
    net::ClientPlatform,
    world::World,
};

/// The server-side view distance for `player`: Paper `Player.setViewDistance` when set,
/// otherwise the server's (Java: the runtime value MSMP `serversettings/view_distance/set` changes).
pub fn server_view_distance(player: &Player) -> NonZero<u8> {
    let fallback = NonZero::new(2).unwrap_or(NonZero::<u8>::MIN);
    if let Some(own) = NonZero::new(
        player
            .view_distance_override
            .load(std::sync::atomic::Ordering::Relaxed),
    ) {
        return own;
    }
    let Some(server) = player.world().server.upgrade() else {
        return fallback;
    };
    match player.client.as_ref() {
        ClientPlatform::Java(_) => {
            let runtime = server
                .management_hub
                .settings
                .view_distance
                .load(std::sync::atomic::Ordering::Relaxed)
                .clamp(2, 32) as u8;
            NonZero::new(runtime).unwrap_or(fallback)
        }
        ClientPlatform::Bedrock(_) => server.advanced_config.networking.bedrock.view_distance,
    }
}

pub fn get_view_distance(player: &Player) -> NonZero<u8> {
    let fallback = NonZero::new(2).unwrap_or(NonZero::<u8>::MIN);
    let max_view_distance = server_view_distance(player).max(fallback);
    player
        .config
        .load()
        .view_distance
        .clamp(fallback, max_view_distance)
}

// Checks if the target chunk is within Chebyshev distance (L_infinity) of the center chunk.
#[must_use]
#[inline]
pub fn is_within_chebyshev_distance(
    center: Vector2<i32>,
    target: Vector2<i32>,
    distance: i32,
) -> bool {
    (target.x - center.x).abs().max((target.y - center.y).abs()) <= distance
}

/// Holds the chunks around `player` for as long as it generates chunks.
fn update_tickets(
    player: &Player,
    world: &World,
    center: Vector2<i32>,
    view_distance: NonZero<u8>,
) {
    let is_spectator = player.is_spectator();
    let spectators_generate_chunks = world
        .level_info
        .load()
        .game_rules
        .spectators_generate_chunks;

    let new_view_level = (!is_spectator || spectators_generate_chunks).then(|| {
        pumpkin_world::chunk_system::ChunkLoading::get_level_from_view_distance(
            u8::from(view_distance) + 1,
        )
    });

    let new_sim_level = (!is_spectator || spectators_generate_chunks).then(|| {
        let sim_dist = world
            .server
            .upgrade()
            .map_or(16, |server| server.simulation_distance());
        pumpkin_world::chunk_system::ChunkLoading::get_level_from_simulation_distance(sim_dist)
    });

    let new_tickets = (center, new_view_level, new_sim_level);
    let mut held_tickets = player
        .held_chunk_tickets
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *held_tickets == Some(new_tickets) {
        return;
    }
    {
        let mut lock = world
            .level
            .chunk_loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(view) = new_view_level {
            lock.add_ticket(center, view);
        }
        if let Some(sim) = new_sim_level {
            lock.add_ticket(center, sim);
        }

        if let Some((held_center, held_view, held_sim)) = held_tickets.replace(new_tickets) {
            if let Some(view) = held_view {
                lock.remove_ticket(held_center, view);
            }
            if let Some(sim) = held_sim {
                lock.remove_ticket(held_center, sim);
            }
        }
        lock.send_change();
    };
}

#[allow(clippy::too_many_lines)]
pub fn update_position(player: &Arc<Player>) {
    let entity = &player.get_entity();
    let new_chunk_center = entity.chunk_pos.load();
    let old_cylindrical = player.watched_section.load();

    // Vanilla `ChunkMap.move` -> re-pair on every move, not only on a view change.
    let world = player.world();
    world.entity_tracker.update_player_position(player, &world);

    // This does break when a new player spawns
    // if old_cylindrical.center == new_chunk_center {
    //     return;
    // }

    let view_distance = get_view_distance(player);
    let new_cylindrical = Cylindrical::new(new_chunk_center, view_distance);

    if old_cylindrical == new_cylindrical {
        // Vanilla `ChunkMap.move`: becoming a spectator, or no longer being one, moves the tickets
        // even without a step.
        update_tickets(player, &world, new_chunk_center, view_distance);
        return;
    }

    match player.client.as_ref() {
        ClientPlatform::Java(java_client) => {
            java_client.try_send_packet(&CCenterChunk {
                chunk_x: new_chunk_center.x.into(),
                chunk_z: new_chunk_center.y.into(),
            });
        }
        ClientPlatform::Bedrock(bedrock_client) => {
            if let Ok(data) = bedrock_client.serialize_packet(&CNetworkChunkPublisherUpdate::new(
                player.get_entity().block_pos.load(),
                u32::from(view_distance.get()) * 16,
            )) {
                bedrock_client.try_enqueue_packet(data);
            }
        }
    }
    let (loading_iter, unloading_iter) =
        Cylindrical::changed_chunks(old_cylindrical, new_cylindrical);
    let loading_chunks: Vec<_> = loading_iter.collect();
    let unloading_chunks: Vec<_> = unloading_iter.collect();

    // The old tickets go below, and the chunk system drops a chunk that is not dirty without
    // saving it, so write the live block entities back first.
    for pos in &unloading_chunks {
        world.save_block_entities(*pos);
    }

    update_tickets(player, &world, new_chunk_center, view_distance);
    let unloaded: Vec<_> = {
        let mut sender = player
            .chunk_sender
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let unloaded = unloading_chunks
            .iter()
            .filter(|pos| sender.unload_chunk(&player.client, **pos))
            .copied()
            .collect();
        for pos in &loading_chunks {
            sender.enqueue_chunk(*pos);
        }
        unloaded
    };
    // Paper `PlayerChunkUnloadEvent`
    for pos in unloaded {
        player.plugin_event(|player| {
            crate::plugin::api::events::player::player_chunk_unload::PlayerChunkUnloadEvent {
                player,
                chunk_x: pos.x,
                chunk_z: pos.y,
            }
        });
    }
    player.watched_section.store(new_cylindrical);

    // Make sure the watched section and the chunk watcher updates are async atomic. We want to
    // ensure what we unload when the player disconnects is correct.
    if !loading_chunks.is_empty() || !unloading_chunks.is_empty() {
        let level = world.level.clone();
        let world_clone = world.clone();
        let loading_chunks_clone = loading_chunks.clone();
        let unloading_chunks_clone = unloading_chunks;

        if let Some(server) = world.server.upgrade() {
            server.spawn_task(async move {
                level.mark_chunks_as_newly_watched(&loading_chunks_clone);
                let chunks_to_clean = level.mark_chunks_as_not_watched(&unloading_chunks_clone);

                if !chunks_to_clean.is_empty() {
                    world_clone
                        .remove_entities_in_chunks(&chunks_to_clean)
                        .await;
                    world_clone.level.clean_entity_chunks(&chunks_to_clean);
                }
            });
        }
    }

    if !loading_chunks.is_empty() {
        world.spawn_world_entity_chunks(player.clone(), loading_chunks);
    }
}
