//! A check row judged by its whole need (reach-aware benchmark spec): the
//! item sets that get Link to the check from his place's ways in, under
//! the hand book and under derive's own (each judged entry's derived rule
//! put back), as the map's "Summed up" finds them ([`Sets`]). Each set
//! covers one whole way through the place, so a need the hand folds into
//! a check and derive puts on the way there reads alike.
//!
//! Like [`super::held_out`], each place is searched from its ways in at
//! each era, holding what its inside rule asks at least: a set from the
//! game's start carries every way to the dungeon too, and so many fill
//! the search's keep.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use super::{By, Row, Verdict, judged};
use crate::logic::nothing::{self, Bare};
use crate::logic::scope::{self, Scope};
use crate::logic::sets::Sets;
use crate::rules::{Book, Expr};
use crate::settings::Settings;
use crate::world::Era;

/// Sets the search keeps a node. A check that fills it may have more.
const KEEP: usize = 64;

/// [`KEEP`] for [`place_sets`], which shows every set: a bottle's twelve
/// kinds times a kill's items fill 64 and hide the rest.
const SHOW: usize = 4096;

/// One set: each item and its copies.
pub type Items = Vec<(String, u32)>;

/// A check's hash, its name, and the sets that get it at each era.
pub type CheckSets = (u64, String, BTreeMap<Era, Vec<Items>>);

/// Judges each check row of `rows`, the built-in book's, by its whole
/// need. A row whose check fills [`KEEP`] on either side, or that neither
/// side reaches, keeps its need against need.
pub fn judge(romfs: &Romfs, rows: &mut [Row]) -> Result<()> {
    let hand = Book::load()?;
    let laid: Vec<(String, u32, String, Expr)> = (judged(&hand, None)?.into_iter())
        .map(|j| {
            let (room, o) = (j.room, j.entry);
            (
                room.leaf.clone(),
                room.file.room,
                o.key.clone(),
                o.derived.1.clone(),
            )
        })
        .collect();
    let laid: Vec<(&str, u32, &str, &Expr)> = (laid.iter())
        .map(|(leaf, room, key, expr)| (leaf.as_str(), *room, key.as_str(), expr))
        .collect();
    let derived = Book::load()?.with_rules(&laid)?;
    let ids: BTreeMap<String, String> = (nothing::folders(&hand).into_iter())
        .map(|(id, folder)| (folder, id))
        .collect();
    let (hand, derived) = (Side::new(romfs, &hand)?, Side::new(romfs, &derived)?);
    let places: BTreeSet<String> = (rows.iter().filter(|r| r.check.is_some()))
        .map(|r| r.place.clone())
        .collect();
    for place in places {
        let id = (ids.get(&place)).with_context(|| format!("{place} has no scope"))?;
        let (h, d) = (hand.sets(id)?, derived.sets(id)?);
        for row in rows.iter_mut().filter(|r| r.place == place) {
            let Some(check) = row.check else {
                continue;
            };
            if let Some(v) = whole(&hand.of(&h, check), &derived.of(&d, check)) {
                row.judged(v, By::Whole)?;
            }
        }
    }
    Ok(())
}

/// What [`place_sets`] found: the places it searched from at each era,
/// each with the places outside it whose ways lead there, then each
/// check.
pub struct PlaceSets {
    pub from: [Vec<(String, Vec<String>)>; 2],
    pub checks: Vec<CheckSets>,
}

/// Each check of the place in folder `folder` (under `areas/`), named,
/// with the item sets that get it at each era, searched as [`judge`]
/// searches `book`: from the place's ways in, or with `from` only the
/// ways in from a place outside whose name holds it (`KakarikoVillage`
/// for Death Mountain Trail's gate side), with `extra` settings over the
/// bare ones (a check a setting adds, like a cow).
pub fn place_sets(
    romfs: &Romfs,
    book: &Book,
    folder: &str,
    from: Option<&str>,
    extra: Settings,
) -> Result<PlaceSets> {
    let id = (nothing::folders(book).into_iter())
        .find_map(|(id, f)| (f == folder).then_some(id))
        .with_context(|| format!("{folder} has no scope"))?;
    let side = Side::with(romfs, book, extra)?;
    let world = &side.bare.world;
    let mut scope = Scope::new(world, book, &side.bare.ctx, scope::dungeon(&id), &id)?;
    let sources = |to: usize| -> Vec<String> {
        let outside = (world.edges.iter())
            .filter(|e| e.to == to)
            .filter_map(|e| e.from.filter(|&f| !scope.kept[f]));
        let mut names: Vec<String> = outside.map(|f| world.places[f].0.clone()).collect();
        names.sort();
        names.dedup();
        names
    };
    if let Some(text) = from {
        for starts in &mut scope.from {
            starts.retain(|&i| sources(i).iter().any(|n| n.contains(text)));
        }
    }
    let searched = side.sets_from(&scope, SHOW);
    let mut checks: Vec<_> = (scope.checks.iter())
        .map(|(&hash, name)| (hash, name.clone(), side.of(&searched, hash)))
        .collect();
    checks.sort_by(|a, b| a.1.cmp(&b.1));
    let names = |starts: &[usize]| {
        (starts.iter())
            .map(|&i| (world.places[i].0.clone(), sources(i)))
            .collect()
    };
    let from = [names(&scope.from[0]), names(&scope.from[1])];
    Ok(PlaceSets { from, checks })
}

/// One book's world.
struct Side<'b> {
    book: &'b Book,
    bare: Bare,
}

impl<'b> Side<'b> {
    fn new(romfs: &Romfs, book: &'b Book) -> Result<Self> {
        Self::with(romfs, book, Settings::new())
    }

