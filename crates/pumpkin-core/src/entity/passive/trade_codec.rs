//! What villagers and wandering traders share (vanilla `AbstractVillager`): pieces of trade
//! recipes (`MerchantOffer` NBT and the Bedrock trade table) and the saved inventory.

use pumpkin_data::item::JavaToBedrockItemMapping;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use std::sync::{Mutex, PoisonError};

use super::villager::INVENTORY_SIZE;

/// A Bedrock trade item entry: `Count`, `Damage`, `Name`; empty for an empty or unmapped stack.
#[must_use]
pub fn bedrock_trade_item(stack: &ItemStack, count: u8) -> NbtCompound {
    let mut item = NbtCompound::new();
    if stack.is_empty() {
        return item;
    }
    let Some(mapping) = JavaToBedrockItemMapping::from_java_item_id(stack.item.id) else {
        return item;
    };
    item.put_byte("Count", count as i8);
    item.put_short("Damage", mapping.bedrock_data as i16);
    item.put_string("Name", mapping.bedrock_item.registry_key.to_owned());
    item
}

/// Bedrock always sends `buyB`, an empty compound for "no second cost".
#[must_use]
pub fn bedrock_buy_b(cost_b: Option<&ItemStack>) -> NbtCompound {
    cost_b.map_or_else(NbtCompound::new, |cost| {
        bedrock_trade_item(cost, cost.item_count)
    })
}

/// `buyB` for the saved offer: `Some(None)` without a second cost, `None` when the cost can't
/// be saved (the offer is skipped).
#[must_use]
pub fn saved_buy_b(cost_b: Option<&ItemStack>) -> Option<Option<NbtCompound>> {
    cost_b.map_or(Some(None), |cost| cost.to_nbt().map(Some))
}

/// `buyB` read back: a present but invalid entry rejects the recipe (`None`), like a failed
/// vanilla codec decode.
#[must_use]
pub fn read_buy_b(recipe: &NbtCompound) -> Option<Option<ItemStack>> {
    recipe.get("buyB").map_or(Some(None), |cost_b| {
        cost_b
            .extract_compound()
            .and_then(ItemStack::read_item_stack)
            .map(Some)
    })
}

/// Vanilla `InventoryCarrier.writeInventoryToTag`.
pub fn write_inventory(nbt: &mut NbtCompound, inventory: &Mutex<Vec<ItemStack>>) {
    let items = inventory
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|stack| !stack.is_empty())
        .filter_map(ItemStack::to_nbt)
        .map(NbtTag::Compound)
        .collect();
    nbt.put("Inventory", NbtTag::List(items));
}

/// Vanilla `InventoryCarrier.readInventoryFromTag`: keeps the inventory when nothing is saved.
pub fn read_inventory(nbt: &NbtCompound, inventory: &Mutex<Vec<ItemStack>>) {
    let Some(items) = nbt.get_list("Inventory") else {
        return;
    };
    *inventory.lock().unwrap_or_else(PoisonError::into_inner) = items
        .iter()
        .filter_map(NbtTag::extract_compound)
        .filter_map(ItemStack::read_item_stack)
        .take(INVENTORY_SIZE)
        .collect();
}

#[cfg(test)]
mod tests {
    use pumpkin_data::item::Item;

    use super::*;

    #[test]
    fn inventory_round_trips_without_empty_slots() {
        let inventory = Mutex::new(vec![
            ItemStack::EMPTY.clone(),
            ItemStack::new(3, &Item::BREAD),
        ]);
        let mut nbt = NbtCompound::new();
        write_inventory(&mut nbt, &inventory);

        let read = Mutex::new(vec![ItemStack::new(1, &Item::STONE)]);
        read_inventory(&NbtCompound::new(), &read);
        assert_eq!(read.lock().unwrap()[0].item, &Item::STONE);
        read_inventory(&nbt, &read);
        let read = read.into_inner().unwrap();
        assert_eq!(read.len(), 1);
        assert!(read[0].are_equal(&ItemStack::new(3, &Item::BREAD)));
    }
}
