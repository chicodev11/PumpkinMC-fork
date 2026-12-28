use crate::data_component_impl::basic::SoundEvent;
use crate::data_component_impl::{
    DataComponentImpl, IDSet, IdOr, get_idor, put_idor, put_unless_default,
};
use crate::effect::StatusEffect;
use crate::item::Item;
use crate::item_stack::ItemStack;
use crate::sound::Sound;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

#[derive(Clone, Debug, PartialEq)]
pub struct FoodImpl {
    pub nutrition: i32,
    pub saturation: f32,
    pub can_always_eat: bool,
}
impl FoodImpl {
    pub fn read_data(data: &NbtTag) -> Option<Self> {
        let compound = data.extract_compound()?;
        let nutrition = compound.get_int("nutrition")?;
        let saturation = compound.get_float("saturation")?;
        let can_always_eat = compound.get_bool("can_always_eat").unwrap_or(false);
        Some(Self {
            nutrition,
            saturation,
            can_always_eat,
        })
    }
}
impl DataComponentImpl for FoodImpl {
    fn write_data(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        compound.put_int("nutrition", self.nutrition);
        compound.put_float("saturation", self.saturation);
        put_unless_default(&mut compound, "can_always_eat", self.can_always_eat, false);
        NbtTag::Compound(compound)
    }
    default_impl!(Food);
}
impl Hash for FoodImpl {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.nutrition.hash(state);
        unsafe { (*(&raw const self.saturation).cast::<u32>()).hash(state) };
        self.can_always_eat.hash(state);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct StatusEffectInstance {
    pub effect_id: Cow<'static, str>,
    pub amplifier: i32,
    pub duration: i32,
    pub ambient: bool,
    pub show_particles: bool,
    pub show_icon: bool,
}

impl StatusEffectInstance {
    pub fn read_data(nbt: &NbtTag) -> Option<Self> {
        let compound = nbt.extract_compound()?;
        let effect_id = Cow::Owned(compound.get_string("id")?.to_string());
        // `ExtraCodecs.UNSIGNED_BYTE`
        let amplifier = i32::from(compound.get_int("amplifier").unwrap_or(0) as u8);
        let duration = compound.get_int("duration").unwrap_or(0);
        let ambient = compound.get_bool("ambient").unwrap_or(false);
        let show_particles = compound.get_bool("show_particles").unwrap_or(true);
        let show_icon = compound.get_bool("show_icon").unwrap_or(show_particles);
        Some(Self {
            effect_id,
            amplifier,
            duration,
            ambient,
            show_particles,
            show_icon,
        })
    }

