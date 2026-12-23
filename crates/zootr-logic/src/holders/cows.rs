//! The cows the game places, as checks: 8 of them, each once per era's file,
//! so 14 placements. The 5 plain cows share one pack and one song event. The
//! 3 named ones have their own. What a seed writes at them is `cows`.

use std::collections::HashMap;

use anyhow::{Context, Result};
use oot_api::Check;
use ounce_formats::vec3::flat;
use ounce_romfs::{ActorPack, Romfs};

use crate::actors::event_of;
use crate::checks::{
    self, GYAML, ItemCheck, actors, area_of, bancs, hash_of, is_child, str_field, vec3,
};
use crate::flows;
use crate::known::{ActorName, FlowName, ItemName, actor, item};
use crate::per_dump::PerDump;
use crate::world::{Presence, presence_of};

/// Every cow actor's name starts with this, the plain one's whole name.
pub const PLAIN: &ActorName = actor::ANIMAL_COW;
/// The flow every cow's milk runs through.
pub const FLOW: &FlowName = actor::ANIMAL_COW.flow();
/// How far apart, measured flat, two files may place the same cow.
const NEAR: f32 = 1.0;
/// What a cow brings to the pool: its milk, which goes in a chest as a new
/// bottle.
pub const VANILLA: &ItemName = item::BOTTLE_MILK;
pub const HOLDER: &str = "Cow";
/// The song a cow wants played to it.
pub const MELODY: &ItemName = item::MELODY_EPONA_SONG;
/// Names for the cows that share an area with another, or stand somewhere
/// worth naming, by check hash. Any other cow is plain `HOLDER`, its area
/// enough to tell it apart.
const NAMES: [(Check, &str); 5] = [
    (Check::DMTCowGrottoCow, "Grotto Cow"),
    (Check::HFCowGrottoCow, "Grotto Cow"),
    (Check::LLRStablesLeftCow, "Lon Lon Ranch Cow 1"),
    (Check::LLRStablesRightCow, "Lon Lon Ranch Cow 2"),
    (Check::KFLinksHouseCow, "Link's House Cow"),
];
/// Each cow's check hash, in their order, so a cow's Bool is known from its
/// hash alone. A test holds it to [`find`].
const CHECKS: [Check; 8] = [
    Check::LLRStablesLeftCow,
    Check::KakImpasHouseCow,
    Check::HFCowGrottoCow,
    Check::LLRStablesRightCow,
    Check::DMTCowGrottoCow,
    Check::GVCow,
    Check::KFLinksHouseCow,
    Check::GFCow,
];

/// One placement of a cow, in one file.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub actor: String,
    /// The Banc file, like `Banc/<area>/<map>_Child_Dynamic.bcett.byml.zs`.
    pub file: String,
    pub hash: u64,
    pub pos: [f32; 3],
    /// Its own gate, which its gold copy and its twin both keep.
    pub presence: Option<Presence>,
}

/// One cow, with every placement of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cow {
    /// Its place among the cows, in the order of their check hashes.
    pub index: usize,
    /// By hash.
    pub placements: Vec<Placement>,
    /// The `EventSetting` row Epona's Song runs at it, once written.
    pub event: String,
}

impl Cow {
    /// The check's hash: its lowest child-file placement hash, else its
    /// lowest.
    pub fn hash(&self) -> u64 {
        self.check().hash
    }

    /// The placement whose hash is the check's.
    pub fn check(&self) -> &Placement {
        let all = self.placements.iter();
        (all.clone()
            .filter(|p| is_child(&p.file))
            .min_by_key(|p| p.hash))
        .or_else(|| all.min_by_key(|p| p.hash))
        .expect("a cow has a placement")
    }

    pub fn actor(&self) -> &str {
        &self.placements[0].actor
    }

    /// Its Banc folder.
    pub fn area(&self) -> &str {
        area_of(&self.placements[0].file)
    }

    /// Whether it's one of the cows sharing the plain pack.
    pub fn plain(&self) -> bool {
        self.actor() == PLAIN
    }

    /// The GameData Bool set once it's given its item.
    pub fn flag(&self) -> String {
        flag_name(self.index)
    }

    /// The clone pack a plain cow is swapped to.
    pub fn clone_name(&self) -> String {
        format!("{PLAIN}_Rando_{:02}", self.index)
    }

    /// The actor it stands as once it has given: its clone, or a named
    /// cow's own.
    pub fn plain_look(&self) -> String {
        match self.plain() {
            true => self.clone_name(),
            false => self.actor().to_owned(),
        }
    }

    /// The `EventSetting` row Epona's Song runs at its gold copy.
    pub fn gold_event(&self) -> String {
        format!("GiveMilk_Gold_{:02}", self.index)
    }

    pub fn holder(&self) -> String {
        let named = NAMES.iter().find(|(hash, _)| *hash == self.hash());
        named.map_or(HOLDER, |(_, name)| name).to_owned()
    }
}

