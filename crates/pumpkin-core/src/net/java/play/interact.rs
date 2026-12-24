#[allow(clippy::wildcard_imports)]
use super::*;
use crate::block::registry::SwingSource;
use pumpkin_util::version::JavaMinecraftVersion;

/// Vanilla `Player.interactOn` for a spectator: only an entity with a menu reacts.
fn open_menu_as_spectator(player: &Arc<Player>, target: &Arc<dyn EntityBase>) {
    use pumpkin_data::entity::EntityType;
    if let Some(boat) = target
        .cast_any()
        .downcast_ref::<crate::entity::vehicle::boat::BoatEntity>()
    {
        boat.open_custom_inventory_screen(player);
    } else if [&EntityType::CHEST_MINECART, &EntityType::HOPPER_MINECART]
        .contains(&target.get_entity().entity_type)
    {
        target.interact(player, &mut ItemStack::EMPTY.clone());
    }
}

impl JavaClient {
    #[expect(clippy::too_many_lines)]
    pub fn handle_interact(
        &self,
        player: &Arc<Player>,
        interact: &SInteract,
        server: &Arc<Server>,
    ) {
        if !player.has_client_loaded() {
            return;
        }
        player.update_last_action_time();
        player.mark_right_click_action();
        let entity_id = interact.entity_id;

        let sneaking = interact.sneaking;
        let player_entity = &player.get_entity();
        if player_entity.is_sneaking() != sneaking {
            player_entity.set_sneaking(sneaking);
        }
        let Ok(action) = ActionType::try_from(interact.r#type.0) else {
            self.try_kick(&TextComponent::text("Invalid action type"));
            return;
        };

        // Resolve the target entity for the event
        let world = player_entity.world.load_full();
        let player_target = world.get_player_by_id(entity_id.0);
        let target: Option<Arc<dyn EntityBase>> = player_target
            .as_ref()
            .map(|p| Arc::clone(p) as Arc<dyn EntityBase>)
            .or_else(|| world.get_entity_by_id(entity_id.0));

        if let Some(target) = target {
            // Vanilla isWithinEntityInteractionRange(box, 3.0)
            if !world.is_within_border(&target.get_entity().block_pos.load())
                || !player.can_interact_with_entity(target.as_ref(), 3.0)
            {
                return;
            }
            if player.gamemode.load() == GameMode::Spectator {
                // Clients since 26.1 have a packet of their own to look through an entity.
                if self.version.load() < JavaMinecraftVersion::V_26_1 {
                    player.set_camera_entity_id(entity_id.0);
                } else {
                    open_menu_as_spectator(player, &target);
                }
                return;
            }
            send_cancellable_blocking! {{
                server;
                PlayerInteractEntityEvent::new(
                    player,
                    Arc::clone(&target),
                    action,
                    interact.target_position,
                    sneaking,
                );

                'after: {
                    // A collider is only a box: the plugin handles the click.
                    if event.collider.is_some() {
                        return;
                    }
                    match event.action {
                        ActionType::Attack => {
                            if entity_id.0 == player.entity_id() {
                                self.try_kick(&TextComponent::translate_cross(translation::java::MULTIPLAYER_DISCONNECT_INVALID_ENTITY_ATTACKED, translation::java::MULTIPLAYER_DISCONNECT_INVALID_ENTITY_ATTACKED, []));
                                return;
                            }

                            if let Some(player_victim) = &player_target {
                                let config = &server.advanced_config.pvp;
                                if !config.enabled {
                                    return;
                                }
                                if player_victim.living_entity.health.load() <= 0.0 {
                                    return;
                                }
                                if config.protect_creative
                                    && player_victim.gamemode.load() == GameMode::Creative
                                {
                                    world
                                        .play_sound(
                                            Sound::EntityPlayerAttackNodamage,
                                            SoundCategory::Players,
                                            &player_victim.position(),
                                        )
                                        ;
                                    return;
                                }
                            }
                            player.attack(&event.target);
                        }
                        ActionType::Interact | ActionType::InteractAt => {
                            if event.action == ActionType::InteractAt
                                && let Some(pos) = interact.target_position
                            {
                                let mut at_event = crate::plugin::api::events::player::player_interact_at_entity::PlayerInteractAtEntityEvent::new(
                                    player.clone(),
                                    entity_id.0,
                                    pos.x,
                                    pos.y,
                                    pos.z,
                                    u8::from(interact.hand.map_or(0, |h| h.0) != 0),
                                );
                                server.plugin_manager.fire_blocking(server, &mut at_event);
                                if at_event.cancelled {
                                    return;
                                }
                            }
                            let packet_hand = interact.hand.map_or(0, |hand| hand.0);
                            let Ok(hand) = pumpkin_util::Hand::from_packet_id(packet_hand) else {
                                return;
                            };
                            let mut stack = player.inventory().get_stack_in_hand(hand);
                            // Vanilla `Player.interactOn`
                            if player.is_stack_on_cooldown(&stack) {
                                return;
                            }
                            let before = stack.clone();
                            player.interaction_without_item.store(false, std::sync::atomic::Ordering::Relaxed);
                            player.interaction_swing.store(SwingSource::Predicted);
                            let native_interaction = interact
                                .target_position
                                .and_then(|location| {
                                    event.target.interact_at_location(player, &mut stack, hand, location)
                                })
                                .or_else(|| event.target.interact_with_hand(player, &mut stack, hand));
                            let interacted = native_interaction
                                .unwrap_or_else(|| event.target.interact(player, &mut stack));
                            let item_id = before.item.id;
                            if !interacted {
                                server
                                    .item_registry
                                    .use_on_entity(&mut stack, player, event.target.clone());
                                // Vanilla `Player.interactOn`: an item that did something to
                                // the entity is felt.
                                if !stack.are_equal(&before) {
                                    world.emit_game_event_with_context(
                                        pumpkin_data::game_event::GameEvent::EntityInteract.name(),
                                        event.target.get_entity().pos.load(),
                                        &crate::world::game_event::GameEventContext {
                                            source_entity: Some(player.as_ref()),
                                        },
                                    );
                                }
                            }
                            if interacted || !stack.are_equal(&before) {
                                use crate::entity::player::advancement::trigger::{
                                    AdvancementTrigger, EntityRef, TriggerStack,
                                };
                                // `success.wasItemInteraction() ? usedItemStack : EMPTY`
                                let awarded = if player
                                    .interaction_without_item
                                    .swap(false, std::sync::atomic::Ordering::Relaxed)
                                {
                                    pumpkin_data::item_stack::ItemStack::EMPTY.clone()
                                } else {
                                    before.clone()
                                };
                                player.trigger_advancement(
                                    AdvancementTrigger::PlayerInteractedWithEntity {
                                        entity: EntityRef(event.target.clone()),
                                        item: TriggerStack(awarded),
                                    },
                                );
                            }
                            if native_interaction.is_none() && !stack.are_equal(&before) {
                                player.increment_stat(StatisticCategory::Used, item_id as i32, 1);
                                if before.is_damageable() && stack.is_empty() {
                                    player.increment_stat(
                                        StatisticCategory::Broken,
                                        item_id as i32,
                                        1,
                                    );
                                    player.world().send_entity_status(
                                        player.get_entity(),
                                        crate::entity::equipment_break_status(
                                            &crate::entity::hand_equipment_slot(hand),
                                        ),
                                        ActorEventID::None,
                                    );
                                }
                            }
                            let used = interacted || !stack.are_equal(&before);
                            player.inventory().set_stack_in_hand(hand, stack);
                            if used {
                                player.swing_after_use(
                                    hand,
                                    &before,
                                    player.interaction_swing.load(),
                                );
                            }
                        }
                    }
                }
            }}
        } else {
            // Entity not found
            // Paper `PlayerUseUnknownEntityEvent` (fake entities a plugin showed the player)
            player.plugin_event(|player| {
                crate::plugin::api::events::player::player_use_unknown_entity::PlayerUseUnknownEntityEvent {
                    player,
                    entity_id: entity_id.0,
                    attack: action == ActionType::Attack,
                    hand: if interact.hand.map_or(0, |hand| hand.0) == 0 {
                        "HAND"
                    } else {
                        "OFF_HAND"
                    }
                    .to_string(),
                    clicked_position: interact.target_position,
                }
            });
            send_cancellable_blocking! {{
                server;
                PlayerInteractUnknownEntityEvent::new(player, entity_id.0, action);

                'after: {
                    // Vanilla ignores an unknown entity (it may have died this tick).
                    if event.action == ActionType::Attack {
                        debug!(
                            "Player id {} attacked entity id {}, which was not found.",
                            player.entity_id(),
                            event.entity_id
                        );
                    }
                }
            }}
        }
    }
}
