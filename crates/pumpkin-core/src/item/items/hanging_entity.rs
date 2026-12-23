use std::any::Any;
use std::sync::Arc;

use crate::block::registry::BlockActionResult;
use crate::entity::decoration::item_frame::ItemFrameEntity;
use crate::entity::decoration::painting::PaintingEntity;
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase};
use crate::item::items::spawn_egg::apply_entity_variant;
use crate::item::{ItemBehaviour, ItemMetadata};
use crate::server::Server;
use crate::world::game_event::GameEventContext;
use pumpkin_data::entity::EntityType;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_data::{Block, BlockDirection};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

pub struct HangingEntityItem;

impl ItemMetadata for HangingEntityItem {
    fn ids() -> Box<[u16]> {
        [
            Item::PAINTING.id,
            Item::ITEM_FRAME.id,
            Item::GLOW_ITEM_FRAME.id,
        ]
        .into()
    }
}

impl ItemBehaviour for HangingEntityItem {
    fn use_on_block(
        &self,
        item: &mut ItemStack,
        player: &Player,
        location: BlockPos,
        face: BlockDirection,
        _cursor_pos: Vector3<f32>,
        _block: &Block,
        _server: &Server,
    ) -> BlockActionResult {
        let world = player.world();
        let target_pos = location.offset(face.to_offset());
        // `HangingEntityItem.mayPlace`; item frames can also face up and down
        let is_painting = item.item == &Item::PAINTING;
        if (if is_painting {
            !face.is_horizontal()
        } else {
            !world.is_in_build_limit(target_pos)
        }) || !player.may_use_item_at(&target_pos, face, item)
        {
            return BlockActionResult::Fail;
        }

        let entity = |entity_type| Entity::new(world.clone(), target_pos.0.to_f64(), entity_type);
        let (hanging, sound, can_be_placed): (Arc<dyn EntityBase>, _, _) = if is_painting {
            let painting = PaintingEntity::facing(entity(&EntityType::PAINTING), face);
            if !painting.choose_variant() {
                return BlockActionResult::Consume;
            }
            apply_entity_variant(item, &painting, Some(player));
            let can_be_placed = painting.can_be_placed();
            (
                Arc::new(painting),
                Sound::EntityPaintingPlace,
                can_be_placed,
            )
        } else {
            let frame = ItemFrameEntity::new(entity(if item.item == &Item::GLOW_ITEM_FRAME {
                &EntityType::GLOW_ITEM_FRAME
            } else {
                &EntityType::ITEM_FRAME
            }));
            frame.set_facing(face);
            apply_entity_variant(item, &frame, Some(player));
            let (sound, can_be_placed) = (frame.get_place_sound(), frame.can_be_placed());
            (Arc::new(frame), sound, can_be_placed)
        };
        if !can_be_placed {
            return BlockActionResult::Consume;
        }
        if fire_hanging_place(&world, hanging.clone(), player, location, face) {
            return BlockActionResult::Fail;
        }
        hanging.get_entity().play_sound(sound);
        world.emit_game_event_with_context(
            GameEvent::EntityPlace.name(),
            hanging.get_entity().pos.load(),
            &GameEventContext {
                source_entity: Some(player),
            },
        );
        world.spawn_entity(hanging);
        item.decrement_unless_creative(player.gamemode.load(), 1);
        BlockActionResult::Success
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Bukkit `HangingPlaceEvent`; `true` when a plugin cancelled the placement.
fn fire_hanging_place(
    world: &Arc<crate::world::World>,
    entity: Arc<dyn crate::entity::EntityBase>,
    player: &Player,
    support: BlockPos,
    face: BlockDirection,
) -> bool {
    let mut event = crate::plugin::api::events::hanging::hanging_place::HangingPlaceEvent::new(
        entity,
        world.get_player_by_id(player.entity_id()),
        support,
        face,
    );
    world.fire_plugin_event(&mut event)
}
