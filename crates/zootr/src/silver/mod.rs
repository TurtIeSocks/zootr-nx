//! Silver rupees in the pool (silver rupees spec). Each rupee a counter
//! links becomes a marker: a hidden actor that stands while Link holds
//! fewer of the puzzle's rupees than its number, then deletes itself. The
//! counter counts a linked actor gone as a rupee got, so it fills and
//! opens its door as Link's count rises, wherever he found the rupees.
//! The room's logic module still creates each marker with the counter, as
//! it created the rupee: a placement of our own would load after the
//! counter, which deletes itself finding nothing alive. Each check is a
//! copy of the rupee at its spot.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result, bail, ensure};
use oot_api::Area;
use ounce_formats::{ActorPack, Byml, BymlDoc, ModBuilder, Romfs, pack_file};
use roead::sarc::Sarc;
use serde::Deserialize;

use crate::checks::{GYAML, ItemCheck, hash_of, load_banc};
use crate::copies::MADE;
use crate::known::{self, Name, actor, field, map};
use crate::names::slug;
use crate::rules::{Ctx, Need};
use crate::settings::{SILVER_RUPEES, SilverRupees};
use crate::shows::rehash;
use crate::standins::{self, Tables, actor_path};

mod graph;
pub mod items;
mod look;

/// Rupees a puzzle's door asks for.
pub const PER_PUZZLE: usize = 5;
/// What every marker's name starts with, and nothing else's.
const MARK: &str = "RandoSilverMark";
/// What marker `m`'s Int, the count it stands below, is named after `m`.
const NEED: &str = "Rando_Need_";
const COUNT: &str = "Rando_Silver_";

/// What this module reads of a dungeon's `place.toml`: its puzzles.
#[derive(Deserialize)]
struct Place {
    #[serde(default, rename = "silver-puzzle")]
    puzzle: Vec<Entry>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    name: String,
    counter: u64,
    rooms: Vec<u32>,
    checks: Vec<u64>,
    /// The room Link comes in from when the set appears, for a set the
    /// room's logic module makes by the door Link came in by.
    #[serde(default, rename = "appears-from")]
    appears_from: Option<u32>,
}

/// One silver rupee puzzle: a counter and the five rupees it links.
#[derive(Debug)]
pub struct Puzzle {
    /// Its dungeon's map, a Banc folder.
    pub map: &'static str,
    pub name: String,
    /// The counter's placement hash.
    pub counter: u64,
    /// The rooms behind its door that Link reaches no other way.
    pub rooms: Vec<u32>,
    /// The checks behind it outside those rooms, by placement hash.
    pub checks: Vec<u64>,
    /// Its rule atom's name, after `silver:`.
    pub slug: String,
    /// The room the set is met from, when the door Link came in by makes
    /// it appear: derive starts its rupees at that door.
    pub appears_from: Option<u32>,
}

impl Puzzle {
    /// Whether `check` lies behind the puzzle's door.
    pub fn behind(&self, check: &ItemCheck) -> bool {
        self.checks.contains(&check.hash)
            || (check.area == self.map && check.room.is_some_and(|r| self.rooms.contains(&r)))
    }
}

/// The maps with silver rupee puzzles, in the order that numbers their
/// puzzles: each with the name its rule atoms take (its pretty name as a
/// slug) and its place's folder under `areas/`, spelled out so the
/// puzzles load without the game's names.
pub const MAPS: [(&Name, &str, Area); 6] = [
    (
        map::BOTTOM_OF_THE_WELL,
        "bottom-of-the-well",
        Area::BottomOfTheWell,
    ),
    (map::ICE_CAVERN, "ice-cavern", Area::IceCavern),
    (map::SHADOW_TEMPLE, "shadow-temple", Area::ShadowTemple),
    (map::SPIRIT_TEMPLE, "spirit-temple", Area::SpiritTemple),
    (
        map::GERUDO_TRAINING_GROUND,
        "gerudo-training-ground",
        Area::GerudoTrainingGround,
    ),
    (
        map::INSIDE_GANON_CASTLE,
        "inside-ganon-castle",
        Area::InsideGanonsCastle,
    ),
];

