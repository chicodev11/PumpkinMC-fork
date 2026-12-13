use crate::entity::player::Player;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_macros::Event;
use std::sync::Arc;

/// An event that occurs when a player breaks an item.
#[derive(Event, Clone)]
pub struct PlayerItemBreakEvent {
    /// The player whose item broke.
    pub player: Arc<Player>,

    /// The registry key of the broken item.
    pub item_name: String,

    /// A copy of the stack as it was before the damage that broke it.
    pub item: ItemStack,

    /// The equipment slot that held the stack (`HAND`, `OFF_HAND`, `HEAD`, ...), if equipped.
    pub slot: Option<String>,
}

impl PlayerItemBreakEvent {
    #[must_use]
    pub fn new(player: Arc<Player>, item: &ItemStack, slot: Option<String>) -> Self {
        Self {
            player,
            item_name: item.item.registry_key.to_string(),
            item: item.clone(),
            slot,
        }
    }
}
