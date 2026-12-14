//! Compiles vanilla 26.4 density function JSON into the component stacks the noise routers
//! run (`BaseNoiseRouters`).
//!
//! This is the runtime twin of the code generator in
//! `tools/pumpkin-codegen/src/noise_router.rs`: the same rewrites (constant folding, `add`/`mul`
//! by a constant as a linear operation, uniform-axis slicing) and the same stack order, so vanilla
//! data compiles to exactly the generated routers.

use std::collections::HashMap;

use pumpkin_data::{
    chunk::DoublePerlinNoiseParameters,
    noise_router::{
        Axis, BaseMultiNoiseRouter, BaseNoiseFunctionComponent, BaseNoiseRouter, BaseNoiseRouters,
        BaseSurfaceEstimator, BaseVeinRouter, BinaryData, BinaryOperation, ClampData,
        DistanceMetric, DistanceToPointData, FindTopSurfaceData, GradientData,
        InterpolatedNoiseSamplerData, LinearData, LinearOperation, NoiseData, RangeChoiceData,
        RoundingData, RoundingOperation, ShiftedNoiseData, SplinePoint, SplineRepr, Tiling,
        UnaryData, UnaryOperation, UpscaleMode, WrapperType,
    },
};
use serde_json::Value;

use super::{WorldgenData, noise::NoiseResolver};

/// An `f32` compared and hashed by its bits, like the code generator's `HashableF32`.
#[derive(Clone, Copy, Debug)]
struct F32(f32);

impl PartialEq for F32 {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}
impl Eq for F32 {}
impl std::hash::Hash for F32 {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

#[derive(Clone, Copy, Debug)]
struct F64(f64);

impl PartialEq for F64 {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}
impl Eq for F64 {}
impl std::hash::Hash for F64 {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

const AXIS_X: u8 = 1;
const AXIS_Y: u8 = 2;
const AXIS_Z: u8 = 4;
const AXES_XZ: u8 = AXIS_X | AXIS_Z;
const AXES_ALL: u8 = AXIS_X | AXIS_Y | AXIS_Z;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ax {
    X,
    Y,
    Z,
}

impl Ax {
    const fn bit(self) -> u8 {
        match self {
            Self::X => AXIS_X,
            Self::Y => AXIS_Y,
            Self::Z => AXIS_Z,
        }
    }

    const fn data(self) -> Axis {
        match self {
            Self::X => Axis::X,
            Self::Y => Axis::Y,
            Self::Z => Axis::Z,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Wrap {
    Cache,
    Upscale([i32; 3], [u8; 3]),
}

const fn upscale_mode_code(mode: UpscaleMode) -> u8 {
    match mode {
        UpscaleMode::NearestNeighbor => 0,
        UpscaleMode::InterpolateLinear => 1,
        UpscaleMode::InterpolateCosine => 2,
        UpscaleMode::InterpolateCubic => 3,
        UpscaleMode::BSplineCubic => 4,
    }
}

const fn upscale_mode(code: u8) -> UpscaleMode {
    match code {
        0 => UpscaleMode::NearestNeighbor,
        1 => UpscaleMode::InterpolateLinear,
        2 => UpscaleMode::InterpolateCosine,
        3 => UpscaleMode::InterpolateCubic,
        _ => UpscaleMode::BSplineCubic,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Spline {
    Fixed(F32),
    Standard {
        coordinate: Box<Df>,
        locations: Vec<F32>,
        values: Vec<Self>,
        derivatives: Vec<F32>,
    },
}

/// One density function, after reference resolution. Mirrors the code generator's
/// `DensityFunctionRepr` (structurally equal nodes share one stack slot).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Df {
    Beardifier,
    BlendAlpha,
    BlendOffset,
    BlendDensity(Box<Self>),
    FindTopSurface {
        density: Box<Self>,
        upper_bound: Box<Self>,
        lower_bound: i32,
        cell_height: i32,
    },
    EndIslands,
    Noise {
        noise: String,
        xz_scale: F64,
        y_scale: F64,
    },
    ShiftA(String),
    ShiftB(String),
    ShiftedNoise {
        shift_x: Box<Self>,
        shift_y: Box<Self>,
        shift_z: Box<Self>,
        noise: String,
        xz_scale: F64,
        y_scale: F64,
    },
    OldBlendedNoise {
        xz_scale: F64,
        y_scale: F64,
        xz_factor: F64,
        y_factor: F64,
        smear_scale_multiplier: F64,
    },
    IntervalSelect {
        input: Box<Self>,
        thresholds: Vec<F32>,
        functions: Vec<Self>,
    },
    Wrapper {
        input: Box<Self>,
        wrapper: Wrap,
    },
    Constant(F32),
    Gradient {
        axis: Ax,
        tiling: u8,
        from_coordinate: i32,
        to_coordinate: i32,
        from_value: F32,
        to_value: F32,
    },
    DistanceToPoint {
        point: [i32; 3],
        metric: u8,
    },
    Lerp {
        alpha: Box<Self>,
        first: Box<Self>,
        second: Box<Self>,
    },
    DomainWarp {
        input: Box<Self>,
        offset_x: Box<Self>,
        offset_y: Box<Self>,
        offset_z: Box<Self>,
    },
    Rounding {
        input: Box<Self>,
        multiple: Box<Self>,
        operation: u8,
    },
    Slice {
        axis: Ax,
        coordinate: i32,
        input: Box<Self>,
    },
    Binary {
        argument1: Box<Self>,
        argument2: Box<Self>,
        operation: u8,
    },
    Linear {
        input: Box<Self>,
        operation: u8,
        argument: F32,
    },
    Unary {
        input: Box<Self>,
        operation: u8,
    },
    Clamp {
        input: Box<Self>,
        min: F32,
        max: F32,
    },
    RangeChoice {
        input: Box<Self>,
        when_in_range: Box<Self>,
        when_out_of_range: Box<Self>,
        min_inclusive: F32,
        max_exclusive: F32,
    },
    Spline(Spline),
}

const BINARY_OPERATIONS: [(&str, BinaryOperation); 7] = [
    ("add", BinaryOperation::Add),
    ("mul", BinaryOperation::Mul),
    ("min", BinaryOperation::Min),
    ("max", BinaryOperation::Max),
    ("sub", BinaryOperation::Sub),
    ("div", BinaryOperation::Div),
    ("pow", BinaryOperation::Pow),
];

const UNARY_OPERATIONS: [(&str, UnaryOperation); 11] = [
    ("abs", UnaryOperation::Abs),
    ("square", UnaryOperation::Square),
    ("cube", UnaryOperation::Cube),
    ("half_negative", UnaryOperation::HalfNegative),
    ("quarter_negative", UnaryOperation::QuarterNegative),
    ("squeeze", UnaryOperation::Squeeze),
    ("reciprocal", UnaryOperation::Invert),
    ("negate", UnaryOperation::Negate),
    ("sqrt", UnaryOperation::Sqrt),
    ("log", UnaryOperation::Log),
    ("sign", UnaryOperation::Sign),
];

const ROUNDING_OPERATIONS: [(&str, RoundingOperation); 4] = [
    ("floor", RoundingOperation::Floor),
    ("round", RoundingOperation::Round),
    ("ceil", RoundingOperation::Ceil),
    ("truncate", RoundingOperation::Truncate),
];

const TILINGS: [(&str, Tiling); 3] = [
    ("clamp_to_edge", Tiling::ClampToEdge),
    ("repeat", Tiling::Repeat),
    ("mirrored_repeat", Tiling::MirroredRepeat),
];

const METRICS: [(&str, DistanceMetric); 4] = [
    ("euclidean", DistanceMetric::Euclidean),
    ("euclidean_squared", DistanceMetric::EuclideanSquared),
    ("manhattan", DistanceMetric::Manhattan),
    ("chebyshev", DistanceMetric::Chebyshev),
];

fn code_of<T>(table: &[(&str, T)], name: &str) -> Option<u8> {
    table.iter().position(|(n, _)| *n == name).map(|i| i as u8)
}

/// Vanilla `VerticalAnchor.Context`: the noise settings' height, for gradients with anchors.
#[derive(Clone, Copy, Debug)]
pub struct AnchorContext {
    pub min_y: i32,
    pub height: i32,
    pub sea_level: i32,
}

/// Adds the `minecraft` namespace to a bare path, like `Identifier.parse`.
#[must_use]
pub fn full_id(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}

/// Resolves density function JSON into `Df` trees, following references.
pub struct Parser<'a> {
    data: &'a WorldgenData,
    anchors: AnchorContext,
    /// References being resolved, to report cycles instead of overflowing the stack.
    resolving: Vec<String>,
}

type Result<T> = std::result::Result<T, String>;

fn field<'v>(object: &'v serde_json::Map<String, Value>, name: &str) -> Result<&'v Value> {
    object
        .get(name)
        .ok_or_else(|| format!("missing field \"{name}\""))
}

fn number(value: &Value, name: &str) -> Result<f64> {
    value
        .as_f64()
        .ok_or_else(|| format!("\"{name}\" is not a number"))
}

fn number_field(object: &serde_json::Map<String, Value>, name: &str) -> Result<f64> {
    number(field(object, name)?, name)
}

fn int_field(object: &serde_json::Map<String, Value>, name: &str) -> Result<i32> {
    let value = field(object, name)?;
    value
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| format!("\"{name}\" is not an integer"))
}

fn string_field<'v>(object: &'v serde_json::Map<String, Value>, name: &str) -> Result<&'v str> {
    field(object, name)?
        .as_str()
        .ok_or_else(|| format!("\"{name}\" is not a string"))
}

