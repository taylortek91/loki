use std::collections::{BTreeMap, HashMap};

use zbus::Message;
use zbus::zvariant::{ObjectPath, Structure, StructureBuilder, Value as Variant};

use super::{Argument, Value};

pub fn value(variant: &Variant) -> Value {
    match variant {
        Variant::Bool(value) => Value::Bool(*value),

        Variant::U8(number) => Value::Number(f64::from(*number)),
        Variant::I16(number) => Value::Number(f64::from(*number)),
        Variant::U16(number) => Value::Number(f64::from(*number)),
        Variant::I32(number) => Value::Number(f64::from(*number)),
        Variant::U32(number) => Value::Number(f64::from(*number)),
        Variant::I64(number) => Value::Number(*number as f64),
        Variant::U64(number) => Value::Number(*number as f64),
        Variant::F64(number) => Value::Number(*number),

        Variant::Str(text) => Value::Text(text.to_string()),
        Variant::Signature(signature) => Value::Text(signature.to_string()),
        Variant::ObjectPath(path) => Value::Text(path.to_string()),

        // a variant only wraps another value, loki has no use for the wrapper
        Variant::Value(inner) => value(inner),

        Variant::Array(array) => Value::List(values(array.inner())),
        Variant::Structure(structure) => Value::List(values(structure.fields())),

        Variant::Dict(dict) => {
            let mut map = BTreeMap::new();

            for (key, entry) in dict.iter() {
                map.insert(key_text(key), value(entry));
            }

            Value::Map(map)
        }

        _ => Value::Nothing,
    }
}

fn values(variants: &[Variant]) -> Vec<Value> {
    variants.iter().map(value).collect()
}

// dictionary keys are almost always strings, numbers are the only other kind in use
fn key_text(key: &Variant) -> String {
    match value(key) {
        Value::Text(text) => text,
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

pub fn arguments(message: &Message) -> Vec<Value> {
    let body = message.body();

    if body.is_empty() {
        return Vec::new();
    }

    // a structure reads any body, one field per argument
    let Ok(structure) = body.deserialize::<Structure>() else {
        return Vec::new();
    };

    values(structure.fields())
}

pub fn body(arguments: &[Argument]) -> Structure<'static> {
    let mut builder = StructureBuilder::new();

    for argument in arguments {
        builder = builder.append_field(variant(argument));
    }

    builder.build().expect("failed to build d-bus arguments")
}

fn variant(argument: &Argument) -> Variant<'static> {
    match argument {
        Argument::Bool(value) => Variant::Bool(*value),
        Argument::Int(number) => Variant::I32(*number),
        Argument::Unsigned(number) => Variant::U32(*number),
        Argument::Long(number) => Variant::I64(*number),
        Argument::Float(number) => Variant::F64(*number),
        Argument::Text(text) => Variant::from(text.clone()),
        Argument::Path(path) => object_path(path),
        Argument::TextList(texts) => Variant::from(texts.clone()),
        Argument::Bytes(bytes) => Variant::from(bytes.clone()),
        Argument::Map(map) => Variant::from(entries(map)),
        Argument::Groups(groups) => Variant::from(grouped(groups)),
        Argument::Variant(inner) => Variant::Value(Box::new(variant(inner))),
    }
}

// each value keeps its own kind, so the map is sent as string to variant
fn entries(map: &BTreeMap<String, Argument>) -> HashMap<String, Variant<'static>> {
    let mut entries = HashMap::new();

    for (key, argument) in map {
        entries.insert(key.clone(), variant(argument));
    }

    entries
}

fn grouped(
    groups: &BTreeMap<String, BTreeMap<String, Argument>>,
) -> HashMap<String, HashMap<String, Variant<'static>>> {
    let mut grouped = HashMap::new();

    for (name, group) in groups {
        grouped.insert(name.clone(), entries(group));
    }

    grouped
}

fn object_path(path: &str) -> Variant<'static> {
    // a bad path must not panic the shell; sending it as a plain string lets
    // d-bus reject the call with a normal error instead
    match ObjectPath::try_from(String::from(path)) {
        Ok(path) => Variant::ObjectPath(path),
        Err(_) => Variant::from(String::from(path)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_object_path_becomes_a_plain_string() {
        assert!(matches!(object_path("not a path"), Variant::Str(_)));
        assert!(matches!(
            object_path("/org/example/ok"),
            Variant::ObjectPath(_)
        ));
    }
}
