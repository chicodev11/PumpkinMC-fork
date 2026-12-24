//! World generation data from data packs.
//!
//! It is compiled at startup the way vanilla 26.4 loads its worldgen registries. Vanilla's own JSON is bundled by `pumpkin-data`; a data pack's entries
//! replace or add to it. When nothing changes, the generated statics keep running.

pub mod biome;
pub mod density_function;
pub mod feature;
pub mod material_rule;
pub mod noise;
pub mod structure;

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use pumpkin_data::{
    Block, BlockState,
    biome::{Parameter, ParameterPoint},
    material_rule::MaterialRule,
    noise_router::BaseNoiseRouters,
    noise_settings::{GenerationShapeConfig, NoiseSettings},
};
use serde_json::Value;

use density_function::{AnchorContext, compile_router, full_id};
use noise::NoiseResolver;

/// Worldgen registries this module compiles.
pub const REGISTRIES: [&str; 14] = [
    "density_function",
    "noise",
    "noise_settings",
    "material_rule",
    "material_condition",
    "feature",
    "placed_feature",
    "block_state_provider",
    "biome",
    "carver",
    "multi_noise_biome_source_parameter_list",
    "structure",
    "structure_set",
    "world_preset",
];

/// The registries the noise settings read.
const NOISE_REGISTRIES: [&str; 5] = [
    "density_function",
    "noise",
    "noise_settings",
    "material_rule",
    "material_condition",
];

/// Worldgen JSON by registry and full id: vanilla's, then a data pack's on top.
#[derive(Clone)]
pub struct WorldgenData {
    registries: HashMap<String, HashMap<String, Value>>,
    /// `(registry, id)` of entries a data pack added or changed.
    changed: HashSet<(String, String)>,
}

#[expect(clippy::panic, reason = "the bundled JSON is generated with the crate")]
fn vanilla_registries() -> &'static HashMap<String, HashMap<String, Value>> {
    static VANILLA: OnceLock<HashMap<String, HashMap<String, Value>>> = OnceLock::new();
    VANILLA.get_or_init(|| {
        let bundle: HashMap<String, HashMap<String, Value>> =
            serde_json::from_str(pumpkin_data::vanilla_worldgen::JSON)
                .unwrap_or_else(|err| panic!("bundled vanilla worldgen JSON is invalid: {err}"));
        bundle
            .into_iter()
            .map(|(registry, entries)| {
                let entries = entries
                    .into_iter()
                    .map(|(path, value)| (format!("minecraft:{path}"), value))
                    .collect();
                (registry, entries)
            })
            .collect()
    })
}

impl WorldgenData {
    /// Vanilla's worldgen data.
    #[must_use]
    pub fn vanilla() -> Self {
        let vanilla = vanilla_registries();
        Self {
            registries: REGISTRIES
                .iter()
                .map(|name| {
                    (
                        (*name).to_string(),
                        vanilla.get(*name).cloned().unwrap_or_default(),
                    )
                })
                .collect(),
            changed: HashSet::new(),
        }
    }

    fn registry_mut(&mut self, registry: &str) -> Option<&mut HashMap<String, Value>> {
        self.registries.get_mut(registry)
    }

    /// An entry of a registry, by full id.
    #[must_use]
    pub fn get(&self, registry: &str, id: &str) -> Option<&Value> {
        self.registries.get(registry)?.get(id)
    }

    /// Whether a data pack added or changed this entry.
    #[must_use]
    pub fn is_entry_changed(&self, registry: &str, id: &str) -> bool {
        self.changed
            .contains(&(registry.to_string(), id.to_string()))
    }

    /// Adds or replaces an entry from a data pack. Returns `false` for a registry this module
    /// does not compile.
    pub fn insert(&mut self, registry: &str, id: &str, value: Value) -> bool {
        let id = full_id(id);
        let is_vanilla = vanilla_registries()
            .get(registry)
            .and_then(|entries| entries.get(&id))
            .is_some_and(|vanilla| *vanilla == value);
        let Some(entries) = self.registry_mut(registry) else {
            return false;
        };
        entries.insert(id.clone(), value);
        if is_vanilla {
            self.changed.remove(&(registry.to_string(), id));
        } else {
            self.changed.insert((registry.to_string(), id));
        }
        true
    }