/// Vanilla `DensityFunctions.NOISE_VALUE_CODEC`.
fn noise_value(value: f64, name: &str) -> Result<F32> {
    if (-1_000_000.0..=1_000_000.0).contains(&value) {
        Ok(F32(value as f32))
    } else {
        Err(format!("\"{name}\" {value} is outside [-1000000, 1000000]"))
    }
}

fn noise_value_field(object: &serde_json::Map<String, Value>, name: &str) -> Result<F32> {
    noise_value(number_field(object, name)?, name)
}

fn parse_axis(name: &str) -> Result<Ax> {
    match name {
        "x" => Ok(Ax::X),
        "y" => Ok(Ax::Y),
        "z" => Ok(Ax::Z),
        other => Err(format!("unknown axis \"{other}\"")),
    }
}

/// A noise reference (`Holder<NormalNoise>`). Vanilla throws when sampling an inline noise
/// (`RandomState` needs its registry key), so only references are accepted.
fn noise_reference(object: &serde_json::Map<String, Value>) -> Result<String> {
    match field(object, "noise")? {
        Value::String(id) => Ok(full_id(id)),
        _ => Err("inline noise parameters are not supported (vanilla needs a noise id)".into()),
    }
}

impl<'a> Parser<'a> {
    #[must_use]
    pub const fn new(data: &'a WorldgenData, anchors: AnchorContext) -> Self {
        Self {
            data,
            anchors,
            resolving: Vec::new(),
        }
    }

    fn parse(&mut self, value: &Value) -> Result<Df> {
        match value {
            Value::Number(n) => {
                noise_value(n.as_f64().unwrap_or(0.0), "constant").map(Df::Constant)
            }
            Value::String(id) => {
                let id = full_id(id);
                if self.resolving.contains(&id) {
                    return Err(format!("density function {id} references itself"));
                }
                let target = self
                    .data
                    .density_function(&id)
                    .ok_or_else(|| format!("unknown density function {id}"))?;
                self.resolving.push(id.clone());
                let result = self.parse(target).map_err(|err| format!("{id}: {err}"));
                self.resolving.pop();
                result
            }
            Value::Object(object) => self.parse_object(object),
            _ => Err(format!("unsupported density function JSON {value}")),
        }
    }

    fn parse_box(
        &mut self,
        object: &serde_json::Map<String, Value>,
        name: &str,
    ) -> Result<Box<Df>> {
        let value = field(object, name)?;
        self.parse(value)
            .map(Box::new)
            .map_err(|err| format!("{name}: {err}"))
    }

    fn parse_optional(
        &mut self,
        object: &serde_json::Map<String, Value>,
        name: &str,
        default: f32,
    ) -> Result<Box<Df>> {
        if object.contains_key(name) {
            self.parse_box(object, name)
        } else {
            Ok(Box::new(Df::Constant(F32(default))))
        }
    }

