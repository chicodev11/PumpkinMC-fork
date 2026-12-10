use std::cell::Cell;
use std::sync::Arc;

use pumpkin_data::translation;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::PermissionLvl;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use rand::RngExt;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::FromStringReader;
use crate::command::argument_types::argument_type::{ArgumentType, JavaClientArgumentType};
use crate::command::argument_types::client_parsed::ClientParsed;
use crate::command::argument_types::coordinates::block_pos::BlockPosArgumentType;
use crate::command::argument_types::core::double::DoubleArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::CommandSource;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::{CommandErrorType, LiteralCommandErrorType};
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::snbt::SnbtParser;
use crate::command::string_reader::StringReader;
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::data::datapack::DatapackManager;
use crate::entity::EntityBase;
use pumpkin_protocol::java::client::play::LootContextSet;

const DESCRIPTION: &str = "Evaluates number providers.";
const PERMISSION: &str = "minecraft:command.compute";

const ARG_POS: &str = "computePos";
const ARG_TARGET: &str = "computeTarget";
const ARG_INT_PROVIDER: &str = "provider";
const ARG_FLOAT_PROVIDER: &str = "provider";
const ARG_SCALE: &str = "scale";

const MAX_PROVIDER_DEPTH: usize = 64;

const ERROR_DIV_BY_ZERO: LiteralCommandErrorType = LiteralCommandErrorType::new("Division by zero");
const ERROR_POW_ZERO_ZERO: LiteralCommandErrorType =
    LiteralCommandErrorType::new("0^0 is undefined");
const ERROR_OVERFLOW: LiteralCommandErrorType = LiteralCommandErrorType::new("integer overflow");
const ERROR_POW_NEGATIVE: LiteralCommandErrorType =
    LiteralCommandErrorType::new("negative exponent");
const ERROR_EVALUATION_FAILED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Failed to evaluate number provider");

#[allow(dead_code)]
pub const ERROR_BLOCK_INVALID: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_DATA_BLOCK_INVALID,
    translation::java::COMMANDS_DATA_BLOCK_INVALID,
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetType {
    Default,
    Block,
    Entity,
}

impl TargetType {
    /// Vanilla `LootContextSources.addContextSources`: `COMMAND_COMPUTE_*`.
    const fn context_set(self) -> LootContextSet {
        match self {
            Self::Default => LootContextSet::CommandComputeDefault,
            Self::Block => LootContextSet::CommandComputePosition,
            Self::Entity => LootContextSet::CommandComputeEntity,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProviderArg {
    Number(f64),
    Nbt(NbtCompound),
    Id(Identifier),
}

pub struct ProviderArgumentType;

impl ArgumentType<CommandSource> for ProviderArgumentType {
    type Item = ProviderArg;

    fn parse(&self, reader: &mut StringReader) -> Result<Self::Item, CommandSyntaxError> {
        reader.skip_whitespace();
        if reader.peek() == Some('{') {
            let tag = SnbtParser::parse_for_commands(reader)?;
            if let NbtTag::Compound(compound) = tag {
                return Ok(ProviderArg::Nbt(compound));
            }
        }

        let start = reader.cursor();
        if let Ok(num) = reader.read_double() {
            let is_word = reader
                .peek()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == ':');
            if !is_word {
                return Ok(ProviderArg::Number(num));
            }
        }
        reader.set_cursor(start);

        let id = Identifier::from_reader(reader)?;
        Ok(ProviderArg::Id(id))
    }

    fn client_side_parser(&self) -> JavaClientArgumentType {
        JavaClientArgumentType::NbtTag
    }

    fn examples(&self) -> Vec<String> {
        vec![
            "5".to_string(),
            "3.14".to_string(),
            "minecraft:constant".to_string(),
            "{type:\"constant\",value:5}".to_string(),
            "{type:\"add\",left:1,right:2}".to_string(),
        ]
    }
}

impl ProviderArgumentType {
    pub fn get<'a>(
        context: &'a CommandContext,
        name: &str,
    ) -> Result<&'a ProviderArg, CommandSyntaxError> {
        context.get_argument(name)
    }
}

pub struct ComputeContext<'a> {
    pub source: &'a CommandSource,
    #[allow(dead_code)]
    pub target_type: TargetType,
    #[allow(dead_code)]
    pub block_pos: Option<BlockPos>,
    pub target_entity: Option<Arc<dyn EntityBase>>,
    pub datapack_manager: Option<&'a DatapackManager>,
    pub depth: Cell<usize>,
}

fn build_context<'a>(
    context: &'a CommandContext,
    target_type: TargetType,
) -> Result<ComputeContext<'a>, CommandSyntaxError> {
    let datapack_manager = context
        .source
        .server
        .as_ref()
        .map(|s| s.datapack_manager.as_ref());

    match target_type {
        TargetType::Default => Ok(ComputeContext {
            source: context.source.as_ref(),
            target_type: TargetType::Default,
            block_pos: None,
            target_entity: None,
            datapack_manager,
            depth: Cell::new(0),
        }),
        TargetType::Block => {
            let pos = BlockPosArgumentType::get_block_pos(context, ARG_POS)?;
            Ok(ComputeContext {
                source: context.source.as_ref(),
                target_type: TargetType::Block,
                block_pos: Some(pos),
                target_entity: None,
                datapack_manager,
                depth: Cell::new(0),
            })
        }
        TargetType::Entity => {
            let entity = EntityArgumentType::get_entity(context, ARG_TARGET)?;
            Ok(ComputeContext {
                source: context.source.as_ref(),
                target_type: TargetType::Entity,
                block_pos: None,
                target_entity: Some(entity),
                datapack_manager,
                depth: Cell::new(0),
            })
        }
    }
}