    /// Whether a data pack changed anything the noise routers depend on.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.changed
            .iter()
            .any(|(registry, _)| NOISE_REGISTRIES.contains(&registry.as_str()))
    }

    /// Every entry of a registry.
    #[must_use]
    pub fn registry(&self, registry: &str) -> Option<&HashMap<String, Value>> {
        self.registries.get(registry)
    }

    /// Ids of a registry's entries a data pack added or changed.
    pub fn changed_ids<'a>(&'a self, registry: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.changed
            .iter()
            .filter(move |(name, _)| name == registry)
            .map(|(_, id)| id.as_str())
    }

    #[must_use]
    pub fn density_function(&self, id: &str) -> Option<&Value> {
        self.get("density_function", id)
    }

    /// Ids of every noise settings entry, sorted.
    #[must_use]
    pub fn noise_settings_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .registries
            .get("noise_settings")
            .map(|entries| entries.keys().cloned().collect())
            .unwrap_or_default();
        ids.sort();
        ids
    }

    fn noise_overrides(&self) -> HashMap<String, Value> {
        self.changed
            .iter()
            .filter(|(registry, _)| registry == "noise")
            .filter_map(|(_, id)| self.get("noise", id).map(|v| (id.clone(), v.clone())))
            .collect()
    }

    /// A resolver for the noises of this data.
    #[must_use]
    pub fn noise_resolver(&self) -> NoiseResolver {
        NoiseResolver::new(self.noise_overrides())
    }

    /// Compiles one `noise_settings` entry into the settings and routers the generator runs.
    pub fn compile_noise_settings(
        &self,
        id: &str,
        noises: &mut NoiseResolver,
    ) -> Result<CompiledNoiseSettings, String> {
        let id = full_id(id);
        let json = self
            .get("noise_settings", &id)
            .ok_or_else(|| format!("unknown noise settings {id}"))?;
        compile_settings(self, &id, json, noises).map_err(|err| format!("{id}: {err}"))
    }
}

/// Noise settings and routers compiled from JSON.
#[derive(Clone, Copy, Debug)]
pub struct CompiledNoiseSettings {
    pub settings: &'static NoiseSettings,
    pub routers: &'static BaseNoiseRouters,
    pub surface_rule: &'static MaterialRule,
}

fn bool_field(object: &serde_json::Map<String, Value>, name: &str) -> Result<bool, String> {
    object
        .get(name)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("\"{name}\" is not a boolean"))
}

fn int_field(object: &serde_json::Map<String, Value>, name: &str) -> Result<i32, String> {
    object
        .get(name)
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| format!("\"{name}\" is not an integer"))
}

/// Vanilla `BlockState.CODEC`: `{Name, Properties}` (or a bare block id).
pub(crate) fn block_state(value: &Value) -> Result<&'static BlockState, String> {
    if let Some(name) = value.as_str() {
        return Block::from_name(name)
            .map(|block| block.default_state)
            .ok_or_else(|| format!("unknown block {name}"));
    }
    let codec: crate::block::BlockStateCodec = serde_json::from_value(value.clone())
        .map_err(|err| format!("invalid block state: {err}"))?;
    Ok(codec.get_state())
}

/// Vanilla `Climate.quantizeCoord`.
fn quantize(value: f32) -> i64 {
    (value * 10000.0) as i64
}

fn parameter(value: &Value) -> Result<Parameter, String> {
    if let Some(point) = value.as_f64() {
        let q = quantize(point as f32);
        return Ok(Parameter::new(q, q));
    }
    let span = value
        .as_array()
        .filter(|span| span.len() == 2)
        .ok_or("spawn target parameter is not a number or a [min, max] pair")?;
    let bound = |v: &Value| {
        v.as_f64()
            .map(|v| quantize(v as f32))
            .ok_or("spawn target parameter is not a number")
    };
    Ok(Parameter::new(bound(&span[0])?, bound(&span[1])?))
}

