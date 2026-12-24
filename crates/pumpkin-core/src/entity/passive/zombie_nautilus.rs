use crate::entity::passive::nautilus::NautilusEntity;

/// Shares `NautilusEntity`, which picks the zombie rules, sounds and brain from its entity type.
pub type ZombieNautilusEntity = NautilusEntity;

#[cfg(test)]
mod tests {
    use pumpkin_data::data_component_impl::EquipmentSlot;
    use pumpkin_data::entity::EntityType;
    use pumpkin_nbt::compound::NbtCompound;
    use pumpkin_util::math::vector3::Vector3;

    use super::*;
    use crate::entity::ageable::AgeableMob;
    use crate::entity::ai::test_support::world;
    use crate::entity::mob::Mob;
    use crate::entity::{Entity, EntityBase};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[tokio::test]
    async fn zombie_nautilus_variant_and_adult_invariants() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let nautilus = ZombieNautilusEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 60.0, 0.0),
            &EntityType::ZOMBIE_NAUTILUS,
        ));

        assert!(nautilus.sun_protection_slot() == EquipmentSlot::BODY);
        assert!(nautilus.burns_in_daylight());
        assert!(!nautilus.can_be_a_baby());

        let mut nbt = NbtCompound::new();
        nbt.put_int("Age", -24000);
        nbt.put_string("variant", "minecraft:warm".to_string());
        EntityBase::read_nbt_non_mut(nautilus.as_ref(), &nbt);

        assert!(!nautilus.is_baby());
        assert_eq!(nautilus.variant_name(), "minecraft:warm");

        let mut written = NbtCompound::new();
        EntityBase::write_nbt(nautilus.as_ref(), &mut written);
        assert_eq!(written.get_string("variant"), Some("minecraft:warm"));
        assert!(written.get("Age").is_none());

        world.level.shutdown().await;
        Ok(())
    }
}
