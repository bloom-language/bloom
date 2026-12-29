//! Only a transferred declaration resource can introduce a reference.
use super::{Component, Guest, Live, PropertyValue};
use anyhow::{Result, ensure};
use serde_json::{Map, Value, json};

const REFERENCE: &str = "$declaration";

fn plain(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().all(plain),
        Value::Object(fields) => !fields.contains_key(REFERENCE) && fields.values().all(plain),
        _ => true,
    }
}

impl Guest {
    pub(super) fn fields(
        &self,
        fields: Vec<(String, PropertyValue)>,
        label: &mut impl FnMut(Live) -> u32,
    ) -> Result<Value> {
        let mut object = Map::new();
        for (key, value) in fields {
            ensure!(
                key != REFERENCE && !object.contains_key(&key),
                "Reserved or duplicate property {key}"
            );
            object.insert(key, self.value(value, label)?);
        }
        Ok(Value::Object(object))
    }

    fn value(&self, value: PropertyValue, label: &mut impl FnMut(Live) -> u32) -> Result<Value> {
        Ok(match value {
            PropertyValue::Json(text) => {
                let data = serde_json::from_str(&text)?;
                ensure!(plain(&data), "{REFERENCE} is reserved");
                data
            }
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
                        .map(|item| self.value(item, label))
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
                self.fields(fields, label)?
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
        assert!(plain(&json!({"body":["$declaration",1]})));
    }
}
