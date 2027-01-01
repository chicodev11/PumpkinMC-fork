//! Biomes, carvers and multi-noise biome sources from data packs.
//!
//! Vanilla 26.4 `worldgen/biome`, `worldgen/carver` and
//! `worldgen/multi_noise_biome_source_parameter_list`, read the way `pumpkin-codegen` reads
//! vanilla's.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use pumpkin_data::biome::{Biome, BiomeTree, SpawnCostMap, SpawnCosts, SpawnGroups, Spawner};
use pumpkin_data::carver::{
    CanyonCarverConfig, CanyonShapeConfig, CarverAdditionalConfig, CarverConfig, CaveCarverConfig,
    HeightProvider, TrapezoidHeightProvider, UniformHeightProvider,
};
use pumpkin_data::chunk::{Parameter, ParameterPoint};
use pumpkin_data::environment_attribute::EnvironmentAttribute;
use pumpkin_data::placed_feature::PlacedFeature as PlacedFeatureKey;
use pumpkin_util::biome::{TemperatureModifier, Weather};
use pumpkin_util::math::float_provider::FloatProvider;
use pumpkin_util::math::int_provider::IntProvider;
use serde_json::{Map, Value};

use super::WorldgenData;
use super::density_function::full_id;
use super::feature::{
    placed_feature_key, value_to_float_provider, value_to_int_provider, value_to_y_offset,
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

/// A vanilla carver by full id.
fn vanilla_carver(id: &str) -> Option<&'static CarverConfig> {
    Some(match id.strip_prefix("minecraft:")? {
        "canyon" => &pumpkin_data::carver::CANYON,
        "cave" => &pumpkin_data::carver::CAVE,
        "cave_extra_underground" => &pumpkin_data::carver::CAVE_EXTRA_UNDERGROUND,
        "nether_cave" => &pumpkin_data::carver::NETHER_CAVE,
        _ => return None,
    })
}

/// The int providers carvers use (the code generator's carver reader).
fn carver_int_provider(v: &Value) -> Result<IntProvider> {
    use pumpkin_util::math::int_provider::{
        BiasedToBottomIntProvider, NormalIntProvider, UniformIntProvider,
        VeryBiasedToBottomIntProvider,
    };
    if let Some(constant) = v.as_i64() {
        return Ok(IntProvider::Constant(constant as i32));
    }
    let int = |key: &str| v[key].as_i64().unwrap_or(0) as i32;
    Ok(match v["type"].as_str().unwrap_or("") {
        "minecraft:constant" => IntProvider::Constant(int("value")),
        "minecraft:uniform" => IntProvider::Object(NormalIntProvider::Uniform(
            UniformIntProvider::new(int("min_inclusive"), int("max_inclusive")),
        )),
        "minecraft:biased_to_bottom" => IntProvider::Object(NormalIntProvider::BiasedToBottom(
            BiasedToBottomIntProvider::new(int("min_inclusive"), int("max_inclusive")),
        )),
        "minecraft:very_biased_to_bottom" => IntProvider::Object(
            NormalIntProvider::VeryBiasedToBottom(VeryBiasedToBottomIntProvider::new(
                int("min_inclusive"),
                int("max_inclusive"),
                v["inner"].as_i64().unwrap_or(1) as i32,
            )),
        ),
        _ => value_to_int_provider(v)?,
    })
}

fn carver_height_provider(v: &Value) -> Result<HeightProvider> {
    Ok(match v["type"].as_str().unwrap_or("") {
        "minecraft:trapezoid" => HeightProvider::Trapezoid(TrapezoidHeightProvider {
            min_inclusive: value_to_y_offset(&v["min_inclusive"])?,
            max_inclusive: value_to_y_offset(&v["max_inclusive"])?,
            plateau: v["plateau"].as_i64().map(|plateau| plateau as i32),
        }),
        "minecraft:uniform" => HeightProvider::Uniform(UniformHeightProvider {
            min_inclusive: value_to_y_offset(&v["min_inclusive"])?,
            max_inclusive: value_to_y_offset(&v["max_inclusive"])?,
        }),
        other => return Err(format!("unsupported carver height provider {other:?}")),
    })
}

