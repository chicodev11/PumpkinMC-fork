use std::sync::{Arc, Mutex};

use crate::block::entities::hanging_sign::HangingSignBlockEntity;
use crate::block::entities::sign::{SIGN_EDIT_RANGE_BUFFER, SignBlockEntity, SignEntityRef, Text};
use crate::command::CommandSender;
use crate::command::context::command_source::CommandSource;
use bytes::Bytes;
use pumpkin_data::Block;
use pumpkin_data::BlockDirection;
use pumpkin_data::BlockId;
use pumpkin_data::BlockStateId;
use pumpkin_data::FacingExt;
use pumpkin_data::HorizontalFacingExt;
use pumpkin_data::Property;
use pumpkin_data::block_properties::{Axis, Facing};
use pumpkin_data::fluid::Fluid;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::translation;
use pumpkin_inventory::screen_handler::InventoryPlayer;
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_nbt::serializer::{NbtWriteHelper, NbtWriteHelperJava};
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::IdOr;
use pumpkin_protocol::java::client::dialog::DialogNBT;
use pumpkin_protocol::java::client::dialog_codec::validate_dialog;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::click::{ClickEvent, ClickPayload};
use pumpkin_util::text::color::NamedColor;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockAccessor;
use tracing::debug;
use uuid::Uuid;

use crate::block::BlockBehaviour;
use crate::block::CanPlaceAtArgs;
use crate::block::GetStateForNeighborUpdateArgs;
use crate::block::NormalUseArgs;
use crate::block::OnPlaceArgs;
use crate::block::OnStateReplacedArgs;
use crate::block::PlacedArgs;
use crate::block::PlayerPlacedArgs;
use crate::block::UseWithItemArgs;
use crate::block::registry::BlockActionResult;
use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::item::items::dye::DyeItem;
use crate::item::items::glowing_ink_sac::GlowingInkSacItem;
use crate::item::items::honeycomb::HoneyCombItem;
use crate::item::items::ink_sac::InkSacItem;
use crate::world::World;
use pumpkin_protocol::java::client::play::{COpenSignEditor, CPlayShowDialog};

#[pumpkin_block_from_tag("minecraft:all_signs")]
pub struct SignBlock;

/// The four kinds of sign block, each with its own support in vanilla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SignKind {
    Standing,
    Wall,
    CeilingHanging,
    WallHanging,
}

impl SignKind {
    fn of(block: &Block) -> Self {
        if block.has_tag(&tag::Block::MINECRAFT_WALL_HANGING_SIGNS) {
            Self::WallHanging
        } else if block.has_tag(&tag::Block::MINECRAFT_CEILING_HANGING_SIGNS) {
            Self::CeilingHanging
        } else if block.has_tag(&tag::Block::MINECRAFT_WALL_SIGNS) {
            Self::Wall
        } else {
            Self::Standing
        }
    }

    const fn is_hanging(self) -> bool {
        matches!(self, Self::CeilingHanging | Self::WallHanging)
    }

    /// Vanilla `canSurvive` of the four sign blocks. A hanging sign on a wall never falls: its
    /// support only matters when it is placed.
    fn can_survive(
        self,
        accessor: &dyn BlockAccessor,
        position: &BlockPos,
        facing: Option<BlockDirection>,
    ) -> bool {
        match self {
            Self::Standing => accessor.get_block_state(&position.down()).is_solid(),
            Self::Wall => facing.is_some_and(|facing| {
                accessor
                    .get_block_state(&position.offset(facing.opposite().to_offset()))
                    .is_solid()
            }),
            Self::CeilingHanging => {
                let above = position.up();
                // The shape of a hanging sign reaches the centre of the block below it.
                accessor
                    .get_block(&above)
                    .has_tag(&tag::Block::MINECRAFT_ALL_HANGING_SIGNS)
                    || accessor.is_face_sturdy_center(&above, BlockDirection::Down)
            }
            Self::WallHanging => true,
        }
    }
}

/// Placement state of a sign block.
struct SignPlacement {
    block_id: BlockId,
    facing: Option<Facing>,
    rotation: Option<u8>,
    attached: bool,
    waterlogged: bool,
}

