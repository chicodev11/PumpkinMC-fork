use pumpkin_data::data_component_impl::{
    BaseColorImpl, ItemNameImpl, LodestoneTrackerImpl, PotionContentsImpl, ProfileImpl, Rarity,
    WrittenBookContentImpl,
};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::potion::Potion;
use pumpkin_data::translation;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::color::NamedColor;
use pumpkin_util::text::hover::{HoverEvent, ItemComponents};

/// Vanilla `ItemStack.getHoverName`: the custom name, a written book's title or the item's name.
#[must_use]
pub fn hover_name(stack: &ItemStack) -> TextComponent {
    if let Some(name) = stack.get_custom_name() {
        return name.clone();
    }
    if let Some(book) = stack.get_data_component::<WrittenBookContentImpl>()
        && !book.title.trim().is_empty()
    {
        return TextComponent::text(book.title.clone());
    }
    item_name(stack)
}

/// Vanilla `ItemStack.getItemName`: the name of the item, whatever the stack was renamed to.
#[must_use]
pub fn item_name(stack: &ItemStack) -> TextComponent {
    if let Some(name) = name_from_components(stack) {
        return name;
    }
    stack.get_data_component::<ItemNameImpl>().map_or_else(
        || stack.item.translated_name(),
        |name| TextComponent::translate(name.name.to_string(), []),
    )
}

/// The names of the items that override vanilla `Item.getName`.
#[expect(deprecated, reason = "the key comes from the components")]
fn name_from_components(stack: &ItemStack) -> Option<TextComponent> {
    let item = stack.item;
    if [
        &Item::POTION,
        &Item::SPLASH_POTION,
        &Item::LINGERING_POTION,
        &Item::TIPPED_ARROW,
    ]
    .contains(&item)
    {
        let contents = stack.get_data_component::<PotionContentsImpl>()?;
        let suffix = contents.custom_name.as_deref().unwrap_or_else(|| {
            contents
                .potion_id
                .and_then(|id| Potion::from_id(u8::try_from(id).ok()?))
                .map_or("empty", potion_base_name)
        });
        return Some(TextComponent::translate(
            format!("item.minecraft.{}.effect.{suffix}", item.registry_key),
            [],
        ));
    }
    if item == &Item::PLAYER_HEAD {
        let name = stack.get_data_component::<ProfileImpl>()?.name.clone()?;
        return Some(TextComponent::translate(
            translation::java::BLOCK_MINECRAFT_PLAYER_HEAD_NAMED,
            [TextComponent::text(name)],
        ));
    }
    if item == &Item::SHIELD {
        let base = stack.get_data_component::<BaseColorImpl>()?;
        return Some(TextComponent::translate(
            format!("item.minecraft.shield.{}", base.color),
            [],
        ));
    }
    (item == &Item::COMPASS && stack.get_data_component::<LodestoneTrackerImpl>().is_some())
        .then(|| TextComponent::translate(translation::java::ITEM_MINECRAFT_LODESTONE_COMPASS, []))
}

/// Vanilla `Potion.name`: the long and strong versions have the name of the plain one.
fn potion_base_name(potion: &Potion) -> &str {
    potion
        .name
        .strip_prefix("long_")
        .or_else(|| potion.name.strip_prefix("strong_"))
        .unwrap_or(potion.name)
}

/// Vanilla `ItemStack.getDisplayName`: the name in square brackets, in the rarity's color,
/// showing the item when hovered.
#[must_use]
pub fn display_name(stack: &ItemStack) -> TextComponent {
    let mut name = TextComponent::empty().add_child(hover_name(stack));
    if stack.has_custom_name() {
        name = name.italic();
    }
    let result = name.wrap_in_square_brackets();
    if stack.is_empty() {
        return result;
    }
    let components = stack.to_nbt().and_then(|nbt| {
        let components = nbt.get_compound("components")?.clone();
        if components.is_empty() {
            return None;
        }
        Some(ItemComponents(pumpkin_protocol::ser::nbt_tag_to_json_ext(
            &NbtTag::Compound(components),
            false,
        )))
    });
    result
        .color_named(match stack.get_rarity() {
            Rarity::Common => NamedColor::White,
            Rarity::Uncommon => NamedColor::Yellow,
            Rarity::Rare => NamedColor::Aqua,
            Rarity::Epic => NamedColor::LightPurple,
        })
        .hover_event(HoverEvent::ShowItem {
            id: format!("minecraft:{}", stack.item.registry_key).into(),
            count: Some(i32::from(stack.item_count)),
            components,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_are_bracketed_and_show_the_item() {
        let mut stack = ItemStack::new(3, &Item::NETHER_STAR);
        let name = serde_json::to_value(display_name(&stack)).unwrap();
        assert_eq!(name["translate"], "chat.square_brackets");
        assert_eq!(name["hover_event"]["id"], "minecraft:nether_star");
        assert_eq!(name["hover_event"]["count"], 3);
        assert!(name["hover_event"].get("components").is_none());

        stack.set_custom_name("Sun".to_string());
        let name = serde_json::to_value(display_name(&stack)).unwrap();
        assert_eq!(name["with"][0]["italic"], true);
        assert!(
            name["hover_event"]["components"]["minecraft:custom_name"].is_string()
                || name["hover_event"]["components"]["minecraft:custom_name"].is_object()
        );
    }

    fn key_of(stack: &ItemStack) -> String {
        serde_json::to_string(&hover_name(stack)).unwrap_or_default()
    }

    /// Vanilla's `getName` overrides.
    #[test]
    fn components_change_the_name() {
        let mut potion = ItemStack::new(1, &Item::SPLASH_POTION);
        potion.set_data_component(PotionContentsImpl {
            potion_id: Some(i32::from(Potion::LONG_SWIFTNESS.id)),
            custom_color: None,
            custom_effects: Vec::new(),
            custom_name: None,
        });
        assert!(key_of(&potion).contains("item.minecraft.splash_potion.effect.swiftness"));

        let mut shield = ItemStack::new(1, &Item::SHIELD);
        assert!(!key_of(&shield).contains("shield.red"));
        shield.set_data_component(BaseColorImpl {
            color: "red".to_string(),
        });
        assert!(key_of(&shield).contains("item.minecraft.shield.red"));

        let mut compass = ItemStack::new(1, &Item::COMPASS);
        compass.set_data_component(LodestoneTrackerImpl {
            target: None,
            tracked: true,
        });
        assert!(key_of(&compass).contains("item.minecraft.lodestone_compass"));
    }
}