    pub fn as_nbt(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        compound.put_string("id", self.effect_id.to_string());
        if self.amplifier != 0 {
            compound.put_byte("amplifier", self.amplifier as i8);
        }
        put_unless_default(&mut compound, "duration", self.duration, 0);
        put_unless_default(&mut compound, "ambient", self.ambient, false);
        put_unless_default(&mut compound, "show_particles", self.show_particles, true);
        compound.put_bool("show_icon", self.show_icon);
        NbtTag::Compound(compound)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConsumeAnimation {
    None,
    Eat,
    Drink,
    Block,
    Bow,
    Spear,
    Crossbow,
    Spyglass,
    Horn,
    Brush,
}

impl ConsumeAnimation {
    #[must_use]
    pub const fn to_str(&self) -> &'static str {
        match self {
            ConsumeAnimation::None => "none",
            ConsumeAnimation::Eat => "eat",
            ConsumeAnimation::Drink => "drink",
            ConsumeAnimation::Block => "block",
            ConsumeAnimation::Bow => "bow",
            ConsumeAnimation::Spear => "spear",
            ConsumeAnimation::Crossbow => "crossbow",
            ConsumeAnimation::Spyglass => "spyglass",
            ConsumeAnimation::Horn => "horn",
            ConsumeAnimation::Brush => "brush",
        }
    }
}
impl TryFrom<i32> for ConsumeAnimation {
    type Error = ();
    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Eat),
            2 => Ok(Self::Drink),
            3 => Ok(Self::Block),
            4 => Ok(Self::Bow),
            5 => Ok(Self::Spear),
            6 => Ok(Self::Crossbow),
            7 => Ok(Self::Spyglass),
            8 => Ok(Self::Horn),
            9 => Ok(Self::Brush),
            _ => Err(()),
        }
    }
}
impl FromStr for ConsumeAnimation {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "none" => Ok(Self::None),
            "eat" => Ok(Self::Eat),
            "drink" => Ok(Self::Drink),
            "block" => Ok(Self::Block),
            "bow" => Ok(Self::Bow),
            "spear" => Ok(Self::Spear),
            "crossbow" => Ok(Self::Crossbow),
            "spyglass" => Ok(Self::Spyglass),
            "horn" => Ok(Self::Horn),
            "brush" => Ok(Self::Brush),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConsumeEffect {
    ApplyEffects((Cow<'static, [StatusEffectInstance]>, f32)),
    RemoveEffects(IDSet<StatusEffect>),
    ClearAllEffects,
    /// Vanilla `TeleportRandomlyConsumeEffect(diameter, directionalParticles)`.
    TeleportRandomly(f32, bool),
    PlaySound(IdOr<SoundEvent>),
}
impl Hash for ConsumeEffect {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.to_str().hash(state);
        match self {
            ConsumeEffect::ApplyEffects(tuple) => {
                tuple.0.hash(state);
                unsafe { (*(&raw const tuple.1).cast::<u32>()).hash(state) };
            }
            ConsumeEffect::RemoveEffects(status_effect_instances) => {
                status_effect_instances.hash(state)
            }
            ConsumeEffect::ClearAllEffects => (),
            ConsumeEffect::TeleportRandomly(dst, directional_particles) => {
                dst.to_bits().hash(state);
                directional_particles.hash(state);
            }
            ConsumeEffect::PlaySound(id_or) => id_or.hash(state),
        }
    }
}
impl ConsumeEffect {
    pub fn to_str(&self) -> &str {
        match self {
            ConsumeEffect::ApplyEffects(_) => "apply_effects",
            ConsumeEffect::RemoveEffects(_) => "remove_effects",
            ConsumeEffect::ClearAllEffects => "clear_all_effects",
            ConsumeEffect::TeleportRandomly(..) => "teleport_randomly",
            ConsumeEffect::PlaySound(_) => "play_sound",
        }
    }
    pub fn registry_id(&self) -> u8 {
        match self {
            ConsumeEffect::ApplyEffects(_) => 0,
            ConsumeEffect::RemoveEffects(_) => 1,
            ConsumeEffect::ClearAllEffects => 2,
            ConsumeEffect::TeleportRandomly(..) => 3,
            ConsumeEffect::PlaySound(_) => 4,
        }
    }
    pub fn read_data(nbt: &NbtTag) -> Option<Self> {
        let compound = nbt.extract_compound()?;
        let r#type = compound.get_string("type")?;
        match r#type.strip_prefix("minecraft:").unwrap_or(r#type) {
            "remove_effects" => {
                let idset = IDSet::read(compound.get("effects")?)?;
                Some(Self::RemoveEffects(idset))
            }
            "clear_all_effects" => Some(Self::ClearAllEffects),
            "teleport_randomly" => {
                // Both fields are optional: diameter 16, directional particles on
                let dst = compound.get_float("diameter").unwrap_or(16.0);
                let directional_particles =
                    compound.get_bool("directional_particles").unwrap_or(true);
                Some(Self::TeleportRandomly(dst, directional_particles))
            }
            "play_sound" => {
                let sound = get_idor(compound, "sound", Sound::EntityGenericEat);
                Some(Self::PlaySound(sound))
            }
            "apply_effects" => {
                // Vanilla `ApplyStatusEffectsConsumeEffect`: `probability` defaults to 1
                let probability = compound.get_float("probability").unwrap_or(1.0);
                let effects_vec: Vec<StatusEffectInstance> = compound
                    .get_list("effects")?
                    .iter()
                    .filter_map(StatusEffectInstance::read_data)
                    .collect();
                let effects: Cow<'static, [StatusEffectInstance]> = Cow::Owned(effects_vec);
                Some(Self::ApplyEffects((effects, probability)))
            }
            _ => None,
        }
    }
    pub fn as_nbt(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        compound.put_string("type", format!("minecraft:{}", self.to_str()));
        match self {
            ConsumeEffect::ApplyEffects(data) => {
                let nbt_arr = data.0.iter().map(|x| x.as_nbt()).collect();
                compound.put_list("effects", nbt_arr);
                put_unless_default(&mut compound, "probability", data.1, 1.0);
            }
            ConsumeEffect::RemoveEffects(idset) => idset.write(&mut compound, "effects"),
            ConsumeEffect::ClearAllEffects => (),
            ConsumeEffect::TeleportRandomly(dst, directional_particles) => {
                put_unless_default(&mut compound, "diameter", *dst, 16.0);
                put_unless_default(
                    &mut compound,
                    "directional_particles",
                    *directional_particles,
                    true,
                );
            }
            ConsumeEffect::PlaySound(id_or) => {
                put_idor(&mut compound, "sound", id_or);
            }
        }
        NbtTag::Compound(compound)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConsumableImpl {
    pub consume_seconds: f32,
    pub animation: ConsumeAnimation,
    /// Optional since 26.4 (`Consumable.sound`); none plays no consume sound.
    pub sound_event: Option<IdOr<SoundEvent>>,
    pub consume_particles: bool,
    pub effects: Cow<'static, [ConsumeEffect]>,
}
impl ConsumableImpl {
    pub const fn new(
        consume_seconds: f32,
        animation: ConsumeAnimation,
        sound_event: Option<IdOr<SoundEvent>>,
        consume_particles: bool,
        effects: Cow<'static, [ConsumeEffect]>,
    ) -> Self {
        Self {
            consume_seconds,
            animation,
            sound_event,
            consume_particles,
            effects,
        }
    }
    #[must_use]
    pub fn consume_ticks(&self) -> i32 {
        (self.consume_seconds * 20.0) as i32
    }

    #[must_use]
    pub fn should_emit_particles_and_sounds(&self, use_item_remaining_ticks: i32) -> bool {
        let item_used_for_ticks = self.consume_ticks() - use_item_remaining_ticks;
        let wait_ticks_before_use_effects = (self.consume_ticks() as f32 * 0.218_75) as i32;
        item_used_for_ticks > wait_ticks_before_use_effects && use_item_remaining_ticks % 4 == 0
    }
    pub fn read_data(data: &NbtTag) -> Option<Self> {
        let compound = data.extract_compound()?;
        let consume_seconds = compound.get_float("consume_seconds").unwrap_or(1.6);
        let animation = compound
            .get_string("animation")
            .map_or(Ok(ConsumeAnimation::Eat), str::parse)
            .ok()?;
        let sound_event = compound
            .get("sound")
            .is_some()
            .then(|| get_idor(compound, "sound", Sound::EntityGenericEat));
        let consume_particles = compound.get_bool("has_consume_particles").unwrap_or(true);
        let opt_list = compound.get_list("on_consume_effects");
        let effects: Cow<'static, [ConsumeEffect]> = if let Some(effect_list) = opt_list {
            effect_list
                .iter()
                .filter_map(ConsumeEffect::read_data)
                .collect()
        } else {
            Cow::Borrowed(&[])
        };
        Some(Self {
            consume_seconds,
            animation,
            sound_event,
            consume_particles,
            effects,
        })
    }
}
impl DataComponentImpl for ConsumableImpl {
    fn write_data(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        put_unless_default(&mut compound, "consume_seconds", self.consume_seconds, 1.6);
        if self.animation != ConsumeAnimation::Eat {
            compound.put_string("animation", self.animation.to_str().to_string());
        }
        if let Some(sound_event) = &self.sound_event {
            put_idor(&mut compound, "sound", sound_event);
        }
        put_unless_default(
            &mut compound,
            "has_consume_particles",
            self.consume_particles,
            true,
        );
        if !self.effects.is_empty() {
            let nbt_vec = self.effects.iter().map(|x| x.as_nbt()).collect();
            compound.put_list("on_consume_effects", nbt_vec);
        }
        NbtTag::Compound(compound)
    }
    default_impl!(Consumable);
}
impl Hash for ConsumableImpl {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        unsafe { (*(&raw const self.consume_seconds).cast::<u32>()).hash(state) };
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UseEffectsImpl {
    pub can_sprint: bool,
    pub interact_vibrations: bool,
    pub speed_multiplier: f32,
}
impl Default for UseEffectsImpl {
    fn default() -> Self {
        Self::DEFAULT
    }
}
impl Eq for UseEffectsImpl {}
impl Hash for UseEffectsImpl {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.can_sprint.hash(state);
        self.interact_vibrations.hash(state);
        self.speed_multiplier.to_bits().hash(state);
    }
}
impl UseEffectsImpl {
    pub const DEFAULT: Self = Self {
        can_sprint: false,
        interact_vibrations: true,
        speed_multiplier: 0.2,
    };

    pub fn read_data(data: &NbtTag) -> Option<Self> {
        let Some(compound) = data.extract_compound() else {
            return Some(Self::DEFAULT);
        };
        Some(Self {
            can_sprint: compound.get_bool("can_sprint").unwrap_or(false),
            interact_vibrations: compound.get_bool("interact_vibrations").unwrap_or(true),
            speed_multiplier: compound.get_float("speed_multiplier").unwrap_or(0.2),
        })
    }
}
impl DataComponentImpl for UseEffectsImpl {
    fn write_data(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        put_unless_default(&mut compound, "can_sprint", self.can_sprint, false);
        put_unless_default(
            &mut compound,
            "interact_vibrations",
            self.interact_vibrations,
            true,
        );
        put_unless_default(
            &mut compound,
            "speed_multiplier",
            self.speed_multiplier,
            0.2,
        );
        NbtTag::Compound(compound)
    }
    default_impl!(UseEffects);
}

#[derive(Clone)]
pub struct UseRemainderImpl {
    pub remainder: Option<ItemStack>,
}
impl std::fmt::Debug for UseRemainderImpl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UseRemainderImpl")
            .field(
                "remainder",
                &self.remainder.as_ref().map(|s| s.item.registry_key),
            )
            .finish()
    }
}
impl PartialEq for UseRemainderImpl {
    fn eq(&self, other: &Self) -> bool {
        match (&self.remainder, &other.remainder) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.item_count == b.item_count && a.are_items_and_components_equal(b)
            }
            _ => false,
        }
    }
}
impl Eq for UseRemainderImpl {}
impl UseRemainderImpl {
    pub fn read_data(data: &NbtTag) -> Option<Self> {
        Some(Self {
            remainder: Some(ItemStack::read_item_stack_template(data)?),
        })
    }

