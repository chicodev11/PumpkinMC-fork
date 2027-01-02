use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::{
    entity::{EntityBase, player::Player, r#type::from_type},
    item::{ItemBehaviour, ItemMetadata},
};
use pumpkin_data::{
    Block, BlockDirection, BlockState,
    data_component_impl::{
        BucketEntityDataImpl, CustomNameImpl, EquipmentSlot, SulfurCubeContentImpl,
    },
    entity::EntityType,
    fluid::Fluid,
    game_event::GameEvent,
    item::Item,
    item_stack::ItemStack,
    sound::{Sound, SoundCategory},
    statistic::StatisticCategory,
    tag::{self, Taggable},
};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::{
    GameMode, Hand,
    math::{position::BlockPos, vector3::Vector3},
};
use pumpkin_world::world::BlockFlags;
use uuid::Uuid;

use crate::world::World;

pub struct EmptyBucketItem;
pub struct FilledBucketItem;
pub struct MilkBucketItem;

impl ItemMetadata for EmptyBucketItem {
    fn ids() -> Box<[u16]> {
        [Item::BUCKET.id].into()
    }
}

impl ItemMetadata for FilledBucketItem {
    fn ids() -> Box<[u16]> {
        [
            Item::WATER_BUCKET.id,
            Item::LAVA_BUCKET.id,
            Item::POWDER_SNOW_BUCKET.id,
            Item::AXOLOTL_BUCKET.id,
            Item::COD_BUCKET.id,
            Item::SALMON_BUCKET.id,
            Item::TROPICAL_FISH_BUCKET.id,
            Item::PUFFERFISH_BUCKET.id,
            Item::TADPOLE_BUCKET.id,
            Item::SULFUR_CUBE_BUCKET.id,
        ]
        .into()
    }
}

impl ItemMetadata for MilkBucketItem {
    fn ids() -> Box<[u16]> {
        [Item::MILK_BUCKET.id].into()
    }
}

const fn get_mob_for_bucket(item: &Item) -> Option<(&'static EntityType, Sound)> {
    if item.id == Item::AXOLOTL_BUCKET.id {
        Some((&EntityType::AXOLOTL, Sound::ItemBucketEmptyAxolotl))
    } else if item.id == Item::COD_BUCKET.id {
        Some((&EntityType::COD, Sound::ItemBucketEmptyFish))
    } else if item.id == Item::SALMON_BUCKET.id {
        Some((&EntityType::SALMON, Sound::ItemBucketEmptyFish))
    } else if item.id == Item::TROPICAL_FISH_BUCKET.id {
        Some((&EntityType::TROPICAL_FISH, Sound::ItemBucketEmptyFish))
    } else if item.id == Item::PUFFERFISH_BUCKET.id {
        Some((&EntityType::PUFFERFISH, Sound::ItemBucketEmptyFish))
    } else if item.id == Item::TADPOLE_BUCKET.id {
        Some((&EntityType::TADPOLE, Sound::ItemBucketEmptyTadpole))
    } else if item.id == Item::SULFUR_CUBE_BUCKET.id {
        Some((&EntityType::SULFUR_CUBE, Sound::ItemBucketEmptySulfurCube))
    } else {
        None
    }
}

const fn get_empty_sound(item: &Item) -> Sound {
    if let Some((_, sound)) = get_mob_for_bucket(item) {
        sound
    } else if item.id == Item::LAVA_BUCKET.id {
        Sound::ItemBucketEmptyLava
    } else if item.id == Item::POWDER_SNOW_BUCKET.id {
        Sound::ItemBucketEmptyPowderSnow
    } else {
        Sound::ItemBucketEmpty
    }
}

pub(crate) const fn get_fill_sound(item: &Item) -> Sound {
    if item.id == Item::LAVA_BUCKET.id {
        Sound::ItemBucketFillLava
    } else if item.id == Item::POWDER_SNOW_BUCKET.id {
        Sound::ItemBucketFillPowderSnow
    } else {
        Sound::ItemBucketFill
    }
}

fn give_filled_bucket_stack(
    stack: &mut ItemStack,
    player: &Player,
    filled: ItemStack,
    limit_creative_stack_size: bool,
) {
    player.trigger_advancement(
        crate::entity::player::advancement::trigger::AdvancementTrigger::FilledBucket {
            item: crate::entity::player::advancement::trigger::TriggerStack(filled.clone()),
        },
    );
    create_filled_result(stack, player, filled, limit_creative_stack_size);
}

pub(crate) fn create_filled_result(
    stack: &mut ItemStack,
    player: &Player,
    mut filled: ItemStack,
    limit_creative_stack_size: bool,
) {
    if limit_creative_stack_size && player.gamemode.load() == GameMode::Creative {
        let has_item = {
            let inv = player
                .inventory
                .main_inventory
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            inv.iter()
                .any(|s| s.are_items_and_components_equal(&filled))
        } || player
            .inventory
            .off_hand_item()
            .are_items_and_components_equal(&filled);
        if has_item {
            return;
        }
        if player.inventory.insert_stack_anywhere(&mut filled) {
            player.sync_inventory_to_client();
        }
    } else if stack.item_count == 1 && player.gamemode.load() != GameMode::Creative {
        *stack = filled;
    } else {
        stack.decrement_unless_creative(player.gamemode.load(), 1);
        let was_added = player.inventory.insert_stack_anywhere(&mut filled);
        if was_added {
            player.sync_inventory_to_client();
        }
        if !was_added && !filled.is_empty() {
            player.spawn_dropped_item(filled);
        }
    }
}

pub(crate) fn give_filled_mob_bucket(stack: &mut ItemStack, player: &Player, bucket: ItemStack) {
    give_filled_bucket_stack(stack, player, bucket, false);
}

pub(crate) fn fill_bucket_stack(stack: &mut ItemStack, player: &Player, item: &'static Item) {
    create_filled_result(stack, player, ItemStack::new(1, item), true);
}

fn fill_mob_bucket_stack(
    stack: &mut ItemStack,
    player: &Player,
    item: &'static Item,
    entity: &dyn EntityBase,
) {
    let mut bucket_stack = ItemStack::new(1, item);
    if let Some(custom_name) = entity.get_entity().custom_name.load().as_ref() {
        bucket_stack.set_data_component(CustomNameImpl {
            name: custom_name.clone(),
        });
    }
    if entity.get_entity().entity_type == &EntityType::SULFUR_CUBE
        && let Some(living) = entity.get_living_entity()
    {
        let body_stack = living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&EquipmentSlot::BODY);
        if !body_stack.is_empty() {
            bucket_stack.set_data_component(SulfurCubeContentImpl { item: body_stack });
        }
    }
    let mut nbt = NbtCompound::new();
    entity.write_nbt(&mut nbt);
    for key in [
        "id",
        "UUID",
        "Pos",
        "Motion",
        "Rotation",
        "FallDistance",
        "Dimension",
        "PortalCooldown",
    ] {
        nbt.child_tags.remove(key);
    }
    bucket_stack.set_data_component(BucketEntityDataImpl { nbt: Some(nbt) });
    give_filled_bucket_stack(stack, player, bucket_stack, true);
}

