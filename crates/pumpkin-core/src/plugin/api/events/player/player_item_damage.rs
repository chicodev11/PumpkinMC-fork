use crate::entity::player::Player;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_macros::{Event, cancellable};
use std::sync::Arc;

/// An event that occurs when an item held or worn by a player takes durability damage.
#[cancellable]
#[derive(Event, Clone)]
pub struct PlayerItemDamageEvent {
    /// The player whose item is taking damage.
    pub player: Arc<Player>,

    /// The registry name of the item taking damage.
    pub item_name: String,

    /// The amount of durability damage.
    pub damage: i32,

    /// A copy of the stack before the damage (read-only).
    pub item: ItemStack,

    /// The equipment slot holding the stack (`HAND`, `OFF_HAND`, `HEAD`, ...), if equipped.
    pub slot: Option<String>,
}

impl PlayerItemDamageEvent {
    #[must_use]
    pub fn new(player: Arc<Player>, item: &ItemStack, slot: Option<String>, damage: i32) -> Self {
        Self {
            player,
            item_name: item.item.registry_key.to_string(),
            damage,
            item: item.clone(),
            slot,
            cancelled: false,
        }
    }
}
