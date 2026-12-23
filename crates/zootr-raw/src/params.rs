//! An actor pack's param files: a value as text, and the file one names.

use anyhow::Result;
use ounce_formats::{Byml, BymlMap};
use ounce_romfs::ActorPack;

use crate::key::Field;

pub const COMPONENTS: &str = "Components";

/// A value as text, a map or a list as its fields print.
pub fn scalar(v: &Byml) -> String {
    plain(v).unwrap_or_else(|| format!("{v:?}"))
}

/// A single value as text, `None` for a map or a list.
pub fn plain(v: &Byml) -> Option<String> {
    Some(match v {
        Byml::String(s) => s.to_string(),
        Byml::Bool(b) => b.to_string(),
        Byml::I32(n) => n.to_string(),
        Byml::U32(n) => n.to_string(),
        Byml::I64(n) => n.to_string(),
        Byml::U64(n) => n.to_string(),
        Byml::Float(n) => n.to_string(),
        Byml::Double(n) => n.to_string(),
        _ => return None,
    })
}

/// A value on one line: maps as `{k: v}` in key order, arrays as `[..]`.
pub fn show(v: &Byml) -> String {
    match v {
        Byml::Map(m) => {
            let mut pairs: Vec<_> = m.iter().collect();
            pairs.sort_by_key(|(k, _)| k.as_str());
            let pairs: Vec<_> = pairs
                .iter()
                .map(|(k, v)| format!("{k}: {}", show(v)))
                .collect();
            format!("{{{}}}", pairs.join(", "))
        }
        Byml::Array(a) => format!("[{}]", a.iter().map(show).collect::<Vec<_>>().join(", ")),
        other => scalar(other),
    }
}

/// `Components.<key>`, the usual way one param file points at another.
pub fn component(map: &BymlMap, key: impl Field) -> Option<&str> {
    key.text(map.get(COMPONENTS)?.as_map().ok()?)
}

/// Follows `Components.<key>` to the file it names, resolved.
pub fn follow(pack: &ActorPack, map: &BymlMap, key: impl Field) -> Result<Option<BymlMap>> {
    match component(map, key) {
        Some(r) => pack.resolve(r),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_maps_in_key_order_on_one_line() {
        let mut m = BymlMap::default();
        m.insert("b".into(), Byml::I32(2));
        m.insert("a".into(), Byml::Array(vec![Byml::Bool(true)]));
        assert_eq!(show(&Byml::Map(m)), "{a: [true], b: 2}");
    }
}
