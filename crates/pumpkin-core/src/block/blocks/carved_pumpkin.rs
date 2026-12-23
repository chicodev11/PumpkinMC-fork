use std::sync::Arc;

use pumpkin_data::{
    Block, BlockDirection, BlockId, BlockStateId, block_properties::WallTorchLikeProperties,
    entity::EntityType, world::WorldEvent,
};
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use pumpkin_world::world::BlockFlags;

use crate::{
    block::{BlockBehaviour, BlockMetadata, OnPlaceArgs, PlacedArgs},
    entity::{
        Entity, EntityBase,
        passive::{
            copper_golem::{CopperGolemEntity, WeatherState},
            iron_golem::IronGolemEntity,
            snow_golem::SnowGolemEntity,
        },
    },
    world::World,
};

const SNOW_GOLEM_BASE: [&str; 3] = [" ", "#", "#"];
const SNOW_GOLEM_FULL: [&str; 3] = ["^", "#", "#"];
const IRON_GOLEM_BASE: [&str; 3] = ["~ ~", "###", "~#~"];
const IRON_GOLEM_FULL: [&str; 3] = ["~^~", "###", "~#~"];

pub struct GolemPattern {
    rows: &'static [&'static str],
    origin: BlockPos,
    forwards: BlockDirection,
    up: BlockDirection,
}

impl GolemPattern {
    /// Vanilla `BlockPatternMatch.getForwards`.
    pub(crate) const fn forwards(&self) -> BlockDirection {
        self.forwards
    }

    /// Vanilla `BlockPatternMatch.getBlock(right, down, 0)`.
    pub(crate) fn block_pos(&self, right: i32, down: i32) -> BlockPos {
        let up = self.up.to_offset();
        let right_vector = self.forwards.to_offset().cross(&up);
        self.origin.offset(up * -down + right_vector * right)
    }

    pub(crate) fn cells(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let width = self.rows[0].len() as i32;
        (0..width).flat_map(move |x| (0..self.rows.len() as i32).map(move |y| self.block_pos(x, y)))
    }
}

fn cell_matches(cell: u8, world: &World, pos: &BlockPos, entity_type: &EntityType) -> bool {
    match cell {
        b'^' => {
            let block = world.get_block(pos);
            block == &Block::CARVED_PUMPKIN || block == &Block::JACK_O_LANTERN
        }
        b'#' if entity_type == &EntityType::SNOW_GOLEM => {
            world.get_block(pos) == &Block::SNOW_BLOCK
        }
        b'#' => world.get_block(pos) == &Block::IRON_BLOCK,
        b'~' => world.get_block_state(pos).is_air(),
        _ => true,
    }
}

fn find_pattern(
    world: &World,
    origin: &BlockPos,
    entity_type: &'static EntityType,
    rows: &'static [&'static str],
) -> Option<GolemPattern> {
    find_block_pattern(origin, rows, |cell, pos| {
        cell_matches(cell, world, pos, entity_type)
    })
}

/// Vanilla `BlockPattern.find` for a one-deep pattern: every corner from `origin` up to the
/// pattern's size in +x, +y, +z, in all 24 orientations, first match wins.
pub(crate) fn find_block_pattern(
    origin: &BlockPos,
    rows: &'static [&'static str],
    cell_matches: impl Fn(u8, &BlockPos) -> bool,
) -> Option<GolemPattern> {
    let dist = rows.len().max(rows[0].len()) as i32;
    for z in 0..dist {
        for y in 0..dist {
            for x in 0..dist {
                let test_pos = origin.offset(Vector3::new(x, y, z));
                for forwards in BlockDirection::all() {
                    for up in BlockDirection::all() {
                        if up == forwards || up == forwards.opposite() {
                            continue;
                        }
                        let pattern = GolemPattern {
                            rows,
                            origin: test_pos,
                            forwards,
                            up,
                        };
                        let matched = rows.iter().enumerate().all(|(down, row)| {
                            row.bytes().enumerate().all(|(right, cell)| {
                                cell_matches(cell, &pattern.block_pos(right as i32, down as i32))
                            })
                        });
                        if matched {
                            return Some(pattern);
                        }
                    }
                }
            }
        }
    }
    None
}

