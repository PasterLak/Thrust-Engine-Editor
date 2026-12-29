use crate::lua::thrust::base::Fields;
use crate::lua::thrust::known::Kind;
use serde_json::Value;
use std::collections::BTreeMap;
use thrust_reflect::Registry;

fn kind(value: &Value) -> Kind {
    match value {
        Value::Bool(_) => Kind::Flag,
        Value::Number(_) => Kind::Number,
        Value::String(_) => Kind::Text,
        Value::Array(items) if items.len() == 3 && items.iter().all(Value::is_number) => Kind::Vector,
        _ => Kind::Any,
    }
}

pub fn engine_fields() -> BTreeMap<String, Fields> {
    let mut registry = Registry::default();
    crate::engine_types(&mut registry);
    let parts = registry.components().iter().filter_map(|part| {
        let Ok(Value::Object(fields)) = (part.adapt)(&serde_json::json!({})) else {
            return None;
        };
        let fields = fields.iter().map(|(name, value)| (name.clone(), kind(value)));
        Some((part.name.to_owned(), fields.collect()))
    });
    parts.collect()
}