    /// Vanilla `GradientFunction.Coordinate`: an integer or a `VerticalAnchor`.
    fn coordinate(&self, object: &serde_json::Map<String, Value>, name: &str) -> Result<i32> {
        let value = field(object, name)?;
        if let Some(v) = value.as_i64() {
            return i32::try_from(v).map_err(|_| format!("\"{name}\" is out of range"));
        }
        let anchor = value
            .as_object()
            .filter(|anchor| anchor.len() == 1)
            .ok_or_else(|| format!("\"{name}\" is not an integer or a vertical anchor"))?;
        let (kind, offset) = anchor.iter().next().unwrap_or_else(|| unreachable!());
        let offset = offset
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| format!("\"{name}\" anchor offset is not an integer"))?;
        let context = self.anchors;
        match kind.as_str() {
            "absolute" => Ok(offset),
            "above_bottom" => Ok(context.min_y + offset),
            "below_top" => Ok(context.min_y + context.height - 1 - offset),
            "relative_to_sea_level" => Ok(context.sea_level + offset),
            other => Err(format!("unknown vertical anchor \"{other}\"")),
        }
    }

    #[expect(clippy::too_many_lines)]
    fn parse_object(&mut self, object: &serde_json::Map<String, Value>) -> Result<Df> {
        let kind = string_field(object, "type")?;
        let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
        Ok(match kind {
            "constant" => Df::Constant(noise_value_field(object, "value")?),
            "blend_alpha" => Df::BlendAlpha,
            "blend_offset" => Df::BlendOffset,
            "beardifier" => Df::Beardifier,
            "end_outer_islands" => Df::EndIslands,
            "noise" => {
                let noise = noise_reference(object)?;
                let xz_scale = F64(number_field(object, "xz_scale")?);
                let y_scale = F64(number_field(object, "y_scale")?);
                if ["shift_x", "shift_y", "shift_z"]
                    .iter()
                    .any(|key| object.contains_key(*key))
                {
                    Df::ShiftedNoise {
                        shift_x: self.parse_optional(object, "shift_x", 0.0)?,
                        shift_y: self.parse_optional(object, "shift_y", 0.0)?,
                        shift_z: self.parse_optional(object, "shift_z", 0.0)?,
                        noise,
                        xz_scale,
                        y_scale,
                    }
                } else {
                    Df::Noise {
                        noise,
                        xz_scale,
                        y_scale,
                    }
                }
            }
            "shift_a" => Df::ShiftA(noise_reference(object)?),
            "shift_b" => Df::ShiftB(noise_reference(object)?),
            // Vanilla `ShiftNoiseFunction.Shift` compiles to `ConstMulSampler(NoiseFunction(0.25,
            // 0.25), 4)`.
            "shift" => Df::Linear {
                input: Box::new(Df::Noise {
                    noise: noise_reference(object)?,
                    xz_scale: F64(0.25),
                    y_scale: F64(0.25),
                }),
                operation: 1,
                argument: F32(4.0),
            },
            "distance_to_point" => {
                let point = field(object, "point")?
                    .as_array()
                    .filter(|p| p.len() == 3)
                    .ok_or("\"point\" is not three integers")?;
                let mut coordinates = [0; 3];
                for (slot, value) in coordinates.iter_mut().zip(point) {
                    *slot = value
                        .as_i64()
                        .and_then(|v| i32::try_from(v).ok())
                        .ok_or("\"point\" is not three integers")?;
                }
                let metric = string_field(object, "metric")?;
                Df::DistanceToPoint {
                    point: coordinates,
                    metric: code_of(&METRICS, metric)
                        .ok_or_else(|| format!("unknown distance metric \"{metric}\""))?,
                }
            }
            "gradient" => {
                let axis = parse_axis(string_field(object, "axis")?)?;
                let tiling = match object.get("tiling") {
                    None => 0,
                    Some(tiling) => {
                        let name = tiling.as_str().ok_or("\"tiling\" is not a string")?;
                        code_of(&TILINGS, name)
                            .ok_or_else(|| format!("unknown tiling \"{name}\""))?
                    }
                };
                let is_absolute = |name: &str| object.get(name).is_some_and(Value::is_i64);
                if axis != Ax::Y
                    && !(is_absolute("from_coordinate") && is_absolute("to_coordinate"))
                {
                    return Err(format!("cannot use vertical anchor for {axis:?} axis"));
                }
                let from_coordinate = self.coordinate(object, "from_coordinate")?;
                let to_coordinate = self.coordinate(object, "to_coordinate")?;
                if from_coordinate == to_coordinate {
                    return Err("from_coordinate cannot be equal to to_coordinate".into());
                }
                Df::Gradient {
                    axis,
                    tiling,
                    from_coordinate,
                    to_coordinate,
                    from_value: noise_value_field(object, "from_value")?,
                    to_value: noise_value_field(object, "to_value")?,
                }
            }
            "lerp" => Df::Lerp {
                alpha: self.parse_box(object, "alpha")?,
                first: self.parse_box(object, "first")?,
                second: self.parse_box(object, "second")?,
            },
            "pow" => Df::Binary {
                argument1: self.parse_box(object, "base")?,
                argument2: self.parse_box(object, "exponent")?,
                operation: code_of(&BINARY_OPERATIONS, "pow").unwrap_or(6),
            },
            "add" | "mul" | "min" | "max" | "sub" | "div" => {
                let argument1 = self.parse_box(object, "left")?;
                let argument2 = self.parse_box(object, "right")?;
                if matches!(kind, "add" | "mul") {
                    let operation = u8::from(kind == "mul");
                    if let Df::Constant(argument) = *argument1 {
                        return Ok(Df::Linear {
                            input: argument2,
                            operation,
                            argument,
                        });
                    }
                    if let Df::Constant(argument) = *argument2 {
                        return Ok(Df::Linear {
                            input: argument1,
                            operation,
                            argument,
                        });
                    }
                }
                Df::Binary {
                    argument1,
                    argument2,
                    operation: code_of(&BINARY_OPERATIONS, kind).unwrap_or(0),
                }
            }
            "floor" | "round" | "ceil" | "truncate" => Df::Rounding {
                input: self.parse_box(object, "input")?,
                multiple: self.parse_optional(object, "multiple", 1.0)?,
                operation: code_of(&ROUNDING_OPERATIONS, kind).unwrap_or(0),
            },
            "abs" | "square" | "cube" | "half_negative" | "quarter_negative" | "squeeze"
            | "reciprocal" | "negate" | "sqrt" | "log" | "sign" => Df::Unary {
                input: self.parse_box(object, "input")?,
                operation: code_of(&UNARY_OPERATIONS, kind).unwrap_or(0),
            },
            "clamp" => {
                let min = noise_value_field(object, "min")?;
                let max = noise_value_field(object, "max")?;
                if max.0 < min.0 {
                    return Err(format!(
                        "min ({}) must be less than or equal to max ({})",
                        min.0, max.0
                    ));
                }
                Df::Clamp {
                    input: self.parse_box(object, "input")?,
                    min,
                    max,
                }
            }
            "range_choice" => Df::RangeChoice {
                input: self.parse_box(object, "input")?,
                when_in_range: self.parse_box(object, "when_in_range")?,
                when_out_of_range: self.parse_box(object, "when_out_of_range")?,
                min_inclusive: noise_value_field(object, "min_inclusive")?,
                max_exclusive: noise_value_field(object, "max_exclusive")?,
            },
            "interval_select" => {
                let input = self.parse_box(object, "input")?;
                let thresholds = field(object, "thresholds")?
                    .as_array()
                    .ok_or("\"thresholds\" is not a list")?
                    .iter()
                    .map(|t| noise_value(number(t, "thresholds")?, "thresholds"))
                    .collect::<Result<Vec<_>>>()?;
                let functions = field(object, "functions")?
                    .as_array()
                    .ok_or("\"functions\" is not a list")?
                    .iter()
                    .map(|f| self.parse(f))
                    .collect::<Result<Vec<_>>>()?;
                if functions.len() < 2 {
                    return Err("\"functions\" needs at least 2 entries".into());
                }
                if thresholds.len() + 1 != functions.len() {
                    return Err(format!(
                        "{} thresholds need {} functions, got {}",
                        thresholds.len(),
                        thresholds.len() + 1,
                        functions.len()
                    ));
                }
                if thresholds.windows(2).any(|w| w[0].0 >= w[1].0) {
                    return Err("thresholds must be strictly increasing".into());
                }
                Df::IntervalSelect {
                    input,
                    thresholds,
                    functions,
                }
            }
            "spline" => Df::Spline(self.parse_spline(field(object, "spline")?)?),
            "cache" => Df::Wrapper {
                input: self.parse_box(object, "input")?,
                wrapper: Wrap::Cache,
            },
            "blend_density" => Df::BlendDensity(self.parse_box(object, "input")?),
            "upscale" => {
                let mut cell_size = [0; 3];
                let mut modes = [0; 3];
                for (i, name) in ["x", "y", "z"].iter().enumerate() {
                    let axis = field(object, name)?
                        .as_object()
                        .ok_or_else(|| format!("\"{name}\" is not an object"))?;
                    let size = int_field(axis, "cell_size")?;
                    if !(1..=64).contains(&size) {
                        return Err(format!("upscale cell_size {size} is outside [1, 64]"));
                    }
                    let mode = string_field(axis, "mode")?;
                    let mode = match mode {
                        "nearest_neighbor" => UpscaleMode::NearestNeighbor,
                        "interpolate_linear" => UpscaleMode::InterpolateLinear,
                        "interpolate_cosine" => UpscaleMode::InterpolateCosine,
                        "interpolate_cubic" => UpscaleMode::InterpolateCubic,
                        "b_spline_cubic" => UpscaleMode::BSplineCubic,
                        other => return Err(format!("unknown upscale mode \"{other}\"")),
                    };
                    cell_size[i] = size;
                    modes[i] = upscale_mode_code(mode);
                }
                Df::Wrapper {
                    input: self.parse_box(object, "input")?,
                    wrapper: Wrap::Upscale(cell_size, modes),
                }
            }
            "slice" => Df::Slice {
                axis: parse_axis(string_field(object, "axis")?)?,
                coordinate: int_field(object, "coordinate")?,
                input: self.parse_box(object, "input")?,
            },
            "find_top_surface" => {
                let cell_height = int_field(object, "cell_height")?;
                if cell_height <= 0 {
                    return Err("\"cell_height\" must be positive".into());
                }
                Df::FindTopSurface {
                    density: self.parse_box(object, "density")?,
                    upper_bound: self.parse_box(object, "upper_bound")?,
                    lower_bound: int_field(object, "lower_bound")?,
                    cell_height,
                }
            }
            "old_blended_noise" => Df::OldBlendedNoise {
                xz_scale: F64(number_field(object, "xz_scale")?),
                y_scale: F64(number_field(object, "y_scale")?),
                xz_factor: F64(number_field(object, "xz_factor")?),
                y_factor: F64(number_field(object, "y_factor")?),
                smear_scale_multiplier: F64(number_field(object, "smear_scale_multiplier")?),
            },
            "domain_warp" => {
                let input = self.parse_box(object, "input")?;
                let offset_x = self.parse_optional(object, "offset_x", 0.0)?;
                let offset_y = self.parse_optional(object, "offset_y", 0.0)?;
                let offset_z = self.parse_optional(object, "offset_z", 0.0)?;
                // `DomainWarpFunction.validate`: `DensityFunctions.zero()` is the constant 0.
                let is_zero = |f: &Df| matches!(f, Df::Constant(F32(value)) if *value == 0.0);
                if is_zero(&offset_x) && is_zero(&offset_y) && is_zero(&offset_z) {
                    return Err(
                        "At least one of offset_x, offset_y, or offset_z must be specified".into(),
                    );
                }
                Df::DomainWarp {
                    input,
                    offset_x,
                    offset_y,
                    offset_z,
                }
            }
            other => return Err(format!("unknown density function type \"{other}\"")),
        })
    }

    /// Vanilla `CubicSpline.codec`: a constant or `{coordinate, points}`.
    fn parse_spline(&mut self, value: &Value) -> Result<Spline> {
        if let Some(constant) = value.as_f64() {
            return Ok(Spline::Fixed(F32(constant as f32)));
        }
        let object = value
            .as_object()
            .ok_or("spline is not a number or an object")?;
        let coordinate = self.parse_box(object, "coordinate")?;
        let points = field(object, "points")?
            .as_array()
            .filter(|points| !points.is_empty())
            .ok_or("spline \"points\" is not a non-empty list")?;
        let mut locations = Vec::with_capacity(points.len());
        let mut values = Vec::with_capacity(points.len());
        let mut derivatives = Vec::with_capacity(points.len());
        for point in points {
            let point = point.as_object().ok_or("spline point is not an object")?;
            locations.push(F32(number_field(point, "location")? as f32));
            values.push(self.parse_spline(field(point, "value")?)?);
            derivatives.push(F32(number_field(point, "derivative")? as f32));
        }
        Ok(Spline::Standard {
            coordinate,
            locations,
            values,
            derivatives,
        })
    }
}