/// Every puzzle, one per counter, 17 in all: each dungeon's in
/// [`MAPS`]' order, and in a dungeon in its `place.toml`'s order. A
/// puzzle's number NN (01 to 17) is its place in that order, so moving one
/// renumbers its item.
///
/// A `[[silver-puzzle]]`'s `counter` is the counter's placement hash: its
/// 5 rupees are the counter's links, read from the map rather than
/// written. Its `rooms` are the rooms behind its door Link can reach no
/// other way: every check there, and every exit placed there, needs all 5
/// rupees. A room behind two puzzles is listed under both. Its `checks`
/// are checks behind it outside those rooms, by placement hash: a chest
/// the puzzle makes appear, a gift with no placement, a check in another
/// map past an exit. Every counter stands at its door, so the door is the
/// shutter, gate or net at the counter's own spot. A puzzle that opens
/// only a way round (a shortcut) has no rooms and no checks: what lies
/// past it opens another way too.
pub static PUZZLES: LazyLock<Vec<Puzzle>> =
    LazyLock::new(|| load(crate::rules::data::BUILT_IN).expect("the dungeons' [[silver-puzzle]]"));

/// The puzzles of each map's place in `tree`, the data tree. Puzzles in
/// any other place are refused.
fn load(tree: &[(&str, &str)]) -> Result<Vec<Puzzle>> {
    let mut places = BTreeMap::new();
    for (path, text) in tree {
        let Some(folder) =
            (path.strip_prefix("areas/")).and_then(|p| p.strip_suffix("/place.toml"))
        else {
            continue;
        };
        let place: Place = toml::from_str(text).with_context(|| path.to_string())?;
        if !place.puzzle.is_empty() {
            ensure!(
                MAPS.iter().any(|(.., f)| f.word() == folder),
                "{path}: no map with silver rupees is {folder}"
            );
            places.insert(folder, place.puzzle);
        }
    }
    let mut out: Vec<Puzzle> = Vec::new();
    for (m, name, folder) in MAPS {
        let map = m.get();
        for e in places.remove(folder.word()).unwrap_or_default() {
            let puzzle = Puzzle {
                map,
                slug: format!("{name}-{}", slug(&e.name)),
                name: e.name,
                counter: e.counter,
                rooms: e.rooms,
                checks: e.checks,
                appears_from: e.appears_from,
            };
            let twice = |p: &Puzzle| p.counter == puzzle.counter || p.slug == puzzle.slug;
            ensure!(!out.iter().any(twice), "{} twice", puzzle.slug);
            out.push(puzzle);
        }
    }
    Ok(out)
}

/// The puzzle whose atom is `silver:<slug>`, by its number from 1.
pub fn by_slug(slug: &str) -> Option<(usize, &'static Puzzle)> {
    numbered().find(|(_, p)| p.slug == slug)
}

/// Each puzzle by its number, from 1.
pub fn numbered() -> impl Iterator<Item = (usize, &'static Puzzle)> {
    PUZZLES.iter().enumerate().map(|(i, p)| (i + 1, p))
}

/// The Int counting puzzle `nn`'s rupees Link holds.
pub fn count(nn: usize) -> String {
    format!("{COUNT}{nn:02}")
}

/// What every marker of puzzle `nn` is named with.
fn prefix(nn: usize) -> String {
    format!("{MARK}{nn:02}_")
}

/// Marker `k` (1 to 5) of puzzle `nn`.
pub fn marker(nn: usize, k: usize) -> String {
    format!("{}{k}", prefix(nn))
}

/// The copy logic counts for puzzle `nn`'s door: one of its five rupees.
pub fn rupee(nn: usize) -> String {
    format!("{MADE}{RUPEE}{nn:02}")
}

/// The pouch holding all of puzzle `nn`'s rupees at once.
pub fn pouch(nn: usize) -> String {
    format!("{MADE}{POUCH}{nn:02}")
}

const RUPEE: &str = "SilverRupee";
const POUCH: &str = "SilverPouch";

