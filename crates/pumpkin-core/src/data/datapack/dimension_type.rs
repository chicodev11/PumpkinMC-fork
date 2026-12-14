//! Datapack `dimension_type` attributes, read once when a level is created.

use pumpkin_data::dimension::{BedRule, BedRuleOption, Dimension};
use pumpkin_util::math::int_provider::{IntProvider, NormalIntProvider, UniformIntProvider};
use pumpkin_nbt::{Nbt, compound::NbtCompound, tag::NbtTag};
use tracing::error;

use super::DatapackManager;

type BoolField = fn(&mut Dimension) -> &mut bool;

/// Boolean `EnvironmentAttributes` of a dimension type: key, vanilla default, field.
const BOOL_ATTRIBUTES: [(&str, bool, BoolField); 7] = [
    ("gameplay/fast_lava", false, |d| &mut d.fast_lava),
    ("gameplay/water_evaporates", false, |d| {
        &mut d.water_evaporates
    }),
    ("gameplay/respawn_anchor_works", false, |d| {
        &mut d.respawn_anchor_works
    }),
    ("gameplay/piglins_zombify", true, |d| &mut d.piglins_zombify),
    ("gameplay/snow_golem_melts", false, |d| {
        &mut d.snow_golem_melts
    }),
    ("gameplay/can_start_raid", true, |d| &mut d.can_start_raid),
    ("gameplay/nether_portal_spawns_piglin", false, |d| {
        &mut d.nether_portal_spawns_piglin
    }),
];

const BED_RULE: &str = "gameplay/bed_rule";
const STRAW_BED_RULE: &str = "gameplay/straw_bed_rule";

impl DatapackManager {
    /// `dimension` with the attributes of its datapack `dimension_type` entry.
    ///
    /// A datapack entry replaces the whole dimension type, so attributes it leaves out
    /// take their default. Invalid entries keep `dimension` and are logged.
    #[must_use]
    pub fn with_dimension_type_attributes(&self, dimension: Dimension) -> Dimension {
        let Some(bytes) = self
            .get_custom_registry_entry("minecraft:dimension_type", dimension.minecraft_name)
            .and_then(|entry| entry.data)
        else {
            return dimension;
        };
        let mut cursor = std::io::Cursor::new(&bytes[..]);
        let mut reader = pumpkin_nbt::deserializer::NbtReadHelperJava::new(
            pumpkin_nbt::deserializer::NbtStreamReader(&mut cursor),
        );
        let Ok(root) = Nbt::read_unnamed(&mut reader).map(|nbt| nbt.root_tag) else {
            error!("Unreadable dimension_type {}", dimension.minecraft_name);
            return dimension;
        };
        let empty = NbtCompound::new();
        let attributes = root.get_compound("attributes").unwrap_or(&empty);
        // Note: vanilla refuses to start when a datapack fails to load; Pumpkin logs the error and
        // keeps the built-in type so a broken datapack doesn't take the server down.
        match with_type_fields(dimension.clone(), &root)
            .and_then(|resolved| with_attributes(resolved, attributes))
        {
            Ok(resolved) => resolved,
            Err(key) => {
                error!(
                    "Invalid attribute {key} in dimension_type {}",
                    dimension.minecraft_name
                );
                dimension
            }
        }
    }
}

/// Vanilla `DimensionType.Y_SIZE`, `MAX_Y` and `MIN_Y` (12 bits of packed Y).
const Y_SIZE: i32 = (1 << 12) - 32;
const MAX_Y: i32 = (Y_SIZE >> 1) - 1;
const MIN_Y: i32 = MAX_Y - Y_SIZE + 1;

/// A number field of the entry, whatever numeric tag holds it.
fn number(root: &NbtCompound, key: &'static str) -> Result<Option<f64>, &'static str> {
    Ok(match root.get(key) {
        None => None,
        Some(NbtTag::Byte(value)) => Some(f64::from(*value)),
        Some(NbtTag::Short(value)) => Some(f64::from(*value)),
        Some(NbtTag::Int(value)) => Some(f64::from(*value)),
        Some(NbtTag::Long(value)) => Some(*value as f64),
        Some(NbtTag::Float(value)) => Some(f64::from(*value)),
        Some(NbtTag::Double(value)) => Some(*value),
        Some(_) => return Err(key),
    })
}

fn int_in(
    root: &NbtCompound,
    key: &'static str,
    range: std::ops::RangeInclusive<i32>,
) -> Result<Option<i32>, &'static str> {
    match number(root, key)? {
        None => Ok(None),
        Some(value) if value.fract() == 0.0 && range.contains(&(value as i32)) => {
            Ok(Some(value as i32))
        }
        Some(_) => Err(key),
    }
}