/// One `spawn_target` entry, read the way the code generator does (keys name the climate
/// density function they constrain).
fn spawn_target(value: &Value) -> Result<ParameterPoint, String> {
    let object = value.as_object().ok_or("spawn target is not an object")?;
    let full = Parameter::new(-10000, 10000);
    let mut point = ParameterPoint {
        temperature: full,
        humidity: full,
        continentalness: full,
        erosion: full,
        depth: Parameter::new(0, 0),
        weirdness: full,
        offset: 0,
    };
    for (key, value) in object {
        let parsed = parameter(value)?;
        if key.contains("temperature") {
            point.temperature = parsed;
        } else if key.contains("vegetation") || key.contains("humidity") {
            point.humidity = parsed;
        } else if key.contains("continents") || key.contains("continentalness") {
            point.continentalness = parsed;
        } else if key.contains("erosion") {
            point.erosion = parsed;
        } else if key.contains("depth") {
            point.depth = parsed;
        } else if key.contains("ridges") || key.contains("weirdness") {
            point.weirdness = parsed;
        } else if key.contains("offset") {
            point.offset = parsed.min;
        }
    }
    Ok(point)
}

fn compile_settings(
    data: &WorldgenData,
    id: &str,
    json: &Value,
    noises: &mut NoiseResolver,
) -> Result<CompiledNoiseSettings, String> {
    let object = json.as_object().ok_or("not an object")?;
    let noise = object
        .get("noise")
        .and_then(Value::as_object)
        .ok_or("\"noise\" is not an object")?;
    let min_y = int_field(noise, "min_y")?;
    let height = int_field(noise, "height")?;
    if min_y % 16 != 0 || height % 16 != 0 || height < 0 {
        return Err("noise min_y and height have to be multiples of 16".into());
    }
    if min_y + height > 2032 || min_y < -2032 {
        return Err("noise height has to be within [-2032, 2031]".into());
    }
    let height_u16 = u16::try_from(height).map_err(|_| "noise height is too large")?;
    let sea_level = int_field(object, "sea_level")?;
    let legacy_random_source = bool_field(object, "legacy_random_source")?;
    let default_fluid = block_state(
        object
            .get("default_fluid")
            .ok_or("missing \"default_fluid\"")?,
    )?;
    let aquifers_enabled = object.contains_key("aquifers");
    let disable_mob_generation = object
        .get("disable_mob_generation")
        .and_then(Value::as_bool)
        .ok_or("missing \"disable_mob_generation\"")?;
    let spawn_targets = object
        .get("spawn_target")
        .and_then(Value::as_array)
        .ok_or("\"spawn_target\" is not a list")?
        .iter()
        .map(spawn_target)
        .collect::<Result<Vec<_>, _>>()?;

    let anchors = AnchorContext {
        min_y,
        height,
        sea_level,
    };
    let surface_rule = material_rule::compile(
        data,
        object
            .get("material_rule")
            .ok_or("missing \"material_rule\"")?,
        anchors,
        noises,
    )
    .map_err(|err| format!("material_rule: {err}"))?;
    // Vanilla's iron and copper veins run on the router's ore vein functions.
    let ore_veins_enabled = material_rule::has_vanilla_ore_veins(surface_rule);
    let router = compile_router(data, object, anchors, ore_veins_enabled, noises)?;
    let path = id.strip_prefix("minecraft:").unwrap_or(id);
    let (size_horizontal, size_vertical) = match router.cell_size {
        Some([x, y, z]) => {
            if x != z
                || x % 4 != 0
                || y % 4 != 0
                || !(4..=1020).contains(&x)
                || !(4..=1020).contains(&y)
            {
                return Err(format!(
                    "terrain cell size {x}x{y}x{z} is not supported (needs x = z, multiples of 4)"
                ));
            }
            ((x / 4) as u8, (y / 4) as u8)
        }
        // The code generator's defaults for settings without an upscale.
        None if matches!(path, "end" | "floating_islands") => (2, 1),
        None => (1, 2),
    };

    let settings = NoiseSettings {
        disable_mob_generation,
        aquifers_enabled,
        ore_veins_enabled,
        legacy_random_source,
        sea_level,
        default_fluid,
        shape: GenerationShapeConfig {
            min_y: min_y as i16,
            height: height_u16,
            size_horizontal,
            size_vertical,
        },
        spawn_target: Box::leak(spawn_targets.into_boxed_slice()),
    };
    Ok(CompiledNoiseSettings {
        settings: Box::leak(Box::new(settings)),
        routers: router.routers,
        surface_rule,
    })
}

