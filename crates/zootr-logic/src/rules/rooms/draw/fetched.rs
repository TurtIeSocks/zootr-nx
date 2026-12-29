//! Checks brought to Link from a zone they don't lie in, by the Boomerang or
//! a hookshot (fetched checks spec): each is a copy of the check in the zone
//! he stands in, marked `fetched`, with the weapon as its rule. Its other
//! copies then say theirs: logic takes its kind's need in every copy or in
//! none.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use oot_api::Ability;

use super::covered::{Edge, Zone, edges, gets, met, ways};
use super::drafts::DraftLink;
use super::zones::{CHECK, in_file};
use super::{Edits, drawn, kept, load, room_at, rule};
use crate::rules::rooms::{Check, Key, MAIN, Room, part_of};
use crate::rules::set::quote;
use crate::rules::{Book, Expr, parse};

/// The note of a check's own copy, once a fetched one has it say its rule.
const AT_IT: &str = "taken where it lies: its kind's need, said for the zones it's fetched from";

/// A check drafted into a zone Link fetches it from.
#[derive(Clone, Copy)]
pub struct DraftCheck<'a> {
    /// The room and the part he stands in.
    pub leaf: &'a str,
    pub part: Key,
    pub hash: u64,
    pub needs: &'a str,
    pub why: &'a str,
    /// What its kind needs where it lies, or `always`.
    pub kind: &'a str,
    /// How far his hand is from it, in m.
    pub far: f32,
}

/// Every copy of check `hash`, with its room.
fn copies(book: &Book, hash: u64) -> impl Iterator<Item = (&Room, &Check)> {
    (book.rooms.iter())
        .flat_map(|r| r.file.check.iter().map(move |c| (r, c)))
        .filter(move |(_, c)| c.hash == hash)
}

/// Whether check `hash` may have a copy where it's fetched from: it stands
/// somewhere, in moved places alone. One derive writes measures its own reach.
pub fn may_fetch(book: &Book, hash: u64) -> bool {
    let mut all = copies(book, hash).peekable();
    all.peek().is_some() && all.all(|(r, _)| r.drawn)
}

/// Adds each of `drafts` its zone has no copy of, as a guess.
pub(super) fn draft_checks(book: &Book, drafts: &[DraftCheck]) -> Result<Edits> {
    let mut edits = Edits::default();
    let mut said = BTreeSet::new();
    for d in drafts {
        let room = drawn(book, d.leaf)?;
        ensure!(
            room.file.parts().contains(&d.part),
            "{} has no zone {}",
            d.leaf,
            d.part
        );
        if room.file.check(d.hash, Some(d.part)).is_some() {
            continue;
        }
        ensure!(
            may_fetch(book, d.hash),
            "check {}: move its place first",
            d.hash
        );
        let needs = kept(book, room, d.needs)?;
        parse(&needs)?;
        let part = (d.part != MAIN).then(|| format!("part = {}", quote(&d.part.to_string())));
        let lines = [format!("hash = {}", d.hash)]
            .into_iter()
            .chain(part)
            .chain([
                format!("needs = {}", quote(&needs)),
                format!("why = {}", quote(d.why)),
                "guess = true".into(),
                "fetched = true".into(),
            ]);
        edits.add(&room.leaf, "checks", CHECK, lines.collect());
        if said.insert(d.hash) {
            for (r, c) in copies(book, d.hash).filter(|(_, c)| !c.own()) {
                let own = rule(&kept(book, r, d.kind)?, AT_IT);
                edits.change(&c.origin, CHECK, own, vec![]);
            }
        }
    }
    Ok(edits)
}

