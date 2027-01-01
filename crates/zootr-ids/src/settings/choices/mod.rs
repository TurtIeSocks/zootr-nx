//! The settings that pick one of several values: a file per panel, named for
//! it, holding that panel's choice enums and what each pick means.

use serde_json::Value;
use zootr_game::worded::Worded;

use super::{At, Id, Setting, Settings};
use crate::vocab::Item;

mod access;
mod enemies;
mod enhancements;
mod hints;
mod inventory;
mod keys;
mod logic;
mod pool;
mod shops;
mod shuffles;

pub use access::*;
pub use enemies::*;
pub use enhancements::*;
pub use hints::*;
pub use inventory::*;
pub use keys::*;
pub use logic::*;
pub use pool::*;
pub use shops::*;
pub use shuffles::*;

/// What a choice's pick makes of others, then the items it starts Link with.
pub(super) type Forces = (&'static [At], &'static [Item]);
const NOTHING: Forces = (&[], &[]);

/// Each of `id`'s `N` parts as `settings` carry them.
pub(super) fn carried<T: Worded, const N: usize>(
    settings: &Settings,
    id: Setting,
) -> [Option<T>; N] {
    std::array::from_fn(|i| {
        let value = settings.get(Id::Part(id, i + 1)).and_then(Value::as_str)?;
        T::from_word(value)
    })
}