fn flag_name(index: usize) -> String {
    format!("Rando_Cow_{index:02}")
}

/// The Bool set once the cow whose check is `hash` gives its item.
pub fn flag_at(hash: u64) -> Option<String> {
    CHECKS.iter().position(|&h| h == hash).map(flag_name)
}

/// Placements of one actor in one area within `NEAR` of each other are one
/// cow. Numbers the cows in the order of their check hashes.
fn group(placed: Vec<Placement>) -> Vec<Cow> {
    let mut groups: Vec<Vec<Placement>> = Vec::new();
    for p in placed {
        let same = |g: &&mut Vec<Placement>| {
            g[0].actor == p.actor
                && area_of(&g[0].file) == area_of(&p.file)
                && flat(g[0].pos, p.pos) <= NEAR
        };
        match groups.iter_mut().find(same) {
            Some(g) if g.iter().any(|q| q.hash == p.hash) => {}
            Some(g) => g.push(p),
            None => groups.push(vec![p]),
        }
    }
    let mut cows: Vec<Cow> = groups
        .into_iter()
        .map(|mut placements| {
            placements.sort_by_key(|p| p.hash);
            Cow {
                index: 0,
                placements,
                event: String::new(),
            }
        })
        .collect();
    cows.sort_by_key(Cow::hash);
    for (i, cow) in cows.iter_mut().enumerate() {
        cow.index = i;
    }
    cows
}

/// Every cow the game places, each with the event its song will run. Kept
/// per dump: finding them reads every map, and the export asks once a seed.
pub fn find(romfs: &Romfs) -> Result<Vec<Cow>> {
    static KEPT: PerDump<Vec<Cow>> = PerDump::new();
    KEPT.get(romfs, || read(romfs))
}

fn read(romfs: &Romfs) -> Result<Vec<Cow>> {
    let mut placed = Vec::new();
    for (file, doc) in bancs(romfs)? {
        let doc = doc?;
        for a in actors(&doc.root)? {
            let Some(actor) = str_field(a, GYAML).filter(|g| g.starts_with(PLAIN.get())) else {
                continue;
            };
            placed.push(Placement {
                actor: actor.to_owned(),
                file: file.clone(),
                hash: hash_of(a).context("a cow without a hash")?,
                pos: vec3(a, "Translate").unwrap_or_default(),
                presence: presence_of(a),
            });
        }
    }
    let mut cows = group(placed);
    let mut events: HashMap<String, String> = HashMap::new();
    for cow in &mut cows {
        cow.event = match cow.plain() {
            true => format!("GiveMilk_Rando_{:02}", cow.index),
            false => match events.get(cow.actor()) {
                Some(event) => event.clone(),
                None => {
                    let event = event_of(&ActorPack::load(romfs, cow.actor())?)?;
                    events.insert(cow.actor().to_owned(), event.clone());
                    event
                }
            },
        };
    }
    Ok(cows)
}

/// Whether `holder` is a cow's: `HOLDER`, last or before a number.
pub fn is_holder(holder: &str) -> bool {
    let name = holder
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end();
    name == HOLDER || name.ends_with(&format!(" {HOLDER}"))
}

pub fn is_cow(check: &ItemCheck) -> bool {
    is_holder(&check.holder)
}

/// One check per cow.
pub fn checks(cows: &[Cow]) -> Vec<ItemCheck> {
    cows.iter()
        .map(|c| checks::event_check(flows::rel(FLOW), c.area(), c.hash(), c.holder(), VANILLA))
        .collect()
}

