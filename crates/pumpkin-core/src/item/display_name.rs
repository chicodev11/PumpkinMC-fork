use pumpkin_data::data_component_impl::{ItemNameImpl, Rarity, WrittenBookContentImpl};
use pumpkin_data::item_stack::ItemStack;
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
    stack.get_data_component::<ItemNameImpl>().map_or_else(
        || stack.item.translated_name(),
        |name| TextComponent::translate(name.name.to_string(), []),
    )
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
    use pumpkin_data::item::Item;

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
}
