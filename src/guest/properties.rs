//! Only a real declaration handle can introduce a reference. Snapshot labels
//! replace store-local handles before anything is serialized.
use super::{
    State,
    bloom::flora::construction::{Declaration, HostPropertyValue},
};
use anyhow::Result;
use serde_json::{Map, Value, json};
use wasmtime::component::Resource;

pub struct Property(Value);
type Fields = Vec<(String, Resource<Property>)>;
const REFERENCE: &str = "$declaration";

fn plain(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().all(plain),
        Value::Object(fields) => !fields.contains_key(REFERENCE) && fields.values().all(plain),
        _ => true,
    }
}

impl Property {
    pub(super) fn snapshot(mut self, mut label: impl FnMut(u32) -> u32) -> Value {
        let mut pending = vec![&mut self.0];
        while let Some(value) = pending.pop() {
            match value {
                Value::Object(fields) if fields.contains_key(REFERENCE) => {
                    let id = fields[REFERENCE].as_u64().unwrap() as u32;
                    fields[REFERENCE] = json!(label(id));
                }
                Value::Object(fields) => pending.extend(fields.values_mut()),
                Value::Array(items) => pending.extend(items),
                _ => {}
            }
        }
        self.0
    }
}

impl State {
    pub(super) fn fields(&mut self, fields: Fields) -> Result<Property> {
        let mut object = Map::new();
        for (key, handle) in fields {
            anyhow::ensure!(
                key != REFERENCE && !object.contains_key(&key),
                "Reserved or duplicate property {key}"
            );
            object.insert(key, self.table.delete(handle)?.0);
        }
        Ok(Property(Value::Object(object)))
    }
}

impl HostPropertyValue for State {
    fn from_json(&mut self, text: String) -> Result<Result<Resource<Property>, String>> {
        match serde_json::from_str(&text) {
            Ok(value) if plain(&value) => Ok(Ok(self.table.push(Property(value))?)),
            Ok(_) => Ok(Err(format!("{REFERENCE} is reserved"))),
            Err(error) => Ok(Err(error.to_string())),
        }
    }
    fn from_declaration(&mut self, item: Resource<Declaration>) -> Result<Resource<Property>> {
        Ok(self
            .table
            .push(Property(json!({(REFERENCE): item.rep()})))?)
    }
    fn sequence(&mut self, items: Vec<Resource<Property>>) -> Result<Resource<Property>> {
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            values.push(self.table.delete(item)?.0);
        }
        Ok(self.table.push(Property(Value::Array(values)))?)
    }
    fn object(&mut self, fields: Fields) -> Result<Result<Resource<Property>, String>> {
        match self.fields(fields) {
            Ok(value) => Ok(Ok(self.table.push(value)?)),
            Err(e) => Ok(Err(e.to_string())),
        }
    }
    fn drop(&mut self, handle: Resource<Property>) -> Result<()> {
        self.table.delete(handle)?;
        Ok(())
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
