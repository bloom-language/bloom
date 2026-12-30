//! Only typed WIT values can introduce declaration or outline references.
use super::{Component, Guest, Live, PropertyValue};
use anyhow::{Result, ensure};
use bloom_cli_sdk::{DeclarationId, Properties, Property};

const REFERENCE: &str = "$declaration";

fn plain(value: &Property) -> bool {
    match value {
        Property::List(items) => items.iter().all(plain),
        Property::Object(fields) => {
            !fields.contains_key(REFERENCE)
                && !fields.contains_key("$outline")
                && fields.values().all(plain)
        }
        Property::Declaration { .. } | Property::Outline(_) => false,
        _ => true,
    }
}

impl Guest {
    pub(super) fn fields(
        &self,
        fields: Vec<(String, PropertyValue)>,
        outlines: &super::outlines::Index,
        label: &mut impl FnMut(Live) -> DeclarationId,
    ) -> Result<Properties> {
        let mut object = Properties::new();
        for (key, value) in fields {
            ensure!(
                key != REFERENCE && key != "$outline" && !object.contains_key(&key),
                "Reserved or duplicate property {key}"
            );
            object.insert(key, self.value(value, outlines, label)?);
        }
        Ok(object)
    }

    fn value(
        &self,
        value: PropertyValue,
        outlines: &super::outlines::Index,
        label: &mut impl FnMut(Live) -> DeclarationId,
    ) -> Result<Property> {
        Ok(match value {
            PropertyValue::Json(text) => {
                let data = serde_json::from_str(&text)?;
                ensure!(
                    plain(&data),
                    "Reserved property key ($declaration or $outline)"
                );
                data
            }
            PropertyValue::OutlineRef(id) => {
                Property::Outline(super::outlines::reference(outlines, id))
            }
            PropertyValue::DeclarationRef(d) => Property::Declaration {
                id: label(self.child(d)?),
            },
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
                Property::List(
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
                Property::Object(self.fields(fields, outlines, label)?)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_json_cannot_invent_a_declaration_handle() {
        assert!(!plain(
            &serde_json::from_str(r#"{"body":[{"$declaration":1}]}"#).unwrap()
        ));
        assert!(!plain(
            &serde_json::from_str(r#"{"nested":[{"$outline":"fake"}]}"#).unwrap()
        ));
        assert!(plain(
            &serde_json::from_str(r#"{"body":["$declaration",1]}"#).unwrap()
        ));
    }
}