/// The cow checks a new game deals: all of them with the setting on.
pub fn dealt(romfs: &Romfs, on: bool) -> Result<Vec<ItemCheck>> {
    match on {
        true => Ok(checks(&find(romfs)?)),
        false => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::map;

    fn at(actor: &str, file: &str, hash: u64, pos: [f32; 3]) -> Placement {
        Placement {
            actor: actor.into(),
            file: format!("Banc/{file}.bcett.byml.zs"),
            hash,
            pos,
            presence: None,
        }
    }

    #[test]
    fn the_check_is_the_lowest_child_placement_else_the_lowest() {
        needs_names!();
        let cows = group(vec![
            at(PLAIN, "Kak/FakeKak_Adult_Dynamic", 1, [0.0, 0.0, 0.0]),
            at(PLAIN, "Kak/FakeKak_Child_Dynamic", 9, [0.3, 5.0, 0.3]),
            at(PLAIN, "Kak/FakeKak_Child_Static", 5, [0.0, 0.0, 0.5]),
            at(
                "Animal_Cow_FakeNamed",
                "Fort/FakeFort_Adult_Static",
                7,
                [0.0, 0.0, 0.0],
            ),
        ]);
        assert_eq!(cows.len(), 2);
        let kak = cows.iter().find(|c| c.plain()).unwrap();
        assert_eq!(kak.placements.len(), 3);
        assert_eq!(kak.hash(), 5, "the lowest child placement, not the lowest");
        let fort = cows.iter().find(|c| !c.plain()).unwrap();
        assert_eq!(fort.hash(), 7, "no child placement: its lowest");
        // Numbered by check hash.
        assert_eq!(
            cows.iter().map(|c| (c.index, c.hash())).collect::<Vec<_>>(),
            [(0, 5), (1, 7)]
        );
    }

    #[test]
    fn only_the_same_actor_in_one_area_within_a_unit_is_one_cow() {
        let cows = group(vec![
            at(PLAIN, "Field/FakeField_Child_Static", 1, [0.0, 0.0, 0.0]),
            at(PLAIN, "Field/FakeField_Adult_Dynamic", 2, [0.4, 0.0, 0.0]),
            at(PLAIN, "Field/FakeField_Child_Static", 3, [0.0, 0.0, 3.4]),
            at(PLAIN, "Other/FakeOther_Child_Static", 4, [0.0, 0.0, 0.0]),
            at(
                "Animal_Cow_FakeNamed",
                "Field/FakeField_Child_Static",
                5,
                [0.0, 0.0, 0.0],
            ),
            // The same placement again, as a second file can repeat it.
            at(PLAIN, "Field/FakeField_Child_Dynamic", 1, [0.0, 0.0, 0.0]),
        ]);
        let sizes: Vec<usize> = cows.iter().map(|c| c.placements.len()).collect();
        assert_eq!(sizes, [2, 1, 1, 1]);
    }

    #[test]
    fn a_cow_holder_is_told_from_others() {
        assert!(is_holder("Cow"));
        assert!(is_holder("Grotto Cow"));
        assert!(is_holder("Lon Lon Ranch Cow 2"));
        assert!(!is_holder("Cowboy 1"));
        assert!(!is_holder("Cow Bell"));
        assert!(!is_holder("Business Scrub, sticks"));
    }

    #[test]
    fn every_cow_has_a_name_its_area_tells_apart() {
        let Some((_, cows)) = cows() else { return };
        let mut seen = BTreeSet::new();
        for cow in &cows {
            let holder = cow.holder();
            assert!(is_holder(&holder), "{holder}");
            assert!(
                seen.insert((cow.area().to_owned(), holder.clone())),
                "{holder} twice in {}",
                cow.area()
            );
        }
        let named = |hash| cows.iter().any(|c| c.hash() == hash);
        assert!(
            NAMES.iter().all(|(hash, _)| named(*hash)),
            "a name for a cow the game doesn't place"
        );
    }

    /// The game's cows, or `None` without a dump.
    fn cows() -> Option<(Romfs, Vec<Cow>)> {
        let romfs = dev_dump()?;
        let cows = find(&romfs).unwrap();
        Some((romfs, cows))
    }

    #[test]
    fn eight_cows_five_plain_and_kakarikos_in_three_files() {
        let Some((_, cows)) = cows() else { return };
        assert_eq!(cows.len(), 8);
        assert_eq!(cows.iter().map(|c| c.placements.len()).sum::<usize>(), 14);
        let plain: Vec<&Cow> = cows.iter().filter(|c| c.plain()).collect();
        assert_eq!(plain.len(), 5);
        let kakariko: Vec<&Cow> = cows
            .iter()
            .filter(|c| c.area() == map::KAKARIKO_VILLAGE)
            .collect();
        let [kakariko] = kakariko[..] else {
            panic!("{} cows in Kakariko", kakariko.len())
        };
        assert_eq!(kakariko.placements.len(), 3);
        assert!(is_child(&kakariko.check().file));
        // Each cow runs its own event.
        let events: BTreeSet<&str> = cows.iter().map(|c| c.event.as_str()).collect();
        assert_eq!(events.len(), 8);
        for c in &plain {
            assert_eq!(c.event, format!("GiveMilk_Rando_{:02}", c.index));
        }
        let checks = checks(&cows);
        assert!(checks.iter().all(is_cow));
        let hashes: BTreeSet<u64> = checks.iter().map(|c| c.hash).collect();
        assert_eq!(hashes.len(), 8);
    }

    #[test]
    fn each_cows_flag_is_known_from_its_check_hash() {
        let Some((_, cows)) = cows() else { return };
        let hashes: Vec<u64> = cows.iter().map(Cow::hash).collect();
        assert_eq!(hashes, CHECKS);
        for c in &cows {
            assert_eq!(flag_at(c.hash()), Some(c.flag()));
        }
        assert_eq!(flag_at(1), None);
    }

    #[test]
    fn every_cow_has_a_logic_rule_needing_eponas_song() {
        let Some((_, cows)) = cows() else { return };
        let book = crate::rules::Book::load().unwrap();
        for cow in &cows {
            let rule = book.check(cow.hash());
            let rule = rule.unwrap_or_else(|| panic!("no rule for cow {}", cow.hash()));
            assert!(rule.optional, "cow {}", cow.hash());
            assert!(format!("{:?}", rule.needs).contains("eponas-song"));
        }
    }
}
