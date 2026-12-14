use std::{collections::BTreeMap, fs};

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use serde::Deserialize;

/// Vanilla 26.4 `NormalNoise.Parameters` JSON (older `firstOctave`/`amplitudes` files also parse).
#[derive(Deserialize)]
struct NoiseParameterJson {
    #[serde(rename = "firstOctave")]
    first_octave: Option<i32>,
    amplitudes: Option<Vec<f64>>,
    amplitude_modifiers: Option<Vec<f64>>,
    base_octave: Option<i32>,
    octave_count: Option<usize>,
    base_amplitude: Option<f64>,
    normalize: Option<serde_json::Value>,
}

struct NoiseParameter {
    first_octave: i32,
    amplitudes: Vec<f64>,
    base_amplitude: Option<f64>,
    normalization: TokenStream,
}

impl From<NoiseParameterJson> for NoiseParameter {
    fn from(raw: NoiseParameterJson) -> Self {
        let normalization = match raw.normalize {
            Some(serde_json::Value::Bool(false)) => quote!(NoiseNormalization::Disabled),
            Some(serde_json::Value::String(s)) if s == "legacy" => {
                quote!(NoiseNormalization::Legacy)
            }
            _ => quote!(NoiseNormalization::Enabled),
        };
        Self {
            first_octave: raw.first_octave.or(raw.base_octave).unwrap_or(-7),
            amplitudes: raw
                .amplitudes
                .or(raw.amplitude_modifiers.filter(|m| !m.is_empty()))
                .or_else(|| raw.octave_count.map(|n| vec![1.0; n.max(1)]))
                .unwrap_or_else(|| vec![1.0]),
            // The pre-26.4 form has no base amplitude: `createParity` derives it.
            base_amplitude: raw.base_amplitude.or_else(|| raw.base_octave.map(|_| 1.0)),
            normalization,
        }
    }
}

fn collect_noise_files(
    base: &std::path::Path,
    dir: &std::path::Path,
    result: &mut BTreeMap<String, NoiseParameter>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_noise_files(base, &path, result);
        } else if path.extension().is_some_and(|ext| ext == "json") {
            let rel = path.strip_prefix(base).unwrap();
            let rel_str = rel
                .with_extension("")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let key = format!("minecraft:{rel_str}");
            let content = fs::read_to_string(&path).expect("Failed to read noise file");
            let param: NoiseParameter = serde_json::from_str::<NoiseParameterJson>(&content)
                .expect("Failed to parse noise parameter JSON")
                .into();
            result.insert(key, param);
        }
    }
}

pub fn build() -> TokenStream {
    let dir = std::path::Path::new("../../assets/datapack/data/minecraft/worldgen/noise");
    let mut json: BTreeMap<String, NoiseParameter> = BTreeMap::new();
    collect_noise_files(dir, dir, &mut json);

    let mut variants = TokenStream::new();
    let mut match_variants = TokenStream::new();

    for (i, (raw_name, parameter)) in json.iter().enumerate() {
        let name = raw_name
            .strip_prefix("minecraft:")
            .unwrap()
            .replace("/", "_");
        let name_ident = format_ident!("{}", name.to_uppercase());

        // 1. MD5 Pre-calculation
        let hash = md5::compute(raw_name.as_bytes());
        let lo = u64::from_be_bytes(hash[0..8].try_into().unwrap());
        let hi = u64::from_be_bytes(hash[8..16].try_into().unwrap());

        let string_hash = pumpkin_util::math::java_string_hash(raw_name);

        let amplitudes = &parameter.amplitudes;
        let first_octave = parameter.first_octave;
        let base_amplitude = parameter.base_amplitude.unwrap_or_else(|| {
            pumpkin_util::noise::perlin::NormalNoiseParameters::parity(first_octave, amplitudes)
                .base_amplitude
        });
        let normalization = &parameter.normalization;

        variants.extend([quote! {
            pub const #name_ident: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
                #i,
                #first_octave,
                &[#(#amplitudes),*],
                #base_amplitude,
                #normalization,
                #lo,
                #hi,
                #string_hash,
            );
        }]);

        match_variants.extend([quote! {
            #name => &Self::#name_ident,
        }]);
    }
    let count = json.len();

    quote! {
        use pumpkin_util::noise::perlin::{NoiseNormalization, NormalNoiseParameters};

        /// Vanilla `NormalNoise.Parameters` with the registry id it was loaded under. Noises a
        /// data pack adds get ids from `COUNT` up.
        #[derive(Debug, PartialEq)]
        pub struct DoublePerlinNoiseParameters {
            pub id: usize,
            /// Vanilla `base_octave`.
            pub first_octave: i32,
            /// Vanilla `amplitude_modifiers`, one per octave (all 1.0 when the data gives none).
            pub amplitudes: &'static [f64],
            pub base_amplitude: f64,
            pub normalization: NoiseNormalization,
            pub lo: u64,
            pub hi: u64,
            pub string_hash: i32,
        }

        impl DoublePerlinNoiseParameters {
            pub const COUNT: usize = #count;

            #[expect(clippy::too_many_arguments)]
            pub const fn new(
                id: usize,
                first_octave: i32,
                amplitudes: &'static [f64],
                base_amplitude: f64,
                normalization: NoiseNormalization,
                lo: u64,
                hi: u64,
                string_hash: i32,
            ) -> Self {
                Self { id, first_octave, amplitudes, base_amplitude, normalization, lo, hi, string_hash }
            }

            /// The parameters the noise samplers take.
            #[must_use]
            pub const fn normal_noise(&self) -> NormalNoiseParameters<'static> {
                NormalNoiseParameters {
                    base_octave: self.first_octave,
                    base_amplitude: self.base_amplitude,
                    normalization: self.normalization,
                    amplitudes: self.amplitudes,
                }
            }

            pub fn id_to_parameters(id: &str) -> Option<&'static DoublePerlinNoiseParameters> {
                let id = id.strip_prefix("minecraft:").unwrap_or(id).replace("/", "_");
                Some(match id.as_str() {
                    #match_variants
                    _ => return None,
                })
            }

            #variants
        }
    }
}
