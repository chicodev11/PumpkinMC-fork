use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub fn load_functions_from_dir<S: std::hash::BuildHasher>(
    namespace: &str,
    function_dir: &Path,
    functions: &mut HashMap<String, Vec<String>, S>,
) {
    if !function_dir.is_dir() {
        return;
    }
    load_functions_recursive(namespace, function_dir, function_dir, functions);
}

fn load_functions_recursive<S: std::hash::BuildHasher>(
    namespace: &str,
    base_dir: &Path,
    current_dir: &Path,
    functions: &mut HashMap<String, Vec<String>, S>,
) {
    let Ok(entries) = fs::read_dir(current_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_functions_recursive(namespace, base_dir, &path, functions);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mcfunction"))
            && let Ok(rel_path) = path.strip_prefix(base_dir)
        {
            let mut stem_path = rel_path.to_string_lossy().to_string();
            if let Some(s) = stem_path.strip_suffix(".mcfunction") {
                stem_path = s.to_string();
            }
            // Convert Windows backslashes to forward slashes if any
            let stem_path = stem_path.replace('\\', "/");
            let function_id = format!("{namespace}:{stem_path}");
            if let Ok(content) = fs::read_to_string(&path) {
                match parse_function_lines(&content) {
                    Ok(lines) => {
                        functions.insert(function_id, lines);
                    }
                    Err(error) => {
                        tracing::error!("Failed to load function {function_id}: {error}");
                    }
                }
            }
        }
    }
}

/// Vanilla `CommandFunction.fromLines`.
///
/// Joins `\\` continuations, drops blank and `#` lines, rejects a leading `/` and keeps macro
/// lines (`$` prefix) after checking their template. Commands are parsed when they run.
pub fn parse_function_lines(content: &str) -> Result<Vec<String>, String> {
    let raw: Vec<&str> = content.lines().collect();
    let mut lines = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let line_number = i + 1;
        let mut line = raw[i].trim().to_string();
        while line.ends_with('\\') {
            i += 1;
            if i == raw.len() {
                return Err("Line continuation at end of file".to_string());
            }
            line.pop();
            line.push_str(raw[i].trim());
        }
        i += 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('/') {
            if rest.starts_with('/') {
                return Err(format!(
                    "Unknown or invalid command '{line}' on line {line_number} (if you intended to make a comment, use '#' not '//')"
                ));
            }
            let name: String = rest.chars().take_while(|c| is_unquoted_char(*c)).collect();
            return Err(format!(
                "Unknown or invalid command '{line}' on line {line_number} (did you mean '{name}'? Do not use a preceding forwards slash.)"
            ));
        }
        if let Some(template) = line.strip_prefix('$') {
            parse_macro_template(template)?;
        }
        lines.push(line);
    }
    Ok(lines)
}

/// Brigadier `StringReader.isAllowedInUnquotedString`.
const fn is_unquoted_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+')
}

/// Vanilla `StringTemplate.fromString`: literal segments and the `$(name)` variables between them.
pub fn parse_macro_template(line: &str) -> Result<(Vec<&str>, Vec<&str>), String> {
    let mut segments = Vec::new();
    let mut variables = Vec::new();
    let mut start = 0;
    let mut search = line.find('$');
    while let Some(dollar) = search {
        if dollar == line.len() - 1 || line.as_bytes()[dollar + 1] != b'(' {
            search = line[dollar + 1..].find('$').map(|i| i + dollar + 1);
            continue;
        }
        segments.push(&line[start..dollar]);
        let Some(close) = line[dollar + 1..].find(')').map(|i| i + dollar + 1) else {
            return Err("Unterminated macro variable".to_string());
        };
        let name = &line[dollar + 2..close];
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(format!("Invalid macro variable name '{name}'"));
        }
        variables.push(name);
        start = close + 1;
        search = line[start..].find('$').map(|i| i + start);
    }
    if start == 0 {
        return Err("No variables in macro".to_string());
    }
    if start != line.len() {
        segments.push(&line[start..]);
    }
    Ok((segments, variables))
}

/// Vanilla `MacroFunction.instantiate` (without its 8-entry cache): substitutes the macro lines
/// of a function with `args`; plain functions ignore `args`.
pub fn instantiate<'a>(
    id: &str,
    lines: &'a [String],
    args: Option<&pumpkin_nbt::compound::NbtCompound>,
) -> Result<std::borrow::Cow<'a, [String]>, super::FunctionRunError> {
    use pumpkin_data::translation;
    use pumpkin_util::text::TextComponent;

    if !lines.iter().any(|line| line.starts_with('$')) {
        return Ok(std::borrow::Cow::Borrowed(lines));
    }
    let error = |key: &'static str, extra: Option<&str>| {
        let mut args = vec![TextComponent::text(id.to_string())];
        if let Some(extra) = extra {
            args.push(TextComponent::text(extra.to_string()));
        }
        super::FunctionRunError::Instantiation {
            id: id.to_string(),
            message: TextComponent::translate_cross(key, key, args),
        }
    };
    let Some(args) = args else {
        return Err(error(
            translation::java::COMMANDS_FUNCTION_ERROR_MISSING_ARGUMENTS,
            None,
        ));
    };
    let templates: Vec<Option<(Vec<&str>, Vec<&str>)>> = lines
        .iter()
        .map(|line| {
            line.strip_prefix('$')
                .and_then(|template| parse_macro_template(template).ok())
        })
        .collect();
    let mut values: HashMap<&str, String> = HashMap::new();
    for (_, variables) in templates.iter().flatten() {
        for name in variables {
            if values.contains_key(name) {
                continue;
            }
            let Some(tag) = args.get(name) else {
                return Err(error(
                    translation::java::COMMANDS_FUNCTION_ERROR_MISSING_ARGUMENT,
                    Some(name),
                ));
            };
            values.insert(name, stringify_macro_value(tag));
        }
    }
    Ok(lines
        .iter()
        .zip(templates)
        .map(|(line, template)| match template {
            Some((segments, variables)) => {
                let mut out = String::new();
                for (i, name) in variables.iter().enumerate() {
                    out.push_str(segments[i]);
                    out.push_str(&values[name]);
                }
                if segments.len() > variables.len() {
                    out.push_str(segments[segments.len() - 1]);
                }
                out
            }
            None => line.clone(),
        })
        .collect::<Vec<_>>()
        .into())
}

