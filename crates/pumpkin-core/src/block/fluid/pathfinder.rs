use crate::block::fluid::flowing_trait::FlowingFluid;
use crate::world::World;
use pumpkin_data::BlockStateId;
use pumpkin_util::math::position::BlockPos;
use std::collections::HashMap;
use std::sync::Arc;

/// Vanilla `FlowingFluid.SpreadContext`: block states and holes cached for one `getSpread`.
pub struct SpreadContext {
    origin: BlockPos,
    states: HashMap<(i32, i32), BlockStateId>,
    holes: HashMap<(i32, i32), bool>,
}

impl SpreadContext {
    #[must_use]
    pub fn new(origin: BlockPos) -> Self {
        Self {
            origin,
            states: HashMap::new(),
            holes: HashMap::new(),
        }
    }

    // `getCacheKey`: the horizontal offset from the origin (all positions share its y).
    const fn key(&self, pos: &BlockPos) -> (i32, i32) {
        (pos.0.x - self.origin.0.x, pos.0.z - self.origin.0.z)
    }

    pub fn get_block_state(&mut self, world: &Arc<World>, pos: &BlockPos) -> BlockStateId {
        let key = self.key(pos);
        *self
            .states
            .entry(key)
            .or_insert_with(|| world.get_block_state_id(pos))
    }

    /// `isHole`: `isWaterHole(pos, state, below, belowState)`.
    pub fn is_hole<T: FlowingFluid + ?Sized>(
        &mut self,
        fluid: &T,
        world: &Arc<World>,
        pos: &BlockPos,
    ) -> bool {
        let key = self.key(pos);
        if let Some(hole) = self.holes.get(&key) {
            return *hole;
        }
        let state = self.get_block_state(world, pos);
        let below = world.get_block_state_id(&pos.down());
        let hole = fluid.is_water_hole(state, below);
        self.holes.insert(key, hole);
        hole
    }
}