/// Removes the copy of check `hash` fetched from part `part` of the room at
/// `leaf`. With the last one gone, a copy whose rule was only said for it
/// takes its kind's need again. Returns the files written.
pub fn drop_fetched(dir: &Path, leaf: &str, hash: u64, part: Key) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let c = (drawn(&book, leaf)?.file.check(hash, Some(part)))
        .filter(|c| c.fetched)
        .with_context(|| format!("{leaf}: check {hash} isn't fetched from {part}"))?;
    let mut edits = Edits::default();
    edits.remove(in_file(c), CHECK)?;
    let (fetched, lie): (Vec<&Check>, Vec<&Check>) =
        copies(&book, hash).map(|(_, c)| c).partition(|c| c.fetched);
    if fetched.len() == 1 && lie.iter().all(|c| c.why == AT_IT) {
        for c in lie {
            edits.change(&c.origin, CHECK, vec![], vec!["needs", "why"]);
        }
    }
    edits.write(dir, files)
}

/// Each weapon that meets `rule`, with the lesser hook it does as well.
fn weapons<'a>(book: &'a Book, rule: &'a Expr) -> Vec<BTreeSet<&'a str>> {
    let [fetch, hook, long] =
        [Ability::Fetch, Ability::Hookshot, Ability::Longshot].map(|a| a.word());
    let mut out = vec![];
    for held in ways(rule) {
        match book.abilities.get(fetch) {
            Some(Expr::Any(either)) if held.contains(fetch) => {
                for weapon in either.iter().flat_map(ways) {
                    let rest = held.iter().copied().filter(|w| *w != fetch);
                    out.push(rest.chain(weapon).collect());
                }
            }
            _ => out.push(held),
        }
    }
    (out.iter_mut())
        .filter(|held| held.contains(long))
        .for_each(|held| held.extend([hook]));
    out
}

/// A copy of a check, or a draft of one: where Link takes it and its rule.
struct Taken<'a> {
    at: Zone,
    needs: &'a Expr,
}

