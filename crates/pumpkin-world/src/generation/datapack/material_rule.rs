//! Material rules (vanilla 26.4 `worldgen/material_rule` and `worldgen/material_condition`)
//! compiled from JSON into the structures the surface builder runs.

use std::collections::HashSet;

use pumpkin_data::{
    biome::Biome,
    material_rule::{
        AboveYMaterialCondition, BadLandsMaterialRule, BiomeMaterialCondition, BlockMaterialRule,
        ConditionMaterialRule, HoleMaterialCondition, MaterialCondition, MaterialRule,
        NoiseThresholdMaterialCondition, NotMaterialCondition, OreVeinKind, OreVeinMaterialRule,
        SequenceMaterialRule, StoneDepthMaterialCondition, SurfaceMaterialCondition,
        VerticalGradientMaterialCondition, WaterMaterialCondition,
    },
    tag::{RegistryKey, get_tag_values},
};
use pumpkin_util::{
    math::{java_string_hash, vertical_surface_type::VerticalSurfaceType},
    y_offset::{AboveBottom, Absolute, BelowTop, RelativeToSeaLevel, YOffset},
};
use serde_json::{Map, Value};

use super::{
    WorldgenData, block_state,
    density_function::{AnchorContext, compile_vein_router, full_id},
    noise::NoiseResolver,
};

type Result<T> = std::result::Result<T, String>;

const IRON_DENSITY: &str = "minecraft:overworld/ore_vein/iron_density";
const COPPER_DENSITY: &str = "minecraft:overworld/ore_vein/copper_density";
const RICHNESS: &str = "minecraft:overworld/ore_vein/richness";
const FILLER_GAP: &str = "minecraft:overworld/ore_vein/gap";

/// Compiles a noise settings `material_rule` (a rule id or an inline rule).
pub fn compile(
    data: &WorldgenData,
    rule: &Value,
    anchors: AnchorContext,
    noises: &mut NoiseResolver,
) -> Result<&'static MaterialRule> {
    let mut compiler = Compiler {
        data,
        anchors,
        noises,
        resolving: Vec::new(),
    };
    Ok(leak(compiler.rule(rule)?))
}

/// Whether a rule uses vanilla's iron or copper vein (which run on the router's ore vein
/// functions).
#[must_use]
pub fn has_vanilla_ore_veins(rule: &MaterialRule) -> bool {
    match rule {
        MaterialRule::Sequence(sequence) => sequence.sequence.iter().any(has_vanilla_ore_veins),
        MaterialRule::Condition(condition) => has_vanilla_ore_veins(condition.then_run),
        MaterialRule::OreVein(vein) => matches!(vein.kind, OreVeinKind::Iron | OreVeinKind::Copper),
        MaterialRule::Block(_) | MaterialRule::Badlands(_) => false,
    }
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

fn field<'v>(object: &'v Map<String, Value>, name: &str) -> Result<&'v Value> {
    object
        .get(name)
        .ok_or_else(|| format!("missing \"{name}\""))
}

fn int_field(object: &Map<String, Value>, name: &str) -> Result<i32> {
    field(object, name)?
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| format!("\"{name}\" is not an integer"))
}

fn bool_field(object: &Map<String, Value>, name: &str) -> Result<bool> {
    field(object, name)?
        .as_bool()
        .ok_or_else(|| format!("\"{name}\" is not a boolean"))
}

fn number_field(object: &Map<String, Value>, name: &str) -> Result<f64> {
    field(object, name)?
        .as_f64()
        .ok_or_else(|| format!("\"{name}\" is not a number"))
}

fn string_field<'v>(object: &'v Map<String, Value>, name: &str) -> Result<&'v str> {
    field(object, name)?
        .as_str()
        .ok_or_else(|| format!("\"{name}\" is not a string"))
}

/// Vanilla `Codec.intRange(-20, 20)` for `surface_depth_multiplier`.
fn depth_multiplier(object: &Map<String, Value>) -> Result<i32> {
    let value = int_field(object, "surface_depth_multiplier")?;
    if (-20..=20).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "surface_depth_multiplier {value} is outside [-20, 20]"
        ))
    }
}

/// Vanilla `VerticalAnchor.CODEC`: one key naming the type, an offset in the dimension range.
fn anchor(value: &Value) -> Result<YOffset> {
    let object = value
        .as_object()
        .filter(|object| object.len() == 1)
        .ok_or("vertical anchor is not an object with one key")?;
    let (kind, offset) = object.iter().next().ok_or("empty vertical anchor")?;
    let offset = offset
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .filter(|v| (-2032..=2031).contains(v))
        .ok_or_else(|| format!("vertical anchor offset {offset} is not in [-2032, 2031]"))?;
    Ok(match kind.as_str() {
        "absolute" => YOffset::Absolute(Absolute { absolute: offset }),
        "above_bottom" => YOffset::AboveBottom(AboveBottom {
            above_bottom: offset,
        }),
        "below_top" => YOffset::BelowTop(BelowTop { below_top: offset }),
        "relative_to_sea_level" => YOffset::RelativeToSeaLevel(RelativeToSeaLevel {
            relative_to_sea_level: offset,
        }),
        other => return Err(format!("unknown vertical anchor type {other}")),
    })
}

