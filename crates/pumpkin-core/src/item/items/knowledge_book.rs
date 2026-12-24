use crate::block::registry::BlockActionResult;
use std::any::Any;

use crate::entity::player::Player;
use crate::item::{ItemBehaviour, ItemMetadata};
use pumpkin_data::data_component_impl::RecipesImpl;
use pumpkin_data::item::Item;
use pumpkin_data::statistic::StatisticCategory;
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_util::Hand;

pub struct KnowledgeBookItem;
pub struct DiscFragmentItem;

impl ItemMetadata for KnowledgeBookItem {
    fn ids() -> Box<[u16]> {
        Box::new([Item::KNOWLEDGE_BOOK.id])
    }
}

impl ItemBehaviour for KnowledgeBookItem {
    fn normal_use(&self, item: &Item, player: &Player) -> BlockActionResult {
        let (yaw, pitch) = player.rotation();
        self.normal_use_with_hand(item, player, yaw, pitch, Hand::Right)
    }

    fn normal_use_with_hand(
        &self,
        _item: &Item,
        player: &Player,
        _yaw: f32,
        _pitch: f32,
        hand: Hand,
    ) -> BlockActionResult {
        let mut held = player.inventory().get_stack_in_hand(hand);
        if held.is_empty() || held.item.id != Item::KNOWLEDGE_BOOK.id {
            return BlockActionResult::Pass;
        }

        // Vanilla `KnowledgeBookItem.use`: the book is used up even when it teaches nothing.
        let recipe_ids: Vec<String> = held
            .get_data_component::<RecipesImpl>()
            .map(|r| r.recipes.iter().map(ToString::to_string).collect())
            .unwrap_or_default();

        held.decrement_unless_creative(player.gamemode.load(), 1);
        player.inventory().set_stack_in_hand(hand, held.clone());
        let slot_index = match hand {
            Hand::Right => player.inventory().get_selected_slot() as usize,
            Hand::Left => PlayerInventory::OFF_HAND_SLOT,
        };
        player.sync_hand_slot(slot_index, held);

        if recipe_ids.is_empty() {
            return BlockActionResult::Pass;
        }

        let Some(server) = player.world().server.upgrade() else {
            return BlockActionResult::Pass;
        };
        let index = server.recipe_manager.book_index();
        if let Some(missing) = recipe_ids.iter().find(|id| index.resolve_id(id).is_none()) {
            tracing::error!("Invalid recipe: {missing}");
            return BlockActionResult::Pass;
        }
        let ids: Vec<&str> = recipe_ids.iter().map(String::as_str).collect();
        player.award_recipes_by_id(&ids);
        player.increment_stat(
            StatisticCategory::Used,
            i32::from(Item::KNOWLEDGE_BOOK.id),
            1,
        );
        BlockActionResult::Success
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl ItemMetadata for DiscFragmentItem {
    fn ids() -> Box<[u16]> {
        Box::new([Item::DISC_FRAGMENT_5.id])
    }
}

impl ItemBehaviour for DiscFragmentItem {
    fn as_any(&self) -> &dyn Any {
        self
    }
}
