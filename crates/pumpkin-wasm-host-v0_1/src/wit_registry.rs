//! Conversions between the frozen v0.1 WIT enums and the game registries. They go by name: the
//! registries gained entries after v0.1, so the positions differ.

use std::sync::LazyLock;

use pumpkin_data::{
    biome::Biome, data_component::DataComponent, entity::EntityType, particle::Particle,
    sound::Sound,
};
use pumpkin_wasm_host_common::wit_names::WitCases;

use crate::pumpkin;
use pumpkin::plugin::{
    biomes::Biome as WitBiome, data_components::DataComponent as WitDataComponent,
    entity_types::EntityType as WitEntityType, particles::Particle as WitParticle,
};

static BIOME_CASES: LazyLock<WitCases> = LazyLock::new(|| {
    WitCases::parse(
        include_str!("../../pumpkin-plugin-wit/v0.1/biomes.wit"),
        "biome",
    )
});
static ENTITY_TYPE_CASES: LazyLock<WitCases> = LazyLock::new(|| {
    WitCases::parse(
        include_str!("../../pumpkin-plugin-wit/v0.1/entity-types.wit"),
        "entity-type",
    )
});
static DATA_COMPONENT_CASES: LazyLock<WitCases> = LazyLock::new(|| {
    WitCases::parse(
        include_str!("../../pumpkin-plugin-wit/v0.1/data-components.wit"),
        "data-component",
    )
});

static ENTITY_TYPES: LazyLock<Vec<Option<&'static EntityType>>> = LazyLock::new(|| {
    ENTITY_TYPE_CASES.entries(EntityType::ALL.iter().copied(), |entity_type| {
        entity_type.resource_name
    })
});
static DATA_COMPONENTS: LazyLock<Vec<Option<DataComponent>>> = LazyLock::new(|| {
    DATA_COMPONENT_CASES.entries(
        (0..=u8::MAX).map_while(DataComponent::try_from_id),
        DataComponent::to_name,
    )
});
static PARTICLES: LazyLock<Vec<Option<Particle>>> = LazyLock::new(|| {
    WitCases::parse(
        include_str!("../../pumpkin-plugin-wit/v0.1/particles.wit"),
        "particle",
    )
    .entries((0..=u16::MAX).map_while(Particle::from_id), |particle| {
        particle.to_name()
    })
});
static SOUNDS: LazyLock<Vec<Option<Sound>>> = LazyLock::new(|| {
    WitCases::parse(
        include_str!("../../pumpkin-plugin-wit/v0.1/sounds.wit"),
        "sound",
    )
    .entries(Sound::slice().iter().copied(), |sound| sound.to_name())
});

pub(crate) fn from_wit_sound(sound: pumpkin::plugin::sounds::Sound) -> wasmtime::Result<Sound> {
    SOUNDS[sound as usize]
        .ok_or_else(|| wasmtime::Error::msg(format!("{sound:?} is not in this game version")))
}

/// `None` for a component v0.1 does not know.
pub(crate) fn to_wit_data_component(id: DataComponent) -> Option<WitDataComponent> {
    let index = DATA_COMPONENT_CASES.index_of(id.to_name())?;
    // SAFETY: the index is the discriminant of a case of this enum.
    Some(unsafe { std::mem::transmute::<u8, WitDataComponent>(index as u8) })
}

pub(crate) fn from_wit_data_component(id: WitDataComponent) -> wasmtime::Result<DataComponent> {
    DATA_COMPONENTS[id as usize]
        .ok_or_else(|| wasmtime::Error::msg(format!("{id:?} is not in this game version")))
}

pub(crate) fn to_wit_biome(biome: &Biome) -> wasmtime::Result<WitBiome> {
    let index = BIOME_CASES.index_of(biome.registry_id).ok_or_else(|| {
        wasmtime::Error::msg(format!(
            "Plugin API v0.1 has no biome {}",
            biome.registry_id
        ))
    })?;
    // SAFETY: the index is the discriminant of a case of this enum.
    Ok(unsafe { std::mem::transmute::<u8, WitBiome>(index as u8) })
}

pub(crate) fn to_wit_entity_type(name: &str) -> wasmtime::Result<WitEntityType> {
    let index = ENTITY_TYPE_CASES.index_of(name).ok_or_else(|| {
        wasmtime::Error::msg(format!("Plugin API v0.1 has no entity type {name}"))
    })?;
    // SAFETY: the index is the discriminant of a case of this enum.
    Ok(unsafe { std::mem::transmute::<u8, WitEntityType>(index as u8) })
}

pub(crate) fn from_wit_entity_type(
    entity_type: WitEntityType,
) -> wasmtime::Result<&'static EntityType> {
    ENTITY_TYPES[entity_type as usize]
        .ok_or_else(|| wasmtime::Error::msg(format!("{entity_type:?} is not in this game version")))
}

pub(crate) fn from_wit_particle(particle: WitParticle) -> wasmtime::Result<Particle> {
    PARTICLES[particle as usize]
        .ok_or_else(|| wasmtime::Error::msg(format!("{particle:?} is not in this game version")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v0_1_cases_map_by_name() {
        assert_eq!(
            from_wit_particle(WitParticle::HappyVillager).unwrap(),
            Particle::HappyVillager
        );
        assert_eq!(
            from_wit_particle(WitParticle::SulfurCubeGoo).unwrap(),
            Particle::SulfurCubeGoo
        );
        assert!(from_wit_particle(WitParticle::ItemSnowball).is_err());
        assert_eq!(
            from_wit_sound(pumpkin::plugin::sounds::Sound::MusicDiscWard).unwrap(),
            Sound::MusicDiscWard
        );
        assert_eq!(
            from_wit_entity_type(WitEntityType::Zombie).unwrap().id,
            EntityType::ZOMBIE.id
        );
        assert!(matches!(
            to_wit_entity_type("zombie"),
            Ok(WitEntityType::Zombie)
        ));
        assert!(to_wit_entity_type("frostbite").is_err());
        assert!(matches!(
            to_wit_biome(&Biome::WOODED_BADLANDS),
            Ok(WitBiome::WoodedBadlands)
        ));
        assert!(ENTITY_TYPES.iter().all(Option::is_some));
        assert!(DATA_COMPONENTS.iter().all(Option::is_some));
        for id in DATA_COMPONENTS.iter().flatten() {
            let wit = to_wit_data_component(*id).unwrap();
            assert_eq!(from_wit_data_component(wit).unwrap(), *id);
        }
        assert!(to_wit_data_component(DataComponent::DispenseBehavior).is_none());
    }
}
