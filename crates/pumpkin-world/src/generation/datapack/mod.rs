//! World generation data from data packs, compiled at startup the way vanilla 26.4 loads its
//! worldgen registries. Vanilla's own JSON is bundled by `pumpkin-data`; a data pack's entries
//! replace or add to it. When nothing changes, the generated statics keep running.

pub mod density_function;
pub mod noise;

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use pumpkin_data::{
    Block, BlockState,
    biome::{Parameter, ParameterPoint},
    noise_router::BaseNoiseRouters,
    noise_settings::{GenerationShapeConfig, NoiseSettings},
};
use serde_json::Value;

use density_function::{AnchorContext, compile_router, full_id};
use noise::NoiseResolver;

/// Worldgen registries this module compiles.
pub const REGISTRIES: [&str; 3] = ["density_function", "noise", "noise_settings"];

/// Worldgen JSON by registry and full id: vanilla's, then a data pack's on top.
#[derive(Clone)]
pub struct WorldgenData {
    density_functions: HashMap<String, Value>,
    noises: HashMap<String, Value>,
    noise_settings: HashMap<String, Value>,
    /// `(registry, id)` of entries a data pack added or changed.
    changed: HashSet<(String, String)>,
}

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
        let registry = |name: &str| vanilla.get(name).cloned().unwrap_or_default();
        Self {
            density_functions: registry("density_function"),
            noises: registry("noise"),
            noise_settings: registry("noise_settings"),
            changed: HashSet::new(),
        }
    }

    fn registry_mut(&mut self, registry: &str) -> Option<&mut HashMap<String, Value>> {
        match registry {
            "density_function" => Some(&mut self.density_functions),
            "noise" => Some(&mut self.noises),
            "noise_settings" => Some(&mut self.noise_settings),
            _ => None,
        }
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
        !self.changed.is_empty()
    }

    #[must_use]
    pub fn density_function(&self, id: &str) -> Option<&Value> {
        self.density_functions.get(id)
    }

    /// Ids of every noise settings entry, sorted.
    #[must_use]
    pub fn noise_settings_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.noise_settings.keys().cloned().collect();
        ids.sort();
        ids
    }

    fn noise_overrides(&self) -> HashMap<String, Value> {
        self.changed
            .iter()
            .filter(|(registry, _)| registry == "noise")
            .filter_map(|(_, id)| self.noises.get(id).map(|v| (id.clone(), v.clone())))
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
            .noise_settings
            .get(&id)
            .ok_or_else(|| format!("unknown noise settings {id}"))?;
        compile_settings(self, &id, json, noises).map_err(|err| format!("{id}: {err}"))
    }
}

/// Noise settings and routers compiled from JSON.
#[derive(Clone, Copy, Debug)]
pub struct CompiledNoiseSettings {
    pub settings: &'static NoiseSettings,
    pub routers: &'static BaseNoiseRouters,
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
fn block_state(value: &Value) -> Result<&'static BlockState, String> {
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
    let min_y_i8 = i8::try_from(min_y)
        .map_err(|_| format!("noise min_y {min_y} is below -128 (not supported yet)"))?;
    let height_u16 = u16::try_from(height).map_err(|_| "noise height is too large")?;
    let sea_level = int_field(object, "sea_level")?;
    let legacy_random_source = bool_field(object, "legacy_random_source")?;
    let default_fluid = block_state(
        object
            .get("default_fluid")
            .ok_or("missing \"default_fluid\"")?,
    )?;
    let aquifers_enabled = object.contains_key("aquifers");
    // 26.4 moved ore veins into the material rules; until those run from data, ore veins follow
    // aquifers like the code generator's settings.
    let ore_veins_enabled = object
        .get("ore_veins_enabled")
        .and_then(Value::as_bool)
        .unwrap_or(aquifers_enabled);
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
        aquifers_enabled,
        ore_veins_enabled,
        legacy_random_source,
        sea_level,
        default_fluid,
        shape: GenerationShapeConfig {
            min_y: min_y_i8,
            height: height_u16,
            size_horizontal,
            size_vertical,
        },
        spawn_target: Box::leak(spawn_targets.into_boxed_slice()),
    };
    Ok(CompiledNoiseSettings {
        settings: Box::leak(Box::new(settings)),
        routers: router.routers,
    })
}

#[cfg(test)]
mod test {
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
        }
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
}
