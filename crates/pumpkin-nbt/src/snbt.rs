//! The text form of NBT: written here like vanilla's `StringTagVisitor`, read by the commands' parser.

use std::fmt::{LowerExp, Write};
use std::sync::OnceLock;

use crate::compound::NbtCompound;
use crate::tag::NbtTag;

/// Reads a whole string of SNBT.
pub type SnbtReader = fn(&str) -> Option<NbtTag>;

static READER: OnceLock<SnbtReader> = OnceLock::new();

/// Sets the parser [`read_snbt`] uses. The grammar lives in `pumpkin-command`, which this crate cannot
/// depend on; later calls change nothing.
pub fn set_snbt_reader(reader: SnbtReader) {
    let _ = READER.set(reader);
}

/// The tag `text` stands for; `None` if it is not SNBT or no reader was set.
#[must_use]
pub fn read_snbt(text: &str) -> Option<NbtTag> {
    READER.get().and_then(|read| read(text))
}

/// Vanilla `Tag.toString`: compact, with the keys of a compound sorted.
#[must_use]
pub fn write_snbt(tag: &NbtTag) -> String {
    let mut out = String::new();
    write_tag(tag, &mut out);
    out
}

fn write_tag(tag: &NbtTag, out: &mut String) {
    match tag {
        NbtTag::End => out.push_str("END"),
        NbtTag::Byte(value) => push(out, value, "b"),
        NbtTag::Short(value) => push(out, value, "s"),
        NbtTag::Int(value) => push(out, value, ""),
        NbtTag::Long(value) => push(out, value, "L"),
        NbtTag::Float(value) => push(out, java_decimal(*value, f64::from(*value)), "f"),
        NbtTag::Double(value) => push(out, java_decimal(*value, *value), "d"),
        NbtTag::String(value) => write_quoted(value, out),
        NbtTag::ByteArray(values) => write_array("B;", values, "B", out),
        NbtTag::IntArray(values) => write_array("I;", values, "", out),
        NbtTag::LongArray(values) => write_array("L;", values, "L", out),
        NbtTag::List(values) => {
            out.push('[');
            for (i, value) in values.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_tag(value, out);
            }
            out.push(']');
        }
        NbtTag::Compound(compound) => write_compound(compound, out),
    }
}

fn push(out: &mut String, value: impl std::fmt::Display, suffix: &str) {
    let _ = write!(out, "{value}{suffix}");
}

fn write_array<T: std::fmt::Display>(prefix: &str, values: &[T], suffix: &str, out: &mut String) {
    out.push('[');
    out.push_str(prefix);
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push(out, value, suffix);
    }
    out.push(']');
}

fn write_compound(compound: &NbtCompound, out: &mut String) {
    let mut entries: Vec<_> = compound.child_tags.iter().collect();
    entries.sort_by_key(|(key, _)| *key);
    out.push('{');
    for (i, (key, value)) in entries.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if is_plain_key(key) {
            out.push_str(key);
        } else {
            write_quoted(key, out);
        }
        out.push(':');
        write_tag(value, out);
    }
    out.push('}');
}

/// Vanilla `StringTagVisitor.handleKeyEscape`: `[A-Za-z._]+[A-Za-z0-9._+-]*`, but not a boolean.
fn is_plain_key(key: &str) -> bool {
    !key.eq_ignore_ascii_case("true")
        && !key.eq_ignore_ascii_case("false")
        && key.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '.' | '_'))
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
}

/// Vanilla `StringTag.quoteAndEscape`: the quote the text does not use first.
fn write_quoted(text: &str, out: &mut String) {
    let quote = match text.chars().find(|c| matches!(c, '"' | '\'')) {
        Some('"') => '\'',
        _ => '"',
    };
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\x0c' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' => push(out, format_args!("\\x{:02X}", c as u32), ""),
            c => {
                if c == quote {
                    out.push('\\');
                }
                out.push(c);
            }
        }
    }
    out.push(quote);
}

/// Java's `Float.toString` and `Double.toString`: `value` in its own precision, `wide` for its size.
fn java_decimal<T: std::fmt::Debug + LowerExp>(value: T, wide: f64) -> String {
    if wide.is_nan() {
        return "NaN".to_string();
    }
    if wide.is_infinite() {
        return if wide > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if wide == 0.0 || (1e-3..1e7).contains(&wide.abs()) {
        return format!("{value:?}");
    }
    let text = format!("{value:e}");
    match text.split_once('e') {
        Some((digits, exponent)) if digits.contains('.') => format!("{digits}E{exponent}"),
        Some((digits, exponent)) => format!("{digits}.0E{exponent}"),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_like_vanilla() {
        let mut compound = NbtCompound::new();
        compound.put("b c", NbtTag::Byte(-1));
        compound.put(
            "a",
            NbtTag::List(vec![NbtTag::Double(1.0), NbtTag::Float(1e10)]),
        );
        compound.put_string("true", "it's \"x\"\n".to_string());
        compound.put("z", NbtTag::ByteArray(vec![1, -2].into()));
        compound.put("small", NbtTag::Double(-0.000_12));
        assert_eq!(
            write_snbt(&NbtTag::Compound(compound)),
            r#"{a:[1.0d,1.0E10f],"b c":-1b,small:-1.2E-4d,"true":"it's \"x\"\n",z:[B;1B,-2B]}"#
        );
    }
}
