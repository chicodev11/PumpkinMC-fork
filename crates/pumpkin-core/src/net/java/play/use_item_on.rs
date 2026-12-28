#[allow(clippy::wildcard_imports)]
use super::*;
use crate::block::entities::end_gateway::EndGatewayBlockEntity;
use crate::item::ItemMetadata;
use crate::item::items::bucket::FilledBucketItem;
use crate::item::registry::should_try_block_placement;
use crate::world::portal::PortalType;
use pumpkin_data::dimension::Dimension;

/// The items other than blocks that vanilla `wasBlockPlacementAttempt` counts as placing one.
fn places_without_block_item(stack: &ItemStack) -> bool {
    let id = stack.item.id;
    id == Item::FLINT_AND_STEEL.id
        || id == Item::FIRE_CHARGE.id
        || (id != Item::POWDER_SNOW_BUCKET.id && FilledBucketItem::ids().contains(&id))
}

/// Vanilla `ServerPlayerGameMode.useItemOn`: a spectator who clicks a portal goes through it.
fn use_portal_as_spectator(
    player: &Player,
    block: &Block,
    world: &Arc<World>,
    server: &Arc<Server>,
    position: &BlockPos,
) {
    let (portal_type, here, there) = if block == &Block::NETHER_PORTAL {
        (
            PortalType::Nether,
            Dimension::THE_NETHER,
            Dimension::OVERWORLD,
        )
    } else if block == &Block::END_PORTAL {
        (PortalType::End, Dimension::THE_END, Dimension::OVERWORLD)
    } else if block == &Block::END_GATEWAY {
        let destination = world.get_block_entity(position).and_then(|block_entity| {
            block_entity
                .as_any()
                .downcast_ref::<EndGatewayBlockEntity>()
                .and_then(|gateway| gateway.get_portal_position(world, *position))
        });
        leave_camera(player);
        if let Some(destination) = destination {
            let entity = player.get_entity();
            EntityBase::teleport(
                player,
                destination,
                Some(entity.yaw.load()),
                Some(entity.pitch.load()),
                world.clone(),
            );
        } else {
            send_cannot_teleport(player);
        }
        return;
    } else {
        return;
    };
    let from_end = portal_type == PortalType::End && world.dimension == here;
    let target = if world.dimension == here { there } else { here };
    // Vanilla `EndPortalBlock.getPortalDestination`: the End's exit leads to the world spawn.
    let target = if from_end {
        server.respawn_world()
    } else {
        server.get_world_from_dimension(&target)
    };
    if Arc::ptr_eq(&target, world) {
        send_cannot_teleport(player);
        return;
    }
    leave_camera(player);
    player
        .get_entity()
        .use_portal_as_spectator(world, target, portal_type, position);
}

fn leave_camera(player: &Player) {
    if player.camera_target_id.load().is_some() {
        player.set_camera_entity_id(player.entity_id());
    }
}

fn send_cannot_teleport(player: &Player) {
    player.send_system_message_raw(
        &TextComponent::translate(translation::java::SPECTATOR_CANNOT_TELEPORT, [])
            .color_named(pumpkin_util::text::color::NamedColor::Red),
        true,
    );
}

impl JavaClient {
    pub fn handle_use_item_on(
        &self,
        player: &Arc<Player>,
        use_item_on: &SUseItemOn,
        server: &Arc<Server>,
    ) -> Result<(), BlockPlacingError> {
        let result = self.handle_use_item_on_inner(player, use_item_on, server);
        // Vanilla handleUseItemOn: after every use within reach, send the clicked block and
        // its neighbour on the clicked face, so a wrong client prediction is undone at once.
        if player.has_client_loaded()
            && !matches!(
                result,
                Err(BlockPlacingError::BlockOutOfReach | BlockPlacingError::InvalidHitLocation)
            )
            && let Ok(face) = BlockDirection::try_from(use_item_on.face.0)
        {
            Self::resend_used_blocks(player, &player.world(), use_item_on.position, face);
        }
        result
    }