impl Spline {
    fn for_each_function(&mut self, f: &mut dyn FnMut(&mut Df)) {
        if let Self::Standard {
            coordinate, values, ..
        } = self
        {
            f(coordinate);
            for value in values {
                value.for_each_function(f);
            }
        }
    }

    fn domain_axes(&self) -> u8 {
        match self {
            Self::Fixed(_) => 0,
            Self::Standard {
                coordinate, values, ..
            } => values.iter().fold(coordinate.domain_axes(), |axes, value| {
                axes | value.domain_axes()
            }),
        }
    }
}

const fn noise_domain_axes(xz_scale: f64, y_scale: f64) -> u8 {
    let mut axes = AXES_ALL;
    if y_scale == 0.0 {
        axes &= !AXIS_Y;
    }
    if xz_scale == 0.0 {
        axes &= !AXES_XZ;
    }
    axes
}

impl Df {
    fn domain_axes(&self) -> u8 {
        match self {
            Self::Constant(_) => 0,
            Self::BlendAlpha
            | Self::BlendOffset
            | Self::EndIslands
            | Self::ShiftA(_)
            | Self::ShiftB(_) => AXES_XZ,
            Self::Beardifier | Self::OldBlendedNoise { .. } | Self::DistanceToPoint { .. } => {
                AXES_ALL
            }
            Self::Gradient { axis, .. } => axis.bit(),
            Self::Noise {
                xz_scale, y_scale, ..
            } => noise_domain_axes(xz_scale.0, y_scale.0),
            Self::ShiftedNoise {
                shift_x,
                shift_y,
                shift_z,
                xz_scale,
                y_scale,
                ..
            } => {
                noise_domain_axes(xz_scale.0, y_scale.0)
                    | shift_x.domain_axes()
                    | shift_y.domain_axes()
                    | shift_z.domain_axes()
            }
            Self::BlendDensity(input)
            | Self::Wrapper { input, .. }
            | Self::Linear { input, .. }
            | Self::Unary { input, .. }
            | Self::Clamp { input, .. } => input.domain_axes(),
            Self::Slice { axis, input, .. } => input.domain_axes() & !axis.bit(),
            Self::FindTopSurface {
                density,
                upper_bound,
                ..
            } => (density.domain_axes() | upper_bound.domain_axes()) & !AXIS_Y,
            Self::IntervalSelect {
                input, functions, ..
            } => functions
                .iter()
                .fold(input.domain_axes(), |axes, f| axes | f.domain_axes()),
            Self::Lerp {
                alpha,
                first,
                second,
            } => alpha.domain_axes() | first.domain_axes() | second.domain_axes(),
            Self::DomainWarp {
                input,
                offset_x,
                offset_y,
                offset_z,
            } => {
                input.domain_axes()
                    | offset_x.domain_axes()
                    | offset_y.domain_axes()
                    | offset_z.domain_axes()
            }
            Self::Rounding {
                input, multiple, ..
            } => input.domain_axes() | multiple.domain_axes(),
            Self::Binary {
                argument1,
                argument2,
                ..
            } => argument1.domain_axes() | argument2.domain_axes(),
            Self::RangeChoice {
                input,
                when_in_range,
                when_out_of_range,
                ..
            } => {
                input.domain_axes() | when_in_range.domain_axes() | when_out_of_range.domain_axes()
            }
            Self::Spline(spline) => spline.domain_axes(),
        }
    }