fn apply_mob_bucket_components(
    bucket_stack: &ItemStack,
    mob: &dyn EntityBase,
    player: Option<&Player>,
) {
    crate::item::items::spawn_egg::apply_entity_variant(bucket_stack, mob, player);
    if let Some(custom_name) = bucket_stack.get_data_component::<CustomNameImpl>() {
        mob.get_entity().set_custom_name(custom_name.name.clone());
    }
    if let Some(bucketable) = mob.get_mob().and_then(|mob| mob.as_bucketable()) {
        if let Some(data) = bucket_stack.get_data_component::<BucketEntityDataImpl>()
            && let Some(nbt) = &data.nbt
        {
            bucketable.load_from_bucket_tag(nbt);
        }
        bucketable.set_from_bucket(true);
        apply_sulfur_cube_content(bucket_stack, mob);
        return;
    }
    if let Some(bucket_data) = bucket_stack.get_data_component::<BucketEntityDataImpl>()
        && let Some(ref raw_nbt) = bucket_data.nbt
        && !raw_nbt.is_empty()
    {
        let mut nbt = raw_nbt.clone();
        for key in ["id", "UUID", "Pos"] {
            nbt.child_tags.remove(key);
        }
        if !nbt.is_empty() {
            let mut merged = NbtCompound::new();
            mob.write_nbt(&mut merged);
            merged.merge(&nbt);
            mob.read_nbt_non_mut(&merged);
        }
    }
    apply_sulfur_cube_content(bucket_stack, mob);
    if let Some(mob_trait) = mob.get_mob() {
        mob_trait
            .get_mob_entity()
            .persistence_required
            .store(true, Ordering::Relaxed);
    }
}

