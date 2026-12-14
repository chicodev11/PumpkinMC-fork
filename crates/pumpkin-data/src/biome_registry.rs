//! Biomes from data packs. Once installed they replace vanilla's lookups: a redefined vanilla
//! biome keeps its id, new ones follow vanilla's in the client registry's order.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::biome::Biome;

struct Installed {
    by_id: Vec<&'static Biome>,
    by_name: HashMap<&'static str, &'static Biome>,
}

static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Installs every biome, indexed by id. A vanilla biome is named by its path, a data pack's
/// by its full id. Returns `false` when biomes were installed already.
pub fn install(biomes: Vec<&'static Biome>) -> bool {
    let by_name = biomes
        .iter()
        .map(|biome| (biome.registry_id, *biome))
        .collect();
    INSTALLED
        .set(Installed {
            by_id: biomes,
            by_name,
        })
        .is_ok()
}

/// `Some` once data pack biomes are installed.
pub(crate) fn by_id(id: u8) -> Option<Option<&'static Biome>> {
    INSTALLED
        .get()
        .map(|installed| installed.by_id.get(usize::from(id)).copied())
}

pub(crate) fn by_name(name: &str) -> Option<Option<&'static Biome>> {
    let installed = INSTALLED.get()?;
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    Some(installed.by_name.get(name).copied())
}

pub(crate) fn all() -> Option<&'static [&'static Biome]> {
    INSTALLED.get().map(|installed| installed.by_id.as_slice())
}
