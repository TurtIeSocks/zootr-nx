//! What a placement exists by.

use std::fmt;

use ounce_formats::{Byml, Fields};

use crate::key::Key;

/// The flag a presence reads.
const FLAG: Key = Key(0xde50_7861_e4a8_3dd4);
/// Whether it's read the other way round.
const NEGATED: Key = Key(0x63db_aa19_d59d_3f9a);

/// A flag gate on an actor: it exists only while `flag` is set, or only
/// while it is unset when `negated`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Presence {
    pub flag: String,
    pub negated: bool,
}

impl fmt::Display for Presence {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let bang = if self.negated { "!" } else { "" };
        write!(f, "{bang}{}", self.flag)
    }
}

/// The flag `actor` exists by, or `None` where it always stands.
pub fn presence_of(actor: &Byml) -> Option<Presence> {
    let p = actor.look("Presence")?;
    Some(Presence {
        flag: FLAG.of(p)?.as_string().ok()?.to_string(),
        negated: NEGATED.of(p)?.as_bool().unwrap_or(false),
    })
}
