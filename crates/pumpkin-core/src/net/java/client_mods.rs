use std::collections::{HashMap, HashSet};

use pumpkin_protocol::java::server::config::ModListPayload;
use pumpkin_util::identifier::Identifier;

/// The mods a client reported with `minecraft:mod_list` (vanilla `ClientDebugInfo`).
///
/// This is only what the client says about itself: never trust it for access control.
#[derive(Debug, Clone, Default)]
pub struct ClientMods {
    /// Property values by mod and property.
    properties: HashMap<(Identifier, Identifier), String>,
}

impl ClientMods {
    const MAX_PROPERTIES: usize = 262_144;

    /// Adds a list; a client may split its mods over several payloads.
    pub fn append(&mut self, list: ModListPayload) -> Result<(), String> {
        for (mod_id, properties) in list.entries {
            for (property, value) in properties {
                if self.properties.len() >= Self::MAX_PROPERTIES {
                    return Err("Max number of mod properties reached".to_string());
                }
                let key = (mod_id.clone(), property);
                if self.properties.contains_key(&key) {
                    return Err(format!("Duplicate mod property: {}/{}", key.0, key.1));
                }
                self.properties.insert(key, value);
            }
        }
        Ok(())
    }

    /// The value of one property of a mod, such as `minecraft:version`.
    #[must_use]
    pub fn property(&self, mod_id: &Identifier, property: &Identifier) -> Option<&str> {
        self.properties
            .get(&(mod_id.clone(), property.clone()))
            .map(String::as_str)
    }

    /// The reported mods. Like in vanilla, a mod without properties is not kept.
    #[must_use]
    pub fn mods(&self) -> HashSet<&Identifier> {
        self.properties.keys().map(|(mod_id, _)| mod_id).collect()
    }

    /// Vanilla `ClientDebugInfo.print`.
    #[must_use]
    pub fn describe(&self, brand: Option<&str>) -> String {
        if brand.is_none() && self.properties.is_empty() {
            return "none".to_string();
        }
        format!(
            "{}({} mods)",
            brand.unwrap_or("<unknown>"),
            self.mods().len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(mod_id: &str, properties: &[&str]) -> ModListPayload {
        let properties = properties
            .iter()
            .map(|key| (Identifier::parse(key).unwrap(), "1".to_string()))
            .collect();
        ModListPayload {
            entries: HashMap::from([(Identifier::parse(mod_id).unwrap(), properties)]),
        }
    }

    #[test]
    fn describes_clients_like_vanilla() {
        let mut mods = ClientMods::default();
        assert_eq!(mods.describe(None), "none");
        assert_eq!(mods.describe(Some("vanilla")), "vanilla(0 mods)");
        mods.append(list("a:a", &["version", "name"])).unwrap();
        mods.append(list("b:b", &["version"])).unwrap();
        assert_eq!(mods.describe(Some("fabric")), "fabric(2 mods)");
        assert_eq!(mods.describe(None), "<unknown>(2 mods)");
    }

    #[test]
    fn a_property_may_only_be_reported_once() {
        let mut mods = ClientMods::default();
        mods.append(list("a:a", &["version"])).unwrap();
        mods.append(list("a:a", &["name"])).unwrap();
        assert!(mods.append(list("a:a", &["version"])).is_err());
    }
}
