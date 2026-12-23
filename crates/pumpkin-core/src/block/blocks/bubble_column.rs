use std::sync::Arc;

use pumpkin_data::block_properties::BubbleColumnLikeProperties;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockDirection, BlockId, BlockState, BlockStateId};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::{BlockAccessor, BlockFlags};

use crate::block::{
    BlockBehaviour, BlockMetadata, CanPlaceAtArgs, GetStateForNeighborUpdateArgs,
    OnEntityCollisionArgs, OnNeighborUpdateArgs, OnScheduledTickArgs, PathComputationType,
    PlacedArgs,
};
use crate::entity::{Entity, EntityBase};
use crate::world::World;
use pumpkin_data::particle::Particle;

/// `LiquidBlock.BUBBLE_COLUMN_CHECK_DELAY`
const BUBBLE_COLUMN_CHECK_DELAY: u8 = 20;
const UPDATE_DELAY: u8 = 5;

const UPWARD_ACCELERATION: f64 = 0.06;
const UPWARD_MAX_SPEED: f64 = 0.7;
pub(crate) const SURFACE_UPWARD_ACCELERATION: f64 = 0.1;
const SURFACE_UPWARD_MAX_SPEED: f64 = 1.8;
const DOWNWARD_ACCELERATION: f64 = -0.03;
const DOWNWARD_MIN_SPEED: f64 = -0.3;

pub struct BubbleColumnBlock;

