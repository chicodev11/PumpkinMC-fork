use super::{pathfinder::SpreadContext, physics};
use crate::world::World;
pub use pumpkin_data::fluid::FlowingFluidProperties;
use pumpkin_data::{
    Block, BlockDirection, BlockStateId,
    fluid::{Falling, Fluid, FluidFlow, Level},
    world::WorldEvent,
};
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::{tick::TickPriority, world::BlockFlags};
use std::sync::Arc;

/// `Direction.Plane.HORIZONTAL` iteration order.
pub const HORIZONTAL: [BlockDirection; 4] = [
    BlockDirection::North,
    BlockDirection::East,
    BlockDirection::South,
    BlockDirection::West,
];

/// `EnumMap<Direction, _>` iteration order (enum ordinal) for the horizontal directions.
const HORIZONTAL_ORDINAL: [BlockDirection; 4] = [
    BlockDirection::North,
    BlockDirection::South,
    BlockDirection::West,
    BlockDirection::East,
];

/// A fluid state of one fluid family, as vanilla `FluidState` sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiquidState {
    Empty,
    Source,
    Flowing { amount: i32, falling: bool },
}

impl LiquidState {
    /// `FluidState.getAmount`.
    #[must_use]
    pub const fn amount(self) -> i32 {
        match self {
            Self::Empty => 0,
            Self::Source => 8,
            Self::Flowing { amount, .. } => amount,
        }
    }

    /// The `FALLING` property (sources are never falling).
    #[must_use]
    pub const fn falling(self) -> bool {
        matches!(self, Self::Flowing { falling: true, .. })
    }

    #[must_use]
    pub const fn is_source(self) -> bool {
        matches!(self, Self::Source)
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        matches!(self, Self::Empty)
    }
}

/// Another fluid's state at a position: its type and whether it is empty or a source.
#[derive(Clone, Copy)]
pub struct FluidAt {
    pub fluid: &'static Fluid,
    pub empty: bool,
    pub source: bool,
    pub amount: i32,
}

impl FluidAt {
    #[must_use]
    pub fn of(state_id: BlockStateId) -> Self {
        let (fluid, state) = Fluid::fluid_state_of(state_id);
        Self {
            fluid,
            empty: state.is_empty,
            source: state.is_source,
            amount: i32::from(state.level),
        }
    }

    #[must_use]
    pub const fn is_water(&self) -> bool {
        !self.empty && self.fluid.matches_type(&Fluid::WATER)
    }

    #[must_use]
    pub const fn is_lava(&self) -> bool {
        !self.empty && self.fluid.matches_type(&Fluid::LAVA)
    }
}

#[allow(async_fn_in_trait)]
pub trait FlowingFluid: Send + Sync {
    /// Flowing fluid of this family.
    fn fluid(&self) -> &'static Fluid;

    fn flow(&self, world: &World) -> FluidFlow {
        self.fluid().flow_in(world.dimension.fast_lava)
    }

    /// `getDropOff`.
    fn get_level_decrease_per_block(&self, world: &World) -> i32 {
        self.flow(world).drop_off.into()
    }

    /// `getTickDelay`.
    fn get_flow_speed(&self, world: &World) -> u8 {
        self.flow(world).tick_delay
    }

    /// `getSlopeFindDistance`.
    fn get_slope_find_distance(&self, world: &World) -> i32 {
        i32::from(self.flow(world).slope_find_distance)
    }

    fn get_source(&self, falling: bool) -> FlowingFluidProperties {
        self.get_flowing(Level::L8, falling)
    }

    fn get_flowing(&self, level: Level, falling: bool) -> FlowingFluidProperties {
        FlowingFluidProperties {
            level,
            falling: if falling {
                Falling::True
            } else {
                Falling::False
            },
        }
    }

    fn can_convert_to_source(&self, world: &Arc<World>) -> bool;

    /// This fluid is water (`FluidTags.WATER`).
    fn is_water(&self) -> bool {
        self.fluid().matches_type(&Fluid::WATER)
    }