/// `DimensionType.CODEC`'s fields besides the attributes. A field the entry leaves out keeps
/// the built-in value.
fn with_type_fields(
    mut dimension: Dimension,
    root: &NbtCompound,
) -> Result<Dimension, &'static str> {
    for (key, field) in [
        ("has_skylight", &mut dimension.has_skylight),
        ("has_ceiling", &mut dimension.has_ceiling),
        ("has_fixed_time", &mut dimension.has_fixed_time),
    ] {
        if let Some(value) = number(root, key)? {
            *field = value != 0.0;
        }
    }
    if let Some(scale) = number(root, "coordinate_scale")? {
        if !(1.0E-5..=3.0E7).contains(&scale) {
            return Err("coordinate_scale");
        }
        dimension.coordinate_scale = scale;
    }
    if let Some(light) = number(root, "ambient_light")? {
        dimension.ambient_light = light as f32;
    }
    let min_y = int_in(root, "min_y", MIN_Y..=MAX_Y)?.unwrap_or(dimension.min_y);
    let height = int_in(root, "height", 16..=Y_SIZE)?.unwrap_or(dimension.height);
    let logical_height =
        int_in(root, "logical_height", 0..=Y_SIZE)?.unwrap_or(dimension.logical_height);
    // `DimensionType.guardY`
    if min_y + height > MAX_Y + 1 || logical_height > height || height % 16 != 0 || min_y % 16 != 0
    {
        return Err("min_y");
    }
    dimension.min_y = min_y;
    dimension.height = height;
    dimension.logical_height = logical_height;
    if let Some(infiniburn) = root.get_string("infiniburn") {
        dimension.infiniburn = Box::leak(infiniburn.to_string().into_boxed_str());
    }
    if let Some(limit) = int_in(root, "monster_spawn_block_light_limit", 0..=15)? {
        dimension.monster_spawn_block_light_limit = limit as u8;
    }
    match root.get("monster_spawn_light_level") {
        None => {}
        Some(NbtTag::Compound(provider)) => {
            let bound = |key| int_in(provider, key, 0..=15)?.ok_or("monster_spawn_light_level");
            dimension.monster_spawn_light_level = match provider.get_string("type") {
                Some("minecraft:uniform" | "uniform") => IntProvider::Object(
                    NormalIntProvider::Uniform(UniformIntProvider::new(
                        bound("min_inclusive")?,
                        bound("max_inclusive")?,
                    )),
                ),
                Some("minecraft:constant" | "constant") => {
                    IntProvider::Constant(bound("value")?)
                }
                _ => return Err("monster_spawn_light_level"),
            };
        }
        Some(_) => {
            let level = int_in(root, "monster_spawn_light_level", 0..=15)?
                .ok_or("monster_spawn_light_level")?;
            dimension.monster_spawn_light_level = IntProvider::Constant(level);
        }
    }
    Ok(dimension)
}

fn with_attributes(
    mut dimension: Dimension,
    attributes: &NbtCompound,
) -> Result<Dimension, &'static str> {
    for (key, default, field) in BOOL_ATTRIBUTES {
        *field(&mut dimension) = bool_attribute(attributes, key, default)?;
    }
    dimension.bed_rule = bed_rule(
        attributes,
        BED_RULE,
        // `BedRule.CAN_SLEEP_WHEN_DARK`
        BedRule {
            can_sleep: BedRuleOption::WhenDark,
            can_set_spawn: BedRuleOption::Always,
            destroy_on_use: false,
            destroy_on_leave: false,
        },
    )?;
    dimension.straw_bed_rule = bed_rule(
        attributes,
        STRAW_BED_RULE,
        // `BedRule.DESTROY_ON_LEAVE`
        BedRule {
            can_sleep: BedRuleOption::WhenDark,
            can_set_spawn: BedRuleOption::Never,
            destroy_on_use: false,
            destroy_on_leave: true,
        },
    )?;
    Ok(dimension)
}

/// Attribute `key`, with or without the `minecraft:` namespace.
fn attribute<'a>(attributes: &'a NbtCompound, key: &str) -> Option<&'a NbtTag> {
    attributes
        .get(&format!("minecraft:{key}"))
        .or_else(|| attributes.get(key))
}

/// `EnvironmentAttributeMap.Entry` of a boolean attribute applied to `default`.
fn bool_attribute(
    attributes: &NbtCompound,
    key: &'static str,
    default: bool,
) -> Result<bool, &'static str> {
    let Some(tag) = attribute(attributes, key) else {
        return Ok(default);
    };
    match tag {
        // bare value: override
        NbtTag::Byte(value) => Ok(*value != 0),
        NbtTag::Compound(entry) => {
            let argument = entry.get_bool("argument").ok_or(key)?;
            match entry.get_string("modifier").ok_or(key)? {
                "override" => Ok(argument),
                "and" => Ok(argument && default),
                "nand" => Ok(!argument || !default),
                "or" => Ok(argument || default),
                "nor" => Ok(!argument && !default),
                "xor" => Ok(argument ^ default),
                "xnor" => Ok(argument == default),
                _ => Err(key),
            }
        }
        _ => Err(key),
    }
}

/// `BedRule.CODEC` of attribute `key`, override only.
fn bed_rule(
    attributes: &NbtCompound,
    key: &'static str,
    default: BedRule,
) -> Result<BedRule, &'static str> {
    let Some(tag) = attribute(attributes, key) else {
        return Ok(default);
    };
    let NbtTag::Compound(rule) = tag else {
        return Err(key);
    };
    let mut rule: &NbtCompound = rule;
    if let Some(modifier) = rule.get_string("modifier") {
        rule = match (modifier, rule.get_compound("argument")) {
            ("override", Some(argument)) => argument,
            _ => return Err(key),
        };
    }
    let option = |name| match rule.get_string(name) {
        Some("always") => Ok(BedRuleOption::Always),
        Some("when_dark") => Ok(BedRuleOption::WhenDark),
        Some("never") => Ok(BedRuleOption::Never),
        _ => Err(key),
    };
    Ok(BedRule {
        can_sleep: option("can_sleep")?,
        can_set_spawn: option("can_set_spawn")?,
        destroy_on_use: rule.get_bool("destroy_on_use").unwrap_or(false),
        destroy_on_leave: rule.get_bool("destroy_on_leave").unwrap_or(false),
    })
}
