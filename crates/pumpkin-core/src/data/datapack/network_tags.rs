//! The tags clients get: those of the loaded datapacks with network ids for their entries.

use std::collections::BTreeMap;

use pumpkin_data::custom_block::VANILLA_BLOCK_COUNT;
use pumpkin_data::dynamic_registry;
use pumpkin_data::tag::{RegistryKey, get_tags};
use pumpkin_protocol::java::client::config::RegistryTags;
use pumpkin_util::version::JavaMinecraftVersion;

use super::DatapackManager;
use super::server_tags::{has_server_tags, resolve};

impl DatapackManager {
    /// Vanilla `TagNetworkSerialization.serializeTagsToNetwork`: the tags of every registry
    /// clients know.
    #[must_use]
    pub fn network_tags(&self) -> Vec<RegistryTags> {
        let mut registries: BTreeMap<String, BTreeMap<String, Vec<i32>>> = BTreeMap::new();
        for &key in RegistryKey::NETWORK_KEYS {
            if !key.is_valid_for_version(JavaMinecraftVersion::V_26_4) {
                continue;
            }
            let registry = registries
                .entry(key.identifier_string().to_string())
                .or_default();
            for (name, tag) in get_tags(key) {
                registry.insert(
                    name.to_string(),
                    tag.ids()
                        .iter()
                        // Clients see custom blocks as vanilla ones and know no id for them.
                        .filter(|id| key != RegistryKey::Block || **id < VANILLA_BLOCK_COUNT)
                        .map(|id| i32::from(*id))
                        .collect(),
                );
            }
        }

        let loaded = self
            .tags
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (category, tags) in loaded.iter() {
            if has_server_tags(category) || !is_network_registry(category) {
                continue;
            }
            let registry = registries.entry(category.clone()).or_default();
            for name in tags.keys() {
                if let Ok(entries) = resolve(category, tags, name) {
                    let ids = entries
                        .into_iter()
                        .filter_map(|(_, id)| i32::try_from(id?).ok())
                        .collect();
                    registry.insert(name.clone(), ids);
                }
            }
        }

        registries
            .into_iter()
            .filter(|(_, tags)| !tags.is_empty())
            .map(|(registry, tags)| RegistryTags {
                registry: format!("minecraft:{registry}"),
                tags: tags.into_iter().collect(),
            })
            .collect()
    }
}

/// Whether clients have a registry whose tags only datapacks have: a static one, or one synced
/// when they join.
fn is_network_registry(category: &str) -> bool {
    category == "mob_effect" || dynamic_registry::entry_name(category, 0).is_some()
}