    #[allow(clippy::too_many_lines)]
    fn handle_use_item_on_inner(
        &self,
        player: &Arc<Player>,
        use_item_on: &SUseItemOn,
        server: &Arc<Server>,
    ) -> Result<(), BlockPlacingError> {
        if !player.has_client_loaded() {
            return Ok(());
        }
        player.update_last_action_time();
        player.mark_right_click_action();
        self.update_sequence(use_item_on.sequence.0);

        let position = use_item_on.position;
        let cursor_pos = use_item_on.cursor_pos;

        let mut should_try_decrement = false;

        // Vanilla ignores an out-of-reach use silently.
        if !player.can_interact_with_block_at(&position, 1.0) {
            return Err(BlockPlacingError::BlockOutOfReach);
        }

        // Vanilla `handleUseItemOn`: the hit point must lie within 1.0000001 of the block centre
        // on every axis, or the packet is dropped (logged, nothing resent).
        let limit = 1.000_000_1;
        if [cursor_pos.x, cursor_pos.y, cursor_pos.z]
            .iter()
            .any(|c| (f64::from(*c) - 0.5).abs() >= limit)
        {
            return Err(BlockPlacingError::InvalidHitLocation);
        }

        let Ok(face) = BlockDirection::try_from(use_item_on.face.0) else {
            return Err(BlockPlacingError::InvalidBlockFace);
        };

        let Ok(hand) = Hand::from_packet_id(use_item_on.hand.0) else {
            return Err(BlockPlacingError::InvalidHand);
        };

        // Vanilla `handleUseItemOn`: the build limits, spawn protection, and `mayInteract`,
        // which also fails while a teleport is not confirmed.
        {
            let world = player.world();
            let (top, bottom) = (world.get_top_y(), world.get_bottom_y());
            if position.0.y > top {
                player.send_build_limit_message(true, top);
                return Err(BlockPlacingError::BlockOutOfWorld);
            }
            if position.0.y < bottom {
                player.send_build_limit_message(false, bottom);
                return Err(BlockPlacingError::BlockOutOfWorld);
            }
            if world.is_in_spawn_protection(player, &position) {
                player.send_spawn_protection_message(&position);
                return Ok(());
            }
            let awaiting_teleport = player
                .awaiting_teleport
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_some();
            if awaiting_teleport || !world.is_within_border(&position) {
                player.send_build_limit_message(true, top);
                return Ok(());
            }
        }

        if player.gamemode.load() == GameMode::Spectator {
            let entity = &player.get_entity();
            let world = entity.world.load_full();
            let block = world.get_block(&position);

            let event = PlayerInteractEvent::new(
                player,
                InteractAction::RightClickBlock,
                block,
                Some(position),
            )
            .with_hand(hand)
            .with_hit(face, Some(cursor_pos.to_f64()));

            send_cancellable_blocking! {{
                server;
                event;
                'cancelled: {
                    return Ok(());
                }
            }}

            if let Some(factory) = server
                .block_registry
                .get_screen_handler_factory(block, player, &position, server, &world)
            {
                player.open_handled_screen(factory.as_ref(), Some(position));
            } else {
                use_portal_as_spectator(player, block, &world, server, &position);
            }
            return Ok(());
        }

        let inventory = player.inventory();
        let held_item = inventory.held_item();
        let off_hand_item = inventory.off_hand_item();
        let held_item_empty = held_item.is_empty();
        let off_hand_item_empty = off_hand_item.is_empty();

        let mut item = inventory.get_stack_in_hand(hand);
        let before = item.clone();

        let entity = &player.get_entity();
        let world = entity.world.load_full();
        let block = world.get_block(&position);

        let event = PlayerInteractEvent::new(
            player,
            InteractAction::RightClickBlock,
            block,
            Some(position),
        )
        .with_hand(hand)
        .with_hit(face, Some(cursor_pos.to_f64()));

