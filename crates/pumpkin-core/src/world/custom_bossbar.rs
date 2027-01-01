use crate::entity::player::Player;
use crate::server::Server;
use crate::world::bossbar::{Bossbar, BossbarColor, BossbarDivisions, BossbarFlags};
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::math::java_string_hash;
use pumpkin_util::text::TextComponent;
use pumpkin_util::version::JavaMinecraftVersion;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum BossbarUpdateError {
    #[error("Invalid resource location")]
    InvalidResourceLocation(String),
    #[error("No changes")]
    NoChanges(&'static str, Option<&'static str>),
}

/// The flags with the names vanilla saves them under.
const SAVED_FLAGS: [(&str, BossbarFlags); 3] = [
    ("DarkenScreen", BossbarFlags::DARKEN_SKY),
    ("PlayBossMusic", BossbarFlags::DRAGON_BAR),
    ("CreateWorldFog", BossbarFlags::CREATE_FOG),
];

/// Vanilla `CustomBossEvent`, a boss bar made with `/bossbar`.
#[derive(Clone)]
pub struct CustomBossbar {
    pub namespace: String,
    pub bossbar_data: Bossbar,
    pub max: i32,
    pub value: i32,
    pub visible: bool,
    pub players: Vec<Uuid>,
}

impl CustomBossbar {
    #[deny(clippy::new_without_default)]
    #[must_use]
    pub const fn new(namespace: String, bossbar_data: Bossbar) -> Self {
        Self {
            namespace,
            bossbar_data,
            max: 100,
            value: 0,
            visible: true,
            players: vec![],
        }
    }

    /// Vanilla `CustomBossEvent.Packed.CODEC`: fields with their default value are left out.
    fn to_nbt(&self) -> NbtCompound {
        let bar = &self.bossbar_data;
        let mut tag = NbtCompound::new();
        tag.put(
            "Name",
            bar.title
                .to_nbt_tag_for_version(&JavaMinecraftVersion::V_26_4),
        );
        if self.visible {
            tag.put_bool("Visible", true);
        }
        if self.value != 0 {
            tag.put_int("Value", self.value);
        }
        if self.max != 100 {
            tag.put_int("Max", self.max);
        }
        if bar.color != BossbarColor::White {
            tag.put_string("Color", bar.color.name().to_owned());
        }
        if bar.division != BossbarDivisions::NoDivision {
            tag.put_string("Overlay", bar.division.name().to_owned());
        }
        for (name, flag) in SAVED_FLAGS {
            if bar.flags.contains(flag) {
                tag.put_bool(name, true);
            }
        }
        if !self.players.is_empty() {
            let players = self
                .players
                .iter()
                .map(|uuid| {
                    let bits = uuid.as_u128();
                    NbtTag::IntArray(
                        [96, 64, 32, 0]
                            .map(|shift| (bits >> shift) as u32 as i32)
                            .to_vec(),
                    )
                })
                .collect();
            tag.put_list("Players", players);
        }
        tag
    }

    /// `None` when the entry has no name, which vanilla requires.
    fn from_nbt(id: String, tag: &NbtCompound) -> Option<Self> {
        let mut bar = Bossbar::new(TextComponent::from_nbt(tag.get("Name")?));
        if let Some(color) = tag.get_string("Color").and_then(BossbarColor::from_name) {
            bar.color = color;
        }
        if let Some(division) = tag
            .get_string("Overlay")
            .and_then(BossbarDivisions::from_name)
        {
            bar.division = division;
        }
        for (name, flag) in SAVED_FLAGS {
            bar.flags.set(flag, tag.get_bool(name).unwrap_or(false));
        }
        let value = tag.get_int("Value").unwrap_or(0);
        let max = tag.get_int("Max").unwrap_or(100);
        bar.health = (value as f32 / max as f32).clamp(0.0, 1.0);
        let mut players = Vec::new();
        for player in tag.get_list("Players").unwrap_or_default() {
            if let NbtTag::IntArray(ints) = player
                && let [a, b, c, d] = ints[..]
            {
                let uuid = [a, b, c, d]
                    .iter()
                    .fold(0, |bits: u128, int| (bits << 32) | u128::from(*int as u32));
                players.push(Uuid::from_u128(uuid));
            }
        }
        Some(Self {
            namespace: id,
            bossbar_data: bar,
            max,
            value,
            visible: tag.get_bool("Visible").unwrap_or(false),
            players,
        })
    }
}

