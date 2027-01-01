use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

use crate::net::java::play::update_sign::strip_formatting;

/// Vanilla's folder with one `<language>.txt` per translation.
const FOLDER: &str = "codeofconduct";

/// The code of conduct by lower case language (vanilla `DedicatedServer.codeOfConductTexts`).
#[derive(Default)]
pub struct CodeOfConduct(BTreeMap<String, String>);

impl CodeOfConduct {
    /// The texts next to the server; none, with an error in the log, when they cannot be read.
    #[must_use]
    pub fn load(enabled: bool) -> Self {
        if !enabled {
            return Self::default();
        }
        Self::read(Path::new(FOLDER)).unwrap_or_else(|error| {
            tracing::error!("Failed to read the code of conduct: {error}");
            Self::default()
        })
    }

    /// Vanilla `DedicatedServer.readCodeOfConducts`.
    fn read(folder: &Path) -> Result<Self> {
        let folder = folder.canonicalize()?;
        let mut texts = BTreeMap::new();
        for file in std::fs::read_dir(&folder)? {
            let path = file?.path();
            let Some(language) = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".txt"))
            else {
                continue;
            };
            if path.canonicalize()?.parent() != Some(&*folder) {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    format!("{} links to a file outside the folder", path.display()),
                ));
            }
            let text = std::fs::read_to_string(&path)?;
            let text = text.lines().collect::<Vec<_>>().join("\n");
            texts.insert(language.to_lowercase(), strip_formatting(&text));
        }
        Ok(Self(texts))
    }

    /// The text for a client's language, else the English one, else any.
    #[must_use]
    pub fn text(&self, language: &str) -> Option<&str> {
        self.0
            .get(&language.to_lowercase())
            .or_else(|| self.0.get("en_us"))
            .or_else(|| self.0.values().next())
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::CodeOfConduct;

    #[test]
    fn texts_fall_back_to_english() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join("en_US.txt"), "§cBe nice\r\nplease\n").expect("written");
        std::fs::write(folder.path().join("de_de.txt"), "Sei nett").expect("written");
        std::fs::write(folder.path().join("notes.md"), "ignored").expect("written");
        let texts = CodeOfConduct::read(folder.path()).expect("texts");
        assert_eq!(texts.text("DE_de"), Some("Sei nett"));
        assert_eq!(texts.text("ko_kr"), Some("Be nice\nplease"));
        assert_eq!(CodeOfConduct::default().text("en_us"), None);
    }
}