fn resolve_target_name(target_tag: &NbtTag, ctx: &ComputeContext) -> Option<String> {
    match target_tag {
        NbtTag::String(s) => Some(s.to_string()),
        NbtTag::Compound(c) => {
            let t = c.get_string("target")?;
            match t {
                "target_entity" => ctx.target_entity.as_ref().map(|e| e.get_scoreboard_name()),
                "this" => ctx.source.entity.as_ref().map(|e| e.get_scoreboard_name()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn evaluate_score_provider_int(
    compound: &NbtCompound,
    ctx: &ComputeContext,
) -> Result<i64, CommandSyntaxError> {
    let score_name = compound
        .get_string("score")
        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?;
    let target_name = compound
        .get("target")
        .and_then(|t| resolve_target_name(t, ctx));

    if let (Some(target), Some(world)) = (target_name, ctx.source.world.as_ref()) {
        let scoreboard = world.scoreboard.lock().unwrap();
        if let Some(score) = scoreboard.get_score(&target, score_name) {
            return Ok(i64::from(score.value.0));
        }
    }

    compound
        .get("fallback")
        .map_or(Ok(0), |fallback| evaluate_tag_int(fallback, ctx))
}

fn evaluate_score_provider_float(
    compound: &NbtCompound,
    ctx: &ComputeContext,
) -> Result<f64, CommandSyntaxError> {
    let score_name = compound
        .get_string("score")
        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?;
    let target_name = compound
        .get("target")
        .and_then(|t| resolve_target_name(t, ctx));

    if let (Some(target), Some(world)) = (target_name, ctx.source.world.as_ref()) {
        let scoreboard = world.scoreboard.lock().unwrap();
        if let Some(score) = scoreboard.get_score(&target, score_name) {
            return Ok(f64::from(score.value.0));
        }
    }

    compound
        .get("fallback")
        .map_or(Ok(0.0), |fallback| evaluate_tag_float(fallback, ctx))
}

/// Vanilla `LootContextSources.ContextDecorator.createParams`: the source's entity and
/// position, plus the block state for `/compute ... block`, tested against a condition (inline or
/// a predicate id).
fn condition_holds(condition: Option<&NbtTag>, ctx: &ComputeContext) -> bool {
    let (Some(condition), Some(world)) = (condition, ctx.source.world.as_ref()) else {
        return false;
    };
    let params = crate::world::loot::LootContextParameters {
        world: Some(world),
        this_entity: ctx.source.entity.as_deref(),
        position: Some(ctx.source.position),
        block_state: ctx.block_pos.map(|pos| world.get_block_state(&pos)),
        ..Default::default()
    };
    match condition {
        NbtTag::String(id) => crate::world::loot::evaluate_predicate(id, &params),
        other => crate::world::loot::evaluate_predicate_value(
            &pumpkin_protocol::ser::nbt_tag_to_json_ext(other, true),
            &params,
        ),
    }
}

/// Vanilla `DispatcherProvider.selectValue`: the first case whose condition holds, else
/// `default`.
fn dispatch<'a>(compound: &'a NbtCompound, ctx: &ComputeContext) -> Option<&'a NbtTag> {
    if let Some(NbtTag::List(cases)) = compound.get("cases") {
        for case in cases {
            if let NbtTag::Compound(case) = case
                && condition_holds(case.get("condition"), ctx)
            {
                return case.get("value");
            }
        }
    }
    compound.get("default")
}

/// Vanilla `WeightedList.getRandomOrThrow` over `{data, weight}` entries.
fn pick_weighted(distribution: Option<&NbtTag>) -> Option<&NbtTag> {
    let Some(NbtTag::List(entries)) = distribution else {
        return None;
    };
    let entries: Vec<(&NbtTag, i64)> = entries
        .iter()
        .filter_map(|entry| match entry {
            NbtTag::Compound(entry) => Some((entry.get("data")?, entry.get_int("weight")?.into())),
            _ => None,
        })
        .collect();
    let total: i64 = entries.iter().map(|(_, weight)| *weight).sum();
    if total <= 0 {
        return None;
    }
    let mut roll = rand::rng().random_range(0..total);
    for (data, weight) in entries {
        if roll < weight {
            return Some(data);
        }
        roll -= weight;
    }
    None
}

/// Vanilla `StoredNumberAccess.getNumericTag`: one numeric tag at `path` in command storage.
fn storage_number(compound: &NbtCompound, ctx: &ComputeContext) -> Option<f64> {
    let id = compound.get_string("storage")?;
    let id = if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    };
    let path = <crate::command::argument_types::nbt_path::NbtPathArgumentType as ArgumentType<
        CommandSource,
    >>::parse(
        &crate::command::argument_types::nbt_path::NbtPathArgumentType,
        &mut StringReader::new(compound.get_string("path")?),
    )
    .ok()?;
    let data = ctx
        .source
        .server
        .as_ref()?
        .command_storage
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&id)
        .cloned()
        .unwrap_or_default();
    let tags = path.get(&NbtTag::Compound(data)).ok()?;
    match tags.as_slice() {
        [NbtTag::Byte(v)] => Some(f64::from(*v)),
        [NbtTag::Short(v)] => Some(f64::from(*v)),
        [NbtTag::Int(v)] => Some(f64::from(*v)),
        #[allow(clippy::cast_precision_loss)]
        [NbtTag::Long(v)] => Some(*v as f64),
        [NbtTag::Float(v)] => Some(f64::from(*v)),
        [NbtTag::Double(v)] => Some(*v),
        _ => None,
    }
}

fn resolve_int_provider_id(id: &str, ctx: &ComputeContext) -> Result<i64, CommandSyntaxError> {
    if ctx.depth.get() >= MAX_PROVIDER_DEPTH {
        return Err(ERROR_EVALUATION_FAILED.create_without_context());
    }

    let tag = ctx
        .datapack_manager
        .and_then(|dm| {
            dm.get_context_int_provider(id).or_else(|| {
                if id.contains(':') {
                    None
                } else {
                    dm.get_context_int_provider(&format!("minecraft:{id}"))
                }
            })
        })
        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?;

    ctx.depth.set(ctx.depth.get() + 1);
    let res = evaluate_tag_int(&tag, ctx);
    ctx.depth.set(ctx.depth.get() - 1);
    res
}

/// Vanilla `ContextIntProvider.getIntUnsafe`: every step has to fit an `int`.
fn evaluate_tag_int(tag: &NbtTag, ctx: &ComputeContext) -> Result<i64, CommandSyntaxError> {
    let value = evaluate_tag_int_unchecked(tag, ctx)?;
    if i32::try_from(value).is_err() {
        return Err(ERROR_OVERFLOW.create_without_context());
    }
    Ok(value)
}

fn evaluate_tag_int_unchecked(
    tag: &NbtTag,
    ctx: &ComputeContext,
) -> Result<i64, CommandSyntaxError> {
    match tag {
        NbtTag::Byte(b) => Ok(i64::from(*b)),
        NbtTag::Short(s) => Ok(i64::from(*s)),
        NbtTag::Int(i) => Ok(i64::from(*i)),
        NbtTag::Long(l) => Ok(*l),
        #[allow(clippy::cast_possible_truncation)]
        NbtTag::Float(f) => Ok(*f as i64),
        #[allow(clippy::cast_possible_truncation)]
        NbtTag::Double(d) => Ok(*d as i64),
        NbtTag::String(s) => s
            .parse::<i64>()
            .map_or_else(|_| resolve_int_provider_id(s, ctx), Ok),
        NbtTag::Compound(compound) => evaluate_compound_int(compound, ctx),
        _ => Err(ERROR_EVALUATION_FAILED.create_without_context()),
    }
}

#[allow(clippy::too_many_lines, clippy::match_same_arms)]
fn evaluate_compound_int(
    compound: &NbtCompound,
    ctx: &ComputeContext,
) -> Result<i64, CommandSyntaxError> {
    let op_type = compound
        .get_string("type")
        .map(|s| s.strip_prefix("minecraft:").unwrap_or(s));

    match op_type {
        Some("constant") => compound.get("value").map_or_else(
            || Err(ERROR_EVALUATION_FAILED.create_without_context()),
            |val_tag| evaluate_tag_int(val_tag, ctx),
        ),
        Some("add" | "sum") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                let mut sum = 0i64;
                for tag in inputs {
                    sum = sum.wrapping_add(evaluate_tag_int(tag, ctx)?);
                }
                Ok(sum)
            } else {
                let left = evaluate_tag_int(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_int(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left.wrapping_add(right))
            }
        }
        Some("sub") => {
            let left = evaluate_tag_int(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_int(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(left.wrapping_sub(right))
        }
        Some("mul" | "product") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                let mut prod = 1i64;
                for tag in inputs {
                    prod = prod.wrapping_mul(evaluate_tag_int(tag, ctx)?);
                }
                Ok(prod)
            } else {
                let left = evaluate_tag_int(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_int(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left.wrapping_mul(right))
            }
        }
        Some("div") => {
            let left = evaluate_tag_int(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_int(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            Ok(left / right)
        }
        Some("floor_div") => {
            let left = evaluate_tag_int(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_int(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            #[allow(clippy::cast_possible_truncation)]
            Ok(((left as f64) / (right as f64)).floor() as i64)
        }
        Some("floor_mod") => {
            let left = evaluate_tag_int(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_int(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            Ok(((left % right) + right) % right)
        }
        Some("mod") => {
            let left = evaluate_tag_int(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_int(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            Ok(left % right)
        }
        Some("pow") => {
            let base = evaluate_tag_int(
                compound
                    .get("base")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let exponent = evaluate_tag_int(
                compound
                    .get("exponent")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if base == 0 && exponent == 0 {
                return Err(ERROR_POW_ZERO_ZERO.create_without_context());
            }
            let exponent =
                u32::try_from(exponent).map_err(|_| ERROR_POW_NEGATIVE.create_without_context())?;
            base.checked_pow(exponent)
                .ok_or_else(|| ERROR_OVERFLOW.create_without_context())
        }
        Some("abs") => {
            let input = evaluate_tag_int(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.abs())
        }
        Some("negate") => {
            let input = evaluate_tag_int(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(-input)
        }
        Some("min") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                if inputs.is_empty() {
                    return Err(ERROR_EVALUATION_FAILED.create_without_context());
                }
                let mut min_val = i64::MAX;
                for tag in inputs {
                    min_val = min_val.min(evaluate_tag_int(tag, ctx)?);
                }
                Ok(min_val)
            } else {
                let left = evaluate_tag_int(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_int(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left.min(right))
            }
        }
        Some("max") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                if inputs.is_empty() {
                    return Err(ERROR_EVALUATION_FAILED.create_without_context());
                }
                let mut max_val = i64::MIN;
                for tag in inputs {
                    max_val = max_val.max(evaluate_tag_int(tag, ctx)?);
                }
                Ok(max_val)
            } else {
                let left = evaluate_tag_int(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_int(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left.max(right))
            }
        }
        Some("avg" | "average") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                if inputs.is_empty() {
                    return Err(ERROR_EVALUATION_FAILED.create_without_context());
                }
                let mut sum = 0i64;
                for tag in inputs {
                    sum = sum.wrapping_add(evaluate_tag_int(tag, ctx)?);
                }
                #[allow(clippy::cast_possible_wrap)]
                Ok(sum / (inputs.len() as i64))
            } else {
                Err(ERROR_EVALUATION_FAILED.create_without_context())
            }
        }
        Some("uniform") => {
            let min = evaluate_tag_int(
                compound
                    .get("min")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let max = evaluate_tag_int(
                compound
                    .get("max")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if min > max {
                return Err(ERROR_EVALUATION_FAILED.create_without_context());
            }
            Ok(rand::rng().random_range(min..=max))
        }
        Some("score") => evaluate_score_provider_int(compound, ctx),
        Some("conditional") => {
            let branch = if condition_holds(compound.get("condition"), ctx) {
                "on_true"
            } else {
                "on_false"
            };
            evaluate_tag_int(
                compound
                    .get(branch)
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )
        }
        Some("number_dispatcher") => evaluate_tag_int(
            dispatch(compound, ctx)
                .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
            ctx,
        ),
        Some("weighted_list") => evaluate_tag_int(
            pick_weighted(compound.get("distribution"))
                .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
            ctx,
        ),
        // Vanilla `BinomialDistributionGenerator`: `n` trials with chance `p`.
        Some("binomial") => {
            let n = evaluate_tag_int(
                compound
                    .get("n")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let p = evaluate_tag_float(
                compound
                    .get("p")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let mut rng = rand::rng();
            Ok((0..n).filter(|_| rng.random::<f64>() < p).count() as i64)
        }
        // Vanilla `FromFloat` (`ContextIntProvider.floatToIntSafe`).
        Some("from_float") => {
            let value = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if !value.is_finite() {
                return Err(ERROR_EVALUATION_FAILED.create_without_context());
            }
            #[allow(clippy::cast_possible_truncation)]
            let value = value as i64;
            i32::try_from(value)
                .map(i64::from)
                .map_err(|_| ERROR_EVALUATION_FAILED.create_without_context())
        }
        // Vanilla `ints.EnvironmentAttributeValue`: only attribute types with `toInt` (26.3:
        // `integer`, which no attribute uses), so every vanilla attribute fails.
        Some("environment_attribute") => Err(ERROR_EVALUATION_FAILED.create_without_context()),
        Some("storage") => match storage_number(compound, ctx) {
            #[allow(clippy::cast_possible_truncation)]
            Some(value) => Ok(i64::from(value as i32)),
            None => evaluate_tag_int(
                compound
                    .get("fallback")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            ),
        },
        _ => compound.get("value").map_or_else(
            || Err(ERROR_EVALUATION_FAILED.create_without_context()),
            |val_tag| evaluate_tag_int(val_tag, ctx),
        ),
    }
}

fn resolve_float_provider_id(id: &str, ctx: &ComputeContext) -> Result<f64, CommandSyntaxError> {
    if ctx.depth.get() >= MAX_PROVIDER_DEPTH {
        return Err(ERROR_EVALUATION_FAILED.create_without_context());
    }

    let tag = ctx
        .datapack_manager
        .and_then(|dm| {
            dm.get_context_float_provider(id).or_else(|| {
                if id.contains(':') {
                    None
                } else {
                    dm.get_context_float_provider(&format!("minecraft:{id}"))
                }
            })
        })
        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?;

    ctx.depth.set(ctx.depth.get() + 1);
    let res = evaluate_tag_float(&tag, ctx);
    ctx.depth.set(ctx.depth.get() - 1);
    res
}

fn evaluate_tag_float(tag: &NbtTag, ctx: &ComputeContext) -> Result<f64, CommandSyntaxError> {
    match tag {
        NbtTag::Byte(b) => Ok(f64::from(*b)),
        NbtTag::Short(s) => Ok(f64::from(*s)),
        NbtTag::Int(i) => Ok(f64::from(*i)),
        NbtTag::Long(l) =>
        {
            #[allow(clippy::cast_precision_loss)]
            Ok(*l as f64)
        }
        NbtTag::Float(f) => Ok(f64::from(*f)),
        NbtTag::Double(d) => Ok(*d),
        NbtTag::String(s) => s
            .parse::<f64>()
            .map_or_else(|_| resolve_float_provider_id(s, ctx), Ok),
        NbtTag::Compound(compound) => evaluate_compound_float(compound, ctx),
        _ => Err(ERROR_EVALUATION_FAILED.create_without_context()),
    }
}

#[allow(clippy::too_many_lines, clippy::match_same_arms)]
fn evaluate_compound_float(
    compound: &NbtCompound,
    ctx: &ComputeContext,
) -> Result<f64, CommandSyntaxError> {
    let op_type = compound
        .get_string("type")
        .map(|s| s.strip_prefix("minecraft:").unwrap_or(s));

    match op_type {
        Some("constant") => compound.get("value").map_or_else(
            || Err(ERROR_EVALUATION_FAILED.create_without_context()),
            |val_tag| evaluate_tag_float(val_tag, ctx),
        ),
        Some("add" | "sum") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                let mut sum = 0.0;
                for tag in inputs {
                    sum += evaluate_tag_float(tag, ctx)?;
                }
                Ok(sum)
            } else {
                let left = evaluate_tag_float(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_float(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left + right)
            }
        }
        Some("sub") => {
            let left = evaluate_tag_float(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_float(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(left - right)
        }
        Some("mul" | "product") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                let mut prod = 1.0;
                for tag in inputs {
                    prod *= evaluate_tag_float(tag, ctx)?;
                }
                Ok(prod)
            } else {
                let left = evaluate_tag_float(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_float(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left * right)
            }
        }
        Some("div") => {
            let left = evaluate_tag_float(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_float(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0.0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            Ok(left / right)
        }
        Some("floor_div") => {
            let left = evaluate_tag_float(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_float(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0.0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            Ok((left / right).floor())
        }
        Some("floor_mod") => {
            let left = evaluate_tag_float(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_float(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0.0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            Ok(((left % right) + right) % right)
        }
        Some("mod") => {
            let left = evaluate_tag_float(
                compound
                    .get("left")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let right = evaluate_tag_float(
                compound
                    .get("right")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if right == 0.0 {
                return Err(ERROR_DIV_BY_ZERO.create_without_context());
            }
            Ok(left % right)
        }
        Some("pow") => {
            let base = evaluate_tag_float(
                compound
                    .get("base")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let exponent = evaluate_tag_float(
                compound
                    .get("exponent")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if base == 0.0 && exponent == 0.0 {
                return Err(ERROR_POW_ZERO_ZERO.create_without_context());
            }
            Ok(base.powf(exponent))
        }
        Some("abs") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.abs())
        }
        Some("negate") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(-input)
        }
        Some("min") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                if inputs.is_empty() {
                    return Err(ERROR_EVALUATION_FAILED.create_without_context());
                }
                let mut min_val = f64::INFINITY;
                for tag in inputs {
                    min_val = min_val.min(evaluate_tag_float(tag, ctx)?);
                }
                Ok(min_val)
            } else {
                let left = evaluate_tag_float(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_float(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left.min(right))
            }
        }
        Some("max") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                if inputs.is_empty() {
                    return Err(ERROR_EVALUATION_FAILED.create_without_context());
                }
                let mut max_val = f64::NEG_INFINITY;
                for tag in inputs {
                    max_val = max_val.max(evaluate_tag_float(tag, ctx)?);
                }
                Ok(max_val)
            } else {
                let left = evaluate_tag_float(
                    compound
                        .get("left")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                let right = evaluate_tag_float(
                    compound
                        .get("right")
                        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                    ctx,
                )?;
                Ok(left.max(right))
            }
        }
        Some("avg" | "average") => {
            if let Some(NbtTag::List(inputs)) = compound.get("inputs") {
                if inputs.is_empty() {
                    return Err(ERROR_EVALUATION_FAILED.create_without_context());
                }
                let mut sum = 0.0;
                for tag in inputs {
                    sum += evaluate_tag_float(tag, ctx)?;
                }
                #[allow(clippy::cast_precision_loss)]
                Ok(sum / (inputs.len() as f64))
            } else {
                Err(ERROR_EVALUATION_FAILED.create_without_context())
            }
        }
        Some("uniform") => {
            let min = evaluate_tag_float(
                compound
                    .get("min")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            let max = evaluate_tag_float(
                compound
                    .get("max")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if min > max {
                return Err(ERROR_EVALUATION_FAILED.create_without_context());
            }
            Ok(rand::rng().random_range(min..=max))
        }
        Some("sqrt") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            if input < 0.0 {
                return Err(ERROR_EVALUATION_FAILED.create_without_context());
            }
            Ok(input.sqrt())
        }
        Some("sin") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.sin())
        }
        Some("cos") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.cos())
        }
        Some("ceil") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.ceil())
        }
        Some("floor") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.floor())
        }
        Some("round") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.round())
        }
        Some("truncate") => {
            let input = evaluate_tag_float(
                compound
                    .get("input")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )?;
            Ok(input.trunc())
        }
        Some("from_int") => {
            let input = compound
                .get("input")
                .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?;
            #[allow(clippy::cast_precision_loss)]
            Ok(evaluate_tag_int(input, ctx)? as f64)
        }
        Some("score") => evaluate_score_provider_float(compound, ctx),
        Some("conditional") => {
            let branch = if condition_holds(compound.get("condition"), ctx) {
                "on_true"
            } else {
                "on_false"
            };
            evaluate_tag_float(
                compound
                    .get(branch)
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            )
        }
        Some("number_dispatcher") => evaluate_tag_float(
            dispatch(compound, ctx)
                .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
            ctx,
        ),
        Some("weighted_list") => evaluate_tag_float(
            pick_weighted(compound.get("distribution"))
                .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
            ctx,
        ),
        // Vanilla `Length`: the euclidean length of `inputs`.
        Some("length") => {
            let Some(NbtTag::List(inputs)) = compound.get("inputs") else {
                return Err(ERROR_EVALUATION_FAILED.create_without_context());
            };
            let mut sum = 0.0;
            for tag in inputs {
                let value = evaluate_tag_float(tag, ctx)?;
                sum += value * value;
            }
            Ok(f64::sqrt(sum))
        }
        Some("environment_attribute") => environment_attribute_float(compound, ctx),
        // Vanilla `EnchantmentLevelProvider`: `amount` at `ENCHANTMENT_LEVEL`, which /compute
        // never has, so level 0.
        Some("enchantment_level") => compound
            .get("amount")
            .and_then(|amount| level_based_value(amount, 0))
            .map(f64::from)
            .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context()),
        Some("storage") => match storage_number(compound, ctx) {
            Some(value) => Ok(value),
            None => evaluate_tag_float(
                compound
                    .get("fallback")
                    .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?,
                ctx,
            ),
        },
        _ => compound.get("value").map_or_else(
            || Err(ERROR_EVALUATION_FAILED.create_without_context()),
            |val_tag| evaluate_tag_float(val_tag, ctx),
        ),
    }
}

fn evaluate_int(
    provider: &ProviderArg,
    ctx: &ComputeContext,
) -> Result<(i64, Option<String>), CommandSyntaxError> {
    match provider {
        #[allow(clippy::cast_possible_truncation)]
        ProviderArg::Number(n) => Ok((*n as i64, None)),
        ProviderArg::Nbt(compound) => {
            let val = evaluate_compound_int(compound, ctx)?;
            Ok((val, None))
        }
        ProviderArg::Id(id) => {
            let id_str = id.to_string();
            let val = resolve_int_provider_id(&id_str, ctx)?;
            Ok((val, Some(id_str)))
        }
    }
}

fn evaluate_float(
    provider: &ProviderArg,
    ctx: &ComputeContext,
) -> Result<(f64, Option<String>), CommandSyntaxError> {
    match provider {
        ProviderArg::Number(n) => Ok((*n, None)),
        ProviderArg::Nbt(compound) => {
            let val = evaluate_compound_float(compound, ctx)?;
            Ok((val, None))
        }
        ProviderArg::Id(id) => {
            let id_str = id.to_string();
            let val = resolve_float_provider_id(&id_str, ctx)?;
            Ok((val, Some(id_str)))
        }
    }
}

struct ComputeIntegerExecutor {
    target_type: TargetType,
}

impl CommandExecutor for ComputeIntegerExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let provider = ProviderArgumentType::get(context, ARG_INT_PROVIDER)?;
        let ctx = build_context(context, self.target_type)?;

        let (value, name) = evaluate_int(provider, &ctx)?;
        #[allow(clippy::cast_possible_truncation)]
        let result = value as i32;

        let msg = name.map_or_else(
            || {
                TextComponent::translate_cross(
                    translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_EXACT,
                    translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_EXACT,
                    [TextComponent::text(result.to_string())],
                )
            },
            |name| {
                TextComponent::translate_cross(
                    translation::java::COMMANDS_COMPUTE_RESULT_NAMED_EXACT,
                    translation::java::COMMANDS_COMPUTE_RESULT_NAMED_EXACT,
                    [
                        TextComponent::text(name),
                        TextComponent::text(result.to_string()),
                    ],
                )
            },
        );

        context.source.send_feedback(msg, false);
        Ok(result)
    }
}

struct ComputeFloatExecutor {
    target_type: TargetType,
    has_scale: bool,
}

impl CommandExecutor for ComputeFloatExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let provider = ProviderArgumentType::get(context, ARG_FLOAT_PROVIDER)?;
        let scale = if self.has_scale {
            DoubleArgumentType::get(context, ARG_SCALE)?
        } else {
            1.0
        };

        let ctx = build_context(context, self.target_type)?;
        let (raw_value, name) = evaluate_float(provider, &ctx)?;

        if raw_value.is_nan() || raw_value.is_infinite() {
            let msg = name.as_deref().map_or_else(
                || {
                    TextComponent::translate_cross(
                        translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_INVALID,
                        translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_INVALID,
                        [TextComponent::text(raw_value.to_string())],
                    )
                },
                |name| {
                    TextComponent::translate_cross(
                        translation::java::COMMANDS_COMPUTE_RESULT_NAMED_INVALID,
                        translation::java::COMMANDS_COMPUTE_RESULT_NAMED_INVALID,
                        [
                            TextComponent::text(name.to_string()),
                            TextComponent::text(raw_value.to_string()),
                        ],
                    )
                },
            );
            context.source.send_feedback(msg, false);
            return Err(ERROR_EVALUATION_FAILED.create_without_context());
        }

        let scaled = raw_value * scale;
        #[allow(clippy::cast_possible_truncation)]
        let rounded = scaled.floor() as i32;
        let is_exact = scaled == f64::from(rounded);

        let msg = match (name, is_exact) {
            (Some(name), true) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_EXACT,
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_EXACT,
                [
                    TextComponent::text(name),
                    TextComponent::text(scaled.to_string()),
                ],
            ),
            (Some(name), false) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_ROUNDED,
                translation::java::COMMANDS_COMPUTE_RESULT_NAMED_ROUNDED,
                [
                    TextComponent::text(name),
                    TextComponent::text(scaled.to_string()),
                    TextComponent::text(rounded.to_string()),
                ],
            ),
            (None, true) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_EXACT,
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_EXACT,
                [TextComponent::text(scaled.to_string())],
            ),
            (None, false) => TextComponent::translate_cross(
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_ROUNDED,
                translation::java::COMMANDS_COMPUTE_RESULT_UNNAMED_ROUNDED,
                [
                    TextComponent::text(scaled.to_string()),
                    TextComponent::text(rounded.to_string()),
                ],
            ),
        };

        context.source.send_feedback(msg, false);
        Ok(rounded)
    }
}

