use crate::entity::EntityBase;
use std::sync::Arc;

use crate::{
    block::{
        BlockBehaviour, CanPlaceAtArgs, GetStateForNeighborUpdateArgs, OnLandedUponArgs,
        OnPlaceArgs, OnProjectileHitArgs, OnScheduledTickArgs, PathComputationType, RandomTickArgs,
    },
    entity::{
        falling::FallingEntity,
        player::Player,
        projectile::{may_break, may_interact},
    },
    world::World,
};
use pumpkin_data::{
    Block, BlockDirection, BlockId, BlockState, BlockStateId,
    block_properties::{
        IcicleLikeProperties, PointedDripstoneLikeProperties, SpeleothemThickness,
        VerticalDirection,
    },
    entity::EntityType,
    fluid::Fluid,
    game_event::GameEvent,
    tag::{self, Taggable},
    world::WorldEvent,
};
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_util::math::{boundingbox::BoundingBox, position::BlockPos};
use pumpkin_world::{
    tick::TickPriority,
    world::{BlockAccessor, BlockFlags},
};
use rand::RngExt;

const MAX_SEARCH_LENGTH_WHEN_CHECKING_DRIP_TYPE: i32 = 11;
const MAX_SEARCH_LENGTH_BETWEEN_STALACTITE_TIP_AND_CAULDRON: i32 = 11;
const WATER_TRANSFER_PROBABILITY_PER_RANDOM_TICK: f32 = 0.175_781_25;
const LAVA_TRANSFER_PROBABILITY_PER_RANDOM_TICK: f32 = 0.058_593_75;
const GROWTH_PROBABILITY_PER_RANDOM_TICK: f32 = 0.011_377_778;
const MAX_STALAGMITE_SEARCH_RANGE_WHEN_GROWING: i32 = 10;
const POINTED_DRIPSTONE_MAX_GROWTH_LENGTH: i32 = 7;
const SULFUR_SPIKE_MAX_GROWTH_LENGTH: i32 = 2;
const ICICLE_MAX_GROWTH_LENGTH: i32 = 4;
/// 26.4 `IcicleBlock.BREAKS_IF_ABOVE_LIGHT_LEVEL`.
const ICICLE_BREAKS_IF_ABOVE_LIGHT_LEVEL: u8 = 4;
const REQUIRED_SPACE_TO_DRIP_THROUGH_NON_SOLID_BLOCK: BoundingBox =
    BoundingBox::new_array([0.375, 0.0, 0.375], [0.625, 1.0, 0.625]);

/// The `SpeleothemBlock` properties shared by every speleothem; 26.4 `IcicleBlock` adds
/// `attached`, so its states use another generated property set.
#[derive(Clone, Copy)]
struct SpeleothemProps {
    vertical_direction: VerticalDirection,
    thickness: SpeleothemThickness,
    waterlogged: bool,
    attached: bool,
}

impl SpeleothemProps {
    fn from_state_id(state_id: BlockStateId) -> Self {
        if state_id.to_block() == &Block::ICICLE {
            let props = IcicleLikeProperties::from_state_id(state_id);
            Self {
                vertical_direction: props.vertical_direction,
                thickness: props.thickness,
                waterlogged: props.waterlogged,
                attached: props.attached,
            }
        } else {
            let props = PointedDripstoneLikeProperties::from_state_id(state_id);
            Self {
                vertical_direction: props.vertical_direction,
                thickness: props.thickness,
                waterlogged: props.waterlogged,
                attached: false,
            }
        }
    }

    fn default(block: &Block) -> Self {
        Self::from_state_id(block.default_state.id)
    }

