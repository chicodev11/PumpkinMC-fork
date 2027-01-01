//! Vanilla `ContextIntProvider` and `ContextFloatProvider`: the number providers of loot tables,
//! predicates, item modifiers and `/compute`, read from their JSON form.

use pumpkin_data::environment_attribute::{EnvironmentAttribute, EnvironmentAttributeType};
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::ser::nbt_tag_to_json_ext;
use pumpkin_util::{
    loot_table::LootNumberProvider,
    math,
    random::{RandomGenerator, RandomImpl},
};
use serde_json::Value;

use super::{LootContextParameters, evaluate_predicate, evaluate_predicate_value, predicates};
use crate::command::{
    CommandSource,
    argument_types::{argument_type::ArgumentType, nbt_path::NbtPathArgumentType},
    string_reader::StringReader,
};
use crate::data::datapack::DatapackManager;

/// References deeper than this are a loop; vanilla rejects those when the datapack loads.
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumberError {
    /// The provider does not parse (vanilla rejects it when it is read).
    Malformed,
    /// Vanilla `ArithmeticException` with its message.
    Arithmetic(String),
}

type Number<T> = Result<T, NumberError>;

fn arithmetic<T>(message: &str) -> Number<T> {
    Err(NumberError::Arithmetic(message.to_owned()))
}

fn exact(value: Option<i32>) -> Number<i32> {
    value.map_or_else(|| arithmetic("integer overflow"), Ok)
}

/// Vanilla `ContextIntProvider.longToIntSafe`.
fn long_to_int(value: i64) -> Number<i32> {
    i32::try_from(value)
        .or_else(|_| arithmetic(&format!("Value {value} can't be safely converted to int")))
}

/// Vanilla `ContextIntProvider.getInt`: 0 when the calculation fails.
pub(super) fn provider_int(
    provider: LootNumberProvider,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> i32 {
    match provider {
        LootNumberProvider::Constant(value) => value as i32,
        LootNumberProvider::Uniform { min, max } => next_int(rng, min as i32, max as i32),
        LootNumberProvider::Binomial { n, probability } => {
            (0..n).filter(|_| rng.next_f32() < probability).count() as i32
        }
        LootNumberProvider::Json(value) => {
            Calculator::with_server(params, rng, |calculator| calculator.int(value)).unwrap_or(0)
        }
    }
}

/// Vanilla `ContextFloatProvider.getFloat`: 0 when the calculation fails or is not finite.
pub(super) fn provider_float(
    provider: LootNumberProvider,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> f32 {
    match provider {
        LootNumberProvider::Constant(value) => value as f32,
        LootNumberProvider::Uniform { min, max } => next_float(rng, min as f32, max as f32),
        LootNumberProvider::Binomial { .. } => provider_int(provider, params, rng) as f32,
        LootNumberProvider::Json(value) => {
            Calculator::with_server(params, rng, |calculator| calculator.float(value))
                .ok()
                .filter(|value| value.is_finite())
                .unwrap_or(0.0)
        }
    }
}

/// Vanilla `Mth.nextInt(random, min, max)`: no draw when `min >= max`.
fn next_int(rng: &mut impl RandomImpl, min: i32, max: i32) -> i32 {
    if min >= max {
        min
    } else {
        rng.next_bounded_i32(max.wrapping_sub(min).wrapping_add(1).max(1))
            .wrapping_add(min)
    }
}

/// Vanilla `Mth.nextFloat(random, min, max)`.
fn next_float(rng: &mut impl RandomImpl, min: f32, max: f32) -> f32 {
    if min >= max {
        min
    } else {
        rng.next_f32() * (max - min) + min
    }
}

/// Java's `Math.max` / `Math.min`: a NaN operand gives NaN.
const fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.max(b)
    }
}

const fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.min(b)
    }
}

fn scalar(value: &Value) -> Option<f64> {
    match value {
        // A byte of an SNBT provider reads as a boolean.
        Value::Bool(value) => Some(f64::from(u8::from(*value))),
        value => value.as_f64(),
    }
}

fn kind(value: &Value) -> Option<&str> {
    let name = value.get("type")?.as_str()?;
    Some(name.strip_prefix("minecraft:").unwrap_or(name))
}