struct ContextIntProviderSuggestionProvider;

impl SuggestionProvider for ContextIntProviderSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        if let Some(server) = context.source.server.as_ref() {
            for name in server.datapack_manager.get_context_int_provider_names() {
                builder = builder.suggest(name);
            }
        }
        builder.build()
    }
}

struct ContextFloatProviderSuggestionProvider;

impl SuggestionProvider for ContextFloatProviderSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        if let Some(server) = context.source.server.as_ref() {
            for name in server.datapack_manager.get_context_float_provider_names() {
                builder = builder.suggest(name);
            }
        }
        builder.build()
    }
}

fn add_provider_nodes<B: ArgumentBuilder>(builder: B, target_type: TargetType) -> B {
    builder
        .then(
            literal("integer").then(
                argument(
                    ARG_INT_PROVIDER,
                    ClientParsed::new(
                        ProviderArgumentType,
                        JavaClientArgumentType::ContextIntProvider(target_type.context_set()),
                    ),
                )
                .suggests(ContextIntProviderSuggestionProvider)
                .executes(ComputeIntegerExecutor { target_type }),
            ),
        )
        .then(
            literal("float").then(
                argument(
                    ARG_FLOAT_PROVIDER,
                    ClientParsed::new(
                        ProviderArgumentType,
                        JavaClientArgumentType::ContextFloatProvider(target_type.context_set()),
                    ),
                )
                .suggests(ContextFloatProviderSuggestionProvider)
                .executes(ComputeFloatExecutor {
                    target_type,
                    has_scale: false,
                })
                .then(
                    argument(
                        ARG_SCALE,
                        // Vanilla's scale is a float.
                        ClientParsed::new(
                            DoubleArgumentType::any(),
                            JavaClientArgumentType::Float {
                                min: None,
                                max: None,
                            },
                        ),
                    )
                    .executes(ComputeFloatExecutor {
                        target_type,
                        has_scale: true,
                    }),
                ),
            ),
        )
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let default_node = add_provider_nodes(literal("default"), TargetType::Default);
    let block_arg = add_provider_nodes(argument(ARG_POS, BlockPosArgumentType), TargetType::Block);
    let block_node = literal("block").then(block_arg);
    let entity_arg = add_provider_nodes(
        argument(ARG_TARGET, EntityArgumentType::Entity),
        TargetType::Entity,
    );
    let entity_node = literal("entity").then(entity_arg);

    dispatcher.register(
        command("compute", DESCRIPTION)
            .requires(PERMISSION)
            .then(default_node)
            .then(block_node)
            .then(entity_node),
    );
}

