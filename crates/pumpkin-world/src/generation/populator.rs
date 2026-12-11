//! Chunk populators (Paper `BlockPopulator`).
//!
//! Plugin code that runs on a chunk right after a vanilla generation stage (surface or
//! features), for noise and flat worlds. Custom generators have their own phases. While none is
//! registered this is a single atomic load per chunk.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use crate::chunk_system::generation_cache::Cache;

/// The vanilla stage a populator runs after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulatorStage {
    /// After the surface rules, before carvers and features.
    Surface,
    /// After the vanilla features and structures.
    Features,
}

/// Runs on the center chunk of `cache`; may place blocks (vanilla or custom states).
///
/// In the features stage the cache also holds the chunk's neighbours, which may be written too.
/// `world_name` is the generating world's, empty when it is not known.
pub trait ChunkPopulator: Send + Sync {
    fn populate(&self, stage: PopulatorStage, world_name: &str, cache: &mut Cache);
}

/// Runs on a chunk right after the vanilla biome stage (before noise) and may replace its
/// biomes; set on one world's generator (`VanillaGenerator::biome_populator`).
pub trait BiomePopulator: Send + Sync {
    fn populate_biomes(&self, chunk: &mut crate::generation::proto_chunk::ProtoChunk);
}

struct Entry {
    dimension: &'static str,
    stage: PopulatorStage,
    /// The plugin that added it.
    owner: String,
    populator: Arc<dyn ChunkPopulator>,
}

static POPULATORS: RwLock<Vec<Entry>> = RwLock::new(Vec::new());
static COUNT: AtomicUsize = AtomicUsize::new(0);

/// Adds a populator of the plugin `owner` for worlds of `dimension` (`minecraft:overworld`,
/// ...) that runs after `stage`.
pub fn register_at(
    stage: PopulatorStage,
    dimension: &'static str,
    owner: &str,
    populator: Arc<dyn ChunkPopulator>,
) {
    let mut populators = POPULATORS.write().unwrap_or_else(PoisonError::into_inner);
    populators.push(Entry {
        dimension,
        stage,
        owner: owner.to_string(),
        populator,
    });
    COUNT.store(populators.len(), Ordering::Release);
}

/// Removes every populator of the plugin `owner`.
pub fn unregister_all(owner: &str) {
    let mut populators = POPULATORS.write().unwrap_or_else(PoisonError::into_inner);
    populators.retain(|entry| entry.owner != owner);
    COUNT.store(populators.len(), Ordering::Release);
}

/// Runs every populator registered for `dimension` and `stage` on the center chunk of `cache`.
pub fn run(dimension: &str, stage: PopulatorStage, world_name: &str, cache: &mut Cache) {
    if COUNT.load(Ordering::Acquire) == 0 {
        return;
    }
    let populators: Vec<Arc<dyn ChunkPopulator>> = POPULATORS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|entry| entry.dimension == dimension && entry.stage == stage)
        .map(|entry| entry.populator.clone())
        .collect();
    for populator in populators {
        populator.populate(stage, world_name, cache);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Nothing;
    impl ChunkPopulator for Nothing {
        fn populate(&self, _: PopulatorStage, _: &str, _: &mut Cache) {}
    }

    #[test]
    fn unregister_all_removes_only_the_owners_populators() {
        let dimension = "pumpkin_test:nowhere";
        for owner in ["test_a", "test_b", "test_a"] {
            register_at(
                PopulatorStage::Features,
                dimension,
                owner,
                Arc::new(Nothing),
            );
        }
        unregister_all("test_a");
        let left: Vec<String> = POPULATORS
            .read()
            .unwrap()
            .iter()
            .filter(|entry| entry.dimension == dimension)
            .map(|entry| entry.owner.clone())
            .collect();
        assert_eq!(left, ["test_b"]);
        unregister_all("test_b");
    }
}
