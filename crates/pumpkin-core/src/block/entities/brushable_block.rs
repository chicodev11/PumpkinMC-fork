use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::BlockEntity;
use crate::entity::item::ItemEntity;
use crate::entity::{Entity, EntityBase};
use crate::world::World;
use crate::world::loot::{LootContextParameters, generate_loot_from_handle};
use pumpkin_data::attributes::Attributes;
use pumpkin_data::block_properties::SuspiciousSandLikeProperties;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::world::WorldEvent;
use pumpkin_data::{Block, BlockDirection};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;

/// Vanilla `brushCount`, `brushCountResetsAtTick` and `coolDownEndsAtTick`; never saved.
#[derive(Clone, Copy, Default)]
struct BrushProgress {
    count: i32,
    resets_at: i64,
    cooldown_ends_at: i64,
}

impl BrushProgress {
    /// Vanilla `getCompletionState`: the `dusted` block state property.
    const fn completion_state(self) -> u8 {
        match self.count {
            0 => 0,
            1..=2 => 1,
            3..=5 => 2,
            _ => 3,
        }
    }
}

pub struct BrushableBlockBlockEntity {
    pub position: BlockPos,
    pub item: Mutex<Option<ItemStack>>,
    progress: Mutex<BrushProgress>,
    pub hit_direction: Mutex<Option<u8>>,
    pub loot_table: Mutex<Option<String>>,
    pub loot_table_seed: Mutex<i64>,
}

