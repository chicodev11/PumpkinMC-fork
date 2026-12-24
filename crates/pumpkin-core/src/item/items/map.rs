use crate::block::registry::BlockActionResult;
use crate::entity::player::Player;
use crate::item::ItemBehaviour;
use crate::item::ItemMetadata;
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::DataComponentImpl;
use pumpkin_data::data_component_impl::MapIdImpl;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::statistic::StatisticCategory;
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_util::{GameMode, Hand};
use std::any::Any;

pub struct MapItem;

impl ItemMetadata for MapItem {
    fn ids() -> Box<[u16]> {
        [Item::MAP.id].into()
    }
}

impl ItemBehaviour for MapItem {
    fn normal_use(&self, item: &Item, player: &Player) -> BlockActionResult {
        self.normal_use_with_hand(item, player, 0.0, 0.0, Hand::Right)
    }

    fn normal_use_with_hand(
        &self,
        item: &Item,
        player: &Player,
        _yaw: f32,
        _pitch: f32,
        hand: Hand,
    ) -> BlockActionResult {
        let Some(server) = player.world().server.upgrade() else {
            return BlockActionResult::Pass;
        };

        let inventory = player.inventory();
        let mut hand_stack = inventory.get_stack_in_hand(hand);
        if hand_stack.is_empty() || hand_stack.item.id != item.id {
            return BlockActionResult::Pass;
        }

        let pos = player.position();
        player.world().play_sound(
            Sound::UiCartographyTableTakeResult,
            SoundCategory::Players,
            &pos,
        );

        // Vanilla `EmptyMapItem.use`: `MapItem.create(level, blockX, blockZ, 0, true, false)`.
        let map_id = server.map_manager.create_map(
            pos.x.floor(),
            pos.z.floor(),
            0,
            true,
            false,
            player.world().dimension.minecraft_name,
        );
        player.world().notify_plugins(
            &mut crate::plugin::api::events::server::map_initialize::MapInitializeEvent { map_id },
        );

        let mut filled_map = ItemStack::new(1, &Item::FILLED_MAP);
        filled_map.patch.push((
            DataComponent::MapId,
            Some(MapIdImpl { id: map_id }.to_dyn()),
        ));
        // Paper `PlayerMapFilledEvent`: plugins may hand out another item
        if let Some(event) = player.plugin_event(|player| {
            crate::plugin::api::events::player::player_map_filled::PlayerMapFilledEvent {
                player,
                original_item: hand_stack.clone(),
                created_map: filled_map.clone(),
            }
        }) {
            filled_map = event.created_map;
        }

        let slot_index = match hand {
            Hand::Right => inventory.get_selected_slot() as usize,
            Hand::Left => PlayerInventory::OFF_HAND_SLOT,
        };
        let gamemode = player.gamemode.load();
        if hand_stack.item_count == 1 && gamemode != GameMode::Creative {
            inventory.set_stack_in_hand(hand, filled_map.clone());
            player.sync_hand_slot(slot_index, filled_map);
        } else {
            hand_stack.decrement_unless_creative(gamemode, 1);
            inventory.set_stack_in_hand(hand, hand_stack.clone());
            player.sync_hand_slot(slot_index, hand_stack);
            let mut stack_to_give = filled_map;
            let was_added = player.add_item(&mut stack_to_give);
            if !was_added && !stack_to_give.is_empty() {
                player.drop_item(stack_to_give);
            }
        }
        player.increment_stat(StatisticCategory::Used, i32::from(item.id), 1);
        BlockActionResult::Success
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Vanilla `MapItem.useOn`: a filled map used on a banner toggles its marker.
pub struct FilledMapItem;

impl ItemMetadata for FilledMapItem {
    fn ids() -> Box<[u16]> {
        // Vanilla registers every treasure map item as a `MapItem` too (`Items.mapProperties`).
        [
            Item::FILLED_MAP.id,
            Item::OCEAN_MONUMENT_MAP.id,
            Item::WOODLAND_MANSION_MAP.id,
            Item::BURIED_TRIAL_CHAMBERS_MAP.id,
            Item::JUNGLE_PYRAMID_MAP.id,
            Item::SWAMP_HUT_MAP.id,
            Item::DESERT_VILLAGE_MAP.id,
            Item::PLAINS_VILLAGE_MAP.id,
            Item::SAVANNA_VILLAGE_MAP.id,
            Item::SNOWY_VILLAGE_MAP.id,
            Item::TAIGA_VILLAGE_MAP.id,
            Item::BURIED_TREASURE_MAP.id,
            Item::BURIED_ANCIENT_CITY_MAP.id,
            Item::BURIED_MINESHAFT_MAP.id,
            Item::DESERT_PYRAMID_MAP.id,
            Item::ABANDONED_CAMP_MAP.id,
            Item::WARM_OCEAN_RUINS_MAP.id,
        ]
        .into()
    }
}

impl ItemBehaviour for FilledMapItem {
    fn use_on_block(
        &self,
        item: &mut ItemStack,
        player: &Player,
        location: pumpkin_util::math::position::BlockPos,
        _face: pumpkin_data::BlockDirection,
        _cursor_pos: pumpkin_util::math::vector3::Vector3<f32>,
        block: &pumpkin_data::Block,
        server: &crate::server::Server,
    ) -> crate::block::registry::BlockActionResult {
        use crate::block::registry::BlockActionResult;
        use pumpkin_data::tag::{self, Taggable};
        if !block.has_tag(&tag::Block::MINECRAFT_BANNERS) {
            return BlockActionResult::Pass;
        }
        let Some(map) = item
            .get_data_component::<MapIdImpl>()
            .and_then(|id| server.map_manager.get_map(id.id))
        else {
            return BlockActionResult::Success;
        };
        let toggled = map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .toggle_banner(&player.world(), &location);
        if toggled {
            BlockActionResult::Success
        } else {
            BlockActionResult::Fail
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