impl SignBlock {
    /// Vanilla `getStateForPlacement` of the two wall blocks: the facing opposite the first
    /// horizontal nearest looking direction that fits.
    fn wall_facing(args: &OnPlaceArgs<'_>, kind: SignKind) -> Option<BlockDirection> {
        args.nearest_looking_directions()
            .into_iter()
            .map(|direction| direction.to_block_direction())
            .filter(BlockDirection::is_horizontal)
            // A hanging sign can't hang off the face that was clicked, only beside it.
            .filter(|direction| {
                kind != SignKind::WallHanging || direction.to_axis() != args.direction.to_axis()
            })
            .map(|direction| direction.opposite())
            .find(|&facing| {
                if kind == SignKind::WallHanging {
                    Self::wall_hanging_can_place(args.world, args.position, facing)
                } else {
                    kind.can_survive(args.world, args.position, Some(facing))
                }
            })
    }

    /// Vanilla `WallHangingSignBlock.canPlace`.
    fn wall_hanging_can_place(
        world: &dyn BlockAccessor,
        pos: &BlockPos,
        facing: BlockDirection,
    ) -> bool {
        let cw = facing.rotate_clockwise();
        let ccw = facing.rotate_counter_clockwise();
        Self::wall_hanging_can_attach_to(world, facing, &pos.offset(cw.to_offset()), ccw)
            || Self::wall_hanging_can_attach_to(world, facing, &pos.offset(ccw.to_offset()), cw)
    }

    /// Vanilla `WallHangingSignBlock.canAttachTo`.
    fn wall_hanging_can_attach_to(
        world: &dyn BlockAccessor,
        facing: BlockDirection,
        pos: &BlockPos,
        face: BlockDirection,
    ) -> bool {
        let (block, state) = world.get_block_and_state(pos);
        if block.has_tag(&tag::Block::MINECRAFT_WALL_HANGING_SIGNS) {
            return sign_facing(block, state.id).is_some_and(|d| d.to_axis() == facing.to_axis());
        }
        world.is_face_sturdy(pos, face)
    }

    /// Vanilla `CeilingHangingSignBlock.getStateForPlacement`: rotation and `attached`.
    fn ceiling_orientation(args: &OnPlaceArgs<'_>) -> (u8, bool) {
        let entity = args.player.get_entity();
        let sneaking = entity.is_sneaking();
        let above_pos = args.position.up();
        let (above, above_state) = args.world.get_block_and_state(&above_pos);
        let direction = entity.get_horizontal_facing().to_block_direction();
        // Below another hanging sign on the same axis the chains run straight on.
        let runs_straight_on = above.has_tag(&tag::Block::MINECRAFT_ALL_HANGING_SIGNS)
            && sign_axis(above, above_state.id) == Some(direction.to_axis());
        let attached = sneaking
            || (!runs_straight_on && !args.world.is_face_sturdy(&above_pos, BlockDirection::Down));
        let rotation = if attached {
            entity.get_flipped_rotation_16()
        } else {
            match direction {
                BlockDirection::North => 0,
                BlockDirection::East => 4,
                BlockDirection::West => 12,
                _ => 8,
            }
        };
        (rotation, attached)
    }

    /// Vanilla `StandingAndWallBlockItem.getPlacementState`: walks the nearest looking
    /// directions; the one the item is attached to (up for hanging signs, down for the others)
    /// picks the free block, a horizontal one the wall block, the opposite one nothing.
    fn placement(args: &OnPlaceArgs<'_>) -> Option<SignPlacement> {
        let (free, wall, attached_to) = if SignKind::of(args.block).is_hanging() {
            (
                SignKind::CeilingHanging,
                SignKind::WallHanging,
                BlockDirection::Up,
            )
        } else {
            (SignKind::Standing, SignKind::Wall, BlockDirection::Down)
        };
        let waterlogged = args.replacing.water_source();
        let wall_facing = Self::wall_facing(args, wall);
        for direction in args.nearest_looking_directions() {
            let direction = direction.to_block_direction();
            if direction == attached_to {
                if free.can_survive(args.world, args.position, None) {
                    let (rotation, attached) = if free == SignKind::CeilingHanging {
                        Self::ceiling_orientation(args)
                    } else {
                        (args.player.get_entity().get_flipped_rotation_16(), false)
                    };
                    return Some(SignPlacement {
                        block_id: args.block.id,
                        facing: None,
                        rotation: Some(rotation),
                        attached,
                        waterlogged,
                    });
                }
            } else if direction != attached_to.opposite()
                && let Some(facing) = wall_facing
            {
                return Some(SignPlacement {
                    block_id: get_sign_variant(args.block, wall == SignKind::WallHanging),
                    facing: Some(facing.to_facing()),
                    rotation: None,
                    attached: false,
                    waterlogged,
                });
            }
        }
        None
    }