fn field<'v>(value: &'v Value, name: &str) -> Number<&'v Value> {
    value.get(name).ok_or(NumberError::Malformed)
}

/// Calculates number providers with one loot context and random source.
pub struct Calculator<'a, 'b> {
    params: &'a LootContextParameters<'b>,
    rng: &'a mut RandomGenerator,
    datapacks: Option<&'a DatapackManager>,
    depth: usize,
}

impl<'a, 'b> Calculator<'a, 'b> {
    pub const fn new(
        params: &'a LootContextParameters<'b>,
        rng: &'a mut RandomGenerator,
        datapacks: Option<&'a DatapackManager>,
    ) -> Self {
        Self {
            params,
            rng,
            datapacks,
            depth: 0,
        }
    }

    fn with_server<T>(
        params: &LootContextParameters<'_>,
        rng: &mut RandomGenerator,
        calculate: impl FnOnce(&mut Calculator<'_, '_>) -> T,
    ) -> T {
        let server = params.world.and_then(|world| world.server.upgrade());
        calculate(&mut Calculator::new(
            params,
            rng,
            server
                .as_ref()
                .map(|server| server.datapack_manager.as_ref()),
        ))
    }

    /// Runs `calculate` on the provider `id` of a datapack or of vanilla.
    fn reference<T>(
        &mut self,
        id: &str,
        get: impl Fn(&DatapackManager, &str) -> Option<NbtTag>,
        vanilla: impl Fn(&str) -> Option<&'static str>,
        calculate: impl FnOnce(&mut Self, &Value) -> Number<T>,
    ) -> Number<T> {
        if self.depth >= MAX_DEPTH {
            return Err(NumberError::Malformed);
        }
        let id = if id.contains(':') {
            id.to_owned()
        } else {
            format!("minecraft:{id}")
        };
        let provider = self
            .datapacks
            .and_then(|datapacks| get(datapacks, &id))
            .map(|tag| nbt_tag_to_json_ext(&tag, true))
            .or_else(|| vanilla(&id).and_then(|json| serde_json::from_str(json).ok()))
            .ok_or(NumberError::Malformed)?;
        self.depth += 1;
        let result = calculate(self, &provider);
        self.depth -= 1;
        result
    }

