use pumpkin_data::item_stack::ItemStack;
use pumpkin_inventory::Inventory;

use std::{
    array::from_fn,
    collections::HashMap,
    sync::{
        Arc, Mutex as StdMutex, RwLock,
        atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering},
    },
};

use pumpkin_data::recipes::CookingRecipeKind;
use pumpkin_util::math::position::BlockPos;

use crate::{
    block::entities::furnace_like_block_entity::CookingBlockEntityBase,
    impl_block_entity_for_cooking, impl_clearable_for_cooking, impl_cooking_block_entity_base,
    impl_experience_container_for_cooking, impl_inventory_for_cooking,
    impl_property_delegate_for_cooking,
};

pub struct BlastingFurnaceBlockEntity {
    pub position: BlockPos,
    pub dirty: AtomicBool,
    pub comparator_dirty: AtomicBool,

    pub cooking_time_spent: AtomicU16,
    pub cooking_total_time: AtomicU16,
    pub lit_time_remaining: AtomicU16,
    pub lit_total_time: AtomicU16,
    /// Vanilla `speedMultiplier` (f32 bits): the cooking speed of the fuel that is burning.
    pub speed_multiplier: AtomicU32,

    pub items: RwLock<[ItemStack; Self::INVENTORY_SIZE]>,

    /// Tracks recipes used for XP calculation (vanilla `RecipesUsed` NBT format)
    /// Maps result item ID -> craft count
    pub recipes_used: StdMutex<HashMap<String, u32>>,
    pub metadata: super::ContainerMetadata,
}

impl BlastingFurnaceBlockEntity {
    pub const INVENTORY_SIZE: usize = 3;
    pub const ID: &'static str = "minecraft:blast_furnace";

    #[must_use]
    pub fn new(position: BlockPos) -> Self {
        Self {
            position,
            dirty: AtomicBool::new(false),
            comparator_dirty: AtomicBool::new(false),
            items: RwLock::new(from_fn(|_| ItemStack::EMPTY.clone())),
            cooking_total_time: AtomicU16::new(0),
            cooking_time_spent: AtomicU16::new(0),
            lit_total_time: AtomicU16::new(0),
            lit_time_remaining: AtomicU16::new(0),
            speed_multiplier: AtomicU32::new(1.0f32.to_bits()),
            recipes_used: StdMutex::new(HashMap::new()),
            metadata: super::ContainerMetadata::default(),
        }
    }
}

impl_cooking_block_entity_base!(BlastingFurnaceBlockEntity);
impl_block_entity_for_cooking!(BlastingFurnaceBlockEntity, CookingRecipeKind::Blasting);
impl_inventory_for_cooking!(BlastingFurnaceBlockEntity, CookingRecipeKind::Blasting);
impl_clearable_for_cooking!(BlastingFurnaceBlockEntity);
impl_property_delegate_for_cooking!(BlastingFurnaceBlockEntity);
impl_experience_container_for_cooking!(BlastingFurnaceBlockEntity);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::entities::BlockEntity;

    fn recipe(cooking_time: i32) -> pumpkin_inventory::cooking::CookingMatch {
        pumpkin_inventory::cooking::CookingMatch {
            recipe_id: "minecraft:iron_ingot_from_blasting_raw_iron".to_string(),
            cooking_time,
            experience: 0.7,
            result: ItemStack::EMPTY.clone(),
        }
    }

    /// Vanilla `getTotalCookTime`: 26.4 blasting recipes take 200 ticks and the fuel's
    /// `cooking/speed_default` is 2 in a blast furnace, so ores smelt in 100 ticks.
    #[test]
    fn fuel_speed_divides_the_cooking_time() {
        let furnace = BlastingFurnaceBlockEntity::new(BlockPos::new(0, 0, 0));
        assert_eq!(furnace.total_cook_time(&recipe(200)), 200);
        furnace.set_speed_multiplier(2.0);
        assert_eq!(furnace.total_cook_time(&recipe(200)), 100);
        assert_eq!(furnace.total_cook_time(&recipe(5)), 3);

        let mut nbt = pumpkin_nbt::compound::NbtCompound::new();
        furnace.write_nbt(&mut nbt);
        assert_eq!(nbt.get_float("speed_multiplier"), Some(2.0));
        let loaded = BlastingFurnaceBlockEntity::from_nbt(&nbt, BlockPos::new(0, 0, 0));
        assert!((loaded.get_speed_multiplier() - 2.0).abs() < f32::EPSILON);
    }
}