    /// Applies placement properties to a block.
    fn apply_placement_properties(block: &Block, placement: &SignPlacement) -> BlockStateId {
        [
            placement.facing.map(Property::Facing),
            placement
                .rotation
                .map(|rotation| Property::Rotation(rotation.min(15))),
            Some(Property::Attached(placement.attached)),
            Some(Property::Waterlogged(placement.waterlogged)),
        ]
        .into_iter()
        .flatten()
        .fold(block.default_state.id, |id, value| {
            block.with_property(id, value).unwrap_or(id)
        })
    }

    /// Vanilla `shouldTryToChainAnotherHangingSign`: a hanging sign used on another one is
    /// placed instead of editing it.
    fn chains_hanging_sign(
        args: &UseWithItemArgs<'_>,
        state_id: BlockStateId,
        sign: &SignEntityRef<'_>,
        text: &Text,
    ) -> bool {
        if !args
            .item_stack
            .item
            .has_tag(&tag::Item::MINECRAFT_HANGING_SIGNS)
            || (sign.is_waxed()
                && text.has_any_click_commands(args.player.is_text_filtering_enabled()))
        {
            return false;
        }
        match SignKind::of(args.block) {
            SignKind::CeilingHanging => args.hit.face == &BlockDirection::Down,
            SignKind::WallHanging => sign_facing(args.block, state_id)
                .is_none_or(|facing| facing.to_axis() != args.hit.face.to_axis()),
            _ => false,
        }
    }
}