/// Vanilla `RegistryCodecs.holderSet(BIOME)`: a biome id, a `#tag` or a list of ids.
fn biomes(value: &Value) -> Result<Vec<&'static Biome>> {
    let biome = |id: &str| -> Result<&'static Biome> {
        let id = full_id(id);
        id.strip_prefix("minecraft:")
            .and_then(Biome::from_name)
            .ok_or_else(|| format!("unknown biome {id}"))
    };
    match value {
        Value::String(id) => {
            if let Some(tag) = id.strip_prefix('#') {
                let tag = full_id(tag);
                let values = get_tag_values(RegistryKey::WorldgenBiome, &tag)
                    .ok_or_else(|| format!("unknown biome tag #{tag}"))?;
                values.iter().map(|id| biome(id)).collect()
            } else {
                Ok(vec![biome(id)?])
            }
        }
        Value::Array(ids) => ids
            .iter()
            .map(|id| {
                id.as_str()
                    .ok_or("biome is not a string")
                    .map_err(String::from)
                    .and_then(biome)
            })
            .collect(),
        _ => Err("biome_is is not a biome, tag or list".into()),
    }
}

/// Vanilla `RandomSupport.seedFromHashOf` of a full id: the md5 halves.
fn md5_halves(id: &str) -> (u64, u64) {
    let bytes = md5::compute(id.as_bytes());
    (
        u64::from_be_bytes(bytes[0..8].try_into().unwrap_or_default()),
        u64::from_be_bytes(bytes[8..16].try_into().unwrap_or_default()),
    )
}

struct Compiler<'a> {
    data: &'a WorldgenData,
    anchors: AnchorContext,
    noises: &'a mut NoiseResolver,
    /// References being resolved, to report cycles.
    resolving: Vec<String>,
}

