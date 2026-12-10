//! Conversions between WIT enums and game registries that go by name.

use std::sync::LazyLock;

use pumpkin_data::sound::Sound;
use pumpkin_wasm_host_common::wit_names::WitCases;

use crate::pumpkin;

static SOUNDS: LazyLock<Vec<Option<Sound>>> = LazyLock::new(|| {
    WitCases::parse(
        include_str!("../../pumpkin-plugin-wit/v0.2/sounds.wit"),
        "sound",
    )
    .entries(Sound::slice().iter().copied(), |sound| sound.to_name())
});

pub(crate) fn from_wit_sound(sound: pumpkin::plugin::sounds::Sound) -> wasmtime::Result<Sound> {
    SOUNDS[sound as usize]
        .ok_or_else(|| wasmtime::Error::msg(format!("{sound:?} is not in this game version")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_a_registry_entry() {
        assert!(SOUNDS.iter().all(Option::is_some));
        assert_eq!(
            from_wit_sound(pumpkin::plugin::sounds::Sound::MusicDiscFlurry).unwrap(),
            Sound::MusicDiscFlurry
        );
    }
}
