//! A map as a flag redraws it: the Bottom of the Well, its water sunk
//! once Zelda's Lullaby is played on its mark.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use super::needs::{covers, lean};
use super::{Needs, ZoneLink};
use crate::nav::kinds;
use crate::nav::water::{self, Water};
use crate::warp::{Placement, moved_in};

/// What a link only a state makes carries for the state's need, before
/// the flag's name, until [`settled`] knows the way to its marks.
const STATE: &str = "state:";

/// A map with one of its flags set, which a song sets.
pub(super) struct State {
    flag: String,
    /// The map's waters with the flag set.
    pub waters: Vec<Water>,
    song: &'static str,
    /// Where each mark that plays the song's event stands.
    marks: Vec<[f32; 3]>,
}

impl State {
    /// The word its own links carry until [`settled`].
    pub fn held(&self) -> String {
        format!("{STATE}{}", self.flag)
    }
}

/// `map`'s states: one for each flag that shows, hides or moves a water
/// of `placed`, and that only one song sets, played on a mark of the map.
/// The flag map is built only for a map with such a flag.
pub(super) fn states(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    placed: &[Placement],
) -> Result<Vec<State>> {
    let moved = moved_in(romfs, map)?;
    let waters = || placed.iter().filter(|p| kinds::water(&p.name));
    let shown = waters().filter_map(|p| Some(p.presence.as_ref()?.flag.as_str()));
    let sunk = waters().filter_map(|p| Some(moved.get(&p.hash?)?.flag.as_str()));
    let flags: BTreeSet<&str> = shown.chain(sunk).collect();
    if flags.is_empty() {
        return Ok(vec![]);
    }
    let flagmap = crate::flagmap::Graph::build(romfs)?;
    let mut out = vec![];
    for flag in flags {
        let played = flagmap.played_through(flag);
        let songs: BTreeSet<Option<&str>> = played.values().copied().collect();
        let (Some(&Some(song)), 1) = (songs.first(), songs.len()) else {
            continue;
        };
        let marks: Vec<[f32; 3]> = (placed.iter())
            .filter(|p| p.hash.is_some_and(|h| played.contains_key(&h)))
            .map(|p| p.pose.at)
            .collect();
        if marks.is_empty() {
            continue;
        }
        let set = |f: &str| f == flag;
        let sink = |w: Water| match w.hash.and_then(|h| moved.get(&h)) {
            Some(m) if set(&m.flag) => w.moved(m.by),
            _ => w,
        };
        let waters = water::waters(romfs, game, placed, set)?;
        out.push(State {
            flag: flag.to_owned(),
            waters: waters.into_iter().map(sink).collect(),
            song,
            marks,
        });
    }
    Ok(out)
}

/// Whether `l` is a link only a state makes, its word not yet settled.
pub(super) fn held(l: &ZoneLink) -> bool {
    l.needs.iter().any(|n| n.starts_with(STATE))
}

/// The most words a way to a mark is followed with.
const WORDS: usize = 3;

/// What each way from a zone of `starts` to one of `to` takes over
/// `links`: every set of words that gets there, of [`WORDS`] at most,
/// less those holding all of another's.
fn ways(links: &[ZoneLink], starts: &[usize], to: &[usize]) -> Vec<Needs> {
    let zones = links.iter().flat_map(|l| [l.from, l.to]);
    let count = (zones.chain(starts.iter().chain(to).copied()).max()).map_or(0, |z| z + 1);
    let mut out = vec![vec![]; count];
    for l in links {
        out[l.from].push(l);
    }
    // The fewer words win: a set is kept only while it covers no other.
    let add = |sets: &mut Vec<Needs>, new: Needs| {
        let fresh = !sets.iter().any(|s| covers(&new, s));
        if fresh {
            sets.retain(|s| !covers(s, &new));
            sets.push(new);
        }
        fresh
    };
    let mut at: Vec<Vec<Needs>> = vec![vec![]; count];
    for &s in starts {
        at[s] = vec![Needs::new()];
    }
    let mut todo = starts.to_vec();
    while let Some(z) = todo.pop() {
        for l in &out[z] {
            for held in at[z].clone() {
                let next = lean(held.union(&l.needs).cloned().collect());
                if next.len() <= WORDS && add(&mut at[l.to], next) {
                    todo.push(l.to);
                }
            }
        }
    }
    let mut found = vec![];
    for way in to.iter().flat_map(|&m| at[m].clone()) {
        add(&mut found, way);
    }
    found.sort();
    found
}

