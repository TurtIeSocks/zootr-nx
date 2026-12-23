//! Whether the Archipelago world offers a setting.

use serde::Serialize;

/// Whether the Archipelago world offers a setting, or one of a choice's
/// options: the app marks the rest. See `ap_seed::options::LEFT_OUT`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "ap", content = "why", rename_all = "kebab-case")]
pub enum Archipelago {
    Offered,
    /// Coming, in this stage of the queue.
    Later(&'static str),
    /// Not a setting a multiworld can use, and why.
    Never(&'static str),
    /// [`Later`](Self::Later), and on in every Archipelago seed until then.
    OnUntil(&'static str),
    /// [`Never`](Self::Never), and on in every Archipelago seed.
    AlwaysOn(&'static str),
}

impl Archipelago {
    /// The reason it's left out, empty when offered.
    pub fn why(self) -> &'static str {
        match self {
            Archipelago::Offered => "",
            Archipelago::Later(why)
            | Archipelago::Never(why)
            | Archipelago::OnUntil(why)
            | Archipelago::AlwaysOn(why) => why,
        }
    }
}
