use std::any::Any;

use crate::block::registry::BlockActionResult;
use crate::entity::player::Player;
use crate::item::{ItemBehaviour, ItemMetadata};
use crate::server::Server;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::statistic::StatisticCategory;
use pumpkin_data::{Block, BlockDirection};
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::server::play::SUseItemOn;
use pumpkin_util::Hand;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

/// Vanilla 26.4 `PlaceOnFluidBlockItem`: lily pads and frogspawn, placed on top of the fluid the
/// player looks at.
pub struct PlaceOnFluidBlockItem;

impl ItemMetadata for PlaceOnFluidBlockItem {
    fn ids() -> Box<[u16]> {
        [Item::LILY_PAD.id, Item::FROGSPAWN.id].into()
    }
}

impl ItemBehaviour for PlaceOnFluidBlockItem {
    fn use_on_block(
        &self,
        _item: &mut ItemStack,
        _player: &Player,
        _location: BlockPos,
        _face: BlockDirection,
        _cursor_pos: Vector3<f32>,
        _block: &Block,
        _server: &Server,
    ) -> BlockActionResult {
        // Vanilla `useOn` passes without calling `BlockItem.useOn`; `use` places the block after
        // a raycast that stops at fluid sources.
        BlockActionResult::Fail
    }

    fn normal_use(&self, item: &Item, player: &Player) -> BlockActionResult {
        let (yaw, pitch) = player.rotation();
        self.normal_use_with_hand(item, player, yaw, pitch, Hand::Right)
    }

    fn normal_use_with_hand(
        &self,
        item: &Item,
        player: &Player,
        yaw: f32,
        pitch: f32,
        hand: Hand,
    ) -> BlockActionResult {
        let world = player.world();
        let (start_pos, end_pos) = self.get_start_and_end_pos_with_rotation(player, yaw, pitch);
        let hit = world.clip(&pumpkin_world::clip::ClipContext::new(
            start_pos,
            end_pos,
            pumpkin_world::clip::ClipBlock::Outline,
            pumpkin_world::clip::ClipFluid::SourceOnly,
        ));
        if hit.is_miss {
            return BlockActionResult::Pass;
        }
        let (Some(server), Some(player), Some(block)) = (
            world.server.upgrade(),
            world.get_player_by_uuid(player.gameprofile.id),
            Block::from_item_id(item.id),
        ) else {
            return BlockActionResult::Pass;
        };

        // `BlockItem.useOn` with the hit moved one block up.
        let place_at = hit.block_pos.up();
        let cursor_pos = hit.location.sub(&place_at.to_f64()).to_f32_lossy();
        let use_item_on = SUseItemOn {
            hand: VarInt(match hand {
                Hand::Right => 0,
                Hand::Left => 1,
            }),
            position: place_at,
            face: VarInt(hit.direction as i32),
            cursor_pos,
            inside_block: hit.is_inside,
            is_against_world_border: false,
            sequence: VarInt(0),
        };
        if !matches!(
            server.block_registry.place_block(
                &player,
                block,
                &server,
                &use_item_on,
                place_at,
                hit.direction,
            ),
            Ok(Some(_))
        ) {
            return BlockActionResult::Pass;
        }

        let mut stack = player.inventory.get_stack_in_hand(hand);
        if !stack.is_empty() && stack.item.id == item.id {
            stack.decrement_unless_creative(player.gamemode.load(), 1);
            player.inventory.set_stack_in_hand(hand, stack.clone());
            let slot_index = match hand {
                Hand::Right => player.inventory.get_selected_slot() as usize,
                Hand::Left => PlayerInventory::OFF_HAND_SLOT,
            };
            player.sync_hand_slot(slot_index, stack);
        }
        player.increment_stat(StatisticCategory::Used, i32::from(item.id), 1);
        BlockActionResult::Success
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
