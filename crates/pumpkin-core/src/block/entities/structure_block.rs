use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use pumpkin_data::block_properties::{StructureBlockLikeProperties, StructureblockMode};
use pumpkin_data::entity::EntityType;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::{Block, BlockDirection, BlockState, BlockStateId, Mirror, Rotation};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::nbt_compress::write_gzip_compound_tag_to_bytes;
use pumpkin_util::math::block_box::BlockBox;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::random::{RandomImpl, legacy_rand::LegacyRand};
use pumpkin_world::generation::structure::template::{
    BlockStateResolver, Palette, PaletteEntry, StructureBlockInfo, StructureEntityInfo,
    StructurePlaceSettings, StructureTemplate, global_cache, place_entities,
};
use pumpkin_world::world::BlockFlags;
use rustc_hash::FxHashSet;

use crate::block::fluid::place_water_in;
use crate::world::World;
use crate::world::block_placer::WorldBlockPlacer;

use super::BlockEntity;

const SCAN_CORNER_BLOCKS_RANGE: i32 = 80;
pub const MAX_OFFSET_PER_AXIS: i32 = 48;
pub const MAX_SIZE_PER_AXIS: i32 = 48;
const DEFAULT_POS_X: i32 = 0;
const DEFAULT_POS_Y: i32 = 1;
const DEFAULT_POS_Z: i32 = 0;

#[must_use]
pub const fn mode_to_legacy_name(mode: StructureblockMode) -> &'static str {
    match mode {
        StructureblockMode::Save => "SAVE",
        StructureblockMode::Load => "LOAD",
        StructureblockMode::Corner => "CORNER",
        StructureblockMode::Data => "DATA",
    }
}

#[must_use]
pub const fn mode_from_name(name: &str) -> Option<StructureblockMode> {
    if name.eq_ignore_ascii_case("SAVE") {
        Some(StructureblockMode::Save)
    } else if name.eq_ignore_ascii_case("LOAD") {
        Some(StructureblockMode::Load)
    } else if name.eq_ignore_ascii_case("CORNER") {
        Some(StructureblockMode::Corner)
    } else if name.eq_ignore_ascii_case("DATA") {
        Some(StructureblockMode::Data)
    } else {
        None
    }
}

#[must_use]
pub const fn mode_from_packet_id(id: i32) -> StructureblockMode {
    match id {
        0 => StructureblockMode::Save,
        1 => StructureblockMode::Load,
        2 => StructureblockMode::Corner,
        _ => StructureblockMode::Data,
    }
}

#[must_use]
pub const fn mirror_to_legacy_name(mirror: Mirror) -> &'static str {
    match mirror {
        Mirror::None => "NONE",
        Mirror::LeftRight => "LEFT_RIGHT",
        Mirror::FrontBack => "FRONT_BACK",
    }
}

#[must_use]
pub const fn mirror_from_name(name: &str) -> Mirror {
    if name.eq_ignore_ascii_case("LEFT_RIGHT") {
        Mirror::LeftRight
    } else if name.eq_ignore_ascii_case("FRONT_BACK") {
        Mirror::FrontBack
    } else {
        Mirror::None
    }
}

#[must_use]
pub const fn mirror_from_packet_id(id: i32) -> Mirror {
    match id {
        1 => Mirror::LeftRight,
        2 => Mirror::FrontBack,
        _ => Mirror::None,
    }
}

#[must_use]
pub const fn rotation_to_legacy_name(rotation: Rotation) -> &'static str {
    match rotation {
        Rotation::None => "NONE",
        Rotation::Clockwise90 => "CLOCKWISE_90",
        Rotation::Rotate180 => "CLOCKWISE_180",
        Rotation::CounterClockwise90 => "COUNTERCLOCKWISE_90",
    }
}

#[must_use]
pub fn rotation_from_name(name: &str) -> Rotation {
    if name.eq_ignore_ascii_case("CLOCKWISE_90") {
        Rotation::Clockwise90
    } else if name.eq_ignore_ascii_case("CLOCKWISE_180") || name == "180" {
        Rotation::Rotate180
    } else if name.eq_ignore_ascii_case("COUNTERCLOCKWISE_90") {
        Rotation::CounterClockwise90
    } else {
        Rotation::None
    }
}

#[must_use]
pub const fn rotation_from_packet_id(id: i32) -> Rotation {
    match id.rem_euclid(4) {
        1 => Rotation::Clockwise90,
        2 => Rotation::Rotate180,
        3 => Rotation::CounterClockwise90,
        _ => Rotation::None,
    }
}

/// Parses and validates a vanilla `Identifier` string into `(namespace, path, canonical_id)`.
#[must_use]
pub fn parse_structure_identifier(raw: &str) -> Option<(String, String, String)> {
    if raw.is_empty() {
        return None;
    }
    let (namespace, path) = raw.split_once(':').unwrap_or(("minecraft", raw));
    if namespace.is_empty() || path.is_empty() {
        return None;
    }
    if !namespace
        .bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-'))
    {
        return None;
    }
    if !path
        .bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'/'))
    {
        return None;
    }
    let canonical = format!("{namespace}:{path}");
    Some((namespace.to_string(), path.to_string(), canonical))
}