/// The bucket of an id in a Java `HashMap` with `count` entries, which decides the order vanilla
/// lists the bars in.
fn java_hash_map_bucket(id: &str, count: usize) -> u32 {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let hash = java_string_hash(namespace)
        .wrapping_mul(31)
        .wrapping_add(java_string_hash(path)) as u32;
    let mut capacity = 16;
    while count > capacity / 4 * 3 {
        capacity *= 2;
    }
    (hash ^ (hash >> 16)) & (capacity as u32 - 1)
}

pub struct CustomBossbars {
    pub custom_bossbars: FxHashMap<String, CustomBossbar>,
}

impl Default for CustomBossbars {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomBossbars {
    #[must_use]
    pub fn new() -> Self {
        Self {
            custom_bossbars: FxHashMap::default(),
        }
    }

    /// Vanilla `CustomBossEvents.CODEC`
    #[must_use]
    pub fn to_nbt(&self) -> NbtCompound {
        let mut data = NbtCompound::new();
        for bossbar in self.get_all_bossbars() {
            data.put_compound(&bossbar.namespace, bossbar.to_nbt());
        }
        data
    }

    #[must_use]
    pub fn from_nbt(data: &NbtCompound) -> Self {
        let custom_bossbars = data
            .child_tags
            .iter()
            .filter_map(|(id, tag)| {
                let NbtTag::Compound(tag) = tag else {
                    return None;
                };
                let id = id.to_string();
                Some((id.clone(), CustomBossbar::from_nbt(id, tag)?))
            })
            .collect();
        Self { custom_bossbars }
    }

    #[must_use]
    pub fn get_player_bars(&self, uuid: &Uuid) -> Option<Vec<&Bossbar>> {
        let mut player_bars: Vec<&Bossbar> = Vec::new();
        for bossbar in &self.custom_bossbars {
            if bossbar.1.visible && bossbar.1.players.contains(uuid) {
                player_bars.push(&bossbar.1.bossbar_data);
            }
        }
        if !player_bars.is_empty() {
            return Some(player_bars);
        }
        None
    }

    pub fn create_bossbar(&mut self, namespace: String, bossbar_data: Bossbar) {
        self.custom_bossbars.insert(
            namespace.clone(),
            CustomBossbar::new(namespace, bossbar_data),
        );
    }

    pub fn replace_bossbar(&mut self, resource_location: String, bossbar_data: CustomBossbar) {
        self.custom_bossbars.insert(resource_location, bossbar_data);
    }

    #[must_use]
    pub fn get_all_bossbars(&self) -> Vec<CustomBossbar> {
        let mut bossbars: Vec<CustomBossbar> = self.custom_bossbars.values().cloned().collect();
        let count = bossbars.len();
        bossbars.sort_by_cached_key(|bossbar| {
            (
                java_hash_map_bucket(&bossbar.namespace, count),
                bossbar.namespace.clone(),
            )
        });
        bossbars
    }

    #[must_use]
    pub fn get_bossbars_len(&self) -> usize {
        self.custom_bossbars.len()
    }

    #[must_use]
    pub fn get_bossbar(&self, resource_location: &str) -> Option<CustomBossbar> {
        let bossbar = self.custom_bossbars.get(resource_location);
        if let Some(bossbar) = bossbar {
            return Some(bossbar.clone());
        }
        None
    }

    pub fn remove_bossbar(
        &mut self,
        server: &Server,
        resource_location: String,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get(&resource_location).cloned();
        if let Some(bossbar) = bossbar {
            self.custom_bossbars.remove(&resource_location);

            let players: Vec<Arc<Player>> = server.get_all_players();

            let online_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));

