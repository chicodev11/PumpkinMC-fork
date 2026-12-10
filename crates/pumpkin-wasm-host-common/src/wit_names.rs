//! Matches the cases of a WIT enum with registry entries by name.
//!
//! The WIT package of a plugin API version is frozen while the game registries grow and get
//! renumbered, so the position of a case in the enum is not a registry id.

/// The cases of a WIT enum in declaration order, so a case index is its discriminant.
pub struct WitCases(Vec<&'static str>);

impl WitCases {
    /// Reads the cases of `enum_name` from the source of a WIT file.
    ///
    /// # Panics
    /// Panics if the file does not declare the enum.
    #[must_use]
    pub fn parse(wit: &'static str, enum_name: &str) -> Self {
        let mut lines = wit.lines().map(str::trim);
        let found = lines.any(|line| {
            line.strip_prefix("enum ")
                .and_then(|rest| rest.strip_suffix('{'))
                .is_some_and(|name| name.trim() == enum_name)
        });
        assert!(found, "no WIT enum named {enum_name}");
        Self(
            lines
                .take_while(|line| !line.starts_with('}'))
                .filter(|line| !line.is_empty() && !line.starts_with('/'))
                .map(|line| line.trim_end_matches(',').trim_start_matches('%'))
                .collect(),
        )
    }

    /// The discriminant of the case for a registry name, `None` if this WIT version lacks it.
    #[must_use]
    pub fn index_of(&self, registry_name: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|case| case_matches(case, registry_name))
    }

    /// For every case the entry of the same name, `None` if the game no longer has it.
    pub fn entries<T: Copy>(
        &self,
        registry: impl IntoIterator<Item = T>,
        name: impl Fn(T) -> &'static str,
    ) -> Vec<Option<T>> {
        let registry: Vec<T> = registry.into_iter().collect();
        self.0
            .iter()
            .map(|case| {
                registry
                    .iter()
                    .copied()
                    .find(|entry| case_matches(case, name(*entry)))
            })
            .collect()
    }
}

/// WIT names separate words with `-`, registry names with `_`, `.` and `/`.
fn case_matches(case: &str, registry_name: &str) -> bool {
    let name = registry_name
        .strip_prefix("minecraft:")
        .unwrap_or(registry_name);
    case.len() == name.len()
        && case
            .bytes()
            .zip(name.bytes())
            .all(|(a, b)| a == b || (a == b'-' && matches!(b, b'_' | b'.' | b'/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIT: &str = "interface x {\n  enum other {\n    a,\n  }\n  /// Doc\n  enum sound {\n    entity-chicken-picky-step,\n    %record,\n    gone,\n  }\n}\n";

    #[test]
    fn cases_match_registry_names() {
        let cases = WitCases::parse(WIT, "sound");
        assert_eq!(cases.index_of("minecraft:record"), Some(1));
        assert_eq!(cases.index_of("a"), None);
        let registry = ["record", "new", "entity.chicken_picky.step"];
        assert_eq!(
            cases.entries(registry, |name| name),
            [Some("entity.chicken_picky.step"), Some("record"), None]
        );
    }
}
