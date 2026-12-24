//! Vanilla `TextComponentTagVisitor`: NBT as text, with syntax colours.

use pumpkin_nbt::snbt;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::color::NamedColor;

/// Compounds and lists nested deeper than this are folded.
const MAX_DEPTH: usize = 64;
/// Numbers of an array shown before the rest is folded.
const MAX_LENGTH: usize = 128;

const KEY: NamedColor = NamedColor::Aqua;
const STRING: NamedColor = NamedColor::Green;
const NUMBER: NamedColor = NamedColor::Gold;
const NUMBER_TYPE: NamedColor = NamedColor::Red;

/// Vanilla `TextComponentTagVisitor("", styling).visit(tag)`: `plain` leaves out the colours.
/// Keys are sorted, as our compounds don't keep an order.
#[must_use]
pub fn snbt_component(tag: &NbtTag, plain: bool) -> TextComponent {
    let mut visitor = Visitor {
        plain,
        result: TextComponent::empty(),
    };
    visitor.visit(tag, 0);
    visitor.result
}

struct Visitor {
    plain: bool,
    result: TextComponent,
}

impl Visitor {
    fn append(&mut self, text: impl Into<String>) {
        self.result.0.extra.push(TextComponent::text(text.into()).0);
    }

    fn append_colored(&mut self, text: impl Into<String>, color: NamedColor) {
        let mut text = TextComponent::text(text.into());
        if !self.plain {
            text = text.color_named(color);
        }
        self.result.0.extra.push(text.0);
    }

    fn number(&mut self, value: impl Into<String>, suffix: &'static str) {
        self.append_colored(value, NUMBER);
        if !suffix.is_empty() {
            self.append_colored(suffix, NUMBER_TYPE);
        }
    }

    fn quoted(&mut self, value: &str, color: NamedColor) {
        // The quotes are one byte each.
        let quoted = snbt::quote_and_escape(value);
        let quote = &quoted[..1];
        self.append(quote);
        self.append_colored(&quoted[1..quoted.len() - 1], color);
        self.append(quote);
    }

    fn array<T: ToString>(&mut self, prefix: &'static str, values: &[T], suffix: &'static str) {
        self.append("[");
        self.append_colored(prefix, NUMBER_TYPE);
        self.append(";");
        for (index, value) in values.iter().take(MAX_LENGTH).enumerate() {
            self.append(" ");
            self.number(value.to_string(), suffix);
            if index != values.len() - 1 {
                self.append(",");
            }
        }
        if values.len() > MAX_LENGTH {
            self.append_colored("<...>", NamedColor::Gray);
        }
        self.append("]");
    }

    fn folded(&mut self, open: &'static str, close: &'static str) {
        self.append(open);
        self.append_colored("<...>", NamedColor::Gray);
        self.append(close);
    }

    fn visit(&mut self, tag: &NbtTag, depth: usize) {
        match tag {
            NbtTag::End => {}
            NbtTag::Byte(value) => self.number(value.to_string(), "b"),
            NbtTag::Short(value) => self.number(value.to_string(), "s"),
            NbtTag::Int(value) => self.number(value.to_string(), ""),
            NbtTag::Long(value) => self.number(value.to_string(), "L"),
            NbtTag::Float(value) => self.number(snbt::float_to_string(*value), "f"),
            NbtTag::Double(value) => self.number(snbt::double_to_string(*value), "d"),
            NbtTag::String(value) => self.quoted(value, STRING),
            NbtTag::ByteArray(value) => self.array("B", value, "b"),
            NbtTag::IntArray(value) => self.array("I", value, ""),
            NbtTag::LongArray(value) => self.array("L", value, "L"),
            NbtTag::List(list) if depth >= MAX_DEPTH && !list.is_empty() => {
                self.folded("[", "]");
            }
            NbtTag::List(list) => {
                self.append("[");
                for (index, element) in list.iter().enumerate() {
                    if index != 0 {
                        self.append(",");
                        self.append(" ");
                    }
                    self.visit(element, depth + 1);
                }
                self.append("]");
            }
            NbtTag::Compound(compound) if depth >= MAX_DEPTH && !compound.child_tags.is_empty() => {
                self.folded("{", "}");
            }
            NbtTag::Compound(compound) => {
                let mut entries: Vec<_> = compound.child_tags.iter().collect();
                entries.sort_by(|(a, _), (b, _)| a.cmp(b));
                self.append("{");
                for (index, (key, value)) in entries.into_iter().enumerate() {
                    if index != 0 {
                        self.append(",");
                        self.append(" ");
                    }
                    self.key(key);
                    self.append(":");
                    self.append(" ");
                    self.visit(value, depth + 1);
                }
                self.append("}");
            }
        }
    }

    /// Vanilla `handleEscapePretty`.
    fn key(&mut self, key: &str) {
        let simple = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'+' | b'-');
        if !key.is_empty() && key.bytes().all(simple) {
            self.append_colored(key, KEY);
        } else {
            self.quoted(key, KEY);
        }
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_nbt::NbtCompound;
    use pumpkin_util::text::color::Color;

    use super::*;

    fn plain_text(tag: &NbtTag) -> String {
        snbt_component(tag, true).get_text()
    }

    #[test]
    fn values_look_like_vanilla() {
        let mut compound = NbtCompound::new();
        compound.put_double("Health", 20.0);
        compound.put_string("a b", "it's".to_string());
        compound.put(
            "Pos",
            NbtTag::List(vec![NbtTag::Float(0.5), NbtTag::Int(1)]),
        );
        compound.put("ids", NbtTag::ByteArray(vec![1, -2].into()));
        assert_eq!(
            plain_text(&NbtTag::Compound(compound)),
            "{Health: 20.0d, Pos: [0.5f, 1], \"a b\": \"it's\", ids: [B; 1b, -2b]}"
        );
    }

    #[test]
    fn long_arrays_and_deep_lists_are_folded() {
        let array = plain_text(&NbtTag::IntArray(vec![0; 200]));
        assert!(array.ends_with(" 0,<...>]"), "{array}");
        let mut tag = NbtTag::Int(1);
        for _ in 0..70 {
            tag = NbtTag::List(vec![tag]);
        }
        let text = plain_text(&tag);
        assert_eq!(
            text,
            format!("{0}[<...>]{1}", "[".repeat(64), "]".repeat(64))
        );
    }

    #[test]
    fn only_the_rich_form_is_coloured() {
        let tag = NbtTag::Byte(1);
        let rich = snbt_component(&tag, false).0.extra;
        assert_eq!(rich[0].style.color, Some(Color::Named(NUMBER)));
        assert_eq!(rich[1].style.color, Some(Color::Named(NUMBER_TYPE)));
        let plain = snbt_component(&tag, true).0.extra;
        assert!(plain.iter().all(|text| text.style.color.is_none()));
    }
}