    /// The liquid block of this fluid.
    fn liquid_block(&self) -> &'static Block {
        if self.is_water() {
            &Block::WATER
        } else {
            &Block::LAVA
        }
    }

    /// `state.getFluidState()` seen as this fluid: anything else is empty.
    fn liquid_of(&self, state_id: BlockStateId) -> LiquidState {
        let (fluid, state) = Fluid::fluid_state_of(state_id);
        if state.is_empty || !fluid.matches_type(self.fluid()) {
            LiquidState::Empty
        } else if state.is_source {
            LiquidState::Source
        } else {
            LiquidState::Flowing {
                amount: i32::from(state.level),
                falling: state.falling,
            }
        }
    }

    /// `FluidState.createLegacyBlock`.
    fn legacy_block(&self, liquid: LiquidState) -> BlockStateId {
        match liquid {
            LiquidState::Empty => Block::AIR.default_state.id,
            LiquidState::Source => self.get_source(false).to_state_id(self.fluid()),
            LiquidState::Flowing { amount, falling } => {
                let level = Level::from_amount(amount.clamp(1, 8)).unwrap_or(Level::L8);
                self.get_flowing(level, falling).to_state_id(self.fluid())
            }
        }
    }

    /// Vanilla `FlowingFluid.getSpreadDelay`: the tick delay (lava overrides it).
    fn get_spread_delay(
        &self,
        world: &Arc<World>,
        _pos: &BlockPos,
        _old: LiquidState,
        _new: LiquidState,
    ) -> u8 {
        self.get_flow_speed(world)
    }

    /// Vanilla `FlowingFluid.tick`.
    fn on_scheduled_tick_internal(
        &self,
        world: &Arc<World>,
        _fluid: &'static Fluid,
        block_pos: &BlockPos,
    ) {
        let mut state_id = world.get_block_state_id(block_pos);
        let mut current = self.liquid_of(state_id);
        if current.is_empty() {
            return;
        }

        if !current.is_source() {
            let new = self.get_new_liquid(world, block_pos, state_id);
            let delay = self.get_spread_delay(world, block_pos, current, new);
            if new.is_empty() {
                current = new;
                state_id = Block::AIR.default_state.id;
                world.set_block_state(block_pos, state_id, BlockFlags::NOTIFY_ALL);
            } else if new != current {
                // Bukkit `FluidLevelChangeEvent`: the fluid here changes level in place.
                let mut event =
                    crate::plugin::api::events::block::fluid_level_change::FluidLevelChangeEvent {
                        block_pos: *block_pos,
                        world: world.clone(),
                        new_state_id: self.legacy_block(new),
                        cancelled: false,
                    };
                if world.fire_plugin_event(&mut event) {
                    return;
                }
                state_id = event.new_state_id;
                current = self.liquid_of(state_id);
                world.set_block_state(block_pos, state_id, BlockFlags::NOTIFY_ALL);
                world.schedule_fluid_tick(self.fluid(), *block_pos, delay, TickPriority::Normal);
            }
        }

        self.spread(world, block_pos, state_id, current);
    }

    /// Vanilla `FlowingFluid.spread`.
    fn spread(
        &self,
        world: &Arc<World>,
        pos: &BlockPos,
        state_id: BlockStateId,
        liquid: LiquidState,
    ) {
        if liquid.is_empty() {
            return;
        }
        let below = pos.down();
        let below_state = world.get_block_state_id(&below);
        let below_fluid = FluidAt::of(below_state);
        if self.can_maybe_pass_through(state_id, BlockDirection::Down, below_state, below_fluid) {
            let new = self.get_new_liquid(world, &below, below_state);
            if self.can_be_replaced_with(world, &below, below_fluid, new, BlockDirection::Down)
                && self.can_hold_liquid(below_state, new)
            {
                self.spread_to(world, pos, &below, below_state, BlockDirection::Down, new);
                if self.source_neighbor_count(world, pos) >= 3 {
                    self.spread_to_sides(world, pos, liquid, state_id);
                }
                return;
            }
        }

        if liquid.is_source() || !self.is_water_hole(state_id, below_state) {
            self.spread_to_sides(world, pos, liquid, state_id);
        }
    }

    /// Vanilla `FlowingFluid.spreadToSides`.
    fn spread_to_sides(
        &self,
        world: &Arc<World>,
        pos: &BlockPos,
        liquid: LiquidState,
        state_id: BlockStateId,
    ) {
        let neighbor = if liquid.falling() {
            7
        } else {
            liquid.amount() - self.get_level_decrease_per_block(world)
        };
        if neighbor <= 0 {
            return;
        }

        let spreads = self.get_spread(world, pos, state_id);
        for (direction, new) in HORIZONTAL_ORDINAL.into_iter().zip(spreads) {
            let Some(new) = new else {
                continue;
            };
            let rel = pos.offset(direction.to_offset());
            let rel_state = world.get_block_state_id(&rel);
            self.spread_to(world, pos, &rel, rel_state, direction, new);
        }
    }

    /// Vanilla `FlowingFluid.getNewLiquid`.
    fn get_new_liquid(
        &self,
        world: &Arc<World>,
        pos: &BlockPos,
        state_id: BlockStateId,
    ) -> LiquidState {
        let state = state_id.to_state();
        let mut highest = 0;
        let mut source_count = 0;
        for direction in HORIZONTAL {
            let rel = pos.offset(direction.to_offset());
            let rel_state = world.get_block_state_id(&rel);
            let rel_liquid = self.liquid_of(rel_state);
            if rel_liquid.is_empty() {
                continue;
            }
            if physics::can_pass_through_wall(direction, state, rel_state.to_state()) {
                if rel_liquid.is_source() {
                    source_count += 1;
                }
                highest = highest.max(rel_liquid.amount());
            }
        }

        if source_count >= 2 && self.can_convert_to_source(world) {
            let below_state = world.get_block_state_id(&pos.down());
            // The legacy `isSolid`, not `isRedstoneConductor`.
            if below_state.to_state().is_solid() || self.liquid_of(below_state).is_source() {
                return LiquidState::Source;
            }
        }

        let above_state = world.get_block_state_id(&pos.up());
        if !self.liquid_of(above_state).is_empty()
            && physics::can_pass_through_wall(BlockDirection::Up, state, above_state.to_state())
        {
            return LiquidState::Flowing {
                amount: 8,
                falling: true,
            };
        }

        let amount = highest - self.get_level_decrease_per_block(world);
        if amount <= 0 {
            LiquidState::Empty
        } else {
            LiquidState::Flowing {
                amount,
                falling: false,
            }
        }
    }

    /// Vanilla `FlowingFluid.spreadTo`; lava turns water below into stone first.
    fn spread_to(
        &self,
        world: &Arc<World>,
        from: &BlockPos,
        pos: &BlockPos,
        state_id: BlockStateId,
        direction: BlockDirection,
        new: LiquidState,
    ) {
        self.spread_to_default(world, from, pos, state_id, direction, new);
    }

    /// The base `FlowingFluid.spreadTo`.
    fn spread_to_default(
        &self,
        world: &Arc<World>,
        from: &BlockPos,
        pos: &BlockPos,
        state_id: BlockStateId,
        _direction: BlockDirection,
        new: LiquidState,
    ) {
        if !fire_from_to(world, from, pos, self.liquid_block()) {
            return;
        }
        let block = Block::from_state_id(state_id);
        if physics::is_liquid_container(block) {
            // `SimpleWaterloggedBlock.placeLiquid`: only source water, never into a double slab.
            if self.is_water()
                && new.is_source()
                && !physics::is_double_slab(state_id)
                && let Some(waterlogged) = block.set_waterlogged(state_id, true)
            {
                world.set_block_state(pos, waterlogged, BlockFlags::NOTIFY_ALL);
                world.schedule_fluid_tick(
                    &Fluid::WATER,
                    *pos,
                    Fluid::WATER.flow_in(world.dimension.fast_lava).tick_delay,
                    TickPriority::Normal,
                );
            }
            return;
        }
        if !state_id.to_state().is_air() {
            self.before_destroying_block(world, pos);
            destroy_block(world, from, pos, state_id);
        }
        world.set_block_state(pos, self.legacy_block(new), BlockFlags::NOTIFY_ALL);
    }

    /// Vanilla `beforeDestroyingBlock`: lava fizzes.
    fn before_destroying_block(&self, _world: &Arc<World>, _pos: &BlockPos) {}

    /// `FluidState.canBeReplacedWith` for the fluid at `pos` and this family's `new` state.
    fn can_be_replaced_with(
        &self,
        world: &Arc<World>,
        pos: &BlockPos,
        target: FluidAt,
        new: LiquidState,
        direction: BlockDirection,
    ) -> bool {
        let new_is_water = !new.is_empty() && self.is_water();
        if target.empty {
            // `EmptyFluid.canBeReplacedWith`
            true
        } else if target.is_water() {
            // `WaterFluid`
            direction == BlockDirection::Down && !new_is_water
        } else {
            // `LavaFluid`: `getHeight >= 0.44444445F` and the new fluid is water.
            let above = FluidAt::of(world.get_block_state_id(&pos.up()));
            let height = if !above.empty && above.fluid.matches_type(target.fluid) {
                1.0
            } else {
                target.amount as f32 / 9.0
            };
            height >= 0.444_444_45 && new_is_water
        }
    }

    /// `canHoldSpecificFluid` for this family's `new` state.
    fn can_hold_liquid(&self, state_id: BlockStateId, new: LiquidState) -> bool {
        physics::can_hold_specific_fluid(state_id, self.is_water() && new.is_source())
    }

    /// Vanilla `canMaybePassThrough`.
    fn can_maybe_pass_through(
        &self,
        from_state: BlockStateId,
        direction: BlockDirection,
        to_state: BlockStateId,
        to_fluid: FluidAt,
    ) -> bool {
        !(to_fluid.source && !to_fluid.empty && to_fluid.fluid.matches_type(self.fluid()))
            && physics::can_hold_any_fluid(to_state)
            && physics::can_pass_through_wall(direction, from_state.to_state(), to_state.to_state())
    }

    /// Vanilla `canPassThrough` with `getFlowing()`.
    fn can_pass_through(
        &self,
        from_state: BlockStateId,
        direction: BlockDirection,
        to_state: BlockStateId,
    ) -> bool {
        self.can_maybe_pass_through(from_state, direction, to_state, FluidAt::of(to_state))
            && physics::can_hold_specific_fluid(to_state, false)
    }

    /// Vanilla `isWaterHole`.
    fn is_water_hole(&self, state_id: BlockStateId, below_state: BlockStateId) -> bool {
        if !physics::can_pass_through_wall(
            BlockDirection::Down,
            state_id.to_state(),
            below_state.to_state(),
        ) {
            return false;
        }
        if !self.liquid_of(below_state).is_empty() {
            return true;
        }
        // `canHoldFluid(getFlowing())`
        physics::can_hold_any_fluid(below_state)
            && physics::can_hold_specific_fluid(below_state, false)
    }

    /// Vanilla `sourceNeighborCount`.
    fn source_neighbor_count(&self, world: &Arc<World>, pos: &BlockPos) -> i32 {
        HORIZONTAL
            .into_iter()
            .filter(|direction| {
                self.liquid_of(world.get_block_state_id(&pos.offset(direction.to_offset())))
                    .is_source()
            })
            .count() as i32
    }

    /// Vanilla `getSpread`, indexed like `HORIZONTAL_ORDINAL`.
    fn get_spread(
        &self,
        world: &Arc<World>,
        pos: &BlockPos,
        state_id: BlockStateId,
    ) -> [Option<LiquidState>; 4] {
        let mut lowest = 1000;
        let mut result = [None; 4];
        let mut context: Option<SpreadContext> = None;
        for direction in HORIZONTAL {
            let rel = pos.offset(direction.to_offset());
            let rel_state = world.get_block_state_id(&rel);
            let rel_fluid = FluidAt::of(rel_state);
            if !self.can_maybe_pass_through(state_id, direction, rel_state, rel_fluid) {
                continue;
            }
            let new = self.get_new_liquid(world, &rel, rel_state);
            if !self.can_hold_liquid(rel_state, new) {
                continue;
            }
            let context = context.get_or_insert_with(|| SpreadContext::new(*pos));
            let distance = if context.is_hole(self, world, &rel) {
                0
            } else {
                self.get_slope_distance(world, &rel, 1, direction.opposite(), rel_state, context)
            };
            if distance < lowest {
                result = [None; 4];
            }
            if distance <= lowest {
                if self.can_be_replaced_with(world, &rel, rel_fluid, new, direction) {
                    let slot = HORIZONTAL_ORDINAL
                        .iter()
                        .position(|d| *d == direction)
                        .unwrap_or(0);
                    result[slot] = Some(new);
                }
                lowest = distance;
            }
        }
        result
    }

    /// Vanilla `getSlopeDistance`: depth-first, never straight back.
    fn get_slope_distance(
        &self,
        world: &Arc<World>,
        pos: &BlockPos,
        depth: i32,
        from: BlockDirection,
        state_id: BlockStateId,
        context: &mut SpreadContext,
    ) -> i32 {
        let mut lowest = 1000;
        for direction in HORIZONTAL {
            if direction == from {
                continue;
            }
            let next = pos.offset(direction.to_offset());
            let next_state = context.get_block_state(world, &next);
            if !self.can_pass_through(state_id, direction, next_state) {
                continue;
            }
            if context.is_hole(self, world, &next) {
                return depth;
            }
            if depth < self.get_slope_find_distance(world) {
                let distance = self.get_slope_distance(
                    world,
                    &next,
                    depth + 1,
                    direction.opposite(),
                    next_state,
                    context,
                );
                if distance < lowest {
                    lowest = distance;
                }
            }
        }
        lowest
    }
}

