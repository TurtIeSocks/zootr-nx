//! Which drafts the rest of a map's links cover: whatever lets Link through
//! one gets him from its one end to the other without it.

use std::collections::BTreeSet;

use anyhow::Result;

use super::{DraftLink, room_at};
use crate::rules::rooms::{Key, Link, Via};
use crate::rules::{ALWAYS, Book, Expr, NEVER, parse};

/// A zone: its room and its part.
pub type Zone = (u32, Key);

/// A way from a zone to another, and what it asks.
struct Edge<'a> {
    from: Zone,
    to: Zone,
    needs: &'a Expr,
}

/// Each way `rule` can be met: the words it takes.
fn ways(rule: &Expr) -> Vec<BTreeSet<&str>> {
    match rule {
        Expr::Word(w) => vec![BTreeSet::from([w.as_str()])],
        Expr::Any(any) => any.iter().flat_map(ways).collect(),
        Expr::All(all) => all.iter().fold(vec![BTreeSet::new()], |had, each| {
            let each = ways(each);
            (had.iter())
                .flat_map(|h| each.iter().map(move |e| h | e))
                .collect()
        }),
    }
}

/// Whether `held` meets `rule`: a word itself, or what the word stands for.
fn met(book: &Book, rule: &Expr, held: &BTreeSet<&str>) -> bool {
    match rule {
        Expr::Any(any) => any.iter().any(|e| met(book, e, held)),
        Expr::All(all) => all.iter().all(|e| met(book, e, held)),
        Expr::Word(w) => {
            w == ALWAYS
                || held.contains(w.as_str())
                || (book.abilities.get(w)).is_some_and(|stands| met(book, stands, held))
        }
    }
}

/// Whether `held` gets Link from `from` to `to` over `edges`.
fn gets(book: &Book, edges: &[&Edge], from: Zone, to: Zone, held: &BTreeSet<&str>) -> bool {
    let open: Vec<_> = (edges.iter())
        .filter(|e| met(book, e.needs, held))
        .collect();
    let (mut seen, mut next) = (BTreeSet::from([from]), vec![from]);
    while let Some(at) = next.pop() {
        for e in open.iter().filter(|e| e.from == at) {
            if seen.insert(e.to) {
                next.push(e.to);
            }
        }
    }
    seen.contains(&to)
}

/// The links of `node`'s rooms Link may take.
fn edges<'a>(book: &'a Book, node: &str) -> Vec<Edge<'a>> {
    let on = |l: &&Link| !l.off && l.needs != NEVER;
    (book.rooms.iter())
        .filter(|r| r.node == *node)
        .flat_map(|r| r.file.link.iter().filter(on).map(|l| (r.file.room, l)))
        .map(|(room, l)| Edge {
            from: (room, l.from),
            to: (l.to, l.to_part),
            needs: &l.expr,
        })
        .collect()
}

/// Whether `node`'s links get Link from zone `from` to `to` with nothing but
/// what `word` names.
pub fn leads(book: &Book, node: &str, from: Zone, to: Zone, word: &str) -> bool {
    let edges = edges(book, node);
    gets(
        book,
        &edges.iter().collect::<Vec<_>>(),
        from,
        to,
        &BTreeSet::from([word]),
    )
}

/// How late a way is taken, so how soon it's left out.
fn rank(via: Via) -> u8 {
    match via {
        Via::Walk | Via::Step | Via::Door | Via::Crawl => 0,
        Via::Climb | Via::Swim | Via::Dive | Via::Sink => 1,
        Via::Drop | Via::Fall => 2,
        Via::Jump => 3,
        _ => 4,
    }
}