impl BlockBehaviour for SignBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        Self::placement(&args).map_or(BlockStateId::AIR, |placement| {
            Self::apply_placement_properties(Block::from_id(placement.block_id), &placement)
        })
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        if args.block.name.contains("hanging") {
            args.world
                .add_block_entity(Arc::new(HangingSignBlockEntity::empty(*args.position)));
        } else {
            args.world
                .add_block_entity(Arc::new(SignBlockEntity::empty(*args.position)));
        }
    }

    fn player_placed(&self, args: PlayerPlacedArgs<'_>) {
        if let Some(block_entity) = args.world.get_block_entity(args.position)
            && let Some(sign) = SignEntityRef::from_block_entity(&*block_entity)
        {
            args.world.update_block_entity(&block_entity);
            if !sign.is_waxed() && has_editable_text(sign.front_text()) {
                open_text_edit(
                    args.player,
                    sign.currently_editing_player(),
                    args.position,
                    true,
                );
            }
            return;
        }
        args.player.try_enqueue_packet_editioned(
            &COpenSignEditor::new(*args.position, true),
            &pumpkin_protocol::bedrock::client::open_sign::COpenSign::new(*args.position, true),
        );
    }

    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        let kind = SignKind::of(args.block);
        if args.player.is_none() {
            return kind.can_survive(
                args.block_accessor,
                args.position,
                sign_facing(args.block, args.state.id),
            );
        }
        // Placed by a player: any of the item's blocks may fit, `on_place` picks the one.
        if kind.is_hanging() {
            SignKind::CeilingHanging.can_survive(args.block_accessor, args.position, None)
                || BlockDirection::horizontal().into_iter().any(|facing| {
                    Self::wall_hanging_can_place(
                        args.block_accessor,
                        args.position,
                        facing.to_block_direction(),
                    )
                })
        } else {
            SignKind::Standing.can_survive(args.block_accessor, args.position, None)
                || BlockDirection::horizontal().into_iter().any(|facing| {
                    SignKind::Wall.can_survive(
                        args.block_accessor,
                        args.position,
                        Some(facing.to_block_direction()),
                    )
                })
        }
    }

    fn on_state_replaced(&self, args: OnStateReplacedArgs<'_>) {
        args.world.remove_block_entity(args.position);
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        if args.state_id.is_waterlogged() {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }

        let kind = SignKind::of(args.block);
        let facing = sign_facing(args.block, args.state_id);
        let support = match kind {
            SignKind::Standing => Some(BlockDirection::Down),
            SignKind::CeilingHanging => Some(BlockDirection::Up),
            SignKind::Wall => facing.map(|facing| facing.opposite()),
            SignKind::WallHanging => None,
        };
        if support == Some(args.direction) && !kind.can_survive(args.world, args.position, facing) {
            return BlockStateId::AIR;
        }
        args.state_id
    }

    /// Handles normal use (right-click) on the sign block.
    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        let Some(block_entity) = args.world.get_block_entity(args.position) else {
            return BlockActionResult::Pass;
        };
        let Some(sign_entity) = SignEntityRef::from_block_entity(&*block_entity) else {
            return BlockActionResult::Pass;
        };

        let is_front_text =
            is_facing_front_text(args.world, args.position, args.block, args.player);
        let text = sign_entity.get_text(is_front_text);

        let executed_click_command = execute_click_commands_if_present(
            args.world,
            args.player,
            args.position,
            text,
            sign_entity.allow_op_features(),
        );

        if sign_entity.is_waxed() {
            let is_hanging = args.block.name.contains("hanging");
            let sound = if is_hanging {
                pumpkin_data::sound::Sound::BlockHangingSignWaxedInteractFail
            } else {
                pumpkin_data::sound::Sound::BlockSignWaxedInteractFail
            };
            args.world.play_block_sound(
                sound,
                pumpkin_data::sound::SoundCategory::Blocks,
                *args.position,
            );
            BlockActionResult::SuccessServer
        } else if executed_click_command {
            BlockActionResult::SuccessServer
        } else if !other_player_is_editing_sign(
            args.player,
            sign_entity.currently_editing_player(),
            args.world,
            args.position,
        ) && args.player.may_build()
            && has_editable_text(text)
        {
            open_text_edit(
                args.player,
                sign_entity.currently_editing_player(),
                args.position,
                is_front_text,
            );
            BlockActionResult::SuccessServer
        } else {
            BlockActionResult::Pass
        }
    }

    /// Handles use with an item on the sign block.
    fn use_with_item(&self, args: UseWithItemArgs<'_>) -> BlockActionResult {
        let Some(block_entity) = args.world.get_block_entity(args.position) else {
            return BlockActionResult::Pass;
        };
        let Some(sign_entity) = SignEntityRef::from_block_entity(&*block_entity) else {
            return BlockActionResult::Pass;
        };

        let is_front_text =
            is_facing_front_text(args.world, args.position, args.block, args.player);
        if Self::chains_hanging_sign(
            &args,
            args.world.get_block_state_id(args.position),
            &sign_entity,
            sign_entity.get_text(is_front_text),
        ) {
            return BlockActionResult::Pass;
        }
        let Some(pumpkin_item) = args
            .server
            .item_registry
            .get_pumpkin_item(args.item_stack.item.id)
        else {
            return BlockActionResult::PassToDefaultBlockAction;
        };

        let is_applicator = pumpkin_item.as_any().is::<HoneyCombItem>()
            || pumpkin_item.as_any().is::<GlowingInkSacItem>()
            || pumpkin_item.as_any().is::<InkSacItem>()
            || pumpkin_item.as_any().is::<DyeItem>();

        let has_applicator_to_use = is_applicator && args.player.may_build();

        if has_applicator_to_use
            && !sign_entity.is_waxed()
            && !other_player_is_editing_sign(
                args.player,
                sign_entity.currently_editing_player(),
                args.world,
                args.position,
            )
        {
            let is_front_text =
                is_facing_front_text(args.world, args.position, args.block, args.player);
            let text = sign_entity.get_text(is_front_text);

            let any_item = pumpkin_item.as_any();
            let mut result = BlockActionResult::PassToDefaultBlockAction;
            if let Some(honeycomb_item) = any_item.downcast_ref::<HoneyCombItem>() {
                result = honeycomb_item.apply_to_sign(&args, &block_entity, &sign_entity);
            } else if let Some(g_ink_sac_item) = any_item.downcast_ref::<GlowingInkSacItem>() {
                result = g_ink_sac_item.apply_to_sign(&args, &block_entity, text);
            } else if let Some(ink_sac_item) = any_item.downcast_ref::<InkSacItem>() {
                result = ink_sac_item.apply_to_sign(&args, &block_entity, text);
            } else if let Some(dye) = any_item.downcast_ref::<DyeItem>() {
                result = dye.apply_to_sign(&args, &block_entity, text);
            }

            if result == BlockActionResult::Success {
                execute_click_commands_if_present(
                    args.world,
                    args.player,
                    args.position,
                    text,
                    sign_entity.allow_op_features(),
                );
                args.player.increment_stat(
                    pumpkin_data::statistic::StatisticCategory::Used,
                    i32::from(args.item_stack.item.id),
                    1,
                );
                if !args.player.has_infinite_materials() {
                    args.item_stack.decrement(1);
                }
                // Vanilla `SignBlock.useItemOn`
                args.world.emit_game_event_with_context(
                    pumpkin_data::game_event::GameEvent::BlockChange.name(),
                    args.position.to_centered_f64(),
                    &crate::world::game_event::GameEventContext {
                        source_entity: Some(args.player.as_ref()),
                    },
                );
                return BlockActionResult::Success;
            }
        }

        BlockActionResult::PassToDefaultBlockAction
    }
}

