use std::sync::Arc;
use std::sync::Mutex;

use crate::block::blocks::redstone::block_receives_redstone_power;
use crate::block::blocks::redstone::dispense_behavior::{DispenseBehavior, DispenseContext};
use crate::block::entities::dispenser::DispenserBlockEntity;
use crate::block::registry::BlockActionResult;
use crate::block::{
    BlockBehaviour, GetComparatorOutputArgs, GetScreenHandlerFactoryArgs, NormalUseArgs,
    OnNeighborUpdateArgs, OnPlaceArgs, OnScheduledTickArgs, PlacedArgs,
};
use crate::entity::EntityBase;
use crate::plugin::api::events::block::block_dispense::BlockDispenseEvent;
use crate::plugin::api::events::block::block_failed_dispense::BlockFailedDispenseEvent;
use crate::plugin::api::events::block::block_pre_dispense::BlockPreDispenseEvent;
use crate::world::World;

use pumpkin_data::BlockStateId;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::translation;
use pumpkin_data::world::WorldEvent;
use pumpkin_inventory::Inventory;
use pumpkin_inventory::generic_container_screen_handler::create_generic_3x3;
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_inventory::screen_handler::{
    InventoryPlayer, ScreenHandlerFactory, SharedScreenHandler,
};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::text::TextComponent;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;

struct DispenserScreenFactory(Arc<dyn Inventory>);

impl ScreenHandlerFactory for DispenserScreenFactory {
    fn create_screen_handler(
        &self,
        sync_id: u8,
        player_inventory: &Arc<PlayerInventory>,
        player: &dyn InventoryPlayer,
    ) -> Option<SharedScreenHandler> {
        let handler = create_generic_3x3(sync_id, player_inventory, self.0.clone(), player);
        let screen_handler_arc = Arc::new(Mutex::new(handler));

        Some(screen_handler_arc as SharedScreenHandler)
    }

    fn get_display_name(&self) -> TextComponent {
        pumpkin_macros::translate_cross!(
            translation::java::CONTAINER_DISPENSER,
            translation::bedrock::CONTAINER_DISPENSER
        )
    }
}

#[pumpkin_block("minecraft:dispenser")]
pub struct DispenserBlock;

type DispenserLikeProperties = pumpkin_data::block_properties::DispenserLikeProperties;

impl BlockBehaviour for DispenserBlock {
    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        if let Some(factory) = self.get_screen_handler_factory(GetScreenHandlerFactoryArgs {
            server: args.server,
            world: args.world,
            block: args.block,
            position: args.position,
            player: args.player,
        }) {
            args.player.increment_stat(
                pumpkin_data::statistic::StatisticCategory::Custom,
                pumpkin_data::statistic::CustomStatistic::InspectDispenser as i32,
                1,
            );
            args.player
                .open_handled_screen(factory.as_ref(), Some(*args.position));
        }
        BlockActionResult::Success
    }

    fn get_screen_handler_factory(
        &self,
        args: GetScreenHandlerFactoryArgs<'_>,
    ) -> Option<Box<dyn ScreenHandlerFactory>> {
        let block_entity = args.world.get_block_entity(args.position)?;
        // Vanilla `RandomizableContainer.unpackLootTable` on first open (not for spectators).
        if args.player.gamemode.load() != pumpkin_util::GameMode::Spectator {
            crate::block::blocks::chests::unpack_chest_loot(
                &block_entity,
                args.world,
                args.position,
                Some(args.player),
            );
        }
        let inventory = block_entity.get_inventory()?;
        Some(Box::new(DispenserScreenFactory(inventory)))
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut props = DispenserLikeProperties::default(args.block);
        props.facing = args.player.get_entity().get_facing().opposite();
        props.to_state_id(args.block)
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        let dispenser_block_entity = DispenserBlockEntity::new(*args.position);
        args.world
            .add_block_entity(Arc::new(dispenser_block_entity));
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        let powered = block_receives_redstone_power(args.world, args.position)
            || block_receives_redstone_power(args.world, &args.position.up());

        let mut props =
            DispenserLikeProperties::from_state_id(args.world.get_block_state(args.position).id);

        if powered && !props.triggered {
            args.world
                .schedule_block_tick(args.block, *args.position, 4, TickPriority::Normal);
            props.triggered = true;
            args.world.set_block_state(
                args.position,
                props.to_state_id(args.block),
                BlockFlags::NOTIFY_LISTENERS,
            );
        } else if !powered && props.triggered {
            props.triggered = false;
            args.world.set_block_state(
                args.position,
                props.to_state_id(args.block),
                BlockFlags::NOTIFY_LISTENERS,
            );
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let (_block, state) = args.world.get_block_and_state(args.position);
        if let Some(block_entity) = args.world.get_block_entity(args.position) {
            let Some(dispenser) = block_entity.as_any().downcast_ref::<DispenserBlockEntity>()
            else {
                return;
            };

            // Vanilla `getRandomSlot` unpacks the loot table first.
            crate::block::blocks::chests::unpack_chest_loot(
                &block_entity,
                args.world,
                args.position,
                None,
            );
            if let Some((slot_index, mut item)) = dispenser.get_random_slot() {
                if !may_pick(args.world, args.position, &item, slot_index) {
                    return;
                }
                let props = DispenserLikeProperties::from_state_id(state.id);
                let ctx = DispenseContext {
                    world: args.world,
                    position: args.position,
                    facing: props.facing,
                    inventory: dispenser,
                    slot: slot_index,
                };
                Self::dispense(&ctx, &mut item);
                dispenser.set_stack(slot_index, item);
            } else {
                fail_empty(args.world, args.position);
            }
        }
    }

    fn get_comparator_output(&self, args: GetComparatorOutputArgs<'_>) -> Option<u8> {
        crate::block::container_comparator_output(&args)
    }
}

