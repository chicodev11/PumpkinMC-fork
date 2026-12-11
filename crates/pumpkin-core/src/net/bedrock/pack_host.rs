//! Bedrock resource packs plugins host.
//!
//! They are offered to every Bedrock player at login next to the packs of the config, and sent
//! over the game connection.

use std::sync::{Arc, PoisonError, RwLock};

use uuid::Uuid;

/// A pack zip held in memory.
pub struct HostedPack {
    /// `header.uuid` of the pack's `manifest.json`.
    pub uuid: Uuid,
    /// `header.version` of the pack's `manifest.json`, with dots.
    pub version: String,
    pub data: Arc<Vec<u8>>,
    /// Players who refuse it cannot join.
    pub required: bool,
}

static HOSTED: RwLock<Vec<Arc<HostedPack>>> = RwLock::new(Vec::new());

/// Hosts a pack, replacing one with the same uuid.
pub fn host(uuid: Uuid, version: String, zip: Vec<u8>, required: bool) -> Result<(), String> {
    // A zip starts with the signature of its first file entry.
    if !zip.starts_with(b"PK\x03\x04") {
        return Err("the resource pack is not a zip file".to_string());
    }
    if version.split('.').count() != 3
        || version.split('.').any(|part| part.parse::<u32>().is_err())
    {
        return Err(format!("invalid pack version `{version}` (like 1.0.0)"));
    }
    let mut hosted = HOSTED.write().unwrap_or_else(PoisonError::into_inner);
    hosted.retain(|pack| pack.uuid != uuid);
    hosted.push(Arc::new(HostedPack {
        uuid,
        version,
        data: Arc::new(zip),
        required,
    }));
    Ok(())
}

/// Stops offering a pack; returns whether it was hosted.
pub fn unhost(uuid: Uuid) -> bool {
    let mut hosted = HOSTED.write().unwrap_or_else(PoisonError::into_inner);
    let before = hosted.len();
    hosted.retain(|pack| pack.uuid != uuid);
    hosted.len() != before
}

/// Every hosted pack, in the order they were hosted.
#[must_use]
pub fn packs() -> Vec<Arc<HostedPack>> {
    HOSTED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The hosted pack a client asks for by `uuid` or `uuid_version`.
#[must_use]
pub fn find(requested: &str) -> Option<Arc<HostedPack>> {
    packs().into_iter().find(|pack| {
        pack.uuid.to_string().eq_ignore_ascii_case(requested)
            || format!("{}_{}", pack.uuid, pack.version).eq_ignore_ascii_case(requested)
    })
}
