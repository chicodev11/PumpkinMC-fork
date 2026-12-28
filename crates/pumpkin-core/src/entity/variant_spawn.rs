//! Vanilla `VariantUtils.selectVariantToSpawn`: the variant registries (cat, chicken, cow, frog,
//! pig, wolf, zombie nautilus) say by themselves where each variant spawns, data packs included.

use pumpkin_data::structures::StructureKeys;
use pumpkin_data::tag::{RegistryKey, get_tag_values};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::deserializer::NbtReadHelperJava;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::position::BlockPos;

use crate::world::World;

/// Vanilla `PriorityProvider.Selector` with the raw id of its variant.
struct Selector {
    variant: u32,
    priority: i32,
    condition: Option<NbtCompound>,
}

/// The raw id of the variant a mob spawning at `pos` gets; `pick` chooses among that many equal
/// candidates. `None` when the registry has none for this place.
pub fn select_variant_to_spawn(
    world: &World,
    registry: &str,
    pos: &BlockPos,
    pick: impl FnOnce(usize) -> usize,
) -> Option<u32> {
    let server = world.server.upgrade()?;
    let mut selectors = Vec::new();
    for (variant, entry) in server
        .datapack_manager
        .get_dynamic_registry_entries(registry)
        .iter()
        .enumerate()
    {
        let Some(data) = &entry.data else { continue };
        read_selectors(variant as u32, data, &mut selectors);
    }
    let candidates = matching(selectors, |condition| test(world, pos, condition));
    if candidates.is_empty() {
        return None;
    }
    candidates.get(pick(candidates.len())).copied()
}

fn read_selectors(variant: u32, data: &[u8], selectors: &mut Vec<Selector>) {
    let mut cursor = std::io::Cursor::new(data);
    let Ok(nbt) = pumpkin_nbt::Nbt::read_unnamed(&mut NbtReadHelperJava::new(&mut cursor)) else {
        return;
    };
    let Some(conditions) = nbt.root_tag.get_list("spawn_conditions") else {
        return;
    };
    selectors.extend(conditions.iter().filter_map(|selector| {
        let selector = selector.extract_compound()?;
        Some(Selector {
            variant,
            priority: number(selector.get("priority")?)? as i32,
            condition: selector.get_compound("condition").cloned(),
        })
    }));
}

/// Vanilla `PriorityProvider.select`: the matching variants of the highest matching priority.
fn matching(mut selectors: Vec<Selector>, test: impl Fn(&NbtCompound) -> bool) -> Vec<u32> {
    selectors.sort_by_key(|selector| std::cmp::Reverse(selector.priority));
    let mut highest = i32::MIN;
    selectors.retain(|selector| {
        let matches = selector.priority >= highest && selector.condition.as_ref().is_none_or(&test);
        if matches {
            highest = selector.priority;
        }
        matches
    });
    selectors
        .into_iter()
        .map(|selector| selector.variant)
        .collect()
}

fn test(world: &World, pos: &BlockPos, condition: &NbtCompound) -> bool {
    let kind = condition.get_string("type").unwrap_or_default();
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "biome" => {
            let biome = strip(world.get_biome(pos).registry_id);
            condition.get("biomes").is_some_and(|set| {
                holder_set(set, RegistryKey::WorldgenBiome).any(|id| strip(id) == biome)
            })
        }
        "structure" => condition.get("structures").is_some_and(|set| {
            let wanted: Vec<_> = holder_set(set, RegistryKey::WorldgenStructure)
                .filter_map(StructureKeys::from_name)
                .collect();
            world.has_piece_of_structures_at(*pos, &wanted)
        }),
        "moon_brightness" => condition.get("range").is_some_and(|range| {
            let brightness = f64::from(world.get_moon_brightness(pos));
            range.extract_compound().map_or_else(
                || number(range) == Some(brightness),
                |range| {
                    let bound = |key: &str| range.get(key).and_then(number);
                    bound("min").is_none_or(|min| brightness >= min)
                        && bound("max").is_none_or(|max| brightness <= max)
                },
            )
        }),
        _ => false,
    }
}

/// The ids of a holder set: an id, a `#tag` or a list of ids.
fn holder_set(set: &NbtTag, registry: RegistryKey) -> impl Iterator<Item = &str> {
    let ids: Vec<&str> = match set {
        NbtTag::String(id) => id.strip_prefix('#').map_or_else(
            || vec![&**id],
            |tag| get_tag_values(registry, tag).unwrap_or_default().to_vec(),
        ),
        NbtTag::List(list) => list.iter().filter_map(NbtTag::extract_string).collect(),
        _ => Vec::new(),
    };
    ids.into_iter()
}

fn strip(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

fn number(tag: &NbtTag) -> Option<f64> {
    match tag {
        NbtTag::Byte(value) => Some(f64::from(*value)),
        NbtTag::Short(value) => Some(f64::from(*value)),
        NbtTag::Int(value) => Some(f64::from(*value)),
        NbtTag::Long(value) => Some(*value as f64),
        NbtTag::Float(value) => Some(f64::from(*value)),
        NbtTag::Double(value) => Some(*value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_entries_carry_their_conditions() {
        let registries = pumpkin_data::registry::Registry::get_synced(
            pumpkin_util::version::JavaMinecraftVersion::V_26_4,
        );
        for name in [
            "cat_variant",
            "chicken_variant",
            "cow_variant",
            "frog_variant",
            "pig_variant",
            "wolf_variant",
            "zombie_nautilus_variant",
        ] {
            let registry = registries
                .iter()
                .find(|registry| registry.registry_id.ends_with(name))
                .expect(name);
            let mut selectors = Vec::new();
            for (id, entry) in registry.registry_entries.iter().enumerate() {
                if let Some(data) = &entry.data {
                    read_selectors(id as u32, data, &mut selectors);
                }
            }
            assert!(!matching(selectors, |_| false).is_empty(), "{name}");
        }
    }

    #[test]
    fn only_the_highest_matching_priority_stays() {
        let selector = |variant, priority, conditional: bool| Selector {
            variant,
            priority,
            condition: conditional.then(NbtCompound::new),
        };
        let selectors = || {
            vec![
                selector(0, 0, false),
                selector(1, 1, true),
                selector(2, 1, true),
            ]
        };
        assert_eq!(matching(selectors(), |_| true), [1, 2]);
        assert_eq!(matching(selectors(), |_| false), [0]);
    }
}