/// The worldgen data the server started with and what it compiled from it.
struct Installed {
    data: WorldgenData,
    settings: HashMap<String, CompiledNoiseSettings>,
    /// Inline `generator.settings` objects from dimension JSON, compiled on demand.
    inline: Mutex<Vec<(Value, CompiledNoiseSettings)>>,
    noises: Mutex<NoiseResolver>,
}

static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Installs the data packs' worldgen data before the worlds load. Vanilla keeps its worldgen
/// registries for the server's lifetime, so only the first call counts.
///
/// When a data pack changed noise settings, density functions or noises, every noise settings
/// entry is compiled from data; otherwise only the ones without generated routers are (vanilla
/// `caves` and `floating_islands`, and new ones a data pack adds without other changes).
pub fn install(data: WorldgenData) {
    if INSTALLED.get().is_some() {
        return;
    }
    feature::install(feature::compile(&data));
    biome::install(&data);
    structure::install(&data);
    let compile_all = data.is_changed();
    let mut noises = data.noise_resolver();
    let mut settings = HashMap::new();
    for id in data.noise_settings_ids() {
        let has_generated = id
            .strip_prefix("minecraft:")
            .is_some_and(|path| BaseNoiseRouters::from_name(path).is_some());
        if has_generated && !compile_all {
            continue;
        }
        match data.compile_noise_settings(&id, &mut noises) {
            Ok(compiled) => {
                settings.insert(id, compiled);
            }
            Err(err) => tracing::error!(
                "Failed to compile noise settings {err}; worlds using them fall back to vanilla"
            ),
        }
    }
    if compile_all {
        tracing::info!("Compiled {} noise settings from data packs", settings.len());
    }
    let _ = INSTALLED.set(Installed {
        data,
        settings,
        inline: Mutex::new(Vec::new()),
        noises: Mutex::new(noises),
    });
}

/// A density function a jigsaw corner constraint names (a reference or an inline one), compiled
/// with the installed data packs, else vanilla's data. Its three router slots all hold it.
pub fn compile_density_function(
    function: &Value,
    anchors: AnchorContext,
) -> Result<&'static pumpkin_data::noise_router::BaseVeinRouter, String> {
    if let Some(installed) = INSTALLED.get() {
        let mut noises = installed
            .noises
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        return density_function::compile_vein_router(
            &installed.data,
            anchors,
            [function; 3],
            &mut noises,
        );
    }
    let data = WorldgenData::vanilla();
    let mut noises = data.noise_resolver();
    density_function::compile_vein_router(&data, anchors, [function; 3], &mut noises)
}

/// A world preset by id: a data pack's, else vanilla's built-in one.
#[must_use]
pub fn world_preset(id: &str) -> Option<crate::world_info::WorldPreset> {
    let id = full_id(id);
    if let Some(json) = INSTALLED
        .get()
        .and_then(|installed| installed.data.get("world_preset", &id))
    {
        match serde_json::from_value(json.clone()) {
            Ok(preset) => return Some(preset),
            Err(err) => tracing::error!("Invalid world preset {id}: {err}"),
        }
    }
    crate::world_info::WorldPreset::from_name(&id)
}

/// The built-in preset a `multi_noise_biome_source_parameter_list` entry names.
#[must_use]
pub fn parameter_list_preset(id: &str) -> Option<String> {
    let installed = INSTALLED.get()?;
    installed
        .data
        .get("multi_noise_biome_source_parameter_list", &full_id(id))?
        .get("preset")?
        .as_str()
        .map(full_id)
}

const INLINE_PREFIX: &str = "pumpkin:inline_settings/";