    /// Vanilla `ContextIntProvider.getIntUnsafe`.
    #[allow(clippy::too_many_lines)]
    pub fn int(&mut self, provider: &Value) -> Number<i32> {
        if let Some(value) = scalar(provider) {
            return Ok(value as i32);
        }
        if let Some(id) = provider.as_str() {
            return self.reference(
                id,
                DatapackManager::get_context_int_provider,
                pumpkin_data::context_provider::get_context_int_provider_json,
                Self::int,
            );
        }
        match kind(provider).ok_or(NumberError::Malformed)? {
            "constant" => scalar(field(provider, "value")?)
                .map(|value| value as i32)
                .ok_or(NumberError::Malformed),
            "abs" => {
                let value = self.int(field(provider, "input")?)?;
                value.checked_abs().map_or_else(
                    || arithmetic("Overflow to represent absolute value of Integer.MIN_VALUE"),
                    Ok,
                )
            }
            "negate" => exact(self.int(field(provider, "input")?)?.checked_neg()),
            "avg" => {
                let values = self.ints(provider)?;
                let sum: i64 = values.iter().map(|value| i64::from(*value)).sum();
                long_to_int(sum / values.len() as i64)
            }
            "add" => long_to_int(self.ints(provider)?.into_iter().map(i64::from).sum()),
            "mul" => long_to_int(
                self.ints(provider)?
                    .into_iter()
                    .fold(1i64, |product, value| product.wrapping_mul(value.into())),
            ),
            "max" => Ok(self.ints(provider)?.into_iter().max().unwrap_or(i32::MIN)),
            "min" => Ok(self.ints(provider)?.into_iter().min().unwrap_or(i32::MAX)),
            "sub" => {
                let (left, right) = self.int_pair(provider, "left", "right")?;
                exact(left.checked_sub(right))
            }
            kind @ ("div" | "floor_div" | "mod" | "floor_mod") => {
                let (left, right) = self.int_pair(provider, "left", "right")?;
                if right == 0 {
                    return arithmetic("/ by zero");
                }
                match kind {
                    "div" => exact(left.checked_div(right)),
                    "floor_div" => long_to_int_exact(floor_div(left.into(), right.into())),
                    "mod" => Ok(left.wrapping_rem(right)),
                    _ => {
                        let (left, right) = (i64::from(left), i64::from(right));
                        Ok((left - floor_div(left, right) * right) as i32)
                    }
                }
            }
            "pow" => {
                let (base, exponent) = self.int_pair(provider, "base", "exponent")?;
                if base == 0 && exponent == 0 {
                    return arithmetic("Result of 0 to the power of 0 is undefined");
                }
                let Ok(exponent) = u32::try_from(exponent) else {
                    return arithmetic("negative exponent");
                };
                exact(base.checked_pow(exponent))
            }
            "uniform" => {
                let (min, max) = self.int_pair(provider, "min", "max")?;
                Ok(next_int(self.rng, min, max))
            }
            "binomial" => {
                let n = self.int(field(provider, "n")?)?;
                // `getFloatOrThrow`
                let p = self.float(field(provider, "p")?)?;
                if !p.is_finite() {
                    return arithmetic(&format!("Invalid value: {}", java_float(p)));
                }
                Ok((0..n).filter(|_| self.rng.next_f32() < p).count() as i32)
            }
            "from_float" => {
                let value = self.float(field(provider, "input")?)?;
                if value.is_finite() {
                    long_to_int(value as i64)
                } else {
                    arithmetic(&format!(
                        "Value {} can't be safely converted to int",
                        java_float(value)
                    ))
                }
            }
            "conditional" => self
                .conditional(provider)?
                .map_or(Ok(0), |value| self.int(value)),
            "number_dispatcher" => self
                .dispatch(provider)?
                .map_or(Ok(0), |value| self.int(value)),
            "weighted_list" => {
                let value = self.weighted(provider)?;
                self.int(value)
            }
            "score" => self.score(provider)?.map_or_else(
                || {
                    provider
                        .get("fallback")
                        .map_or(Ok(0), |fallback| self.int(fallback))
                },
                Ok,
            ),
            "storage" => match self.stored(provider)? {
                // `Number.intValue`: whole numbers wrap, fractions saturate.
                Some(NbtTag::Long(value)) => Ok(value as i32),
                Some(tag) => Ok(tag_number(&tag).unwrap_or(0.0) as i32),
                None => provider
                    .get("fallback")
                    .map_or(Ok(0), |fallback| self.int(fallback)),
            },
            // `ints.EnvironmentAttributeValue` takes only attribute types with `toInt`, which no
            // vanilla attribute has.
            _ => Err(NumberError::Malformed),
        }
    }

