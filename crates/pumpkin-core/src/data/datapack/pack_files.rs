//! What a data pack folder or archive holds besides its files: vanilla `PackDetector`,
//! `FilePackResources`, `OverlayMetadataSection` and `ResourceFilterSection`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use regex::Regex;
use serde_json::Value;
use tracing::warn;

use super::{DATA_PACK_FORMAT, major_pack_format, read_json_file};

/// Where archives are unpacked, next to them. Like every name starting with a dot it is not a
/// pack itself.
const UNPACKED_DIR: &str = ".unpacked";

/// The folder with the files of the pack at `entry`: the folder itself, or an archive's files,
/// unpacked. `None` when `entry` is no pack.
pub(super) fn pack_dir(entry: &Path) -> Option<PathBuf> {
    let name = entry.file_name()?.to_str()?;
    if name.starts_with('.') {
        return None;
    }
    if entry.is_dir() {
        return Some(entry.to_path_buf());
    }
    if !is_archive(name) || !entry.is_file() {
        return None;
    }
    match unpack(entry, name) {
        Ok(dir) => Some(dir),
        Err(error) => {
            warn!("Failed to open pack {}: {error}", entry.display());
            None
        }
    }
}

#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "vanilla `PackDetector` matches `.zip` case-sensitively"
)]
pub(super) fn is_archive(name: &str) -> bool {
    name.ends_with(".zip")
}

/// Unpacks an archive once for each state of the file.
fn unpack(archive: &Path, name: &str) -> io::Result<PathBuf> {
    let metadata = archive.metadata()?;
    let modified = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let parent = archive
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(UNPACKED_DIR)
        .join(name);
    let dir = parent.join(format!("{modified:x}-{:x}", metadata.len()));
    if dir.is_dir() {
        return Ok(dir);
    }
    // Only the current state is of use; an unfinished one has no other name to be found by.
    if parent.is_dir() {
        fs::remove_dir_all(&parent)?;
    }
    let mut files = zip::ZipArchive::new(io::BufReader::new(fs::File::open(archive)?))
        .map_err(io::Error::other)?;
    let unfinished = parent.join("unfinished");
    fs::create_dir_all(&unfinished)?;
    for index in 0..files.len() {
        let mut file = files.by_index(index).map_err(io::Error::other)?;
        // A name that leads out of the folder is no resource either.
        let Some(path) = file.enclosed_name() else {
            continue;
        };
        if !path.starts_with("data") && !is_metadata_or_overlay(&path) {
            continue;
        }
        let path = unfinished.join(path);
        if file.is_dir() {
            fs::create_dir_all(&path)?;
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut file, &mut fs::File::create(&path)?)?;
    }
    fs::rename(&unfinished, &dir)?;
    Ok(dir)
}

/// `pack.mcmeta`, or a file below the `data` folder of an overlay.
fn is_metadata_or_overlay(path: &Path) -> bool {
    path == Path::new("pack.mcmeta")
        || path
            .components()
            .nth(1)
            .is_some_and(|part| part.as_os_str() == "data")
}

fn read_metadata(pack: &Path) -> Option<Value> {
    serde_json::from_str(&read_json_file(pack.join("pack.mcmeta")).ok()?).ok()
}

/// The folders whose files make up the pack, later ones on top: the pack's own and the overlays
/// for this version (vanilla `Pack.open` with `overlaysForVersion`).
pub(super) fn pack_roots(pack: &Path) -> Vec<PathBuf> {
    let mut roots = vec![pack.to_path_buf()];
    if let Some(entries) = read_metadata(pack)
        .as_ref()
        .and_then(|meta| meta.get("overlays")?.get("entries")?.as_array())
    {
        roots.extend(
            entries
                .iter()
                .filter(|entry| is_for_this_version(entry))
                .filter_map(|entry| entry.get("directory")?.as_str())
                .filter(|directory| is_overlay_name(directory))
                .map(|directory| pack.join(directory)),
        );
    }
    roots
}

/// Vanilla `OverlayMetadataSection.DIR_VALIDATOR`, without the names that are no folder of the
/// pack.
fn is_overlay_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Whether an overlay's `min_format` to `max_format`, or older `formats`, has this version.
fn is_for_this_version(entry: &Value) -> bool {
    let bound = |key: &str| entry.get(key).and_then(major_pack_format);
    let range = if let (Some(min), Some(max)) = (bound("min_format"), bound("max_format")) {
        // Of the minor versions there is only `.0` of this one, so a maximum never cuts it off.
        let minor = entry
            .get("min_format")
            .and_then(|format| format.as_array()?.get(1)?.as_u64())
            .unwrap_or(0);
        if min == DATA_PACK_FORMAT && minor > 0 {
            return false;
        }
        Some((min, max))
    } else {
        entry.get("formats").and_then(format_range)
    };
    range.is_some_and(|(min, max)| (min..=max).contains(&DATA_PACK_FORMAT))
}

