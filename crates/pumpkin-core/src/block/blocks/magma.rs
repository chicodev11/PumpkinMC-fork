use pumpkin_data::damage::DamageType;
use pumpkin_macros::pumpkin_block;

use crate::block::{BlockBehaviour, OnEntityStepArgs};

#[pumpkin_block("minecraft:magma_block")]
pub struct MagmaBlock;

impl BlockBehaviour for MagmaBlock {
    fn on_entity_step(&self, args: OnEntityStepArgs<'_>) {
        {
            // Fire immunity, fire resistance and Frost Walker are up to the damage itself.
            if args.entity.is_stepping_carefully() || args.entity.get_living_entity().is_none() {
                return;
            }

            args.entity.damage(args.entity, 1.0, DamageType::HOT_FLOOR);
        }
    }
}