    /// Vanilla `ContextFloatProvider.getFloatUnsafe`; the result may be NaN or infinite.
    pub fn float(&mut self, provider: &Value) -> Number<f32> {
        if let Some(value) = scalar(provider) {
            return Ok(value as f32);
        }
        if let Some(id) = provider.as_str() {
            return self.reference(
                id,
                DatapackManager::get_context_float_provider,
                pumpkin_data::context_provider::get_context_float_provider_json,
                Self::float,
            );
        }
        match kind(provider).ok_or(NumberError::Malformed)? {
            "constant" => scalar(field(provider, "value")?)
                .map(|value| value as f32)
                .ok_or(NumberError::Malformed),
            "abs" => Ok(self.input(provider)?.abs()),
            "negate" => Ok(-self.input(provider)?),
            // `Mth.ceil` goes through an int.
            "ceil" => Ok(self.input(provider)?.ceil() as i32 as f32),
            "floor" => Ok(self.input(provider)?.floor()),
            "truncate" => Ok(self.input(provider)?.trunc()),
            // `Math.round(float)`: halves go up, through an int.
            "round" => Ok((f64::from(self.input(provider)?) + 0.5).floor() as i32 as f32),
            "sin" => Ok(math::sin(self.input(provider)?)),
            "cos" => Ok(math::cos(self.input(provider)?)),
            "sqrt" => Ok(self.input(provider)?.sqrt()),
            "avg" => {
                let values = self.floats(provider)?;
                Ok(values.iter().fold(0.0, |sum, value| sum + value) / values.len() as f32)
            }
            "add" => Ok(self
                .floats(provider)?
                .into_iter()
                .fold(0.0, |sum, value| sum + value)),
            "mul" => Ok(self
                .floats(provider)?
                .into_iter()
                .fold(1.0, |product, value| product * value)),
            "length" => Ok(self
                .floats(provider)?
                .into_iter()
                .fold(0.0f32, |sum, value| sum + value * value)
                .sqrt()),
            "max" => Ok(self.floats(provider)?.into_iter().fold(-f32::MAX, java_max)),
            "min" => Ok(self.floats(provider)?.into_iter().fold(f32::MAX, java_min)),
            "sub" => {
                let (left, right) = self.float_pair(provider, "left", "right")?;
                Ok(left - right)
            }
            "div" => {
                let (left, right) = self.float_pair(provider, "left", "right")?;
                Ok(left / right)
            }
            "mod" => {
                // The right side first; the left one is not calculated for 0.
                let right = self.float(field(provider, "right")?)?;
                if right == 0.0 {
                    return Ok(f32::NAN);
                }
                Ok(self.float(field(provider, "left")?)? % right)
            }
            "pow" => {
                let (base, exponent) = self.float_pair(provider, "base", "exponent")?;
                if base == 0.0 && exponent == 0.0 {
                    return Ok(f32::NAN);
                }
                Ok(f64::from(base).powf(f64::from(exponent)) as f32)
            }
            "uniform" => {
                let (min, max) = self.float_pair(provider, "min", "max")?;
                Ok(next_float(self.rng, min, max))
            }
            "from_int" => Ok(self.int(field(provider, "input")?)? as f32),
            "conditional" => self
                .conditional(provider)?
                .map_or(Ok(0.0), |value| self.float(value)),
            "number_dispatcher" => self
                .dispatch(provider)?
                .map_or(Ok(0.0), |value| self.float(value)),
            "weighted_list" => {
                let value = self.weighted(provider)?;
                self.float(value)
            }
            "enchantment_level" => level_based_value(
                field(provider, "amount")?,
                self.params.enchantment_level.unwrap_or(0),
            )
            .ok_or(NumberError::Malformed),
            "environment_attribute" => self.environment_attribute(provider),
            "storage" => self.stored(provider)?.map_or_else(
                || {
                    provider
                        .get("fallback")
                        .map_or(Ok(0.0), |fallback| self.float(fallback))
                },
                |tag| Ok(tag_number(&tag).unwrap_or(0.0) as f32),
            ),
            _ => Err(NumberError::Malformed),
        }
    }

    fn input(&mut self, provider: &Value) -> Number<f32> {
        self.float(field(provider, "input")?)
    }

    fn int_pair(&mut self, provider: &Value, first: &str, second: &str) -> Number<(i32, i32)> {
        Ok((
            self.int(field(provider, first)?)?,
            self.int(field(provider, second)?)?,
        ))
    }

    fn float_pair(&mut self, provider: &Value, first: &str, second: &str) -> Number<(f32, f32)> {
        Ok((
            self.float(field(provider, first)?)?,
            self.float(field(provider, second)?)?,
        ))
    }

    /// The `inputs` of an `AggregateProvider`: a list or one provider, never empty.
    fn inputs(provider: &Value) -> Number<&[Value]> {
        let inputs = match field(provider, "inputs")? {
            Value::Array(inputs) => inputs.as_slice(),
            input => std::slice::from_ref(input),
        };
        if inputs.is_empty() {
            return Err(NumberError::Malformed);
        }
        Ok(inputs)
    }

    fn ints(&mut self, provider: &Value) -> Number<Vec<i32>> {
        Self::inputs(provider)?
            .iter()
            .map(|input| self.int(input))
            .collect()
    }

    fn floats(&mut self, provider: &Value) -> Number<Vec<f32>> {
        Self::inputs(provider)?
            .iter()
            .map(|input| self.float(input))
            .collect()
    }