    fn to_state_id(self, block: &Block) -> BlockStateId {
        if block == &Block::ICICLE {
            IcicleLikeProperties {
                attached: self.attached,
                thickness: self.thickness,
                vertical_direction: self.vertical_direction,
                waterlogged: self.waterlogged,
            }
            .to_state_id(block)
        } else {
            let mut props = PointedDripstoneLikeProperties::default(block);
            props.vertical_direction = self.vertical_direction;
            props.thickness = self.thickness;
            props.waterlogged = self.waterlogged;
            props.to_state_id(block)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CauldronDripFluid {
    Water,
    Lava,
}

#[pumpkin_block_from_tag("minecraft:speleothems")]
pub struct DripstoneBlock;

impl BlockBehaviour for DripstoneBlock {
    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        args.player.map_or_else(
            || {
                is_valid_placement(
                    args.block_accessor,
                    args.block,
                    args.position,
                    SpeleothemProps::from_state_id(args.state.id).vertical_direction,
                )
            },
            |player| {
                calculate_tip_direction(args.block_accessor, args.block, args.position, player)
                    .is_some()
            },
        )
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let Some(tip_direction) =
            calculate_tip_direction(args.world, args.block, args.position, args.player)
        else {
            return Block::AIR.default_state.id;
        };
        let mut dripstone_props = SpeleothemProps::default(args.block);
        dripstone_props.waterlogged = args.replacing.water_source();
        dripstone_props.vertical_direction = tip_direction;
        dripstone_props.thickness = calculate_thickness(
            args.world,
            args.block,
            args.position,
            tip_direction,
            !args.player.get_entity().is_sneaking(),
        );
        if args.block == &Block::ICICLE {
            // 26.4 `IcicleBlock.getStateForPlacement`: attached when placed as a start position.
            let behind = step_vertical(args.position, flip_dir(tip_direction));
            dripstone_props.attached = args.world.get_block(&behind) != args.block;
        }
        dripstone_props.to_state_id(args.block)
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let mut dripstone_props = SpeleothemProps::from_state_id(args.state_id);
        if dripstone_props.waterlogged {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }
        // Vanilla `SpeleothemBlock.updateShape`: an unsupported speleothem falls (stalactite)
        // or breaks (stalagmite) on a scheduled tick instead of vanishing.
        if dripstone_props.vertical_direction == VerticalDirection::Down
            && args
                .world
                .is_block_tick_scheduled(args.position, args.block)
        {
            return args.state_id;
        }
        let tip_direction = dripstone_props.vertical_direction;
        let neighbor_direction = match args.direction {
            BlockDirection::Up => VerticalDirection::Up,
            BlockDirection::Down => VerticalDirection::Down,
            _ => return args.state_id,
        };
        if neighbor_direction != tip_direction
            && !is_valid_placement(args.world, args.block, args.position, tip_direction)
        {
            let delay = match tip_direction {
                VerticalDirection::Down => 2,
                VerticalDirection::Up => 1,
            };
            args.world
                .schedule_block_tick(args.block, *args.position, delay, TickPriority::Normal);
            return args.state_id;
        }
        dripstone_props.thickness = calculate_thickness(
            args.world,
            args.block,
            args.position,
            tip_direction,
            dripstone_props.thickness == SpeleothemThickness::TipMerge,
        );
        dripstone_props.to_state_id(args.block)
    }

    fn on_landed_upon(&self, args: OnLandedUponArgs<'_>) {
        let entity_pos = args.entity.get_entity().pos.load();
        let pos = BlockPos::floored(entity_pos.x, entity_pos.y, entity_pos.z);
        let (block, state_id) = args.world.get_block_and_state_id(&pos);
        if block == &Block::POINTED_DRIPSTONE || block == &Block::ICICLE {
            let props = SpeleothemProps::from_state_id(state_id);
            if props.vertical_direction == VerticalDirection::Up
                && props.thickness == SpeleothemThickness::Tip
            {
                crate::entity::cause_fall_damage(
                    args.entity,
                    args.fall_distance + 2.5,
                    2.0,
                    pumpkin_data::damage::DamageType::STALAGMITE,
                );
                return;
            }
        }
        crate::entity::cause_fall_damage(
            args.entity,
            args.fall_distance,
            1.0,
            pumpkin_data::damage::DamageType::FALL,
        );
    }

    fn on_projectile_hit(&self, args: OnProjectileHitArgs<'_>) {
        const TRIDENT_BREAK_MIN_SPEED: f64 = 0.6;

        let projectile_entity = args.projectile.get_entity();
        // `SpeleothemBlock.onProjectileHit` covers every speleothem.
        if projectile_entity.entity_type == &EntityType::TRIDENT
            && projectile_entity.velocity.load().length() > TRIDENT_BREAK_MIN_SPEED
            && may_interact(args.projectile, args.world, args.position)
            && may_break(args.projectile, args.world, args.position)
        {
            args.world
                .break_block(args.position, None, BlockFlags::NOTIFY_ALL);
        }
    }

    fn random_tick(&self, args: RandomTickArgs<'_>) {
        let state_id = args.world.get_block_state_id(args.position);
        let mut rng = rand::rng();
        if args.block == &Block::ICICLE
            && !is_stalactite_start_pos(args.world, args.block, args.position, state_id)
            && !is_stalagmite_start_pos(args.world, args.block, args.position, state_id)
            && icicle_would_melt(args.world, args.position)
        {
            // 26.4 `IcicleBlock.randomTick`
            let below_is_air = args.world.get_block_state(&args.position.down()).is_air();
            if !is_stalagmite(args.block, state_id)
                && (!is_tip(args.block, state_id, true) || below_is_air)
            {
                spawn_falling_stalactite(args.world, args.block, *args.position);
            } else {
                args.world
                    .break_block(args.position, None, BlockFlags::NOTIFY_ALL);
            }
            return;
        }
        if args.block == &Block::POINTED_DRIPSTONE {
            maybe_transfer_fluid(args.world, args.position, state_id, rng.random::<f32>());
        }
        if rng.random::<f32>() < GROWTH_PROBABILITY_PER_RANDOM_TICK
            && is_stalactite_start_pos(args.world, args.block, args.position, state_id)
        {
            // `IcicleBlock.getNaturalGrowthDirections` only grows stalactites.
            let grow_downward = args.block == &Block::ICICLE || rng.random::<bool>();
            grow_stalactite_or_stalagmite_if_possible(
                args.world,
                args.block,
                args.position,
                state_id,
                grow_downward,
            );
        }
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }

    /// Vanilla `SpeleothemBlock.tick`.
    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let state = args.world.get_block_state_id(args.position);
        if state.to_block() != args.block {
            return;
        }
        let props = SpeleothemProps::from_state_id(state);
        if props.vertical_direction == VerticalDirection::Up {
            if !is_valid_placement(
                &**args.world,
                args.block,
                args.position,
                VerticalDirection::Up,
            ) {
                args.world
                    .break_block(args.position, None, BlockFlags::NOTIFY_ALL);
            }
            return;
        }
        spawn_falling_stalactite(args.world, args.block, *args.position);
    }
}

/// Vanilla `spawnFallingStalactite`: the whole hanging column drops, the tip hurting what it
/// lands on.
fn spawn_falling_stalactite(world: &Arc<World>, block: &Block, pos: BlockPos) {
    let mut current = pos;
    let mut state = world.get_block_state_id(&current);
    while is_stalactite(block, state) {
        let falling = FallingEntity::replace_spawn(world, current, state);
        if is_tip(block, state, true) {
            let size = (1 + pos.0.y - current.0.y).max(6);
            // A plugin may cancel the spawn; the column still stops at the tip.
            if let Some(falling) = falling {
                #[expect(clippy::cast_precision_loss, reason = "small heights")]
                falling.set_hurts_entities(size as f32, 40);
            }
            break;
        }
        current = current.down();
        state = world.get_block_state_id(&current);
    }
}

#[derive(Clone, Copy)]
struct FluidAboveStalactite {
    pos: BlockPos,
    fluid: CauldronDripFluid,
    from_mud: bool,
}

pub(crate) fn cauldron_drip_fluid(
    world: &World,
    cauldron_pos: &BlockPos,
) -> Option<CauldronDripFluid> {
    let tip_pos = find_stalactite_tip_above_cauldron(world, cauldron_pos)?;
    let (tip_block, tip_state_id) = world.get_block_and_state_id(&tip_pos);
    get_fluid_above_stalactite(world, tip_block, &tip_pos, tip_state_id).map(|info| info.fluid)
}

pub(crate) fn maybe_transfer_fluid(
    world: &Arc<World>,
    pos: &BlockPos,
    state_id: BlockStateId,
    random_value: f32,
) {
    if random_value >= WATER_TRANSFER_PROBABILITY_PER_RANDOM_TICK {
        return;
    }
    if !is_stalactite_start_pos(world, &Block::POINTED_DRIPSTONE, pos, state_id) {
        return;
    }
    let Some(fluid_info) =
        get_fluid_above_stalactite(world, &Block::POINTED_DRIPSTONE, pos, state_id)
    else {
        return;
    };
    let transfer_probability = match fluid_info.fluid {
        CauldronDripFluid::Water => WATER_TRANSFER_PROBABILITY_PER_RANDOM_TICK,
        CauldronDripFluid::Lava => LAVA_TRANSFER_PROBABILITY_PER_RANDOM_TICK,
    };
    if random_value >= transfer_probability {
        return;
    }
    let Some(tip_pos) = find_tip(
        world,
        &Block::POINTED_DRIPSTONE,
        pos,
        state_id,
        MAX_SEARCH_LENGTH_WHEN_CHECKING_DRIP_TYPE,
        false,
    ) else {
        return;
    };

    if fluid_info.from_mud && fluid_info.fluid == CauldronDripFluid::Water {
        world.set_block_state(
            &fluid_info.pos,
            Block::CLAY.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        // Mud is 14/16 high.
        crate::block::blocks::farmland::push_entities_up_slice(
            world,
            &fluid_info.pos,
            14.0 / 16.0,
            1.0,
        );
        world.emit_game_event(
            GameEvent::BlockChange.name(),
            fluid_info.pos.to_centered_f64(),
        );
        world.sync_world_event(WorldEvent::DripstoneDrip, tip_pos, 0);
        return;
    }

    if let Some((cauldron_pos, cauldron_block)) =
        find_fillable_cauldron_below_stalactite_tip(world, &tip_pos, fluid_info.fluid)
    {
        world.sync_world_event(WorldEvent::DripstoneDrip, tip_pos, 0);
        let fall_distance = (tip_pos.0.y - cauldron_pos.0.y).max(0);
        let delay = 50 + fall_distance;
        world.schedule_block_tick(cauldron_block, cauldron_pos, delay, TickPriority::Normal);
    }
}

fn grow_stalactite_or_stalagmite_if_possible(
    world: &Arc<World>,
    speleothem: &Block,
    stalactite_start_pos: &BlockPos,
    stalactite_start_state_id: BlockStateId,
    grow_downward: bool,
) {
    if !can_speleothem_grow(world, speleothem, stalactite_start_pos) {
        return;
    }
    let max_growth_length = if speleothem == &Block::SULFUR_SPIKE {
        SULFUR_SPIKE_MAX_GROWTH_LENGTH
    } else if speleothem == &Block::ICICLE {
        ICICLE_MAX_GROWTH_LENGTH
    } else {
        POINTED_DRIPSTONE_MAX_GROWTH_LENGTH
    };
    let Some(tip_pos) = find_tip(
        world,
        speleothem,
        stalactite_start_pos,
        stalactite_start_state_id,
        max_growth_length,
        false,
    ) else {
        return;
    };
    let (tip_block, tip_state_id) = world.get_block_and_state_id(&tip_pos);
    if !is_free_hanging_stalactite(tip_block, tip_state_id)
        || !can_tip_grow(world, speleothem, &tip_pos, VerticalDirection::Down)
    {
        return;
    }

    if grow_downward {
        grow_speleothem(world, speleothem, &tip_pos, VerticalDirection::Down);
    } else {
        grow_stalagmite_below(world, speleothem, &tip_pos);
    }
}

/// 26.4 `IcicleBlock.wouldMelt`.
fn icicle_would_melt(world: &World, pos: &BlockPos) -> bool {
    world.water_evaporates(pos)
        || world.get_block_light_level(pos).unwrap_or(0) > ICICLE_BREAKS_IF_ABOVE_LIGHT_LEVEL
        || world
            .get_block(&pos.down())
            .has_tag(&tag::Block::MINECRAFT_MELTS_ICICLE_ABOVE)
        || world
            .get_block(&pos.down_height(2))
            .has_tag(&tag::Block::MINECRAFT_MELTS_ICICLE_ABOVE)
}

fn is_still_fluid_source(world: &World, pos: &BlockPos, expected: &Fluid) -> bool {
    let (fluid, fluid_state) = world.get_fluid_and_fluid_state(pos);
    fluid_state.is_source && fluid.matches_type(expected)
}

fn can_speleothem_grow(world: &World, speleothem: &Block, start_pos: &BlockPos) -> bool {
    if speleothem == &Block::SULFUR_SPIKE {
        return world.get_block(&start_pos.up()) == &Block::SULFUR;
    }
    if speleothem == &Block::ICICLE {
        // 26.4 `IcicleBlock.canGrow`: on packed ice, not melting, and still a stalactite.
        return world.get_block(&start_pos.up()) == &Block::PACKED_ICE
            && !icicle_would_melt(world, start_pos)
            && is_stalactite(speleothem, world.get_block_state_id(start_pos));
    }
    if world.get_block(&start_pos.up()) != &Block::DRIPSTONE_BLOCK {
        return false;
    }
    let above_two = start_pos.up_height(2);
    is_still_fluid_source(world, &above_two, &Fluid::WATER)
}

fn can_tip_grow(
    world: &World,
    speleothem: &Block,
    tip_pos: &BlockPos,
    grow_dir: VerticalDirection,
) -> bool {
    let grow_pos = step_vertical(tip_pos, grow_dir);
    if world.get_fluid(&grow_pos).id != Fluid::EMPTY.id {
        return false;
    }
    let (block, state) = world.get_block_and_state(&grow_pos);
    state.is_air()
        || is_unmerged_tip_with_direction(block, state.id, speleothem, flip_dir(grow_dir))
}

fn grow_speleothem(
    world: &Arc<World>,
    speleothem: &Block,
    grow_from_pos: &BlockPos,
    grow_to_dir: VerticalDirection,
) {
    let target_pos = step_vertical(grow_from_pos, grow_to_dir);
    let (existing_block, existing_state) = world.get_block_and_state(&target_pos);
    // 26.4 `IcicleBlock.shouldMergeTips` is false.
    if speleothem != &Block::ICICLE
        && is_unmerged_tip_with_direction(
            existing_block,
            existing_state.id,
            speleothem,
            flip_dir(grow_to_dir),
        )
    {
        let (stalactite_pos, stalagmite_pos) = if grow_to_dir == VerticalDirection::Down {
            (target_pos.up(), target_pos)
        } else {
            (target_pos, target_pos.down())
        };
        place_grown_speleothem(
            world,
            speleothem,
            &stalactite_pos,
            VerticalDirection::Down,
            SpeleothemThickness::TipMerge,
        );
        place_grown_speleothem(
            world,
            speleothem,
            &stalagmite_pos,
            VerticalDirection::Up,
            SpeleothemThickness::TipMerge,
        );
    } else if existing_state.is_air() || existing_block == &Block::WATER {
        place_grown_speleothem(
            world,
            speleothem,
            &target_pos,
            grow_to_dir,
            SpeleothemThickness::Tip,
        );
    }
}

fn place_grown_speleothem(
    world: &Arc<World>,
    speleothem: &Block,
    pos: &BlockPos,
    direction: VerticalDirection,
    thickness: SpeleothemThickness,
) {
    let mut props = SpeleothemProps::default(speleothem);
    props.vertical_direction = direction;
    props.thickness = thickness;
    props.waterlogged = is_still_fluid_source(world, pos, &Fluid::WATER);
    // The shape updates give the rest of the column its thickness.
    world.set_block_state(pos, props.to_state_id(speleothem), BlockFlags::NOTIFY_ALL);
}

fn grow_stalagmite_below(world: &Arc<World>, speleothem: &Block, pos_above_stalagmite: &BlockPos) {
    let mut scan_pos = *pos_above_stalagmite;
    for _ in 0..MAX_STALAGMITE_SEARCH_RANGE_WHEN_GROWING {
        scan_pos = scan_pos.down();
        if world.get_fluid(&scan_pos).id != Fluid::EMPTY.id {
            return;
        }
        let (block, state) = world.get_block_and_state(&scan_pos);
        if is_unmerged_tip_with_direction(block, state.id, speleothem, VerticalDirection::Up)
            && can_tip_grow(world, speleothem, &scan_pos, VerticalDirection::Up)
        {
            grow_speleothem(world, speleothem, &scan_pos, VerticalDirection::Up);
            return;
        }
        let below_scan = scan_pos.down();
        if can_support_dripstone(
            world.as_ref(),
            speleothem,
            &below_scan,
            VerticalDirection::Down,
        ) && !world
            .get_fluid(&below_scan)
            .has_tag(&tag::Fluid::MINECRAFT_WATER)
        {
            grow_speleothem(world, speleothem, &below_scan, VerticalDirection::Up);
            return;
        }
        if speleothem == &Block::POINTED_DRIPSTONE && !can_drip_through(world, &scan_pos, state) {
            return;
        }
    }
}

fn get_fluid_above_stalactite(
    world: &World,
    speleothem: &Block,
    stalactite_pos: &BlockPos,
    stalactite_state_id: BlockStateId,
) -> Option<FluidAboveStalactite> {
    if !is_stalactite(speleothem, stalactite_state_id) {
        return None;
    }
    let root_pos = find_root_block(
        world,
        speleothem,
        stalactite_pos,
        stalactite_state_id,
        MAX_SEARCH_LENGTH_WHEN_CHECKING_DRIP_TYPE,
    )?;
    let above_pos = root_pos.up();
    let above_block = world.get_block(&above_pos);
    if above_block == &Block::MUD && !world.water_evaporates(&above_pos) {
        return Some(FluidAboveStalactite {
            pos: above_pos,
            fluid: CauldronDripFluid::Water,
            from_mud: true,
        });
    }
    let (fluid, fluid_state) = world.get_fluid_and_fluid_state(&above_pos);
    let drip_fluid = if fluid_state.is_source && fluid.matches_type(&Fluid::WATER) {
        CauldronDripFluid::Water
    } else if fluid_state.is_source && fluid.matches_type(&Fluid::LAVA) {
        CauldronDripFluid::Lava
    } else {
        return None;
    };
    Some(FluidAboveStalactite {
        pos: above_pos,
        fluid: drip_fluid,
        from_mud: false,
    })
}

fn find_root_block(
    world: &World,
    speleothem: &Block,
    pos: &BlockPos,
    state_id: BlockStateId,
    max_steps: i32,
) -> Option<BlockPos> {
    let tip_dir = SpeleothemProps::from_state_id(state_id).vertical_direction;
    let step_dir = flip_dir(tip_dir);
    let mut current = *pos;
    for _ in 1..max_steps {
        current = step_vertical(&current, step_dir);
        if is_outside_build_height(world, current.0.y) {
            return None;
        }
        let (block, cur_state_id) = world.get_block_and_state_id(&current);
        if block != speleothem {
            return Some(current);
        }
        if SpeleothemProps::from_state_id(cur_state_id).vertical_direction != tip_dir {
            return None;
        }
    }
    None
}

fn find_tip(
    world: &World,
    speleothem: &Block,
    pos: &BlockPos,
    state_id: BlockStateId,
    max_steps: i32,
    include_merged: bool,
) -> Option<BlockPos> {
    if is_tip(speleothem, state_id, include_merged) {
        return Some(*pos);
    }
    let search_dir = SpeleothemProps::from_state_id(state_id).vertical_direction;
    let mut current = *pos;
    for _ in 1..max_steps {
        current = step_vertical(&current, search_dir);
        if is_outside_build_height(world, current.0.y) {
            return None;
        }
        let (block, cur_state_id) = world.get_block_and_state_id(&current);
        if is_tip(block, cur_state_id, include_merged) && block == speleothem {
            let props = SpeleothemProps::from_state_id(cur_state_id);
            if props.vertical_direction == search_dir {
                return Some(current);
            }
        }
        if block != speleothem
            || SpeleothemProps::from_state_id(cur_state_id).vertical_direction != search_dir
        {
            return None;
        }
    }
    None
}

fn find_fillable_cauldron_below_stalactite_tip(
    world: &World,
    stalactite_tip_pos: &BlockPos,
    fluid: CauldronDripFluid,
) -> Option<(BlockPos, &'static Block)> {
    let mut current = *stalactite_tip_pos;
    for _ in 1..MAX_SEARCH_LENGTH_BETWEEN_STALACTITE_TIP_AND_CAULDRON {
        current = current.down();
        if is_outside_build_height(world, current.0.y) {
            return None;
        }
        let (block, state) = world.get_block_and_state(&current);
        if can_cauldron_receive_drip(block.id, state.id, fluid) {
            return Some((current, block));
        }
        if !can_drip_through(world, &current, state) {
            return None;
        }
    }
    None
}

fn find_stalactite_tip_above_cauldron(world: &World, cauldron_pos: &BlockPos) -> Option<BlockPos> {
    let mut current = *cauldron_pos;
    for _ in 1..MAX_SEARCH_LENGTH_BETWEEN_STALACTITE_TIP_AND_CAULDRON {
        current = current.up();
        if is_outside_build_height(world, current.0.y) {
            return None;
        }
        let (block, state) = world.get_block_and_state(&current);
        if is_free_hanging_stalactite(block, state.id) {
            return Some(current);
        }
        if !can_drip_through(world, &current, state) {
            return None;
        }
    }
    None
}

fn can_cauldron_receive_drip(
    block_id: BlockId,
    _state_id: BlockStateId,
    fluid: CauldronDripFluid,
) -> bool {
    match block_id {
        BlockId::CAULDRON => true,
        // Vanilla `LayeredCauldronBlock.canReceiveStalactiteDrip`: water cauldron accepts water
        // regardless of fullness when scheduling; `receiveStalactiteDrip` checks `!isFull`.
        BlockId::WATER_CAULDRON => fluid == CauldronDripFluid::Water,
        _ => false,
    }
}

fn can_drip_through(world: &World, pos: &BlockPos, state: &BlockState) -> bool {
    if state.is_air() {
        return true;
    }
    if state.is_solid_render() || world.get_fluid(pos).id != Fluid::EMPTY.id {
        return false;
    }
    !state
        .get_block_collision_shapes()
        .any(|shape| shape.intersects(&REQUIRED_SPACE_TO_DRIP_THROUGH_NON_SOLID_BLOCK))
}

fn is_stalactite_start_pos(
    world: &World,
    speleothem: &Block,
    pos: &BlockPos,
    state_id: BlockStateId,
) -> bool {
    is_stalactite(speleothem, state_id) && world.get_block(&pos.up()) != speleothem
}

fn is_stalagmite_start_pos(
    world: &World,
    speleothem: &Block,
    pos: &BlockPos,
    state_id: BlockStateId,
) -> bool {
    is_stalagmite(speleothem, state_id) && world.get_block(&pos.down()) != speleothem
}

fn is_stalagmite(block: &Block, state_id: BlockStateId) -> bool {
    block.has_tag(&tag::Block::MINECRAFT_SPELEOTHEMS)
        && SpeleothemProps::from_state_id(state_id).vertical_direction == VerticalDirection::Up
}

fn is_stalactite(block: &Block, state_id: BlockStateId) -> bool {
    block.has_tag(&tag::Block::MINECRAFT_SPELEOTHEMS)
        && SpeleothemProps::from_state_id(state_id).vertical_direction == VerticalDirection::Down
}

fn is_free_hanging_stalactite(block: &Block, state_id: BlockStateId) -> bool {
    if !block.has_tag(&tag::Block::MINECRAFT_SPELEOTHEMS) {
        return false;
    }
    let props = SpeleothemProps::from_state_id(state_id);
    props.vertical_direction == VerticalDirection::Down
        && props.thickness == SpeleothemThickness::Tip
        && !props.waterlogged
}

fn is_tip(block: &Block, state_id: BlockStateId, include_merged: bool) -> bool {
    if !block.has_tag(&tag::Block::MINECRAFT_SPELEOTHEMS) {
        return false;
    }
    let thickness = SpeleothemProps::from_state_id(state_id).thickness;
    thickness == SpeleothemThickness::Tip
        || (include_merged && thickness == SpeleothemThickness::TipMerge)
}

fn is_unmerged_tip_with_direction(
    block: &Block,
    state_id: BlockStateId,
    expected_block: &Block,
    tip_dir: VerticalDirection,
) -> bool {
    block == expected_block
        && is_tip(block, state_id, false)
        && SpeleothemProps::from_state_id(state_id).vertical_direction == tip_dir
}

fn step_vertical(pos: &BlockPos, dir: VerticalDirection) -> BlockPos {
    match dir {
        VerticalDirection::Up => pos.up(),
        VerticalDirection::Down => pos.down(),
    }
}

const fn is_outside_build_height(world: &World, y: i32) -> bool {
    y < world.dimension.min_y || y >= world.dimension.min_y + world.dimension.height
}

/// Vanilla `SpeleothemBlock.calculateTipDirection`: away from where the player looks when that
/// side holds it, else the other way.
fn calculate_tip_direction(
    block_accessor: &dyn BlockAccessor,
    speleothem: &Block,
    position: &BlockPos,
    player: &Player,
) -> Option<VerticalDirection> {
    // `getNearestLookingVerticalDirection().getOpposite()`
    let default = if player.get_entity().pitch.load() < 0.0 {
        VerticalDirection::Down
    } else {
        VerticalDirection::Up
    };
    [default, flip_dir(default)]
        .into_iter()
        .find(|&tip| is_valid_placement(block_accessor, speleothem, position, tip))
}

/// Vanilla `SpeleothemBlock.isValidSpeleothemPlacement`.
fn is_valid_placement(
    block_accessor: &dyn BlockAccessor,
    speleothem: &Block,
    position: &BlockPos,
    tip_direction: VerticalDirection,
) -> bool {
    let behind = flip_dir(tip_direction);
    can_support_dripstone(
        block_accessor,
        speleothem,
        &step_vertical(position, behind),
        behind,
    )
}

/// Vanilla `isSpeleothemWithDirection`.
fn is_speleothem_with_direction(
    block: &Block,
    state_id: BlockStateId,
    direction: VerticalDirection,
) -> bool {
    block.has_tag(&tag::Block::MINECRAFT_SPELEOTHEMS)
        && SpeleothemProps::from_state_id(state_id).vertical_direction == direction
}

/// Vanilla `SpeleothemBlock.calculateSpeleothemThickness`.
fn calculate_thickness(
    block_accessor: &dyn BlockAccessor,
    speleothem: &Block,
    position: &BlockPos,
    tip_direction: VerticalDirection,
    merge_opposing_tips: bool,
) -> SpeleothemThickness {
    let base_direction = flip_dir(tip_direction);
    let (front_block, front_state) =
        block_accessor.get_block_and_state(&step_vertical(position, tip_direction));
    if front_block == speleothem
        && is_speleothem_with_direction(front_block, front_state.id, base_direction)
    {
        let front = SpeleothemProps::from_state_id(front_state.id).thickness;
        return if merge_opposing_tips || front == SpeleothemThickness::TipMerge {
            SpeleothemThickness::TipMerge
        } else {
            SpeleothemThickness::Tip
        };
    }
    if !is_speleothem_with_direction(front_block, front_state.id, tip_direction) {
        return SpeleothemThickness::Tip;
    }
    if is_tip(front_block, front_state.id, true) {
        return SpeleothemThickness::Frustum;
    }
    let (behind_block, behind_state) =
        block_accessor.get_block_and_state(&step_vertical(position, base_direction));
    if is_speleothem_with_direction(behind_block, behind_state.id, tip_direction) {
        SpeleothemThickness::Middle
    } else {
        SpeleothemThickness::Base
    }
}

fn can_support_dripstone(
    block_accessor: &dyn BlockAccessor,
    speleothem: &Block,
    support_pos: &BlockPos,
    support_dir: VerticalDirection,
) -> bool {
    let (support_block, support_state) = block_accessor.get_block_and_state(support_pos);
    if support_block == speleothem {
        let props = SpeleothemProps::from_state_id(support_state.id);
        return props.vertical_direction == flip_dir(support_dir);
    }
    let face = match support_dir {
        VerticalDirection::Up => BlockDirection::Down,
        VerticalDirection::Down => BlockDirection::Up,
    };
    block_accessor.is_face_sturdy(support_pos, face)
}

fn flip_dir(dir: VerticalDirection) -> VerticalDirection {
    if dir == VerticalDirection::Up {
        return VerticalDirection::Down;
    }
    VerticalDirection::Up
}