/// The puzzle whose rupee or pouch copy `item` is, by its number, and
/// whether it's the pouch.
pub fn copy_of(item: &str) -> Option<(usize, bool)> {
    let rest = item.strip_prefix(MADE)?;
    let (pouch, nn) = match rest.strip_prefix(RUPEE) {
        Some(nn) => (false, nn),
        None => (true, rest.strip_prefix(POUCH)?),
    };
    let two = nn.len() == 2 && nn.bytes().all(|b| b.is_ascii_digit());
    let nn: usize = nn.parse().ok().filter(|_| two)?;
    (1..=PUZZLES.len()).contains(&nn).then_some((nn, pouch))
}

/// The copies `mode` deals: five rupees a puzzle, or one pouch.
pub fn dealt(mode: SilverRupees) -> Vec<&'static str> {
    static RUPEES: LazyLock<Vec<String>> = LazyLock::new(|| {
        (numbered().flat_map(|(nn, _)| std::iter::repeat_n(rupee(nn), PER_PUZZLE))).collect()
    });
    static POUCHES: LazyLock<Vec<String>> =
        LazyLock::new(|| numbered().map(|(nn, _)| pouch(nn)).collect());
    let copies: &[String] = match mode {
        SilverRupees::Vanilla => &[],
        SilverRupees::Shuffled => &RUPEES,
        SilverRupees::Pouches => &POUCHES,
    };
    copies.iter().map(String::as_str).collect()
}

/// Whether `item` is a silver rupee or pouch copy.
pub fn is_copy(item: &str) -> bool {
    copy_of(item).is_some()
}

/// What puzzle `nn`'s door asks for as `ctx` deals its rupees, `taken`
/// the `rupee:` words of its rupees the rooms place. With Silver Rupees
/// left open, each value's ask behind its word ([`Ctx::each_open`]).
pub fn need(nn: usize, ctx: &Ctx, taken: &[String]) -> Need {
    let ask = |mode| asks(nn, mode, taken);
    ctx.each_open(SILVER_RUPEES, ask)
        .unwrap_or_else(|| ask(ctx.silver))
}

/// What puzzle `nn`'s door asks for as `mode` deals its rupees. Vanilla
/// rupees are each taken where its room places it (`taken`); with none
/// placed they lie in the room before the door, so reaching it reaches
/// them.
fn asks(nn: usize, mode: SilverRupees, taken: &[String]) -> Need {
    let items = |actor, count| Need::Items {
        actors: vec![actor],
        count,
    };
    match mode {
        SilverRupees::Vanilla if taken.is_empty() => Need::Always,
        SilverRupees::Vanilla => Need::All(taken.iter().map(|w| Need::Flag(w.clone())).collect()),
        SilverRupees::Shuffled => items(rupee(nn), PER_PUZZLE as u32),
        SilverRupees::Pouches => items(pouch(nn), 1),
    }
}

/// What logic adds to something behind every puzzle `behind` picks: each
/// one's rupees as `ctx` deals them. Nothing with vanilla rupees, which
/// reaching the door reaches.
pub fn need_behind(behind: impl Fn(&Puzzle) -> bool, ctx: &Ctx) -> Option<Need> {
    let needs: Vec<Need> = (numbered().filter(|(_, p)| behind(p)))
        .map(|(nn, _)| need(nn, ctx, &[]))
        .filter(|n| *n != Need::Always)
        .collect();
    (!needs.is_empty()).then_some(Need::All(needs))
}

/// The placement hash of the check standing at rupee `rupee`'s spot.
pub fn spot_hash(rupee: u64) -> u64 {
    known::hash(&format!("silver/{rupee}"))
}

/// The Ints the markers read, each with its value in a new game: every
/// puzzle's count at 0, and each marker's number under its own name.
pub fn ints(mode: SilverRupees) -> Vec<(String, i64)> {
    if !mode.moved() {
        return Vec::new();
    }
    let mut ints = Vec::new();
    for (nn, _) in numbered() {
        ints.push((count(nn), 0));
        for k in 1..=PER_PUZZLE {
            ints.push((format!("{NEED}{}", marker(nn, k)), k as i64));
        }
    }
    ints
}