/// Compiled noise settings for an id, when the installed data defines them differently from (or
/// in addition to) the generated statics, or for an id `inline_noise_settings` handed out.
#[must_use]
pub fn noise_settings(id: &str) -> Option<CompiledNoiseSettings> {
    let installed = INSTALLED.get()?;
    if let Some(index) = id.strip_prefix(INLINE_PREFIX) {
        let index: usize = index.parse().ok()?;
        return installed
            .inline
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(index)
            .map(|(_, compiled)| *compiled);
    }
    installed.settings.get(&full_id(id)).copied()
}

/// Compiles an inline `generator.settings` object from a dimension's JSON (vanilla's direct
/// `Holder<NoiseGeneratorSettings>`) and returns an id `noise_settings` resolves. An equal
/// object gets the same id.
pub fn inline_noise_settings(json: &Value) -> Result<String, String> {
    if INSTALLED.get().is_none() {
        install(WorldgenData::vanilla());
    }
    let installed = INSTALLED.get().ok_or("worldgen data is not installed")?;
    let mut inline = installed
        .inline
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let index = if let Some(index) = inline.iter().position(|(value, _)| value == json) {
        index
    } else {
        let mut noises = installed
            .noises
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let compiled = compile_settings(&installed.data, "inline", json, &mut noises)?;
        inline.push((json.clone(), compiled));
        inline.len() - 1
    };
    Ok(format!("{INLINE_PREFIX}{index}"))
}

#[cfg(test)]
mod test {
    #[test]
    fn noise_settings_reach_below_y_minus_128() {
        let mut data = WorldgenData::vanilla();
        let mut deep = data
            .get("noise_settings", "minecraft:overworld")
            .unwrap()
            .clone();
        deep["noise"]["min_y"] = serde_json::json!(-512);
        deep["noise"]["height"] = serde_json::json!(1024);
        data.insert("noise_settings", "test:deep", deep);
        let mut noises = data.noise_resolver();
        let compiled = data
            .compile_noise_settings("test:deep", &mut noises)
            .unwrap();
        assert_eq!(compiled.settings.shape.min_y, -512);
        assert_eq!(compiled.settings.shape.height, 1024);
    }

    #[test]
    fn domain_warp_samples_the_input_at_the_moved_position() {
        use super::{AnchorContext, compile_density_function};
        use crate::generation::GlobalRandomConfig;
        use crate::generation::noise::router::chunk_noise_router::ChunkVeinRouter;
        use crate::generation::noise::router::proto_noise_router::{
            ProtoNoiseRouters, ProtoVeinRouter,
        };
        use pumpkin_util::math::vector3::Vector3;
        let anchors = AnchorContext {
            min_y: -64,
            height: 384,
            sea_level: 63,
        };
        let x_gradient = serde_json::json!({
            "type": "minecraft:gradient", "axis": "x",
            "from_coordinate": -1000, "to_coordinate": 1000,
            "from_value": -1000.0, "to_value": 1000.0
        });
        let random_config = GlobalRandomConfig::new(5, false);
        let sample = |function: serde_json::Value, pos: Vector3<i32>| {
            let router = compile_density_function(&function, anchors).unwrap();
            let proto = ProtoVeinRouter {
                full_component_stack: ProtoNoiseRouters::generate_proto_stack(
                    router.full_component_stack,
                    &random_config,
                ),
                vein_toggle: router.vein_toggle,
                vein_ridged: router.vein_ridged,
                vein_gap: router.vein_gap,
            };
            ChunkVeinRouter::generate(&proto).vein_toggle(&pos)
        };
        let constant = serde_json::json!({
            "type": "minecraft:domain_warp", "input": x_gradient, "offset_x": 7
        });
        assert!((sample(constant, Vector3::new(10, 0, 0)) - 17.0).abs() < 1e-3);
        // Offsets are cast toward zero: y 3 gives 1.5, so 1.
        let by_y = serde_json::json!({
            "type": "minecraft:domain_warp", "input": x_gradient,
            "offset_x": {"type": "minecraft:mul", "left": 0.5, "right": {
                "type": "minecraft:gradient", "axis": "y",
                "from_coordinate": 0, "to_coordinate": 100,
                "from_value": 0.0, "to_value": 100.0
            }}
        });
        assert!((sample(by_y.clone(), Vector3::new(10, 3, 0)) - 11.0).abs() < 1e-3);
        assert!((sample(by_y, Vector3::new(10, 40, 0)) - 30.0).abs() < 1e-3);
        let no_offsets = serde_json::json!({
            "type": "minecraft:domain_warp", "input": x_gradient, "offset_y": 0.0
        });
        assert!(compile_density_function(&no_offsets, anchors).is_err());
    }

