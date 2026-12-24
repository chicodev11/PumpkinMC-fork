//! Writing NBT as text the way vanilla does.

use std::fmt::Write;

/// Java's `Float.toString`: always with a decimal point, scientific outside `1e-3..1e7`.
#[must_use]
pub fn float_to_string(value: f32) -> String {
    java_decimal(
        &format!("{value:e}"),
        f64::from(value),
        value.is_sign_negative(),
    )
}

/// Java's `Double.toString`.
#[must_use]
pub fn double_to_string(value: f64) -> String {
    java_decimal(&format!("{value:e}"), value, value.is_sign_negative())
}

/// `shortest` is the value as Rust's `{:e}` writes it: the shortest digits that read back as it.
fn java_decimal(shortest: &str, value: f64, negative: bool) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    let sign = if negative { "-" } else { "" };
    if value.is_infinite() {
        return format!("{sign}Infinity");
    }
    if value == 0.0 {
        return format!("{sign}0.0");
    }
    let (mantissa, exponent) = shortest.split_once('e').unwrap_or((shortest, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    if (-3..7).contains(&exponent) {
        let point = exponent + 1;
        if point <= 0 {
            return format!(
                "{sign}0.{}{digits}",
                "0".repeat(point.unsigned_abs() as usize)
            );
        }
        let point = point as usize;
        if digits.len() <= point {
            return format!("{sign}{digits}{}.0", "0".repeat(point - digits.len()));
        }
        return format!("{sign}{}.{}", &digits[..point], &digits[point..]);
    }
    let fraction = if digits.len() > 1 { &digits[1..] } else { "0" };
    format!("{sign}{}.{fraction}E{exponent}", &digits[..1])
}

/// Vanilla `StringTagVisitor.handleKeyEscape`: whether a compound key needs no quotes.
#[must_use]
pub fn is_unquoted_key(key: &str) -> bool {
    !key.eq_ignore_ascii_case("true")
        && !key.eq_ignore_ascii_case("false")
        && key
            .bytes()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'.' | b'_'))
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'+' | b'-'))
}

/// Vanilla `StringTag.quoteAndEscape`: in single quotes when a double quote comes first.
#[must_use]
pub fn quote_and_escape(input: &str) -> String {
    let mut quote = None;
    let mut inner = String::with_capacity(input.len() + 2);
    for c in input.chars() {
        match c {
            '\\' => inner.push_str("\\\\"),
            '"' | '\'' => {
                if *quote.get_or_insert(if c == '"' { '\'' } else { '"' }) == c {
                    inner.push('\\');
                }
                inner.push(c);
            }
            // `SnbtGrammar.escapeControlCharacters`
            '\u{8}' => inner.push_str("\\b"),
            '\t' => inner.push_str("\\t"),
            '\n' => inner.push_str("\\n"),
            '\u{c}' => inner.push_str("\\f"),
            '\r' => inner.push_str("\\r"),
            c if c < ' ' => {
                let _ = write!(inner, "\\x{:02x}", u32::from(c));
            }
            c => inner.push(c),
        }
    }
    let quote = quote.unwrap_or('"');
    format!("{quote}{inner}{quote}")
}

#[cfg(test)]
mod tests {
    use super::{double_to_string, float_to_string, is_unquoted_key, quote_and_escape};

    #[test]
    fn numbers_look_like_java_ones() {
        for (value, expected) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (20.0, "20.0"),
            (0.5, "0.5"),
            (-12.25, "-12.25"),
            (0.001, "0.001"),
            (0.000_25, "2.5E-4"),
            (9_999_999.0, "9999999.0"),
            (10_000_000.0, "1.0E7"),
            (1.5e300, "1.5E300"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(double_to_string(value), expected);
        }
        assert_eq!(float_to_string(0.1), "0.1");
        assert_eq!(float_to_string(1.0e10), "1.0E10");
    }

    #[test]
    fn strings_are_quoted_and_escaped() {
        assert_eq!(quote_and_escape("a b"), "\"a b\"");
        assert_eq!(quote_and_escape("it's"), "\"it's\"");
        assert_eq!(quote_and_escape("say \"hi\""), "'say \"hi\"'");
        assert_eq!(quote_and_escape("\"it's\""), "'\"it\\'s\"'");
        assert_eq!(quote_and_escape("a\\b\nc\u{1}"), "\"a\\\\b\\nc\\x01\"");
    }

    #[test]
    fn simple_keys_are_not_quoted() {
        assert!(is_unquoted_key("Item.count_1"));
        for key in ["", "1st", "minecraft:x", "True", "a b", "-x"] {
            assert!(!is_unquoted_key(key), "{key}");
        }
    }
}