#[must_use]
pub fn can_spawn_golem(world: &World, top_pos: &BlockPos) -> bool {
    find_pattern(world, top_pos, &EntityType::SNOW_GOLEM, &SNOW_GOLEM_BASE).is_some()
        || find_pattern(world, top_pos, &EntityType::IRON_GOLEM, &IRON_GOLEM_BASE).is_some()
        || find_copper_golem_pattern(world, top_pos).is_some()
}

/// Vanilla's copper golem pattern: a pumpkin on (or beside) a copper block.
struct CopperGolemPattern {
    pumpkin: BlockPos,
    copper: BlockPos,
}

fn find_copper_golem_pattern(world: &World, origin: &BlockPos) -> Option<CopperGolemPattern> {
    let requires_pumpkin = is_pumpkin(world.get_block(origin));
    // BlockPattern.find scans a 2x2x2 cube, X first, then forward/up orientations.
    for z in 0..=1 {
        for y in 0..=1 {
            for x in 0..=1 {
                let pumpkin = origin.offset(pumpkin_util::math::vector3::Vector3::new(x, y, z));
                if requires_pumpkin && !is_pumpkin(world.get_block(&pumpkin)) {
                    continue;
                }
                for direction in [
                    BlockDirection::South,
                    BlockDirection::North,
                    BlockDirection::East,
                    BlockDirection::West,
                    BlockDirection::Up,
                    BlockDirection::Down,
                ] {
                    let copper = pumpkin.offset(direction.to_offset());
                    let body = world.get_block(&copper);
                    if body.id.has_tag(&pumpkin_data::tag::Block::MINECRAFT_COPPER) {
                        return Some(CopperGolemPattern { pumpkin, copper });
                    }
                }
            }
        }
    }
    None
}

fn is_pumpkin(block: &Block) -> bool {
    block == &Block::CARVED_PUMPKIN || block == &Block::JACK_O_LANTERN
}

fn spawn_copper_golem(world: &Arc<World>, pattern: &CopperGolemPattern) {
    let (pumpkin, copper) = (&pattern.pumpkin, &pattern.copper);
    let (pumpkin_block, pumpkin_state) = world.get_block_and_state(pumpkin);
    if !is_pumpkin(pumpkin_block) {
        return;
    }
    let (body, copper_state) = world.get_block_and_state_id(copper);
    let facing = WallTorchLikeProperties::from_state_id(pumpkin_state.id).facing;
    let position = pumpkin.to_f64().add_raw(0.0, 0.05, 0.0);
    let golem = CopperGolemEntity::new(Entity::new(
        world.clone(),
        position,
        &EntityType::COPPER_GOLEM,
    ));
    let weather_state = match body.id {
        BlockId::EXPOSED_COPPER | BlockId::WAXED_EXPOSED_COPPER => WeatherState::Exposed,
        BlockId::WEATHERED_COPPER | BlockId::WAXED_WEATHERED_COPPER => WeatherState::Weathered,
        BlockId::OXIDIZED_COPPER | BlockId::WAXED_OXIDIZED_COPPER => WeatherState::Oxidized,
        _ => WeatherState::Unaffected,
    };
    golem.set_weather_state(weather_state);
    let golem_entity: Arc<dyn EntityBase> = golem.clone();
    if construct_cancelled(world, &golem_entity, vec![*pumpkin, *copper]) {
        return;
    }
    if !world.spawn_entity(golem.clone()) {
        return;
    }
    // Vanilla `spawnGolemInWorld`, which the copper golem goes through as well.
    summoned_nearby(world, golem_entity.as_ref(), 5.0);
    for (position, state) in [(*pumpkin, pumpkin_state.id), (*copper, copper_state)] {
        world.set_block_state(
            &position,
            Block::AIR.default_state.id,
            BlockFlags::NOTIFY_LISTENERS,
        );
        world.sync_world_event(
            WorldEvent::ParticlesAndSoundDestroyBlock,
            position,
            i32::from(state.as_u16()),
        );
    }
    for position in [pumpkin, copper] {
        world.update_neighbors_at(position, &Block::AIR, None);
    }
    let chest_state =
        super::chests::CopperChestBlock::get_from_copper_block(body, facing, world, copper);
    world.set_block_state(copper, chest_state, BlockFlags::NOTIFY_LISTENERS);
    golem.play_spawn_sound();
}