    use pumpkin_data::{
        noise_router::{
            AMPLIFIED_BASE_NOISE_ROUTER, END_BASE_NOISE_ROUTER, LARGE_BIOMES_BASE_NOISE_ROUTER,
            NETHER_BASE_NOISE_ROUTER, OVERWORLD_BASE_NOISE_ROUTER,
        },
        noise_settings::NoiseSettings,
    };

    use super::WorldgenData;

    /// Vanilla JSON compiled at runtime has to equal the generated routers and settings.
    #[test]
    fn vanilla_compiles_to_the_generated_routers() {
        let data = WorldgenData::vanilla();
        let mut noises = data.noise_resolver();
        for (name, routers) in [
            ("overworld", &OVERWORLD_BASE_NOISE_ROUTER),
            ("amplified", &AMPLIFIED_BASE_NOISE_ROUTER),
            ("large_biomes", &LARGE_BIOMES_BASE_NOISE_ROUTER),
            ("nether", &NETHER_BASE_NOISE_ROUTER),
            ("end", &END_BASE_NOISE_ROUTER),
        ] {
            let compiled = data
                .compile_noise_settings(name, &mut noises)
                .unwrap_or_else(|err| panic!("{err}"));
            assert_eq!(compiled.routers, routers, "{name} router");
            assert_eq!(
                Some(compiled.settings),
                NoiseSettings::from_name(name),
                "{name} settings"
            );
            assert_eq!(
                Some(compiled.surface_rule),
                pumpkin_data::material_rule::MaterialRule::from_name(name),
                "{name} material rule"
            );
        }
    }

    /// Every vanilla material rule compiles to the generated one.
    #[test]
    fn vanilla_material_rules_compile_to_the_generated_ones() {
        use pumpkin_data::material_rule::MaterialRule;

        let data = WorldgenData::vanilla();
        let mut noises = data.noise_resolver();
        let anchors = super::density_function::AnchorContext {
            min_y: -64,
            height: 384,
            sea_level: 63,
        };
        for name in [
            "overworld",
            "nether",
            "end",
            "bedrock_floor",
            "bedrock_roof",
            "overworld_caves",
            "overworld_floating_islands",
        ] {
            let compiled = super::material_rule::compile(
                &data,
                &serde_json::Value::String(format!("minecraft:{name}")),
                anchors,
                &mut noises,
            )
            .unwrap_or_else(|err| panic!("{name}: {err}"));
            assert_eq!(Some(compiled), MaterialRule::from_name(name), "{name}");
        }
    }

    /// An ore vein whose density functions a data pack changed runs on its own router.
    #[test]
    fn changed_ore_vein_functions_compile_a_custom_router() {
        use pumpkin_data::material_rule::{MaterialRule, OreVeinKind};
        use serde_json::json;

        let mut data = WorldgenData::vanilla();
        data.insert(
            "density_function",
            "minecraft:overworld/ore_vein/toggle",
            json!(0.5),
        );
        let mut noises = data.noise_resolver();
        let compiled = data
            .compile_noise_settings("overworld", &mut noises)
            .unwrap_or_else(|err| panic!("{err}"));
        assert!(!compiled.settings.ore_veins_enabled);
        let MaterialRule::Sequence(sequence) = compiled.surface_rule else {
            panic!("overworld rule is not a sequence");
        };
        let kinds: Vec<_> = sequence
            .sequence
            .iter()
            .filter_map(|rule| match rule {
                MaterialRule::OreVein(vein) => Some(&vein.kind),
                _ => None,
            })
            .collect();
        assert_eq!(kinds.len(), 2);
        assert!(
            kinds
                .iter()
                .all(|kind| matches!(kind, OreVeinKind::Custom(_)))
        );
    }

