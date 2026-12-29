//! The Business Scrubs, who share a soul. Until it's found none of them pops
//! up or attacks: each of their leaves stands alone, as stone.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::{HERE, Person, When, dreamed, waits};
use crate::checks;
use crate::gamedata::Op;
use crate::known::actor;
use crate::known::ours::name::SOUL_BUSINESS_SCRUBS;
use crate::settings::NewGame;
use crate::{scrubs, shows};

pub(super) fn wait(new_game: &NewGame) -> bool {
    waits(new_game, SOUL_BUSINESS_SCRUBS)
}

/// The scrubs and their leaves in the Banc `rel`, whose doc is `root`. Each
/// scrub in `sold` stays gone once he has sold out, and his leaf with him.
/// The Dream World's never wait.
pub(super) fn find(rel: &str, root: &Byml, sold: &[(u64, String)]) -> Result<Vec<Person>> {
    let mut out = Vec::new();
    if dreamed(rel) {
        return Ok(out);
    }
    let leaves = scrubs::leaves(root, sold)?;
    let sold: HashMap<u64, &String> = sold.iter().chain(&leaves).map(|(h, f)| (*h, f)).collect();
    let mut stones = Vec::new();
    for placed in checks::actors(root)? {
        let kind = checks::str_field(placed, checks::GYAML).unwrap_or_default();
        let leaf = kind == actor::ENEMY_SCRUB_BUSINESS_LEAF.get();
        if !leaf && kind != scrubs::ACTOR.get() {
            continue;
        }
        let hash = checks::hash_of(placed).context("a scrub with no hash")?;
        let at = checks::vec3(placed, checks::TRANSLATE).context("a scrub with no place")?;
        // Two in the Lost Woods take turns on one spot, by whether Link has a
        // bottle.
        let stands = match leaf && !stones.iter().any(|&s| scrubs::together(at, s)) {
            true => HERE,
            false => &[],
        };
        stones.extend((!stands.is_empty()).then_some(at));
        let gone = sold.get(&hash).map(|flag| shows::by_name(flag, Op::Bool));
        let scrub = Person::here(placed, hash, kind, SOUL_BUSINESS_SCRUBS, stands)?;
        out.push(scrub.waiting(When {
            both: gone.map(shows::not).unwrap_or_default(),
            ..When::default()
        }));
    }
    Ok(out)
}