    fn for_each_child(&mut self, f: &mut dyn FnMut(&mut Self)) {
        match self {
            Self::Beardifier
            | Self::BlendAlpha
            | Self::BlendOffset
            | Self::EndIslands
            | Self::Noise { .. }
            | Self::ShiftA(_)
            | Self::ShiftB(_)
            | Self::OldBlendedNoise { .. }
            | Self::Constant(_)
            | Self::Gradient { .. }
            | Self::DistanceToPoint { .. } => {}
            Self::BlendDensity(input)
            | Self::Wrapper { input, .. }
            | Self::Linear { input, .. }
            | Self::Unary { input, .. }
            | Self::Clamp { input, .. }
            | Self::Slice { input, .. } => f(input),
            Self::FindTopSurface {
                density,
                upper_bound,
                ..
            } => {
                f(density);
                f(upper_bound);
            }
            Self::ShiftedNoise {
                shift_x,
                shift_y,
                shift_z,
                ..
            } => {
                f(shift_x);
                f(shift_y);
                f(shift_z);
            }
            Self::IntervalSelect {
                input, functions, ..
            } => {
                f(input);
                for function in functions {
                    f(function);
                }
            }
            Self::Lerp {
                alpha,
                first,
                second,
            } => {
                f(alpha);
                f(first);
                f(second);
            }
            Self::DomainWarp {
                input,
                offset_x,
                offset_y,
                offset_z,
            } => {
                f(input);
                f(offset_x);
                f(offset_y);
                f(offset_z);
            }
            Self::Rounding {
                input, multiple, ..
            } => {
                f(input);
                f(multiple);
            }
            Self::Binary {
                argument1,
                argument2,
                ..
            } => {
                f(argument1);
                f(argument2);
            }
            Self::RangeChoice {
                input,
                when_in_range,
                when_out_of_range,
                ..
            } => {
                f(input);
                f(when_in_range);
                f(when_out_of_range);
            }
            Self::Spline(spline) => spline.for_each_function(f),
        }
    }

    fn existing_removed_axes(&self) -> u8 {
        let mut axes = 0;
        let mut function = self;
        while let Self::Slice { axis, input, .. } = function {
            axes |= axis.bit();
            function = input;
        }
        axes
    }

    fn remove_axes(&mut self, axes: u8) {
        let filtered = axes & !self.existing_removed_axes();
        for (bit, axis) in [(AXIS_X, Ax::X), (AXIS_Z, Ax::Z), (AXIS_Y, Ax::Y)] {
            if filtered & bit != 0 {
                let input = std::mem::replace(self, Self::Constant(F32(0.0)));
                *self = Self::Slice {
                    axis,
                    coordinate: 0,
                    input: Box::new(input),
                };
            }
        }
    }

    /// Wraps inputs that ignore an axis their parent varies on in a `Slice`, so caches see the
    /// smaller domain (the code generator's `slice_uniform_axes`).
    fn slice_uniform_axes(&mut self, parent_axes: u8) {
        if matches!(self, Self::Constant(_) | Self::Gradient { .. }) {
            return;
        }
        let axes = self.domain_axes();
        if let Self::FindTopSurface {
            density,
            upper_bound,
            ..
        } = self
        {
            density.slice_uniform_axes(axes | AXIS_Y);
            upper_bound.slice_uniform_axes(axes);
        } else {
            self.for_each_child(&mut |child| child.slice_uniform_axes(axes));
        }
        if parent_axes != axes {
            self.remove_axes(parent_axes & !axes);
        }
    }