    /// Mirrors vanilla's `UseRemainder.convertIntoRemainder`.
    pub fn convert_into_remainder(
        &self,
        used_stack: ItemStack,
        stack_count_before_using: u8,
        has_infinite_materials: bool,
        on_extra_created_remainder: impl FnOnce(ItemStack),
    ) -> ItemStack {
        if has_infinite_materials || used_stack.item_count >= stack_count_before_using {
            return used_stack;
        }
        let Some(remainder_stack) = self.remainder.clone() else {
            return used_stack;
        };
        if used_stack.is_empty() {
            return remainder_stack;
        }
        on_extra_created_remainder(remainder_stack);
        used_stack
    }
}
impl DataComponentImpl for UseRemainderImpl {
    fn write_data(&self) -> NbtTag {
        self.remainder.as_ref().map_or_else(
            || NbtTag::Compound(NbtCompound::new()),
            ItemStack::write_item_stack_template,
        )
    }
    default_impl!(UseRemainder);
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct VillagerFoodImpl {
    pub nutrition: i32,
}
impl VillagerFoodImpl {
    pub fn read_data(data: &NbtTag) -> Option<Self> {
        let nutrition = match data {
            NbtTag::Int(n) => *n,
            NbtTag::Compound(c) => c.get_int("nutrition")?,
            _ => return None,
        };
        Some(Self { nutrition })
    }
}
impl DataComponentImpl for VillagerFoodImpl {
    fn write_data(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        compound.put_int("nutrition", self.nutrition);
        NbtTag::Compound(compound)
    }
    default_impl!(VillagerFood);
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UseCooldownImpl {
    pub seconds: f32,
    pub cooldown_group: Option<String>,
}
impl UseCooldownImpl {
    pub fn new(seconds: f32, cooldown_group: Option<String>) -> Self {
        Self {
            seconds,
            cooldown_group,
        }
    }
    pub fn read_data(data: &NbtTag) -> Option<Self> {
        let compound = data.extract_compound()?;
        let seconds = compound.get_float("seconds")?;
        let cooldown_group = compound.get_string("cooldown_group").map(|s| s.to_string());
        Some(Self {
            seconds,
            cooldown_group,
        })
    }
}
impl DataComponentImpl for UseCooldownImpl {
    fn write_data(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        compound.put_float("seconds", self.seconds);
        if let Some(group) = &self.cooldown_group {
            compound.put_string("cooldown_group", group.clone());
        }
        NbtTag::Compound(compound)
    }
    default_impl!(UseCooldown);
}
impl Eq for UseCooldownImpl {}
impl Hash for UseCooldownImpl {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.seconds.to_bits().hash(state);
        self.cooldown_group.hash(state);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct PotionContentsImpl {
    pub potion_id: Option<i32>,
    pub custom_color: Option<i32>,
    pub custom_effects: Vec<StatusEffectInstance>,
    pub custom_name: Option<String>,
}
impl PotionContentsImpl {
    pub fn read_data(tag: &NbtTag) -> Option<Self> {
        let potion_by_name = |name: &str| {
            let name = name.strip_prefix("minecraft:").unwrap_or(name);
            crate::potion::Potion::from_name(name).map(|p| p.id as i32)
        };
        // Vanilla also takes the id of a potion alone.
        if let NbtTag::String(name) = tag {
            return Some(Self {
                potion_id: Some(potion_by_name(name)?),
                custom_color: None,
                custom_effects: Vec::new(),
                custom_name: None,
            });
        }
        let compound = tag.extract_compound()?;
        let potion_id = if let Some(id) = compound.get_int("potion") {
            Some(id)
        } else if let Some(name) = compound.get_string("potion") {
            potion_by_name(name)
        } else {
            None
        };
        let custom_color = compound.get_int("custom_color");
        let custom_name = compound.get_string("custom_name").map(|s| s.to_string());
        let custom_effects = compound
            .get_list("custom_effects")
            .map(|list| {
                list.iter()
                    .filter_map(StatusEffectInstance::read_data)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Some(Self {
            potion_id,
            custom_color,
            custom_effects,
            custom_name,
        })
    }

    /// Vanilla `PotionContents.getName`: the prefix with the custom name or the potion's name,
    /// which the long and strong potions share with the plain one.
    #[must_use]
    pub fn name(&self, prefix: &str) -> pumpkin_util::text::TextComponent {
        let suffix = self.custom_name.as_deref().or_else(|| {
            let id = u8::try_from(self.potion_id?).ok()?;
            let name = crate::potion::Potion::from_id(id)?.name;
            Some(
                name.strip_prefix("long_")
                    .or_else(|| name.strip_prefix("strong_"))
                    .unwrap_or(name),
            )
        });
        crate::item_stack::translated(format!("{prefix}{}", suffix.unwrap_or("empty")), Vec::new())
    }
}
impl DataComponentImpl for PotionContentsImpl {
    fn write_data(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        if let Some(potion_id) = self.potion_id {
            match u8::try_from(potion_id)
                .ok()
                .and_then(crate::potion::Potion::from_id)
            {
                Some(potion) => {
                    compound.put_string("potion", format!("minecraft:{}", potion.name));
                }
                None => compound.put_int("potion", potion_id),
            }
        }
        if let Some(color) = self.custom_color {
            compound.put_int("custom_color", color);
        }
        if !self.custom_effects.is_empty() {
            compound.put_list(
                "custom_effects",
                self.custom_effects
                    .iter()
                    .map(StatusEffectInstance::as_nbt)
                    .collect(),
            );
        }
        if let Some(name) = &self.custom_name {
            compound.put_string("custom_name", name.clone());
        }
        NbtTag::Compound(compound)
    }
    default_impl!(PotionContents);
}

#[derive(Clone, Debug, PartialEq)]
pub struct PotionDurationScaleImpl {
    pub scale: f32,
}
impl PotionDurationScaleImpl {
    pub fn read_data(data: &NbtTag) -> Option<Self> {
        data.extract_float().map(|scale| Self { scale })
    }
}
impl DataComponentImpl for PotionDurationScaleImpl {
    fn write_data(&self) -> NbtTag {
        NbtTag::Float(self.scale)
    }
    default_impl!(PotionDurationScale);
}
impl Hash for PotionDurationScaleImpl {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.scale.to_bits().hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::{DataComponentImpl, PotionDurationScaleImpl};
    use crate::item::Item;

    #[test]
    fn potion_duration_scale_round_trips_as_a_float() {
        let scale = PotionDurationScaleImpl { scale: 0.125 };
        let encoded = scale.write_data();
        let decoded = PotionDurationScaleImpl::read_data(&encoded).expect("scale should decode");

        assert_eq!(decoded, scale);
    }

    #[test]
    fn generated_arrow_duration_scale_is_data_driven() {
        let scale = Item::TIPPED_ARROW
            .components
            .iter()
            .find_map(|(id, component)| {
                (*id == crate::data_component::DataComponent::PotionDurationScale)
                    .then(|| component.as_any().downcast_ref::<PotionDurationScaleImpl>())
                    .flatten()
            })
            .expect("tipped arrows should have a duration scale");

        assert_eq!(scale.scale, 0.125);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct SuspiciousStewEffect {
    pub effect: Cow<'static, str>,
    pub duration: i32,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct SuspiciousStewEffectsImpl {
    pub effects: Cow<'static, [SuspiciousStewEffect]>,
}
impl SuspiciousStewEffectsImpl {
    pub const EMPTY: Self = Self {
        effects: Cow::Borrowed(&[]),
    };

    pub fn read_data(data: &NbtTag) -> Option<Self> {
        Some(Self {
            effects: Cow::Owned(
                data.extract_list()?
                    .iter()
                    .filter_map(|tag| {
                        let effect = tag.extract_compound()?;
                        Some(SuspiciousStewEffect {
                            effect: Cow::Owned(effect.get_string("id")?.to_owned()),
                            duration: effect.get_int("duration").unwrap_or(160),
                        })
                    })
                    .collect(),
            ),
        })
    }
}
impl DataComponentImpl for SuspiciousStewEffectsImpl {
    fn write_data(&self) -> NbtTag {
        NbtTag::List(
            self.effects
                .iter()
                .map(|effect| {
                    let mut nbt = NbtCompound::new();
                    nbt.put_string("id", effect.effect.to_string());
                    // Vanilla leaves out `SuspiciousStewEffects.DEFAULT_DURATION`.
                    put_unless_default(&mut nbt, "duration", effect.duration, 160);
                    NbtTag::Compound(nbt)
                })
                .collect(),
        )
    }
    default_impl!(SuspiciousStewEffects);
}