/// Each rupee a counter in `list` (a map's actors) links, with its
/// puzzle's number and its own (1 to 5) among the counter's links.
pub fn linked(list: &[Byml]) -> Result<Vec<(usize, usize, u64)>> {
    let mut out = Vec::new();
    for (nn, puzzle) in numbered() {
        let Some(counter) = list.iter().find(|a| hash_of(a) == Some(puzzle.counter)) else {
            continue;
        };
        let rupees = references(counter);
        let n = rupees.len();
        ensure!(n == PER_PUZZLE, "{} links {n} rupees", puzzle.slug);
        out.extend((1..).zip(rupees).map(|(k, hash)| (nn, k, hash)));
    }
    Ok(out)
}

/// The check at a linked rupee's spot, from `check`, the rupee's own: its
/// copy's hash, holding its puzzle's rupee copy. `None` for a rupee no
/// counter in its map links.
pub fn spot_check(mut check: ItemCheck, linked: &[(usize, usize, u64)]) -> Option<ItemCheck> {
    let (nn, ..) = linked.iter().find(|(.., h)| *h == check.hash)?;
    check.hash = spot_hash(check.hash);
    check.item = rupee(*nn);
    Some(check)
}

/// Each linked rupee's placement hash with its spot copy's, when `mode`
/// moves them: the copy takes the rupee's GameData key, so it's taken once.
pub fn pairs(romfs: &Romfs, mode: SilverRupees) -> Result<Vec<(u64, u64)>> {
    if !mode.moved() {
        return Ok(Vec::new());
    }
    Ok(spots(romfs)?
        .into_iter()
        .map(|(_, h, spot)| (h, spot))
        .collect())
}

/// Each linked rupee, all 85: its map, its placement hash and its spot
/// copy's.
pub fn spots(romfs: &Romfs) -> Result<Vec<(&'static str, u64, u64)>> {
    Ok((sets(romfs)?.into_iter())
        .map(|(map, _, h)| (map, h, spot_hash(h)))
        .collect())
}

/// Each linked rupee, all 85: its map, its puzzle's number and its
/// placement hash.
pub fn sets(romfs: &Romfs) -> Result<Vec<(&'static str, usize, u64)>> {
    let mut out = Vec::new();
    for map in MAPS.iter().map(|(m, ..)| m.get()) {
        let doc = load_banc(romfs, &static_banc(map))?;
        let list = crate::checks::actors(&doc.root)?;
        out.extend(linked(list)?.into_iter().map(|(nn, _, h)| (map, nn, h)));
    }
    ensure!(
        out.len() == PUZZLES.len() * PER_PUZZLE,
        "{} linked rupees",
        out.len()
    );
    Ok(out)
}

/// The Banc file of `map`'s placements that hold its counters.
pub fn static_banc(map: &str) -> String {
    format!("Banc/{map}/{map}_Static.bcett.byml.zs")
}

/// Makes each rupee a counter in `root` (a map's doc) links its marker,
/// and copies it to its spot as the check there. Whether the map changed.
pub fn place(root: &mut Byml, mode: SilverRupees) -> Result<bool> {
    if !mode.moved() {
        return Ok(false);
    }
    let Some(Byml::Array(list)) = root.as_mut_map()?.get_mut("Actors") else {
        return Ok(false);
    };
    let mut spots = Vec::new();
    for (nn, k, hash) in linked(list)? {
        let rupee = (list.iter_mut().find(|a| hash_of(a) == Some(hash)))
            .with_context(|| format!("puzzle {nn:02}'s rupee {hash} isn't in its map"))?;
        let mut spot = rupee.clone();
        rehash(&mut spot, spot_hash(hash))?;
        spots.push(spot);
        let name = Byml::String(marker(nn, k).into());
        rupee.as_mut_map()?.insert(GYAML.into(), name);
    }
    let placed = !spots.is_empty();
    list.extend(spots);
    Ok(placed)
}

