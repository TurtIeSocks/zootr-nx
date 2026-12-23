//! A field whose name we keep out of our source, by the name's hash.

use ounce_formats::Byml;

/// FNV-1a over the name's bytes. `const`, so a test can hash a name it
/// spells out for itself.
pub const fn hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    h
}

/// A field, by the [`hash`] of its name.
#[derive(Clone, Copy)]
pub struct Key(pub u64);

impl Key {
    /// The field in `map`, or `None` where it's missing or that isn't a map.
    pub fn of(self, map: &Byml) -> Option<&Byml> {
        let mut fields = map.as_map().ok()?.iter();
        fields.find_map(|(name, value)| (hash(name) == self.0).then_some(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_found_by_its_names_hash() {
        let map = Byml::from_iter([("Other", Byml::Bool(false)), ("Fake", Byml::Bool(true))]);
        assert_eq!(Key(hash("Fake")).of(&map), Some(&Byml::Bool(true)));
        assert_eq!(Key(hash("Gone")).of(&map), None);
        assert_eq!(Key(hash("Fake")).of(&Byml::Bool(true)), None);
    }
}
