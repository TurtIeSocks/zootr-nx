//! The Recovery Heart and Green Rupee under each Deku Tree scrub. Beating
//! the scrub sets the flag its placement names, and both appear on it, but
//! its talk keeps at most one: it moves the one Link can use to him and
//! deletes the other, and the flag isn't saved. So they're scrub drops,
//! not checks: no kind deals them, and logic and the tracker leave them
//! out (the maintainer's call, scrub drops spec, 2026-12-02).

use std::collections::{BTreeSet, HashSet};

use anyhow::Result;
use ounce_formats::{Byml, Romfs};

use crate::checks::{DYNAMIC, actors, banc_files, each_banc, hash_of, str_field};
use crate::known::field;
use crate::world::presence_of;

/// The flags the scrubs among `actors` set once beaten.
pub(crate) fn flags(actors: &[Byml]) -> HashSet<&str> {
    actors.iter().filter_map(flag_of).collect()
}

/// The flag `scrub` sets once beaten, if it's a scrub with drops.
fn flag_of(scrub: &Byml) -> Option<&str> {
    let dynamic = scrub.as_map().ok()?.get(DYNAMIC)?;
    str_field(dynamic, field::SCRUB_DEKU_ITEM_DROP_GAME_DATA_FLAG)
}

/// Whether `actor` appears once one of `flags` is set: a scrub's drop.
pub(crate) fn dropped(actor: &Byml, flags: &HashSet<&str>) -> bool {
    presence_of(actor).is_some_and(|p| !p.negated && flags.contains(p.flag.as_str()))
}

/// Every placement a scrub's beating makes appear, by hash.
pub fn placements(romfs: &Romfs) -> Result<BTreeSet<u64>> {
    let files: Vec<_> = (banc_files(romfs)?.into_iter())
        .filter(|f| !f.starts_with(crate::pickups::REMIX))
        .collect();
    let per_file = each_banc(romfs, &files, |_, doc| {
        let list = actors(&doc.root)?;
        let flags = flags(list);
        let dropped = list.iter().filter(|a| dropped(a, &flags));
        Ok(dropped.filter_map(hash_of).collect::<Vec<_>>())
    })?;
    Ok(per_file.into_iter().flatten().collect())
}
