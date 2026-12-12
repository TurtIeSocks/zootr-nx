//! The held-out set (derive benchmark spec, "The held-out set"): the room
//! folders' hand entries in another checkout, the maintainer's local test
//! set, that differ from this checkout's. Each is judged by reach, not by
//! the derived entry it replaced alone: logic as built against a copy with
//! that one entry laid over it, both played in its place in the always
//! list's world ([`nothing`]). Holding the way in and nothing more, then
//! everything short of what meets her entry or the derived one, a check
//! logic as built reaches and the copy doesn't is a leak (looser), the
//! reverse a missed route (stricter). So a need derive put on the way to
//! a check, not on its own entry, counts. No baseline keeps them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use super::{Row, Verdict, short_of};
use crate::logic::World;
use crate::logic::bypass::Without;
use crate::logic::nothing::{self, Bare, Set};
use crate::logic::scope::{self, Scope};
use crate::rules::rooms::tree::AREAS;
use crate::rules::{Book, Ctx, Have, Need, data, parse};
use crate::world::Era;

/// The rule files a room folder's hand entries are in.
const HAND: [&str; 3] = ["links.toml", "checks.toml", "flags.toml"];

/// Whether `path` is a hand rule file in a folder below a place's.
fn room_hand(path: &str) -> bool {
    let Some(rest) = path.strip_prefix(AREAS) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    parts.len() >= 3 && parts.last().is_some_and(|f| HAND.contains(f))
}

/// `ours` with `theirs`' room-folder hand files in place of its own.
fn mixed<'a>(
    ours: &[(&'a str, &'a str)],
    theirs: &'a [(String, String)],
) -> Vec<(&'a str, &'a str)> {
    let kept = ours.iter().copied().filter(|(p, _)| !room_hand(p));
    let swapped = (theirs.iter())
        .filter(|(p, _)| room_hand(p))
        .map(|(p, t)| (p.as_str(), t.as_str()));
    kept.chain(swapped).collect()
}

/// The logic data folder of the checkout `dir`, or `dir` itself when it
/// is one.
fn data_dir(dir: &Path) -> std::path::PathBuf {
    match dir.join(AREAS).is_dir() {
        true => dir.to_owned(),
        false => dir.join("crates/zootr-logic/data"),
    }
}

/// The rows of `dir`'s room-folder hand entries whose rule this
/// checkout's `book` doesn't have, each judged by reach.
pub fn rows(
    romfs: &Romfs,
    dir: &Path,
    book: &Book,
    ctx: &Ctx,
    place: Option<&str>,
) -> Result<Vec<Row>> {
    let at = data_dir(dir);
    let theirs = data::read(&at).with_context(|| format!("reading {}", at.display()))?;
    let held = Book::from_tree(&mixed(data::BUILT_IN, &theirs))
        .with_context(|| format!("{}'s hand rules over this build's", at.display()))?;
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let ours: BTreeSet<(String, String, String)> = (super::rows(book, ctx, place)?.into_iter())
        .map(|r| (r.place, r.key, norm(&r.hand)))
        .collect();
    let mut rows: Vec<Row> = (super::rows(&held, ctx, place)?.into_iter())
        .filter(|r| !ours.contains(&(r.place.clone(), r.key.clone(), norm(&r.hand))))
        .collect();
    if rows.is_empty() {
        return Ok(rows);
    }
    let judged = super::judged(&held, place)?;
    let built = Bare::build(romfs, book)?;
    let ids: BTreeMap<String, String> = (nothing::folders(book).into_iter())
        .map(|(id, folder)| (folder, id))
        .collect();
    for row in &mut rows {
        let id = (ids.get(&row.place)).with_context(|| format!("{} has no scope", row.place))?;
        let scope = Scope::new(&built.world, book, &built.ctx, scope::dungeon(id), id)?;
        // Her entry over a copy of this build's book: both parts of a
        // check in two.
        let mut laid = Book::from_tree(data::BUILT_IN)?;
        let mut needs = vec![];
        for j in (judged.iter()).filter(|j| j.place == row.place && j.key == row.key) {
            let o = j.entry;
            laid = laid.with_rule(&j.room.leaf, j.room.file.room, &o.key, &o.expr)?;
            for ctx in super::levels(&held, &j.room.node, o, ctx) {
                needs.extend([held.need(&o.expr, &ctx)?, held.need(&o.derived.1, &ctx)?]);
            }
        }
        let laid = Bare::build(romfs, &laid).with_context(|| row.key.clone())?;
        let (mut looser, mut stricter) = (false, false);
        for era in Era::BOTH {
            let Some(start) = built.at(&scope, era) else {
                continue;
            };
            let tries = tries(&start, &built.everything, &needs, era)?;
            let inside = |i| scope.inside(i, era);
            let from = &scope.from[era as usize];
            let (l, s) = by_reach(
                &built.world,
                &laid.world,
                from,
                &inside,
                &scope.kept,
                &tries,
            );
            (looser, stricter) = (looser || l, stricter || s);
        }
        row.verdict = Verdict::of(looser, stricter);
        row.cause = row.verdict.cause(&parse(&row.hand)?, &parse(&row.derived)?);
    }
    Ok(rows)
}

