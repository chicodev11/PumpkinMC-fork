//! What vanilla's `Dialog.DIRECT_CODEC` accepts. The dialog itself is sent as written; this only
//! tells whether a client can read it.

use pumpkin_data::item::Item;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::text::TextComponent;

type Checked = Result<(), String>;

/// Checks an inline dialog.
///
/// # Errors
/// Says what vanilla could not read.
pub fn validate_dialog(dialog: &NbtCompound) -> Checked {
    common_data(dialog)?;
    match kind(dialog)? {
        "notice" => optional(dialog, "action", button),
        "confirmation" => {
            required(dialog, "yes", button)?;
            required(dialog, "no", button)
        }
        "multi_action" => {
            required(dialog, "actions", |tag| non_empty_list(tag, button))?;
            optional(dialog, "exit_action", button)?;
            optional(dialog, "columns", positive_int)
        }
        "server_links" => button_list(dialog),
        "dialog_list" => {
            required(dialog, "dialogs", dialog_set)?;
            button_list(dialog)
        }
        other => Err(format!("Unknown dialog type: {other}")),
    }
}

/// Vanilla `Dialog.CODEC`: a registry id or an inline dialog.
fn dialog_holder(tag: &NbtTag) -> Checked {
    match tag {
        NbtTag::String(id) => identifier(id),
        _ => validate_dialog(compound(tag)?),
    }
}

/// Vanilla `Dialog.LIST_CODEC`: a tag, one dialog or a list of them.
fn dialog_set(tag: &NbtTag) -> Checked {
    match tag {
        NbtTag::String(id) => identifier(id.strip_prefix('#').unwrap_or(id)),
        NbtTag::List(list) => list.iter().try_for_each(dialog_holder),
        _ => dialog_holder(tag),
    }
}

fn button_list(dialog: &NbtCompound) -> Checked {
    optional(dialog, "exit_action", button)?;
    optional(dialog, "columns", positive_int)?;
    optional(dialog, "button_width", width)
}

fn common_data(dialog: &NbtCompound) -> Checked {
    required(dialog, "title", component)?;
    optional(dialog, "external_title", component)?;
    optional(dialog, "can_close_with_escape", boolean)?;
    optional(dialog, "pause", boolean)?;
    let unpauses = match dialog.get("after_action") {
        None => true,
        Some(tag) => match string(tag)? {
            "close" | "wait_for_response" => true,
            "none" => false,
            other => return Err(format!("Unknown element name: {other}")),
        },
    };
    optional(dialog, "body", |tag| match tag {
        NbtTag::List(list) => list.iter().try_for_each(body),
        _ => body(tag),
    })?;
    optional(dialog, "inputs", |tag| {
        list(tag)?.iter().try_for_each(input)
    })?;
    let pauses = dialog
        .get("pause")
        .and_then(number)
        .is_none_or(|pause| pause != 0.0);
    if pauses && !unpauses {
        return Err("Dialogs that pause the game must use after_action values that unpause it after user action!".to_string());
    }
    Ok(())
}

fn body(tag: &NbtTag) -> Checked {
    let body = compound(tag)?;
    match kind(body)? {
        "plain_message" => plain_message(body),
        "item" => {
            required(body, "item", item)?;
            optional(body, "description", |tag| match tag {
                NbtTag::Compound(message) if message.get("contents").is_some() => {
                    plain_message(message)
                }
                _ => component(tag),
            })?;
            optional(body, "show_decorations", boolean)?;
            optional(body, "show_tooltip", boolean)?;
            optional(body, "width", |tag| int_range(tag, 1, 256))?;
            optional(body, "height", |tag| int_range(tag, 1, 256))
        }
        other => Err(format!("Unknown dialog body type: {other}")),
    }
}

fn plain_message(message: &NbtCompound) -> Checked {
    required(message, "contents", component)?;
    optional(message, "width", width)
}

fn item(tag: &NbtTag) -> Checked {
    let known = |id: &str| {
        Item::from_registry_key(id.strip_prefix("minecraft:").unwrap_or(id))
            .filter(|item| item.id != 0)
            .map(|_| ())
            .ok_or_else(|| format!("Unknown item: {id}"))
    };
    if let NbtTag::String(id) = tag {
        return known(id);
    }
    let stack = compound(tag)?;
    required(stack, "id", |tag| known(string(tag)?))?;
    optional(stack, "count", |tag| int_range(tag, 1, 99))?;
    optional(stack, "components", |tag| compound(tag).map(|_| ()))
}

