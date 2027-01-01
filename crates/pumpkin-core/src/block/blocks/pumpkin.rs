use crate::block::UseWithItemArgs;
use crate::block::registry::BlockActionResult;
use crate::entity::Entity;
use crate::entity::item::ItemEntity;
use pumpkin_data::Block;
use pumpkin_data::block_properties::WallTorchLikeProperties;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::BlockFlags;
use std::sync::Arc;

#[pumpkin_block("minecraft:pumpkin")]
pub struct PumpkinBlock;

impl crate::block::BlockBehaviour for PumpkinBlock {
    fn use_with_item(&self, args: UseWithItemArgs<'_>) -> BlockActionResult {
        if args.item_stack.item != &Item::SHEARS {
            return BlockActionResult::PassToDefaultBlockAction;
        }
        let mut props = WallTorchLikeProperties::default(&Block::CARVED_PUMPKIN);
        props.facing = args.hit.face.to_horizontal_facing().unwrap_or_else(|| {
            args.player
                .living_entity
                .entity
                .get_horizontal_facing()
                .opposite()
        });
        let drop_pos = args.position.to_centered_f64();
        let drops = args
            .world
            .get_loot_table("minecraft:carve/pumpkin")
            .map_or_else(
                || vec![ItemStack::new(4, &Item::PUMPKIN_SEEDS)],
                |handle| {
                    let params = crate::world::loot::LootContextParameters {
                        world: Some(args.world),
                        position: Some(drop_pos),
                        block_state: Some(pumpkin_data::BlockState::from_id(
                            args.world.get_block_state_id(args.position),
                        )),
                        interacting_entity: Some(
                            args.player.as_ref() as &dyn crate::entity::EntityBase
                        ),
                        tool: Some(args.item_stack.clone()),
                        ..Default::default()
                    };
                    crate::world::loot::generate_loot_from_handle(&handle, 0, &params)
                },
            );
        // Paper `PlayerShearBlockEvent`: change the drops or cancel the carving
        let drops = match args.player.plugin_event(|player| {
            crate::plugin::api::events::player::player_shear_block::PlayerShearBlockEvent {
                player,
                block: *args.position,
                item: args.item_stack.clone(),
                hand: crate::entity::player::Player::equipment_slot_name(args.equipment_slot)
                    .to_string(),
                drops: drops.clone(),
                cancelled: false,
            }
        }) {
            Some(event) if event.cancelled => return BlockActionResult::PassToDefaultBlockAction,
            Some(event) => event.drops,
            None => drops,
        };
        args.world.play_sound(
            pumpkin_data::sound::Sound::BlockPumpkinCarve,
            pumpkin_data::sound::SoundCategory::Blocks,
            &args.position.to_centered_f64(),
        );
        args.world.set_block_state(
            args.position,
            props.to_state_id(&Block::CARVED_PUMPKIN),
            BlockFlags::NOTIFY_ALL,
        );
        for drop_stack in drops {
            let direction = props.facing.to_offset();
            let (step_x, step_z) = (f64::from(direction.x), f64::from(direction.z));
            let seed_pos =
                args.position
                    .to_f64()
                    .add_raw(step_x * 0.65 + 0.5, 0.1, step_z * 0.65 + 0.5);
            let velocity = Vector3::new(
                step_x * 0.05 + (rand::random::<f64>() * 0.02),
                0.05,
                step_z * 0.05 + (rand::random::<f64>() * 0.02),
            );
            let entity = Entity::new(args.world.clone(), seed_pos, &EntityType::ITEM);
            let item_entity = Arc::new(ItemEntity::new_with_velocity(
                entity, drop_stack, velocity, 0,
            ));
            args.world.spawn_entity(item_entity);
        }
        args.player.damage_item_in_slot(args.equipment_slot, 1);
        args.world.emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::Shear.name(),
            args.position.to_centered_f64(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(args.player.as_ref() as &dyn crate::entity::EntityBase),
            },
        );
        args.player.increment_stat(
            pumpkin_data::statistic::StatisticCategory::Used,
            i32::from(Item::SHEARS.id),
            1,
        );
        BlockActionResult::Success
    }
}