/// The placements `counter` counts, in link order.
fn references(counter: &Byml) -> Vec<u64> {
    let links = counter.as_map().ok().and_then(|m| m.get("Links"));
    let links = links.and_then(|l| l.as_array().ok()).map_or(&[][..], |l| l);
    (links.iter())
        .filter(|l| is_reference(l))
        .filter_map(|l| l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
        .collect()
}

fn is_reference(link: &Byml) -> bool {
    let name = link.as_map().ok().and_then(|m| m.get("Name"));
    name.and_then(|n| n.as_string().ok())
        .is_some_and(|n| *n == field::REFERENCE.get())
}

/// Writes the rupee's graph with the markers' branch into every pack that
/// carries it, and each marker's pack and table rows.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    mode: SilverRupees,
) -> Result<()> {
    if !mode.moved() {
        return Ok(());
    }
    let global = romfs.read(crate::pickups::GLOBAL_AI)?;
    let global = Sarc::new(&global)?;
    let rupee = actor::OBJ_RUPEE_TOKEN_SILVER.get();
    let token = ActorPack::load(romfs, rupee)?;
    let path = graph_path(&token)?;
    let vanilla = token.raw(&path).context("no rupee graph")?;
    let compares = romfs.read(&pack_file(field::GAME_DATA_ACTOR.get()))?;
    let compares = Sarc::new(&compares)?;
    let edited = graph::edited(&global, &compares, vanilla, PUZZLES.len())?;

    let mut marking = None;
    for name in [rupee, actor::OBJ_RUPEE_SILVER.get()] {
        let pack = ActorPack::load(romfs, name)?;
        ensure!(
            pack.raw(&path) == Some(vanilla),
            "{name}'s graph isn't the rupee's"
        );
        let bytes = pack
            .writer()
            .with_file(path.as_str(), edited.clone())
            .to_binary();
        builder.write(&pack_file(name), &bytes)?;
        if name == rupee {
            marking = Some(ActorPack::from_bytes(name, bytes)?);
        }
    }
    builder.resize(&path, vanilla.len(), edited.len())?;

    let marking = marking.context("no rupee pack")?;
    let like = actor_path(rupee);
    let param = token.raw(&like).context("no rupee actor")?;
    for (nn, _) in numbered() {
        for k in 1..=PER_PUZZLE {
            let name = marker(nn, k);
            let files = [(actor_path(&name), BymlDoc::parse(param)?, like.clone())];
            standins::write_clone(builder, &marking, &name, files)?;
            tables.copy(&name, rupee)?;
            tables.name_itself(&name)?;
        }
    }
    Ok(())
}

/// The rupee's one root graph.
fn graph_path(pack: &ActorPack) -> Result<String> {
    let mut roots = pack
        .files()
        .into_iter()
        .filter(|f| f.ends_with(".root.ainb"));
    match (roots.next(), roots.next()) {
        (Some(root), None) => Ok(root),
        _ => bail!("the rupee hasn't exactly one root graph"),
    }
}

#[cfg(test)]
mod tests {
    use oot_api::{Check, Placement};

    use super::*;
    use crate::checks::TRANSLATE;
    use crate::game::dev_dump;
    use crate::known::map;
    use crate::names::pretty;
    use crate::settings::{choice_id, value_word};

    #[test]
    fn each_map_goes_by_its_pretty_name() {
        needs_names!();
        for (m, name, _) in MAPS {
            assert_eq!(slug(&pretty(m.get())), name);
        }
    }

    #[test]
    fn an_open_silver_door_asks_each_value_s_form_behind_its_word() {
        use SilverRupees::{Pouches, Shuffled, Vanilla};
        let word = |mode| value_word(SILVER_RUPEES, &choice_id(mode));
        let ctx = |silver, open: &[SilverRupees]| Ctx {
            silver,
            open: open.iter().map(|m| word(*m)).collect(),
            ..Ctx::for_checks()
        };
        let all = [Vanilla, Shuffled, Pouches];
        let open = need(3, &ctx(Vanilla, &all), &[]);
        // The same whichever the seed deals, so the export's edge is too.
        assert_eq!(open, need(3, &ctx(Pouches, &all), &[]));
        let form = |mode| Need::All(vec![Need::Setting(word(mode)), asks(3, mode, &[])]);
        let each = vec![Need::Setting(word(Vanilla)), form(Shuffled), form(Pouches)];
        assert_eq!(open, Need::Any(each));
        // Left closed, the seed's own value.
        assert_eq!(need(3, &ctx(Pouches, &[]), &[]), asks(3, Pouches, &[]));
        assert_eq!(need_behind(|_| true, &ctx(Vanilla, &[])), None);
    }