/// Vanilla `floats.EnvironmentAttributeValue`: the attribute at the origin through
/// `AttributeType.toFloat` (`float`, `angle_degrees`, `integer`; other types fail).
fn environment_attribute_float(
    compound: &NbtCompound,
    ctx: &ComputeContext,
) -> Result<f64, CommandSyntaxError> {
    use pumpkin_data::environment_attribute::{EnvironmentAttribute, EnvironmentAttributeType};
    let attribute = compound
        .get_string("attribute")
        .and_then(EnvironmentAttribute::from_name)
        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?;
    if !matches!(
        attribute.attribute_type(),
        EnvironmentAttributeType::Float
            | EnvironmentAttributeType::AngleDegrees
            | EnvironmentAttributeType::Integer
    ) {
        return Err(ERROR_EVALUATION_FAILED.create_without_context());
    }
    let world = ctx
        .source
        .world
        .as_ref()
        .ok_or_else(|| ERROR_EVALUATION_FAILED.create_without_context())?;
    let pos = BlockPos::floored_v(ctx.source.position);
    Ok(f64::from(
        world
            .environment_attributes()
            .get_value_f32(attribute, &pos),
    ))
}

/// Vanilla `LevelBasedValue.calculate` read from its NBT form: a number (`constant`),
/// `linear`, `clamped`, `fraction`, `levels_squared`, `lookup` or `exponent`.
fn level_based_value(tag: &NbtTag, level: i32) -> Option<f32> {
    let number = |tag: &NbtTag| -> Option<f32> {
        match tag {
            NbtTag::Byte(v) => Some(f32::from(*v)),
            NbtTag::Short(v) => Some(f32::from(*v)),
            #[allow(clippy::cast_precision_loss)]
            NbtTag::Int(v) => Some(*v as f32),
            #[allow(clippy::cast_precision_loss)]
            NbtTag::Long(v) => Some(*v as f32),
            NbtTag::Float(v) => Some(*v),
            #[allow(clippy::cast_possible_truncation)]
            NbtTag::Double(v) => Some(*v as f32),
            _ => None,
        }
    };
    if let Some(value) = number(tag) {
        return Some(value);
    }
    let NbtTag::Compound(compound) = tag else {
        return None;
    };
    let field = |name: &str| compound.get(name);
    let kind = compound.get_string("type")?;
    #[allow(clippy::cast_precision_loss)]
    Some(match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "linear" => {
            number(field("base")?)? + number(field("per_level_above_first")?)? * (level - 1) as f32
        }
        "clamped" => {
            let (min, max) = (number(field("min")?)?, number(field("max")?)?);
            level_based_value(field("value")?, level)?.clamp(min, max)
        }
        "fraction" => {
            let denominator = level_based_value(field("denominator")?, level)?;
            if denominator == 0.0 {
                0.0
            } else {
                level_based_value(field("numerator")?, level)? / denominator
            }
        }
        "levels_squared" => (level.wrapping_mul(level)) as f32 + number(field("added")?)?,
        "lookup" => {
            let Some(NbtTag::List(values)) = field("values") else {
                return None;
            };
            // `level - 1` out of range below (level 0) throws in vanilla.
            if level <= values.len() as i32 {
                number(values.get(usize::try_from(level - 1).ok()?)?)?
            } else {
                level_based_value(field("fallback")?, level)?
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        "exponent" => f64::from(level_based_value(field("base")?, level)?)
            .powf(f64::from(level_based_value(field("power")?, level)?))
            as f32,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn parse_compute() {
        let mut dispatcher = CommandDispatcher::new();
        let registry = PermissionRegistry::default();
        register(&mut dispatcher, &registry);

        let source = Arc::new(CommandSource::dummy());

        let res = dispatcher.parse_input("compute default integer 42", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute default float 3.14", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute default float 3.14 2.0", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute block ~ ~ ~ integer 42", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute block ~ ~ ~ float 3.14", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute block ~ ~ ~ float 3.14 2.0", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute entity @s integer 42", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute entity @s float 3.14", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input("compute entity @s float 3.14 2.0", &source);
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input(
            "compute default integer {type:\"constant\",value:5}",
            &source,
        );
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let res = dispatcher.parse_input(
            "compute default float {type:\"add\",left:1.5,right:2.5} 1.0",
            &source,
        );
        assert!(res.errors.is_empty(), "{:?}", res.errors);
    }

    fn parse_compound(snbt: &str) -> NbtCompound {
        let tag = SnbtParser::parse_for_commands(&mut StringReader::new(snbt)).unwrap();
        match tag {
            NbtTag::Compound(c) => c,
            _ => panic!("Expected compound"),
        }
    }

    #[test]
    fn evaluate_int_works() {
        let source = CommandSource::dummy();
        let ctx = ComputeContext {
            source: &source,
            target_type: TargetType::Default,
            block_pos: None,
            target_entity: None,
            datapack_manager: None,
            depth: Cell::new(0),
        };

        let c = parse_compound("{type:\"constant\",value:42}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 42);

        let c = parse_compound("{type:\"add\",left:10,right:32}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 42);

        let c = parse_compound("{type:\"add\",inputs:[1,2,3,4]}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 10);

        let c = parse_compound("{type:\"sub\",left:50,right:8}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 42);

        let c = parse_compound("{type:\"mul\",left:6,right:7}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 42);

        let c = parse_compound("{type:\"mul\",inputs:[2,3,4]}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 24);

        let c = parse_compound("{type:\"div\",left:84,right:2}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 42);

        let c = parse_compound("{type:\"div\",left:84,right:0}");
        assert!(evaluate_compound_int(&c, &ctx).is_err());

        let c = parse_compound("{type:\"floor_div\",left:7,right:2}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 3);

        let c = parse_compound("{type:\"floor_mod\",left:-1,right:5}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 4);

        let c = parse_compound("{type:\"mod\",left:17,right:5}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 2);

        let c = parse_compound("{type:\"pow\",base:2,exponent:3}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 8);

        let c = parse_compound("{type:\"pow\",base:0,exponent:0}");
        assert!(evaluate_compound_int(&c, &ctx).is_err());

        let c = parse_compound("{type:\"abs\",input:-15}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 15);

        let c = parse_compound("{type:\"negate\",input:42}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), -42);

        let c = parse_compound("{type:\"min\",inputs:[10,5,20]}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 5);

        let c = parse_compound("{type:\"max\",inputs:[10,5,20]}");
        assert_eq!(evaluate_compound_int(&c, &ctx).unwrap(), 20);
    }

    #[test]
    fn evaluate_float_works() {
        let source = CommandSource::dummy();
        let ctx = ComputeContext {
            source: &source,
            target_type: TargetType::Default,
            block_pos: None,
            target_entity: None,
            datapack_manager: None,
            depth: Cell::new(0),
        };

        let c = parse_compound("{type:\"constant\",value:3.5}");
        assert!((evaluate_compound_float(&c, &ctx).unwrap() - 3.5).abs() < 1e-6);

        let c = parse_compound("{type:\"add\",left:1.5,right:2.0}");
        assert!((evaluate_compound_float(&c, &ctx).unwrap() - 3.5).abs() < 1e-6);

        let c = parse_compound("{type:\"sub\",left:5.5,right:2.0}");
        assert!((evaluate_compound_float(&c, &ctx).unwrap() - 3.5).abs() < 1e-6);

        let c = parse_compound("{type:\"mul\",left:2.0,right:3.5}");
        assert!((evaluate_compound_float(&c, &ctx).unwrap() - 7.0).abs() < 1e-6);

        let c = parse_compound("{type:\"div\",left:7.0,right:2.0}");
        assert!((evaluate_compound_float(&c, &ctx).unwrap() - 3.5).abs() < 1e-6);

        let c = parse_compound("{type:\"div\",left:7.0,right:0.0}");
        assert!(evaluate_compound_float(&c, &ctx).is_err());

        let c = parse_compound("{type:\"pow\",base:0.0,exponent:0.0}");
        assert!(evaluate_compound_float(&c, &ctx).is_err());

        let c = parse_compound("{type:\"sqrt\",input:16.0}");
        assert!((evaluate_compound_float(&c, &ctx).unwrap() - 4.0).abs() < 1e-6);

        let c = parse_compound("{type:\"ceil\",input:3.2}");
        assert_eq!(evaluate_compound_float(&c, &ctx).unwrap(), 4.0);

        let c = parse_compound("{type:\"floor\",input:3.8}");
        assert_eq!(evaluate_compound_float(&c, &ctx).unwrap(), 3.0);

        let c = parse_compound("{type:\"round\",input:3.5}");
        assert_eq!(evaluate_compound_float(&c, &ctx).unwrap(), 4.0);

        let c = parse_compound("{type:\"truncate\",input:3.8}");
        assert_eq!(evaluate_compound_float(&c, &ctx).unwrap(), 3.0);

        let c = parse_compound("{type:\"from_int\",input:42}");
        assert_eq!(evaluate_compound_float(&c, &ctx).unwrap(), 42.0);
    }

    #[test]
    fn datapack_providers() {
        let dm = DatapackManager::new();
        dm.insert_context_int_provider(
            "my_pack:calc_base".to_string(),
            NbtTag::Compound(parse_compound("{type:\"constant\",value:20}")),
        );
        dm.insert_context_int_provider(
            "my_pack:calc_add".to_string(),
            NbtTag::Compound(parse_compound(
                "{type:\"add\",left:\"my_pack:calc_base\",right:22}",
            )),
        );
        dm.insert_context_float_provider(
            "my_pack:float_calc".to_string(),
            NbtTag::Compound(parse_compound("{type:\"add\",left:2.5,right:3.5}")),
        );

        let source = CommandSource::dummy();
        let ctx = ComputeContext {
            source: &source,
            target_type: TargetType::Default,
            block_pos: None,
            target_entity: None,
            datapack_manager: Some(&dm),
            depth: Cell::new(0),
        };

        let arg_int = ProviderArg::Id(Identifier::parse("my_pack:calc_add").unwrap());
        let (val, name) = evaluate_int(&arg_int, &ctx).unwrap();
        assert_eq!(val, 42);
        assert_eq!(name.as_deref(), Some("my_pack:calc_add"));

        let arg_float = ProviderArg::Id(Identifier::parse("my_pack:float_calc").unwrap());
        let (val, name) = evaluate_float(&arg_float, &ctx).unwrap();
        assert!((val - 6.0).abs() < 1e-6);
        assert_eq!(name.as_deref(), Some("my_pack:float_calc"));

        // Circular reference detection
        dm.insert_context_int_provider(
            "my_pack:loop_a".to_string(),
            NbtTag::Compound(parse_compound(
                "{type:\"add\",left:\"my_pack:loop_b\",right:1}",
            )),
        );
        dm.insert_context_int_provider(
            "my_pack:loop_b".to_string(),
            NbtTag::Compound(parse_compound(
                "{type:\"add\",left:\"my_pack:loop_a\",right:1}",
            )),
        );
        let arg_loop = ProviderArg::Id(Identifier::parse("my_pack:loop_a").unwrap());
        assert!(evaluate_int(&arg_loop, &ctx).is_err());
    }
}