/// Paper `BlockFromToEvent` for a fluid moving from `from` into `to`; false when cancelled.
fn fire_from_to(world: &Arc<World>, from: &BlockPos, to: &BlockPos, block: &'static Block) -> bool {
    let Some(server) = world.server.upgrade() else {
        return true;
    };
    if !server
        .plugin_manager
        .has_handlers::<crate::plugin::api::events::block::block_from_to::BlockFromToEvent>()
    {
        return true;
    }
    let mut event =
        crate::plugin::api::events::block::block_from_to::BlockFromToEvent::new(*from, *to, block);
    server.plugin_manager.fire_blocking(&server, &mut event);
    !event.cancelled
}

/// Vanilla `Level.destroyBlock(pos, true)` for a block a fluid flows into.
fn destroy_block(world: &Arc<World>, from: &BlockPos, pos: &BlockPos, state_id: BlockStateId) {
    world.sync_world_event(
        WorldEvent::ParticlesAndSoundDestroyBlock,
        *pos,
        i32::from(state_id.as_u16()),
    );
    drop_resources(world, from, pos, state_id);
    let left = Fluid::fluid_state_of(state_id).1.block_state_id;
    if left != state_id {
        world.set_block_state(pos, left, BlockFlags::NOTIFY_ALL);
        world.emit_game_event(
            pumpkin_data::game_event::GameEvent::BlockDestroy.name(),
            pos.to_centered_f64(),
        );
    }
}

