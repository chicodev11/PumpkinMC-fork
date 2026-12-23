//! Vanilla `BlockState.getCloneItemStack`: the item a pick block click gives for a block.
use crate::world::World;
use pumpkin_data::block_properties::{PistonHeadLikeProperties, PistonType};
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{BlockEntityDataImpl, BlockStateImpl};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockStateId};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use std::borrow::Cow;

/// The item for a block whose clone differs from `Block.asItem`.
fn clone_item(block: &Block, state_id: BlockStateId) -> Option<&'static Item> {
    if let Some(item) = super::blocks::flower_pots::get_plant_item_from_potted_block(block) {
        return Some(item);
    }
    if let Some(candle_cake) = block.name.strip_suffix("candle_cake")
        && (candle_cake.is_empty() || candle_cake.ends_with('_'))
    {
        return Some(&Item::CAKE);
    }
    let item = match block {
        b if b == &Block::PISTON_HEAD => {
            match PistonHeadLikeProperties::from_state_id(state_id).r#type {
                PistonType::Sticky => &Item::STICKY_PISTON,
                PistonType::Normal => &Item::PISTON,
            }
        }
        b if b == &Block::TALL_SEAGRASS => &Item::SEAGRASS,
        b if b == &Block::BAMBOO_SAPLING => &Item::BAMBOO,
        b if b == &Block::KELP_PLANT => &Item::KELP,
        b if b == &Block::WEEPING_VINES_PLANT => &Item::WEEPING_VINES,
        b if b == &Block::TWISTING_VINES_PLANT => &Item::TWISTING_VINES,
        b if b == &Block::CAVE_VINES_PLANT => &Item::GLOW_BERRIES,
        b if b == &Block::ATTACHED_PUMPKIN_STEM => &Item::PUMPKIN_SEEDS,
        b if b == &Block::ATTACHED_MELON_STEM => &Item::MELON_SEEDS,
        b if b == &Block::BIG_DRIPLEAF_STEM => &Item::BIG_DRIPLEAF,
        _ if block.item_id == 0 => return None,
        _ => return Item::from_id(block.item_id),
    };
    Some(item)
}

fn set_block_state_property(stack: &mut ItemStack, block: &Block, id: BlockStateId, name: &str) {
    let Some(properties) = block.properties(id) else {
        return;
    };
    if let Some(property) = properties
        .to_props()
        .iter()
        .find(|property| property.key_str() == name)
    {
        stack.set_data_component(BlockStateImpl {
            properties: Cow::Owned(vec![(
                Cow::Owned(name.to_owned()),
                Cow::Owned(property.value_str().to_owned()),
            )]),
        });
    }
}

#[must_use]
pub fn clone_item_stack(
    world: &World,
    pos: &BlockPos,
    state_id: BlockStateId,
    include_data: bool,
) -> ItemStack {
    let block = Block::from_state_id(state_id);
    let Some(item) = clone_item(block, state_id) else {
        return ItemStack::EMPTY.clone();
    };
    let mut stack = ItemStack::new(1, item);
    if block == &Block::LIGHT {
        set_block_state_property(&mut stack, block, state_id, "level");
    } else if block == &Block::TEST_BLOCK {
        set_block_state_property(&mut stack, block, state_id, "mode");
    } else if include_data && block.has_tag(&tag::Block::MINECRAFT_BEEHIVES) {
        set_block_state_property(&mut stack, block, state_id, "honey_level");
    } else if (block.has_tag(&tag::Block::MINECRAFT_BANNERS) || block == &Block::DECORATED_POT)
        && let Some(block_entity) = world.get_block_entity(pos)
    {
        // `BannerBlockEntity.getItem` and `createDecoratedPotInstance`, data asked for or not.
        if block != &Block::DECORATED_POT {
            world.collect_kept_components(pos, &mut stack);
        }
        block_entity.collect_item_components(&mut stack);
    }
    stack
}

/// Vanilla `removeComponentsFromTag`: what the components of the picked item already say.
fn remove_components_from_tag(id: &str, nbt: &mut NbtCompound) {
    let keys: &[&str] = match id {
        "minecraft:banner" => &["patterns", "CustomName"],
        "minecraft:beacon" => &["CustomName", "lock"],
        "minecraft:beehive" => &["bees"],
        "minecraft:campfire" | "minecraft:chiseled_bookshelf" | "minecraft:shelf" => &["Items"],
        "minecraft:command_block" => &["CustomName", "conditionMet", "powered"],
        "minecraft:decorated_pot" => &["sherds", "item"],
        "minecraft:enchanting_table" => &["CustomName"],
        "minecraft:sign" | "minecraft:hanging_sign" => &["front_text", "back_text", "is_waxed"],
        "minecraft:skull" => &["profile", "note_block_sound", "custom_name"],
        "minecraft:chest"
        | "minecraft:trapped_chest"
        | "minecraft:barrel"
        | "minecraft:shulker_box"
        | "minecraft:dispenser"
        | "minecraft:dropper"
        | "minecraft:hopper"
        | "minecraft:crafter" => &["CustomName", "lock", "Items", "LootTable", "LootTableSeed"],
        "minecraft:furnace"
        | "minecraft:blast_furnace"
        | "minecraft:smoker"
        | "minecraft:brewing_stand" => &["CustomName", "lock", "Items"],
        _ => &[],
    };
    for key in keys {
        nbt.child_tags.retain(|name, _| name.as_ref() != *key);
    }
}

/// Vanilla `addBlockDataToItem`: the block entity's data and components for a creative pick.
pub fn add_block_data(world: &World, pos: &BlockPos, stack: &mut ItemStack) {
    let Some(block_entity) = world.get_block_entity(pos) else {
        return;
    };
    let mut nbt = NbtCompound::new();
    block_entity.write_nbt(&mut nbt);
    nbt.child_tags.remove("components");
    remove_components_from_tag(block_entity.resource_location(), &mut nbt);
    if nbt.is_empty() {
        stack.remove_data_component(DataComponent::BlockEntityData);
    } else {
        nbt.put_string("id", block_entity.resource_location().to_string());
        stack.set_data_component(BlockEntityDataImpl { nbt });
    }
    world.collect_kept_components(pos, stack);
    block_entity.collect_pick_item_components(stack);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_without_their_own_item_give_the_vanilla_one() {
        for (block, item) in [
            (&Block::POTTED_OAK_SAPLING, &Item::OAK_SAPLING),
            (&Block::CANDLE_CAKE, &Item::CAKE),
            (&Block::RED_CANDLE_CAKE, &Item::CAKE),
            (&Block::KELP_PLANT, &Item::KELP),
            (&Block::TALL_SEAGRASS, &Item::SEAGRASS),
            (&Block::PISTON_HEAD, &Item::PISTON),
            (&Block::ATTACHED_MELON_STEM, &Item::MELON_SEEDS),
            (&Block::WHEAT, &Item::WHEAT_SEEDS),
            (&Block::STONE, &Item::STONE),
        ] {
            assert_eq!(
                clone_item(block, block.default_state.id).map(|item| item.id),
                Some(item.id),
                "{}",
                block.name
            );
        }
        assert!(clone_item(&Block::NETHER_PORTAL, Block::NETHER_PORTAL.default_state.id).is_none());
        assert!(clone_item(&Block::FROSTED_ICE, Block::FROSTED_ICE.default_state.id).is_none());
    }
}
