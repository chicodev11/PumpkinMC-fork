use pumpkin_data::item_stack::ItemStack;
use pumpkin_macros::{Event, cancellable};

/// An event that occurs when a projectile is launched.
#[cancellable]
#[derive(Event, Clone)]
pub struct ProjectileLaunchEvent {
    /// The ID of the projectile entity.
    pub entity_id: i32,
    /// The ID of the shooter entity if applicable.
    pub shooter_id: Option<i32>,
    /// The stack the projectile was made from (one arrow, the trident).
    pub item: ItemStack,
    /// The bow or crossbow it was shot with; none for thrown ones.
    pub weapon: Option<ItemStack>,
}

impl ProjectileLaunchEvent {
    #[must_use]
    pub const fn new(
        entity_id: i32,
        shooter_id: Option<i32>,
        item: ItemStack,
        weapon: Option<ItemStack>,
    ) -> Self {
        Self {
            entity_id,
            shooter_id,
            item,
            weapon,
            cancelled: false,
        }
    }
}
