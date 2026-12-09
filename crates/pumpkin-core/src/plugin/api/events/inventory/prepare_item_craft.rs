use crate::entity::player::Player;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_macros::{Event, cancellable};
use std::sync::Arc;

/// Bukkit `PrepareItemCraftEvent`: fired whenever a crafting grid's result is worked out
/// (the grid changed or a result was taken). Handlers may replace or clear `result`;
/// cancelling clears it.
#[cancellable]
#[derive(Event, Clone)]
pub struct PrepareItemCraftEvent {
    /// The player crafting the item.
    pub player: Arc<Player>,

    /// The matched recipe's id, empty when no recipe matched.
    pub recipe_id: String,

    /// The grid's items, row by row (empty stacks for empty slots).
    pub matrix: Vec<ItemStack>,

    /// The result shown in the result slot (empty for none).
    pub result: ItemStack,
}

impl PrepareItemCraftEvent {
    #[must_use]
    pub const fn new(
        player: Arc<Player>,
        recipe_id: String,
        matrix: Vec<ItemStack>,
        result: ItemStack,
    ) -> Self {
        Self {
            player,
            recipe_id,
            matrix,
            result,
            cancelled: false,
        }
    }
}