/// `links` with each state's held word settled, and each state's flag
/// with what setting it takes: its song, and what a way to one of its
/// marks takes from where Link arrives (`starts`), over the links no
/// state makes. He plays the song at the mark before anything of the
/// state is his: the Well's water sinks only once he's swum or jumped
/// to its mark. A link is copied for each way there, less a copy a link
/// no state makes already does for fewer words. A state with no way to
/// a mark loses its links.
pub(super) fn settled(
    links: Vec<ZoneLink>,
    states: &[State],
    starts: &[usize],
    zone: impl Fn([f32; 3]) -> Option<usize>,
) -> (Vec<ZoneLink>, Vec<(String, Vec<Needs>)>) {
    let base: Vec<ZoneLink> = links.iter().filter(|l| !held(l)).cloned().collect();
    let done = |l: &ZoneLink| {
        let same = base.iter().filter(|b| (b.from, b.to) == (l.from, l.to));
        same.clone().any(|b| covers(&l.needs, &b.needs))
    };
    let mut links = links;
    let mut set = vec![];
    for s in states {
        let marks: Vec<usize> = s.marks.iter().filter_map(|&m| zone(m)).collect();
        let word = s.held();
        let takes: Vec<Needs> = (ways(&base, starts, &marks).into_iter())
            .map(|way| way.into_iter().chain([s.song.to_owned()]).collect())
            .collect();
        links = (links.into_iter())
            .flat_map(|mut l| {
                if !l.needs.remove(&word) {
                    return vec![l];
                }
                let with = |take: &Needs| ZoneLink {
                    needs: lean(l.needs.union(take).cloned().collect()),
                    ..l.clone()
                };
                takes.iter().map(with).filter(|l| !done(l)).collect()
            })
            .collect();
        set.push((s.flag.clone(), takes));
    }
    (links, set)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::rules::rooms::Via;

    fn link(from: usize, to: usize, needs: &[&str]) -> ZoneLink {
        ZoneLink {
            from,
            to,
            via: Via::Walk,
            leave: [0.0; 3],
            land: [0.0; 3],
            by: None,
            needs: needs.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn words(needs: &[&str]) -> Needs {
        needs.iter().map(|s| (*s).to_owned()).collect()
    }

    /// A mark over a moat (1) is swum to off the bank (0), or jumped to
    /// by its far side (2): a state's links are his by either, and by no
    /// way asking more than one of them.
    #[test]
    fn a_states_link_is_copied_for_each_way_to_its_mark() {
        let state = State {
            flag: "FakeFlag".to_owned(),
            waters: vec![],
            song: "song",
            marks: vec![[1.0, 0.0, 0.0]],
        };
        let links = vec![
            link(0, 1, &["swim"]),
            link(0, 2, &[]),
            link(2, 1, &["jump"]),
            link(0, 1, &["jump", "swim"]),
            link(1, 3, &[&state.held()]),
        ];
        let zone = |at: [f32; 3]| Some(at[0] as usize);
        let (links, set) = settled(links, &[state], &[0], zone);
        let takes = vec![words(&["jump", "song"]), words(&["song", "swim"])];
        assert_eq!(set, vec![("FakeFlag".to_owned(), takes.clone())]);
        let made: Vec<Needs> = (links.iter().filter(|l| l.to == 3))
            .map(|l| l.needs.clone())
            .collect();
        assert_eq!(made, takes);
    }

    /// A state no way reaches the mark of opens nothing.
    #[test]
    fn a_state_with_no_way_to_its_mark_loses_its_links() {
        let state = State {
            flag: "FakeFlag".to_owned(),
            waters: vec![],
            song: "song",
            marks: vec![[2.0, 0.0, 0.0]],
        };
        let links = vec![link(0, 1, &[]), link(1, 3, &[&state.held()])];
        let (links, _) = settled(links, &[state], &[0], |at| Some(at[0] as usize));
        assert_eq!(links.len(), 1);
    }

    /// The Well's water sinks on Zelda's Lullaby, played at the mark on
    /// its north ledge: the crawl hole in the north corridor's bed lies
    /// under water until then, so the way through it to the Skulltula's
    /// room takes the song, and the way back out nothing. So does the
    /// crawl hole in the moat's wall, and the ledge it comes out on in
    /// the chest's pocket.
    #[test]
    fn the_wells_crawls_wait_on_its_lullaby() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::BOTTOM_OF_THE_WELL.get();
        let parts = super::super::parts(&romfs, game, map, Some(true)).unwrap();
        let part = |at| parts.at(at).expect("floor there");
        let (water, room) = (part([-1.0, 99.0, -58.0]), part([0.0, 98.8, -66.0]));
        let need = |a, b| parts.path_need(a, b);
        assert_eq!(need(water, room).as_deref(), Some("zeldas-lullaby"));
        assert_eq!(need(room, water).as_deref(), Some("always"));
        let [(_, takes)] = &parts.states[..] else {
            panic!("one state: {:?}", parts.states);
        };
        // The mark is reached through the moat, afloat or on its bed in
        // the Iron Boots, or over the gaps round the centre.
        assert!(takes.iter().all(|t| t.contains("zeldas-lullaby")));
        assert!(takes.iter().any(|t| t.contains("dive")));
        assert!(takes.iter().any(|t| t.contains("hover-jump")));
        // The pocket's ledge is floor only the sunk water leaves dry: a
        // zone of its own, with no way onto it before the song.
        let bank = part([-2.0, 100.0, 14.0]);
        let lands = |l: &&ZoneLink| (l.land[0] + 5.3).hypot(l.land[2] + 3.5) < 1.0;
        let crawls = || parts.links.iter().filter(|l| l.via == Via::Crawl);
        let ledge = crawls().find(lands).expect("a crawl into the pocket").to;
        let pocket = parts.part[ledge];
        let onto =
            || (parts.links.iter()).filter(|l| l.to == ledge && parts.part[l.from] != pocket);
        assert!(onto().all(|l| l.needs.contains("zeldas-lullaby")));
        assert_eq!(need(pocket, bank).as_deref(), Some("always"));
        // A climb block sunk in the rock under the scrub's nook rises
        // under its wall, from the moat's bed as from its top: the fake
        // wall stays the nook's only way in, whatever the water does.
        let nook = parts.zone([-33.0, 101.0, 1.0]).expect("the scrub's nook");
        let climbed = |l: &&ZoneLink| l.via == Via::Climb && l.to == nook;
        assert_eq!(parts.links.iter().filter(climbed).count(), 0);
        assert_eq!(need(bank, parts.part[nook]).as_deref(), Some("lens"));
    }
}
