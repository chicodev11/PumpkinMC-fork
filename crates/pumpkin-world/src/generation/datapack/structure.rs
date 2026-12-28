//! Structures and structure sets from data packs (vanilla 26.4 `worldgen/structure` and
//! `worldgen/structure_set`), read the way `pumpkin-codegen` reads vanilla's.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use pumpkin_data::biome::Biome;
use pumpkin_data::structure_registry::Installed;
use pumpkin_data::structures::{
    BoundingBoxType, ConcentricRingsStructurePlacement, ExclusionZone, FrequencyReductionMethod,
    GenerationStep, HeightProvider, PoolAliasBinding, RandomSpreadStructurePlacement, SpawnEntry,
    SpawnOverride, SpreadType, Structure, StructureKeys, StructurePlacement,
    StructurePlacementType, StructureSet, StructureType, TerrainAdaptation,
    TrapezoidHeightProvider, UniformHeightProvider, VeryBiasedToBottomHeightProvider,
    WeightedEntry, WeightedPoolAliasGroup, WeightedPoolAliasTarget,
};
use pumpkin_util::y_offset::{Absolute, YOffset};
use serde_json::Value;

use super::WorldgenData;
use super::density_function::full_id;
use super::feature::value_to_y_offset;
use crate::generation::structure::structures::jigsaw_placement::{DimensionPadding, MaxDistance};
use crate::generation::structure::structures::ruined_portal::{
    RuinedPortalSetup, VerticalPlacement,
};

type Result<T> = std::result::Result<T, String>;

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

fn leak_slice<T>(items: Vec<T>) -> &'static [T] {
    Box::leak(items.into_boxed_slice())
}

fn leak_str(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn list<T>(v: &Value, f: impl FnMut(&Value) -> Result<T>) -> Result<Vec<T>> {
    match v {
        Value::Null => Ok(Vec::new()),
        Value::Array(values) => values.iter().map(f).collect(),
        _ => Err("expected a list".to_string()),
    }
}

fn int(v: &Value, key: &str) -> Result<Option<i32>> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_i64()
            .map(|value| Some(value as i32))
            .ok_or_else(|| format!("\"{key}\" is not a number")),
    }
}

fn string(v: &Value, key: &str) -> Option<&'static str> {
    v.get(key).and_then(Value::as_str).map(leak_str)
}

/// Vanilla orders a registry's entries by path, then namespace (`Identifier.compareTo`).
fn registry_order(a: &str, b: &str) -> Ordering {
    let split = |id: &str| {
        let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
        (path.to_string(), namespace.to_string())
    };
    split(a).cmp(&split(b))
}

/// A vanilla structure's key, by full id.
fn vanilla_key(id: &str) -> Option<StructureKeys> {
    let path = id.strip_prefix("minecraft:")?;
    StructureKeys::from_name(path).filter(|key| !matches!(key, StructureKeys::Dynamic(_)))
}

/// The name a structure set goes by: the path for vanilla's namespace, the full id otherwise.
fn set_name(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

struct Context<'a> {
    keys: HashMap<String, StructureKeys>,
    biome_lists: &'a mut HashMap<&'static str, &'static [u16]>,
}

