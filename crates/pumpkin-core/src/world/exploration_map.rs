//! Vanilla `ServerLevel.findNearestMapStructure` and `MapItem.create` for exploration maps.

use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{
    DataComponentImpl, MapDecorationEntry, MapDecorationsImpl, MapIdImpl,
};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::structures::{StructureKeys, StructureSet};
use pumpkin_data::tag::{RegistryKey, get_tag_values};
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::generation::generator::structure_finder::find_nearest_structure_start_in_sets_accepting;

use super::World;

/// The structures a `HolderSet<Structure>` names (`#tag` or one id).
fn structures(destination: &str) -> Vec<StructureKeys> {
    destination.strip_prefix('#').map_or_else(
        || StructureKeys::from_name(destination).into_iter().collect(),
        |tag| {
            get_tag_values(RegistryKey::WorldgenStructure, tag)
                .unwrap_or_default()
                .iter()
                .filter_map(|name| StructureKeys::from_name(name))
                .collect()
        },
    )
}

/// The nearest start of one of `destination`'s structures within `radius` placement regions;
/// with `skip_known`, only a start not referenced yet, which then gets a reference.
#[must_use]
pub fn find_nearest(
    world: &World,
    origin: BlockPos,
    destination: &str,
    radius: i32,
    skip_known: bool,
) -> Option<BlockPos> {
    let mut scans: Vec<(usize, Vec<StructureKeys>)> = Vec::new();
    for key in structures(destination) {
        let Some(index) = StructureSet::ALL
            .iter()
            .position(|set| set.structures.iter().any(|entry| entry.structure == key))
        else {
            continue;
        };
        if let Some((_, keys)) = scans.iter_mut().find(|(set, _)| *set == index) {
            keys.push(key);
        } else {
            scans.push((index, vec![key]));
        }
    }
    let searches: Vec<_> = scans
        .iter()
        .map(|(index, keys)| (&StructureSet::ALL[*index], keys.as_slice()))
        .collect();
    let generator = world.level.world_gen();
    find_nearest_structure_start_in_sets_accepting(
        origin,
        &searches,
        radius,
        &generator,
        &mut |key, x, z| !skip_known || world.try_add_structure_reference(key, x, z),
    )
    .map(|(pos, _)| pos)
}

/// Vanilla `ExplorationMapFunction`: `MapItem.create(level, x, z, zoom, true, true)`,
/// `renderBiomePreviewMap` and `addTargetDecoration(map, pos, "+", decoration)`.
#[must_use]
pub fn create(
    world: &World,
    origin: BlockPos,
    destination: &str,
    decoration: &str,
    zoom: i8,
    radius: i32,
    skip_existing_chunks: bool,
) -> Option<ItemStack> {
    let target = find_nearest(world, origin, destination, radius, skip_existing_chunks)?;
    let server = world.server.upgrade()?;
    let map_id = server.map_manager.create_map(
        f64::from(target.0.x),
        f64::from(target.0.z),
        zoom,
        true,
        true,
        world.dimension.minecraft_name,
    );
    world.notify_plugins(
        &mut crate::plugin::api::events::server::map_initialize::MapInitializeEvent { map_id },
    );
    if let Some(map) = server.map_manager.get_map(map_id) {
        map.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .render_biome_preview(world);
    }
    let kind = if decoration.contains(':') {
        decoration.to_string()
    } else {
        format!("minecraft:{decoration}")
    };
    let mut stack = ItemStack::new(1, &Item::FILLED_MAP);
    stack.patch.push((
        DataComponent::MapId,
        Some(MapIdImpl { id: map_id }.to_dyn()),
    ));
    stack.set_data_component(MapDecorationsImpl {
        decorations: vec![(
            "+".to_string(),
            MapDecorationEntry {
                kind,
                x: f64::from(target.0.x),
                z: f64::from(target.0.z),
                rotation: 180.0,
            },
        )],
    });
    Some(stack)
}