    fn holds(&self, condition: &Value) -> bool {
        condition.as_str().map_or_else(
            || evaluate_predicate_value(condition, self.params),
            |id| evaluate_predicate(id, self.params),
        )
    }

    /// Vanilla `ConditionalProvider.selectValue`; `None` is the default of 0.
    fn conditional<'v>(&self, provider: &'v Value) -> Number<Option<&'v Value>> {
        let on_true = field(provider, "on_true")?;
        Ok(if self.holds(field(provider, "condition")?) {
            Some(on_true)
        } else {
            provider.get("on_false")
        })
    }

    /// Vanilla `DispatcherProvider.selectValue`; `None` is the default of 0.
    fn dispatch<'v>(&self, provider: &'v Value) -> Number<Option<&'v Value>> {
        let cases = field(provider, "cases")?
            .as_array()
            .ok_or(NumberError::Malformed)?;
        for case in cases {
            if self.holds(field(case, "condition")?) {
                return field(case, "value").map(Some);
            }
        }
        Ok(provider.get("default"))
    }

    /// Vanilla `WeightedList.getRandomOrThrow`.
    fn weighted<'v>(&mut self, provider: &'v Value) -> Number<&'v Value> {
        let entries = field(provider, "distribution")?
            .as_array()
            .ok_or(NumberError::Malformed)?
            .iter()
            .map(|entry| {
                let weight = field(entry, "weight")?
                    .as_i64()
                    .and_then(|weight| i32::try_from(weight).ok())
                    .filter(|weight| *weight >= 0)
                    .ok_or(NumberError::Malformed)?;
                Ok((field(entry, "data")?, weight))
            })
            .collect::<Number<Vec<_>>>()?;
        let total = entries
            .iter()
            .try_fold(0i32, |total, (_, weight)| total.checked_add(*weight))
            .filter(|total| *total > 0)
            .ok_or(NumberError::Malformed)?;
        let mut selected = self.rng.next_bounded_i32(total);
        for (value, weight) in entries {
            selected -= weight;
            if selected < 0 {
                return Ok(value);
            }
        }
        Err(NumberError::Malformed)
    }

    /// Vanilla `ScoreboardValue.getScoreInfo`: the score of a context entity or a fixed name.
    fn score(&self, provider: &Value) -> Number<Option<i32>> {
        let objective = field(provider, "score")?
            .as_str()
            .ok_or(NumberError::Malformed)?;
        let target = field(provider, "target")?;
        let context = |name: &str| {
            predicates::context_entity(self.params, name)
                .map(crate::entity::EntityBase::get_scoreboard_name)
        };
        let name = if let Some(name) = target.as_str() {
            context(name)
        } else {
            match kind(target).ok_or(NumberError::Malformed)? {
                "fixed" => field(target, "name")?.as_str().map(str::to_owned),
                "context" => field(target, "target")?.as_str().and_then(context),
                _ => return Err(NumberError::Malformed),
            }
        };
        let (Some(name), Some(world)) = (name, self.params.world) else {
            return Ok(None);
        };
        let scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(scoreboard
            .get_objective(objective)
            .and_then(|_| scoreboard.get_score_value(&name, objective)))
    }

    /// Vanilla `StoredNumberAccess.getNumericTag`: the one numeric tag at `path` of a storage.
    fn stored(&self, provider: &Value) -> Number<Option<NbtTag>> {
        let id = field(provider, "storage")?
            .as_str()
            .ok_or(NumberError::Malformed)?;
        let path = field(provider, "path")?
            .as_str()
            .ok_or(NumberError::Malformed)?;
        let path = <NbtPathArgumentType as ArgumentType<CommandSource>>::parse(
            &NbtPathArgumentType,
            &mut StringReader::new(path),
        )
        .map_err(|_| NumberError::Malformed)?;
        let Some(server) = self.params.world.and_then(|world| world.server.upgrade()) else {
            return Ok(None);
        };
        let id = if id.contains(':') {
            id.to_owned()
        } else {
            format!("minecraft:{id}")
        };
        let data = server
            .command_storage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&id)
            .cloned()
            .unwrap_or_default();
        let mut tags = path.get(&NbtTag::Compound(data)).unwrap_or_default();
        Ok(tags
            .pop()
            .filter(|tag| tags.is_empty() && tag_number(tag).is_some()))
    }

    /// Vanilla `floats.EnvironmentAttributeValue`: the attribute at the origin through
    /// `AttributeType.toFloat`.
    fn environment_attribute(&self, provider: &Value) -> Number<f32> {
        let attribute = field(provider, "attribute")?
            .as_str()
            .and_then(EnvironmentAttribute::from_name)
            .filter(|attribute| {
                matches!(
                    attribute.attribute_type(),
                    EnvironmentAttributeType::Float
                        | EnvironmentAttributeType::AngleDegrees
                        | EnvironmentAttributeType::Integer
                )
            })
            .ok_or(NumberError::Malformed)?;
        let Some(world) = self.params.world else {
            return Ok(0.0);
        };
        let attributes = world.environment_attributes();
        Ok(self.params.position.map_or_else(
            || attributes.get_dimension_value_f32(attribute),
            |position| attributes.get_value_f32(attribute, &position.to_block_pos()),
        ))
    }
}