/// Whether plugins let the dispenser or dropper use the item it picked
/// (Paper `BlockPreDispenseEvent`).
pub(super) fn may_pick(
    world: &Arc<World>,
    position: &BlockPos,
    item: &ItemStack,
    slot: usize,
) -> bool {
    world
        .plugin_event(|| BlockPreDispenseEvent {
            block: *position,
            item: item.clone(),
            slot: i32::try_from(slot).unwrap_or(i32::MAX),
            cancelled: false,
        })
        .is_none_or(|event| !event.cancelled)
}

/// Whether plugins let the block dispense `item`; plays the failure sound when they don't.
pub(super) fn may_dispense(ctx: &DispenseContext<'_>, item: &ItemStack) -> bool {
    let mut event = BlockDispenseEvent::new(*ctx.position, item.item.registry_key.to_string());
    if let Some(server) = ctx.world.server.upgrade() {
        server.plugin_manager.fire_blocking(&server, &mut event);
    }
    if event.cancelled {
        ctx.play_default_failure_sound();
    }
    !event.cancelled
}

/// Vanilla's `dispenseFrom` without an item to dispense (Paper `BlockFailedDispenseEvent`).
pub(super) fn fail_empty(world: &Arc<World>, position: &BlockPos) {
    let play_effect = world
        .plugin_event(|| BlockFailedDispenseEvent {
            block: *position,
            should_play_effect: true,
        })
        .is_none_or(|event| event.should_play_effect);
    if play_effect {
        world.sync_world_event(WorldEvent::SoundDispenserFail, *position, 0);
    }
    world.emit_game_event(GameEvent::BlockActivate.name(), position.to_centered_f64());
}