/// Validates that a structure `path` cannot traverse directories when mapped under `generated/`.
#[must_use]
pub fn is_safe_generated_structure_path(path: &str) -> bool {
    !path.is_empty()
        && path
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

#[must_use]
pub fn generated_structure_file_path(
    world: &World,
    namespace: &str,
    path: &str,
) -> Option<PathBuf> {
    if !is_safe_generated_structure_path(path) {
        return None;
    }
    let mut full_path = world
        .level
        .level_folder
        .root_folder
        .join("generated")
        .join(namespace)
        .join("structure");
    for segment in path.split('/') {
        full_path.push(segment);
    }
    full_path.as_mut_os_string().push(".nbt");
    Some(full_path)
}

/// Vanilla `StructureTemplate.addToLists`: the blocks saved first. Powder snow is the only
/// full one with a dynamic shape and no block entity.
fn is_full_template_block(block: &Block, state: &BlockState) -> bool {
    block != &Block::POWDER_SNOW && state.is_collision_shape_full_block()
}

pub fn capture_structure_template_from_world(
    world: &World,
    origin: BlockPos,
    size: Vector3<i32>,
    author: &str,
    include_entities: bool,
    ignored_blocks: &[&'static Block],
) -> StructureTemplate {
    let mut template = StructureTemplate::default();
    template.set_author(author.to_string());
    if size.x < 1 || size.y < 1 || size.z < 1 {
        return template;
    }

    template.size = size;
    let end = BlockPos::new(
        origin.0.x + size.x - 1,
        origin.0.y + size.y - 1,
        origin.0.z + size.z - 1,
    );
    let min_x = origin.0.x.min(end.0.x);
    let min_y = origin.0.y.min(end.0.y);
    let min_z = origin.0.z.min(end.0.z);
    let max_x = origin.0.x.max(end.0.x);
    let max_y = origin.0.y.max(end.0.y);
    let max_z = origin.0.z.max(end.0.z);

    let mut full_blocks = Vec::new();
    let mut other_blocks = Vec::new();
    let mut block_entity_blocks = Vec::new();

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            for z in min_z..=max_z {
                let world_pos = BlockPos::new(x, y, z);
                let (block, state) = world.get_block_and_state(&world_pos);
                if block == &Block::STRUCTURE_VOID || ignored_blocks.contains(&block) {
                    continue;
                }

                let props = block
                    .properties(state.id)
                    .map(|p| p.to_props())
                    .unwrap_or_default();
                let mut entry = PaletteEntry::with_properties(block.registry_name(), props);
                entry.state_id = Some(state.id);

                let nbt = world.get_block_entity(&world_pos).map(|be| {
                    let mut tag = world.block_entity_data_nbt(be.as_ref());
                    tag.put_string("id", be.resource_location().to_string());
                    tag
                });

                let rel_pos = Vector3::new(x - min_x, y - min_y, z - min_z);
                let info = StructureBlockInfo::new(rel_pos, entry, nbt);
                if info.nbt.is_some() {
                    block_entity_blocks.push(info);
                } else if is_full_template_block(block, state) {
                    full_blocks.push(info);
                } else {
                    other_blocks.push(info);
                }
            }
        }
    }

    let mut ordered =
        Vec::with_capacity(full_blocks.len() + other_blocks.len() + block_entity_blocks.len());
    ordered.extend(full_blocks);
    ordered.extend(other_blocks);
    ordered.extend(block_entity_blocks);
    template.palettes = vec![Palette::new(ordered)];
    if include_entities {
        let min = Vector3::new(min_x, min_y, min_z);
        let max = Vector3::new(max_x + 1, max_y + 1, max_z + 1);
        fill_entity_list(world, &mut template, min, max);
    }
    template
}