impl BlockMetadata for BubbleColumnBlock {
    fn ids() -> Box<[BlockId]> {
        [BlockId::BUBBLE_COLUMN].into()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BubbleColumnKind {
    Upward,
    Downward,
}

fn source_water_state() -> BlockStateId {
    Fluid::WATER
        .states
        .iter()
        .find(|state| state.is_still && state.is_source)
        .map_or(BlockStateId::new_or_air(0), |state| state.block_state_id)
}

fn bubble_column_state(kind: BubbleColumnKind) -> BlockStateId {
    BubbleColumnLikeProperties {
        r#drag: matches!(kind, BubbleColumnKind::Downward),
    }
    .to_state_id(&Block::BUBBLE_COLUMN)
}

fn kind_from_support(block: &Block) -> Option<BubbleColumnKind> {
    if block.has_tag(&tag::Block::MINECRAFT_ENABLES_BUBBLE_COLUMN_PUSH_UP) {
        Some(BubbleColumnKind::Upward)
    } else if block.has_tag(&tag::Block::MINECRAFT_ENABLES_BUBBLE_COLUMN_DRAG_DOWN) {
        Some(BubbleColumnKind::Downward)
    } else {
        None
    }
}

fn kind_from_state(state: BlockStateId) -> BubbleColumnKind {
    let props = BubbleColumnLikeProperties::from_state_id(state);
    if props.r#drag {
        BubbleColumnKind::Downward
    } else {
        BubbleColumnKind::Upward
    }
}

fn is_source_water_state(state: BlockStateId) -> bool {
    let Some(fluid) = Fluid::from_state_id(state) else {
        return false;
    };

    fluid.has_tag(&tag::Fluid::MINECRAFT_BUBBLE_COLUMN_CAN_OCCUPY)
        && fluid.is_source(state)
        && fluid.states.iter().any(|fluid_state| {
            fluid_state.block_state_id == state && fluid_state.is_still && fluid_state.is_source
        })
}

/// Vanilla's `BubbleColumnBlock.updateColumn`: from `occupy_at` up through every source water
/// and bubble column block, the column the block below `occupy_at` asks for, at once.
pub fn update_column(world: &Arc<World>, occupy_at: BlockPos) {
    let occupy_state = world.get_block_state_id(&occupy_at);
    if !can_occupy(occupy_state) {
        return;
    }
    let below_state = world.get_block_state_id(&occupy_at.down());
    let column_state = column_state(below_state, occupy_state);
    world.set_block_state(&occupy_at, column_state, BlockFlags::NOTIFY_LISTENERS);
    let mut position = occupy_at.up();
    while can_occupy(world.get_block_state_id(&position)) {
        // `Level.setBlock` reports no change when the block already is the column: stop there.
        if world.set_block_state(&position, column_state, BlockFlags::NOTIFY_LISTENERS)
            == column_state
        {
            return;
        }
        position = position.up();
    }
}

/// `BubbleColumnBlock.canOccupy`: a bubble column, or a full source water block.
fn can_occupy(state: BlockStateId) -> bool {
    Block::from_state_id(state) == &Block::BUBBLE_COLUMN || is_source_water_state(state)
}

/// `BubbleColumnBlock.getColumnState`.
fn column_state(below_state: BlockStateId, occupy_state: BlockStateId) -> BlockStateId {
    let below = Block::from_state_id(below_state);
    if below == &Block::BUBBLE_COLUMN {
        return below_state;
    }
    if let Some(kind) = kind_from_support(below) {
        return bubble_column_state(kind);
    }
    if Block::from_state_id(occupy_state) == &Block::BUBBLE_COLUMN {
        source_water_state()
    } else {
        occupy_state
    }
}

fn bubble_column_vertical_velocity(
    current_y: f64,
    kind: BubbleColumnKind,
    at_surface: bool,
) -> f64 {
    match (kind, at_surface) {
        (BubbleColumnKind::Upward, true) => {
            (current_y + SURFACE_UPWARD_ACCELERATION).min(SURFACE_UPWARD_MAX_SPEED)
        }
        (BubbleColumnKind::Upward, false) => {
            (current_y + UPWARD_ACCELERATION).min(UPWARD_MAX_SPEED)
        }
        (BubbleColumnKind::Downward, _) => {
            (current_y + DOWNWARD_ACCELERATION).max(DOWNWARD_MIN_SPEED)
        }
    }
}

fn bubble_column_velocity(
    current: Vector3<f64>,
    kind: BubbleColumnKind,
    at_surface: bool,
) -> Vector3<f64> {
    Vector3::new(
        current.x,
        bubble_column_vertical_velocity(current.y, kind, at_surface),
        current.z,
    )
}

/// Pushes an entity in a bubble column. One at the top of the column gets the stronger push.
pub fn entity_inside(world: &World, pos: &BlockPos, state: BlockStateId, entity: &dyn EntityBase) {
    let drag_down = kind_from_state(state) == BubbleColumnKind::Downward;
    let above = world.get_block_state(&pos.up());
    // Nothing to swim or bump into above: the top of the column.
    if above.get_block_collision_shapes().next().is_none()
        && Fluid::fluid_state_of(above.id).1.is_empty
    {
        entity.on_above_bubble_column(drag_down, pos);
    } else {
        entity.on_inside_bubble_column(drag_down);
    }
}

/// The regular entity push, capped at a maximum speed.
pub fn push_entity(entity: &Entity, drag_down: bool, at_surface: bool) {
    let kind = if drag_down {
        BubbleColumnKind::Downward
    } else {
        BubbleColumnKind::Upward
    };
    entity.velocity.store(bubble_column_velocity(
        entity.velocity.load(),
        kind,
        at_surface,
    ));
}

/// The push projectiles get: the same acceleration without the speed caps.
pub fn push_projectile(entity: &Entity, drag_down: bool, at_surface: bool) {
    let push = if drag_down {
        DOWNWARD_ACCELERATION
    } else if at_surface {
        SURFACE_UPWARD_ACCELERATION
    } else {
        UPWARD_ACCELERATION
    };
    let mut velocity = entity.velocity.load();
    velocity.y += push;
    entity.velocity.store(velocity);
}

/// Splash and bubble particles at the top of a bubble column.
pub fn send_bubble_column_particles(world: &World, pos: &BlockPos) {
    for _ in 0..2 {
        for (particle, offset_y, speed) in
            [(Particle::Splash, 0.0, 1.0), (Particle::Bubble, 0.01, 0.2)]
        {
            let at = Vector3::new(
                f64::from(pos.0.x) + rand::random::<f64>(),
                f64::from(pos.0.y + 1),
                f64::from(pos.0.z) + rand::random::<f64>(),
            );
            world.spawn_particle(at, Vector3::new(0.0, offset_y, 0.0), speed, 1, particle);
        }
    }
}

impl BlockBehaviour for BubbleColumnBlock {
    fn on_entity_collision(&self, args: OnEntityCollisionArgs<'_>) {
        {
            entity_inside(args.world, args.position, args.state.id, args.entity);

            if let Some(player) = args.entity.get_player() {
                player.breath_manager.reset(player);
            }
        }
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        args.world.schedule_fluid_tick(
            &Fluid::WATER,
            *args.position,
            Fluid::WATER
                .flow_in(args.world.dimension.fast_lava)
                .tick_delay,
            TickPriority::Normal,
        );
        let neighbor_grows_column = args.direction == BlockDirection::Up
            && Block::from_state_id(args.neighbor_state_id) != &Block::BUBBLE_COLUMN
            && can_occupy(args.neighbor_state_id);
        if args.direction == BlockDirection::Down
            || neighbor_grows_column
            || !can_survive(args.world, args.position)
        {
            args.world.schedule_block_tick(
                args.block,
                *args.position,
                UPDATE_DELAY,
                TickPriority::Normal,
            );
        }
        args.state_id
    }

    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        can_survive(args.block_accessor, args.position)
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        update_column(args.world, *args.position);
    }
}