/// Which of `drafts`, all of one map, add nothing: whatever fetches the check
/// from there gets Link to where he takes it anyway, by the map's links and
/// `links`, or by a draft left. The farthest go first, and none of `kept`
/// goes. One whose rule doesn't read covers nothing, and nothing covers it.
pub fn fetches_covered(
    book: &Book,
    links: &[DraftLink],
    drafts: &[DraftCheck],
    kept: &[bool],
) -> Result<Vec<bool>> {
    let Some(first) = drafts.first() else {
        return Ok(vec![]);
    };
    let node = &room_at(book, first.leaf)?.node;
    let rules: Vec<Option<Expr>> = links.iter().map(|d| parse(d.needs).ok()).collect();
    let mut all = edges(book, node);
    for (d, needs) in links.iter().zip(&rules) {
        let Some(needs) = needs else { continue };
        all.push(Edge {
            from: (room_at(book, d.at.leaf)?.file.room, d.at.from),
            to: (d.at.to, d.at.to_part),
            needs,
        });
    }
    let all: Vec<&Edge> = all.iter().collect();
    // What each check's copies ask now, its kind's need where they don't say.
    let mut kinds = BTreeMap::new();
    for d in drafts {
        kinds.insert(d.hash, parse(d.kind)?);
    }
    let asks: Vec<Option<Expr>> = drafts.iter().map(|d| parse(d.needs).ok()).collect();
    let new = (drafts.iter().zip(&asks))
        .map(|(d, needs)| {
            let at = (room_at(book, d.leaf)?.file.room, d.part);
            Ok(needs.as_ref().map(|needs| Taken { at, needs }))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut order: Vec<usize> = (0..drafts.len()).filter(|i| !kept[*i]).collect();
    order.sort_by(|&a, &b| drafts[b].far.total_cmp(&drafts[a].far));
    let mut out = vec![false; drafts.len()];
    for i in order {
        let Some(draft) = &new[i] else { continue };
        let hash = drafts[i].hash;
        let rest = (new.iter().enumerate())
            .filter(|(j, _)| *j != i && !out[*j] && drafts[*j].hash == hash)
            .filter_map(|(_, t)| t.as_ref());
        let there = copies(book, hash).filter(|(r, _)| r.node == *node);
        let others: Vec<Taken> = there
            .map(|(r, c)| Taken {
                at: (r.file.room, part_of(c.part)),
                needs: if c.own() { &c.expr } else { &kinds[&hash] },
            })
            .chain(rest.map(|t| Taken {
                at: t.at,
                needs: t.needs,
            }))
            .collect();
        out[i] = weapons(book, draft.needs).iter().all(|held| {
            (others.iter())
                .any(|t| met(book, t.needs, held) && gets(book, &all, draft.at, t.at, held))
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::tests::{deku, relinked};
    use super::super::{LinkAt, LinkEdit, Rule, add_zone, clear, clears, set_check};
    use super::*;
    use crate::rules::data;
    use crate::rules::rooms::edit::room_at;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{Point, Via};

    const WHY: &str = "Drafted: 14.7 m from his hand";

    /// The Deku Tree's lobby with a ledge and a shelf of its own, and a check
    /// of it that takes its kind's need, put on the shelf.
    struct Lobby {
        dir: scratch::Scratch,
        leaf: String,
        ledge: Key,
        shelf: Key,
        hash: u64,
    }

    impl Lobby {
        fn of(tag: &str) -> Self {
            let dir = deku_scratch(tag, &[Area::DekuTree]);
            let book = Book::load_from(&dir).unwrap();
            let leaf = deku(&book, 0);
            let zone = |name, x| add_zone(&dir, &leaf, name, Point([x, 0.0, 1.0])).unwrap();
            let (ledge, shelf) = (zone("Fake Ledge", 1.0), zone("Fake Shelf", 2.0));
            let room = room_at(&book, &leaf).unwrap();
            let c = (room.file.check.iter())
                .find(|c| !c.own() && copies(&book, c.hash).count() == 1)
                .expect("a check of its kind's need");
            let from = part_of(c.part);
            set_check(&dir, &leaf, c.hash, from, &Rule::Kind, shelf).unwrap();
            let hash = c.hash;
            Self {
                dir,
                leaf,
                ledge,
                shelf,
                hash,
            }
        }

        fn book(&self) -> Book {
            Book::load_from(&self.dir).unwrap()
        }

        fn draft(&self, part: Key, needs: &'static str, far: f32) -> DraftCheck<'_> {
            DraftCheck {
                leaf: &self.leaf,
                part,
                hash: self.hash,
                needs,
                why: WHY,
                kind: "always",
                far,
            }
        }

        fn save(&self, drafts: &[DraftCheck]) {
            relinked(&self.dir, LinkEdit::Draft(&[], drafts));
        }

        /// Its copies: the part, the rule, whether it's fetched and a guess.
        fn copies(&self, book: &Book) -> Vec<(Key, String, bool, bool)> {
            copies(book, self.hash)
                .map(|(_, c)| (part_of(c.part), c.needs.clone(), c.fetched, c.guess))
                .collect()
        }
    }

    /// A draft saves as a guess in the zone he stands in, and the check's own
    /// copy says its kind's need. Dropped again, the files are as they were.
    #[test]
    fn a_fetched_copy_is_a_guess_and_drops_without_a_trace() {
        needs_names!();
        let at = Lobby::of("draw-fetched");
        let before = data::read(&at.dir).unwrap();
        let was = at.copies(&at.book());
        at.save(&[at.draft(at.ledge, "longshot", 14.7)]);
        let own = (at.shelf, "always".to_owned(), false, was[0].3);
        let far = (at.ledge, "longshot".to_owned(), true, true);
        assert_eq!(at.copies(&at.book()), [own.clone(), far.clone()]);
        // One there already stays as it is.
        at.save(&[at.draft(at.ledge, "fetch", 3.0)]);
        assert_eq!(at.copies(&at.book()), [own, far]);
        // Its own can't go back to saying nothing beside it.
        let kind = set_check(&at.dir, &at.leaf, at.hash, at.shelf, &Rule::Kind, at.shelf);
        assert!(kind.unwrap_err().to_string().contains("fetched"));
        drop_fetched(&at.dir, &at.leaf, at.hash, at.ledge).unwrap();
        assert_eq!(at.copies(&at.book()), was);
        assert!(data::read(&at.dir).unwrap() == before);
        assert!(drop_fetched(&at.dir, &at.leaf, at.hash, at.shelf).is_err());
    }

    /// A rule changed on one copy leaves the one it's fetched from alone, and
    /// a clear takes that one with its zone.
    #[test]
    fn a_fetched_copy_keeps_its_rule_and_goes_with_its_zone() {
        needs_names!();
        let at = Lobby::of("draw-fetched-clear");
        at.save(&[at.draft(at.ledge, "longshot", 14.7)]);
        let own = |needs: &str| Rule::Own {
            needs: needs.into(),
            why: "Fake".into(),
        };
        set_check(
            &at.dir,
            &at.leaf,
            at.hash,
            at.shelf,
            &own("longshot"),
            at.shelf,
        )
        .unwrap();
        set_check(&at.dir, &at.leaf, at.hash, at.shelf, &own("bow"), at.shelf).unwrap();
        let rules: Vec<String> = at.copies(&at.book()).into_iter().map(|c| c.1).collect();
        assert_eq!(rules, ["bow", "longshot"]);
        let (files, book) = load(&at.dir).unwrap();
        let node = room_at(&book, &at.leaf).unwrap().node.clone();
        assert_eq!(clears(&book, &node).unwrap().fetched, 1);
        // The small-key counts name the zones there were.
        let after: Vec<_> = (clear(files, &book, &node).unwrap().into_iter())
            .filter(|(p, _)| !crate::rules::rooms::tree::is_derived_keys(p))
            .collect();
        let after = Book::from_tree(&data::pairs(&after)).unwrap();
        let left = at.copies(&after);
        assert_eq!(left.len(), 1);
        assert_eq!((left[0].0, left[0].1.as_str()), (MAIN, "bow"));
    }

    /// A draft goes where the weapon gets him to the check anyway, or to a
    /// nearer spot that fetches it.
    #[test]
    fn a_fetch_he_has_no_need_of_is_covered() {
        needs_names!();
        let at = Lobby::of("draw-fetched-covered");
        let book = at.book();
        let link = |from, to_part, needs| DraftLink {
            at: LinkAt {
                leaf: &at.leaf,
                from,
                to: 0,
                to_part,
                via: Via::Walk,
            },
            needs,
            why: "Fake way",
            ends: [[0.0, 0.0], [1.0, 0.0]],
        };
        let of = |links: &[DraftLink], drafts: &[DraftCheck], kept: &[bool]| {
            fetches_covered(&book, links, drafts, kept).unwrap()
        };
        let far = at.draft(at.ledge, "longshot", 14.7);
        assert_eq!(of(&[], &[far], &[false]), [false]);
        let to = |needs| [link(at.ledge, at.shelf, needs)];
        assert_eq!(of(&to("hover-boots"), &[far], &[false]), [false]);
        assert_eq!(of(&to("always"), &[far], &[false]), [true]);
        assert_eq!(of(&to("always"), &[far], &[true]), [false]);
        // The Longshot does what the Hookshot does, the Boomerang doesn't.
        assert_eq!(of(&to("hookshot"), &[far], &[false]), [true]);
        let near = at.draft(at.ledge, "fetch", 4.5);
        assert_eq!(of(&to("hookshot"), &[near], &[false]), [false]);
        // The farther of two zones he walks between goes.
        let between = [
            link(MAIN, at.ledge, "always"),
            link(at.ledge, MAIN, "always"),
        ];
        let two = [at.draft(MAIN, "longshot", 16.0), near];
        assert_eq!(of(&between, &two, &[false; 2]), [true, false]);
        // One whose rule doesn't read is left alone.
        assert_eq!(
            of(&to("always"), &[at.draft(at.ledge, "and", 9.0)], &[false]),
            [false]
        );
    }
}
