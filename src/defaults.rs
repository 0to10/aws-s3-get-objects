use std::collections::HashMap;

use serde::de::IgnoredAny;
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value};

/// Fields that are added to every item that lacks them.
#[derive(Default, Deserialize)]
#[serde(transparent)]
pub struct Defaults(Map<String, Value>);

impl Defaults {
    /// The most bytes the fields can add to one item.
    pub fn max_bytes(&self) -> i64 {
        if self.0.is_empty() {
            return 0;
        }

        as_text(&self.0).len() as i64
    }

    /// Appends the missing top-level fields and leaves the existing text as it is.
    ///
    /// A field that is present counts as such even when it is null. Items that are not
    /// objects have no fields to add to, and are returned unchanged.
    pub fn apply(&self, item: Box<RawValue>) -> Box<RawValue> {
        if self.0.is_empty() {
            return item;
        }

        let Ok(present) = serde_json::from_str::<HashMap<String, IgnoredAny>>(item.get()) else {
            return item;
        };
        let missing: Map<String, Value> = self
            .0
            .iter()
            .filter(|(name, _): &(&String, &Value)| -> bool { !present.contains_key(*name) })
            .map(|(name, value): (&String, &Value)| -> (String, Value) { (name.clone(), value.clone()) })
            .collect();

        if missing.is_empty() {
            return item;
        }

        let separator: &str = if present.is_empty() { "" } else { "," };
        // `RawValue` holds no surrounding whitespace, so the closing brace comes last.
        let start: &str = &item.get()[..item.get().len() - 1];
        let text: String = format!("{start}{separator}{}", &as_text(&missing)[1..]);

        RawValue::from_string(text).expect("an object stays valid when fields are appended")
    }
}

fn as_text(fields: &Map<String, Value>) -> String {
    Value::Object(fields.clone()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(defaults: &str, item: &str) -> String {
        let defaults: Defaults = serde_json::from_str(defaults).unwrap();
        let item: Box<RawValue> = RawValue::from_string(item.to_owned()).unwrap();

        defaults.apply(item).get().to_owned()
    }

    #[test]
    fn adds_missing_fields_after_the_stored_text() {
        assert_eq!(
            apply(r#"{"status": "draft", "tags": []}"#, r#"{"b": 1.10, "status": "live"}"#),
            r#"{"b": 1.10, "status": "live","tags":[]}"#
        );
    }

    #[test]
    fn fills_an_empty_object() {
        assert_eq!(apply(r#"{"a": 1}"#, "{ }"), r#"{ "a":1}"#);
    }

    #[test]
    fn keeps_a_stored_null() {
        assert_eq!(apply(r#"{"a": 1}"#, r#"{"a": null}"#), r#"{"a": null}"#);
    }

    #[test]
    fn does_not_merge_nested_objects() {
        assert_eq!(apply(r#"{"a": {"b": 1}}"#, r#"{"a": {}}"#), r#"{"a": {}}"#);
    }

    #[test]
    fn recognises_an_escaped_field_name() {
        assert_eq!(apply(r#"{"a": 1}"#, r#"{"\u0061": 2}"#), r#"{"\u0061": 2}"#);
    }

    #[test]
    fn leaves_items_that_are_not_objects_unchanged() {
        for item in ["[1]", "\"text\"", "null"] {
            assert_eq!(apply(r#"{"a": 1}"#, item), item);
        }
    }

    #[test]
    fn rejects_defaults_that_are_not_an_object() {
        assert!(serde_json::from_str::<Defaults>("[]").is_err());
    }
}
