//! Silver rupees in the pool (silver rupees spec). Each rupee a counter
//! links becomes a marker: a hidden actor that stands while Link holds
//! fewer of the puzzle's rupees than its number, then deletes itself. The
//! counter counts a linked actor gone as a rupee got, so it fills and
//! opens its door as Link's count rises, wherever he found the rupees.
//! The room's logic module still creates each marker with the counter, as
//! it created the rupee: a placement of our own would load after the
//! counter, which deletes itself finding nothing alive. Each check is a
//! copy of the rupee at its spot.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, BymlDoc, Fields};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};
use roead::sarc::Sarc;

use crate::actors;
use crate::actors::{Tables, actor_path};
use crate::checks::{GYAML, ItemCheck, dst, hash_of, links, load_banc, rehash};
use crate::known::{self, actor, field};
use crate::rules::{Ctx, Need};
use crate::settings::{Setting, SilverRupees};

mod graph;
pub use crate::silver_items::puzzles::*;

/// What every marker's name starts with, and nothing else's.
const MARK: &str = "RandoSilverMark";
/// What marker `m`'s Int, the count it stands below, is named after `m`.
const NEED: &str = "Rando_Need_";
/// What every marker of puzzle `nn` is named with.
fn prefix(nn: usize) -> String {
    format!("{MARK}{nn:02}_")
}

/// Marker `k` (1 to 5) of puzzle `nn`.
pub fn marker(nn: usize, k: usize) -> String {
    format!("{}{k}", prefix(nn))
}

/// What puzzle `nn`'s door asks for as `ctx` deals its rupees, `taken`
/// the `rupee:` words of its rupees the rooms place. With Silver Rupees
/// left open, each value's ask behind its word ([`Ctx::each_open`]).
pub fn need(nn: usize, ctx: &Ctx, taken: &[String]) -> Need {
    let ask = |mode| asks(nn, mode, taken);
    ctx.each_open(Setting::SilverRupees, ask)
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
    (links(counter).iter())
        .filter(|l| is_reference(l))
        .filter_map(dst)
        .collect()
}

fn is_reference(link: &Byml) -> bool {
    link.text("Name") == Some(field::REFERENCE.get())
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
    let global = romfs.read(crate::known::GLOBAL_AI)?;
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
            actors::write_clone(builder, &marking, &name, files)?;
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
    use oot_api::Check;

    use std::collections::BTreeMap;

    use super::*;
    use crate::checks::TRANSLATE;
    use crate::game::dev_dump;
    use crate::known::map;
    use crate::settings::Words;

    #[test]
    fn an_open_silver_door_asks_each_value_s_form_behind_its_word() {
        use SilverRupees::{Pouches, Shuffled, Vanilla};
        let ctx = |silver, open: &[SilverRupees]| Ctx {
            silver,
            open: Words::of(open.iter().copied()),
            ..Ctx::for_checks()
        };
        let behind = |mode: SilverRupees| Need::Setting(mode.at().to_string());
        let all = [Vanilla, Shuffled, Pouches];
        let open = need(3, &ctx(Vanilla, &all), &[]);
        // The same whichever the seed deals, so the export's edge is too.
        assert_eq!(open, need(3, &ctx(Pouches, &all), &[]));
        let form = |mode| Need::All(vec![behind(mode), asks(3, mode, &[])]);
        let each = vec![behind(Vanilla), form(Shuffled), form(Pouches)];
        assert_eq!(open, Need::Any(each));
        // Left closed, the seed's own value.
        assert_eq!(need(3, &ctx(Pouches, &[]), &[]), asks(3, Pouches, &[]));
        assert_eq!(need_behind(|_| true, &ctx(Vanilla, &[])), None);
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
        settings.set(Setting::Pots, true);
        let settings = crate::settings::favorites::randomizer_and(settings);
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let checks = crate::roster::dealt(&romfs, &new_game).unwrap();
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
