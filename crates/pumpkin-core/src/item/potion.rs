use crate::entity::EntityBase;
use crate::entity::living::{EffectSource, LivingEntity};
use pumpkin_data::data_component_impl::PotionContentsImpl;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::potion::Potion;

/// Utilities for reading potion contents from an `ItemStack` and applying effects.
pub struct PotionContents;

/// An effect of a potion: type, duration, amplifier, ambient, show particles, show icon.
pub type PotionEffect = (&'static StatusEffect, i32, u8, bool, bool, bool);

/// Source context for applying potion effects (affects scaling rules).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PotionApplicationSource {
    /// Drinking.
    Normal,
    Arrow,
}

impl PotionApplicationSource {
    const fn instant_scale(self) -> Option<f64> {
        match self {
            Self::Arrow => None,
            Self::Normal => Some(1.0),
        }
    }
}

impl PotionContents {
    /// Vanilla `PotionContents.BASE_POTION_COLOR`.
    pub const BASE_COLOR: i32 = -13_083_194;

    /// Read effects from an `ItemStack`'s `PotionContents` data component.
    #[must_use]
    pub fn read_potion_effects(stack: &ItemStack) -> Vec<PotionEffect> {
        stack
            .get_data_component::<PotionContentsImpl>()
            .map(Self::all_effects)
            .unwrap_or_default()
    }

    /// The potion itself, without its custom effects.
    #[must_use]
    pub fn base_potion(contents: &PotionContentsImpl) -> Option<&'static Potion> {
        contents
            .potion_id
            .and_then(|id| u8::try_from(id).ok())
            .and_then(Potion::from_id)
    }

    /// Vanilla `getAllEffects`: those of the potion, then the custom ones.
    #[must_use]
    pub fn all_effects(contents: &PotionContentsImpl) -> Vec<PotionEffect> {
        let base = Self::base_potion(contents)
            .into_iter()
            .flat_map(|potion| potion.effects)
            .map(|effect| {
                (
                    effect.effect_type,
                    effect.duration,
                    effect.amplifier,
                    effect.ambient,
                    effect.show_particles,
                    effect.show_icon,
                )
            });
        let custom = contents.custom_effects.iter().filter_map(|effect| {
            Some((
                StatusEffect::from_minecraft_name(&effect.effect_id)?,
                effect.duration,
                effect.amplifier as u8,
                effect.ambient,
                effect.show_particles,
                effect.show_icon,
            ))
        });
        base.chain(custom).collect()
    }

    /// Vanilla `getColor`: the custom color, else the visible effects mixed by level.
    #[must_use]
    pub fn color(contents: &PotionContentsImpl) -> i32 {
        contents
            .custom_color
            .or_else(|| Self::effects_color(&Self::all_effects(contents)))
            .unwrap_or(Self::BASE_COLOR)
    }

    fn effects_color(effects: &[PotionEffect]) -> Option<i32> {
        let (mut red, mut green, mut blue, mut total) = (0, 0, 0, 0);
        for (effect, _, amplifier, _, visible, _) in effects {
            if !visible {
                continue;
            }
            let weight = i32::from(*amplifier) + 1;
            red += weight * ((effect.color >> 16) & 0xFF);
            green += weight * ((effect.color >> 8) & 0xFF);
            blue += weight * (effect.color & 0xFF);
            total += weight;
        }
        (total != 0)
            .then(|| -0x0100_0000 | ((red / total) << 16) | ((green / total) << 8) | (blue / total))
    }

    /// Vanilla `MobEffectInstance.withScaledDuration`.
    #[must_use]
    pub fn scaled_duration(duration: i32, scale: f32) -> i32 {
        if duration == -1 || duration == 0 {
            duration
        } else {
            ((duration as f32 * scale).floor() as i32).max(1)
        }
    }

    /// Vanilla `LivingEntity.isAffectedByPotions`.
    #[must_use]
    pub fn affects(entity: &dyn EntityBase) -> bool {
        entity.get_entity().entity_type != &EntityType::ARMOR_STAND
            && entity
                .get_living_entity()
                .is_some_and(|living| living.health.load() > 0.0)
    }

    /// Apply instant or duration effects to a target living entity.
    pub fn apply_effects_to(
        target: &LivingEntity,
        effects: Vec<PotionEffect>,
        scale: f32,
        source: PotionApplicationSource,
        effect_source: Option<EffectSource<'_>>,
        entity_source: Option<&dyn crate::entity::EntityBase>,
    ) {
        for (effect_type, duration, amplifier, ambient, show_particles, show_icon) in effects {
            // Like vanilla, instant effects are applied once and never added to the active
            // effects, where they would linger.
            if !target.apply_instant_effect(
                effect_type,
                amplifier,
                source.instant_scale(),
                effect_source,
            ) {
                let eff = pumpkin_data::potion::Effect {
                    effect_type,
                    duration: Self::scaled_duration(duration, scale),
                    amplifier,
                    ambient,
                    show_particles,
                    show_icon,
                    blend: false,
                };
                target.add_effect_with_source(eff, entity_source);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PotionApplicationSource, PotionContents};
    use pumpkin_data::data_component_impl::PotionDurationScaleImpl;
    use pumpkin_data::item::Item;
    use pumpkin_data::item_stack::ItemStack;

    #[test]
    fn tipped_arrow_scale_shortens_duration_without_reducing_instant_potency() {
        let tipped_arrow = ItemStack::new(1, &Item::TIPPED_ARROW);
        let scale = tipped_arrow
            .get_data_component::<PotionDurationScaleImpl>()
            .expect("tipped arrows should define a potion duration scale")
            .scale;

        assert_eq!(PotionContents::scaled_duration(1, scale), 1);
        assert_eq!(PotionContents::scaled_duration(-1, scale), -1);
        assert_eq!(PotionContents::scaled_duration(160, scale), 20);
        assert_eq!(PotionApplicationSource::Arrow.instant_scale(), None);
    }
}