    /// [`Self::new`] with `extra` settings over the bare ones.
    fn with(romfs: &Romfs, book: &'b Book, extra: Settings) -> Result<Self> {
        let bare = Bare::build_with(romfs, book, extra)?;
        Ok(Self { book, bare })
    }

    /// Place `id`'s sets at each era Link has a way into it at, searched
    /// from its ways in holding what its inside rule asks at least.
    fn sets(&self, id: &str) -> Result<Vec<(Era, Sets)>> {
        let world = &self.bare.world;
        let scope = Scope::new(world, self.book, &self.bare.ctx, scope::dungeon(id), id)?;
        Ok(self.sets_from(&scope, KEEP))
    }

    /// [`Self::sets`] from `scope`'s starts, keeping `keep` sets a node.
    fn sets_from(&self, scope: &Scope, keep: usize) -> Vec<(Era, Sets)> {
        let (world, pool) = (&self.bare.world, self.bare.pool());
        let mut out = vec![];
        for era in Era::BOTH {
            let Some(start) = self.bare.at(scope, era) else {
                continue;
            };
            let (from, inside) = (&scope.from[era as usize], |i| scope.inside(i, era));
            out.push((era, Sets::within(world, &start, &pool, keep, from, &inside)));
        }
        out
    }

    /// The sets that get `check` at each era of `searched`.
    fn of(&self, searched: &[(Era, Sets)], check: u64) -> BTreeMap<Era, Vec<Items>> {
        (searched.iter())
            .map(|(era, sets)| (*era, sets.of(&self.bare.world, check)))
            .collect()
    }
}

/// How `derived`'s sets stand to `hand`'s, era by era: `None` where a
/// side fills [`KEEP`] at an era, or where neither gets the check at any.
fn whole(hand: &BTreeMap<Era, Vec<Items>>, derived: &BTreeMap<Era, Vec<Items>>) -> Option<Verdict> {
    let (mut looser, mut stricter, mut any) = (false, false, false);
    for era in Era::BOTH {
        let none = vec![];
        let (h, d) = (
            hand.get(&era).unwrap_or(&none),
            derived.get(&era).unwrap_or(&none),
        );
        if h.len() >= KEEP || d.len() >= KEEP {
            return None;
        }
        any |= !h.is_empty() || !d.is_empty();
        let (l, s) = apart(h, d);
        (looser, stricter) = (looser || l, stricter || s);
    }
    any.then(|| Verdict::of(looser, stricter))
}

/// Whether a derived set holds no hand set (looser), and whether a hand
/// set holds no derived one (stricter).
fn apart(hand: &[Items], derived: &[Items]) -> (bool, bool) {
    let holds =
        |b: &Items, a: &Items| (a.iter()).all(|(x, n)| b.iter().any(|(y, m)| y == x && m >= n));
    let looser = (derived.iter()).any(|d| !hand.iter().any(|h| holds(d, h)));
    let stricter = (hand.iter()).any(|h| !derived.iter().any(|d| holds(h, d)));
    (looser, stricter)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[(&str, u32)]) -> Items {
        items.iter().map(|&(a, n)| (a.to_owned(), n)).collect()
    }

    fn child(sets: &[&Items]) -> BTreeMap<Era, Vec<Items>> {
        BTreeMap::from([(Era::Child, sets.iter().copied().cloned().collect())])
    }

    #[test]
    fn sets_are_judged_by_which_side_holds_the_other() {
        let hook = set(&[("Item_FakeHook", 1)]);
        let boots = set(&[("Item_FakeBoots", 1)]);
        let both = set(&[("Item_FakeHook", 1), ("Item_FakeBoots", 1)]);
        let two_keys = set(&[("Item_FakeKey", 2)]);
        let one_key = set(&[("Item_FakeKey", 1)]);
        let v = |h: &[&Items], d: &[&Items]| whole(&child(h), &child(d)).unwrap();
        assert_eq!(v(&[&both], &[&both]), Verdict::Match);
        assert_eq!(
            v(&[&both], &[&hook]),
            Verdict::Looser,
            "the hook alone gets it by derive"
        );
        assert_eq!(v(&[&hook], &[&both]), Verdict::Stricter);
        assert_eq!(
            v(&[&hook, &boots], &[&both]),
            Verdict::Stricter,
            "derive asks both where the hand takes either"
        );
        assert_eq!(
            v(&[&hook], &[&boots]),
            Verdict::Looser,
            "looser one way and stricter another"
        );
        assert_eq!(v(&[&two_keys], &[&one_key]), Verdict::Looser);
        assert_eq!(v(&[&one_key], &[&two_keys]), Verdict::Stricter);
        assert_eq!(v(&[], &[&hook]), Verdict::Looser, "the hand never gets it");
        assert_eq!(v(&[&hook], &[]), Verdict::Stricter, "derive never gets it");
    }

    #[test]
    fn a_full_keep_or_no_set_on_either_side_is_left_to_the_needs() {
        let hook = set(&[("Item_FakeHook", 1)]);
        assert_eq!(whole(&child(&[]), &child(&[])), None);
        let full: Vec<Items> = (0..KEEP)
            .map(|n| set(&[("Item_FakeKey", n as u32)]))
            .collect();
        let full: Vec<&Items> = full.iter().collect();
        assert_eq!(whole(&child(&full), &child(&[&hook])), None);
        let adult = BTreeMap::from([(Era::Adult, vec![hook.clone()])]);
        assert_eq!(
            whole(&adult, &child(&[&hook])),
            Some(Verdict::Looser),
            "each era is judged on its own"
        );
    }
}