/// Vanilla `MacroFunction.stringify`: numbers without type suffixes (floats through
/// `DecimalFormat("#")` with up to 15 fraction digits), strings unquoted, the rest as SNBT.
#[must_use]
pub fn stringify_macro_value(tag: &pumpkin_nbt::tag::NbtTag) -> String {
    use pumpkin_nbt::tag::NbtTag;
    match tag {
        NbtTag::Byte(v) => v.to_string(),
        NbtTag::Short(v) => v.to_string(),
        NbtTag::Int(v) => v.to_string(),
        NbtTag::Long(v) => v.to_string(),
        NbtTag::Float(v) => format_decimal(f64::from(*v)),
        NbtTag::Double(v) => format_decimal(*v),
        NbtTag::String(v) => v.to_string(),
        other => other.to_string(),
    }
}

fn format_decimal(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "\u{221e}" } else { "-\u{221e}" }.to_string();
    }
    let text = format!("{value:.15}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn load_function_tags_from_dir<S: std::hash::BuildHasher>(
    namespace: &str,
    tags_dir: &Path,
    function_tags: &mut HashMap<String, Vec<String>, S>,
) {
    let function_tags_dir = tags_dir.join("function");
    let function_tags_dir_plural = tags_dir.join("functions");
    for dir in [&function_tags_dir, &function_tags_dir_plural] {
        if dir.is_dir() {
            load_tags_recursive(namespace, dir, dir, function_tags);
        }
    }
}

fn load_tags_recursive<S: std::hash::BuildHasher>(
    namespace: &str,
    base_dir: &Path,
    current_dir: &Path,
    tags: &mut HashMap<String, Vec<String>, S>,
) {
    let Ok(entries) = fs::read_dir(current_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_tags_recursive(namespace, base_dir, &path, tags);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            && let Ok(rel_path) = path.strip_prefix(base_dir)
        {
            let mut stem_path = rel_path.to_string_lossy().to_string();
            if let Some(s) = stem_path.strip_suffix(".json") {
                stem_path = s.to_string();
            }
            let stem_path = stem_path.replace('\\', "/");
            let tag_id = format!("{namespace}:{stem_path}");
            if let Ok(content) = super::read_json_file(&path)
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(&content)
                && let Some(values_arr) = val.get("values").and_then(serde_json::Value::as_array)
            {
                let list: Vec<String> = values_arr
                    .iter()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect();
                tags.entry(tag_id).or_default().extend(list);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{instantiate, parse_function_lines, parse_macro_template, stringify_macro_value};
    use pumpkin_nbt::compound::NbtCompound;
    use pumpkin_nbt::tag::NbtTag;

    #[test]
    fn parse_mcfunction_content() {
        let content = "# This is a comment\nsay Hello world\ngive @p \\\n  diamond 1\n\n# Another comment\n  give @p stick 5\n$say $(x)\n";
        assert_eq!(
            parse_function_lines(content).expect("valid function"),
            vec![
                "say Hello world",
                "give @p diamond 1",
                "give @p stick 5",
                "$say $(x)"
            ]
        );
        // Vanilla refuses the whole function for a leading slash or a bad macro line.
        assert!(parse_function_lines("/give @p diamond").is_err());
        assert!(parse_function_lines("$say no variables").is_err());
        assert!(parse_function_lines("say a \\").is_err());
    }

    #[test]
    fn macro_templates_split_like_vanilla() {
        assert_eq!(
            parse_macro_template("tp $(x) $(y) 0").expect("template"),
            (vec!["tp ", " ", " 0"], vec!["x", "y"])
        );
        assert_eq!(
            parse_macro_template("$a $(v)").expect("template"),
            (vec!["$a "], vec!["v"])
        );
        assert!(parse_macro_template("say $(bad-name)").is_err());
        assert!(parse_macro_template("say $(open").is_err());
    }

    #[test]
    fn macros_substitute_vanilla_strings() {
        let lines = vec![
            "say plain".to_string(),
            "$say $(s) $(i) $(d) $(b)".to_string(),
        ];
        let mut args = NbtCompound::new();
        args.put("s", NbtTag::String("hi there".into()));
        args.put("i", NbtTag::Int(5));
        args.put("d", NbtTag::Double(1.25));
        args.put("b", NbtTag::Byte(1));
        let out = instantiate("t:f", &lines, Some(&args)).expect("instantiate");
        assert_eq!(&*out, ["say plain", "say hi there 5 1.25 1"]);
        assert!(instantiate("t:f", &lines, None).is_err());
        assert!(instantiate("t:f", &lines, Some(&NbtCompound::new())).is_err());
        assert_eq!(stringify_macro_value(&NbtTag::Float(0.5)), "0.5");
        assert_eq!(stringify_macro_value(&NbtTag::Double(3.0)), "3");
    }
}