/// Vanilla `Block.dropResources(state, level, pos, blockEntity)`: the loot
/// and `spawnAfterBreak`. Paper `BlockBreakBlockEvent`
/// lets plugins change the drops.
fn drop_resources(world: &Arc<World>, from: &BlockPos, pos: &BlockPos, state_id: BlockStateId) {
    let block = Block::from_state_id(state_id);
    let params = crate::world::loot::LootContextParameters {
        world: Some(world),
        block_state: Some(state_id.to_state()),
        position: Some(pos.to_f64()),
        ..Default::default()
    };
    let mut drops = crate::block::collect_loot(world, block, pos, &params);
    let has_handlers = world.server.upgrade().is_some_and(|server| {
        server
            .plugin_manager
            .has_handlers::<crate::plugin::api::events::block::block_break_block::BlockBreakBlockEvent>()
    });
    if has_handlers {
        drops = world
            .plugin_event(|| {
                crate::plugin::api::events::block::block_break_block::BlockBreakBlockEvent {
                    block: *pos,
                    source: *from,
                    drops,
                }
            })
            .map(|event| event.drops)
            .unwrap_or_default();
    }
    for stack in drops {
        world.drop_stack(pos, stack);
    }
    crate::block::spawn_after_break(world, block, pos, true, false);
}

/// `LavaFluid.fizz`: level event 1501.
pub fn fizz(world: &Arc<World>, pos: &BlockPos) {
    world.sync_world_event(WorldEvent::LavaFizz, *pos, 0);
}