impl Compiler<'_> {
    /// Follows a holder reference: returns the referenced JSON, or the value itself when inline.
    fn deref(&self, registry: &str, value: &Value) -> Result<Option<(String, Value)>> {
        let Some(id) = value.as_str() else {
            return Ok(None);
        };
        let id = full_id(id);
        if self.resolving.contains(&id) {
            return Err(format!("{registry} {id} references itself"));
        }
        let entry = self
            .data
            .get(registry, &id)
            .ok_or_else(|| format!("unknown {registry} {id}"))?
            .clone();
        Ok(Some((id, entry)))
    }

    fn rule(&mut self, value: &Value) -> Result<MaterialRule> {
        if let Some((id, entry)) = self.deref("material_rule", value)? {
            self.resolving.push(id.clone());
            let rule = self.rule(&entry).map_err(|err| format!("{id}: {err}"));
            self.resolving.pop();
            return rule;
        }
        let object = value.as_object().ok_or("rule is not an object or id")?;
        let kind = full_id(string_field(object, "type")?);
        Ok(match kind.as_str() {
            "minecraft:block" => MaterialRule::Block(BlockMaterialRule {
                result_state: block_state(field(object, "result_state")?)?,
            }),
            "minecraft:bandlands" => MaterialRule::Badlands(BadLandsMaterialRule),
            "minecraft:sequence" => {
                let rules = field(object, "sequence")?
                    .as_array()
                    .ok_or("\"sequence\" is not a list")?
                    .iter()
                    .map(|rule| self.rule(rule))
                    .collect::<Result<Vec<_>>>()?;
                MaterialRule::Sequence(SequenceMaterialRule {
                    sequence: Box::leak(rules.into_boxed_slice()),
                })
            }
            "minecraft:condition" => {
                let if_true = self.condition(field(object, "if_true")?)?;
                let then_run = self.rule(field(object, "then_run")?)?;
                MaterialRule::Condition(ConditionMaterialRule {
                    if_true,
                    then_run: leak(then_run),
                })
            }
            "minecraft:ore_vein" => MaterialRule::OreVein(self.ore_vein(object)?),
            other => return Err(format!("unknown material rule type {other}")),
        })
    }

    fn ore_vein(&mut self, object: &Map<String, Value>) -> Result<OreVeinMaterialRule> {
        let raw_ore_chance = number_field(object, "raw_ore_chance")? as f32;
        if !(0.0..=1.0).contains(&raw_ore_chance) {
            return Err(format!("raw_ore_chance {raw_ore_chance} is outside [0, 1]"));
        }
        let density = field(object, "density")?;
        let richness = field(object, "richness")?;
        let filler_gap = field(object, "filler_gap")?;
        let id = |value: &Value| value.as_str().map(full_id);
        let vanilla_kind = match id(density).as_deref() {
            Some(IRON_DENSITY) => Some(OreVeinKind::Iron),
            Some(COPPER_DENSITY) => Some(OreVeinKind::Copper),
            _ => None,
        }
        .filter(|_| {
            id(richness).as_deref() == Some(RICHNESS)
                && id(filler_gap).as_deref() == Some(FILLER_GAP)
        })
        .filter(|kind| {
            let density = if *kind == OreVeinKind::Iron {
                IRON_DENSITY
            } else {
                COPPER_DENSITY
            };
            [density, RICHNESS, FILLER_GAP]
                .iter()
                .all(|id| unchanged_closure(self.data, id))
        });
        let kind = match vanilla_kind {
            Some(kind) => kind,
            None => OreVeinKind::Custom(compile_vein_router(
                self.data,
                self.anchors,
                [density, richness, filler_gap],
                self.noises,
            )?),
        };
        Ok(OreVeinMaterialRule {
            ore_block: block_state(field(object, "ore_block")?)?,
            raw_ore_block: block_state(field(object, "raw_ore_block")?)?,
            filler_block: block_state(field(object, "filler_block")?)?,
            raw_ore_chance,
            kind,
        })
    }

    fn condition(&mut self, value: &Value) -> Result<MaterialCondition> {
        if let Some((id, entry)) = self.deref("material_condition", value)? {
            self.resolving.push(id.clone());
            let condition = self.condition(&entry).map_err(|err| format!("{id}: {err}"));
            self.resolving.pop();
            return condition;
        }
        let object = value
            .as_object()
            .ok_or("condition is not an object or id")?;
        let kind = full_id(string_field(object, "type")?);
        Ok(match kind.as_str() {
            "minecraft:biome" => MaterialCondition::Biome(BiomeMaterialCondition {
                biome_is: Box::leak(biomes(field(object, "biome_is")?)?.into_boxed_slice()),
            }),
            "minecraft:noise_threshold" => {
                let noise = full_id(string_field(object, "noise")?);
                MaterialCondition::NoiseThreshold(NoiseThresholdMaterialCondition {
                    noise: self.noises.resolve(&noise)?,
                    min_threshold: number_field(object, "min_threshold")?,
                    max_threshold: number_field(object, "max_threshold")?,
                    is_3d: match object.get("is_3d") {
                        None => false,
                        Some(value) => value.as_bool().ok_or("\"is_3d\" is not a boolean")?,
                    },
                })
            }
            "minecraft:vertical_gradient" => {
                let random_name = full_id(string_field(object, "random_name")?);
                let (random_lo, random_hi) = md5_halves(&random_name);
                MaterialCondition::VerticalGradient(VerticalGradientMaterialCondition {
                    random_lo,
                    random_hi,
                    name_hash: java_string_hash(&random_name),
                    true_at_and_below: anchor(field(object, "true_at_and_below")?)?,
                    false_at_and_above: anchor(field(object, "false_at_and_above")?)?,
                })
            }
            "minecraft:y_above" => MaterialCondition::YAbove(AboveYMaterialCondition {
                anchor: anchor(field(object, "anchor")?)?,
                surface_depth_multiplier: depth_multiplier(object)?,
                add_stone_depth: bool_field(object, "add_stone_depth")?,
            }),
            "minecraft:water" => MaterialCondition::Water(WaterMaterialCondition {
                offset: int_field(object, "offset")?,
                surface_depth_multiplier: depth_multiplier(object)?,
                add_stone_depth: bool_field(object, "add_stone_depth")?,
            }),
            "minecraft:temperature" => MaterialCondition::Temperature,
            "minecraft:steep" => MaterialCondition::Steep,
            "minecraft:not" => MaterialCondition::Not(NotMaterialCondition {
                invert: leak(self.condition(field(object, "invert")?)?),
            }),
            "minecraft:hole" => MaterialCondition::Hole(HoleMaterialCondition),
            "minecraft:above_preliminary_surface" => {
                MaterialCondition::AbovePreliminarySurface(SurfaceMaterialCondition)
            }
            "minecraft:stone_depth" => MaterialCondition::StoneDepth(StoneDepthMaterialCondition {
                offset: int_field(object, "offset")?,
                add_surface_depth: bool_field(object, "add_surface_depth")?,
                secondary_depth_range: int_field(object, "secondary_depth_range")?,
                surface_type: match string_field(object, "surface_type")? {
                    "floor" => VerticalSurfaceType::Floor,
                    "ceiling" => VerticalSurfaceType::Ceiling,
                    other => return Err(format!("unknown surface_type {other}")),
                },
            }),
            other => return Err(format!("unknown material condition type {other}")),
        })
    }
}

/// Whether a density function and everything it references (functions and noises) are vanilla's.
fn unchanged_closure(data: &WorldgenData, id: &str) -> bool {
    fn walk(data: &WorldgenData, value: &Value, seen: &mut HashSet<String>) -> bool {
        match value {
            Value::String(reference) => {
                let id = full_id(reference);
                if !seen.insert(id.clone()) {
                    return true;
                }
                if data.is_entry_changed("noise", &id) {
                    return false;
                }
                match data.get("density_function", &id) {
                    Some(entry) => {
                        !data.is_entry_changed("density_function", &id) && walk(data, entry, seen)
                    }
                    None => true,
                }
            }
            Value::Array(values) => values.iter().all(|value| walk(data, value, seen)),
            Value::Object(object) => object.values().all(|value| walk(data, value, seen)),
            _ => true,
        }
    }
    walk(data, &Value::String(id.to_string()), &mut HashSet::new())
}