/// A carver's JSON (`ConfiguredWorldCarver`, its config inlined).
fn compile_carver(v: &Value) -> Result<CarverConfig> {
    let float_or = |key: &str, default: f32| -> Result<FloatProvider> {
        if v.get(key).is_some() {
            value_to_float_provider(&v[key])
        } else {
            Ok(FloatProvider::Constant(default))
        }
    };
    let additional = match v["type"].as_str().unwrap_or("") {
        "minecraft:cave" | "minecraft:nether_cave" => {
            CarverAdditionalConfig::Cave(CaveCarverConfig {
                count: carver_int_provider(&v["count"])?,
                horizontal_radius_multiplier: value_to_float_provider(
                    &v["horizontal_radius_multiplier"],
                )?,
                vertical_radius_multiplier: value_to_float_provider(
                    &v["vertical_radius_multiplier"],
                )?,
                floor_level: value_to_float_provider(&v["floor_level"])?,
                room_vertical_radius_multiplier: float_or("room_vertical_radius_multiplier", 0.5)?,
                start_vertical_radius_multiplier: float_or(
                    "start_vertical_radius_multiplier",
                    1.0,
                )?,
                thickness: value_to_float_provider(&v["thickness"])?,
                weird_thickness_bias: v["weird_thickness_bias"].as_bool().unwrap_or(false),
            })
        }
        "minecraft:canyon" => {
            let shape = &v["shape"];
            CarverAdditionalConfig::Canyon(CanyonCarverConfig {
                vertical_rotation: value_to_float_provider(&v["vertical_rotation"])?,
                shape: CanyonShapeConfig {
                    distance_factor: value_to_float_provider(&shape["distance_factor"])?,
                    thickness: value_to_float_provider(&shape["thickness"])?,
                    width_smoothness: shape["width_smoothness"].as_i64().unwrap_or(0) as i32,
                    horizontal_radius_factor: value_to_float_provider(
                        &shape["horizontal_radius_factor"],
                    )?,
                    vertical_radius_default_factor: shape["vertical_radius_default_factor"]
                        .as_f64()
                        .unwrap_or(0.0) as f32,
                    vertical_radius_center_factor: shape["vertical_radius_center_factor"]
                        .as_f64()
                        .unwrap_or(0.0) as f32,
                    y_scale: value_to_float_provider(&shape["y_scale"])?,
                },
            })
        }
        other => return Err(format!("unsupported carver type {other:?}")),
    };
    Ok(CarverConfig {
        probability: v["probability"].as_f64().unwrap_or(0.0) as f32,
        y: carver_height_provider(&v["y"])?,
        additional,
    })
}

/// One spawner entry (`SpawnerData`: a fixed or ranged count).
fn spawner(v: &Value) -> Result<Spawner> {
    let entity = v["type"].as_str().ok_or("spawner without a type")?;
    let (min_count, max_count) = match &v["count"] {
        Value::Number(n) => {
            let n = n.as_i64().unwrap_or(1) as i32;
            (n, n)
        }
        Value::Object(range) => {
            let min = range
                .get("min_inclusive")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            let max = range
                .get("max_inclusive")
                .and_then(Value::as_i64)
                .unwrap_or(min);
            (min as i32, max as i32)
        }
        _ => {
            let get = |a: &str, b: &str| {
                v.get(a)
                    .or_else(|| v.get(b))
                    .and_then(Value::as_i64)
                    .unwrap_or(1) as i32
            };
            (get("min_count", "minCount"), get("max_count", "maxCount"))
        }
    };
    Ok(Spawner {
        r#type: leak_str(entity),
        min_count,
        max_count,
        weight: v["weight"].as_i64().unwrap_or(1) as i32,
    })
}

fn spawn_groups(v: &Value) -> Result<SpawnGroups> {
    let group = |name: &str| -> Result<&'static [Spawner]> {
        match v.get(name) {
            None => Ok(&[]),
            Some(list) => list
                .as_array()
                .ok_or_else(|| format!("spawners {name} is not a list"))?
                .iter()
                .map(spawner)
                .collect::<Result<Vec<_>>>()
                .map(leak_slice),
        }
    };
    Ok(SpawnGroups {
        monster: group("monster")?,
        ambient: group("ambient")?,
        axolotls: group("axolotls")?,
        creature: group("creature")?,
        misc: group("misc")?,
        underground_water_creature: group("underground_water_creature")?,
        water_ambient: group("water_ambient")?,
        water_creature: group("water_creature")?,
    })
}