/// Vanilla `InclusiveRange.codec`: a number, a pair or `min_inclusive` and `max_inclusive`.
fn format_range(value: &Value) -> Option<(u32, u32)> {
    let number = |value: &Value| u32::try_from(value.as_u64()?).ok();
    match value {
        Value::Number(_) => number(value).map(|format| (format, format)),
        Value::Array(pair) => Some((number(pair.first()?)?, number(pair.get(1)?)?)),
        _ => Some((
            number(value.get("min_inclusive")?)?,
            number(value.get("max_inclusive")?)?,
        )),
    }
}

/// Vanilla `ResourceFilterSection`: the files of the packs below that a pack hides.
#[derive(Default)]
pub(super) struct PackFilter(Vec<(Option<Regex>, Option<Regex>)>);

impl PackFilter {
    pub(super) fn read(pack: &Path) -> Self {
        let Some(meta) = read_metadata(pack) else {
            return Self::default();
        };
        let Some(blocked) = meta
            .get("filter")
            .and_then(|filter| filter.get("block")?.as_array())
        else {
            return Self::default();
        };
        let pattern = |entry: &Value, key: &str| {
            entry
                .get(key)
                .and_then(Value::as_str)
                .map(Regex::new)
                .transpose()
        };
        // One broken pattern makes vanilla ignore the whole section.
        blocked
            .iter()
            .map(|entry| Ok((pattern(entry, "namespace")?, pattern(entry, "path")?)))
            .collect::<Result<_, regex::Error>>()
            .map_or_else(
                |error| {
                    warn!(
                        "Failed to read the filter of pack {}: {error}",
                        pack.display()
                    );
                    Self::default()
                },
                Self,
            )
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the file `<directory>/<path of id>.<extension>` is hidden.
    pub(super) fn hides(&self, directory: &str, id: &str, extension: &str) -> bool {
        let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
        let path = format!("{directory}/{path}.{extension}");
        self.0.iter().any(|(namespaces, paths)| {
            namespaces
                .as_ref()
                .is_none_or(|pattern| pattern.is_match(namespace))
                && paths.as_ref().is_none_or(|pattern| pattern.is_match(&path))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn archives_are_unpacked_and_unpacked_again_after_a_change() {
        let folder = tempfile::tempdir().unwrap();
        let archive = folder.path().join("pack.zip");
        let write = |content: &str| {
            let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
            for (name, content) in [
                ("pack.mcmeta", content),
                ("data/a/recipe/b.json", "{}"),
                ("overlay/data/a/recipe/b.json", "[]"),
                ("readme.txt", ""),
            ] {
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        };
        write("one");
        let first = pack_dir(&archive).unwrap();
        assert_eq!(fs::read(first.join("pack.mcmeta")).unwrap(), b"one");
        assert!(first.join("data/a/recipe/b.json").is_file());
        assert!(first.join("overlay/data/a/recipe/b.json").is_file());
        assert!(!first.join("readme.txt").exists());
        assert_eq!(pack_dir(&archive), Some(first.clone()));
        write("another");
        let second = pack_dir(&archive).unwrap();
        assert_eq!(fs::read(second.join("pack.mcmeta")).unwrap(), b"another");
        assert!(!first.exists());
        assert_eq!(pack_dir(&folder.path().join(UNPACKED_DIR)), None);
        fs::write(folder.path().join("broken.zip"), b"").unwrap();
        assert_eq!(pack_dir(&folder.path().join("broken.zip")), None);
    }

    #[test]
    fn overlays_apply_by_version() {
        let pack = tempfile::tempdir().unwrap();
        fs::write(
            pack.path().join("pack.mcmeta"),
            r#"{"overlays": {"entries": [
                {"min_format": 100, "max_format": [200, 0], "directory": "new"},
                {"min_format": [129, 1], "max_format": 200, "directory": "minor"},
                {"formats": [1, 60], "directory": "old"},
                {"formats": {"min_inclusive": 60, "max_inclusive": 999}, "directory": "wide"},
                {"formats": 129, "directory": "../outside"}
            ]}}"#,
        )
        .unwrap();
        assert_eq!(
            pack_roots(pack.path()),
            [
                pack.path().to_path_buf(),
                pack.path().join("new"),
                pack.path().join("wide")
            ]
        );
    }

    #[test]
    fn a_filter_hides_by_namespace_and_path() {
        let pack = tempfile::tempdir().unwrap();
        fs::write(
            pack.path().join("pack.mcmeta"),
            r#"{"filter": {"block": [
                {"namespace": "minecraft", "path": "recipe/.*_bed\\.json"},
                {"namespace": "^other$"}
            ]}}"#,
        )
        .unwrap();
        let filter = PackFilter::read(pack.path());
        assert!(filter.hides("recipe", "minecraft:red_bed", "json"));
        assert!(!filter.hides("recipe", "minecraft:stick", "json"));
        assert!(!filter.hides("recipe", "mine:red_bed", "json"));
        assert!(filter.hides("function", "other:tick", "mcfunction"));
    }
}
