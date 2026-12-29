use std::fmt;

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::value::RawValue;

/// Returns the content as JSON text, or nothing when it is not valid JSON.
///
/// The text itself is kept: building the values it describes could take many times its size
/// in memory. `RawValue` alone checks too little, so `Checked` reads every value first.
pub fn parse(content: Vec<u8>) -> Option<Box<RawValue>> {
    let text: String = String::from_utf8(content).ok()?;

    serde_json::from_str::<Checked>(&text).ok()?;
    RawValue::from_string(text).ok()
}

/// Reads any value as strictly as a parser that builds it, and keeps nothing.
struct Checked;

impl<'de> Deserialize<'de> for Checked {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(CheckedVisitor)
    }
}

struct CheckedVisitor;

impl<'de> Visitor<'de> for CheckedVisitor {
    type Value = Checked;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_unit<E>(self) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_str<E>(self, _: &str) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Checked, A::Error> {
        while (&mut items).next_element::<Checked>()?.is_some() {}

        Ok(Checked)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Checked, A::Error> {
        while (&mut entries).next_entry::<Checked, Checked>()?.is_some() {}

        Ok(Checked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepts(content: &str) -> bool {
        parse(content.as_bytes().to_vec()).is_some()
    }

    #[test]
    fn accepts_every_kind_of_value() {
        assert!(accepts(
            r#" {"a": [null, true, -1, 1.5e3, "\ud83d\ude00"], "b": {}} "#
        ));
    }

    #[test]
    fn rejects_text_after_the_value() {
        assert!(!accepts("{} {}"));
    }

    #[test]
    fn rejects_nesting_that_parsers_refuse() {
        assert!(!accepts(&("[".repeat(1000) + &"]".repeat(1000))));
    }

    #[test]
    fn rejects_half_a_surrogate_pair() {
        assert!(!accepts(r#"["\ud800"]"#));
        assert!(!accepts(r#"{"\ud800": 1}"#));
    }

    #[test]
    fn rejects_numbers_out_of_range() {
        assert!(!accepts("[1e999]"));
    }
}
