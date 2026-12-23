//! Reading a field that may not be there.

use roead::byml::{Byml, Map};

/// Looking up a map's field when what isn't there doesn't matter: a walk
/// over the game's files skips whatever lacks it.
pub trait Fields {
    /// The field `key`, or `None` where it's missing or this isn't a map.
    fn look(&self, key: &str) -> Option<&Byml>;

    /// The text of the field `key`, if it holds some.
    fn text(&self, key: &str) -> Option<&str> {
        Some(self.look(key)?.as_string().ok()?.as_str())
    }
}

impl Fields for Map {
    fn look(&self, key: &str) -> Option<&Byml> {
        self.get(key)
    }
}

impl Fields for Byml {
    fn look(&self, key: &str) -> Option<&Byml> {
        self.as_map().ok()?.look(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_found_and_a_missing_one_or_no_map_is_none() {
        let inner = Byml::from_iter([("Fake", Byml::Bool(true))]);
        let map = Byml::from_iter([("Inner", inner)]);
        let fake = |b: &Byml| b.look("Inner")?.look("Fake")?.as_bool().ok();
        assert_eq!(fake(&map), Some(true));
        assert_eq!(map.look("Gone"), None);
        assert_eq!(Byml::Bool(true).look("Inner"), None);
    }

    #[test]
    fn a_fields_text_is_read_from_a_map_or_a_value_and_only_text_counts() {
        let doc = Byml::from_iter([("Said", Byml::from("fake")), ("On", Byml::Bool(true))]);
        let texts = |look: &dyn Fields| ["Said", "On", "Gone"].map(|k| look.text(k).is_some());
        assert_eq!(doc.text("Said"), Some("fake"));
        assert_eq!(texts(&doc), [true, false, false]);
        assert_eq!(texts(doc.as_map().unwrap()), [true, false, false]);
    }
}