fn input(tag: &NbtTag) -> Checked {
    let input = compound(tag)?;
    required(input, "key", |tag| {
        let key = string(tag)?;
        if is_variable_name(key) {
            Ok(())
        } else {
            Err(format!("{key} is not a valid input name"))
        }
    })?;
    required(input, "label", component)?;
    match kind(input)? {
        "boolean" => {
            optional(input, "initial", boolean)?;
            optional(input, "on_true", |tag| string(tag).map(|_| ()))?;
            optional(input, "on_false", |tag| string(tag).map(|_| ()))
        }
        "number_range" => number_range(input),
        "single_option" => {
            optional(input, "width", width)?;
            optional(input, "label_visible", boolean)?;
            let mut initial = 0;
            required(input, "options", |tag| {
                non_empty_list(tag, |entry| {
                    if matches!(entry, NbtTag::String(_)) {
                        return Ok(());
                    }
                    let entry = compound(entry)?;
                    required(entry, "id", |tag| string(tag).map(|_| ()))?;
                    optional(entry, "display", component)?;
                    optional(entry, "initial", boolean)?;
                    if entry
                        .get("initial")
                        .and_then(number)
                        .is_some_and(|value| value != 0.0)
                    {
                        initial += 1;
                    }
                    Ok(())
                })
            })?;
            if initial > 1 {
                return Err("Multiple initial values".to_string());
            }
            Ok(())
        }
        "text" => {
            optional(input, "width", width)?;
            optional(input, "label_visible", boolean)?;
            optional(input, "initial", |tag| string(tag).map(|_| ()))?;
            optional(input, "max_length", positive_int)?;
            optional(input, "multiline", |tag| {
                let multiline = compound(tag)?;
                optional(multiline, "max_lines", positive_int)?;
                optional(multiline, "height", |tag| int_range(tag, 1, 512))
            })?;
            let max_length = input.get("max_length").and_then(number).unwrap_or(32.0);
            let initial = input
                .get_string("initial")
                .map_or(0, |text| text.encode_utf16().count());
            if initial as f64 > max_length {
                return Err("Default text length exceeds allowed size".to_string());
            }
            Ok(())
        }
        other => Err(format!("Unknown input control type: {other}")),
    }
}

fn number_range(input: &NbtCompound) -> Checked {
    let float = |tag: &NbtTag| number(tag).map(|_| ()).ok_or_else(|| not("a number", tag));
    optional(input, "width", width)?;
    optional(input, "label_format", |tag| string(tag).map(|_| ()))?;
    required(input, "start", float)?;
    required(input, "end", float)?;
    optional(input, "initial", float)?;
    optional(input, "step", |tag| match number(tag) {
        Some(step) if step > 0.0 => Ok(()),
        Some(step) => Err(format!("Value must be positive: {step}")),
        None => Err(not("a number", tag)),
    })?;
    let value = |key: &str| input.get(key).and_then(number);
    if let (Some(start), Some(end), Some(initial)) =
        (value("start"), value("end"), value("initial"))
    {
        let (min, max) = (start.min(end), start.max(end));
        if initial < min || initial > max {
            return Err(format!(
                "Initial value {initial} is outside of range [{min}, {max}]"
            ));
        }
    }
    Ok(())
}

/// Vanilla `ActionButton.CODEC`.
fn button(tag: &NbtTag) -> Checked {
    let button = compound(tag)?;
    required(button, "label", component)?;
    optional(button, "tooltip", component)?;
    optional(button, "width", width)?;
    optional(button, "action", |tag| action(compound(tag)?))
}

/// Vanilla `Action.CODEC`: the click events a server may send, and the two dynamic actions.
fn action(action: &NbtCompound) -> Checked {
    let text = |key: &str| required(action, key, |tag| string(tag).map(|_| ()));
    match kind(action)? {
        "open_url" => required(action, "url", |tag| {
            let url = string(tag)?;
            let scheme = url.split_once(':').map(|(scheme, _)| scheme);
            if scheme.is_some_and(|scheme| {
                scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
            }) {
                Ok(())
            } else {
                Err(format!("Unsupported scheme for uri: {url}"))
            }
        }),
        "run_command" | "suggest_command" => required(action, "command", |tag| {
            // Vanilla `ExtraCodecs.CHAT_STRING`.
            let command = string(tag)?;
            command
                .chars()
                .find(|c| *c == '\u{a7}' || *c < ' ' || *c == '\u{7f}')
                .map_or(Ok(()), |c| {
                    Err(format!(
                        "Disallowed chat character: '{}'",
                        c.escape_default()
                    ))
                })
        }),
        "change_page" => required(action, "page", positive_int),
        "copy_to_clipboard" => text("value"),
        "show_dialog" => required(action, "dialog", dialog_holder),
        "custom" => required(action, "id", |tag| identifier(string(tag)?)),
        "dynamic/custom" => {
            required(action, "id", |tag| identifier(string(tag)?))?;
            optional(action, "additions", |tag| compound(tag).map(|_| ()))
        }
        "dynamic/run_command" => required(action, "template", |tag| template(string(tag)?)),
        other => Err(format!("Unknown dialog action type: {other}")),
    }
}