        send_cancellable_blocking! {{
            server;
            event;
            'cancelled: {
                return Ok(());
            }
        }}

        let equipment_slot = if matches!(hand, Hand::Right) {
            EquipmentSlot::MAIN_HAND
        } else {
            EquipmentSlot::OFF_HAND
        };

        let slot_index = if matches!(hand, Hand::Right) {
            inventory.get_selected_slot() as usize
        } else {
            PlayerInventory::OFF_HAND_SLOT
        };

        let sneaking = player.get_entity().is_sneaking();

        // Code based on the java class ServerPlayerInteractionManager
        if !(sneaking && (!held_item_empty || !off_hand_item_empty)) {
            let (result, used_without_item) = Self::call_use_item_on(
                player,
                &position,
                &cursor_pos,
                face,
                &mut item,
                &equipment_slot,
                &world,
                block,
                server,
            );
            if result.consumes_action() {
                if used_without_item {
                    trigger_default_block_use_advancement(player, &position);
                } else {
                    trigger_item_used_on_block_advancement(player, &position, &before);
                }
                trigger_any_block_use_advancement(player, &position, &item);
                sync_used_hand_item(player, hand, slot_index, &before, item);

                if matches!(result, BlockActionResult::SuccessServer) {
                    player.swing_and_reset_attack_strength(hand, true);
                }
                return Ok(());
            }
        }

        // Vanilla `ServerPlayerGameMode.useItemOn`: `PASS` for an empty hand or an item on
        // cooldown (its `use_cooldown` group, else the item id).
        if item.is_empty() {
            return Ok(());
        }
        let cooldown_group = item
            .get_use_cooldown()
            .and_then(|c| c.cooldown_group.clone())
            .unwrap_or_else(|| item.item.registry_key.to_string());
        if player.is_on_cooldown(&cooldown_group) {
            return Ok(());
        }

        // Vanilla `ItemStack.useOn`: an adventure player needs `can_place_on` for the block.
        if !player.may_build() && !Player::can_place_on_in_adventure(&world, &item, &position) {
            return Ok(());
        }

        let item_result = server
            .item_registry
            .use_on_block(&mut item, player, position, face, cursor_pos, block, server);

        if should_try_block_placement(&item_result) {
            // Check if the item is a block, because not every item can be placed :D
            let item_id = item.item.id;
            let block = if item_id == Item::POWDER_SNOW_BUCKET.id {
                Some(&Block::POWDER_SNOW)
            } else {
                Block::from_item_id(item_id)
            };
            if let Some(block) = block {
                should_try_decrement =
                    Self::run_is_block_place(player, block, server, use_item_on, position, face)?;
            }
        }

        // Vanilla `ItemStack.useOn`: the item counts as used when using it on the block worked
        // (placing a block included); blocks that act on the held item count it themselves.
        if item_result.consumes_action() || should_try_decrement {
            player.increment_stat(StatisticCategory::Used, i32::from(before.item.id), 1);
        }

        if should_try_decrement {
            // Decrease block count
            if player.gamemode.load() != GameMode::Creative {
                item.decrement(1);
                // Vanilla `SolidBucketItem.useOn` leaves the empty bucket in the hand.
                if before.item.id == Item::POWDER_SNOW_BUCKET.id {
                    item = ItemStack::new(1, &Item::BUCKET);
                }
            }
        }

        // Vanilla `wasBlockPlacementAttempt`; `place_block` sends the message for blocks.
        if !item_result.consumes_action()
            && !should_try_decrement
            && places_without_block_item(&before)
        {
            if face == BlockDirection::Up && position.0.y >= world.get_top_y() {
                player.send_build_limit_message(true, world.get_top_y());
            } else if face == BlockDirection::Down && position.0.y <= world.get_bottom_y() {
                player.send_build_limit_message(false, world.get_bottom_y());
            }
        }

        if item_result.consumes_action() || !item.are_equal(&before) {
            trigger_item_used_on_block_advancement(player, &position, &before);
        }

        // Vanilla `gameMode.useItemOn(..).consumesAction()`: a placed block counts too.
        if item_result.consumes_action() || should_try_decrement {
            trigger_any_block_use_advancement(player, &position, &item);
        }

        if matches!(item_result, BlockActionResult::SuccessServer) {
            player.swing_and_reset_attack_strength(hand, true);
        }

        sync_used_hand_item(player, hand, slot_index, &before, item);

        Ok(())
    }

    /// Vanilla `handleUseItemOn` ends by sending the clicked block and the one on the clicked
    /// face, undoing what the client predicted there (a placed block) when nothing happened.
    fn resend_used_blocks(
        player: &Player,
        world: &World,
        position: BlockPos,
        face: BlockDirection,
    ) {
        for pos in [position, position.offset(face.to_offset())] {
            let state_id = world.get_block_state_id(&pos);
            player.try_send_client_packet(&CBlockUpdate::new(
                pos,
                VarInt(i32::from(state_id.as_u16())),
            ));
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn call_use_item_on(
        player: &Arc<Player>,
        position: &BlockPos,
        cursor_pos: &Vector3<f32>,
        face: BlockDirection,
        held_item: &mut ItemStack,
        equipment_slot: &EquipmentSlot,
        world: &Arc<World>,
        block: &Block,
        server: &Arc<Server>,
    ) -> (BlockActionResult, bool) {
        let result = server.block_registry.use_with_item(
            block,
            player,
            position,
            &BlockHitResult {
                face: &face,
                cursor_pos,
            },
            held_item,
            equipment_slot,
            server,
            world,
        );

        // The caller triggers `ITEM_USED_ON_BLOCK` for a result that consumes the action, and
        // `DEFAULT_BLOCK_USE` when the empty-hand use (`useWithoutItem`) consumed it.
        if result.consumes_action() {
            return (result, false);
        }

        if matches!(result, BlockActionResult::PassToDefaultBlockAction)
            && equipment_slot == &EquipmentSlot::MAIN_HAND
        {
            let result = server.block_registry.on_use(
                block,
                player,
                position,
                &BlockHitResult {
                    face: &face,
                    cursor_pos,
                },
                server,
                world,
            );

            if result.consumes_action() {
                return (result, true);
            }
        }

        (BlockActionResult::Pass, false)
    }

    fn run_is_block_place(
        player: &Arc<Player>,
        block: &'static Block,
        server: &Arc<Server>,
        use_item_on: &SUseItemOn,
        location: BlockPos,
        face: BlockDirection,
    ) -> Result<bool, BlockPlacingError> {
        match server
            .block_registry
            .place_block(player, block, server, use_item_on, location, face)
        {
            Ok(Some((final_block_pos, new_state))) => {
                player.try_send_client_packet(&CBlockUpdate::new(
                    final_block_pos,
                    VarInt(i32::from(new_state.as_u16())),
                ));
                Ok(true)
            }
            Ok(None) => Ok(false),
            Err(crate::block::registry::BlockPlacingError::InvalidGamemode) => {
                Err(BlockPlacingError::InvalidGamemode)
            }
            Err(crate::block::registry::BlockPlacingError::BlockOutOfWorld) => {
                Err(BlockPlacingError::BlockOutOfWorld)
            }
        }
    }
}

/// Vanilla `AnyBlockInteractionTrigger.trigger`, called by `handleUseItemOn` once
/// `useItemOn` consumed the action: the block state is read again at the position (after the
/// use) and the tool is the live hand stack (air once it was used up).
fn trigger_any_block_use_advancement(player: &Player, position: &BlockPos, item: &ItemStack) {
    player.trigger_advancement(
        crate::entity::player::advancement::trigger::AdvancementTrigger::AnyBlockUse {
            pos: *position,
            item: crate::entity::player::advancement::trigger::TriggerStack(item.clone()),
        },
    );
}

/// Vanilla `DefaultBlockInteractionTrigger`: the same location context as
/// `ITEM_USED_ON_BLOCK`, without a tool.
fn trigger_default_block_use_advancement(player: &Player, position: &BlockPos) {
    player.trigger_advancement(
        crate::entity::player::advancement::trigger::AdvancementTrigger::DefaultBlockUse {
            pos: *position,
        },
    );
}

/// Vanilla `ItemUsedOnLocationTrigger`: the location conditions at the block with the stack
/// as it was before the use.
fn trigger_item_used_on_block_advancement(
    player: &Player,
    position: &BlockPos,
    used_item: &ItemStack,
) {
    player.trigger_advancement(
        crate::entity::player::advancement::trigger::AdvancementTrigger::ItemUsedOnBlock {
            pos: *position,
            item: crate::entity::player::advancement::trigger::TriggerStack(used_item.clone()),
        },
    );
}

fn sync_used_hand_item(
    player: &Player,
    hand: Hand,
    slot_index: usize,
    before: &ItemStack,
    after: ItemStack,
) {
    if after.are_equal(before) {
        return;
    }

    // Broadcast the break entity status before the slot sync; the client
    // needs the old item texture in the slot for break particles.
    if before.is_damageable() && after.is_empty() {
        let slot = if slot_index == player.inventory.get_selected_slot() as usize {
            &EquipmentSlot::MAIN_HAND
        } else {
            &EquipmentSlot::OFF_HAND
        };
        player.increment_stat(StatisticCategory::Broken, i32::from(before.item.id), 1);
        player.world().send_entity_status(
            player.get_entity(),
            equipment_break_status(slot),
            ActorEventID::None,
        );
    }

    player.inventory().set_stack_in_hand(hand, after.clone());
    player.sync_hand_slot(slot_index, after);
}