fn try_spawn_golem(world: &Arc<World>, top_pos: &BlockPos) {
    if let Some(pattern) = find_pattern(world, top_pos, &EntityType::SNOW_GOLEM, &SNOW_GOLEM_FULL) {
        let spawn_pos = pattern.block_pos(0, 2);
        let golem = SnowGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::default(),
            &EntityType::SNOW_GOLEM,
        ));
        spawn_golem_in_world(world, &pattern, &(golem as Arc<dyn EntityBase>), spawn_pos);
        return;
    }
    if let Some(pattern) = find_pattern(world, top_pos, &EntityType::IRON_GOLEM, &IRON_GOLEM_FULL) {
        let spawn_pos = pattern.block_pos(1, 2);
        let golem = IronGolemEntity::new(Entity::new(
            world.clone(),
            Vector3::default(),
            &EntityType::IRON_GOLEM,
        ));
        golem.set_player_created(true);
        spawn_golem_in_world(world, &pattern, &(golem as Arc<dyn EntityBase>), spawn_pos);
        return;
    }
    if let Some(pattern) = find_copper_golem_pattern(world, top_pos) {
        spawn_copper_golem(world, &pattern);
    }
}

/// Vanilla `SUMMONED_ENTITY` for every player within `range` of the summoned entity's box.
pub(crate) fn summoned_nearby(world: &World, entity: &dyn EntityBase, range: f64) {
    let area = entity.get_entity().bounding_box.load().expand_all(range);
    for player in world.get_players_at_box(&area) {
        player.trigger_summoned_entity(entity);
    }
}

/// Paper `EntityConstructEvent`: `true` when a plugin cancelled building `entity` out of
/// `blocks` (the blocks then stay).
pub(crate) fn construct_cancelled(
    world: &World,
    entity: &Arc<dyn EntityBase>,
    blocks: Vec<BlockPos>,
) -> bool {
    world
        .plugin_event(|| {
            crate::plugin::api::events::entity::entity_construct::EntityConstructEvent {
                entity: entity.clone(),
                blocks,
                cancelled: false,
            }
        })
        .is_some_and(|event| event.cancelled)
}

fn spawn_golem_in_world(
    world: &Arc<World>,
    pattern: &GolemPattern,
    golem: &Arc<dyn EntityBase>,
    spawn_pos: BlockPos,
) {
    if construct_cancelled(world, golem, pattern.cells().collect()) {
        return;
    }
    for pos in pattern.cells() {
        let state_id = world.get_block_state_id(&pos);
        world.set_block_state(
            &pos,
            Block::AIR.default_state.id,
            BlockFlags::NOTIFY_LISTENERS,
        );
        world.sync_world_event(
            WorldEvent::ParticlesAndSoundDestroyBlock,
            pos,
            i32::from(state_id.as_u16()),
        );
    }

    let entity = golem.get_entity();
    entity.set_pos(Vector3::new(
        f64::from(spawn_pos.0.x) + 0.5,
        f64::from(spawn_pos.0.y) + 0.05,
        f64::from(spawn_pos.0.z) + 0.5,
    ));
    world.spawn_entity(golem.clone());

    summoned_nearby(world, golem.as_ref(), 5.0);

    for pos in pattern.cells() {
        world.update_neighbors_at(&pos, &Block::AIR, None);
    }
}

pub struct CarvedPumpkinBlock;

impl BlockMetadata for CarvedPumpkinBlock {
    fn ids() -> Box<[BlockId]> {
        [BlockId::JACK_O_LANTERN, BlockId::CARVED_PUMPKIN].into()
    }
}

impl BlockBehaviour for CarvedPumpkinBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut props = WallTorchLikeProperties::default(args.block);
        props.facing = args
            .player
            .living_entity
            .entity
            .get_horizontal_facing()
            .opposite();
        props.to_state_id(args.block)
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        if Block::from_state_id(args.old_state_id) == args.block {
            return;
        }
        try_spawn_golem(args.world, args.position);
    }
}