impl Context<'_> {
    fn key(&self, id: &str) -> Result<StructureKeys> {
        self.keys
            .get(&full_id(id))
            .copied()
            .ok_or_else(|| format!("unknown structure {id}"))
    }

    /// A biome holder set: a `#tag` stays as it is; ids get a list of their own.
    fn biomes(&mut self, v: &Value) -> Result<&'static str> {
        let ids: Vec<&str> = match v {
            Value::String(tag) if tag.starts_with('#') => return Ok(leak_str(tag)),
            Value::String(id) => vec![id.as_str()],
            Value::Array(ids) => ids
                .iter()
                .map(|id| id.as_str().ok_or("biome ids are strings"))
                .collect::<std::result::Result<_, _>>()?,
            _ => return Err("biomes are a tag, an id or a list of ids".to_string()),
        };
        let biomes = ids
            .iter()
            .map(|id| {
                Biome::from_name(id.strip_prefix("minecraft:").unwrap_or(id))
                    .map(|biome| u16::from(biome.id))
                    .ok_or_else(|| format!("unknown biome {id}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let name = leak_str(&format!("pumpkin:inline_biomes/{}", self.biome_lists.len()));
        self.biome_lists.insert(name, leak_slice(biomes));
        Ok(name)
    }
}

fn height_provider(v: &Value) -> Result<HeightProvider> {
    let uniform = |y: YOffset| {
        HeightProvider::Uniform(UniformHeightProvider {
            min_inclusive: y,
            max_inclusive: y,
        })
    };
    let Some(kind) = v.get("type").and_then(Value::as_str) else {
        return Ok(uniform(y_offset(v)?));
    };
    Ok(match kind {
        "minecraft:uniform" => HeightProvider::Uniform(UniformHeightProvider {
            min_inclusive: y_offset(&v["min_inclusive"])?,
            max_inclusive: y_offset(&v["max_inclusive"])?,
        }),
        "minecraft:trapezoid" => HeightProvider::Trapezoid(TrapezoidHeightProvider {
            min_inclusive: y_offset(&v["min_inclusive"])?,
            max_inclusive: y_offset(&v["max_inclusive"])?,
            plateau: int(v, "plateau")?,
        }),
        "minecraft:very_biased_to_bottom" => {
            HeightProvider::VeryBiasedToBottom(VeryBiasedToBottomHeightProvider {
                min_inclusive: y_offset(&v["min_inclusive"])?,
                max_inclusive: y_offset(&v["max_inclusive"])?,
                inner: v
                    .get("inner")
                    .and_then(Value::as_u64)
                    .and_then(|inner| std::num::NonZero::new(inner as u32)),
            })
        }
        "minecraft:constant" => uniform(y_offset(&v["value"])?),
        other => return Err(format!("unsupported height provider {other}")),
    })
}

fn y_offset(v: &Value) -> Result<YOffset> {
    v.as_i64().map_or_else(
        || value_to_y_offset(v),
        |y| Ok(YOffset::Absolute(Absolute { absolute: y as i32 })),
    )
}

fn pool_alias(v: &Value) -> Result<PoolAliasBinding> {
    let text = |key: &str| string(v, key).ok_or_else(|| format!("pool alias without {key}"));
    Ok(match v["type"].as_str().unwrap_or("") {
        "minecraft:direct" => PoolAliasBinding::Direct {
            alias: text("alias")?,
            target: text("target")?,
        },
        "minecraft:random" => PoolAliasBinding::Random {
            alias: text("alias")?,
            targets: leak_slice(list(&v["targets"], |target| {
                Ok(WeightedPoolAliasTarget {
                    target: string(target, "data").ok_or("random alias target without data")?,
                    weight: target["weight"].as_u64().unwrap_or(1) as u32,
                })
            })?),
        },
        "minecraft:random_group" => PoolAliasBinding::RandomGroup {
            groups: leak_slice(list(&v["groups"], |group| {
                Ok(WeightedPoolAliasGroup {
                    bindings: leak_slice(list(&group["data"], pool_alias)?),
                    weight: group["weight"].as_u64().unwrap_or(1) as u32,
                })
            })?),
        },
        other => return Err(format!("unknown pool alias binding {other:?}")),
    })
}

fn spawn_entry(v: &Value) -> Result<SpawnEntry> {
    let (min_count, max_count) = match &v["count"] {
        Value::Number(n) => {
            let n = n.as_u64().unwrap_or(1) as u32;
            (n, n)
        }
        Value::Object(range) => {
            let min = range
                .get("min_inclusive")
                .and_then(Value::as_u64)
                .unwrap_or(1) as u32;
            let max = range
                .get("max_inclusive")
                .and_then(Value::as_u64)
                .map_or(min, |max| max as u32);
            (min, max)
        }
        _ => (
            v["minCount"].as_u64().unwrap_or(1) as u32,
            v["maxCount"].as_u64().unwrap_or(1) as u32,
        ),
    };
    Ok(SpawnEntry {
        entity_type: string(v, "type").ok_or("spawn entry without a type")?,
        min_count,
        max_count,
        weight: v["weight"].as_u64().ok_or("spawn entry without a weight")? as u32,
    })
}

fn step(name: &str) -> Result<GenerationStep> {
    Ok(match name {
        "raw_generation" => GenerationStep::RawGeneration,
        "lakes" => GenerationStep::Lakes,
        "local_modifications" => GenerationStep::LocalModifications,
        "underground_structures" => GenerationStep::UndergroundStructures,
        "surface_structures" => GenerationStep::SurfaceStructures,
        "strongholds" => GenerationStep::Strongholds,
        "underground_ores" => GenerationStep::UndergroundOres,
        "underground_decoration" => GenerationStep::UndergroundDecoration,
        "fluid_springs" => GenerationStep::FluidSprings,
        "vegetal_decoration" => GenerationStep::VegetalDecoration,
        "top_layer_modification" => GenerationStep::TopLayerModification,
        other => return Err(format!("unknown generation step {other}")),
    })
}

fn structure_type(name: &str) -> Result<StructureType> {
    Ok(match name {
        "minecraft:jigsaw" => StructureType::Jigsaw,
        "minecraft:buried_treasure" => StructureType::BuriedTreasure,
        "minecraft:desert_pyramid" => StructureType::DesertPyramid,
        "minecraft:end_city" => StructureType::EndCity,
        "minecraft:fortress" => StructureType::Fortress,
        "minecraft:igloo" => StructureType::Igloo,
        "minecraft:jungle_temple" => StructureType::JungleTemple,
        "minecraft:woodland_mansion" => StructureType::WoodlandMansion,
        "minecraft:mineshaft" => StructureType::Mineshaft,
        "minecraft:ocean_monument" => StructureType::OceanMonument,
        "minecraft:nether_fossil" => StructureType::NetherFossil,
        "minecraft:ocean_ruin" => StructureType::OceanRuin,
        "minecraft:ruined_portal" => StructureType::RuinedPortal,
        "minecraft:shipwreck" => StructureType::Shipwreck,
        "minecraft:stronghold" => StructureType::Stronghold,
        "minecraft:swamp_hut" => StructureType::SwampHut,
        other => return Err(format!("unknown structure type {other}")),
    })
}

/// Vanilla `DimensionType.Y_SIZE`, the vertical distance when only a horizontal one is given.
const DIMENSION_Y_SIZE: i32 = 4064;

/// The limits of a jigsaw structure that have two sides; the structure itself keeps the first
/// one of each pair.
#[derive(Clone, Copy)]
pub struct JigsawLimits {
    pub max_distance: MaxDistance,
    pub dimension_padding: DimensionPadding,
}

/// An int for both, or an object with `a` and `b`.
fn int_pair(v: &Value, key: &str, a: &str, b: (&str, i32)) -> Result<Option<(i32, i32)>> {
    match v.get(key) {
        Some(pair @ Value::Object(_)) => Ok(Some((
            int(pair, a)?.unwrap_or(0),
            int(pair, b.0)?.unwrap_or(b.1),
        ))),
        _ => Ok(int(v, key)?.map(|value| (value, value))),
    }
}

fn max_distance(v: &Value) -> Result<Option<(i32, i32)>> {
    int_pair(
        v,
        "max_distance_from_center",
        "horizontal",
        ("vertical", DIMENSION_Y_SIZE),
    )
}

fn dimension_padding(v: &Value) -> Result<Option<(i32, i32)>> {
    int_pair(v, "dimension_padding", "bottom", ("top", 0))
}

fn parse_jigsaw_limits(v: &Value) -> Result<JigsawLimits> {
    let (horizontal, vertical) = max_distance(v)?.unwrap_or((80, 80));
    let (bottom, top) = dimension_padding(v)?.unwrap_or((0, 0));
    Ok(JigsawLimits {
        max_distance: MaxDistance {
            horizontal,
            vertical,
        },
        dimension_padding: DimensionPadding { bottom, top },
    })
}

fn compile_structure(v: &Value, context: &mut Context<'_>) -> Result<Structure> {
    let kind = structure_type(v["type"].as_str().ok_or("structure without a type")?)?;
    let mut spawn_overrides = Vec::new();
    if let Some(overrides) = v.get("spawn_overrides").and_then(Value::as_object) {
        let mut categories: Vec<_> = overrides.iter().collect();
        categories.sort_by(|a, b| a.0.cmp(b.0));
        for (category, spawn_override) in categories {
            spawn_overrides.push(SpawnOverride {
                category: leak_str(category),
                bounding_box: match spawn_override["bounding_box"].as_str() {
                    Some("piece") => BoundingBoxType::Piece,
                    _ => BoundingBoxType::Full,
                },
                spawns: leak_slice(list(&spawn_override["spawns"], spawn_entry)?),
            });
        }
    }
    let height = v.get("start_height").or_else(|| v.get("height"));
    Ok(Structure {
        biomes: context.biomes(&v["biomes"])?,
        step: step(v["step"].as_str().ok_or("structure without a step")?)?,
        start_pool: string(v, "start_pool"),
        start_jigsaw_name: string(v, "start_jigsaw_name"),
        size: int(v, "size")?,
        terrain_adaptation: match v["terrain_adaptation"].as_str() {
            Some("beard_thin") => TerrainAdaptation::BeardThin,
            Some("beard_box") => TerrainAdaptation::BeardBox,
            Some("bury") => TerrainAdaptation::Bury,
            Some("encapsulate") => TerrainAdaptation::Encapsulate,
            _ => TerrainAdaptation::None,
        },
        start_height: height.map(height_provider).transpose()?,
        project_start_to_heightmap: string(v, "project_start_to_heightmap"),
        max_distance_from_center: max_distance(v)?.map(|(horizontal, _)| horizontal),
        liquid_settings: string(v, "liquid_settings"),
        dimension_padding: dimension_padding(v)?.map(|(bottom, _)| bottom),
        use_expansion_hack: v.get("use_expansion_hack").and_then(Value::as_bool),
        pool_aliases: leak_slice(list(&v["pool_aliases"], pool_alias)?),
        spawn_overrides: leak_slice(spawn_overrides),
        is_beached: v.get("is_beached").and_then(Value::as_bool),
        mineshaft_type: string(v, "mineshaft_type"),
        biome_temp: string(v, "biome_temp"),
        cluster_probability: v
            .get("cluster_probability")
            .and_then(Value::as_f64)
            .map(|p| p as f32),
        large_probability: v
            .get("large_probability")
            .and_then(Value::as_f64)
            .map(|p| p as f32),
        structure_type: kind,
    })
    .inspect(|structure| {
        if kind == StructureType::Jigsaw
            && (structure.start_pool.is_none() || structure.size.is_none())
        {
            tracing::warn!("A jigsaw structure without start_pool or size never generates");
        }
    })
}

/// `RuinedPortalStructure.Setup` entries.
fn parse_ruined_portal_setups(v: &Value) -> Result<Vec<RuinedPortalSetup>> {
    list(&v["setups"], |setup| {
        let float = |key: &str| setup[key].as_f64().unwrap_or(0.0) as f32;
        let flag = |key: &str| setup[key].as_bool().unwrap_or(false);
        Ok(RuinedPortalSetup {
            placement: match setup["placement"].as_str().unwrap_or("") {
                "on_land_surface" => VerticalPlacement::OnLandSurface,
                "partly_buried" => VerticalPlacement::PartlyBuried,
                "on_ocean_floor" => VerticalPlacement::OnOceanFloor,
                "in_mountain" => VerticalPlacement::InMountain,
                "underground" => VerticalPlacement::Underground,
                "in_nether" => VerticalPlacement::InNether,
                other => return Err(format!("unknown ruined portal placement {other:?}")),
            },
            air_pocket_probability: float("air_pocket_probability"),
            mossiness: float("mossiness"),
            overgrown: flag("overgrown"),
            vines: flag("vines"),
            can_be_cold: flag("can_be_cold"),
            replace_with_blackstone: flag("replace_with_blackstone"),
            weight: float("weight"),
        })
    })
}

fn compile_set(v: &Value, context: &mut Context<'_>) -> Result<StructureSet> {
    let placement = &v["placement"];
    let placement_type = match placement["type"].as_str().unwrap_or("") {
        "minecraft:random_spread" => {
            StructurePlacementType::RandomSpread(RandomSpreadStructurePlacement {
                spacing: int(placement, "spacing")?.ok_or("random_spread without spacing")?,
                separation: int(placement, "separation")?
                    .ok_or("random_spread without separation")?,
                spread_type: match placement["spread_type"].as_str() {
                    None => None,
                    Some("triangular") => Some(SpreadType::Triangular),
                    Some(_) => Some(SpreadType::Linear),
                },
            })
        }
        "minecraft:concentric_rings" => {
            StructurePlacementType::ConcentricRings(ConcentricRingsStructurePlacement {
                spread: int(placement, "spread")?.ok_or("concentric_rings without spread")?,
                distance: int(placement, "distance")?.ok_or("concentric_rings without distance")?,
                count: int(placement, "count")?.ok_or("concentric_rings without count")?,
                preferred_biomes: context.biomes(&placement["preferred_biomes"])?,
            })
        }
        other => return Err(format!("unknown structure placement {other:?}")),
    };
    let structures = list(&v["structures"], |entry| {
        Ok(WeightedEntry {
            structure: context.key(
                entry["structure"]
                    .as_str()
                    .ok_or("entry without a structure")?,
            )?,
            weight: entry["weight"].as_u64().unwrap_or(1) as u32,
        })
    })?;
    Ok(StructureSet {
        placement: StructurePlacement {
            frequency_reduction_method: placement["frequency_reduction_method"].as_str().map(
                |method| match method {
                    "legacy_type_1" => FrequencyReductionMethod::LegacyType1,
                    "legacy_type_2" => FrequencyReductionMethod::LegacyType2,
                    "legacy_type_3" => FrequencyReductionMethod::LegacyType3,
                    _ => FrequencyReductionMethod::Default,
                },
            ),
            frequency: placement
                .get("frequency")
                .and_then(Value::as_f64)
                .map(|f| f as f32),
            salt: placement["salt"]
                .as_u64()
                .ok_or("placement without a salt")? as u32,
            exclusion_zone: placement
                .get("exclusion_zone")
                .map(|zone| -> Result<ExclusionZone> {
                    Ok(ExclusionZone {
                        other_set: leak_str(&full_id(
                            zone["other_set"]
                                .as_str()
                                .ok_or("exclusion zone without a set")?,
                        )),
                        chunk_count: int(zone, "chunk_count")?.unwrap_or(0),
                    })
                })
                .transpose()?,
            locate_offset: placement
                .get("locate_offset")
                .map(|offset| {
                    serde_json::from_value(offset.clone())
                        .map_err(|error| format!("invalid locate_offset: {error}"))
                })
                .transpose()?
                .unwrap_or_default(),
            placement_type,
        },
        structures: leak_slice(structures),
    })
}

static RUINED_PORTAL_SETUPS: OnceLock<HashMap<StructureKeys, &'static [RuinedPortalSetup]>> =
    OnceLock::new();

static JIGSAW_LIMITS: OnceLock<HashMap<StructureKeys, JigsawLimits>> = OnceLock::new();

/// The limits of a jigsaw structure a data pack defines or changes.
#[must_use]
pub fn jigsaw_limits(key: StructureKeys) -> Option<JigsawLimits> {
    JIGSAW_LIMITS.get()?.get(&key).copied()
}

/// The setups of a ruined portal a data pack defines or changes.
#[must_use]
pub fn ruined_portal_setups(key: StructureKeys) -> Option<&'static [RuinedPortalSetup]> {
    RUINED_PORTAL_SETUPS.get()?.get(&key).copied()
}

/// Compiles the structures and structure sets the data packs add or change and installs them,
/// with every structure and set in vanilla's registry order. Runs after the biomes are
/// installed, since holder sets of ids name biomes.
pub(super) fn install(data: &WorldgenData) {
    let changed_structures: HashSet<&str> = data.changed_ids("structure").collect();
    let changed_sets: HashSet<&str> = data.changed_ids("structure_set").collect();
    if changed_structures.is_empty() && changed_sets.is_empty() {
        return;
    }
    let structures = data.registry("structure").cloned().unwrap_or_default();
    let sets = data.registry("structure_set").cloned().unwrap_or_default();

    let mut all_names: Vec<&String> = structures.keys().collect();
    all_names.sort_by(|a, b| registry_order(a, b));
    let mut dynamic_names: Vec<&String> = all_names
        .iter()
        .copied()
        .filter(|id| vanilla_key(id).is_none())
        .collect();
    dynamic_names.sort();
    let mut keys: HashMap<String, StructureKeys> = HashMap::new();
    for id in &all_names {
        if let Some(key) = vanilla_key(id) {
            keys.insert((*id).clone(), key);
        }
    }
    for (index, id) in dynamic_names.iter().enumerate() {
        keys.insert((*id).clone(), StructureKeys::Dynamic(index as u16));
    }

    let mut installed = Installed::default();
    let mut context = Context {
        keys,
        biome_lists: &mut installed.biome_lists,
    };
    let mut setups = HashMap::new();
    let mut limits = HashMap::new();
    let mut compiled = 0;
    for id in &all_names {
        let key = context.keys[*id];
        if !changed_structures.contains(id.as_str()) {
            continue;
        }
        let json = &structures[*id];
        let structure = compile_structure(json, &mut context).and_then(|structure| {
            if structure.structure_type == StructureType::RuinedPortal {
                setups.insert(key, leak_slice(parse_ruined_portal_setups(json)?));
            }
            if structure.structure_type == StructureType::Jigsaw {
                limits.insert(key, parse_jigsaw_limits(json)?);
            }
            Ok(structure)
        });
        match structure {
            Ok(structure) => {
                installed.structures.insert(key, leak(structure));
                compiled += 1;
            }
            // A vanilla structure keeps its built-in data; a new one never generates.
            Err(err) => tracing::error!("Failed to compile structure {id}: {err}"),
        }
    }

    let mut set_ids: Vec<&String> = sets.keys().collect();
    set_ids.sort_by(|a, b| registry_order(a, b));
    for id in set_ids {
        let name = set_name(id);
        let set = if changed_sets.contains(id.as_str()) {
            match compile_set(&sets[id], &mut context) {
                Ok(set) => {
                    compiled += 1;
                    Some(leak(set))
                }
                Err(err) => {
                    tracing::error!("Failed to compile structure set {id}: {err}");
                    None
                }
            }
        } else {
            None
        };
        let set = set.or_else(|| {
            StructureSet::NAMES
                .iter()
                .position(|vanilla| *vanilla == name && id.starts_with("minecraft:"))
                .map(|index| &StructureSet::ALL[index])
        });
        if let Some(set) = set {
            installed.sets.push((leak_str(name), set));
        }
    }

    installed.dynamic_names = dynamic_names.iter().map(|id| leak_str(id)).collect();
    installed.all_names = all_names.iter().map(|id| leak_str(id)).collect();
    tracing::info!("Compiled {compiled} structures and structure sets from data packs");
    let _ = RUINED_PORTAL_SETUPS.set(setups);
    let _ = JIGSAW_LIMITS.set(limits);
    pumpkin_data::structure_registry::install(installed);
}

#[cfg(test)]
mod test {
    use std::collections::HashMap;

    use pumpkin_data::structures::{
        Structure, StructureKeys, StructurePlacementType, StructureSet,
    };

    use super::{Context, compile_set, compile_structure, parse_ruined_portal_setups};
    use crate::generation::datapack::WorldgenData;
    use crate::generation::structure::structures::ruined_portal::RuinedPortalSetup;

    fn describe(s: &Structure) -> String {
        format!(
            "{} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
            s.biomes,
            s.step,
            s.start_pool,
            s.start_jigsaw_name,
            s.size,
            s.terrain_adaptation,
            s.start_height,
            s.project_start_to_heightmap,
            s.max_distance_from_center,
            s.liquid_settings,
            s.dimension_padding,
            s.use_expansion_hack,
            s.pool_aliases,
            s.spawn_overrides,
            s.is_beached,
            s.mineshaft_type,
            s.biome_temp,
            s.cluster_probability,
            s.large_probability,
            s.structure_type,
        )
    }

    fn describe_set(s: &StructureSet) -> String {
        let p = &s.placement;
        let kind = match &p.placement_type {
            StructurePlacementType::RandomSpread(r) => format!(
                "spread {} {} {:?}",
                r.spacing,
                r.separation,
                r.spread_type
                    .map(|t| matches!(t, pumpkin_data::structures::SpreadType::Triangular))
            ),
            StructurePlacementType::ConcentricRings(r) => format!(
                "rings {} {} {} {}",
                r.spread, r.distance, r.count, r.preferred_biomes
            ),
        };
        format!(
            "{:?} {:?} {} {:?} {:?} {kind} {:?}",
            p.frequency_reduction_method.map(|m| m as u8),
            p.frequency,
            p.salt,
            p.exclusion_zone
                .as_ref()
                .map(|z| (z.other_set, z.chunk_count)),
            p.locate_offset,
            s.structures
                .iter()
                .map(|e| (e.structure, e.weight))
                .collect::<Vec<_>>()
        )
    }

    #[test]
    fn jigsaw_limits_keep_both_sides() {
        let limits = super::parse_jigsaw_limits(&serde_json::json!({
            "max_distance_from_center": {"horizontal": 116},
            "dimension_padding": {"top": 4},
        }))
        .expect("valid limits");
        assert_eq!(limits.max_distance.horizontal, 116);
        assert_eq!(limits.max_distance.vertical, super::DIMENSION_Y_SIZE);
        assert_eq!(limits.dimension_padding.bottom, 0);
        assert_eq!(limits.dimension_padding.top, 4);
    }

    /// Vanilla's structure and structure set JSON compile to the generated ones.
    #[test]
    fn vanilla_structures_compile_to_the_generated_ones() {
        let data = WorldgenData::vanilla();
        let mut lists = HashMap::new();
        let mut context = Context {
            keys: StructureKeys::all_names()
                .iter()
                .map(|id| {
                    (
                        (*id).to_string(),
                        StructureKeys::from_name(id).expect("vanilla"),
                    )
                })
                .collect(),
            biome_lists: &mut lists,
        };
        let structures = data.registry("structure").expect("structures are bundled");
        assert_eq!(structures.len(), StructureKeys::all_names().len());
        for (id, json) in structures {
            let key = StructureKeys::from_name(id).expect("vanilla");
            let compiled =
                compile_structure(json, &mut context).unwrap_or_else(|err| panic!("{id}: {err}"));
            assert_eq!(describe(&compiled), describe(Structure::get(&key)), "{id}");
            if json["type"] == "minecraft:ruined_portal" {
                assert_eq!(
                    parse_ruined_portal_setups(json).expect("setups"),
                    RuinedPortalSetup::setups_for_variant(key),
                    "{id}"
                );
            }
        }
        let sets = data
            .registry("structure_set")
            .expect("structure sets are bundled");
        assert_eq!(sets.len(), StructureSet::ALL.len());
        for (id, json) in sets {
            let compiled =
                compile_set(json, &mut context).unwrap_or_else(|err| panic!("{id}: {err}"));
            let vanilla = StructureSet::get(id).expect("vanilla");
            assert_eq!(describe_set(&compiled), describe_set(vanilla), "{id}");
        }
        assert!(lists.is_empty(), "vanilla uses tags only");
    }
}
