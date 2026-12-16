use std::any::Any;

use crate::block::entities::brushable_block::BrushableBlockBlockEntity;
use crate::block::registry::BlockActionResult;
use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::entity::projectile::block_on_view_vector;
use crate::item::{ItemBehaviour, ItemMetadata};
use crate::server::Server;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::{Block, BlockDirection, BlockId};
use pumpkin_util::Hand;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

pub struct BrushItem;

impl ItemMetadata for BrushItem {
    fn ids() -> Box<[u16]> {
        Box::new([Item::BRUSH.id])
    }
}

impl ItemBehaviour for BrushItem {
    fn use_on_block(
        &self,
        item: &mut ItemStack,
        player: &Player,
        _location: BlockPos,
        _face: BlockDirection,
        _cursor_pos: Vector3<f32>,
        _block: &Block,
        _server: &Server,
    ) -> BlockActionResult {
        if block_on_view_vector(player, player.block_interaction_range()).is_some() {
            // A brush in the main hand always gets the click first.
            let main_hand = player.inventory.get_stack_in_hand(Hand::Right);
            let hand = if main_hand.item.id == Item::BRUSH.id {
                Hand::Right
            } else {
                Hand::Left
            };
            player
                .living_entity
                .set_active_hand(hand, item.clone(), Self::USE_DURATION);
        }
        BlockActionResult::Consume
    }

    /// Vanilla `BrushItem.onUseTick`: a stroke every 10 ticks on the block being looked at.
    fn on_use_tick(&self, stack: &ItemStack, user: &dyn EntityBase, remaining_use_ticks: i32) {
        let Some(player) = user.get_player() else {
            return;
        };
        let Some(hit) = block_on_view_vector(player, player.block_interaction_range()) else {
            player.living_entity.clear_active_hand();
            return;
        };
        if (Self::USE_DURATION - remaining_use_ticks + 1) % 10 != 5 {
            return;
        }

        let world = player.world();
        let pos = hit.block_pos;
        let sound = match world.get_block(&pos).id {
            BlockId::SUSPICIOUS_SAND => Sound::ItemBrushBrushingSand,
            BlockId::SUSPICIOUS_GRAVEL => Sound::ItemBrushBrushingGravel,
            _ => Sound::ItemBrushBrushingGeneric,
        };
        // The brusher's own client already played it.
        world.play_sound_expect(player, sound, SoundCategory::Blocks, &pos.to_centered_f64());

        let Some(block_entity) = world.get_block_entity(&pos) else {
            return;
        };
        let Some(brushable) = block_entity
            .as_any()
            .downcast_ref::<BrushableBlockBlockEntity>()
        else {
            return;
        };
        if let Some(player_arc) = world.get_player_by_uuid(player.gameprofile.id)
            && let Some(server) = world.server.upgrade()
        {
            let mut event = crate::plugin::api::events::block::block_brush::BlockBrushEvent::new(
                pos,
                world.clone(),
                player_arc,
                stack.clone(),
            );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }
        if brushable.brush(&world, user, hit.direction, stack) {
            let active_hand = *player
                .living_entity
                .active_hand
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let slot = if active_hand == Some(Hand::Left) {
                &EquipmentSlot::OFF_HAND
            } else {
                &EquipmentSlot::MAIN_HAND
            };
            player.damage_item_in_slot(slot, 1);
        }
    }

    fn get_use_duration(&self) -> i32 {
        Self::USE_DURATION
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl BrushItem {
    pub const USE_DURATION: i32 = 200;
}