fn apply_sulfur_cube_content(bucket_stack: &ItemStack, mob: &dyn EntityBase) {
    if let Some(sulfur_content) = bucket_stack.get_data_component::<SulfurCubeContentImpl>()
        && !sulfur_content.item.is_empty()
        && let Some(living) = mob.get_living_entity()
    {
        living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .put(&EquipmentSlot::BODY, sulfur_content.item.clone());
        if let Some(sulfur_cube) = mob
            .cast_any()
            .downcast_ref::<crate::entity::mob::sulfur_cube::SulfurCubeEntity>()
        {
            sulfur_cube.detect_body_item_change();
        }
    }
}

fn give_player_bucket_item(player: &Player, hand: Hand, item: &'static Item) {
    let mut held_stack = player.inventory.get_stack_in_hand(hand);
    // Vanilla triggers `FILLED_BUCKET` for picked up blocks and mobs only.
    give_filled_bucket_stack(&mut held_stack, player, ItemStack::new(1, item), true);
    player.inventory.set_stack_in_hand(hand, held_stack);
}

pub(crate) fn try_pickup_fluid_at(
    world: &Arc<World>,
    block_pos: BlockPos,
    player: Option<&Player>,
) -> Option<&'static Item> {
    let (block, state) = world.get_block_and_state_id(&block_pos);

    // Vanilla `BarrierBlock.pickupBlock`: only a creative player takes its water.
    if block == &Block::BARRIER
        && !player.is_some_and(|player| player.gamemode.load() == GameMode::Creative)
    {
        return None;
    }

    if block == &Block::POWDER_SNOW {
        world.set_block_state(
            &block_pos,
            Block::AIR.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        world.sync_world_event(
            pumpkin_data::world::WorldEvent::ParticlesAndSoundDestroyBlock,
            block_pos,
            i32::from(state.as_u16()),
        );
        return Some(&Item::POWDER_SNOW_BUCKET);
    }

    // Vanilla `BubbleColumnBlock.pickupBlock`: the column becomes air (flags 11) and gives
    // water.
    if block == &Block::BUBBLE_COLUMN {
        world.set_block_state(
            &block_pos,
            Block::AIR.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        return Some(&Item::WATER_BUCKET);
    }

    // Blocks that always hold water (custom seagrass-like ones) keep it.
    if block.is_waterlogged(state)
        && let Some(state_id) = block.set_waterlogged(state, false)
    {
        world.set_block_state(&block_pos, state_id, BlockFlags::NOTIFY_ALL);
        let (block, state) = world.get_block_and_state(&block_pos);
        if !world.block_registry.can_place_at(
            None,
            Some(world),
            world.as_ref(),
            None,
            block,
            state,
            &block_pos,
            None,
            None,
        ) {
            world.break_block(&block_pos, None, BlockFlags::NOTIFY_ALL);
        }
        return Some(&Item::WATER_BUCKET);
    }

    if state == Block::LAVA.default_state.id || state == Block::WATER.default_state.id {
        world.set_block_state(
            &block_pos,
            Block::AIR.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        return Some(if state == Block::LAVA.default_state.id {
            &Item::LAVA_BUCKET
        } else {
            &Item::WATER_BUCKET
        });
    }

    None
}

/// `BucketItem.content`; mob buckets hold water except the sulfur cube.
const fn bucket_content(item: &Item) -> &'static Fluid {
    match item.id {
        id if id == Item::LAVA_BUCKET.id => &Fluid::LAVA,
        id if id == Item::SULFUR_CUBE_BUCKET.id => &Fluid::EMPTY,
        id if id == Item::WATER_BUCKET.id => &Fluid::WATER,
        _ if get_mob_for_bucket(item).is_some() => &Fluid::WATER,
        _ => &Fluid::EMPTY,
    }
}

/// `BucketItem.emptyContents`: water evaporates at `pos`.
fn bucket_evaporates(item: &Item, world: &World, pos: &BlockPos) -> bool {
    bucket_content(item).has_tag(&tag::Fluid::MINECRAFT_WATER) && world.water_evaporates(pos)
}

/// Vanilla `BucketItem.emptyContents`: `level.playSound(user, pos, FIRE_EXTINGUISH, ..)`
/// leaves out the user (who predicted it); a dispenser (no user) plays it to everyone.
fn play_bucket_evaporation(world: &Arc<World>, pos: BlockPos, player: Option<&Player>) {
    let position = pos.to_centered_f64();
    let pitch = (rand::random::<f32>() - rand::random::<f32>()) * 0.8 + 2.6;
    let sound = Sound::BlockFireExtinguish as u16;
    match player {
        Some(p) => {
            world.play_sound_raw_expect(p, sound, SoundCategory::Blocks, &position, 0.5, pitch);
        }
        None => world.play_sound_raw(sound, SoundCategory::Blocks, &position, 0.5, pitch),
    }
    // `sendParticles(LARGE_SMOKE, x, y, z, 8, 1, 1, 1, 0, ALTERNATIVE)` at the block corner.
    world.spawn_particles_with_speed(
        pumpkin_data::particle::Particle::LargeSmoke,
        pos.0.to_f64(),
        8,
        Vector3::new(1.0, 1.0, 1.0),
        Vector3::new(0.0, 0.0, 0.0),
        1,
    );
}

fn can_be_replaced_by_fluid(block: &Block, state: &BlockState) -> bool {
    block.id != Block::END_PORTAL.id
        && block.id != Block::END_GATEWAY.id
        && (state.replaceable() || !state.is_solid())
}

/// Vanilla `SolidBucketItem.emptyContents` (dispensers): only air is filled. Players place
/// powder snow like any block.
fn try_place_powder_snow(
    world: &Arc<World>,
    pos: BlockPos,
    direction: BlockDirection,
) -> Option<BlockPos> {
    let target_pos = pos.offset(direction.to_offset());
    if !world.is_in_build_limit(target_pos) || !world.get_block_state(&target_pos).is_air() {
        return None;
    }
    world.set_block_state(
        &target_pos,
        Block::POWDER_SNOW.default_state.id,
        BlockFlags::NOTIFY_ALL,
    );
    world.emit_block_game_event(None, GameEvent::FluidPlace, &target_pos);
    world.play_block_sound(
        Sound::ItemBucketEmptyPowderSnow,
        SoundCategory::Blocks,
        target_pos,
    );
    Some(target_pos)
}

fn can_place_water_in(block: &Block, state: &BlockState, player: Option<&Player>) -> bool {
    block.is_waterloggable()
        && !crate::block::fluid::physics::is_double_slab(state.id)
        && (block.id != Block::BARRIER.id
            || player.is_some_and(|player| player.gamemode.load() == GameMode::Creative))
}

/// Vanilla `BucketItem.use`: no use inside the spawn protection, and an adventure player needs
/// `can_place_on`.
fn may_use_bucket(
    world: &World,
    player: &Player,
    hand: Hand,
    pos: &BlockPos,
    direction: BlockDirection,
) -> bool {
    world.may_interact(player, pos)
        && player.may_use_item_at(
            &pos.offset(direction.to_offset()),
            direction,
            &player.inventory.get_stack_in_hand(hand),
        )
}

fn try_place_liquid(
    world: &Arc<World>,
    item: &Item,
    pos: BlockPos,
    direction: BlockDirection,
    is_sneaking: bool,
    player: Option<&Player>,
) -> Option<BlockPos> {
    if item.id == Item::SULFUR_CUBE_BUCKET.id {
        return Some(pos.offset(direction.to_offset()));
    }
    if item.id == Item::POWDER_SNOW_BUCKET.id {
        return try_place_powder_snow(world, pos, direction);
    }

    let (block, state) = world.get_block_and_state(&pos);
    let is_water = *bucket_content(item) == Fluid::WATER;
    let can_waterlog_clicked = is_water && !is_sneaking && can_place_water_in(block, state, player);

    let place_pos = if can_waterlog_clicked {
        pos
    } else {
        pos.offset(direction.to_offset())
    };

    let (target_block, target_state) = world.get_block_and_state(&place_pos);
    let can_waterlog_target = is_water && can_place_water_in(target_block, target_state, player);
    let can_replace_target = target_state.is_air()
        || target_state.is_liquid()
        || can_be_replaced_by_fluid(target_block, target_state);

    if !can_waterlog_target && !can_replace_target {
        return None;
    }

    if bucket_evaporates(item, world, &place_pos) {
        // 26.4: `level.isInValidBounds(pos)`, otherwise nothing is emptied.
        if !world.is_in_build_limit(place_pos) {
            return None;
        }
        play_bucket_evaporation(world, place_pos, player);
        return Some(place_pos);
    }

    if !world.is_in_build_limit(place_pos) {
        return None;
    }

    if can_waterlog_target {
        crate::block::fluid::place_water_in(world, &place_pos, target_state.id);
        return Some(place_pos);
    }

    if !target_state.is_air() && !target_state.is_liquid() {
        world.break_block(&place_pos, None, BlockFlags::NOTIFY_ALL);
    }
    world.set_block_state(
        &place_pos,
        if item.id == Item::LAVA_BUCKET.id {
            Block::LAVA.default_state.id
        } else {
            Block::WATER.default_state.id
        },
        BlockFlags::NOTIFY_ALL,
    );
    Some(place_pos)
}

fn finish_empty_filled_bucket(
    world: &Arc<World>,
    bucket_stack: &ItemStack,
    place_pos: BlockPos,
    mob_pos: BlockPos,
    player: Option<&Player>,
) {
    // Vanilla BucketItem.playEmptySound: level.playSound(user, ...) leaves out the user, whose
    // client already played it when predicting the placement.
    let play = |sound: Sound, category: SoundCategory| match player {
        Some(p) => world.play_block_sound_expect(p, sound, category, place_pos),
        None => world.play_sound(sound, category, &place_pos.to_centered_f64()),
    };
    let item = bucket_stack.item;
    let evaporated = bucket_evaporates(item, world, &place_pos);
    if item.id == Item::SULFUR_CUBE_BUCKET.id
        || (item.id != Item::POWDER_SNOW_BUCKET.id && !evaporated)
    {
        // `MobBucketItem.playEmptySound` plays the sound without the game event.
        if get_mob_for_bucket(item).is_some() {
            play(get_empty_sound(item), SoundCategory::Neutral);
        } else {
            play(get_empty_sound(item), SoundCategory::Blocks);
            world.emit_block_game_event(
                player.map(|p| p as &dyn EntityBase),
                GameEvent::FluidPlace,
                &place_pos,
            );
        }
    }

    if let Some((entity_type, _)) = get_mob_for_bucket(item) {
        let spawn_coord = Vector3::new(
            f64::from(mob_pos.0.x) + 0.5,
            f64::from(mob_pos.0.y)
                + super::spawn_egg::spawn_y_offset(world, &mob_pos, entity_type, false),
            f64::from(mob_pos.0.z) + 0.5,
        );
        let mob = from_type(entity_type, spawn_coord, world, Uuid::new_v4());
        let yaw = pumpkin_util::math::wrap_degrees(rand::random::<f32>() * 360.0);
        mob.get_entity().set_rotation(yaw, 0.0);
        mob.get_entity().head_yaw.store(yaw);
        if mob.get_mob().and_then(|mob| mob.as_bucketable()).is_some() {
            crate::entity::mob::spawn::finalize_spawn(
                &mob,
                world,
                crate::entity::mob::spawn::EntitySpawnReason::Bucket,
                None,
            );
            apply_mob_bucket_components(bucket_stack, mob.as_ref(), player);
            let player_arc = player.and_then(|p| world.get_player_by_uuid(p.gameprofile.id));
            if world.spawn_creature(
                mob.clone(),
                crate::plugin::api::events::entity::creature_spawn::CreatureSpawnReason::Bucket,
                player_arc,
            ) && let Some(bucket_mob) = mob.get_mob()
            {
                bucket_mob.play_ambient_sound();
            }
        } else {
            apply_mob_bucket_components(bucket_stack, mob.as_ref(), player);
            world.spawn_entity(mob);
        }
        world.emit_block_game_event(
            player.map(|p| p as &dyn EntityBase),
            GameEvent::EntityPlace,
            &mob_pos,
        );
    }
}

pub(crate) fn dispense_filled_bucket_at(
    world: &Arc<World>,
    dispenser_pos: BlockPos,
    direction: BlockDirection,
    bucket_stack: &ItemStack,
) -> bool {
    let Some(place_pos) = try_place_liquid(
        world,
        bucket_stack.item,
        dispenser_pos,
        direction,
        false,
        None,
    ) else {
        return false;
    };
    finish_empty_filled_bucket(world, bucket_stack, place_pos, place_pos, None);
    true
}

impl ItemBehaviour for EmptyBucketItem {
    fn normal_use(&self, item: &Item, player: &Player) {
        let (yaw, pitch) = player.rotation();
        self.normal_use_with_hand(item, player, yaw, pitch, Hand::Right);
    }

    fn normal_use_with_rotation(&self, item: &Item, player: &Player, yaw: f32, pitch: f32) {
        self.normal_use_with_hand(item, player, yaw, pitch, Hand::Right);
    }

    fn normal_use_with_hand(&self, item: &Item, player: &Player, yaw: f32, pitch: f32, hand: Hand) {
        let world = player.world();
        let (start_pos, end_pos) = self.get_start_and_end_pos_with_rotation(player, yaw, pitch);

        let hit = world.clip(&pumpkin_world::clip::ClipContext::new(
            start_pos,
            end_pos,
            pumpkin_world::clip::ClipBlock::Outline,
            pumpkin_world::clip::ClipFluid::SourceOnly,
        ));
        if hit.is_miss {
            return;
        }

        let block_pos = hit.block_pos;
        if !may_use_bucket(&world, player, hand, &block_pos, hit.direction) {
            return;
        }

        let Some(filled_item) = try_pickup_fluid_at(&world, block_pos, Some(player)) else {
            return;
        };

        if let Some(server) = world.server.upgrade()
            && let Some(player_arc) = world.get_player_by_uuid(player.gameprofile.id)
        {
            let mut event =
                crate::plugin::api::events::player::player_bucket::PlayerBucketFillEvent::new(
                    player_arc,
                    block_pos,
                    filled_item.registry_key.to_string(),
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }

        // Vanilla plays the fill sound through player.playSound, which leaves out the player.
        world.play_block_sound_expect(
            player,
            get_fill_sound(filled_item),
            SoundCategory::Blocks,
            block_pos,
        );
        world.emit_block_game_event(Some(player), GameEvent::FluidPickup, &block_pos);
        player.increment_stat(StatisticCategory::Used, i32::from(item.id), 1);

        give_player_bucket_item(player, hand, filled_item);
    }

    fn use_on_entity(&self, item: &mut ItemStack, player: &Player, entity: Arc<dyn EntityBase>) {
        let ent = entity.get_entity();
        let entity_type = ent.entity_type;
        if entity_type == &EntityType::SULFUR_CUBE && ent.age.load(Ordering::Relaxed) >= 0 {
            let world = ent.world.load();
            world.play_sound(
                Sound::ItemBucketFillSulfurCube,
                SoundCategory::Neutral,
                &ent.pos.load(),
            );
            fill_mob_bucket_stack(item, player, &Item::SULFUR_CUBE_BUCKET, entity.as_ref());
            ent.remove();
        } else if entity_type == &EntityType::GOAT && ent.age.load(Ordering::Relaxed) >= 0 {
            let world = ent.world.load();
            let sound = if let Some(goat) = entity
                .cast_any()
                .downcast_ref::<crate::entity::passive::goat::GoatEntity>(
            ) && goat.is_screaming()
            {
                Sound::EntityGoatScreamingMilk
            } else {
                Sound::EntityGoatMilk
            };
            world.play_sound(sound, SoundCategory::Neutral, &ent.pos.load());
            fill_bucket_stack(item, player, &Item::MILK_BUCKET);
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl ItemBehaviour for FilledBucketItem {
    fn normal_use(&self, item: &Item, player: &Player) {
        let (yaw, pitch) = player.rotation();
        self.normal_use_with_hand(item, player, yaw, pitch, Hand::Right);
    }

    fn normal_use_with_rotation(&self, item: &Item, player: &Player, yaw: f32, pitch: f32) {
        self.normal_use_with_hand(item, player, yaw, pitch, Hand::Right);
    }

    fn normal_use_with_hand(&self, item: &Item, player: &Player, yaw: f32, pitch: f32, hand: Hand) {
        // `SolidBucketItem` is a block item: it only acts on a clicked block.
        if item.id == Item::POWDER_SNOW_BUCKET.id {
            return;
        }
        let world = player.world();
        let (start_pos, end_pos) = self.get_start_and_end_pos_with_rotation(player, yaw, pitch);
        let hit = world.clip(&pumpkin_world::clip::ClipContext::new(
            start_pos,
            end_pos,
            pumpkin_world::clip::ClipBlock::Outline,
            pumpkin_world::clip::ClipFluid::None,
        ));
        if hit.is_miss {
            return;
        }

        let pos = hit.block_pos;
        let direction = hit.direction;
        if !may_use_bucket(&world, player, hand, &pos, direction) {
            return;
        }
        let is_sneaking = player.get_entity().is_sneaking();
        // Vanilla `placePos`: a clicked liquid container gets the mob, even when the water went
        // to the block next to it.
        let clicked_block = world.get_block(&pos);
        let mob_pos = if *bucket_content(item) == Fluid::WATER
            && (clicked_block.is_waterloggable()
                || [
                    &Block::KELP,
                    &Block::KELP_PLANT,
                    &Block::SEAGRASS,
                    &Block::TALL_SEAGRASS,
                ]
                .contains(&clicked_block))
        {
            pos
        } else {
            pos.offset(direction.to_offset())
        };

        // Paper fires PlayerBucketEmptyEvent before the fluid is placed, and a cancel stops it.
        if let Some(server) = world.server.upgrade()
            && let Some(player_arc) = world.get_player_by_uuid(player.gameprofile.id)
        {
            let mut event =
                crate::plugin::api::events::player::player_bucket::PlayerBucketEmptyEvent::new(
                    player_arc,
                    pos,
                    item.registry_key.to_string(),
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                player.sync_inventory_to_client();
                return;
            }
        }

        let Some(place_pos) =
            try_place_liquid(&world, item, pos, direction, is_sneaking, Some(player))
        else {
            return;
        };

        let bucket_stack = player.inventory.get_stack_in_hand(hand);
        finish_empty_filled_bucket(&world, &bucket_stack, place_pos, mob_pos, Some(player));
        if *bucket_content(item) != Fluid::EMPTY {
            player.trigger_advancement(
                crate::entity::player::advancement::trigger::AdvancementTrigger::PlacedBlock {
                    block_id: world.get_block(&mob_pos).registry_name(),
                },
            );
        }

        player.increment_stat(StatisticCategory::Used, i32::from(item.id), 1);

        if player.gamemode.load() != GameMode::Creative {
            let mut updated_stack = bucket_stack;
            create_filled_result(
                &mut updated_stack,
                player,
                ItemStack::new(1, &Item::BUCKET),
                false,
            );
            player.inventory.set_stack_in_hand(hand, updated_stack);
        }
    }

    fn use_on_entity(&self, item: &mut ItemStack, player: &Player, entity: Arc<dyn EntityBase>) {
        if entity
            .get_mob()
            .and_then(|mob| mob.as_bucketable())
            .is_some()
        {
            return;
        }
        if item.item.id == Item::WATER_BUCKET.id {
            let entity_type = entity.get_entity().entity_type;
            let result_item = (entity_type == &EntityType::AXOLOTL)
                .then_some((&Item::AXOLOTL_BUCKET, Sound::ItemBucketFillAxolotl));

            if let Some((mob_bucket, sound)) = result_item {
                let ent = entity.get_entity();
                let world = ent.world.load();
                world.play_sound(sound, SoundCategory::Neutral, &ent.pos.load());
                fill_mob_bucket_stack(item, player, mob_bucket, entity.as_ref());
                ent.remove();
            }
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl ItemBehaviour for MilkBucketItem {
    fn normal_use(&self, _item: &Item, _player: &Player) {
        // Drinking is handled by the consumable flow in the server (active hand + consumption tick).
    }

    fn get_use_duration(&self) -> i32 {
        32
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
