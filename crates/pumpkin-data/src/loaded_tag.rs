//! Tags whose contents follow the loaded datapacks.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{PoisonError, RwLock};

use crate::tag::{RegistryKey, get_latest_map};

/// What is in a tag, nested tags resolved.
#[derive(PartialEq, Eq)]
struct TagContents {
    /// Entry names, without `minecraft:`.
    values: &'static [&'static str],
    ids: &'static [u16],
}

/// A registry tag: the built-in vanilla contents, or those the loaded datapacks give it. Each
/// tag exists once, so references to it can be compared by address.
pub struct Tag {
    built_in: TagContents,
    /// Null without a datapack that changes the tag. Replaced contents are never freed.
    loaded: AtomicPtr<TagContents>,
}

impl PartialEq for Tag {
    fn eq(&self, other: &Self) -> bool {
        ptr::eq(self, other)
    }
}

impl Eq for Tag {}

impl Hash for Tag {
    fn hash<H: Hasher>(&self, state: &mut H) {
        ptr::hash(self, state);
    }
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Tag").field(&self.values()).finish()
    }
}

impl Tag {
    #[must_use]
    pub const fn new(values: &'static [&'static str], ids: &'static [u16]) -> Self {
        Self {
            built_in: TagContents { values, ids },
            loaded: AtomicPtr::new(ptr::null_mut()),
        }
    }

    fn loaded(&self) -> Option<&'static TagContents> {
        let loaded = self.loaded.load(Ordering::Acquire);
        // SAFETY: the pointer is null or comes from `Box::leak` in `set`, so it stays valid.
        unsafe { loaded.as_ref() }
    }

    fn contents(&self) -> &TagContents {
        self.loaded().unwrap_or(&self.built_in)
    }

    /// The names of the entries, without `minecraft:`.
    #[must_use]
    pub fn values(&self) -> &'static [&'static str] {
        self.contents().values
    }

    /// The ids of the entries.
    #[must_use]
    pub fn ids(&self) -> &'static [u16] {
        self.contents().ids
    }

    /// The ids vanilla's own data has, whatever the datapacks say: for what vanilla decides by
    /// class and this server groups with a tag.
    #[must_use]
    pub const fn built_in_ids(&self) -> &'static [u16] {
        self.built_in.ids
    }

    /// The names vanilla's own data has, without `minecraft:`.
    #[must_use]
    pub const fn built_in_values(&self) -> &'static [&'static str] {
        self.built_in.values
    }

    #[must_use]
    pub fn contains(&self, id: u16) -> bool {
        self.ids().contains(&id)
    }

    fn set(&self, loaded: Option<LoadedTag>) {
        let Some(LoadedTag { values, ids }) = loaded else {
            self.loaded.store(ptr::null_mut(), Ordering::Release);
            return;
        };
        let current = self.contents();
        let same = current.ids == ids
            && current.values.len() == values.len()
            && current.values.iter().zip(&values).all(|(a, b)| *a == b);
        // A reload that changes nothing leaks nothing.
        if same && (self.loaded().is_some() || !self.is_extra()) {
            return;
        }
        let values: Vec<&'static str> = values
            .into_iter()
            .map(|value| &*Box::leak(value.into_boxed_str()))
            .collect();
        let contents = Box::leak(Box::new(TagContents {
            values: Box::leak(values.into_boxed_slice()),
            ids: Box::leak(ids.into_boxed_slice()),
        }));
        self.loaded.store(contents, Ordering::Release);
    }

    /// Whether the tag may be one only a datapack has, which exists while it is loaded.
    const fn is_extra(&self) -> bool {
        self.built_in.values.is_empty()
    }
}

/// The contents a datapack gives a tag.
#[derive(Default)]
pub struct LoadedTag {
    /// Entry names, without `minecraft:`.
    pub values: Vec<String>,
    pub ids: Vec<u16>,
}

type ExtraTags = HashMap<RegistryKey, HashMap<&'static str, &'static Tag>>;

/// Every tag a datapack added so far. One that is no longer loaded has no contents.
static EXTRA: RwLock<Option<ExtraTags>> = RwLock::new(None);

/// The tag `name` (with its namespace, without `#`) of a registry, if it exists.
#[must_use]
pub fn get_tag(registry: RegistryKey, name: &str) -> Option<&'static Tag> {
    if let Some(tag) = get_latest_map(registry).get(name) {
        return Some(tag);
    }
    EXTRA
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(&registry)?
        .get(name)
        .copied()
        .filter(|tag| tag.loaded().is_some())
}

/// Every tag of a registry with its name.
#[must_use]
pub fn get_tags(registry: RegistryKey) -> Vec<(&'static str, &'static Tag)> {
    let mut tags: Vec<_> = get_latest_map(registry)
        .entries()
        .map(|(name, tag)| (*name, *tag))
        .collect();
    let extra = EXTRA.read().unwrap_or_else(PoisonError::into_inner);
    if let Some(extra) = extra.as_ref().and_then(|extra| extra.get(&registry)) {
        tags.extend(
            extra
                .iter()
                .filter(|(_, tag)| tag.loaded().is_some())
                .map(|(name, tag)| (*name, *tag)),
        );
    }
    tags
}

/// Makes the tags of a registry those of the datapacks: the ones in `loaded` get its contents,
/// the others their built-in ones back.
pub fn set_loaded_tags(registry: RegistryKey, mut loaded: HashMap<String, LoadedTag>) {
    for (name, tag) in get_latest_map(registry).entries() {
        tag.set(loaded.remove(*name));
    }
    let mut extra = EXTRA.write().unwrap_or_else(PoisonError::into_inner);
    let extra = extra.get_or_insert_default().entry(registry).or_default();
    for (name, tag) in extra.iter() {
        tag.set(loaded.remove(*name));
    }
    for (name, contents) in loaded {
        let tag: &'static Tag = Box::leak(Box::new(Tag::new(&[], &[])));
        tag.set(Some(contents));
        extra.insert(Box::leak(name.into_boxed_str()), tag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(values: &[&str], ids: &[u16]) -> LoadedTag {
        LoadedTag {
            values: values.iter().map(ToString::to_string).collect(),
            ids: ids.to_vec(),
        }
    }

    #[test]
    fn datapack_contents_replace_built_in_ones_until_unloaded() {
        // A registry no other test looks at: the tags are shared by the whole process.
        let registry = RegistryKey::Instrument;
        let name = *get_latest_map(registry).keys().next().unwrap();
        let tag = get_tag(registry, name).unwrap();
        let built_in = tag.values();

        set_loaded_tags(
            registry,
            HashMap::from([
                (name.to_string(), loaded(&["test:horn"], &[900])),
                ("test:empty".to_string(), LoadedTag::default()),
            ]),
        );
        assert_eq!(tag.values(), ["test:horn"]);
        assert!(tag.contains(900));
        assert_eq!(tag.built_in_values(), built_in);
        assert!(get_tag(registry, "test:empty").is_some());
        assert!(
            get_tags(registry)
                .iter()
                .any(|(name, _)| *name == "test:empty")
        );

        set_loaded_tags(registry, HashMap::new());
        assert_eq!(tag.values(), built_in);
        assert!(get_tag(registry, "test:empty").is_none());
    }
}