fn spawn_costs(v: &Map<String, Value>) -> SpawnCostMap {
    let mut costs: Vec<_> = v
        .iter()
        .map(|(entity, cost)| {
            (
                leak_str(entity.strip_prefix("minecraft:").unwrap_or(entity)),
                SpawnCosts {
                    energy_budget: cost["energy_budget"].as_f64().unwrap_or(0.0),
                    charge: cost["charge"].as_f64().unwrap_or(0.0),
                },
            )
        })
        .collect();
    costs.sort_by(|a, b| a.0.cmp(b.0));
    SpawnCostMap(leak_slice(costs))
}

fn string_list(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// Vanilla `Biome.ALLOWED_FEATURE_DOMAIN_XZ`: where in a chunk's 3x3 neighbourhood a biome
/// feature may place, relative to the chunk's corner.
const ALLOWED_FEATURE_DOMAIN_XZ: (i32, i32) = (-16, 31);

fn int_provider_range(v: &Value) -> (i32, i32) {
    super::feature::value_to_int_provider(v)
        .map_or((0, 0), |provider| (provider.get_min(), provider.get_max()))
}

/// `PlacementModifier.modifyXzDomain` of a placement modifier's JSON.
fn modify_xz_domain(modifier: &Value, (min, max): (i32, i32)) -> (i32, i32) {
    let kind = modifier["type"].as_str().unwrap_or("");
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "in_square" | "count_on_every_layer" => (min, max.wrapping_add(15)),
        "offset" => {
            let (x, z) = (
                int_provider_range(&modifier["x"]),
                int_provider_range(&modifier["z"]),
            );
            (
                min.wrapping_add(x.0.min(z.0)),
                max.wrapping_add(x.1.max(z.1)),
            )
        }
        "fixed_placement" => {
            let (min_section, max_section) = ((min >> 4) << 4, (max >> 4) << 4);
            let mut domain = (i32::MAX, i32::MIN);
            for position in modifier["positions"].as_array().into_iter().flatten() {
                let coordinate = |index: usize| position[index].as_i64().unwrap_or(0) as i32 & 15;
                let (x, z) = (coordinate(0), coordinate(2));
                domain.0 = domain.0.min(min_section.wrapping_add(x.min(z)));
                domain.1 = domain.1.max(max_section.wrapping_add(x.max(z)));
            }
            domain
        }
        "randomly_selected" => modifier["placements"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|placement| modify_xz_domain(placement, (min, max)))
            .fold((i32::MAX, i32::MIN), |(lo, hi), (a, b)| {
                (lo.min(a), hi.max(b))
            }),
        _ => (min, max),
    }
}