    /// Folds constant subtrees (the code generator's `optimize`).
    #[expect(clippy::too_many_lines)]
    fn optimize(&mut self) {
        match self {
            Self::BlendDensity(input) | Self::Slice { input, .. } | Self::Wrapper { input, .. } => {
                input.optimize();
            }
            Self::FindTopSurface {
                density,
                upper_bound,
                ..
            } => {
                density.optimize();
                upper_bound.optimize();
            }
            Self::ShiftedNoise {
                shift_x,
                shift_y,
                shift_z,
                ..
            } => {
                shift_x.optimize();
                shift_y.optimize();
                shift_z.optimize();
            }
            Self::IntervalSelect {
                input, functions, ..
            } => {
                input.optimize();
                for function in functions {
                    function.optimize();
                }
            }
            Self::Lerp {
                alpha,
                first,
                second,
            } => {
                alpha.optimize();
                first.optimize();
                second.optimize();
            }
            Self::DomainWarp {
                input,
                offset_x,
                offset_y,
                offset_z,
            } => {
                input.optimize();
                offset_x.optimize();
                offset_y.optimize();
                offset_z.optimize();
            }
            Self::Rounding {
                input, multiple, ..
            } => {
                input.optimize();
                multiple.optimize();
            }
            Self::RangeChoice {
                input,
                when_in_range,
                when_out_of_range,
                ..
            } => {
                input.optimize();
                when_in_range.optimize();
                when_out_of_range.optimize();
            }
            Self::Linear {
                input,
                operation,
                argument,
            } => {
                input.optimize();
                if let Self::Constant(value) = **input {
                    let folded = if *operation == 0 {
                        value.0 + argument.0
                    } else {
                        value.0 * argument.0
                    };
                    *self = Self::Constant(F32(folded));
                }
            }
            Self::Binary {
                argument1,
                argument2,
                operation,
            } => {
                argument1.optimize();
                argument2.optimize();
                if let (Self::Constant(a), Self::Constant(b)) = (&**argument1, &**argument2) {
                    let (a, b) = (a.0, b.0);
                    let folded = match BINARY_OPERATIONS[*operation as usize].1 {
                        BinaryOperation::Add => a + b,
                        BinaryOperation::Mul => a * b,
                        BinaryOperation::Min => a.min(b),
                        BinaryOperation::Max => a.max(b),
                        BinaryOperation::Sub => a - b,
                        BinaryOperation::Div => {
                            if b == 0.0 {
                                0.0
                            } else {
                                a / b
                            }
                        }
                        BinaryOperation::Pow => a.powf(b),
                    };
                    *self = Self::Constant(F32(folded));
                }
            }
            Self::Unary { input, operation } => {
                input.optimize();
                if let Self::Constant(value) = **input {
                    let data = UnaryData {
                        operation: UNARY_OPERATIONS[*operation as usize].1,
                    };
                    *self = Self::Constant(F32(data.apply_density(value.0)));
                }
            }
            Self::Clamp { input, min, max } => {
                input.optimize();
                if let Self::Constant(value) = **input {
                    *self = Self::Constant(F32(value.0.clamp(min.0, max.0)));
                }
            }
            _ => {}
        }
    }

    /// The first `upscale` in a depth-first walk: vanilla 26.4 sets the terrain cell size there.
    fn first_upscale(&self) -> Option<[i32; 3]> {
        if let Self::Wrapper {
            wrapper: Wrap::Upscale(cell_size, _),
            ..
        } = self
        {
            return Some(*cell_size);
        }
        let mut found = None;
        // `for_each_child` takes `&mut`; walk a copy (startup only).
        let mut copy = self.clone();
        copy.for_each_child(&mut |child| {
            if found.is_none() {
                found = child.first_upscale();
            }
        });
        found
    }
}

/// Builds one component stack, sharing slots between equal nodes.
struct StackBuilder<'n> {
    stack: Vec<BaseNoiseFunctionComponent>,
    index: HashMap<Df, usize>,
    noises: &'n mut NoiseResolver,
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

impl<'n> StackBuilder<'n> {
    fn new(noises: &'n mut NoiseResolver) -> Self {
        Self {
            stack: Vec::new(),
            index: HashMap::new(),
            noises,
        }
    }

    fn noise(&mut self, id: &str) -> Result<DoublePerlinNoiseParameters> {
        self.noises.resolve(id)
    }

    fn push(&mut self, function: &Df) -> Result<usize> {
        if let Some(index) = self.index.get(function) {
            return Ok(*index);
        }
        let component = self.component(function)?;
        self.stack.push(component);
        let index = self.stack.len() - 1;
        self.index.insert(function.clone(), index);
        Ok(index)
    }