/// Vanilla `StringTemplate.fromString`.
fn template(template: &str) -> Checked {
    let failed = |message: &str| Err(format!("Failed to parse template {template}: {message}"));
    let mut rest = template;
    let mut variables = 0;
    while let Some((_, after)) = rest.split_once("$(") {
        let Some((variable, after)) = after.split_once(')') else {
            return failed("Unterminated macro variable");
        };
        if !is_variable_name(variable) {
            return failed(&format!("Invalid macro variable name '{variable}'"));
        }
        variables += 1;
        rest = after;
    }
    if variables == 0 {
        return failed("No variables in macro");
    }
    Ok(())
}

fn is_variable_name(name: &str) -> bool {
    name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn required(map: &NbtCompound, key: &str, check: impl FnOnce(&NbtTag) -> Checked) -> Checked {
    check(map.get(key).ok_or_else(|| format!("No key {key}"))?)
}

fn optional(map: &NbtCompound, key: &str, check: impl FnOnce(&NbtTag) -> Checked) -> Checked {
    map.get(key).map_or(Ok(()), check)
}

/// The `type` a dispatch codec reads, without vanilla's namespace.
fn kind(map: &NbtCompound) -> Result<&str, String> {
    let kind = string(map.get("type").ok_or("No key type")?)?;
    Ok(kind.strip_prefix("minecraft:").unwrap_or(kind))
}

fn not(expected: &str, tag: &NbtTag) -> String {
    format!("Not {expected}: {tag}")
}

fn string(tag: &NbtTag) -> Result<&str, String> {
    tag.extract_string().ok_or_else(|| not("a string", tag))
}

fn compound(tag: &NbtTag) -> Result<&NbtCompound, String> {
    tag.extract_compound().ok_or_else(|| not("a map", tag))
}

fn list(tag: &NbtTag) -> Result<&[NbtTag], String> {
    tag.extract_list().ok_or_else(|| not("a list", tag))
}

fn non_empty_list(tag: &NbtTag, check: impl FnMut(&NbtTag) -> Checked) -> Checked {
    let list = list(tag)?;
    if list.is_empty() {
        return Err("List must have contents".to_string());
    }
    list.iter().try_for_each(check)
}

fn identifier(id: &str) -> Checked {
    Identifier::parse(id)
        .map(|_| ())
        .map_err(|_| format!("Not a valid resource location: {id}"))
}

/// Codecs read a number out of any numeric tag.
fn number(tag: &NbtTag) -> Option<f64> {
    match tag {
        NbtTag::Byte(value) => Some(f64::from(*value)),
        NbtTag::Short(value) => Some(f64::from(*value)),
        NbtTag::Int(value) => Some(f64::from(*value)),
        NbtTag::Long(value) => Some(*value as f64),
        NbtTag::Float(value) => Some(f64::from(*value)),
        NbtTag::Double(value) => Some(*value),
        _ => None,
    }
}

fn boolean(tag: &NbtTag) -> Checked {
    number(tag).map(|_| ()).ok_or_else(|| not("a boolean", tag))
}

fn int_range(tag: &NbtTag, min: i32, max: i32) -> Checked {
    let value = number(tag).ok_or_else(|| not("a number", tag))? as i32;
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!("Value must be within range [{min};{max}]: {value}"))
    }
}

fn positive_int(tag: &NbtTag) -> Checked {
    let value = number(tag).ok_or_else(|| not("a number", tag))? as i32;
    if value > 0 {
        Ok(())
    } else {
        Err(format!("Value must be positive: {value}"))
    }
}

/// Vanilla `Dialog.WIDTH_CODEC`.
fn width(tag: &NbtTag) -> Checked {
    int_range(tag, 1, 1024)
}

fn component(tag: &NbtTag) -> Checked {
    TextComponent::try_from_nbt(tag)
        .map(|_| ())
        .ok_or_else(|| not("a text component", tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice() -> NbtCompound {
        let mut dialog = NbtCompound::new();
        dialog.put_string("type", "minecraft:notice".to_string());
        dialog.put_string("title", "Hello".to_string());
        dialog
    }

    #[test]
    fn a_notice_only_needs_a_title() {
        assert_eq!(validate_dialog(&notice()), Ok(()));
        let mut untitled = NbtCompound::new();
        untitled.put_string("type", "notice".to_string());
        assert!(validate_dialog(&untitled).is_err());
    }

    #[test]
    fn pausing_dialogs_have_to_unpause() {
        let mut dialog = notice();
        dialog.put_string("after_action", "none".to_string());
        assert!(validate_dialog(&dialog).is_err());
        dialog.put_bool("pause", false);
        assert_eq!(validate_dialog(&dialog), Ok(()));
    }

    #[test]
    fn templates_need_a_variable() {
        assert_eq!(template("say $(name) costs $5"), Ok(()));
        assert!(template("say hi").is_err());
        assert!(template("say $(a b)").is_err());
        assert!(template("say $(name").is_err());
    }
}