/// Opens the sign text edit interface for the player and registers them as allowed editor.
fn open_text_edit(
    player: &Player,
    currently_editing_player: &Arc<Mutex<Option<Uuid>>>,
    position: &BlockPos,
    is_front_text: bool,
) {
    *currently_editing_player
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(player.gameprofile.id);
    player.try_enqueue_packet_editioned(
        &COpenSignEditor::new(*position, is_front_text),
        &pumpkin_protocol::bedrock::client::open_sign::COpenSign::new(*position, is_front_text),
    );
}

/// Checks if another player is actively editing the sign within reach.
fn other_player_is_editing_sign(
    player: &Player,
    currently_editing_player: &Arc<Mutex<Option<Uuid>>>,
    world: &World,
    position: &BlockPos,
) -> bool {
    let currently_editing = currently_editing_player
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(editing_player_id) = *currently_editing
        && editing_player_id != player.gameprofile.id
        && let Some(editing_player) = world.get_player_by_uuid(editing_player_id)
        && editing_player.can_interact_with_block_at(position, SIGN_EDIT_RANGE_BUFFER)
    {
        return true;
    }
    false
}

/// Checks whether all messages on the given sign text face are plain text or empty.
fn has_editable_text(text: &Text) -> bool {
    let messages = text
        .messages
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    messages.iter().all(|msg| is_plain_or_empty_text(msg))
}

fn is_plain_or_empty_text(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    if !text.starts_with('{') {
        return true;
    }
    match serde_json::from_str::<TextComponent>(text) {
        Ok(component) => {
            component.0.style.click_event.is_none()
                && component.0.style.hover_event.is_none()
                && component.0.extra.is_empty()
                && matches!(
                    *component.0.content,
                    pumpkin_util::text::TextContent::Text { .. }
                )
        }
        Err(_) => true,
    }
}

/// Serializes a custom click action payload the same way the client sends it.
fn click_payload_bytes(payload: &ClickPayload) -> Bytes {
    let tag = payload.to_nbt();
    let mut bytes = Vec::new();
    let mut writer = NbtWriteHelperJava::new(&mut bytes);
    if writer.write_u8(tag.get_type_id()).is_ok() {
        let _ = tag.serialize_data(&mut writer);
    }
    bytes.into()
}