    fn spline(&mut self, spline: &Spline) -> Result<&'static SplineRepr> {
        Ok(leak(match spline {
            Spline::Fixed(value) => SplineRepr::Fixed { value: value.0 },
            Spline::Standard {
                coordinate,
                locations,
                values,
                derivatives,
            } => {
                let location_function_index = self.push(coordinate)?;
                let mut points = Vec::with_capacity(values.len());
                for ((location, value), derivative) in locations.iter().zip(values).zip(derivatives)
                {
                    points.push(SplinePoint {
                        location: location.0,
                        value: self.spline(value)?,
                        derivative: derivative.0,
                    });
                }
                SplineRepr::Standard {
                    location_function_index,
                    points: Box::leak(points.into_boxed_slice()),
                }
            }
        }))
    }

    #[expect(clippy::too_many_lines)]
    fn component(&mut self, function: &Df) -> Result<BaseNoiseFunctionComponent> {
        Ok(match function {
            Df::Spline(spline) => BaseNoiseFunctionComponent::Spline {
                spline: self.spline(spline)?,
            },
            Df::FindTopSurface {
                density,
                upper_bound,
                lower_bound,
                cell_height,
            } => BaseNoiseFunctionComponent::FindTopSurface {
                density_index: self.push(density)?,
                upper_bound_index: self.push(upper_bound)?,
                data: leak(FindTopSurfaceData {
                    lower_bound: *lower_bound,
                    cell_height: *cell_height,
                }),
            },
            Df::EndIslands => BaseNoiseFunctionComponent::EndIslands,
            Df::Noise {
                noise,
                xz_scale,
                y_scale,
            } => BaseNoiseFunctionComponent::Noise {
                data: leak(NoiseData {
                    noise_id: self.noise(noise)?,
                    xz_scale: xz_scale.0,
                    y_scale: y_scale.0,
                }),
            },
            Df::ShiftA(noise) => BaseNoiseFunctionComponent::ShiftA {
                noise_id: self.noise(noise)?,
            },
            Df::ShiftB(noise) => BaseNoiseFunctionComponent::ShiftB {
                noise_id: self.noise(noise)?,
            },
            Df::BlendDensity(input) => BaseNoiseFunctionComponent::BlendDensity {
                input_index: self.push(input)?,
            },
            Df::BlendAlpha => BaseNoiseFunctionComponent::BlendAlpha,
            Df::BlendOffset => BaseNoiseFunctionComponent::BlendOffset,
            Df::Beardifier => BaseNoiseFunctionComponent::Beardifier,
            Df::ShiftedNoise {
                shift_x,
                shift_y,
                shift_z,
                noise,
                xz_scale,
                y_scale,
            } => {
                let shift_x_index = self.push(shift_x)?;
                let shift_y_index = self.push(shift_y)?;
                let shift_z_index = self.push(shift_z)?;
                BaseNoiseFunctionComponent::ShiftedNoise {
                    shift_x_index,
                    shift_y_index,
                    shift_z_index,
                    data: leak(ShiftedNoiseData {
                        xz_scale: xz_scale.0,
                        y_scale: y_scale.0,
                        noise_id: self.noise(noise)?,
                    }),
                }
            }
            Df::RangeChoice {
                input,
                when_in_range,
                when_out_of_range,
                min_inclusive,
                max_exclusive,
            } => BaseNoiseFunctionComponent::RangeChoice {
                input_index: self.push(input)?,
                when_in_range_index: self.push(when_in_range)?,
                when_out_range_index: self.push(when_out_of_range)?,
                data: leak(RangeChoiceData {
                    min_inclusive: min_inclusive.0,
                    max_exclusive: max_exclusive.0,
                }),
            },
            Df::Binary {
                argument1,
                argument2,
                operation,
            } => BaseNoiseFunctionComponent::Binary {
                argument1_index: self.push(argument1)?,
                argument2_index: self.push(argument2)?,
                data: leak(BinaryData {
                    operation: BINARY_OPERATIONS[*operation as usize].1,
                }),
            },
            Df::Gradient {
                axis,
                tiling,
                from_coordinate,
                to_coordinate,
                from_value,
                to_value,
            } => BaseNoiseFunctionComponent::Gradient {
                data: leak(GradientData {
                    axis: axis.data(),
                    tiling: TILINGS[*tiling as usize].1,
                    from_coordinate: *from_coordinate,
                    to_coordinate: *to_coordinate,
                    from_value: from_value.0,
                    to_value: to_value.0,
                }),
            },
            Df::DistanceToPoint { point, metric } => BaseNoiseFunctionComponent::DistanceToPoint {
                data: leak(DistanceToPointData {
                    point: *point,
                    metric: METRICS[*metric as usize].1,
                }),
            },
            Df::DomainWarp {
                input,
                offset_x,
                offset_y,
                offset_z,
            } => BaseNoiseFunctionComponent::DomainWarp {
                input_index: self.push(input)?,
                offset_x_index: self.push(offset_x)?,
                offset_y_index: self.push(offset_y)?,
                offset_z_index: self.push(offset_z)?,
                flat_xz: input.domain_axes() & AXIS_Y == 0,
            },
            Df::Lerp {
                alpha,
                first,
                second,
            } => BaseNoiseFunctionComponent::Lerp {
                alpha_index: self.push(alpha)?,
                first_index: self.push(first)?,
                second_index: self.push(second)?,
            },
            Df::Rounding {
                input,
                multiple,
                operation,
            } => BaseNoiseFunctionComponent::Rounding {
                input_index: self.push(input)?,
                multiple_index: self.push(multiple)?,
                data: leak(RoundingData {
                    operation: ROUNDING_OPERATIONS[*operation as usize].1,
                }),
            },
            Df::Slice {
                axis,
                coordinate,
                input,
            } => BaseNoiseFunctionComponent::Slice {
                input_index: self.push(input)?,
                axis: axis.data(),
                coordinate: *coordinate,
            },
            Df::Constant(value) => BaseNoiseFunctionComponent::Constant { value: value.0 },
            Df::Wrapper { input, wrapper } => BaseNoiseFunctionComponent::Wrapper {
                input_index: self.push(input)?,
                wrapper: match wrapper {
                    Wrap::Cache => WrapperType::Cache,
                    Wrap::Upscale(cell_size, modes) => WrapperType::Upscale {
                        cell_size: *cell_size,
                        mode: modes.map(upscale_mode),
                    },
                },
            },
            Df::Linear {
                input,
                operation,
                argument,
            } => BaseNoiseFunctionComponent::Linear {
                input_index: self.push(input)?,
                data: leak(LinearData {
                    operation: if *operation == 0 {
                        LinearOperation::Add
                    } else {
                        LinearOperation::Mul
                    },
                    argument: argument.0,
                }),
            },
            Df::Clamp { input, min, max } => BaseNoiseFunctionComponent::Clamp {
                input_index: self.push(input)?,
                data: leak(ClampData {
                    min_value: min.0,
                    max_value: max.0,
                }),
            },
            Df::Unary { input, operation } => BaseNoiseFunctionComponent::Unary {
                input_index: self.push(input)?,
                data: leak(UnaryData {
                    operation: UNARY_OPERATIONS[*operation as usize].1,
                }),
            },
            Df::IntervalSelect {
                input,
                thresholds,
                functions,
            } => {
                let input_index = self.push(input)?;
                let functions_indices = functions
                    .iter()
                    .map(|f| self.push(f))
                    .collect::<Result<Vec<_>>>()?;
                BaseNoiseFunctionComponent::IntervalSelect {
                    input_index,
                    thresholds: Box::leak(
                        thresholds
                            .iter()
                            .map(|t| t.0)
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    ),
                    functions_indices: Box::leak(functions_indices.into_boxed_slice()),
                }
            }
            Df::OldBlendedNoise {
                xz_scale,
                y_scale,
                xz_factor,
                y_factor,
                smear_scale_multiplier,
            } => BaseNoiseFunctionComponent::InterpolatedNoiseSampler {
                data: leak(InterpolatedNoiseSamplerData {
                    xz_scale: xz_scale.0,
                    y_scale: y_scale.0,
                    xz_factor: xz_factor.0,
                    y_factor: y_factor.0,
                    smear_scale_multiplier: smear_scale_multiplier.0,
                }),
            },
        })
    }

    fn finish(self) -> &'static [BaseNoiseFunctionComponent] {
        Box::leak(self.stack.into_boxed_slice())
    }
}

/// The roots of one noise router (vanilla `NoiseRouter` plus the aquifer and ore vein inputs
/// Pumpkin runs separately).
struct RouterRoots {
    barrier: Df,
    fluid_level_floodedness: Df,
    fluid_level_spread: Df,
    lava: Df,
    temperature: Df,
    vegetation: Df,
    continents: Df,
    erosion: Df,
    depth: Df,
    ridges: Df,
    preliminary_surface_level: Df,
    final_density: Df,
    vein_toggle: Df,
    vein_ridged: Df,
    vein_gap: Df,
}

impl RouterRoots {
    const fn each(&mut self) -> [&mut Df; 15] {
        [
            &mut self.barrier,
            &mut self.fluid_level_floodedness,
            &mut self.fluid_level_spread,
            &mut self.lava,
            &mut self.temperature,
            &mut self.vegetation,
            &mut self.continents,
            &mut self.erosion,
            &mut self.depth,
            &mut self.ridges,
            &mut self.preliminary_surface_level,
            &mut self.final_density,
            &mut self.vein_toggle,
            &mut self.vein_ridged,
            &mut self.vein_gap,
        ]
    }
}

/// A compiled router and the terrain cell size its final density upscales by.
pub struct CompiledRouter {
    pub routers: &'static BaseNoiseRouters,
    /// The first `upscale` cell size in the final density, x, y, z.
    pub cell_size: Option<[i32; 3]>,
}