/// Which of `drafts`, all of one map, its links and the drafts left cover:
/// the hardest and the longest go first, and none of `kept` goes. A way and
/// the same way back go or stay as one, or walks round three zones would be
/// left as a ring of one-way ones. One whose rule doesn't read covers nothing,
/// and nothing covers it.
pub fn covered(book: &Book, drafts: &[DraftLink], kept: &[bool]) -> Result<Vec<bool>> {
    let Some(first) = drafts.first() else {
        return Ok(vec![]);
    };
    let node = &room_at(book, first.at.leaf)?.node;
    let there = edges(book, node);
    let rules: Vec<Option<Expr>> = drafts.iter().map(|d| parse(d.needs).ok()).collect();
    let new = (drafts.iter().zip(&rules))
        .map(|(d, rule)| {
            let room = room_at(book, d.at.leaf)?.file.room;
            Ok(rule.as_ref().map(|needs| Edge {
                from: (room, d.at.from),
                to: (d.at.to, d.at.to_part),
                needs,
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    let long = |i: usize| {
        let [a, b] = drafts[i].ends;
        (a[0] - b[0]).hypot(a[1] - b[1])
    };
    let asks = |i: usize| drafts[i].needs.trim() != ALWAYS;
    let hard = |i: usize| (asks(i), rank(drafts[i].at.via));
    let mut order: Vec<usize> = (0..drafts.len()).filter(|i| !kept[*i]).collect();
    order.sort_by(|&a, &b| {
        let harder = hard(b).cmp(&hard(a));
        harder.then(long(b).total_cmp(&long(a)))
    });
    let back = |i: usize, j: usize| match (&new[i], &new[j]) {
        (Some(a), Some(b)) => {
            (a.from, a.to, a.needs) == (b.to, b.from, b.needs)
                && drafts[i].at.via == drafts[j].at.via
        }
        _ => false,
    };
    let mut out = vec![false; drafts.len()];
    let mut asked = kept.to_vec();
    for i in order {
        if asked[i] || new[i].is_none() {
            continue;
        }
        let both: Vec<usize> = (0..drafts.len())
            .filter(|&j| j == i || back(i, j))
            .collect();
        both.iter().for_each(|&j| asked[j] = true);
        let left = (new.iter().enumerate()).filter(|(j, _)| !both.contains(j) && !out[*j]);
        let edges: Vec<&Edge> = (there.iter())
            .chain(left.filter_map(|(_, e)| e.as_ref()))
            .collect();
        let goes = !both.iter().any(|&j| kept[j])
            && (both.iter().filter_map(|&j| new[j].as_ref()))
                .all(|e| (ways(e.needs).iter()).all(|held| gets(book, &edges, e.from, e.to, held)));
        both.iter().for_each(|&j| out[j] = goes);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::tests::{deku, relinked};
    use super::super::{LinkEdit, add_zone};
    use super::*;
    use crate::rules::rooms::edit::LinkAt;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{MAIN, Point};

    /// A draft goes while the rest get Link there for no more, and comes back
    /// once one it leaned on asks more or is dropped.
    #[test]
    fn a_draft_the_rest_cover_goes_and_comes_back() {
        needs_names!();
        let dir = deku_scratch("draw-covered", &[Area::DekuTree]);
        let lobby = deku(&Book::load_from(&dir).unwrap(), 0);
        let zone = |name, x| add_zone(&dir, &lobby, name, Point([x, 0.0, 1.0])).unwrap();
        let (b, c) = (zone("Fake Ledge", 1.0), zone("Fake Shelf", 2.0));
        let at = |from, to_part, via| LinkAt {
            leaf: &lobby,
            from,
            to: 0,
            to_part,
            via,
        };
        let draft = |at, needs| DraftLink {
            at,
            needs,
            why: "Fake gap",
            ends: [[0.0, 0.0], [1.0, 0.0]],
        };
        let of = |drafts: &[DraftLink], kept: &[bool]| {
            covered(&Book::load_from(&dir).unwrap(), drafts, kept).unwrap()
        };
        let through = |first, last, straight| {
            [
                draft(at(MAIN, b, Via::Walk), first),
                draft(at(b, c, Via::Walk), last),
                draft(at(MAIN, c, Via::Jump), straight),
            ]
        };
        let none = [false; 3];
        let gone = [false, false, true];
        assert_eq!(of(&through("always", "always", "hover-jump"), &none), gone);
        // The boots do for a jump, not a jump for the boots.
        let boots = through("hover-jump", "always", "hover-boots");
        assert_eq!(of(&boots, &none), gone);
        let jump = through("hover-boots", "always", "hover-jump");
        assert_eq!(of(&jump, &none), none);
        // Each way its rule is met has to get there.
        let either = through("swim", "always", "swim or hover-jump");
        assert_eq!(of(&either, &none), none);
        // One she changed stays, and one that doesn't read covers nothing.
        let walks = through("always", "always", "hover-jump");
        assert_eq!(of(&walks, &[false, false, true]), none);
        assert_eq!(of(&through("always", "and", "hover-jump"), &none), none);
        assert_eq!(of(&walks[1..], &none[1..]), none[1..]);
        // Walks both ways round three zones: one goes, there and back.
        let round = [(MAIN, b), (b, c), (c, MAIN)]
            .map(|(p, q)| [(p, q), (q, p)])
            .concat();
        let round: Vec<_> = (round.into_iter())
            .map(|(p, q)| draft(at(p, q, Via::Walk), "always"))
            .collect();
        let left = of(&round, &[false; 6]);
        assert_eq!(left.iter().filter(|gone| **gone).count(), 2);
        assert!(left.chunks(2).all(|way| way[0] == way[1]));
        // The map's own links count.
        relinked(&dir, LinkEdit::Draft(&walks[..1]));
        assert_eq!(of(&walks[1..], &none[1..]), gone[1..]);
    }
}