/// Shows the dialog of a `show_dialog` click event, written inline or as a registry id, to a
/// Java client.
fn show_dialog(server: &crate::server::Server, player: &Arc<Player>, dialog: &ClickPayload) {
    match dialog.to_nbt() {
        NbtTag::Compound(compound) => match validate_dialog(&compound) {
            Ok(()) => player.try_send_client_packet(&CPlayShowDialog::new(IdOr::Value(
                DialogNBT::from_nbt(&compound),
            ))),
            Err(error) => debug!("Skipping sign show_dialog: {error}"),
        },
        NbtTag::String(id) => {
            let raw_id = Identifier::parse(&id).ok().and_then(|id| {
                server
                    .datapack_manager
                    .get_dynamic_registry_raw_id("minecraft:dialog", &id.to_string())
            });
            match raw_id.and_then(|raw_id| u16::try_from(raw_id).ok()) {
                Some(raw_id) => {
                    player.try_send_client_packet(&CPlayShowDialog::new(IdOr::Id(raw_id)));
                }
                None => debug!("Skipping sign show_dialog with the unknown dialog {id}"),
            }
        }
        _ => debug!("Skipping sign show_dialog without a dialog"),
    }
}

/// Runs a custom click action through the same plugin event used by the client packet.
fn fire_custom_click_action(
    server: &Arc<crate::server::Server>,
    player: &Arc<Player>,
    id: &str,
    payload: Option<&ClickPayload>,
) {
    let payload = payload.map(click_payload_bytes);
    let mut event =
        crate::plugin::api::events::dialog::dialog_click_action::DialogClickActionEvent::new(
            player.clone(),
            id.to_string(),
            payload,
        );
    server.plugin_manager.fire_blocking(server, &mut event);
}

/// Executes any click events defined in the sign's text messages.
fn execute_click_commands_if_present(
    world: &Arc<World>,
    player: &Arc<Player>,
    position: &BlockPos,
    text: &Text,
    allow_op_features: bool,
) -> bool {
    let Some(server) = world.server.upgrade() else {
        return false;
    };

    let messages = text.get_messages(player.is_text_filtering_enabled());
    let mut has_click_command = false;
    for message in &messages {
        let Ok(component) = serde_json::from_str::<TextComponent>(message) else {
            continue;
        };
        let Some(click_event) = component.0.style.click_event else {
            continue;
        };
        if !matches!(
            &click_event,
            ClickEvent::RunCommand { .. }
                | ClickEvent::ShowDialog { .. }
                | ClickEvent::Custom { .. }
        ) {
            continue;
        }
        has_click_command = true;

        // Recognizing the action is only used to decide whether the disabled overlay
        // applies. The action runs only when the sign allows op features.
        if !allow_op_features {
            continue;
        }

        match click_event {
            ClickEvent::RunCommand { command } => {
                let source = CommandSource::new(
                    CommandSender::Dummy,
                    world.clone(),
                    Some(player.clone()),
                    position.to_centered_f64(),
                    Vector2::new(0.0, 0.0),
                    player.gameprofile.name.clone(),
                    player.get_display_name(),
                    server.clone(),
                );
                let mut command = command
                    .strip_prefix('/')
                    .unwrap_or(command.as_ref())
                    .to_string();
                // Paper `PlayerSignCommandPreprocessEvent`
                if let Some(event) = player.plugin_event(|player| {
                    crate::plugin::api::events::player::player_sign_command_preprocess::PlayerSignCommandPreprocessEvent {
                        player,
                        message: format!("/{command}"),
                        sign: *position,
                        cancelled: false,
                    }
                }) {
                    if event.cancelled {
                        continue;
                    }
                    command = event.message.strip_prefix('/').unwrap_or(&event.message).to_string();
                }
                let dispatcher = server.command_dispatcher.load();
                dispatcher.handle_command(&source, &command);
            }
            ClickEvent::ShowDialog { dialog } => show_dialog(&server, player, &dialog),
            ClickEvent::Custom { id, payload } => {
                fire_custom_click_action(&server, player, &id, payload.as_ref());
            }
            _ => {}
        }
    }

    if !allow_op_features && has_click_command {
        player.send_system_message_raw(
            &TextComponent::translate(translation::java::SIGN_CLICK_ACTIONS_DISABLED, [])
                .color_named(NamedColor::Red),
            true,
        );
    }

    has_click_command
}

/// The `facing` of a wall sign.
fn sign_facing(block: &Block, state_id: BlockStateId) -> Option<BlockDirection> {
    block
        .properties(state_id)?
        .to_props()
        .into_iter()
        .find_map(|property| match property {
            Property::Facing(facing) => Some(facing.to_block_direction()),
            _ => None,
        })
}