    #[test]
    fn the_table_numbers_17_puzzles_in_a_fixed_order() {
        assert_eq!(PUZZLES.len(), 17);
        let (first, last) = (&PUZZLES[0], &PUZZLES[16]);
        assert_eq!(
            (first.counter, first.map),
            (
                Placement::BotWBasementSilverRupeeCounter.hash(),
                map::BOTTOM_OF_THE_WELL.get()
            )
        );
        assert_eq!(first.slug, "bottom-of-the-well-basement");
        assert_eq!(
            last.counter,
            Placement::GanonsCastleSpiritTrialSilverRupeeCounter.hash()
        );
        assert_eq!(last.slug, "inside-ganon-castle-spirit-trial-armos-room");
        assert_eq!(
            by_slug("gerudo-training-ground-boulder-room-wolfos-door")
                .unwrap()
                .0,
            10
        );
        assert!(by_slug("fake-temple-basement").is_none());
    }

    #[test]
    fn a_dungeon_or_counter_the_table_cant_place_is_refused() {
        let entry = |counter: u64| {
            format!(
                "[[silver-puzzle]]\nname = \"Fake Room\"\ncounter = {counter}\nrooms = []\nchecks = []\n"
            )
        };
        let at = |folder: &str, text: &str| load(&[(&format!("areas/{folder}/place.toml"), text)]);
        assert!(at("fake-temple", &entry(1)).is_err());
        assert!(at(Area::IceCavern.word(), &entry(1).repeat(2)).is_err());
        assert_eq!(
            at(Area::IceCavern.word(), &entry(1)).unwrap()[0].slug,
            "ice-cavern-fake-room"
        );
        // The castle's folder isn't its puzzles' slug.
        let castle = at(Area::InsideGanonsCastle.word(), &entry(1)).unwrap();
        assert_eq!(castle[0].slug, "inside-ganon-castle-fake-room");
    }

    #[test]
    fn a_check_is_behind_a_puzzle_by_its_room_or_its_hash() {
        let core = by_slug("inside-ganon-castle-forest-trial-fan-room")
            .unwrap()
            .1;
        let check = |area: &str, room, hash| ItemCheck {
            area: area.into(),
            room,
            hash,
            ..crate::narrowing::tests::chest(hash, "Fake_Item")
        };
        let castle = map::INSIDE_GANON_CASTLE.get();
        assert!(core.behind(&check(castle, Some(4), 1)));
        assert!(!core.behind(&check(castle, Some(3), 1)));
        assert!(!core.behind(&check(map::SHADOW_TEMPLE.get(), Some(4), 1)));
        let hand = by_slug("spirit-temple-sun-block-room").unwrap().1;
        assert!(hand.behind(&check(
            "FakeColossus",
            None,
            Check::SpiritTempleSilverGauntletsChest.hash()
        )));
    }

