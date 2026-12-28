//! Every default item component is written exactly as vanilla's own item report has it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use pumpkin_data::item::Item;
use pumpkin_nbt::tag::NbtTag;
use serde_json::Value;

fn numbers<'a>(tags: impl Iterator<Item = f64> + 'a, values: &'a [Value]) -> bool {
    tags.eq(values.iter().filter_map(Value::as_f64))
}

fn same(tag: &NbtTag, json: &Value) -> bool {
    match (tag, json) {
        (NbtTag::Byte(byte), Value::Bool(bool)) => (*byte != 0) == *bool,
        (NbtTag::String(string), Value::String(value)) => **string == **value,
        (NbtTag::Compound(compound), Value::Object(object)) => {
            compound.child_tags.len() == object.len()
                && object
                    .iter()
                    .all(|(key, value)| compound.get(key).is_some_and(|tag| same(tag, value)))
        }
        (NbtTag::List(list), Value::Array(values)) => {
            list.len() == values.len()
                && list.iter().zip(values).all(|(tag, value)| same(tag, value))
        }
        (NbtTag::IntArray(array), Value::Array(values)) => {
            array.len() == values.len() && numbers(array.iter().map(|int| f64::from(*int)), values)
        }
        // Floats are printed in their shortest form.
        (NbtTag::Float(float), Value::Number(number)) => number
            .as_f64()
            .is_some_and(|number| number as f32 == *float),
        (NbtTag::Double(double), Value::Number(number)) => number.as_f64() == Some(*double),
        (NbtTag::Long(long), Value::Number(number)) => number.as_i64() == Some(*long),
        (tag, Value::Number(number)) => tag
            .extract_int()
            .map(i64::from)
            .is_some_and(|int| number.as_i64() == Some(int)),
        _ => false,
    }
}

#[test]
fn default_components_match_the_vanilla_report() {
    let report: Value =
        serde_json::from_str(include_str!("../../../assets/items.json")).expect("items.json");
    let mut differences = Vec::new();
    for (key, entry) in report.as_object().unwrap() {
        let Some(item) = Item::from_registry_key(key) else {
            differences.push(format!("{key}: no item"));
            continue;
        };
        let expected = entry["components"].as_object().unwrap();
        for (name, value) in expected {
            let written = item
                .components
                .iter()
                .find(|(id, _)| id.to_name() == name)
                .map(|(_, component)| component.write_data());
            if !written.as_ref().is_some_and(|tag| same(tag, value)) {
                differences.push(format!("{key} {name}: {value} / {written:?}"));
            }
        }
        for (id, _) in item.components {
            if !expected.contains_key(id.to_name()) {
                differences.push(format!("{key} {}: not in vanilla", id.to_name()));
            }
        }
    }
    assert!(
        differences.is_empty(),
        "{} differences:\n{}",
        differences.len(),
        differences[..differences.len().min(40)].join("\n")
    );
}
