//! Links drafted between a map's zones, saved together: each is a guess
//! until it's reviewed, and none takes the place of one there already.

use anyhow::Result;

use super::{Edits, LinkAt, Room, add_link, its_way, place};
use crate::rules::Book;
use crate::rules::rooms::{Ends, Link};

/// What a draft's note opens with.
pub const DRAFTED: &str = "Drafted: ";

/// A drafted link. It's one way, and of its own map's age alone: Link's
/// jumps differ with his age, so the other age's map has drafts of its own.
pub struct DraftLink<'a> {
    pub at: LinkAt<'a>,
    pub needs: &'a str,
    pub why: &'a str,
    /// Where its arrow is on the map.
    pub ends: Ends,
}

/// Whether link `l` is a draft no one has reviewed.
pub fn unread(l: &Link) -> bool {
    l.guess && l.ends.is_some() && l.why.starts_with(DRAFTED)
}

/// Whether `room` has a link from one end of `at` to the other already, by
/// any way.
pub fn linked(room: &Room, at: &LinkAt) -> bool {
    (room.file.link.iter()).any(|l| (l.from, l.to, l.to_part) == (at.from, at.to, at.to_part))
}

/// Adds each of `drafts` its ends have no link for, as a guess.
pub(super) fn draft_links(book: &Book, drafts: &[DraftLink]) -> Result<Edits> {
    let mut edits = Edits::default();
    for d in drafts {
        let at = its_way(book, &d.at, d.needs)?;
        if linked(super::drawn(book, at.leaf)?, &at) {
            continue;
        }
        let mut link = add_link(book, &at, d.needs, d.why, false)?;
        for (.., lines) in &mut link.new {
            lines.extend([place::line(d.ends), "guess = true".into()]);
        }
        edits.extend(link);
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::tests::{deku, relinked};
    use super::super::{Entry, LinkEdit, add_zone, review};
    use super::*;
    use crate::rules::rooms::edit::room_at;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{Key, MAIN, Point, Via};

    const ENDS: Ends = [[1.0, 2.0], [3.0, 4.0]];

    /// Drafts save as guesses with their arrows, one there already stays as
    /// it is, and a review takes the mark off.
    #[test]
    fn drafts_are_guesses_and_leave_a_link_alone() {
        needs_names!();
        let dir = deku_scratch("draw-drafts", &[Area::DekuTree]);
        let lobby = deku(&Book::load_from(&dir).unwrap(), 0);
        let zone = add_zone(&dir, &lobby, "Fake Ledge", Point([1.0, 0.0, 1.0])).unwrap();
        let at = |from: Key, to_part: Key| LinkAt {
            leaf: &lobby,
            from,
            to: 0,
            to_part,
            via: Via::Walk,
        };
        let draft = |at, needs| DraftLink {
            at,
            needs,
            why: "Fake gap",
            ends: ENDS,
        };
        let links = || {
            let book = Book::load_from(&dir).unwrap();
            let links = &room_at(&book, &lobby).unwrap().file.link;
            (links.iter())
                .filter(|l| [l.from, l.to_part].contains(&zone))
                .map(|l| (l.from, l.via, l.needs.clone(), l.guess, l.ends))
                .collect::<Vec<_>>()
        };
        relinked(
            &dir,
            LinkEdit::Draft(
                &[
                    draft(at(MAIN, zone), "always"),
                    draft(at(zone, MAIN), "swim"),
                ],
                &[],
            ),
        );
        let had = [
            (MAIN, Via::Walk, "always".to_owned(), true, Some(ENDS)),
            (zone, Via::Swim, "swim".to_owned(), true, Some(ENDS)),
        ];
        assert_eq!(links(), had);
        // By another way, but the two are linked.
        relinked(&dir, LinkEdit::Draft(&[draft(at(MAIN, zone), "swim")], &[]));
        assert_eq!(links(), had);
        review(&dir, &Entry::Link(at(MAIN, zone))).unwrap();
        assert!(!links()[0].3);
    }
}
