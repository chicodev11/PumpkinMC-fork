use crate::entity::player::Player;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_macros::Event;
use std::sync::Arc;

/// Fired whenever an anvil works out its result: on any slot change and on renaming, while
/// either input holds something.
#[derive(Event, Clone)]
pub struct PrepareAnvilEvent {
    /// The player using the anvil.
    pub player: Arc<Player>,

    /// The text in the name field (changing it does nothing; change the result's name).
    pub rename_text: String,

    /// The repair cost in experience levels. A result costing 0 cannot be taken.
    pub repair_cost: u32,

    /// The first input (read only, empty when the slot is).
    pub first: ItemStack,

    /// The second input (read only, empty when the slot is).
    pub second: ItemStack,

    /// The item the anvil gives; empty for nothing.
    pub result: ItemStack,

    /// How many items of the second input are used up (vanilla `repairItemCountCost`); 0 uses
    /// the whole stack, or none of it when the item is only renamed.
    pub material_cost: u32,
}
