//! Only typed WIT values can introduce declaration or outline references.
use super::{Component, Guest, Live, PropertyValue};
use anyhow::{Result, ensure};
use serde_json::{Map, Value, json};

const REFERENCE: &str = "$declaration";

fn plain(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().all(plain),
        Value::Object(fields) => {
            !fields.contains_key(REFERENCE)
                && !fields.contains_key("$outline")
                && fields.values().all(plain)
        }
        _ => true,
    }
}

impl Guest {
    pub(super) fn fields(
        &self,
        fields: Vec<(String, PropertyValue)>,
        outlines: &super::outlines::Index,
        label: &mut impl FnMut(Live) -> u32,
    ) -> Result<Value> {
        let mut object = Map::new();
        for (key, value) in fields {
            ensure!(
                key != REFERENCE && key != "$outline" && !object.contains_key(&key),
                "Reserved or duplicate property {key}"
            );
            object.insert(key, self.value(value, outlines, label)?);
        }
        Ok(Value::Object(object))
    }

    fn value(
        &self,
        value: PropertyValue,
        outlines: &super::outlines::Index,
        label: &mut impl FnMut(Live) -> u32,
    ) -> Result<Value> {
        Ok(match value {
            PropertyValue::Json(text) => {
                let data = serde_json::from_str(&text)?;
                ensure!(
                    plain(&data),
                    "Reserved property key ($declaration or $outline)"
                );
                data
            }
            PropertyValue::OutlineRef(id) => outlines.reference(id),
            PropertyValue::DeclarationRef(d) => json!({(REFERENCE):label(self.child(d)?)}),
            PropertyValue::Sequence(handle) => {
                let items = {
                    let mut guard = self.component.lock().unwrap();
                    let Component {
                        bindings, store, ..
                    } = &mut *guard;
                    let items = bindings
                        .bloom_flora_kinds_and_contexts()
                        .property_list()
                        .call_items(&mut *store, handle)?;
                    handle.resource_drop(store)?;
                    items
                };
                Value::Array(
                    items
                        .into_iter()
                        .map(|item| self.value(item, outlines, label))
                        .collect::<Result<_>>()?,
                )
            }
            PropertyValue::Object(handle) => {
                let fields = {
                    let mut guard = self.component.lock().unwrap();
                    let Component {
                        bindings, store, ..
                    } = &mut *guard;
                    let fields = bindings
                        .bloom_flora_kinds_and_contexts()
                        .property_object()
                        .call_fields(&mut *store, handle)?;
                    handle.resource_drop(store)?;
                    fields
                };
                self.fields(fields, outlines, label)?
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_json_cannot_invent_a_declaration_handle() {
        assert!(!plain(&json!({"body":[{"$declaration":1}]})));
        assert!(!plain(&json!({"nested":[{"$outline":"fake"}]})));
        assert!(plain(&json!({"body":["$declaration",1]})));
    }
}