const fn floor_div(left: i64, right: i64) -> i64 {
    let quotient = left / right;
    if left % right != 0 && (left < 0) != (right < 0) {
        quotient - 1
    } else {
        quotient
    }
}

fn long_to_int_exact(value: i64) -> Number<i32> {
    exact(i32::try_from(value).ok())
}

fn tag_number(tag: &NbtTag) -> Option<f64> {
    Some(match tag {
        NbtTag::Byte(value) => f64::from(*value),
        NbtTag::Short(value) => f64::from(*value),
        NbtTag::Int(value) => f64::from(*value),
        NbtTag::Long(value) => *value as f64,
        NbtTag::Float(value) => f64::from(*value),
        NbtTag::Double(value) => *value,
        _ => return None,
    })
}

/// Vanilla `LevelBasedValue.calculate`: a number, `linear`, `clamped`, `fraction`,
/// `levels_squared`, `lookup` or `exponent`.
fn level_based_value(value: &Value, level: i32) -> Option<f32> {
    let number = |name: &str| Some(value.get(name)?.as_f64()? as f32);
    let nested = |name: &str| level_based_value(value.get(name)?, level);
    if let Some(value) = scalar(value) {
        return Some(value as f32);
    }
    Some(match kind(value)? {
        "linear" => number("base")? + number("per_level_above_first")? * (level - 1) as f32,
        "clamped" => {
            let (min, max) = (number("min")?, number("max")?);
            nested("value")?.min(max).max(min)
        }
        "fraction" => {
            let denominator = nested("denominator")?;
            if denominator == 0.0 {
                0.0
            } else {
                nested("numerator")? / denominator
            }
        }
        "levels_squared" => level.wrapping_mul(level) as f32 + number("added")?,
        "lookup" => {
            let values = value.get("values")?.as_array()?;
            // `level - 1` out of range below (level 0) throws in vanilla.
            if level <= values.len() as i32 {
                values.get(usize::try_from(level - 1).ok()?)?.as_f64()? as f32
            } else {
                nested("fallback")?
            }
        }
        "exponent" => f64::from(nested("base")?).powf(f64::from(nested("power")?)) as f32,
        _ => return None,
    })
}

