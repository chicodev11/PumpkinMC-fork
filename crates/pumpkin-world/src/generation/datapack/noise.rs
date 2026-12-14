//! Noise parameters for runtime-compiled routers: vanilla's generated constants, or ones a data
//! pack defines or overrides (vanilla 26.4 `NormalNoise.Parameters`).

use std::collections::HashMap;

use pumpkin_data::chunk::DoublePerlinNoiseParameters;
use pumpkin_util::noise::perlin::NoiseNormalization;
use serde_json::Value;

/// A copy of generated parameters (the type has no `Clone`: its constants are compared by value).
#[must_use]
pub const fn copy(parameters: &DoublePerlinNoiseParameters) -> DoublePerlinNoiseParameters {
    DoublePerlinNoiseParameters::new(
        parameters.id,
        parameters.first_octave,
        parameters.amplitudes,
        parameters.base_amplitude,
        parameters.normalization,
        parameters.lo,
        parameters.hi,
        parameters.string_hash,
    )
}

/// Resolves noise ids for the router compiler.
///
/// Parameters a data pack changed are parsed once
/// and keep the vanilla id of the key they override (vanilla special-cases noises by key, such
/// as the legacy nether biome noises); new keys get ids from `DoublePerlinNoiseParameters::COUNT`.
pub struct NoiseResolver {
    overrides: HashMap<String, Value>,
    resolved: HashMap<String, &'static DoublePerlinNoiseParameters>,
    next_id: usize,
}

impl NoiseResolver {
    /// `overrides`: noise JSON by full id, for the ids a data pack defines differently from vanilla.
    #[must_use]
    pub fn new(overrides: HashMap<String, Value>) -> Self {
        Self {
            overrides,
            resolved: HashMap::new(),
            next_id: DoublePerlinNoiseParameters::COUNT,
        }
    }

    pub fn resolve(&mut self, id: &str) -> Result<DoublePerlinNoiseParameters, String> {
        if let Some(parameters) = self.resolved.get(id) {
            return Ok(copy(parameters));
        }
        let vanilla = id
            .strip_prefix("minecraft:")
            .and_then(DoublePerlinNoiseParameters::id_to_parameters);
        let parameters: &'static DoublePerlinNoiseParameters = match self.overrides.get(id) {
            Some(json) => {
                let numeric_id = vanilla.map_or_else(
                    || {
                        let next = self.next_id;
                        self.next_id += 1;
                        next
                    },
                    |vanilla| vanilla.id,
                );
                Box::leak(Box::new(
                    parse(id, numeric_id, json).map_err(|err| format!("noise {id}: {err}"))?,
                ))
            }
            None => vanilla.ok_or_else(|| format!("unknown noise {id}"))?,
        };
        self.resolved.insert(id.to_string(), parameters);
        Ok(copy(parameters))
    }
}

/// Parses vanilla 26.4 `NormalNoise.Parameters` JSON.
pub fn parse(
    id: &str,
    numeric_id: usize,
    json: &Value,
) -> Result<DoublePerlinNoiseParameters, String> {
    let object = json.as_object().ok_or("not an object")?;
    let base_octave = object
        .get("base_octave")
        .and_then(Value::as_i64)
        .filter(|v| (-32..=32).contains(v))
        .ok_or("\"base_octave\" must be an integer in [-32, 32]")? as i32;
    let base_amplitude = match object.get("base_amplitude") {
        None => 1.0,
        Some(v) => v
            .as_f64()
            .filter(|v| (1.0e-5f32 as f64..=1_000_000.0).contains(v))
            .ok_or("\"base_amplitude\" must be a number in [1e-5, 1000000]")?,
    };
    let octave_count = match object.get("octave_count") {
        None => 1,
        Some(v) => v
            .as_i64()
            .filter(|v| (1..=32).contains(v))
            .ok_or("\"octave_count\" must be an integer in [1, 32]")? as usize,
    };
    let normalization = match object.get("normalize") {
        None | Some(Value::Bool(true)) => NoiseNormalization::Enabled,
        Some(Value::Bool(false)) => NoiseNormalization::Disabled,
        Some(Value::String(s)) if s == "legacy" => NoiseNormalization::Legacy,
        Some(other) => return Err(format!("invalid normalization type {other}")),
    };
    let modifiers = match object.get("amplitude_modifiers") {
        None => Vec::new(),
        Some(v) => v
            .as_array()
            .filter(|list| list.len() <= 32)
            .ok_or("\"amplitude_modifiers\" must be a list of at most 32 numbers")?
            .iter()
            .map(|m| {
                m.as_f64()
                    .filter(|m| (0.0..=1_000_000.0).contains(m))
                    .ok_or("amplitude modifiers must be numbers in [0, 1000000]")
            })
            .collect::<Result<Vec<_>, _>>()?,
    };
    if !modifiers.is_empty() && modifiers.len() != octave_count {
        return Err(format!(
            "amplitude_modifiers had size {}, but octave_count was {octave_count}",
            modifiers.len()
        ));
    }
    let amplitudes = if modifiers.is_empty() {
        vec![1.0; octave_count]
    } else {
        modifiers
    };
    let hash = md5::compute(id.as_bytes());
    let lo = u64::from_be_bytes(hash[0..8].try_into().unwrap_or_default());
    let hi = u64::from_be_bytes(hash[8..16].try_into().unwrap_or_default());
    Ok(DoublePerlinNoiseParameters::new(
        numeric_id,
        base_octave,
        Box::leak(amplitudes.into_boxed_slice()),
        base_amplitude,
        normalization,
        lo,
        hi,
        pumpkin_util::math::java_string_hash(id),
    ))
}