fn can_survive(accessor: &dyn BlockAccessor, position: &BlockPos) -> bool {
    let below = accessor.get_block(&position.down());
    below == &Block::BUBBLE_COLUMN || kind_from_support(below).is_some()
}

/// Vanilla `LiquidBlock`. What its fluid does (flowing, water meeting lava) is the fluid's own
/// behaviour; this is the rest of the block's.
pub struct LiquidBlock;

impl BlockMetadata for LiquidBlock {
    fn ids() -> Box<[BlockId]> {
        [BlockId::WATER, BlockId::LAVA].into()
    }
}

impl LiquidBlock {
    /// `tryScheduleBubbleBlockColumn`
    fn try_schedule_bubble_column(
        world: &World,
        block: &Block,
        position: &BlockPos,
        state_id: BlockStateId,
        below: &Block,
    ) {
        if is_source_water_state(state_id) && kind_from_support(below).is_some() {
            world.schedule_block_tick(
                block,
                *position,
                BUBBLE_COLUMN_CHECK_DELAY,
                TickPriority::Normal,
            );
        }
    }
}

impl BlockBehaviour for LiquidBlock {
    fn on_place_on_state_change(&self) -> bool {
        true
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        // The fluid may already have turned this block into something else.
        let state_id = args.world.get_block_state_id(args.position);
        let below = args.world.get_block(&args.position.down());
        Self::try_schedule_bubble_column(args.world, args.block, args.position, state_id, below);
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        let state_id = args.world.get_block_state_id(args.position);
        let below = args.world.get_block(&args.position.down());
        Self::try_schedule_bubble_column(args.world, args.block, args.position, state_id, below);
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let (fluid, state) = Fluid::fluid_state_of(args.state_id);
        if state.is_source || Fluid::fluid_state_of(args.neighbor_state_id).1.is_source {
            let fluid = if fluid.matches_type(&Fluid::LAVA) {
                &Fluid::LAVA
            } else {
                &Fluid::WATER
            };
            args.world.schedule_fluid_tick(
                fluid,
                *args.position,
                fluid.flow_in(args.world.dimension.fast_lava).tick_delay,
                TickPriority::Normal,
            );
        }
        if args.direction == BlockDirection::Down {
            Self::try_schedule_bubble_column(
                args.world,
                args.block,
                args.position,
                args.state_id,
                Block::from_state_id(args.neighbor_state_id),
            );
        }
        args.state_id
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        update_column(args.world, *args.position);
    }

    fn is_pathfindable(&self, state: &BlockState, _computation_type: PathComputationType) -> bool {
        Block::from_state_id(state.id) != &Block::LAVA
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_data::BlockStateId;
    use pumpkin_data::fluid::{Falling, FlowingFluidProperties, Level};

    use super::*;

    fn flowing_water_state() -> BlockStateId {
        FlowingFluidProperties {
            r#falling: Falling::False,
            r#level: Level::L1,
        }
        .to_state_id(&Fluid::WATER)
    }

    #[test]
    fn support_tags_map_to_expected_kinds() {
        assert_eq!(
            kind_from_support(&Block::SOUL_SAND),
            Some(BubbleColumnKind::Upward)
        );
        assert_eq!(
            kind_from_support(&Block::MAGMA_BLOCK),
            Some(BubbleColumnKind::Downward)
        );
        assert_eq!(kind_from_support(&Block::STONE), None);
    }

    #[test]
    fn a_column_follows_what_is_below_it() {
        let water = source_water_state();
        let up = bubble_column_state(BubbleColumnKind::Upward);
        let down = bubble_column_state(BubbleColumnKind::Downward);
        let (soul_sand, magma, stone) = (
            Block::SOUL_SAND.default_state.id,
            Block::MAGMA_BLOCK.default_state.id,
            Block::STONE.default_state.id,
        );
        assert_eq!(column_state(soul_sand, water), up);
        assert_eq!(column_state(magma, water), down);
        assert_eq!(column_state(magma, up), down);
        assert_eq!(column_state(down, water), down);
        assert_eq!(column_state(stone, up), water);
        assert_eq!(column_state(stone, water), water);
        assert!(can_occupy(water));
        assert!(can_occupy(up));
        assert!(!can_occupy(flowing_water_state()));
        assert!(!can_occupy(BlockStateId::AIR));
    }
}