    /// Every vanilla noise settings entry compiles, including the ones without generated routers.
    #[test]
    fn every_vanilla_noise_settings_compiles() {
        let data = WorldgenData::vanilla();
        let mut noises = data.noise_resolver();
        for id in data.noise_settings_ids() {
            let compiled = data
                .compile_noise_settings(&id, &mut noises)
                .unwrap_or_else(|err| panic!("{err}"));
            if let Some(generated) = NoiseSettings::from_name(&id) {
                assert_eq!(compiled.settings, generated, "{id} settings");
            }
        }
    }

    #[test]
    fn data_pack_entries_change_the_compiled_router() {
        use pumpkin_data::{
            chunk::DoublePerlinNoiseParameters, noise_router::BaseNoiseFunctionComponent,
        };
        use serde_json::json;

        let mut data = WorldgenData::vanilla();
        let temperature = data.get("noise", "minecraft:temperature").unwrap().clone();
        data.insert("noise", "minecraft:temperature", temperature);
        assert!(
            !data.is_changed(),
            "an entry equal to vanilla is not a change"
        );

        data.insert(
            "noise",
            "test:custom",
            json!({"base_octave": -4, "octave_count": 2, "amplitude_modifiers": [1.0, 0.5]}),
        );
        let mut overworld = data
            .get("noise_settings", "minecraft:overworld")
            .unwrap()
            .clone();
        overworld["noise_router"]["final_density"] = json!({"type": "minecraft:noise", "noise": "test:custom", "xz_scale": 1.0, "y_scale": 1.0});
        data.insert("noise_settings", "minecraft:overworld", overworld);
        assert!(data.is_changed());

        let mut noises = data.noise_resolver();
        let compiled = data
            .compile_noise_settings("overworld", &mut noises)
            .unwrap_or_else(|err| panic!("{err}"));
        let router = &compiled.routers.noise;
        let BaseNoiseFunctionComponent::Noise { data: noise } =
            &router.full_component_stack[router.final_density]
        else {
            panic!("final density is not the data pack's noise");
        };
        assert!(noise.noise_id.id >= DoublePerlinNoiseParameters::COUNT);
        assert_eq!(noise.noise_id.amplitudes, &[1.0, 0.5]);
        assert_eq!(noise.noise_id.first_octave, -4);
    }

    #[test]
    fn invalid_data_is_reported() {
        use serde_json::json;

        let mut data = WorldgenData::vanilla();
        data.insert("density_function", "test:a", json!("test:b"));
        data.insert(
            "density_function",
            "test:b",
            json!({"type": "minecraft:abs", "input": "test:a"}),
        );
        let mut overworld = data
            .get("noise_settings", "minecraft:overworld")
            .unwrap()
            .clone();
        overworld["noise_router"]["final_density"] = json!("test:a");
        data.insert("noise_settings", "test:cycle", overworld.clone());
        // `DomainWarpFunction.validate`: some offset must be given.
        overworld["noise_router"]["final_density"] = json!({
            "type": "minecraft:domain_warp", "input": 0.0
        });
        data.insert("noise_settings", "test:warp", overworld);

        let mut noises = data.noise_resolver();
        let cycle = data.compile_noise_settings("test:cycle", &mut noises).err();
        assert!(cycle.is_some_and(|err| err.contains("references itself")));
        let warp = data.compile_noise_settings("test:warp", &mut noises).err();
        assert!(warp.is_some_and(|err| err.contains("offset_x")));
    }

    #[test]
    fn caves_and_floating_islands_compile_their_own_routers() {
        let data = WorldgenData::vanilla();
        let mut noises = data.noise_resolver();
        let caves = data
            .compile_noise_settings("caves", &mut noises)
            .unwrap_or_else(|err| panic!("{err}"));
        let overworld = data
            .compile_noise_settings("overworld", &mut noises)
            .unwrap_or_else(|err| panic!("{err}"));
        assert_ne!(caves.routers, overworld.routers);
        assert_eq!(caves.settings.shape.height, 192);
    }
}
