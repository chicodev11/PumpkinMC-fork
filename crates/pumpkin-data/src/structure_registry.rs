//! Structures and structure sets the loaded data packs add or change. Vanilla freezes its
//! worldgen registries after startup, so they are installed once, before worlds load.

use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

use crate::structures::{Structure, StructureKeys, StructureSet};

/// What the data packs define, besides vanilla's built-in data.
#[derive(Default)]
pub struct Installed {
    /// Structures by key: the changed vanilla ones and every data-pack-only one.
    pub structures: HashMap<StructureKeys, &'static Structure>,
    /// Full ids of the data-pack-only structures; `StructureKeys::Dynamic(i)` is the `i`th.
    pub dynamic_names: Vec<&'static str>,
    /// Every structure's full id, in registry order.
    pub all_names: Vec<&'static str>,
    /// Every structure set in registry order, by name: the path for vanilla's, the full id for
    /// a data pack's.
    pub sets: Vec<(&'static str, &'static StructureSet)>,
    /// The biomes of holder sets written as ids instead of a tag (`"minecraft:plains"`,
    /// `["a", "b"]`), by the string the structure keeps in place of a tag.
    pub biome_lists: HashMap<&'static str, &'static [u16]>,
}

static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Installs what the data packs define. Only the first call counts; returns whether it did.
pub fn install(installed: Installed) -> bool {
    INSTALLED.set(installed).is_ok()
}

pub(crate) fn structure(key: &StructureKeys) -> Option<&'static Structure> {
    INSTALLED.get()?.structures.get(key).copied()
}

fn full_name(name: &str) -> String {
    if name.contains(':') {
        name.to_string()
    } else {
        format!("minecraft:{name}")
    }
}

pub(crate) fn dynamic_key(name: &str) -> Option<StructureKeys> {
    let name = full_name(name);
    let index = INSTALLED
        .get()?
        .dynamic_names
        .iter()
        .position(|dynamic| *dynamic == name)?;
    Some(StructureKeys::Dynamic(index as u16))
}

pub(crate) fn dynamic_name(index: u16) -> &'static str {
    INSTALLED
        .get()
        .and_then(|installed| installed.dynamic_names.get(usize::from(index)))
        .copied()
        .unwrap_or("")
}

pub(crate) fn all_names() -> Option<&'static [&'static str]> {
    INSTALLED
        .get()
        .map(|installed| installed.all_names.as_slice())
}

/// Every structure set by name, in registry order.
#[must_use]
pub fn sets() -> &'static [(&'static str, &'static StructureSet)] {
    static VANILLA: LazyLock<Vec<(&'static str, &'static StructureSet)>> = LazyLock::new(|| {
        StructureSet::NAMES
            .iter()
            .copied()
            .zip(StructureSet::ALL)
            .collect()
    });
    INSTALLED
        .get()
        .map_or(VANILLA.as_slice(), |installed| installed.sets.as_slice())
}

pub(crate) fn set(name: &str) -> Option<Option<&'static StructureSet>> {
    let installed = INSTALLED.get()?;
    let path = name.strip_prefix("minecraft:").unwrap_or(name);
    let full = full_name(name);
    Some(
        installed
            .sets
            .iter()
            .find(|(set, _)| *set == path || *set == full)
            .map(|(_, set)| *set),
    )
}

/// The biomes of a holder set the structure data wrote as ids, not as a tag.
#[must_use]
pub fn biome_list(holder_set: &str) -> Option<&'static [u16]> {
    INSTALLED.get()?.biome_lists.get(holder_set).copied()
}
