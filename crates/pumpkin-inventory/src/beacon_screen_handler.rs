use std::{any::Any, sync::Arc};

use crate::inventory::Inventory;
use crate::window_property::PropertyDelegate;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{item_stack::ItemStack, screen::WindowType};

use crate::{
    player::player_inventory::PlayerInventory,
    screen_handler::{InventoryPlayer, ScreenHandler, ScreenHandlerBehaviour, ScreenProperty},
    slot::{NormalSlot, Slot},
};

/// Vanilla `BeaconMenu.PaymentSlot`: one beacon payment item.
struct PaymentSlot(NormalSlot);

impl Slot for PaymentSlot {
    fn get_inventory(&self) -> Arc<dyn Inventory> {
        self.0.get_inventory()
    }

    fn get_index(&self) -> usize {
        self.0.get_index()
    }

    fn set_id(&self, id: usize) {
        self.0.set_id(id);
    }

    fn can_insert(&self, stack: &ItemStack) -> bool {
        stack
            .item
            .has_tag(&tag::Item::MINECRAFT_BEACON_PAYMENT_ITEMS)
    }

    fn get_max_item_count(&self) -> u8 {
        1
    }

    fn mark_dirty(&self) {
        self.0.mark_dirty();
    }
}

/// Creates a beacon container screen handler.
///
/// Beacons feature a single payment slot and a specialized UI for selecting status effects.
pub fn create_beacon_handler(
    sync_id: u8,
    player_inventory: &Arc<PlayerInventory>,
    inventory: Arc<dyn Inventory>,
    data: Option<Arc<dyn PropertyDelegate>>,
) -> BeaconScreenHandler {
    BeaconScreenHandler::new(sync_id, player_inventory, inventory, data)
}

/// Screen handler specifically for Beacon blocks.
pub struct BeaconScreenHandler {
    /// The beacon's inventory (contains exactly 1 slot for payment).
    pub inventory: Arc<dyn Inventory>,
    /// Core screen handler behavior (slots, sync ID, listeners).
    behaviour: ScreenHandlerBehaviour,
}

impl BeaconScreenHandler {
    /// Creates a new beacon screen handler.
    fn new(
        sync_id: u8,
        player_inventory: &Arc<PlayerInventory>,
        inventory: Arc<dyn Inventory>,
        data: Option<Arc<dyn PropertyDelegate>>,
    ) -> Self {
        let mut handler = Self {
            inventory,
            behaviour: ScreenHandlerBehaviour::new(sync_id, Some(WindowType::Beacon)),
        };

        handler.inventory.on_open();

        // Add the single payment slot for the beacon (slot 0)
        handler.add_slot(Arc::new(PaymentSlot(NormalSlot::new(
            handler.inventory.clone(),
            0,
        ))));

        // Add the player's inventory slots (27 slots + 9 hotbar)
        let player_inventory_arc: Arc<dyn Inventory> = player_inventory.clone();
        handler.add_player_slots(&player_inventory_arc);

        // Vanilla `BeaconMenu.addDataSlots(beaconData)`: the levels and both effects, which the
        // client needs to enable the effect buttons.
        if let Some(data) = data {
            for index in 0..3 {
                handler.add_property(ScreenProperty::new(data.clone(), index));
            }
        }

        handler
    }
}

impl ScreenHandler for BeaconScreenHandler {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_behaviour(&self) -> &ScreenHandlerBehaviour {
        &self.behaviour
    }

    fn get_behaviour_mut(&mut self) -> &mut ScreenHandlerBehaviour {
        &mut self.behaviour
    }

    /// Vanilla `BeaconMenu.removed`: an unspent payment item is dropped to the player.
    fn on_closed(&mut self, player: &dyn InventoryPlayer) {
        self.default_on_closed(player);
        self.inventory.on_close();
        let payment = self.inventory.remove_stack(0);
        if !payment.is_empty() {
            player.drop_item(payment, false);
        }
    }

    /// Quick move logic specifically for the beacon UI.
    ///
    /// - From beacon payment slot (0): Move to player inventory
    /// - From player inventory (1+): Move to beacon payment slot
    fn quick_move(&mut self, _player: &dyn InventoryPlayer, slot_index: i32) -> ItemStack {
        let mut stack_left = ItemStack::EMPTY.clone();
        let slot = self.get_behaviour().slots[slot_index as usize].clone();

        if slot.has_stack() {
            let mut slot_stack = slot.get_stack();
            stack_left = slot_stack.clone();

            if slot_index == 0 {
                // Move from the single beacon slot to the player inventory (slots 1 to end)
                if !self.insert_item(
                    &mut slot_stack,
                    1,
                    self.get_behaviour().slots.len() as i32,
                    true,
                ) {
                    return ItemStack::EMPTY.clone();
                }
            } else {
                // Vanilla: a single payment item goes into the empty beacon slot, everything
                // else moves between the main inventory and the hotbar.
                let payment = &self.get_behaviour().slots[0];
                let (start, end) = if !payment.has_stack()
                    && payment.can_insert(&slot_stack)
                    && slot_stack.item_count == 1
                {
                    (0, 1)
                } else if (1..28).contains(&slot_index) {
                    (28, 37)
                } else {
                    (1, 28)
                };
                if !self.insert_item(&mut slot_stack, start, end, false) {
                    return ItemStack::EMPTY.clone();
                }
            }

            if slot_stack.is_empty() {
                slot.set_stack(ItemStack::EMPTY.clone());
            } else {
                slot.set_stack(slot_stack);
            }
        }

        stack_left
    }
}
