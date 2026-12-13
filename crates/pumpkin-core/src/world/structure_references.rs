//! Vanilla `StructureStart.references`: an exploration map (`skipKnownStructures`) takes a
//! structure start only while it has fewer than `getMaxReferences` (1) references.
//!
//! Vanilla keeps the count in the start's chunk tag and loads that chunk to change it. Here a
//! loaded chunk's start tag is changed the same way; for a chunk that is not loaded the new
//! count waits per dimension in `data/minecraft/pumpkin_structure_references.dat` and moves into
//! the chunk's start tag when the chunk loads.

use std::collections::HashMap;

use pumpkin_data::structures::StructureKeys;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::vector2::Vector2;

use super::World;

const MAX_REFERENCES: i32 = 1;
const SAVED_DATA: &str = "pumpkin_structure_references";

#[derive(Default)]
pub struct StructureReferences {
    counts: HashMap<(StructureKeys, i32, i32), i32>,
    dirty: bool,
}

impl StructureReferences {
    #[must_use]
    pub fn from_nbt(nbt: &NbtCompound) -> Self {
        let mut counts = HashMap::new();
        if let Some(list) = nbt.get_list("starts") {
            for tag in list {
                let NbtTag::Compound(start) = tag else {
                    continue;
                };
                let (Some(id), Some(x), Some(z), Some(references)) = (
                    start.get_string("id"),
                    start.get_int("ChunkX"),
                    start.get_int("ChunkZ"),
                    start.get_int("references"),
                ) else {
                    continue;
                };
                if let Some(key) = StructureKeys::from_name(id) {
                    counts.insert((key, x, z), references);
                }
            }
        }
        Self {
            counts,
            dirty: false,
        }
    }

    #[must_use]
    pub fn to_nbt(&self) -> NbtCompound {
        let starts = self
            .counts
            .iter()
            .map(|(&(key, x, z), &references)| {
                let mut start = NbtCompound::new();
                start.put_string("id", format!("minecraft:{}", key.to_name()));
                start.put_int("ChunkX", x);
                start.put_int("ChunkZ", z);
                start.put_int("references", references);
                NbtTag::Compound(start)
            })
            .collect();
        let mut nbt = NbtCompound::new();
        nbt.put_list("starts", starts);
        nbt
    }

    #[must_use]
    pub fn load(world_dim_folder: &std::path::Path) -> Self {
        pumpkin_world::world_info::data_files::read_saved_data(world_dim_folder, SAVED_DATA)
            .map(|(data, _)| Self::from_nbt(&data))
            .unwrap_or_default()
    }
}

impl World {
    /// The `references` of the start of `key` in a chunk's `structures` tag, `None` when the
    /// chunk has no such start (a chunk saved before starts were kept regenerates them).
    fn chunk_start_references(chunk: &pumpkin_world::chunk::ChunkData, id: &str) -> Option<i32> {
        chunk
            .structures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_compound("starts")
            .and_then(|starts| starts.get_compound(id))
            .map(|start| start.get_int("references").unwrap_or(0))
    }

    /// Writes `references` into the start of `id` in the chunk's tag.
    fn set_chunk_start_references(
        chunk: &pumpkin_world::chunk::ChunkData,
        id: &str,
        references: i32,
    ) {
        let mut structures = chunk
            .structures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(mut starts) = structures.get_compound("starts").cloned()
            && let Some(mut start) = starts.get_compound(id).cloned()
        {
            start.put_int("references", references);
            starts.put_compound(id, start);
            structures.put_compound("starts", starts);
            chunk
                .dirty
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Vanilla `ChunkGenerator.tryAddReference`: true (and one more reference) if the start of
    /// `key` in chunk `x`, `z` can still be referenced.
    pub fn try_add_structure_reference(&self, key: StructureKeys, x: i32, z: i32) -> bool {
        let id = format!("minecraft:{}", key.to_name());
        let chunk = self
            .level
            .loaded_chunks
            .get(&Vector2::new(x, z))
            .map(|c| c.clone());
        let chunk_count = chunk
            .as_ref()
            .and_then(|chunk| Self::chunk_start_references(chunk, &id));
        let mut references = self
            .structure_references
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pending = references.counts.get(&(key, x, z)).copied().unwrap_or(0);
        let count = pending.max(chunk_count.unwrap_or(0));
        if count >= MAX_REFERENCES {
            return false;
        }
        if let (Some(chunk), Some(_)) = (&chunk, chunk_count) {
            // The loaded chunk holds the count, like vanilla.
            if references.counts.remove(&(key, x, z)).is_some() {
                references.dirty = true;
            }
            drop(references);
            Self::set_chunk_start_references(chunk, &id, count + 1);
        } else {
            references.counts.insert((key, x, z), count + 1);
            references.dirty = true;
        }
        true
    }

    /// Moves the waiting reference counts of starts in the chunk at `pos`, which just loaded,
    /// into its start tags.
    pub(crate) fn apply_pending_structure_references(&self, pos: Vector2<i32>) {
        let mut references = self
            .structure_references
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if references.counts.is_empty() {
            return;
        }
        let pending: Vec<_> = references
            .counts
            .iter()
            .filter(|((_, x, z), _)| *x == pos.x && *z == pos.y)
            .map(|(&key, &count)| (key, count))
            .collect();
        if pending.is_empty() {
            return;
        }
        let Some(chunk) = self.level.loaded_chunks.get(&pos).map(|c| c.clone()) else {
            return;
        };
        for ((key, x, z), count) in pending {
            let id = format!("minecraft:{}", key.to_name());
            if let Some(chunk_count) = Self::chunk_start_references(&chunk, &id) {
                Self::set_chunk_start_references(&chunk, &id, count.max(chunk_count));
                references.counts.remove(&(key, x, z));
                references.dirty = true;
            }
        }
    }

    /// Writes the reference counts when they changed.
    pub fn save_structure_references(&self) {
        let mut references = self
            .structure_references
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !references.dirty {
            return;
        }
        if let Err(e) = pumpkin_world::world_info::data_files::write_saved_data(
            &self.level.level_folder.dim_folder,
            SAVED_DATA,
            references.to_nbt(),
            self.level_info.load().data_version,
        ) {
            tracing::error!("Failed to save {SAVED_DATA}.dat: {e}");
            return;
        }
        references.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_round_trip() {
        let mut references = StructureReferences::default();
        references.counts.insert((StructureKeys::Mansion, -3, 7), 1);
        let loaded = StructureReferences::from_nbt(&references.to_nbt());
        assert_eq!(
            loaded.counts.get(&(StructureKeys::Mansion, -3, 7)),
            Some(&1)
        );
    }
}