/// What Link holds on each try at `era`: `start`, then everything short
/// of each least set that leaves one of `needs` unmet.
fn tries(start: &Have, everything: &Have, needs: &[Need], era: Era) -> Result<Vec<Without>> {
    let mut out = vec![Without::short(start, &Set::default())];
    for need in needs {
        let shorts = short_of(need, era)?;
        out.extend(shorts.iter().map(|s| Without::short(everything, s)));
    }
    Ok(out)
}

/// Whether a try reaches a check in `built` that `laid` doesn't, and the
/// reverse: played from `from` among the places `inside` keeps, counting
/// the checks at the places `kept` keeps.
fn by_reach(
    built: &World,
    laid: &World,
    from: &[usize],
    inside: &dyn Fn(usize) -> bool,
    kept: &[bool],
    tries: &[Without],
) -> (bool, bool) {
    let reached = |world: &World, t: &Without| -> BTreeSet<u64> {
        let play = world.play_in(from, inside, &|s| t.keeps(s), &t.have, &HashMap::new());
        (play.first.iter().zip(&world.locations))
            .filter(|(first, l)| first.is_some() && kept[l.place])
            .map(|(_, l)| l.hash)
            .collect()
    };
    let (mut looser, mut stricter) = (false, false);
    for t in tries {
        let (b, l) = (reached(built, t), reached(laid, t));
        looser |= !b.is_subset(&l);
        stricter |= !l.is_subset(&b);
    }
    (looser, stricter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::{Edge, Location};

    fn item(actor: &str) -> Need {
        Need::Items {
            actors: vec![actor.to_owned()],
            count: 1,
        }
    }

    /// A vale whose ledge chest, needing `chest`, stands past a glide
    /// needing `glide`.
    fn vale(glide: Need, chest: Need) -> World {
        World {
            places: vec![
                ("FakeVale_Child".into(), Era::Child),
                ("FakeVale_Child#02".into(), Era::Child),
            ],
            edges: vec![Edge {
                from: Some(0),
                to: 1,
                need: glide,
                words: None,
            }],
            vias: vec![],
            moved: Default::default(),
            starts: Default::default(),
            locations: vec![Location {
                hash: 1,
                place: 1,
                need: chest,
            }],
            sources: vec![],
            obstacles: BTreeMap::new(),
            goal: vec![],
            start: 0,
        }
    }

    /// The ledge chest by reach: logic as built, with `derived` on the
    /// chest, against `hand` laid over it.
    fn judge(glide: &Need, derived: &Need, hand: &Need) -> Verdict {
        let built = vale(glide.clone(), derived.clone());
        let laid = vale(glide.clone(), hand.clone());
        let mut everything = Have::default();
        ["Item_FakeLift", "Item_FakeSwim", "Item_FakeHook"]
            .iter()
            .for_each(|a| everything.add(a));
        let needs = [hand.clone(), derived.clone()];
        let tries = tries(&Have::default(), &everything, &needs, Era::Child).unwrap();
        let (looser, stricter) = by_reach(&built, &laid, &[0], &|_| true, &[true; 2], &tries);
        Verdict::of(looser, stricter)
    }

    #[test]
    fn a_need_on_the_way_to_the_check_counts() {
        let lift = item("Item_FakeLift");
        let hand = Need::Any(vec![item("Item_FakeSwim"), lift.clone()]);
        assert_eq!(
            super::super::verdict(&hand, &Need::Always, &[Era::Child]).unwrap(),
            Verdict::Looser,
            "the chest's own entry alone reads as a leak"
        );
        assert_eq!(
            judge(&lift, &Need::Always, &hand),
            Verdict::Match,
            "the glide asks the lift her entry does"
        );
        assert_eq!(judge(&Need::Always, &Need::Always, &hand), Verdict::Looser);
        let hook = item("Item_FakeHook");
        assert_eq!(judge(&lift, &hook, &hand), Verdict::Stricter);
        assert_eq!(
            judge(&Need::Always, &hook, &lift),
            Verdict::Looser,
            "the hook alone opens it as built"
        );
    }

    #[test]
    fn only_a_room_folders_hand_files_are_swapped() {
        assert!(room_hand("areas/fake-temple/room-01-fake/links.toml"));
        assert!(room_hand("areas/fake-vale/map-child/checks.toml"));
        assert!(!room_hand("areas/fake-vale/checks.toml"), "the place's own");
        assert!(!room_hand(
            "areas/fake-temple/room-01-fake/links.derived.toml"
        ));
        assert!(!room_hand("areas/fake-temple/room-01-fake/spots.toml"));
        let ours = [
            ("areas/fake-temple/room-01-fake/links.toml", "ours"),
            (
                "areas/fake-temple/room-01-fake/links.derived.toml",
                "derived",
            ),
            ("areas/fake-temple/exits.toml", "ours"),
        ];
        let theirs = vec![
            (
                "areas/fake-temple/room-01-fake/links.toml".to_owned(),
                "theirs".to_owned(),
            ),
            (
                "areas/fake-temple/room-01-fake/links.derived.toml".to_owned(),
                "old".to_owned(),
            ),
            (
                "areas/fake-temple/exits.toml".to_owned(),
                "theirs".to_owned(),
            ),
        ];
        let got = mixed(&ours, &theirs);
        assert_eq!(
            got,
            [
                (
                    "areas/fake-temple/room-01-fake/links.derived.toml",
                    "derived"
                ),
                ("areas/fake-temple/exits.toml", "ours"),
                ("areas/fake-temple/room-01-fake/links.toml", "theirs"),
            ]
        );
    }
}