impl DispenserBlock {
    /// `DispenserBlock.dispenseFrom` once an item was picked.
    fn dispense(ctx: &DispenseContext<'_>, item: &mut ItemStack) {
        if !may_dispense(ctx, item) {
            return;
        }
        DispenseBehavior::dispense(&DispenseBehavior::for_item(ctx.world, item), ctx, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::Entity;
    use crate::entity::ageable::AgeableMob;
    use crate::entity::ai::test_support::world;
    use crate::entity::item::ItemEntity;
    use crate::entity::mob::skeleton::bogged::BoggedSkeletonEntity;
    use crate::entity::mob::sulfur_cube::SulfurCubeEntity;
    use crate::entity::passive::abstract_horse::AbstractHorse;
    use crate::entity::passive::armadillo::ArmadilloEntity;
    use crate::entity::passive::copper_golem::CopperGolemEntity;
    use crate::entity::passive::copper_golem::EQUIPMENT_SLOT_ANTENNA;
    use crate::entity::passive::donkey::DonkeyEntity;
    use crate::entity::passive::snow_golem::SnowGolemEntity;
    use crate::entity::shearable::Shearable;
    use pumpkin_data::block_properties::Facing;
    use pumpkin_data::data_component_impl::SulfurCubeContentImpl;
    use pumpkin_data::entity::EntityType;
    use pumpkin_data::item::Item;
    use pumpkin_util::math::boundingbox::BoundingBox;
    use pumpkin_util::math::vector3::Vector3;

    #[tokio::test]
    async fn dispenser_cuts_leash_connections_before_shearing_the_pumpkin()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let golem = SnowGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::new(1.5, 64.0, 0.5),
            &EntityType::SNOW_GOLEM,
        ));
        let holder = SnowGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::new(8.5, 64.0, 0.5),
            &EntityType::SNOW_GOLEM,
        ));
        let attached = SnowGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::new(10.5, 64.0, 0.5),
            &EntityType::SNOW_GOLEM,
        ));
        let outside = SnowGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::new(17.9, 64.0, 0.5),
            &EntityType::SNOW_GOLEM,
        ));
        world.spawn_entity(golem.clone());
        world.spawn_entity(holder.clone());
        world.spawn_entity(attached.clone());
        world.spawn_entity(outside.clone());
        golem
            .get_entity()
            .attach_leash(&(holder as Arc<dyn EntityBase>));
        let golem_base: Arc<dyn EntityBase> = golem.clone();
        attached.get_entity().attach_leash(&golem_base);
        outside.get_entity().attach_leash(&golem_base);
        let position = BlockPos::new(0, 64, 0);
        let ctx = DispenseContext {
            world: &world,
            position: &position,
            facing: Facing::East,
            inventory: &DispenserBlockEntity::new(position),
            slot: 0,
        };
        let mut shears = ItemStack::new(1, &Item::SHEARS);
        DispenserBlock::dispense(&ctx, &mut shears);
        assert!(golem.has_pumpkin());
        assert!(golem.get_entity().get_leash_holder().is_none());
        assert!(attached.get_entity().get_leash_holder().is_none());
        assert!(outside.get_entity().get_leash_holder().is_some());
        assert_eq!(shears.get_damage(), 1);
        let leads: usize = world
            .entities
            .load()
            .iter()
            .filter_map(|entity| entity.cast_any().downcast_ref::<ItemEntity>())
            .map(|item| {
                let stack = item.get_item_stack().lock().unwrap();
                if stack.item == &Item::LEAD {
                    usize::from(stack.item_count)
                } else {
                    0
                }
            })
            .sum();
        assert_eq!(leads, 2);
        DispenserBlock::dispense(&ctx, &mut shears);
        assert!(!golem.has_pumpkin());
        assert_eq!(shears.get_damage(), 2);
        world.level.shutdown().await;
        Ok(())
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn fire_dispenser(
        world: &Arc<World>,
        pos: BlockPos,
        facing: Facing,
        stack: ItemStack,
    ) -> ItemStack {
        let dispenser = DispenserBlockEntity::new(pos);
        dispenser.set_stack(0, stack);
        let mut dispensed = dispenser.get_stack(0);
        let ctx = DispenseContext {
            world,
            position: &pos,
            facing,
            inventory: &dispenser,
            slot: 0,
        };
        DispenserBlock::dispense(&ctx, &mut dispensed);
        dispenser.set_stack(0, dispensed);
        dispenser.get_stack(0)
    }

    #[tokio::test]
    async fn dispenser_sulfur_cube_swallows_tnt_primes_with_flint_and_shears() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let dispenser_pos = BlockPos::new(0, 64, 0);
        let target_pos = BlockPos::new(0, 64, 1);

        let cube = SulfurCubeEntity::new(Entity::new(
            world.clone(),
            target_pos.to_centered_f64(),
            &EntityType::SULFUR_CUBE,
        ));
        cube.set_size(2, true);
        world.spawn_entity(cube.clone());

        // Dispensing TNT into an adult SulfurCube feeds TNT to the cube instead of spawning PrimedTnt
        let remaining_tnt = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(2, &Item::TNT),
        );
        assert_eq!(remaining_tnt.item_count, 1);
        assert!(cube.has_body_item());
        assert!(cube.can_explode());
        let has_primed_tnt = world
            .get_entities_at_box(&BoundingBox::from_block(&target_pos).expand_all(2.0))
            .iter()
            .any(|e| e.get_entity().entity_type == &EntityType::TNT);
        assert!(!has_primed_tnt);

        // Dispensing Shears ejects the body item from the SulfurCube and damages shears by 1
        let remaining_shears = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(1, &Item::SHEARS),
        );
        assert!(!cube.has_body_item());
        assert_eq!(remaining_shears.get_damage(), 1);

        // Dispensing TNT again and then Flint & Steel primes the SulfurCube
        let _ = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(1, &Item::TNT),
        );
        assert!(cube.can_explode());
        let remaining_flint = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(1, &Item::FLINT_AND_STEEL),
        );
        assert!(cube.is_primed());
        assert_eq!(remaining_flint.get_damage(), 1);

        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn dispenser_shears_bogged_copper_golem_snow_golem_and_leash() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let dispenser_pos = BlockPos::new(10, 64, 0);
        let target_pos = BlockPos::new(10, 64, 1);

        let bogged = BoggedSkeletonEntity::new(Entity::new(
            world.clone(),
            target_pos.to_centered_f64(),
            &EntityType::BOGGED,
        ));
        world.spawn_entity(bogged.clone());
        assert!(!bogged.is_sheared());
        let shears = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(1, &Item::SHEARS),
        );
        assert!(bogged.is_sheared());
        assert_eq!(shears.get_damage(), 1);
        bogged.get_entity().remove();

        let golem = CopperGolemEntity::new(Entity::new(
            world.clone(),
            target_pos.to_centered_f64(),
            &EntityType::COPPER_GOLEM,
        ));
        golem
            .mob_entity
            .set_item_slot(&EQUIPMENT_SLOT_ANTENNA, ItemStack::new(1, &Item::POPPY));
        world.spawn_entity(golem.clone());
        assert!(golem.ready_for_shearing());
        let shears = fire_dispenser(&world, dispenser_pos, Facing::South, shears);
        assert!(!golem.ready_for_shearing());
        assert_eq!(shears.get_damage(), 2);

        // Leash golem to snow golem and verify shears snip the leash first before shearing pumpkin
        let snow_golem = SnowGolemEntity::new(Entity::new(
            world.clone(),
            target_pos.to_centered_f64(),
            &EntityType::SNOW_GOLEM,
        ));
        world.spawn_entity(snow_golem.clone());
        snow_golem.get_entity().leash_to(golem.clone());
        assert!(snow_golem.get_entity().is_leashed());

        let shears = fire_dispenser(&world, dispenser_pos, Facing::South, shears);
        assert!(!snow_golem.get_entity().is_leashed());
        assert!(snow_golem.has_pumpkin());
        assert_eq!(shears.get_damage(), 3);

        let shears = fire_dispenser(&world, dispenser_pos, Facing::South, shears);
        assert!(!snow_golem.has_pumpkin());
        assert_eq!(shears.get_damage(), 4);

        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn dispenser_chest_brush_colored_eggs_and_sulfur_cube_bucket() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let dispenser_pos = BlockPos::new(20, 64, 0);
        let target_pos = BlockPos::new(20, 64, 1);

        // Tamed donkey receives chest from dispenser
        let donkey = DonkeyEntity::new(Entity::new(
            world.clone(),
            target_pos.to_centered_f64(),
            &EntityType::DONKEY,
        ));
        donkey.set_tamed(true);
        world.spawn_entity(donkey.clone());
        let remaining_chest = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(2, &Item::CHEST),
        );
        assert!(donkey.has_chest());
        assert_eq!(remaining_chest.item_count, 1);
        donkey.get_entity().remove();

        // Baby armadillo is skipped; adult armadillo is brushed and damages brush by 16
        let baby_armadillo = ArmadilloEntity::new(Entity::new(
            world.clone(),
            target_pos.to_centered_f64(),
            &EntityType::ARMADILLO,
        ));
        baby_armadillo.set_baby(true);
        world.spawn_entity(baby_armadillo.clone());
        let untouched_brush = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(1, &Item::BRUSH),
        );
        assert_eq!(untouched_brush.get_damage(), 0);

        let adult_armadillo = ArmadilloEntity::new(Entity::new(
            world.clone(),
            target_pos.to_centered_f64(),
            &EntityType::ARMADILLO,
        ));
        world.spawn_entity(adult_armadillo.clone());
        let used_brush = fire_dispenser(&world, dispenser_pos, Facing::South, untouched_brush);
        assert_eq!(used_brush.get_damage(), 16);
        baby_armadillo.get_entity().remove();
        adult_armadillo.get_entity().remove();

        // Blue egg launches EggEntity carrying Item::BLUE_EGG
        let remaining_eggs = fire_dispenser(
            &world,
            dispenser_pos,
            Facing::South,
            ItemStack::new(2, &Item::BLUE_EGG),
        );
        assert_eq!(remaining_eggs.item_count, 1);
        let launched_egg = world
            .get_entities_at_box(&BoundingBox::from_block(&target_pos).expand_all(2.0))
            .into_iter()
            .find(|e| e.get_entity().entity_type == &EntityType::EGG);
        assert!(launched_egg.is_some());

        // Sulfur cube bucket spawns SulfurCube with stored body item and returns empty bucket
        let mut bucket = ItemStack::new(1, &Item::SULFUR_CUBE_BUCKET);
        bucket.set_data_component(SulfurCubeContentImpl {
            item: ItemStack::new(1, &Item::TNT),
        });
        let result_bucket = fire_dispenser(&world, dispenser_pos, Facing::South, bucket);
        assert_eq!(result_bucket.item.id, Item::BUCKET.id);
        let spawned_cube = world
            .get_entities_at_box(&BoundingBox::from_block(&target_pos).expand_all(2.0))
            .into_iter()
            .find_map(|e| {
                e.cast_any()
                    .downcast_ref::<SulfurCubeEntity>()
                    .map(|c| (c.has_body_item(), c.can_explode()))
            });
        assert_eq!(spawned_cube, Some((true, true)));

        world.level.shutdown().await;
        Ok(())
    }
}
