//! Level graphs of our own: where the file goes, and the logic group in a
//! map that runs it.

use ounce_formats::{Byml, BymlMap};

use crate::known::field;

/// The file of the graph `name`.
pub(crate) fn file(name: &str) -> String {
    format!("Logic/{name}.logic.module.ainb")
}

/// A group's fields that say it runs the graph `name`.
pub(crate) fn runs(name: &str) -> BymlMap {
    let module = format!("Logic/Module/{name}/{name}.logic.module.ain");
    BymlMap::from_iter([("Logic".into(), Byml::String(module.into()))])
}

/// The group `hash`, running the graph `name` over `references`.
pub(crate) fn group(name: &str, hash: u64, references: Vec<Byml>) -> Byml {
    let called = format!("{name}_{:04x}", hash as u16);
    let mut group = runs(name);
    group.insert(field::HASH.get().into(), Byml::U64(hash));
    group.insert("InstanceName".into(), Byml::String(called.into()));
    group.insert("References".into(), Byml::Array(references));
    Byml::Map(group)
}