            if bossbar.visible {
                for player in online_players {
                    player.remove_bossbar(bossbar.bossbar_data.uuid);
                }
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location,
        ))
    }

    #[must_use]
    pub fn has_bossbar(&self, resource_location: &str) -> bool {
        self.custom_bossbars.contains_key(resource_location)
    }

    pub fn update_value(
        &mut self,
        server: &Server,
        resource_location: String,
        value: i32,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(&resource_location);
        if let Some(bossbar) = bossbar {
            if bossbar.value == value {
                return Err(BossbarUpdateError::NoChanges("value", None));
            }

            let ratio = f64::from(value) / f64::from(bossbar.max);
            let health: f32 = if ratio < 0.0 {
                0.0
            } else if ratio > 1.0 {
                1.0
            } else {
                ratio as f32
            };

            bossbar.value = value;
            bossbar.bossbar_data.health = health;

            if !bossbar.visible {
                return Ok(());
            }

            let players: Vec<Arc<Player>> = server.get_all_players();
            let matching_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));
            for player in matching_players {
                player
                    .update_bossbar_health(&bossbar.bossbar_data.uuid, bossbar.bossbar_data.health);
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location,
        ))
    }

    pub fn update_max(
        &mut self,
        server: &Server,
        resource_location: String,
        max_value: i32,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(&resource_location);
        if let Some(bossbar) = bossbar {
            if bossbar.max == max_value {
                return Err(BossbarUpdateError::NoChanges("max", None));
            }

            let ratio = f64::from(bossbar.value) / f64::from(max_value);
            let health: f32 = if ratio < 0.0 {
                0.0
            } else if ratio > 1.0 {
                1.0
            } else {
                ratio as f32
            };

            bossbar.max = max_value;
            bossbar.bossbar_data.health = health;

            if !bossbar.visible {
                return Ok(());
            }

            let players: Vec<Arc<Player>> = server.get_all_players();
            let matching_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));
            for player in matching_players {
                player
                    .update_bossbar_health(&bossbar.bossbar_data.uuid, bossbar.bossbar_data.health);
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location,
        ))
    }

    pub fn update_health(
        &mut self,
        server: &Server,
        resource_location: String,
        max_value: i32,
        value: i32,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(&resource_location);
        if let Some(bossbar) = bossbar {
            if bossbar.value == value && bossbar.max == max_value {
                return Err(BossbarUpdateError::NoChanges("value", None));
            }

            let ratio = f64::from(value) / f64::from(max_value);

            let health: f32 = if ratio < 0.0 {
                0.0
            } else if ratio > 1.0 {
                1.0
            } else {
                ratio as f32
            };

            bossbar.value = value;
            bossbar.max = max_value;
            bossbar.bossbar_data.health = health;

            if !bossbar.visible {
                return Ok(());
            }

            let players: Vec<Arc<Player>> = server.get_all_players();
            let matching_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));
            for player in matching_players {
                player
                    .update_bossbar_health(&bossbar.bossbar_data.uuid, bossbar.bossbar_data.health);
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location,
        ))
    }

    pub fn update_visibility(
        &mut self,
        server: &Server,
        resource_location: String,
        new_visibility: bool,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(&resource_location);
        if let Some(bossbar) = bossbar {
            if bossbar.visible == new_visibility && new_visibility {
                return Err(BossbarUpdateError::NoChanges("visibility", Some("visible")));
            }

            if bossbar.visible == new_visibility && !new_visibility {
                return Err(BossbarUpdateError::NoChanges("visibility", Some("hidden")));
            }

            bossbar.visible = new_visibility;

            let players: Vec<Arc<Player>> = server.get_all_players();
            let online_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));

            for player in online_players {
                if bossbar.visible {
                    player.send_bossbar(&bossbar.bossbar_data);
                } else {
                    player.remove_bossbar(bossbar.bossbar_data.uuid);
                }
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location,
        ))
    }

    pub fn update_name(
        &mut self,
        server: &Server,
        resource_location: &str,
        new_title: &TextComponent,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(resource_location);
        if let Some(bossbar) = bossbar {
            if bossbar.bossbar_data.title == *new_title {
                return Err(BossbarUpdateError::NoChanges("name", None));
            }
            bossbar.bossbar_data.title = new_title.clone();

            let players: Vec<Arc<Player>> = server.get_all_players();
            let online_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));

            if bossbar.visible {
                for player in online_players {
                    player.update_bossbar_title(&bossbar.bossbar_data.uuid, new_title.clone());
                }
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location.to_string(),
        ))
    }

    pub fn update_color(
        &mut self,
        server: &Server,
        resource_location: &str,
        new_color: BossbarColor,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(resource_location);
        if let Some(bossbar) = bossbar {
            if bossbar.bossbar_data.color == new_color {
                return Err(BossbarUpdateError::NoChanges("color", None));
            }
            bossbar.bossbar_data.color = new_color;

            let players: Vec<Arc<Player>> = server.get_all_players();
            let online_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));

            if bossbar.visible {
                for player in online_players {
                    player.update_bossbar_style(
                        &bossbar.bossbar_data.uuid,
                        new_color,
                        bossbar.bossbar_data.division,
                    );
                }
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location.to_string(),
        ))
    }

    pub fn update_style(
        &mut self,
        server: &Server,
        resource_location: &str,
        new_style: BossbarDivisions,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(resource_location);
        if let Some(bossbar) = bossbar {
            if bossbar.bossbar_data.division == new_style {
                return Err(BossbarUpdateError::NoChanges("style", None));
            }
            bossbar.bossbar_data.division = new_style;

            let players: Vec<Arc<Player>> = server.get_all_players();
            let online_players = players
                .iter()
                .filter(|player| bossbar.players.contains(&player.gameprofile.id));

            if bossbar.visible {
                for player in online_players {
                    player.update_bossbar_style(
                        &bossbar.bossbar_data.uuid,
                        bossbar.bossbar_data.color,
                        new_style,
                    );
                }
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location.to_string(),
        ))
    }

    pub fn set_players(
        &mut self,
        server: &Server,
        resource_location: String,
        new_players: Vec<Uuid>,
    ) -> Result<(), BossbarUpdateError> {
        let bossbar = self.custom_bossbars.get_mut(&resource_location);
        if let Some(bossbar) = bossbar {
            // Get the difference between the old and new player list and remove bossbars from old players.
            let removed_players: Vec<Uuid> = bossbar
                .players
                .iter()
                .filter(|item| !new_players.contains(item))
                .copied()
                .collect();

            let added_players: Vec<Uuid> = new_players
                .iter()
                .filter(|item| !bossbar.players.contains(item))
                .copied()
                .collect();

            if removed_players.is_empty() && added_players.is_empty() {
                return Err(BossbarUpdateError::NoChanges("players", None));
            }

            if bossbar.visible {
                for uuid in removed_players {
                    let Some(player) = server.get_player_by_uuid(uuid) else {
                        continue;
                    };

                    player.remove_bossbar(bossbar.bossbar_data.uuid);
                }
            }

            bossbar.players = new_players;

            if !bossbar.visible {
                return Ok(());
            }

            for uuid in added_players {
                let Some(player) = server.get_player_by_uuid(uuid) else {
                    continue;
                };

                player.send_bossbar(&bossbar.bossbar_data);
            }

            return Ok(());
        }
        Err(BossbarUpdateError::InvalidResourceLocation(
            resource_location,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_bars_read_back_and_leave_defaults_out() {
        let mut bars = CustomBossbars::new();
        bars.create_bossbar(
            "test:plain".to_owned(),
            Bossbar::new(TextComponent::text("Plain")),
        );
        let mut bar = CustomBossbar::new(
            "test:full".to_owned(),
            Bossbar::new(TextComponent::text("Full")),
        );
        bar.bossbar_data.color = BossbarColor::Purple;
        bar.bossbar_data.division = BossbarDivisions::Notches12;
        bar.bossbar_data.flags = BossbarFlags::DRAGON_BAR;
        bar.value = 30;
        bar.max = 60;
        bar.visible = false;
        bar.players = vec![Uuid::from_u128(0x8000_0001_0000_0002_ffff_ffff_0000_0004)];
        bars.replace_bossbar("test:full".to_owned(), bar.clone());

        let data = bars.to_nbt();
        let plain = data.get_compound("test:plain").unwrap();
        assert_eq!(plain.child_tags.len(), 2);
        assert_eq!(plain.get_bool("Visible"), Some(true));

        let read = CustomBossbars::from_nbt(&data)
            .get_bossbar("test:full")
            .unwrap();
        assert_eq!(read.bossbar_data.title, bar.bossbar_data.title);
        assert!(read.bossbar_data.color == BossbarColor::Purple);
        assert!(read.bossbar_data.division == BossbarDivisions::Notches12);
        assert_eq!(read.bossbar_data.flags, BossbarFlags::DRAGON_BAR);
        assert_eq!((read.value, read.max, read.visible), (30, 60, false));
        assert_eq!(read.bossbar_data.health, 0.5);
        assert_eq!(read.players, bar.players);
    }
}