/// The axis a sign faces along; none for one turned by less than a quarter.
fn sign_axis(block: &Block, state_id: BlockStateId) -> Option<Axis> {
    block
        .properties(state_id)?
        .to_props()
        .into_iter()
        .find_map(|property| match property {
            Property::Facing(facing) => Some(facing.to_block_direction().to_axis()),
            Property::Rotation(0 | 8) => Some(Axis::Z),
            Property::Rotation(4 | 12) => Some(Axis::X),
            _ => None,
        })
}

/// Helper to convert a regular sign to its wall variant.
/// Returns the block ID of the wall variant, or the base block's ID if not found.
fn get_sign_variant(base: &Block, is_hanging: bool) -> BlockId {
    let base_name = base.name;
    let wood_type = base_name
        .strip_suffix("_hanging_sign")
        .or_else(|| base_name.strip_suffix("_sign"))
        .unwrap_or("oak");

    let target_name = if is_hanging {
        // This is the variant that provides the "horizontal wooden post"
        format!("{wood_type}_wall_hanging_sign")
    } else {
        format!("{wood_type}_wall_sign")
    };

    pumpkin_data::Block::from_name(&target_name).map_or(base.id, |b| b.id)
}

fn is_facing_front_text(
    world: &World,
    location: &BlockPos,
    block: &Block,
    player: &Player,
) -> bool {
    let state_id = world.get_block_state_id(location);
    // Read properties dynamically: some sign types use a `rotation` property (0..15),
    // others (wall signs) use a `facing` property (north/south/west/east),
    // hanging signs may have `rotation` + `attached`.
    let mut rotation: f32 = 0.0;
    if let Some(props) = block.properties(state_id) {
        let prop_map = props.to_props();
        if let Some(r) = prop_map.iter().find_map(|p| match p {
            pumpkin_data::Property::Rotation(r) => Some(*r),
            _ => None,
        }) {
            rotation = get_yaw_from_rotation_16(r);
        } else if let Some(val) = prop_map.iter().find_map(|p| match p {
            pumpkin_data::Property::Facing(f) => Some(*f),
            _ => None,
        }) {
            rotation = match val {
                pumpkin_data::block_properties::Facing::North => 180.0,
                pumpkin_data::block_properties::Facing::West => 90.0,
                pumpkin_data::block_properties::Facing::East => -90.0,
                _ => 0.0,
            };
        }
    }
    // `getSignHitboxCenterPosition`: a wall sign's own shape, the block's centre for the others
    let mut bounding_box = Vector3::new(0.5, 0.5, 0.5);
    if SignKind::of(block) == SignKind::Wall
        && let Some(facing) = sign_facing(block, state_id)
    {
        let offset = facing.to_offset();
        bounding_box.x -= f64::from(offset.x) * 0.4375;
        bounding_box.z -= f64::from(offset.z) * 0.4375;
    }

    let d = player.eye_position().x - (f64::from(location.0.x) + bounding_box.x);
    let d1 = player.eye_position().z - (f64::from(location.0.z) + bounding_box.z);

    let f = (d1.atan2(d).to_degrees() as f32) - 90.0;

    let diff = (f - rotation + 180.0).rem_euclid(360.0) - 180.0;
    diff.abs() <= 90.0
}

fn get_yaw_from_rotation_16(rotation: u8) -> f32 {
    f32::from(rotation) * 22.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placement(block: &Block, waterlogged: bool) -> SignPlacement {
        SignPlacement {
            block_id: block.id,
            facing: None,
            rotation: None,
            attached: false,
            waterlogged,
        }
    }

    /// `apply_placement_properties` matches property names as strings, so a
    /// renamed or missing `waterlogged` would silently stop waterlogging signs.
    #[test]
    fn placement_carries_waterlogging_into_the_state() {
        for block in [
            &Block::OAK_SIGN,
            &Block::OAK_WALL_SIGN,
            &Block::OAK_HANGING_SIGN,
            &Block::OAK_WALL_HANGING_SIGN,
        ] {
            for waterlogged in [false, true] {
                let state_id =
                    SignBlock::apply_placement_properties(block, &placement(block, waterlogged));
                assert_eq!(
                    state_id.is_waterlogged(),
                    waterlogged,
                    "{} placed with waterlogged={waterlogged}",
                    block.name
                );
            }
        }
    }
}
