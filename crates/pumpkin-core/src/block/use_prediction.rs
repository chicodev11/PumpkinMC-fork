//! Whether right clicking a block uses the click (vanilla `useWithoutItem` consuming the
//! action), without running the use. Lets plugins tell a click that opens a chest from one that
//! places against it.

use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockDirection, BlockStateId};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::world::World;

/// The value of property `name` of `state`, as vanilla names it.
fn property(block: &Block, state: BlockStateId, name: &str) -> Option<&'static str> {
    block
        .properties(state)?
        .to_props()
        .into_iter()
        .find(|prop| prop.key().to_str() == name)
        .map(pumpkin_data::Property::value_str)
}

fn is(block: &Block, state: BlockStateId, name: &str, value: &str) -> bool {
    property(block, state, name) == Some(value)
}

const fn axis_of(direction: BlockDirection) -> u8 {
    match direction {
        BlockDirection::Down | BlockDirection::Up => 0,
        BlockDirection::North | BlockDirection::South => 1,
        BlockDirection::West | BlockDirection::East => 2,
    }
}

fn direction_named(name: &str) -> Option<BlockDirection> {
    Some(match name {
        "down" => BlockDirection::Down,
        "up" => BlockDirection::Up,
        "north" => BlockDirection::North,
        "south" => BlockDirection::South,
        "west" => BlockDirection::West,
        "east" => BlockDirection::East,
        _ => return None,
    })
}

/// Whether the block at `pos` would use a right click itself.
///
/// The click is by `player` on `face`, hitting `cursor` (relative to the block): vanilla
/// `ServerPlayerGameMode.useItemOn` reaching `useWithoutItem` and that consuming the action.
/// A sneaking player holding an item never uses the block. Custom blocks count as using the
/// click when they registered a `use` callback.
///
/// The rules follow every 26.3 `useWithoutItem` override; blocks that only react to an item in
/// hand (`useItemOn`: cauldrons, campfires, ...) are not covered.
#[must_use]
pub fn uses_click_without_item(
    world: &World,
    player: &Player,
    pos: &BlockPos,
    face: BlockDirection,
    cursor: Vector3<f64>,
) -> bool {
    if player.get_entity().is_sneaking() {
        let inventory = player.inventory();
        if !inventory.held_item().is_empty() || !inventory.off_hand_item().is_empty() {
            return false;
        }
    }
    let (block, state) = world.get_block_and_state_id(pos);
    if pumpkin_data::custom_block::block_info(block.id).is_some() {
        return crate::block::custom::has_callback(block, crate::block::custom::callback::USE);
    }
    let name = block.name;

    // Menus and toggles that always consume the click.
    if block.has_tag(&tag::Block::MINECRAFT_BEDS)
        || block.has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES)
        || block.has_tag(&tag::Block::MINECRAFT_ANVIL)
        || block.has_tag(&tag::Block::MINECRAFT_COPPER_CHESTS)
        || block.has_tag(&tag::Block::MINECRAFT_BUTTONS)
        || block.has_tag(&tag::Block::MINECRAFT_FENCE_GATES)
        || block.has_tag(&tag::Block::MINECRAFT_FLOWER_POTS)
        || block.has_tag(&tag::Block::MINECRAFT_ALL_SIGNS)
    {
        return true;
    }
    match name {
        "furnace" | "blast_furnace" | "smoker" | "barrel" | "beacon" | "brewing_stand"
        | "crafter" | "enchanting_table" | "dispenser" | "dropper" | "hopper" | "chest"
        | "trapped_chest" | "ender_chest" | "cartography_table" | "crafting_table"
        | "smithing_table" | "loom" | "stonecutter" | "grindstone" | "lectern"
        | "decorated_pot" | "dragon_egg" | "note_block" | "lever" | "light" | "flower_pot" => {
            return true;
        }
        // `CakeBlock.eat` / `CandleCakeBlock`: only a player who can eat.
        "cake" => return player.can_eat(false),
        "cave_vines" | "cave_vines_plant" => return is(block, state, "berries", "true"),
        "sweet_berry_bush" => {
            return property(block, state, "age")
                .and_then(|age| age.parse::<u8>().ok())
                .is_some_and(|age| age > 1);
        }
        "composter" => return is(block, state, "level", "8"),
        "respawn_anchor" => return !is(block, state, "charges", "0"),
        "jukebox" => return is(block, state, "has_record", "true"),
        "comparator" | "repeater" | "daylight_detector" => return player.may_build(),
        "redstone_wire" => {
            if !player.may_build() {
                return false;
            }
            let sides = ["north", "east", "south", "west"]
                .map(|side| property(block, state, side).is_some_and(|value| value != "none"));
            // `isCross` or `isDot`.
            return sides.iter().all(|connected| *connected)
                || sides.iter().all(|connected| !connected);
        }
        "command_block"
        | "chain_command_block"
        | "repeating_command_block"
        | "structure_block"
        | "jigsaw"
        | "test_block"
        | "test_instance_block" => {
            return player.can_use_game_master_blocks();
        }
        // `ChiseledBookShelfBlock.getHitSlot`: only the front face has slots.
        "chiseled_bookshelf" => {
            return property(block, state, "facing").and_then(direction_named) == Some(face);
        }
        // `BellBlock.isProperHit`.
        "bell" => {
            if axis_of(face) == 0 || cursor.y > 0.8124 {
                return false;
            }
            let Some(facing) = property(block, state, "facing").and_then(direction_named) else {
                return false;
            };
            return match property(block, state, "attachment") {
                Some("floor") => axis_of(facing) == axis_of(face),
                Some("single_wall" | "double_wall") => axis_of(facing) != axis_of(face),
                Some("ceiling") => true,
                _ => false,
            };
        }
        _ => {}
    }
    if block.has_tag(&tag::Block::MINECRAFT_CANDLE_CAKES) {
        return player.can_eat(false);
    }
    // `BlockSetType.canOpenByHand`: every door and trapdoor but the iron ones.
    if block.has_tag(&tag::Block::MINECRAFT_DOORS)
        || block.has_tag(&tag::Block::MINECRAFT_TRAPDOORS)
    {
        return name != "iron_door" && name != "iron_trapdoor";
    }
    // `FenceBlock`: `LeadItem.bindPlayerMobs` ties the player's leashed mobs to it.
    if block.has_tag(&tag::Block::MINECRAFT_FENCES) {
        return !crate::entity::leashable_in_area(world, pos.to_centered_f64(), player.entity_id())
            .is_empty();
    }
    false
}