/// Vanilla `StructureTemplate.fillEntityList`: every entity but players in the box.
fn fill_entity_list(
    world: &World,
    template: &mut StructureTemplate,
    min: Vector3<i32>,
    max: Vector3<i32>,
) {
    let area = BoundingBox::new(min.to_f64(), max.to_f64());
    for entity in world.get_entities_at_box(&area) {
        let base = entity.get_entity();
        let pos = base.pos.load() - min.to_f64();
        let mut nbt = NbtCompound::new();
        // `Entity.save`: a passenger is saved with its vehicle, not by itself.
        if !base.is_removed()
            && !base.has_vehicle()
            && base
                .saves_to_disk
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            entity.write_nbt(&mut nbt);
        }
        let block_pos = if base.entity_type == &EntityType::PAINTING
            && let Some([x, y, z]) = nbt.get_int_array("block_pos")
        {
            Vector3::new(x - min.x, y - min.y, z - min.z)
        } else {
            BlockPos::floored_v(pos).0
        };
        template
            .entity_info_list
            .push(StructureEntityInfo::new(pos, block_pos, nbt));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn save_structure_from_world(
    world: &World,
    raw_identifier: &str,
    origin: BlockPos,
    size: Vector3<i32>,
    author: &str,
    ignore_entities: bool,
    save_to_disk: bool,
    ignored_blocks: &[&'static Block],
) -> bool {
    let Some((namespace, path, canonical_id)) = parse_structure_identifier(raw_identifier) else {
        return false;
    };
    if !is_safe_generated_structure_path(&path) {
        return false;
    }

    let template = capture_structure_template_from_world(
        world,
        origin,
        size,
        author,
        !ignore_entities,
        ignored_blocks,
    );
    let nbt = template.save();
    let Ok(bytes) = write_gzip_compound_tag_to_bytes(nbt) else {
        return false;
    };

    global_cache().register_template(&canonical_id, Arc::from(bytes.as_slice()));

    if save_to_disk {
        let Some(file_path) = generated_structure_file_path(world, &namespace, &path) else {
            return false;
        };
        if let Some(parent) = file_path.parent()
            && std::fs::create_dir_all(parent).is_err()
        {
            return false;
        }
        if std::fs::write(file_path, &bytes).is_err() {
            return false;
        }
    }

    true
}

#[must_use]
pub fn load_or_cache_structure_template(
    world: &World,
    raw_identifier: &str,
) -> Option<Arc<StructureTemplate>> {
    let (namespace, path, canonical_id) = parse_structure_identifier(raw_identifier)?;
    if !is_safe_generated_structure_path(&path) {
        return None;
    }

    if !global_cache().has_dynamic(&canonical_id)
        && let Some(file_path) = generated_structure_file_path(world, &namespace, &path)
        && file_path.is_file()
        && let Ok(bytes) = std::fs::read(&file_path)
    {
        global_cache().register_template(&canonical_id, Arc::from(bytes.as_slice()));
    }

    global_cache().get(&canonical_id)
}

/// Vanilla's `StructureBlockEntity.createRandom`: seed 0 takes the time.
#[must_use]
pub fn create_structure_seed(seed: i64) -> u64 {
    if seed == 0 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    } else {
        seed as u64
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StructurePlacementSettings {
    pub mirror: Mirror,
    pub rotation: Rotation,
    pub integrity: f32,
    pub seed: i64,
    pub strict: bool,
    pub ignore_entities: bool,
}

impl Default for StructurePlacementSettings {
    fn default() -> Self {
        Self {
            mirror: Mirror::None,
            rotation: Rotation::None,
            integrity: 1.0,
            seed: 0,
            strict: false,
            ignore_entities: false,
        }
    }
}

/// Vanilla `StructureTemplate.placeInWorld` as a structure block (or test instance block, which
/// is always `strict`) calls it.
pub fn place_structure_template_in_world(
    world: &Arc<World>,
    template: &StructureTemplate,
    origin: BlockPos,
    settings: &StructurePlacementSettings,
) -> bool {
    let StructurePlacementSettings {
        mirror,
        rotation,
        integrity,
        seed,
        strict,
        ignore_entities,
    } = *settings;
    let palettes = template.palettes();
    if palettes.is_empty() {
        return false;
    }
    let place_settings = StructurePlaceSettings::new()
        .set_mirror(mirror)
        .set_rotation(rotation);

    // Below full integrity the settings have their own random, which also draws the palette.
    let mut rot_random =
        (integrity < 1.0).then(|| LegacyRand::from_seed(create_structure_seed(seed)));
    let palette = rot_random.as_mut().map_or_else(
        || place_settings.get_random_palette(palettes, origin.0),
        |random| &palettes[random.next_bounded_i32(palettes.len() as i32) as usize],
    );
    if (palette.blocks().is_empty() && (ignore_entities || template.entities.is_empty()))
        || template.size.x < 1
        || template.size.y < 1
        || template.size.z < 1
    {
        return false;
    }

    let known_shape_flags = BlockFlags::UPDATE_KNOWN_SHAPE
        | BlockFlags::SKIP_DROPS
        | BlockFlags::SKIP_BLOCK_ENTITY_REPLACED_CALLBACK
        | BlockFlags::SKIP_BLOCK_ADDED_CALLBACK;
    let update_flags = if strict {
        BlockFlags::NOTIFY_LISTENERS | known_shape_flags
    } else {
        BlockFlags::NOTIFY_LISTENERS
    };

    let mut random = LegacyRand::from_seed(create_structure_seed(seed));
    let mut placed = Vec::with_capacity(palette.blocks().len());
    let mut to_fill = Vec::new();
    let mut locked_fluids = FxHashSet::default();
    for block_info in palette.blocks() {
        // Vanilla `BlockRotProcessor`
        if let Some(rot_random) = &mut rot_random
            && rot_random.next_f32() > integrity.clamp(0.0, 1.0)
        {
            continue;
        }
        let rel = StructureTemplate::transform_block_pos(
            block_info.pos,
            mirror,
            rotation,
            Vector3::new(0, 0, 0),
        );
        let pos = origin.offset(rel);
        if !world.is_in_build_limit(pos) || !world.is_loaded(&pos) {
            continue;
        }
        // An unknown block reads as air, like `NbtUtils.readBlockState`.
        let state = BlockStateResolver::resolve_simple(&block_info.state)
            .unwrap_or(Block::AIR.default_state)
            .mirror(mirror)
            .rotate(rotation);

        let previous = world.get_block_state_id(&pos);
        if block_info.nbt.is_some() {
            world.set_block_state(&pos, Block::BARRIER.default_state.id, known_shape_flags);
        }
        // `Level.setBlock` fails when nothing changes.
        if world.get_block_state_id(&pos) == state.id {
            continue;
        }
        world.set_block_state(&pos, state.id, update_flags);
        placed.push((pos, block_info.nbt.is_some()));
        if let Some(nbt) = &block_info.nbt {
            load_template_block_entity(world, pos, state.id, nbt, &mut random);
        }

        if Fluid::fluid_state_of(state.id).1.is_source {
            locked_fluids.insert(pos);
        } else if state.set_waterlogged(true).is_some() {
            if holds_water_source(previous) {
                place_water_in(world, &pos, state.id);
            }
            if !Fluid::fluid_state_of(previous).1.is_source {
                to_fill.push(pos);
            }
        }
    }

    fill_from_neighbours(world, to_fill, &locked_fluids);
    finish_placed_blocks(world, &placed, strict);

    if !ignore_entities {
        let mut placer = WorldBlockPlacer::new(world);
        place_entities(&mut placer, template, origin.0, &place_settings);
        placer.spawn_entities(world);
    }

    true
}

/// Gives the block entity of a placed template block its data. Every `RandomizableContainer`
/// draws a loot seed, which only one with a loot table keeps.
fn load_template_block_entity(
    world: &Arc<World>,
    pos: BlockPos,
    state_id: BlockStateId,
    nbt: &NbtCompound,
    random: &mut LegacyRand,
) {
    if world.get_block_entity(&pos).is_none()
        && let Some(block_entity) = super::create_block_entity_for_state(state_id, pos)
    {
        world.add_block_entity(block_entity);
    }
    let Some(block_entity) = world.get_block_entity(&pos) else {
        return;
    };
    let mut nbt = nbt.clone();
    if matches!(
        block_entity.resource_location(),
        "minecraft:chest"
            | "minecraft:trapped_chest"
            | "minecraft:barrel"
            | "minecraft:dispenser"
            | "minecraft:dropper"
            | "minecraft:hopper"
            | "minecraft:shulker_box"
            | "minecraft:crafter"
            | "minecraft:decorated_pot"
    ) {
        let loot_seed = random.next_i64();
        if nbt.get_string("LootTable").is_some() {
            nbt.put_long("LootTableSeed", loot_seed);
        }
    }
    world.load_block_entity_nbt(pos, &nbt);
}

fn holds_water_source(state_id: BlockStateId) -> bool {
    let (fluid, state) = Fluid::fluid_state_of(state_id);
    state.is_source && fluid.id == Fluid::WATER.id
}

/// Waterloggable blocks that replaced no source take one from beside them, except from the
/// template's own blocks.
fn fill_from_neighbours(
    world: &Arc<World>,
    mut to_fill: Vec<BlockPos>,
    locked_fluids: &FxHashSet<BlockPos>,
) {
    let mut filled = true;
    while filled && !to_fill.is_empty() {
        filled = false;
        to_fill.retain(|pos| {
            let current = world.get_block_state_id(pos);
            let mut source = Fluid::fluid_state_of(current)
                .1
                .is_source
                .then_some(current);
            for direction in [
                BlockDirection::Up,
                BlockDirection::North,
                BlockDirection::East,
                BlockDirection::South,
                BlockDirection::West,
            ] {
                if source.is_some() {
                    break;
                }
                let neighbor_pos = pos.offset(direction.to_offset());
                let neighbor = world.get_block_state_id(&neighbor_pos);
                if Fluid::fluid_state_of(neighbor).1.is_source
                    && !locked_fluids.contains(&neighbor_pos)
                {
                    source = Some(neighbor);
                }
            }
            let Some(source) = source else {
                return true;
            };
            if holds_water_source(source) {
                place_water_in(world, pos, current);
            }
            filled = true;
            false
        });
    }
}

/// The updates once the whole template stands: unless `strict`, the shapes at its edge, then
/// every block's own shape and its neighbours.
fn finish_placed_blocks(world: &Arc<World>, placed: &[(BlockPos, bool)], strict: bool) {
    if !strict {
        update_shape_at_edge(world, placed);
    }
    for (pos, has_nbt) in placed {
        if !strict {
            let state_id = world.get_block_state_id(pos);
            let new_state_id = world.update_from_neighbor_shapes(state_id, pos);
            if new_state_id != state_id {
                world.set_block_state(
                    pos,
                    new_state_id,
                    BlockFlags::NOTIFY_LISTENERS | BlockFlags::UPDATE_KNOWN_SHAPE,
                );
            }
            world.update_neighbors_at(pos, Block::from_state_id(new_state_id), None);
        }
        // `BlockEntity.setChanged`
        if *has_nbt && world.get_block_entity(pos).is_some() {
            world.update_neighbour_for_output_signal(pos, world.get_block(pos));
        }
    }
}

/// Vanilla `StructureTemplate.updateShapeAtEdge`, in the order of
/// `DiscreteVoxelShape.forAllFaces`, which goes over each axis twice.
fn update_shape_at_edge(world: &Arc<World>, placed: &[(BlockPos, bool)]) {
    let Some((first, _)) = placed.first() else {
        return;
    };
    let (mut min, mut max) = (first.0, first.0);
    let mut filled = FxHashSet::default();
    for (pos, _) in placed {
        min = Vector3::new(min.x.min(pos.0.x), min.y.min(pos.0.y), min.z.min(pos.0.z));
        max = Vector3::new(max.x.max(pos.0.x), max.y.max(pos.0.y), max.z.max(pos.0.z));
        filled.insert(*pos);
    }
    let (size_x, size_y, size_z) = (max.x - min.x + 1, max.y - min.y + 1, max.z - min.z + 1);

    let axes = [
        (BlockDirection::North, [size_x, size_y, size_z]),
        (BlockDirection::Down, [size_z, size_x, size_y]),
        (BlockDirection::West, [size_y, size_z, size_x]),
    ];
    for (negative, [size_a, size_b, size_c]) in axes {
        let at = |a: i32, b: i32, c: i32| match negative {
            BlockDirection::North => BlockPos::new(min.x + a, min.y + b, min.z + c),
            BlockDirection::Down => BlockPos::new(min.x + b, min.y + c, min.z + a),
            _ => BlockPos::new(min.x + c, min.y + a, min.z + b),
        };
        for _ in 0..2 {
            for a in 0..size_a {
                for b in 0..size_b {
                    let mut last_full = false;
                    for c in 0..=size_c {
                        let full = c != size_c && filled.contains(&at(a, b, c));
                        if !last_full && full {
                            update_shape_across_face(world, at(a, b, c), negative);
                        }
                        if last_full && !full {
                            update_shape_across_face(world, at(a, b, c - 1), negative.opposite());
                        }
                        last_full = full;
                    }
                }
            }
        }
    }
}

fn update_shape_across_face(world: &Arc<World>, pos: BlockPos, direction: BlockDirection) {
    let neighbor_pos = pos.offset(direction.to_offset());
    let state_id = world.get_block_state_id(&pos);
    let neighbor_state_id = world.get_block_state_id(&neighbor_pos);
    let new_state_id = world.block_registry.get_state_for_neighbor_update(
        world,
        Block::from_state_id(state_id),
        state_id,
        &pos,
        direction,
        &neighbor_pos,
        neighbor_state_id,
    );
    if new_state_id != state_id {
        world.set_block_state(&pos, new_state_id, BlockFlags::NOTIFY_LISTENERS);
    }
    let new_neighbor_state_id = world.block_registry.get_state_for_neighbor_update(
        world,
        Block::from_state_id(neighbor_state_id),
        neighbor_state_id,
        &neighbor_pos,
        direction.opposite(),
        &pos,
        new_state_id,
    );
    if new_neighbor_state_id != neighbor_state_id {
        world.set_block_state(
            &neighbor_pos,
            new_neighbor_state_id,
            BlockFlags::NOTIFY_LISTENERS,
        );
    }
}

/// Computes `(offset, size)` from matching corner positions using vanilla `StructureBlockEntity.detectSize` rules.
#[must_use]
pub fn compute_detected_bounds(
    block_pos: BlockPos,
    corners: &[BlockPos],
) -> Option<(Vector3<i32>, Vector3<i32>)> {
    if corners.is_empty() {
        return None;
    }

    let first = corners[0];
    let mut bbox = BlockBox::new(
        first.0.x, first.0.y, first.0.z, first.0.x, first.0.y, first.0.z,
    );
    if corners.len() == 1 {
        bbox.encompass(&BlockBox::new(
            block_pos.0.x,
            block_pos.0.y,
            block_pos.0.z,
            block_pos.0.x,
            block_pos.0.y,
            block_pos.0.z,
        ));
    } else {
        for corner in &corners[1..] {
            bbox.encompass(&BlockBox::new(
                corner.0.x, corner.0.y, corner.0.z, corner.0.x, corner.0.y, corner.0.z,
            ));
        }
    }

    let dx = bbox.max.x - bbox.min.x;
    let dy = bbox.max.y - bbox.min.y;
    let dz = bbox.max.z - bbox.min.z;
    if dx <= 1 || dy <= 1 || dz <= 1 {
        return None;
    }

    let offset = Vector3::new(
        bbox.min.x - block_pos.0.x + 1,
        bbox.min.y - block_pos.0.y + 1,
        bbox.min.z - block_pos.0.z + 1,
    );
    let size = Vector3::new(dx - 1, dy - 1, dz - 1);
    Some((offset, size))
}

pub struct StructureBlockBlockEntity {
    pub position: BlockPos,
    pub name: Mutex<String>,
    pub author: Mutex<String>,
    pub metadata: Mutex<String>,
    pub pos_x: Mutex<i32>,
    pub pos_y: Mutex<i32>,
    pub pos_z: Mutex<i32>,
    pub size_x: Mutex<i32>,
    pub size_y: Mutex<i32>,
    pub size_z: Mutex<i32>,
    pub rotation: Mutex<String>,
    pub mirror: Mutex<String>,
    pub mode: Mutex<String>,
    pub ignore_entities: Mutex<bool>,
    pub strict: Mutex<bool>,
    pub powered: Mutex<bool>,
    pub show_air: Mutex<bool>,
    pub show_bounding_box: Mutex<bool>,
    pub integrity: Mutex<f32>,
    pub seed: Mutex<i64>,
    pub dirty: AtomicBool,
}

impl BlockEntity for StructureBlockBlockEntity {
    fn resource_location(&self) -> &'static str {
        Self::ID
    }

    fn get_position(&self) -> BlockPos {
        self.position
    }

    fn from_nbt(nbt: &NbtCompound, position: BlockPos) -> Self
    where
        Self: Sized,
    {
        let raw_name = nbt.get_string("name").unwrap_or("");
        let canonical_name = parse_structure_identifier(raw_name)
            .map(|(_, _, id)| id)
            .unwrap_or_default();
        let pos_x = nbt
            .get_int("posX")
            .unwrap_or(DEFAULT_POS_X)
            .clamp(-MAX_OFFSET_PER_AXIS, MAX_OFFSET_PER_AXIS);
        let pos_y = nbt
            .get_int("posY")
            .unwrap_or(DEFAULT_POS_Y)
            .clamp(-MAX_OFFSET_PER_AXIS, MAX_OFFSET_PER_AXIS);
        let pos_z = nbt
            .get_int("posZ")
            .unwrap_or(DEFAULT_POS_Z)
            .clamp(-MAX_OFFSET_PER_AXIS, MAX_OFFSET_PER_AXIS);
        let size_x = nbt
            .get_int("sizeX")
            .unwrap_or(0)
            .clamp(0, MAX_SIZE_PER_AXIS);
        let size_y = nbt
            .get_int("sizeY")
            .unwrap_or(0)
            .clamp(0, MAX_SIZE_PER_AXIS);
        let size_z = nbt
            .get_int("sizeZ")
            .unwrap_or(0)
            .clamp(0, MAX_SIZE_PER_AXIS);
        let rotation = rotation_to_legacy_name(rotation_from_name(
            nbt.get_string("rotation").unwrap_or("NONE"),
        ))
        .to_string();
        let mirror =
            mirror_to_legacy_name(mirror_from_name(nbt.get_string("mirror").unwrap_or("NONE")))
                .to_string();
        let mode = mode_to_legacy_name(
            mode_from_name(nbt.get_string("mode").unwrap_or("DATA"))
                .unwrap_or(StructureblockMode::Data),
        )
        .to_string();

        Self {
            position,
            name: Mutex::new(canonical_name),
            author: Mutex::new(nbt.get_string("author").unwrap_or("").to_string()),
            metadata: Mutex::new(nbt.get_string("metadata").unwrap_or("").to_string()),
            pos_x: Mutex::new(pos_x),
            pos_y: Mutex::new(pos_y),
            pos_z: Mutex::new(pos_z),
            size_x: Mutex::new(size_x),
            size_y: Mutex::new(size_y),
            size_z: Mutex::new(size_z),
            rotation: Mutex::new(rotation),
            mirror: Mutex::new(mirror),
            mode: Mutex::new(mode),
            ignore_entities: Mutex::new(nbt.get_bool("ignoreEntities").unwrap_or(true)),
            strict: Mutex::new(nbt.get_bool("strict").unwrap_or(false)),
            powered: Mutex::new(nbt.get_bool("powered").unwrap_or(false)),
            show_air: Mutex::new(
                nbt.get_bool("showair")
                    .or_else(|| nbt.get_bool("showAir"))
                    .unwrap_or(false),
            ),
            show_bounding_box: Mutex::new(
                nbt.get_bool("showboundingbox")
                    .or_else(|| nbt.get_bool("showBoundingBox"))
                    .unwrap_or(true),
            ),
            integrity: Mutex::new(nbt.get_float("integrity").unwrap_or(1.0)),
            seed: Mutex::new(nbt.get_long("seed").unwrap_or(0)),
            dirty: AtomicBool::new(false),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        if let Ok(name) = self.name.lock() {
            nbt.put_string("name", name.clone());
        }
        if let Ok(author) = self.author.lock() {
            nbt.put_string("author", author.clone());
        }
        if let Ok(metadata) = self.metadata.lock() {
            nbt.put_string("metadata", metadata.clone());
        }
        if let Ok(pos_x) = self.pos_x.lock() {
            nbt.put_int("posX", *pos_x);
        }
        if let Ok(pos_y) = self.pos_y.lock() {
            nbt.put_int("posY", *pos_y);
        }
        if let Ok(pos_z) = self.pos_z.lock() {
            nbt.put_int("posZ", *pos_z);
        }
        if let Ok(size_x) = self.size_x.lock() {
            nbt.put_int("sizeX", *size_x);
        }
        if let Ok(size_y) = self.size_y.lock() {
            nbt.put_int("sizeY", *size_y);
        }
        if let Ok(size_z) = self.size_z.lock() {
            nbt.put_int("sizeZ", *size_z);
        }
        if let Ok(rotation) = self.rotation.lock() {
            nbt.put_string("rotation", rotation.clone());
        }
        if let Ok(mirror) = self.mirror.lock() {
            nbt.put_string("mirror", mirror.clone());
        }
        if let Ok(mode) = self.mode.lock() {
            nbt.put_string("mode", mode.clone());
        }
        if let Ok(ignore_entities) = self.ignore_entities.lock() {
            nbt.put_bool("ignoreEntities", *ignore_entities);
        }
        if let Ok(strict) = self.strict.lock() {
            nbt.put_bool("strict", *strict);
        }
        if let Ok(powered) = self.powered.lock() {
            nbt.put_bool("powered", *powered);
        }
        if let Ok(show_air) = self.show_air.lock() {
            nbt.put_bool("showair", *show_air);
        }
        if let Ok(show_bounding_box) = self.show_bounding_box.lock() {
            nbt.put_bool("showboundingbox", *show_bounding_box);
        }
        if let Ok(integrity) = self.integrity.lock() {
            nbt.put_float("integrity", *integrity);
        }
        if let Ok(seed) = self.seed.lock() {
            nbt.put_long("seed", *seed);
        }
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        nbt.put_string("name", self.name.try_lock().ok()?.clone());
        nbt.put_string("author", self.author.try_lock().ok()?.clone());
        nbt.put_string("metadata", self.metadata.try_lock().ok()?.clone());
        nbt.put_int("posX", *self.pos_x.try_lock().ok()?);
        nbt.put_int("posY", *self.pos_y.try_lock().ok()?);
        nbt.put_int("posZ", *self.pos_z.try_lock().ok()?);
        nbt.put_int("sizeX", *self.size_x.try_lock().ok()?);
        nbt.put_int("sizeY", *self.size_y.try_lock().ok()?);
        nbt.put_int("sizeZ", *self.size_z.try_lock().ok()?);
        nbt.put_string("rotation", self.rotation.try_lock().ok()?.clone());
        nbt.put_string("mirror", self.mirror.try_lock().ok()?.clone());
        nbt.put_string("mode", self.mode.try_lock().ok()?.clone());
        nbt.put_bool("ignoreEntities", *self.ignore_entities.try_lock().ok()?);
        nbt.put_bool("strict", *self.strict.try_lock().ok()?);
        nbt.put_bool("powered", *self.powered.try_lock().ok()?);
        nbt.put_bool("showair", *self.show_air.try_lock().ok()?);
        nbt.put_bool("showboundingbox", *self.show_bounding_box.try_lock().ok()?);
        nbt.put_float("integrity", *self.integrity.try_lock().ok()?);
        nbt.put_long("seed", *self.seed.try_lock().ok()?);
        Some(nbt)
    }

    fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Relaxed)
    }

    fn clear_dirty(&self) {
        self.dirty.store(false, Ordering::Relaxed);
    }

    fn on_nbt_loaded(&self, world: &Arc<World>, _previous: Option<&dyn BlockEntity>) {
        self.sync_block_state_mode(world);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl StructureBlockBlockEntity {
    pub const ID: &'static str = "minecraft:structure_block";

    #[must_use]
    pub fn new(position: BlockPos) -> Self {
        Self::new_with_mode(position, StructureblockMode::Load)
    }

    #[must_use]
    pub fn new_with_mode(position: BlockPos, mode: StructureblockMode) -> Self {
        Self {
            position,
            name: Mutex::new(String::new()),
            author: Mutex::new(String::new()),
            metadata: Mutex::new(String::new()),
            pos_x: Mutex::new(DEFAULT_POS_X),
            pos_y: Mutex::new(DEFAULT_POS_Y),
            pos_z: Mutex::new(DEFAULT_POS_Z),
            size_x: Mutex::new(0),
            size_y: Mutex::new(0),
            size_z: Mutex::new(0),
            rotation: Mutex::new("NONE".to_string()),
            mirror: Mutex::new("NONE".to_string()),
            mode: Mutex::new(mode_to_legacy_name(mode).to_string()),
            ignore_entities: Mutex::new(true),
            strict: Mutex::new(false),
            powered: Mutex::new(false),
            show_air: Mutex::new(false),
            show_bounding_box: Mutex::new(true),
            integrity: Mutex::new(1.0),
            seed: Mutex::new(0),
            dirty: AtomicBool::new(false),
        }
    }

    #[must_use]
    pub fn mode_from_block_state(state_id: BlockStateId) -> Option<StructureblockMode> {
        if Block::from_state_id(state_id) != &Block::STRUCTURE_BLOCK {
            return None;
        }
        Some(StructureBlockLikeProperties::from_state_id(state_id).mode)
    }

    #[must_use]
    pub fn mode(&self) -> StructureblockMode {
        let raw = self
            .mode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        mode_from_name(&raw).unwrap_or(StructureblockMode::Data)
    }

    pub fn set_mode(&self, world: &Arc<World>, mode: StructureblockMode) {
        *self
            .mode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            mode_to_legacy_name(mode).to_string();
        self.mark_dirty();
        self.sync_block_state_mode(world);
    }

    pub fn sync_block_state_mode(&self, world: &Arc<World>) {
        let mode = self.mode();
        let state_id = world.get_block_state_id(&self.position);
        if Block::from_state_id(state_id) == &Block::STRUCTURE_BLOCK {
            let mut props = StructureBlockLikeProperties::from_state_id(state_id);
            if props.mode != mode {
                props.mode = mode;
                world.set_block_state(
                    &self.position,
                    props.to_state_id(&Block::STRUCTURE_BLOCK),
                    BlockFlags::NOTIFY_LISTENERS,
                );
            }
        }
    }

    pub fn set_author(&self, author: impl Into<String>) {
        *self
            .author
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = author.into();
        self.mark_dirty();
    }

    pub fn set_structure_name(&self, raw_name: &str) {
        let canonical = parse_structure_identifier(raw_name)
            .map(|(_, _, id)| id)
            .unwrap_or_default();
        *self
            .name
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = canonical;
        self.mark_dirty();
    }

    #[must_use]
    pub fn get_structure_name(&self) -> String {
        self.name
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    #[must_use]
    pub fn has_structure_name(&self) -> bool {
        !self.get_structure_name().is_empty()
    }

    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn is_powered(&self) -> bool {
        *self
            .powered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_powered(&self, powered: bool) {
        *self
            .powered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = powered;
        self.mark_dirty();
    }

    #[must_use]
    pub fn structure_pos(&self) -> Vector3<i32> {
        let x = *self
            .pos_x
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let y = *self
            .pos_y
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let z = *self
            .pos_z
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Vector3::new(x, y, z)
    }

    pub fn set_structure_pos(&self, pos: Vector3<i32>) {
        *self
            .pos_x
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = pos.x;
        *self
            .pos_y
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = pos.y;
        *self
            .pos_z
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = pos.z;
        self.mark_dirty();
    }

    #[must_use]
    pub fn structure_size(&self) -> Vector3<i32> {
        let x = *self
            .size_x
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let y = *self
            .size_y
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let z = *self
            .size_z
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Vector3::new(x, y, z)
    }

    pub fn set_structure_size(&self, size: Vector3<i32>) {
        *self
            .size_x
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = size.x;
        *self
            .size_y
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = size.y;
        *self
            .size_z
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = size.z;
        self.mark_dirty();
    }

    #[must_use]
    pub fn mirror_value(&self) -> Mirror {
        let raw = self
            .mirror
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        mirror_from_name(&raw)
    }

    pub fn set_mirror_value(&self, mirror: Mirror) {
        *self
            .mirror
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            mirror_to_legacy_name(mirror).to_string();
        self.mark_dirty();
    }

    #[must_use]
    pub fn rotation_value(&self) -> Rotation {
        let raw = self
            .rotation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        rotation_from_name(&raw)
    }

    pub fn set_rotation_value(&self, rotation: Rotation) {
        *self
            .rotation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            rotation_to_legacy_name(rotation).to_string();
        self.mark_dirty();
    }

    pub fn detect_size(&self, world: &Arc<World>) -> bool {
        if self.mode() != StructureblockMode::Save {
            return false;
        }
        let target_name = self.get_structure_name();
        if target_name.is_empty() {
            return false;
        }

        let min_x = self.position.0.x - SCAN_CORNER_BLOCKS_RANGE;
        let max_x = self.position.0.x + SCAN_CORNER_BLOCKS_RANGE;
        let min_z = self.position.0.z - SCAN_CORNER_BLOCKS_RANGE;
        let max_z = self.position.0.z + SCAN_CORNER_BLOCKS_RANGE;
        let min_y = world.get_bottom_y();
        let max_y = world.get_top_y();

        let min_chunk_x = min_x >> 4;
        let max_chunk_x = max_x >> 4;
        let min_chunk_z = min_z >> 4;
        let max_chunk_z = max_z >> 4;

        let mut candidate_positions = Vec::new();
        for cx in min_chunk_x..=max_chunk_x {
            for cz in min_chunk_z..=max_chunk_z {
                let chunk_pos = Vector2::new(cx, cz);
                if let Some(map) = world.block_entities.get(&chunk_pos) {
                    for pos in map.keys() {
                        if pos.0.x >= min_x
                            && pos.0.x <= max_x
                            && pos.0.y >= min_y
                            && pos.0.y <= max_y
                            && pos.0.z >= min_z
                            && pos.0.z <= max_z
                        {
                            candidate_positions.push(*pos);
                        }
                    }
                }
                if let Some(pending_positions) = world.level.read_chunk_sync(&chunk_pos, |chunk| {
                    let pending = chunk
                        .pending_block_entities
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    pending
                        .keys()
                        .copied()
                        .filter(|pos| {
                            pos.0.x >= min_x
                                && pos.0.x <= max_x
                                && pos.0.y >= min_y
                                && pos.0.y <= max_y
                                && pos.0.z >= min_z
                                && pos.0.z <= max_z
                        })
                        .collect::<Vec<_>>()
                }) {
                    for pos in pending_positions {
                        if !candidate_positions.contains(&pos) {
                            candidate_positions.push(pos);
                        }
                    }
                }
            }
        }

        let mut matching_corners = Vec::new();
        for pos in candidate_positions {
            if world.get_block(&pos) != &Block::STRUCTURE_BLOCK {
                continue;
            }
            let Some(be) = world.get_block_entity(&pos) else {
                continue;
            };
            let Some(other) = be.as_any().downcast_ref::<Self>() else {
                continue;
            };
            if other.mode() == StructureblockMode::Corner
                && other.get_structure_name() == target_name
            {
                matching_corners.push(pos);
            }
        }

        let Some((offset, size)) = compute_detected_bounds(self.position, &matching_corners) else {
            return false;
        };

        self.set_structure_pos(offset);
        self.set_structure_size(size);
        true
    }

    fn ignores_entities(&self) -> bool {
        *self
            .ignore_entities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn save_structure_area(&self, world: &Arc<World>) -> bool {
        if self.mode() != StructureblockMode::Save {
            return false;
        }
        self.save_structure(world, true)
    }

    pub fn save_structure(&self, world: &Arc<World>, save_to_disk: bool) -> bool {
        let structure_name = self.get_structure_name();
        if structure_name.is_empty() {
            return false;
        }
        let offset = self.structure_pos();
        let origin = BlockPos::new(
            self.position.0.x + offset.x,
            self.position.0.y + offset.y,
            self.position.0.z + offset.z,
        );
        let size = self.structure_size();
        let author = self
            .author
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();

        save_structure_from_world(
            world,
            &structure_name,
            origin,
            size,
            &author,
            self.ignores_entities(),
            save_to_disk,
            &[],
        )
    }

    #[must_use]
    pub fn is_structure_loadable(&self, world: &World) -> bool {
        if self.mode() != StructureblockMode::Load {
            return false;
        }
        let structure_name = self.get_structure_name();
        if structure_name.is_empty() {
            return false;
        }
        load_or_cache_structure_template(world, &structure_name).is_some()
    }

    fn load_structure_info(&self, template: &StructureTemplate) {
        let author = template.get_author();
        self.set_author(if author.is_empty() { "" } else { author });
        self.set_structure_size(template.get_size());
    }

    pub fn place_structure_if_same_size(&self, world: &Arc<World>) -> bool {
        if self.mode() != StructureblockMode::Load {
            return false;
        }
        let structure_name = self.get_structure_name();
        if structure_name.is_empty() {
            return false;
        }
        let Some(template) = load_or_cache_structure_template(world, &structure_name) else {
            return false;
        };
        if template.get_size() == self.structure_size() {
            self.place_loaded_template(world, &template);
            true
        } else {
            self.load_structure_info(&template);
            false
        }
    }

    pub fn place_structure(&self, world: &Arc<World>) {
        let structure_name = self.get_structure_name();
        if structure_name.is_empty() {
            return;
        }
        if let Some(template) = load_or_cache_structure_template(world, &structure_name) {
            self.place_loaded_template(world, &template);
        }
    }

    fn place_loaded_template(&self, world: &Arc<World>, template: &StructureTemplate) {
        self.load_structure_info(template);
        let offset = self.structure_pos();
        let origin = BlockPos::new(
            self.position.0.x + offset.x,
            self.position.0.y + offset.y,
            self.position.0.z + offset.z,
        );
        let mirror = self.mirror_value();
        let rotation = self.rotation_value();
        let integrity = *self
            .integrity
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let seed = *self
            .seed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let strict = *self
            .strict
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        place_structure_template_in_world(
            world,
            template,
            origin,
            &StructurePlacementSettings {
                mirror,
                rotation,
                integrity,
                seed,
                strict,
                ignore_entities: self.ignores_entities(),
            },
        );
    }

    pub fn unload_structure(&self) {
        let structure_name = self.get_structure_name();
        if !structure_name.is_empty() {
            global_cache().remove_dynamic(&structure_name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        compute_detected_bounds, is_safe_generated_structure_path, parse_structure_identifier,
    };
    use pumpkin_util::math::{position::BlockPos, vector3::Vector3};

    #[test]
    fn structure_identifier_validation_canonicalizes_and_rejects_invalid_names() {
        assert_eq!(
            parse_structure_identifier("house/roof"),
            Some((
                "minecraft".to_string(),
                "house/roof".to_string(),
                "minecraft:house/roof".to_string()
            ))
        );
        assert_eq!(
            parse_structure_identifier("custom_ns:sub/part_1"),
            Some((
                "custom_ns".to_string(),
                "sub/part_1".to_string(),
                "custom_ns:sub/part_1".to_string()
            ))
        );
        assert_eq!(parse_structure_identifier(""), None);
        assert_eq!(parse_structure_identifier("InvalidUpper:test"), None);
        assert_eq!(parse_structure_identifier("minecraft:bad space"), None);
        assert_eq!(parse_structure_identifier(":missing_ns"), None);
        assert_eq!(parse_structure_identifier("missing_path:"), None);

        assert!(is_safe_generated_structure_path("house/roof"));
        assert!(!is_safe_generated_structure_path("../escape"));
        assert!(!is_safe_generated_structure_path("a/../b"));
        assert!(!is_safe_generated_structure_path("/leading"));
        assert!(!is_safe_generated_structure_path("trailing/"));
    }

    #[test]
    fn detect_size_matches_single_and_multi_corner_vanilla_rules() {
        let save_pos = BlockPos::new(10, 64, 10);

        // Single corner encapsulates both save_pos and the corner, then shrinks inward by 1.
        let (offset, size) =
            compute_detected_bounds(save_pos, &[BlockPos::new(15, 69, 14)]).unwrap();
        assert_eq!(offset, Vector3::new(1, 1, 1));
        assert_eq!(size, Vector3::new(4, 4, 3));

        // Two corners define the outer shell directly without including save_pos.
        let (offset, size) = compute_detected_bounds(
            save_pos,
            &[BlockPos::new(12, 63, 12), BlockPos::new(18, 70, 20)],
        )
        .unwrap();
        assert_eq!(offset, Vector3::new(3, 0, 3));
        assert_eq!(size, Vector3::new(5, 6, 7));

        // Adjacent corners with zero interior volume fail detection.
        assert!(compute_detected_bounds(save_pos, &[BlockPos::new(11, 65, 11)]).is_none());
    }
}