/// Java's `Float.toString`.
pub fn java_float(value: f32) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    let magnitude = value.abs();
    if magnitude == 0.0 || (1.0e-3..1.0e7).contains(&magnitude) {
        return format!("{value:?}");
    }
    let text = format!("{value:e}");
    match text.split_once('e') {
        Some((digits, exponent)) if !digits.contains('.') => format!("{digits}.0E{exponent}"),
        Some((digits, exponent)) => format!("{digits}E{exponent}"),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_util::random::legacy_rand::LegacyRand;
    use serde_json::json;

    fn calculate<T>(run: impl FnOnce(&mut Calculator<'_, '_>) -> T) -> T {
        let params = LootContextParameters::default();
        let mut rng = RandomGenerator::Legacy(LegacyRand::from_seed(1));
        run(&mut Calculator::new(&params, &mut rng, None))
    }

    fn int(provider: &Value) -> Number<i32> {
        calculate(|calculator| calculator.int(provider))
    }

    fn float(provider: &Value) -> Number<f32> {
        calculate(|calculator| calculator.float(provider))
    }

    #[test]
    fn int_providers_follow_java() {
        assert_eq!(int(&json!({"type": "add", "inputs": [1, 2, 3]})), Ok(6));
        assert_eq!(int(&json!({"type": "div", "left": -7, "right": 2})), Ok(-3));
        assert_eq!(
            int(&json!({"type": "floor_div", "left": -7, "right": 2})),
            Ok(-4)
        );
        assert_eq!(
            int(&json!({"type": "floor_mod", "left": -7, "right": -3})),
            Ok(-1)
        );
        assert_eq!(
            int(&json!({"type": "floor_mod", "left": 7, "right": -3})),
            Ok(-2)
        );
        assert_eq!(int(&json!({"type": "avg", "inputs": [1, 2]})), Ok(1));
        assert_eq!(int(&json!({"type": "uniform", "min": 5, "max": 2})), Ok(5));
        assert_eq!(int(&json!({"type": "from_float", "input": -2.7})), Ok(-2));
        assert_eq!(
            int(&json!({"type": "div", "left": 1, "right": 0})),
            Err(NumberError::Arithmetic("/ by zero".to_owned()))
        );
        assert_eq!(
            int(&json!({"type": "add", "inputs": [2_147_483_647, 1]})),
            Err(NumberError::Arithmetic(
                "Value 2147483648 can't be safely converted to int".to_owned()
            ))
        );
        assert_eq!(int(&json!({"type": "add"})), Err(NumberError::Malformed));
        assert_eq!(int(&json!({"type": "nope"})), Err(NumberError::Malformed));
    }

    #[test]
    fn float_providers_follow_java() {
        assert_eq!(float(&json!({"type": "round", "input": -2.5})), Ok(-2.0));
        assert_eq!(float(&json!({"type": "truncate", "input": -2.5})), Ok(-2.0));
        assert_eq!(float(&json!({"type": "length", "inputs": [3, 4]})), Ok(5.0));
        assert_eq!(float(&json!({"type": "sin", "input": 0})), Ok(0.0));
        assert!(
            float(&json!({"type": "mod", "left": 1, "right": 0}))
                .unwrap()
                .is_nan()
        );
        assert!(
            float(&json!({"type": "div", "left": 1, "right": 0}))
                .unwrap()
                .is_infinite()
        );
        let linear = json!({"type": "enchantment_level", "amount":
            {"type": "linear", "base": 2, "per_level_above_first": 1}});
        assert_eq!(float(&linear), Ok(1.0));
    }

    #[test]
    fn branches_default_to_zero() {
        let never = json!({"condition": "killed_by_player"});
        let provider = json!({"type": "conditional", "condition": never, "on_true": 3});
        assert_eq!(int(&provider), Ok(0));
        let provider = json!({"type": "number_dispatcher",
            "cases": [{"condition": never, "value": 1}], "default": 4});
        assert_eq!(int(&provider), Ok(4));
        assert_eq!(float(&provider), Ok(4.0));
        let provider = json!({"type": "weighted_list", "distribution":
            [{"data": 1, "weight": 0}, {"data": 2, "weight": 5}]});
        assert_eq!(int(&provider), Ok(2));
    }

    #[test]
    fn failed_calculations_are_zero_in_loot() {
        let provider = pumpkin_util::loot_table::parser::provider(
            &json!({"type": "div", "left": 1, "right": 0}),
        )
        .unwrap();
        let mut rng = RandomGenerator::Legacy(LegacyRand::from_seed(1));
        let params = LootContextParameters::default();
        assert_eq!(provider_int(provider, &params, &mut rng), 0);
        assert_eq!(provider_float(provider, &params, &mut rng), 0.0);
    }

    #[test]
    fn floats_print_like_java() {
        assert_eq!(java_float(6.0), "6.0");
        assert_eq!(java_float(0.1), "0.1");
        assert_eq!(java_float(1.0e10), "1.0E10");
        assert_eq!(java_float(1.5e-5), "1.5E-5");
        assert_eq!(java_float(f32::NAN), "NaN");
    }
}