    /// The well's basement stairs open to the main hall only from their own
    /// side, so their four pots are behind the basement's rupees.
    #[test]
    fn the_basement_stairs_pots_are_behind_the_basement_rupees() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let mut settings = crate::settings::Settings::new();
        settings.insert(crate::settings::POTS.into(), true.into());
        let settings = crate::settings::favorites::randomizer_and(settings);
        let new_game = crate::settings::NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let basement = by_slug("bottom-of-the-well-basement").unwrap().1;
        let stairs = [
            Check::BotWB1LeftSidePot1,
            Check::BotWB1LeftSidePot2,
            Check::BotWB1LeftSidePot6,
            Check::BotWB1LeftSidePot7,
        ]
        .map(|p| p.hash());
        for hash in stairs {
            let pot = checks.iter().find(|c| c.hash == hash);
            let pot = pot.unwrap_or_else(|| panic!("{hash} isn't dealt"));
            assert!(basement.behind(pot), "{hash}");
        }
    }

    #[test]
    fn every_counter_links_five_rupees_in_its_map() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        for (nn, puzzle) in numbered() {
            let path = static_banc(puzzle.map);
            let doc = load_banc(&romfs, &path).unwrap();
            let list = doc.root.as_map().unwrap()["Actors"].as_array().unwrap();
            let counter = list.iter().find(|a| hash_of(a) == Some(puzzle.counter));
            let counter =
                counter.unwrap_or_else(|| panic!("{nn:02} {} isn't in {path}", puzzle.slug));
            assert_eq!(
                references(counter).len(),
                PER_PUZZLE,
                "{nn:02} {}",
                puzzle.slug
            );
        }
    }

    /// Every linked rupee has a room: the Gerudo Training Ground's two
    /// sets lie in room 2, the lava room's in 6, the underwater one's in 9.
    #[test]
    fn every_counter_s_rupees_have_a_room() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gtg = map::GERUDO_TRAINING_GROUND.get();
        let mut rooms: BTreeMap<u32, usize> = BTreeMap::new();
        for map in MAPS.iter().map(|(m, ..)| m.get()) {
            let doc = load_banc(&romfs, &static_banc(map)).unwrap();
            let list = crate::checks::actors(&doc.root).unwrap();
            for (_, nn, h) in sets(&romfs).unwrap().into_iter().filter(|s| s.0 == map) {
                let rupee = list.iter().find(|a| hash_of(a) == Some(h)).unwrap();
                let room = crate::checks::room_of(rupee);
                let room = room.unwrap_or_else(|| panic!("puzzle {nn:02}'s rupee {h} has no room"));
                if map == gtg {
                    *rooms.entry(room).or_default() += 1;
                }
            }
        }
        assert_eq!(rooms, BTreeMap::from([(2, 10), (6, 5), (9, 5)]));
    }

    #[test]
    fn a_copy_names_its_puzzle_and_nothing_else_reads_as_one() {
        needs_names!();
        assert_eq!(rupee(3), "Item_Rando_SilverRupee03");
        assert_eq!(copy_of(&rupee(3)), Some((3, false)));
        assert_eq!(copy_of(&pouch(17)), Some((17, true)));
        for other in [
            "Item_Rando_SilverRupee18",
            "Item_Rando_SilverRupee003",
            "Item_Rando_KeyRing01",
            actor::OBJ_RUPEE_TOKEN_SILVER.get(),
        ] {
            assert!(!is_copy(other), "{other}");
        }
    }

    #[test]
    fn every_marker_reads_a_count_and_its_own_number() {
        assert!(ints(SilverRupees::Vanilla).is_empty());
        let ints = ints(SilverRupees::Shuffled);
        assert_eq!(ints.len(), PUZZLES.len() * (PER_PUZZLE + 1));
        assert_eq!(ints[0], ("Rando_Silver_01".into(), 0));
        assert_eq!(ints[5], ("Rando_Need_RandoSilverMark01_5".into(), 5));
    }

    #[test]
    fn the_well_rupees_become_its_markers_and_their_spots_checks() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let well = map::BOTTOM_OF_THE_WELL.get();
        let path = format!("Banc/{well}/{well}_Static.bcett.byml.zs");
        let mut doc = load_banc(&romfs, &path).unwrap();
        let find = |doc: &BymlDoc, hash: u64| {
            let list = doc.root.as_map().unwrap()["Actors"].as_array().unwrap();
            list.iter().find(|a| hash_of(a) == Some(hash)).cloned()
        };
        let counter = PUZZLES[0].counter;
        let before = find(&doc, counter).unwrap();
        let rupees = references(&before);
        let list = doc.root.as_map().unwrap()["Actors"].as_array().unwrap();
        let linked = linked(list).unwrap();
        assert_eq!(linked.len(), PER_PUZZLE);
        assert!(linked.iter().all(|(nn, ..)| *nn == 1));
        assert!(place(&mut doc.root, SilverRupees::Shuffled).unwrap());

        assert_eq!(find(&doc, counter).unwrap(), before);
        for (k, hash) in (1..).zip(rupees) {
            let marker = find(&doc, hash).unwrap();
            let marker = marker.as_map().unwrap();
            assert_eq!(marker[GYAML].as_string().unwrap(), &super::marker(1, k));
            let spot = find(&doc, spot_hash(hash)).unwrap();
            let spot = spot.as_map().unwrap();
            assert_eq!(
                spot[GYAML].as_string().unwrap(),
                actor::OBJ_RUPEE_TOKEN_SILVER.get()
            );
            assert_eq!(spot[TRANSLATE], marker[TRANSLATE]);
        }
    }
}
