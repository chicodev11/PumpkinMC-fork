use crate::block::registry::BlockActionResult;
use std::sync::Arc;

use crate::entity::Entity;
use crate::entity::decoration::cushion::CushionEntity;
use crate::entity::player::Player;
use crate::item::{ItemBehaviour, ItemMetadata};
use crate::server::Server;
use pumpkin_data::entity::EntityType;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, BlockDirection};
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

pub struct CushionItem;

impl ItemMetadata for CushionItem {
    fn ids() -> Box<[u16]> {
        [
            Item::WHITE_CUSHION.id,
            Item::ORANGE_CUSHION.id,
            Item::MAGENTA_CUSHION.id,
            Item::LIGHT_BLUE_CUSHION.id,
            Item::YELLOW_CUSHION.id,
            Item::LIME_CUSHION.id,
            Item::PINK_CUSHION.id,
            Item::GRAY_CUSHION.id,
            Item::LIGHT_GRAY_CUSHION.id,
            Item::CYAN_CUSHION.id,
            Item::PURPLE_CUSHION.id,
            Item::BLUE_CUSHION.id,
            Item::BROWN_CUSHION.id,
            Item::GREEN_CUSHION.id,
            Item::RED_CUSHION.id,
            Item::BLACK_CUSHION.id,
        ]
        .into()
    }
}

impl ItemBehaviour for CushionItem {
    fn use_on_block(
        &self,
        item: &mut ItemStack,
        player: &Player,
        location: BlockPos,
        face: BlockDirection,
        cursor_pos: Vector3<f32>,
        _block: &Block,
        _server: &Server,
    ) -> BlockActionResult {
        let world = player.world();
        // `recalculateContextForSpecialCollisionShapes`: on a block whose collision shape is
        // lower than its outline (cauldrons, ...), the click is traced again against the
        // collision shape.
        let mut click = location.0.to_f64() + cursor_pos.to_f64();
        let mut face = face;
        let (clicked_block, clicked_state) = world.get_block_and_state(&location);
        if clicked_block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_CUSHION_USES_COLLISION_SHAPE)
        {
            let ray_from = player.eye_position();
            let ray = click - ray_from;
            let ray_to = click + ray.normalize() * 0.001;
            if let Some(hit) = pumpkin_world::clip::clip_block_collision_shape(
                clicked_state,
                &location,
                ray_from,
                ray_to,
            ) {
                click = hit.location;
                face = hit.direction;
            }
        }
        if face != BlockDirection::Up {
            return BlockActionResult::Fail;
        }

        // `BlockPlaceContext.getClickedPos`
        let (block, state) = world.get_block_and_state(&location);
        let target_pos = if crate::block::registry::can_replace_with_other_block(block, state) {
            location
        } else {
            location.offset(face.to_offset())
        };
        // `Vec3.atCenterOfWithY(blockPos, clickLocation.y)`
        let bottom_center = Vector3::new(
            f64::from(target_pos.0.x) + 0.5,
            click.y,
            f64::from(target_pos.0.z) + 0.5,
        );

        let dimensions = EntityType::CUSHION.dimension;
        let width = f64::from(dimensions[0]);
        let height = f64::from(dimensions[1]);
        let bounding_box = BoundingBox::new(
            Vector3::new(
                bottom_center.x - width / 2.0,
                bottom_center.y,
                bottom_center.z - width / 2.0,
            ),
            Vector3::new(
                bottom_center.x + width / 2.0,
                bottom_center.y + height,
                bottom_center.z + width / 2.0,
            ),
        );

        // Vanilla `CushionItem.useOn`
        if !CushionEntity::can_be_placed_at(&world, &bounding_box)
            || world.get_entities_at_box(&bounding_box).iter().any(|e| {
                let e = e.get_entity();
                e.entity_type == &EntityType::CUSHION && !e.is_removed()
            })
        {
            return BlockActionResult::Fail;
        }

        // `Direction.fromYRot(rotation).toYRot()`
        let (player_yaw, _) = player.rotation();
        let rotation = (((player_yaw / 90.0 + 0.5).floor() as i32) & 3) as f32 * 90.0;
        let entity = Entity::new(world.clone(), bottom_center, &EntityType::CUSHION);
        let cushion = Arc::new(CushionEntity::new(
            entity,
            CushionEntity::color_from_stack(item),
        ));
        // `EntityType.createDefaultStackConfig`: the item's name and its `entity_data`.
        crate::item::items::spawn_egg::apply_entity_variant(item, cushion.as_ref(), Some(player));
        // `snapTo` after the stack config, like vanilla.
        cushion.entity.set_pos(bottom_center);
        cushion.entity.last_pos.store(bottom_center);
        cushion.entity.set_rotation(rotation, 0.0);
        world.spawn_entity(cushion.clone());
        cushion.destroy_if_in_fire(cushion.as_ref());

        let pos = cushion.entity.pos.load();
        if !cushion.entity.is_silent() {
            world.play_sound_fine(
                Sound::EntityCushionPlace,
                SoundCategory::Blocks,
                &pos,
                0.75,
                0.8,
            );
        }
        world.emit_game_event_with_context(
            GameEvent::EntityPlace.name(),
            pos,
            &crate::world::game_event::GameEventContext {
                source_entity: Some(player),
            },
        );
        item.decrement_unless_creative(player.gamemode.load(), 1);
        BlockActionResult::Success
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