/// Vanilla `Biome.validateRegistry`: every placed feature a biome lists must stay within
/// [`ALLOWED_FEATURE_DOMAIN_XZ`]. Each feature is checked once, for the first biome listing it.
/// Returns the loading error of each biome that fails.
fn feature_domain_errors(
    data: &WorldgenData,
    biomes: &HashMap<String, Value>,
) -> HashMap<String, String> {
    let mut visited = HashSet::new();
    let mut errors = HashMap::new();
    let mut ids: Vec<&String> = biomes.keys().collect();
    ids.sort();
    for id in ids {
        let mut placement_errors = Vec::new();
        let steps = biomes[id]["features"].as_array().into_iter().flatten();
        for (step_index, step) in steps.enumerate() {
            for (feature_index, feature) in string_list(step).into_iter().enumerate() {
                let feature = full_id(feature);
                if !visited.insert(feature.clone()) {
                    continue;
                }
                let Some(placed) = data.get("placed_feature", &feature) else {
                    continue;
                };
                let (min, max) = placed["placement"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .fold((0, 0), |domain, modifier| {
                        modify_xz_domain(modifier, domain)
                    });
                if min < ALLOWED_FEATURE_DOMAIN_XZ.0 || max > ALLOWED_FEATURE_DOMAIN_XZ.1 {
                    placement_errors.push(format!(
                        "{feature} (features[{step_index}][{feature_index}]) has [{min}, {max}]"
                    ));
                }
            }
        }
        if !placement_errors.is_empty() {
            errors.insert(
                id.clone(),
                format!(
                    "Placement(s) cover too large domain in XZ plane, must be at most [{}, {}]: {}",
                    ALLOWED_FEATURE_DOMAIN_XZ.0,
                    ALLOWED_FEATURE_DOMAIN_XZ.1,
                    placement_errors.join(", ")
                ),
            );
        }
    }
    errors
}

/// A biome's JSON, the way the code generator reads vanilla's.
fn compile_biome(
    registry_id: &'static str,
    id: u8,
    be_network_id: u8,
    v: &Value,
    carvers: &HashMap<String, &'static CarverConfig>,
) -> Result<Biome> {
    let attributes = v["attributes"].as_object().cloned().unwrap_or_default();
    let attribute = |name: &str| {
        attributes
            .get(name)
            .map(|value| value.get("argument").unwrap_or(value))
    };
    let mut boolean_attributes = Vec::new();
    for (name, value) in &attributes {
        let Some(flag) = value
            .as_bool()
            .or_else(|| value.get("argument").and_then(Value::as_bool))
        else {
            continue;
        };
        if let Some(attribute) = EnvironmentAttribute::from_name(name) {
            boolean_attributes.push((attribute, flag));
        } else {
            tracing::warn!("Biome {registry_id}: unknown environment attribute {name}");
        }
    }

    let carvers = string_list(&v["carvers"])
        .into_iter()
        .map(|carver| {
            let carver = full_id(carver);
            carvers
                .get(&carver)
                .copied()
                .ok_or_else(|| format!("unknown carver {carver}"))
        })
        .collect::<Result<Vec<_>>>()?;

    let features = v["features"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|step| {
            string_list(step)
                .into_iter()
                .map(|feature| {
                    placed_feature_key(feature)
                        .ok_or_else(|| format!("unknown placed feature {feature}"))
                })
                .collect::<Result<Vec<PlacedFeatureKey>>>()
                .map(leak_slice)
        })
        .collect::<Result<Vec<_>>>()?;

    let natural_spawns = attribute("minecraft:gameplay/natural_mob_spawns");
    let spawners = match natural_spawns.and_then(|spawns| spawns.get("spawns_by_category")) {
        Some(groups) => spawn_groups(groups)?,
        None => spawn_groups(&v["spawners"])?,
    };
    let costs = natural_spawns
        .and_then(|spawns| spawns.get("spawn_costs"))
        .or_else(|| v.get("spawn_costs"))
        .and_then(Value::as_object)
        .map_or(SpawnCostMap(&[]), spawn_costs);
    let creature_spawn_probability = v["creature_spawn_probability"]
        .as_f64()
        .or_else(|| {
            attribute("minecraft:gameplay/creature_world_gen_spawn_probability")
                .and_then(Value::as_f64)
        })
        .unwrap_or(0.1) as f32;

    let temperature_modifier = match v["temperature_modifier"].as_str() {
        None | Some("none") => TemperatureModifier::None,
        Some("frozen") => TemperatureModifier::Frozen,
        Some(other) => return Err(format!("unknown temperature modifier {other}")),
    };
    Ok(Biome {
        id,
        registry_id,
        be_network_id,
        boolean_attributes: leak_slice(boolean_attributes),
        weather: Weather::new(
            v["has_precipitation"]
                .as_bool()
                .ok_or("\"has_precipitation\" is not a boolean")?,
            v["temperature"]
                .as_f64()
                .ok_or("\"temperature\" is not a number")? as f32,
            temperature_modifier,
            v["downfall"]
                .as_f64()
                .ok_or("\"downfall\" is not a number")? as f32,
        ),
        carvers: leak_slice(carvers),
        features: leak_slice(features),
        creature_spawn_probability,
        spawners,
        spawn_costs: costs,
    })
}

/// Whether a JSON value names (as a string anywhere in it) one of the ids.
fn mentions(value: &Value, ids: &HashSet<String>) -> bool {
    match value {
        Value::String(s) => ids.contains(&full_id(s)),
        Value::Array(values) => values.iter().any(|value| mentions(value, ids)),
        Value::Object(object) => object.values().any(|value| mentions(value, ids)),
        _ => false,
    }
}

/// Compiles the biomes and carvers a data pack adds or changes and installs every biome:
/// vanilla's ids stay, new biomes follow in id order (the client registry's order). A vanilla
/// biome using a changed carver is compiled again too.
#[expect(clippy::too_many_lines)]
pub(super) fn install(data: &WorldgenData) {
    let changed_carvers: HashSet<String> = data.changed_ids("carver").map(str::to_string).collect();
    let mut changed: HashSet<String> = data.changed_ids("biome").map(str::to_string).collect();
    let Some(biomes) = data.registry("biome") else {
        return;
    };
    // Vanilla refuses to load such registries; the biomes keep vanilla's (or plains, if new).
    let domain_errors = if data.is_changed() {
        feature_domain_errors(data, biomes)
    } else {
        HashMap::new()
    };
    for (id, error) in &domain_errors {
        tracing::error!("Biome {id}: {error}");
    }
    if !changed_carvers.is_empty() {
        for (id, json) in biomes {
            if mentions(&json["carvers"], &changed_carvers) {
                changed.insert(id.clone());
            }
        }
    }
    if changed.is_empty() {
        return;
    }

    let mut carvers: HashMap<String, &'static CarverConfig> = HashMap::new();
    for (id, json) in data.registry("carver").into_iter().flatten() {
        let carver = if changed_carvers.contains(id) {
            match compile_carver(json) {
                Ok(carver) => leak(carver),
                Err(err) => {
                    tracing::error!("Failed to compile carver {id}: {err}");
                    continue;
                }
            }
        } else if let Some(carver) = vanilla_carver(id) {
            carver
        } else {
            continue;
        };
        carvers.insert(id.clone(), carver);
    }

    let mut all: Vec<&'static Biome> = Biome::ALL.to_vec();
    let mut new_ids: Vec<&String> = biomes
        .keys()
        .filter(|id| {
            id.strip_prefix("minecraft:")
                .and_then(|path| Biome::ALL.iter().find(|b| b.registry_id == path))
                .is_none()
        })
        .collect();
    new_ids.sort();
    let mut compiled = 0;
    for id in changed.iter().filter(|id| !new_ids.contains(id)) {
        let Some(path) = id.strip_prefix("minecraft:") else {
            continue;
        };
        let Some(vanilla) = Biome::ALL.iter().find(|b| b.registry_id == path) else {
            continue;
        };
        if domain_errors.contains_key(id) {
            continue;
        }
        match compile_biome(
            vanilla.registry_id,
            vanilla.id,
            vanilla.be_network_id,
            &biomes[id],
            &carvers,
        ) {
            Ok(biome) => {
                all[usize::from(vanilla.id)] = leak(biome);
                compiled += 1;
            }
            Err(err) => tracing::error!("Failed to compile biome {id}: {err}"),
        }
    }
    for id in new_ids {
        let Ok(numeric) = u8::try_from(all.len()) else {
            tracing::error!("Too many biomes: {id} and the ones after it are left out");
            break;
        };
        // Bedrock has no id for it; plains stands in, as for vanilla biomes Bedrock lacks.
        let be_network_id = Biome::PLAINS.be_network_id;
        let compiled_biome = domain_errors.get(id).map_or_else(
            || compile_biome(leak_str(id), numeric, be_network_id, &biomes[id], &carvers),
            |error| Err(error.clone()),
        );
        match compiled_biome {
            Ok(biome) => {
                all.push(leak(biome));
                compiled += 1;
            }
            Err(err) => {
                // Later biomes keep the client's ids, so this one still takes its place.
                tracing::error!("Failed to compile biome {id}: {err}; it generates as plains");
                all.push(leak(Biome {
                    id: numeric,
                    registry_id: leak_str(id),
                    ..clone_biome(&Biome::PLAINS)
                }));
            }
        }
    }
    tracing::info!("Compiled {compiled} biomes from data packs");
    pumpkin_data::biome_registry::install(all);
}

fn clone_biome(biome: &'static Biome) -> Biome {
    Biome {
        id: biome.id,
        registry_id: biome.registry_id,
        be_network_id: biome.be_network_id,
        boolean_attributes: biome.boolean_attributes,
        weather: biome.weather.clone(),
        carvers: biome.carvers,
        features: biome.features,
        creature_spawn_probability: biome.creature_spawn_probability,
        spawners: SpawnGroups {
            monster: biome.spawners.monster,
            ambient: biome.spawners.ambient,
            axolotls: biome.spawners.axolotls,
            creature: biome.spawners.creature,
            misc: biome.spawners.misc,
            underground_water_creature: biome.spawners.underground_water_creature,
            water_ambient: biome.spawners.water_ambient,
            water_creature: biome.spawners.water_creature,
        },
        spawn_costs: biome.spawn_costs,
    }
}

// --- Multi-noise biome sources -------------------------------------------------------------

/// Vanilla `Climate.RTree` node, built the way `RTree.create` builds it.
enum Node {
    Leaf {
        space: [Parameter; 7],
        biome: &'static Biome,
    },
    SubTree {
        space: [Parameter; 7],
        children: Vec<Self>,
    },
}

const CHILDREN_PER_NODE: usize = 19;

impl Node {
    const fn space(&self) -> &[Parameter; 7] {
        match self {
            Self::Leaf { space, .. } | Self::SubTree { space, .. } => space,
        }
    }

    fn into_tree(self) -> BiomeTree {
        match self {
            Self::Leaf { space, biome } => BiomeTree::Leaf {
                parameters: space,
                biome,
            },
            Self::SubTree { space, children } => BiomeTree::Branch {
                parameters: space,
                nodes: leak_slice(children.into_iter().map(Self::into_tree).collect()),
            },
        }
    }
}

const fn center(parameter: Parameter) -> i64 {
    // Java's long division truncates like Rust's.
    i64::midpoint(parameter.min, parameter.max)
}

fn span(children: &[Node]) -> [Parameter; 7] {
    let mut bounds = *children[0].space();
    for child in &children[1..] {
        for (bound, parameter) in bounds.iter_mut().zip(child.space()) {
            *bound = parameter.span_with(Some(bound));
        }
    }
    bounds
}

fn cost(space: &[Parameter; 7]) -> i64 {
    space.iter().map(|p| (p.max - p.min).abs()).sum()
}

fn compare(
    a: &[Parameter; 7],
    b: &[Parameter; 7],
    dimension: usize,
    absolute: bool,
) -> std::cmp::Ordering {
    for d in 0..7 {
        let dim = (dimension + d) % 7;
        let (mut x, mut y) = (center(a[dim]), center(b[dim]));
        if absolute {
            x = x.abs();
            y = y.abs();
        }
        let order = x.cmp(&y);
        if order.is_ne() {
            return order;
        }
    }
    std::cmp::Ordering::Equal
}

/// `RTree.bucketize`: contiguous runs of the sorted nodes.
fn bucket_sizes(len: usize) -> Vec<usize> {
    let per_node = CHILDREN_PER_NODE as f64;
    let expected = per_node
        .powf(((len as f64 - 0.01).ln() / per_node.ln()).floor())
        .max(1.0) as usize;
    let mut sizes = vec![expected; len / expected];
    if !len.is_multiple_of(expected) {
        sizes.push(len % expected);
    }
    sizes
}

fn build(mut children: Vec<Node>) -> Node {
    if children.len() == 1 {
        return children.remove(0);
    }
    if children.len() <= CHILDREN_PER_NODE {
        children.sort_by_key(|child| child.space().iter().map(|p| center(*p).abs()).sum::<i64>());
        let space = span(&children);
        return Node::SubTree { space, children };
    }
    // Vanilla sorts the same list by every dimension in turn and keeps the cheapest bucketing.
    let mut order: Vec<usize> = (0..children.len()).collect();
    let sizes = bucket_sizes(children.len());
    let mut best: Option<(i64, usize, Vec<usize>)> = None;
    for d in 0..7 {
        order.sort_by(|&a, &b| compare(children[a].space(), children[b].space(), d, false));
        let mut total = 0;
        let mut start = 0;
        for size in &sizes {
            let bucket: Vec<[Parameter; 7]> = order[start..start + size]
                .iter()
                .map(|&i| *children[i].space())
                .collect();
            let mut bounds = bucket[0];
            for space in &bucket[1..] {
                for (bound, parameter) in bounds.iter_mut().zip(space) {
                    *bound = parameter.span_with(Some(bound));
                }
            }
            total += cost(&bounds);
            start += size;
        }
        if best.as_ref().is_none_or(|(min, _, _)| *min > total) {
            best = Some((total, d, order.clone()));
        }
    }
    let Some((_, dimension, order)) = best else {
        unreachable!("seven dimensions were tried");
    };
    let mut slots: Vec<Option<Node>> = children.into_iter().map(Some).collect();
    let mut buckets: Vec<(Vec<Node>, [Parameter; 7])> = Vec::new();
    let mut start = 0;
    for size in sizes {
        let bucket: Vec<Node> = order[start..start + size]
            .iter()
            .filter_map(|&i| slots[i].take())
            .collect();
        let space = span(&bucket);
        buckets.push((bucket, space));
        start += size;
    }
    buckets.sort_by(|a, b| compare(&a.1, &b.1, dimension, true));
    let children: Vec<Node> = buckets
        .into_iter()
        .map(|(bucket, _)| build(bucket))
        .collect();
    let space = span(&children);
    Node::SubTree { space, children }
}

/// Vanilla `Climate.quantizeCoord`.
fn quantize(value: f64) -> i64 {
    (value as f32 * 10000.0) as i64
}

fn parameter(value: &Value) -> Result<Parameter> {
    if let Some(point) = value.as_f64() {
        let q = quantize(point);
        return Ok(Parameter::new(q, q));
    }
    let span = value
        .as_array()
        .filter(|span| span.len() == 2)
        .ok_or("climate parameter is not a number or a [min, max] pair")?;
    let bound = |v: &Value| {
        v.as_f64()
            .map(quantize)
            .ok_or("climate parameter is not a number")
    };
    let (min, max) = (bound(&span[0])?, bound(&span[1])?);
    if min > max {
        return Err(format!("climate parameter min {min} > max {max}"));
    }
    Ok(Parameter::new(min, max))
}

fn parameter_point(value: &Value) -> Result<ParameterPoint> {
    let field = |name: &str| parameter(&value[name]).map_err(|err| format!("{name}: {err}"));
    Ok(ParameterPoint {
        temperature: field("temperature")?,
        humidity: field("humidity")?,
        continentalness: field("continentalness")?,
        erosion: field("erosion")?,
        depth: field("depth")?,
        weirdness: field("weirdness")?,
        offset: quantize(value["offset"].as_f64().ok_or("offset is not a number")?),
    })
}

/// The search tree of an inline `biomes` list of a multi-noise biome source. An equal list
/// gets the same tree.
pub fn biome_tree(biomes: &Value) -> Result<(&'static BiomeTree, &'static [&'static Biome])> {
    type Built = (&'static BiomeTree, &'static [&'static Biome]);
    static TREES: OnceLock<Mutex<Vec<(Value, Built)>>> = OnceLock::new();
    let trees = TREES.get_or_init(Mutex::default);
    let mut trees = trees
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, built)) = trees.iter().find(|(list, _)| list == biomes) {
        return Ok(*built);
    }
    let entries = biomes
        .as_array()
        .filter(|entries| !entries.is_empty())
        .ok_or("a multi-noise biome list needs at least one entry")?;
    let leaves = entries
        .iter()
        .map(|entry| {
            let id = entry["biome"]
                .as_str()
                .ok_or("biome entry without a biome")?;
            let biome = Biome::from_name(id.strip_prefix("minecraft:").unwrap_or(id))
                .ok_or_else(|| format!("unknown biome {id}"))?;
            Ok(Node::Leaf {
                space: parameter_point(&entry["parameters"])?.parameter_space(),
                biome,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let order: Vec<&'static Biome> = leaves
        .iter()
        .filter_map(|leaf| match leaf {
            Node::Leaf { biome, .. } => Some(*biome),
            Node::SubTree { .. } => None,
        })
        .collect();
    let order = leak_slice(order);
    let tree: &'static BiomeTree = leak(build(leaves).into_tree());
    trees.push((biomes.clone(), (tree, order)));
    Ok((tree, order))
}

#[cfg(test)]
mod test {
    use std::collections::HashMap;

    use pumpkin_data::biome::Biome;
    use pumpkin_data::chunk::TargetPoint;
    use serde_json::json;

    use super::{Node, build, compile_biome, compile_carver, vanilla_carver};
    use crate::generation::datapack::WorldgenData;

    #[test]
    fn feature_xz_domains_follow_the_placement_modifiers() {
        use serde_json::json;
        let domain = |modifiers: serde_json::Value| {
            modifiers
                .as_array()
                .unwrap()
                .iter()
                .fold((0, 0), |domain, modifier| {
                    super::modify_xz_domain(modifier, domain)
                })
        };
        assert_eq!(domain(json!([{"type": "minecraft:in_square"}])), (0, 15));
        assert_eq!(
            domain(json!([
                {"type": "minecraft:in_square"},
                {"type": "minecraft:offset", "x": -3, "y": 0, "z": {"type": "minecraft:uniform", "min_inclusive": -1, "max_inclusive": 5}}
            ])),
            (-3, 20)
        );
        assert_eq!(
            domain(
                json!([{"type": "minecraft:fixed_placement", "positions": [[3, 0, 40], [-2, 64, 7]]}])
            ),
            (3, 14)
        );
        assert_eq!(
            domain(
                json!([{"type": "minecraft:randomly_selected", "placements": [
                    {"type": "minecraft:offset", "x": 16, "y": 0, "z": 0},
                    {"type": "minecraft:offset", "x": -16, "y": 0, "z": 0}
                ]}])
            ),
            (-16, 16)
        );
        // Vanilla's features all fit.
        let data = crate::generation::datapack::WorldgenData::vanilla();
        let biomes = data.registry("biome").unwrap();
        assert!(super::feature_domain_errors(&data, biomes).is_empty());
    }

    /// Vanilla's biome and carver JSON compile to the generated statics.
    #[test]
    fn vanilla_biomes_and_carvers_compile_to_the_generated_ones() {
        let data = WorldgenData::vanilla();
        let mut carvers = HashMap::new();
        for (id, json) in data.registry("carver").into_iter().flatten() {
            let compiled = compile_carver(json).unwrap_or_else(|err| panic!("{id}: {err}"));
            let generated = vanilla_carver(id).unwrap_or_else(|| panic!("{id} is generated"));
            assert_eq!(format!("{compiled:?}"), format!("{generated:?}"), "{id}");
            carvers.insert(id.clone(), generated);
        }
        let biomes = data.registry("biome").expect("biomes are bundled");
        assert_eq!(biomes.len(), Biome::ALL.len());
        for vanilla in Biome::ALL {
            let id = format!("minecraft:{}", vanilla.registry_id);
            let compiled = compile_biome(
                vanilla.registry_id,
                vanilla.id,
                vanilla.be_network_id,
                &biomes[&id],
                &carvers,
            )
            .unwrap_or_else(|err| panic!("{id}: {err}"));
            assert_eq!(format!("{compiled:?}"), format!("{vanilla:?}"), "{id}");
        }
    }

    /// The search tree finds a biome as close as any other in the list.
    #[test]
    fn built_trees_find_the_closest_biome() {
        let mut entries = Vec::new();
        for (i, biome) in Biome::ALL.iter().enumerate() {
            let f = |k: usize| ((i * 37 + k * 11) % 21) as f64 / 10.0 - 1.0;
            entries.push(json!({
                "biome": format!("minecraft:{}", biome.registry_id),
                "parameters": {
                    "temperature": [f(0).min(f(1)), f(0).max(f(1))],
                    "humidity": f(2),
                    "continentalness": f(3),
                    "erosion": [f(4).min(f(5)), f(4).max(f(5))],
                    "depth": 0.0,
                    "weirdness": f(6),
                    "offset": 0.0
                }
            }));
        }
        let list = serde_json::Value::Array(entries.clone());
        let (tree, _) = super::biome_tree(&list).unwrap_or_else(|err| panic!("{err}"));
        let points: Vec<_> = entries
            .iter()
            .map(|entry| super::parameter_point(&entry["parameters"]).expect("valid"))
            .collect();
        for x in -10..10 {
            for y in -10..10 {
                let target = TargetPoint::new(x * 1000, y * 1000, x * 700, y * 300, 0, x * y * 50);
                let mut previous = None;
                let found = tree.get(&target.to_parameter_array(), &mut previous);
                let best = points
                    .iter()
                    .map(|p| p.fitness(&target))
                    .min()
                    .unwrap_or(i64::MAX);
                let index = Biome::ALL
                    .iter()
                    .position(|b| b.id == found.id)
                    .expect("listed");
                assert_eq!(points[index].fitness(&target), best, "{x} {y}");
            }
        }
        // A single biome is a leaf.
        let single = build(vec![Node::Leaf {
            space: points[0].parameter_space(),
            biome: &Biome::PLAINS,
        }]);
        assert!(matches!(single, Node::Leaf { .. }));
    }
}