/// Compiles the `noise_router` (and `aquifers`) of a noise settings JSON object.
///
/// It works the way `load_vanilla_noise_router` in the code generator does. `ore_veins` picks the overworld ore
/// vein functions (26.4 moved them into the material rules, which do not run at runtime yet).
#[expect(clippy::too_many_lines)]
pub fn compile_router(
    data: &WorldgenData,
    settings: &serde_json::Map<String, Value>,
    anchors: AnchorContext,
    ore_veins: bool,
    noises: &mut NoiseResolver,
) -> Result<CompiledRouter> {
    let router = field(settings, "noise_router")?
        .as_object()
        .ok_or("\"noise_router\" is not an object")?;
    let aquifers = settings.get("aquifers").and_then(Value::as_object);
    let zero = Value::from(0.0);
    let pick = |names: &[&str], aquifer: Option<&str>| -> &Value {
        names
            .iter()
            .find_map(|name| router.get(*name))
            .or_else(|| aquifer.and_then(|name| aquifers.and_then(|a| a.get(name))))
            .unwrap_or(&zero)
    };
    let vein = |name: &str| {
        if ore_veins {
            Value::String(format!("minecraft:overworld/ore_vein/{name}"))
        } else {
            zero.clone()
        }
    };
    let mut parser = Parser::new(data, anchors);
    let mut parse = |value: &Value, name: &str| {
        parser
            .parse(value)
            .map_err(|err| format!("noise_router.{name}: {err}"))
    };
    let mut roots = RouterRoots {
        barrier: parse(pick(&["barrier"], Some("barrier")), "barrier")?,
        fluid_level_floodedness: parse(
            pick(
                &["fluid_level_floodedness"],
                Some("fluid_level_floodedness"),
            ),
            "fluid_level_floodedness",
        )?,
        fluid_level_spread: parse(
            pick(&["fluid_level_spread"], Some("fluid_level_spread")),
            "fluid_level_spread",
        )?,
        lava: parse(pick(&["lava"], Some("lava")), "lava")?,
        temperature: parse(pick(&["temperature"], None), "temperature")?,
        vegetation: parse(pick(&["vegetation"], None), "vegetation")?,
        continents: parse(pick(&["continents"], None), "continents")?,
        erosion: parse(pick(&["erosion"], None), "erosion")?,
        depth: parse(pick(&["depth"], None), "depth")?,
        ridges: parse(pick(&["ridges"], None), "ridges")?,
        preliminary_surface_level: parse(
            pick(
                &["preliminary_surface_level", "chunk_surface_level"],
                Some("surface_level"),
            ),
            "chunk_surface_level",
        )?,
        final_density: parse(pick(&["final_density"], None), "final_density")?,
        vein_toggle: parse(&vein("toggle"), "vein_toggle")?,
        vein_ridged: parse(&vein("mask"), "vein_ridged")?,
        vein_gap: parse(&vein("gap"), "vein_gap")?,
    };
    let cell_size = roots.final_density.first_upscale();
    for root in roots.each() {
        root.optimize();
    }
    for root in roots.each() {
        root.slice_uniform_axes(AXES_ALL);
    }

    let mut noise = StackBuilder::new(noises);
    let noise_erosion = noise.push(&roots.erosion)?;
    let noise_depth = noise.push(&roots.depth)?;
    let barrier_noise = noise.push(&roots.barrier)?;
    let fluid_level_floodedness_noise = noise.push(&roots.fluid_level_floodedness)?;
    let fluid_level_spread_noise = noise.push(&roots.fluid_level_spread)?;
    let lava_noise = noise.push(&roots.lava)?;
    let final_density = noise.push(&roots.final_density)?;
    let vein_toggle = noise.push(&roots.vein_toggle)?;
    let vein_ridged = noise.push(&roots.vein_ridged)?;
    let vein_gap = noise.push(&roots.vein_gap)?;
    let noise_stack = noise.finish();

    let mut surface = StackBuilder::new(noises);
    surface.push(&roots.preliminary_surface_level)?;
    let surface_stack = surface.finish();

    let mut multi = StackBuilder::new(noises);
    let ridges = multi.push(&roots.ridges)?;
    let temperature = multi.push(&roots.temperature)?;
    let vegetation = multi.push(&roots.vegetation)?;
    let continents = multi.push(&roots.continents)?;
    let multi_erosion = multi.push(&roots.erosion)?;
    let multi_depth = multi.push(&roots.depth)?;
    let multi_stack = multi.finish();

    let mut vein = StackBuilder::new(noises);
    let vein_router_toggle = vein.push(&roots.vein_toggle)?;
    let vein_router_ridged = vein.push(&roots.vein_ridged)?;
    let vein_router_gap = vein.push(&roots.vein_gap)?;
    let vein_stack = vein.finish();

    Ok(CompiledRouter {
        routers: leak(BaseNoiseRouters {
            noise: BaseNoiseRouter {
                full_component_stack: noise_stack,
                barrier_noise,
                fluid_level_floodedness_noise,
                fluid_level_spread_noise,
                lava_noise,
                erosion: noise_erosion,
                depth: noise_depth,
                final_density,
                vein_toggle,
                vein_ridged,
                vein_gap,
            },
            surface_estimator: BaseSurfaceEstimator {
                full_component_stack: surface_stack,
            },
            multi_noise: BaseMultiNoiseRouter {
                full_component_stack: multi_stack,
                temperature,
                vegetation,
                continents,
                erosion: multi_erosion,
                depth: multi_depth,
                ridges,
            },
            vein: BaseVeinRouter {
                full_component_stack: vein_stack,
                vein_toggle: vein_router_toggle,
                vein_ridged: vein_router_ridged,
                vein_gap: vein_router_gap,
            },
        }),
        cell_size,
    })
}

/// Compiles the density, richness and filler gap functions of a data pack ore vein rule into a
/// vein router (`vein_toggle`, `vein_ridged` and `vein_gap` hold them, in that order).
pub fn compile_vein_router(
    data: &WorldgenData,
    anchors: AnchorContext,
    functions: [&Value; 3],
    noises: &mut NoiseResolver,
) -> Result<&'static BaseVeinRouter> {
    let mut parser = Parser::new(data, anchors);
    let mut roots = Vec::with_capacity(3);
    for (function, name) in functions
        .into_iter()
        .zip(["density", "richness", "filler_gap"])
    {
        let mut root = parser
            .parse(function)
            .map_err(|err| format!("{name}: {err}"))?;
        root.optimize();
        root.slice_uniform_axes(AXES_ALL);
        roots.push(root);
    }
    let mut stack = StackBuilder::new(noises);
    let vein_toggle = stack.push(&roots[0])?;
    let vein_ridged = stack.push(&roots[1])?;
    let vein_gap = stack.push(&roots[2])?;
    Ok(leak(BaseVeinRouter {
        full_component_stack: stack.finish(),
        vein_toggle,
        vein_ridged,
        vein_gap,
    }))
}