impl BlockEntity for BrushableBlockBlockEntity {
    fn resource_location(&self) -> &'static str {
        Self::ID
    }

    fn get_position(&self) -> BlockPos {
        self.position
    }

    fn from_nbt(nbt: &pumpkin_nbt::compound::NbtCompound, position: BlockPos) -> Self
    where
        Self: Sized,
    {
        let item = nbt
            .get_compound("item")
            .and_then(ItemStack::read_item_stack);
        let hit_direction = nbt
            .get_byte("hit_direction")
            .or_else(|| nbt.get_byte("direction"))
            .map(|b| b as u8);
        let loot_table = nbt.get_string("LootTable").map(ToString::to_string);
        let loot_table_seed = nbt.get_long("LootTableSeed").unwrap_or(0);
        Self {
            position,
            item: Mutex::new(item),
            progress: Mutex::default(),
            hit_direction: Mutex::new(hit_direction),
            loot_table: Mutex::new(loot_table),
            loot_table_seed: Mutex::new(loot_table_seed),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        if let Ok(loot_table) = self.loot_table.lock()
            && let Some(table) = loot_table.as_ref()
        {
            nbt.put_string("LootTable", table.clone());
            if let Ok(seed) = self.loot_table_seed.lock()
                && *seed != 0
            {
                nbt.put_long("LootTableSeed", *seed);
            }
        } else if let Ok(item) = self.item.lock()
            && let Some(it) = item.as_ref()
            && let Some(it_nbt) = it.to_nbt()
        {
            nbt.put_compound("item", it_nbt);
        }
        if let Ok(direction) = self.hit_direction.lock()
            && let Some(dir) = *direction
        {
            nbt.put_byte("hit_direction", dir as i8);
        }
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        if let Ok(item) = self.item.try_lock()
            && let Some(ref it) = *item
            && let Some(it_nbt) = it.to_nbt()
        {
            nbt.put_compound("item", it_nbt);
        }
        if let Ok(direction) = self.hit_direction.try_lock()
            && let Some(dir) = *direction
        {
            nbt.put_byte("hit_direction", dir as i8);
        }
        Some(nbt)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl BrushableBlockBlockEntity {
    pub const ID: &'static str = "minecraft:brushable_block";
    #[must_use]
    pub const fn new(position: BlockPos) -> Self {
        Self {
            position,
            item: Mutex::new(None),
            progress: Mutex::new(BrushProgress {
                count: 0,
                resets_at: 0,
                cooldown_ends_at: 0,
            }),
            hit_direction: Mutex::new(None),
            loot_table: Mutex::new(None),
            loot_table_seed: Mutex::new(0),
        }
    }

    /// Vanilla `BrushableBlockEntity.brush`: one stroke. True once the block is brushed away.
    pub fn brush(
        &self,
        world: &Arc<World>,
        user: &dyn EntityBase,
        direction: BlockDirection,
        brush: &ItemStack,
    ) -> bool {
        let game_time = world.get_world_age();
        self.hit_direction
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(|| direction.to_index());
        {
            let mut progress = self.lock_progress();
            progress.resets_at = game_time + 40;
            if game_time < progress.cooldown_ends_at {
                return false;
            }
            progress.cooldown_ends_at = game_time + 10;
        }
        self.unpack_loot_table(world, user, brush);
        let (previous, current, done) = {
            let mut progress = self.lock_progress();
            let previous = progress.completion_state();
            progress.count += 1;
            (previous, progress.completion_state(), progress.count >= 10)
        };
        let (block, state_id) = world.get_block_and_state_id(&self.position);
        if done {
            self.drop_content(world);
            world.sync_world_event(
                WorldEvent::ParticlesAndSoundBrushBlockComplete,
                self.position,
                i32::from(state_id.as_u16()),
            );
            let turns_into = if block == &Block::SUSPICIOUS_GRAVEL {
                &Block::GRAVEL
            } else {
                &Block::SAND
            };
            world.set_block_state(
                &self.position,
                turns_into.default_state.id,
                BlockFlags::NOTIFY_ALL,
            );
            return true;
        }
        world.schedule_block_tick(block, self.position, 2, TickPriority::Normal);
        if previous != current {
            self.set_dusted(world, current);
        }
        false
    }

    /// Vanilla `BrushableBlockEntity.checkReset`: the block covers itself up again when left alone.
    pub fn check_reset(&self, world: &Arc<World>) {
        let game_time = world.get_world_age();
        let (previous, current) = {
            let mut progress = self.lock_progress();
            let previous = progress.completion_state();
            if progress.count != 0 && game_time >= progress.resets_at {
                progress.count = (progress.count - 2).max(0);
                progress.resets_at = game_time + 4;
            }
            if progress.count == 0 {
                *progress = BrushProgress::default();
            }
            (previous, progress.completion_state())
        };
        if current == 0 {
            *self
                .hit_direction
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = None;
        }
        if previous != current {
            self.set_dusted(world, current);
        }
        if current != 0 {
            let block = world.get_block(&self.position);
            world.schedule_block_tick(block, self.position, 2, TickPriority::Normal);
        }
    }

    fn lock_progress(&self) -> MutexGuard<'_, BrushProgress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_dusted(&self, world: &Arc<World>, dusted: u8) {
        let (block, state_id) = world.get_block_and_state_id(&self.position);
        if block != &Block::SUSPICIOUS_SAND && block != &Block::SUSPICIOUS_GRAVEL {
            return;
        }
        let mut props = SuspiciousSandLikeProperties::from_state_id(state_id);
        props.dusted = dusted;
        world.set_block_state(
            &self.position,
            props.to_state_id(block),
            BlockFlags::NOTIFY_ALL,
        );
        // Vanilla `ChunkHolder.broadcastBlockEntityIfNeeded`: shows the item peeking out.
        if let Some(block_entity) = world.get_block_entity(&self.position) {
            world.update_block_entity(&block_entity);
        }
    }

    /// Vanilla `unpackLootTable`: the item is rolled on the first stroke. Blocks without a loot
    /// table (placed by a player) hold nothing.
    fn unpack_loot_table(&self, world: &Arc<World>, user: &dyn EntityBase, brush: &ItemStack) {
        let Some(table) = self
            .loot_table
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        else {
            return;
        };
        if let Some(player) = user.get_player() {
            player.trigger_advancement(
                crate::entity::player::advancement::trigger::AdvancementTrigger::PlayerGeneratesContainerLoot {
                    loot_table_id: table.clone(),
                },
            );
        }
        let seed = *self
            .loot_table_seed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let item = world.get_loot_table(&table).and_then(|handle| {
            let params = LootContextParameters {
                world: Some(world),
                position: Some(self.position.to_centered_f64()),
                luck: user.get_living_entity().map_or(0.0, |living| {
                    living.get_attribute_value(&Attributes::LUCK) as f32
                }),
                this_entity: Some(user),
                tool: Some(brush.clone()),
                ..Default::default()
            };
            generate_loot_from_handle(&handle, seed, &params)
                .into_iter()
                .next()
        });
        *self.item.lock().unwrap_or_else(PoisonError::into_inner) = item;
    }

    /// Vanilla `dropContent`: the item lies still in front of the brushed face.
    fn drop_content(&self, world: &Arc<World>) {
        let item = self
            .item
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(mut item) = item.filter(|item| !item.is_empty()) else {
            return;
        };
        let direction = self
            .hit_direction
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .and_then(BlockDirection::from_index)
            .unwrap_or(BlockDirection::Up);
        let position = self
            .position
            .offset(direction.to_offset())
            .to_centered_f64()
            .add_raw(0.0, f64::from(EntityType::ITEM.dimension[1]) / 2.0, 0.0);
        let stack = item.split(rand::rng().random_range(10..=30));
        world.spawn_entity(Arc::new(ItemEntity::new_with_velocity(
            Entity::new(world.clone(), position, &EntityType::ITEM),
            stack,
            Vector3::default(),
            0,
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_follows_the_stroke_count() {
        let states = [0, 1, 2, 3, 5, 6, 9].map(|count| {
            BrushProgress {
                count,
                ..Default::default()
            }
            .completion_state()
        });
        assert_eq!(states, [0, 1, 1, 2, 2, 3, 3]);
    }

    #[test]
    fn brush_progress_is_not_saved() {
        let entity = BrushableBlockBlockEntity::new(BlockPos::new(0, 64, 0));
        entity.lock_progress().count = 5;
        let mut nbt = NbtCompound::new();
        entity.write_nbt(&mut nbt);
        assert!(nbt.is_empty());
    }
}
