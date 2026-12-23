//! The exits between places: the data's, each with its rule, the rule
//! files' added ones, and the dungeon doors once they shuffle.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};

use super::doorways::{self, Doorways};
use super::rooms::is_made;
use super::{Edge, Scan, eras_of};
use crate::entrances::{Kind, Role, Table};
use crate::holders::silver::Puzzle;
use crate::keys;
use crate::known::{field, map};
use crate::rules::silver::need_behind;
use crate::rules::{Book, Ctx, Expr, Need};
use crate::world::{self, Era};

/// Jabu-Jabu's door copied for an adult ([`crate::adult_jabu`]), as an exit
/// of the data's. It stands in every seed's world: the word
/// `adult-jabu-jabu` in its rule shuts it while the setting is off.
pub fn adult_jabu_door() -> world::Exit {
    world::Exit {
        from: map::ZORA_FOUNTAIN_ADULT.get().into(),
        era: Era::Adult,
        to: map::INSIDE_JABU_JABU_BELLY.get().into(),
        to_start: field::INSIDE_JABU_JABU_BELLY_FROM_ZORA_FOUNTAIN
            .get()
            .into(),
        // The child door's name, which the copy keeps.
        name: Some(
            field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY
                .get()
                .into(),
        ),
        presence: None,
    }
}

/// Every arrival point the data's exits land at, by map.
pub(super) fn arrivals(exits: &BTreeSet<world::Exit>) -> HashSet<(&str, &str)> {
    (exits.iter())
        .map(|e| (e.to.as_str(), e.to_start.as_str()))
        .collect()
}

/// The map and arrival point `era`'s Link lands at through an exit's
/// `copy` that takes target `t`, or None when that era's map has no copy,
/// or no such arrival: a door in a map with no era writes the child's
/// landing, which an adult-only target's adult map may lack.
pub(super) fn arrival<'a>(
    t: &'a crate::entrances::Exit,
    copy: Era,
    era: Era,
    arrivals: &HashSet<(&str, &str)>,
) -> Option<(&'a str, &'a str)> {
    let to = t.lands_at(copy, era)?;
    arrivals.contains(&to).then_some(to)
}

/// Whether the seed's roll moves exit `x`, or hides or hasn't placed it
/// yet: a made door leads where its room file's links do until then.
pub(super) fn moves(ctx: &Ctx, table: &Table, x: usize) -> bool {
    let id = &table.exit(x).id;
    (ctx.entrances.as_ref()).is_some_and(|m| m.targets(id) != [id.as_str()] || m.hidden(id))
}

/// Edge `edge` of [`super::World::edges`] goes through `door` to `target`, by
/// index in the [`crate::entrances::Table`].
#[derive(Clone, Debug, PartialEq)]
pub struct Via {
    pub edge: usize,
    pub door: usize,
    pub target: usize,
    /// With exits shuffled, its need in two: the door's own (its rule, a
    /// silver rupee puzzle) and its target's (a dungeon's inside, an
    /// alternative map's rule).
    pub parts: Option<(Need, Need)>,
    /// A boss door's room link through its own doorway, its keys aside,
    /// which the key calculator plays.
    pub link: Option<Expr>,
    /// Whether it lands in a boss's room.
    pub boss_room: bool,
}

/// Every exit's edge, for `ctx`'s seed, and each door edge's [`Via`]
/// (its `edge` counted in the edges given back). `at` finds a place's
/// index.
#[allow(clippy::too_many_arguments)]
pub(super) fn edges(
    book: &Book,
    ctx: &Ctx,
    scan: &Scan,
    alternatives: &BTreeMap<String, String>,
    exits: &BTreeSet<world::Exit>,
    table: &Table,
    rooms: &super::rooms::RoomPlaces,
    regions: &super::regions::RegionPlaces,
    waters: &HashMap<String, Ctx>,
    at: &impl Fn(&str, Era) -> Result<usize>,
) -> Result<(Vec<Edge>, Vec<Via>)> {
    let (mut edges, mut vias) = (Vec::new(), Vec::new());
    // Exits the data has, each with its rule if the files give one.
    let rule_of = |from: &str, to: &str| book.exits.iter().find(|r| r.from == from && r.to == to);
    let mut ruled = HashSet::new();
    if let Some(stale) = book
        .alternatives
        .iter()
        .find(|a| !alternatives.contains_key(&a.place))
    {
        bail!("{} has an alternative rule but no alternative", stale.place);
    }
    let adult_jabu = adult_jabu_door();
    let arrivals = arrivals(exits);
    let doorways = Doorways {
        book,
        ctx,
        waters,
        rooms,
    };
    for e in exits.iter().chain([&adult_jabu]) {
        let rule = rule_of(&e.from, &e.to);
        if let Some(rule) = rule {
            // Its rule is the data's, even where the exit leads nowhere.
            ruled.insert((rule.from.as_str(), rule.to.as_str()));
        }
        // A moved exit leads where the exit it stands in for did, keeping
        // its own rule. While anything shuffles, an exit into a dungeon adds
        // what that dungeon needs inside, which its own door's rule had
        // covered.
        let exit = table.find(&e.from, e.era, &e.to, &e.to_start, e.name.as_deref());
        // The copy the writer writes in this map, whose landing Link takes.
        let copy = exit.map_or(e.era, |x| table.exit(x).copy_in(&e.from));
        // A door the writer makes stays its room file's links (a grotto's
        // fall, and no way out) until a roll moves it. One no map file
        // places leads nowhere.
        if let Some(x) = exit
            && let kind = table.exit(x).kind
            && is_made(kind)
            && (!moves(ctx, table, x) || !rooms.has_made(&e.from, kind))
        {
            continue;
        }
        // Through a boss's doorway, which its own rules cover.
        let boss = exit.and_then(|x| match table.exit(x).kind {
            Kind::Boss(way) => Some(way),
            _ => None,
        });
        // An exit not placed yet might lead to any target left: an edge each.
        let targets: Vec<Option<(usize, bool)>> = match (&ctx.entrances, exit) {
            (Some(moved), Some(x)) => {
                let id = &table.exit(x).id;
                (moved.targets(id).into_iter())
                    .map(|t| {
                        let t = table.index(t).context("a target not in the table")?;
                        Ok(Some((t, moved.hidden(id))))
                    })
                    .collect::<Result<_>>()?
            }
            // No rule of the adult fountain's copied door ever covered
            // Jabu's inside, so it adds it with nothing shuffled too. A boss
            // door is the same door whether or not any shuffles.
            (None, Some(x)) if boss.is_some() || std::ptr::eq(e, &adult_jabu) => {
                vec![Some((x, false))]
            }
            _ => vec![None],
        };
        let mut need = match &e.presence {
            Some(p) if !p.negated => Need::Flag(p.flag.clone()),
            // No gate, or one there while its flag is unset: flags only
            // ever get set, so such an exit is open from the start.
            _ => Need::Always,
        };
        // The rule's words stand for the edge only when nothing else adds
        // to its need.
        let gated = need != Need::Always;
        if let Some(rule) = rule {
            need = Need::All(vec![need, book.need(&rule.expr, ctx)?]);
        }
        let mut words = rule.filter(|_| !gated).map(|r| r.expr.clone());
        // A made door asks for its cover: a hole's rock or storm grass, a
        // house's lock and hours.
        if let Some(cover) = rooms.cover(&e.from, &e.to, &e.to_start) {
            let covered = book.need(cover, ctx)?;
            (need, words) = match need {
                Need::Always => (covered, Some(cover.clone())),
                need => (Need::All(vec![need, covered]), None),
            };
        }
        for target in targets {
            let mut need = need.clone();
            let mut words = words.clone();
            // With exits shuffled, its own part of the need and the
            // target's, for a world that rolls the doors itself.
            let (mut own, mut theirs) = (need.clone(), Need::Always);
            let (to_node, to_start, inside, hidden) = match target {
                Some((t, hidden)) => {
                    let t = table.exit(t);
                    // A target landing by age boots a marker in a map with
                    // no era, and the hook lands Link's age.
                    let copy = if t.splits() { e.era } else { copy };
                    let Some((to, start)) = arrival(t, copy, e.era, &arrivals) else {
                        continue;
                    };
                    let inside = match (t.kind, t.dungeon_inside()) {
                        (Kind::Boss(way), _) => Some(doorways.landing(way)?),
                        (_, Some(d)) => Some(book.inside(d.name(), ctx)?),
                        _ => None,
                    };
                    (to, start, inside, hidden)
                }
                None => (e.to.as_str(), e.to_start.as_str(), None, false),
            };
            if let Some(inside) = inside {
                theirs = inside.clone();
                need = Need::All(vec![need, inside]);
                words = None;
            }
            if hidden {
                need = Need::Never;
                words = None;
            }
            // An exit behind a silver rupee door asks for the puzzle's rupees.
            let room = rooms.exit_room(&e.from, &e.to, &e.to_start);
            let behind = |p: &Puzzle| p.map == e.from && room.is_some_and(|r| p.rooms.contains(&r));
            if let Some(rupees) = need_behind(behind, ctx) {
                own = Need::All(vec![own, rupees.clone()]);
                need = Need::All(vec![need, rupees]);
                words = None;
            }
            // A door left where it is leads to its own target.
            let leads_home = target.is_none_or(|(t, _)| Some(t) == exit);
            let mut via = |edge: usize, own: Need, theirs: Need, link: Option<&Expr>| {
                if let Some(door) = exit {
                    let target = target.map_or(door, |(t, _)| t);
                    vias.push(Via {
                        edge,
                        door,
                        target,
                        boss_room: matches!(table.exit(target).kind, Kind::Boss(Role::Into(_))),
                        parts: ctx.entrances.is_some().then_some((own, theirs)),
                        link: link.filter(|_| leads_home).cloned(),
                    });
                }
            };
            // Once its rule holds the game loads the _Alternative map
            // instead, which can have a floor at the spot where the plain
            // map has none: the thawed Zora's Domain's way in from the lake,
            // which the frozen one's ice covers.
            let alternative = (alternatives.contains_key(to_node))
                .then(|| world::alternative_map(to_node))
                .filter(|alt| to_node != e.to || rooms.lands(alt, to_start));
            // A spot the map lacks lands no one through any door, not only
            // the target's own: the child fountain's from the Ice Cavern.
            let lands_here = rooms.lands(to_node, to_start);
            if !lands_here && alternative.is_none() {
                continue;
            }
            let beside_boss =
                target.is_some_and(|(t, _)| matches!(table.exit(t).kind, Kind::Boss(_)));
            // A live dungeon is left from the exit's room, at each water
            // level, and entered in its spot's, unless a moved door leads
            // in at the front: any door but a boss's. An overworld map is left from the exit's
            // region and entered in the spot's the door leads to, its own
            // or the one it stands in for.
            let ways: Vec<(String, Need, Option<Expr>)> = match boss {
                Some(way) => (doorways.ways(way, e.era)?.into_iter())
                    .map(|w| (w.from, w.need, Some(w.link)))
                    .collect(),
                None => (rooms.leave(&e.from, &e.to, &e.to_start)?.into_iter())
                    .map(|from| (from, Need::Always, None))
                    .collect(),
            };
            for (leaves, asks, link) in ways {
                let and = |need: &Need| match asks {
                    Need::Always => need.clone(),
                    _ => Need::All(vec![asks.clone(), need.clone()]),
                };
                let (need, own) = (and(&need), and(&own));
                let leaves = regions.leave(&leaves, e.name.as_deref());
                // A dungeon's copy for an era its exit's map doesn't have,
                // like child Link leaving Ganon's Castle for the adult Market.
                let Ok(from) = at(&leaves, e.era) else {
                    continue;
                };
                if let Some(alternative) = &alternative {
                    let alternative = match to_node == e.to {
                        true => rooms.arrive(alternative, to_start)?,
                        false => alternative.clone(),
                    };
                    let alternative = regions.arrive(&alternative, to_start);
                    if let Ok(to) = at(&alternative, e.era) {
                        let swaps = book.alternative(to_node, ctx)?;
                        let theirs = Need::All(vec![theirs.clone(), swaps.clone()]);
                        via(edges.len(), own.clone(), theirs, link.as_ref());
                        edges.push(Edge {
                            from: Some(from),
                            to,
                            need: Need::All(vec![need.clone(), swaps]),
                            words: None,
                        });
                    }
                }
                if !lands_here {
                    continue;
                }
                let inner = to_node == e.to || beside_boss;
                let lands = match inner || rooms.area_lands(to_node, to_start) {
                    true => rooms.arrive(to_node, to_start)?,
                    false => to_node.to_owned(),
                };
                let lands = regions.arrive(&lands, to_start);
                let Ok(to) = at(&lands, e.era) else {
                    continue;
                };
                via(edges.len(), own, theirs.clone(), link.as_ref());
                edges.push(Edge {
                    from: Some(from),
                    to,
                    need: need.clone(),
                    words: words.clone(),
                });
            }
        }
    }
    for rule in &book.exits {
        if ruled.contains(&(rule.from.as_str(), rule.to.as_str())) {
            ensure!(
                !rule.added,
                "{} to {} is in the data, so not added",
                rule.from,
                rule.to
            );
            continue;
        }
        ensure!(rule.added, "no exit from {} to {}", rule.from, rule.to);
        let need = book.need(&rule.expr, ctx)?;
        // Ganondorf's keys are asked here, and leave words that don't say
        // all it asks. Any other boss's are asked at his doorway.
        let locked = keys::boss_room_of(&rule.to).is_some() && !doorways::past(rooms, &rule.to);
        let words = (!locked).then(|| rule.expr.clone());
        let to_eras = eras_of(&scan.places, &rule.to);
        for era in eras_of(&scan.places, &rule.from) {
            let to_era = match to_eras.contains(&era) {
                true => era,
                false => *to_eras
                    .first()
                    .with_context(|| format!("no place {}", rule.to))?,
            };
            let keys = match locked {
                true => super::worst::boss_door_need(book, rooms, &rule.to, to_era, ctx)?,
                false => None,
            };
            let need = match keys {
                Some(keys) => Need::All(vec![need.clone(), keys]),
                None => need.clone(),
            };
            for from in rooms.leave(&rule.from, &rule.to, world::NO_START_POS)? {
                edges.push(Edge {
                    from: Some(at(&from, era)?),
                    to: at(&rule.to, to_era)?,
                    need: need.clone(),
                    words: words.clone(),
                });
            }
        }
    }
    Ok((edges, vias))
}

#[cfg(test)]
pub(super) mod tests {
    use oot_api::Area;

    use std::collections::HashMap;

    use ounce_romfs::Romfs;

    use super::super::World;

    use crate::dungeon::Dungeon;
    use crate::entrances::{Entrances, Table};
    use crate::known::{MapName, Name, actor, item, map};

    use crate::rules::{Ctx, Have};
    use crate::settings::{
        AdultJabu, At, Bombchus, Bridge, DoorOfTime, DungeonEntrances, NewGame, Setting, Words,
    };
    use crate::vocab::{Beat, Item};
    use crate::world::Era;

    /// A world whose dungeon doors shuffle, with `doors` rolled.
    pub(in crate::logic) fn shuffled(romfs: &Romfs, doors: Entrances, on: &[Setting]) -> World {
        let new_game = crate::settings::NewGame {
            dungeon_entrances: DungeonEntrances::On,
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(romfs, &new_game).unwrap();
        let book = crate::rules::Book::load().unwrap();
        World::build(romfs, &book, &Ctx::new(&new_game, &doors), &checks).unwrap()
    }

    /// Each need on an edge from `from` to `to`, written out.
    fn needs(
        world: &World,
        (from, from_era): (impl ToString, Era),
        (to, to_era): (impl ToString, Era),
    ) -> Vec<String> {
        let (from, to) = ((from.to_string(), from_era), (to.to_string(), to_era));
        (world.edges.iter())
            .filter(|e| e.from.is_some_and(|f| world.places[f] == from))
            .filter(|e| world.places[e.to] == to)
            .map(|e| e.need.to_string())
            .collect()
    }

    /// The tunnel between the lake and Zora's Domain is shut at both ends for
    /// an adult: the lake's by its ice until it fills, and the Domain's until
    /// it thaws. Morpha's fall does both, and a setting does each.
    #[test]
    fn adult_dives_the_lakes_tunnel_only_with_both_ends_open() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (lake, frozen) = (map::HYRULE_FIELD_ADULT, map::ZORA_DOMAIN_ADULT);
        let thawed = map::ZORA_DOMAIN_ADULT_ALTERNATIVE;
        let morpha = Beat::Morpha.id();
        let opens = |on: &[Setting], beat: &[&str], from: &MapName, to: &MapName| {
            let world = shuffled(&romfs, Entrances::default(), on);
            let mut have = Have::default();
            have.add(item::SCALE_SILVER);
            beat.iter().for_each(|b| have.add(b));
            let at = |p: usize, map: &MapName| {
                let (node, era) = &world.places[p];
                *era == Era::Adult && node.split('#').next() == Some(map.get())
            };
            (world.edges.iter())
                .filter(|e| e.from.is_some_and(|f| at(f, from)) && at(e.to, to))
                .any(|e| e.need.met(&have, Era::Adult))
        };
        let (full, melted) = (Setting::LakeRefilled, Setting::ZorasDomainThawed);
        for (from, to) in [(lake, thawed), (thawed, lake)] {
            let opens = |on: &[Setting], beat: &[&str]| opens(on, beat, from, to);
            assert!(!opens(&[], &[]), "{from} to {to} as the game starts");
            assert!(opens(&[], &[&morpha]), "{from} to {to} past Morpha");
            // Link stands in the thawed map only once it's thawed, so the way
            // out of it asks for the lake alone.
            let inside = from == thawed;
            assert_eq!(
                opens(&[full], &[]),
                inside,
                "{from} to {to}, the lake alone"
            );
            assert!(!opens(&[melted], &[]), "{from} to {to}, the Domain alone");
            assert!(opens(&[full, melted], &[]), "{from} to {to}, both");
        }
        for (from, to) in [(lake, frozen), (frozen, lake)] {
            assert!(
                !opens(&[full, melted], &[&morpha], from, to),
                "through the ice"
            );
        }
    }

    #[test]
    fn a_moved_door_keeps_its_rule_adds_the_inside_and_leads_back_out() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = shuffled(&romfs, Entrances::default(), &[]);
        let moved = shuffled(
            &romfs,
            Entrances::swapped(
                &Table::read(&romfs).unwrap(),
                Dungeon::DekuTree,
                Dungeon::FireTemple,
            ),
            &[],
        );
        let deku = (map::INSIDE_THE_DEKU_TREE, Era::Child);
        let fire = (map::FIRE_TEMPLE, Era::Child);
        // The forest's part the door stands in, not where Link lands.
        let forest = |n: &str| n.split('#').next() == Some(map::KOKIRI_FOREST_CHILD.get());
        let door = (vanilla.edges.iter())
            .filter(|e| vanilla.places[e.to] == (deku.0.to_string(), Era::Child))
            .filter_map(|e| e.from.map(|f| &vanilla.places[f].0))
            .find(|n| forest(n))
            .expect("a forest part leads into the Deku Tree");
        let kokiri = (door.as_str(), Era::Child);
        let rule = needs(&vanilla, kokiri, deku);
        assert_eq!(rule.len(), 1);
        // The Deku Tree's door rule, and no heat: the Fire Temple's
        // entrance room is cool, its hot rooms ask the tunic on the way in.
        let [fire_door] = &needs(&moved, kokiri, fire)[..] else {
            panic!("one door into the Fire Temple");
        };
        assert!(fire_door.starts_with(&rule[0]), "{fire_door}");
        assert!(
            !fire_door.contains(actor::ARMOR_ADULT_GORON.get()),
            "{fire_door}"
        );
        assert!(needs(&moved, kokiri, deku).is_empty());
        let fire_place = (fire.0.to_string(), Era::Child);
        assert!((moved.edges.iter()).any(|e| {
            e.from.is_some_and(|f| moved.places[f] == fire_place)
                && forest(&moved.places[e.to].0)
                && moved.places[e.to].1 == Era::Child
        }));
        // The temple's door stands on the crater's floor, one of its parts.
        let crater = |n: &str| n.split('#').next() == Some(map::DEATH_MOUNTAIN_CRATER_ADULT.get());
        let adult_deku = (map::INSIDE_THE_DEKU_TREE, Era::Adult);
        let floor = (moved.edges.iter())
            .filter(|e| moved.places[e.to] == (adult_deku.0.to_string(), Era::Adult))
            .filter_map(|e| e.from.map(|f| &moved.places[f].0))
            .find(|n| crater(n))
            .expect("a crater part leads into the Deku Tree");
        assert!(!needs(&moved, (floor, Era::Adult), adult_deku).is_empty());
        assert!(!needs(&moved, adult_deku, (floor, Era::Adult)).is_empty());
    }

    /// Whether logic beats the seed `new_game` with every item the checks
    /// hold and the setting adds, as fill gets them: the rewards stay with
    /// their bosses.
    fn beaten(romfs: &Romfs, new_game: &NewGame, doors: &Entrances) -> bool {
        let checks = crate::holders::roster::dealt(romfs, new_game).unwrap();
        let book = crate::rules::Book::load().unwrap();
        let world = World::build(romfs, &book, &Ctx::new(new_game, doors), &checks).unwrap();
        let added = crate::pool::added(new_game);
        let pool = checks.iter().map(crate::keys::held).chain(added);
        let all = crate::logic::held::everything(&crate::logic::held::start(new_game), pool);
        world.beaten(&world.play(&all, &HashMap::new()).have)
    }

    /// Doors shuffled, Jabu-Jabu's mouth and the Door of Time
    /// open (so the Zora's Sapphire inside Jabu never holds adult back), and
    /// `adult_jabu`. The bridge is the game's own, and Bombchus have their
    /// default cap, for the Spirit trial.
    fn jabu_seed(adult_jabu: AdultJabu) -> NewGame {
        NewGame {
            dungeon_entrances: DungeonEntrances::On,
            adult_jabu,
            on: Words::of([
                At::On(Setting::JabuOpen),
                DoorOfTime::Open.at(),
                Bridge::Vanilla.at(),
                Bombchus::Free.at(),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn the_water_temple_behind_jabu_jabus_door_needs_adult_jabu_jabu() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Jabu-Jabu stays child Link's, behind Dodongo's Cavern's door, so
        // his Barinade still gives the Song of Time its third stone.
        let water = || {
            Entrances::cycled(
                &Table::read(&romfs).unwrap(),
                &[
                    Dungeon::JabuJabu,
                    Dungeon::WaterTemple,
                    Dungeon::DodongosCavern,
                ],
            )
        };
        let vanilla = Entrances::default();
        assert!(beaten(&romfs, &jabu_seed(AdultJabu::Off), &vanilla));
        assert!(!beaten(&romfs, &jabu_seed(AdultJabu::Off), &water()));
        assert!(beaten(&romfs, &jabu_seed(AdultJabu::Always), &water()));
        // Morpha waits in the Water Temple, behind the door he'd open.
        assert!(!beaten(
            &romfs,
            &jabu_seed(AdultJabu::AfterMorpha),
            &water()
        ));
    }

    #[test]
    fn adult_jabu_jabu_keeps_jabus_own_checks_childs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            dungeon_entrances: DungeonEntrances::Off,
            ..jabu_seed(AdultJabu::Always)
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let book = crate::rules::Book::load().unwrap();
        let world = World::build(&romfs, &book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let jabu = (map::INSIDE_JABU_JABU_BELLY, Era::Adult);
        // The fountain's part the door stands in.
        let in_fountain = |n: &str| n.split('#').next() == Some(map::ZORA_FOUNTAIN_ADULT.get());
        let fountain = (world.edges.iter())
            .filter(|e| world.places[e.to] == (jabu.0.to_string(), Era::Adult))
            .filter_map(|e| e.from.map(|f| &world.places[f]))
            .find(|(n, era)| in_fountain(n) && *era == Era::Adult)
            .expect("a fountain part leads into Jabu-Jabu");
        let [door] = &needs(&world, (&fountain.0, Era::Adult), jabu)[..] else {
            panic!("one adult door into Jabu-Jabu");
        };
        // Its tentacles take child Link's Boomerang.
        assert!(door.contains("child"), "{door}");
    }

    #[test]
    fn a_dungeon_behind_a_moved_door_needs_what_it_needs_inside() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let doors = Entrances::swapped(
            &Table::read(&romfs).unwrap(),
            Dungeon::DekuTree,
            Dungeon::WaterTemple,
        );
        let world = shuffled(&romfs, doors, &[Setting::AdultDekuTree]);
        let place =
            |node: &Name, era| (world.places.iter()).position(|p| *p == (node.to_string(), era));
        let into = |era| {
            let (from, to) = (
                place(map::KOKIRI_FOREST_CHILD, era),
                place(map::WATER_TEMPLE, era),
            );
            let from = from.or(place(map::KOKIRI_FOREST_ADULT, era));
            (world.edges.iter())
                .filter(move |e| e.from == from && Some(e.to) == to)
                .collect::<Vec<_>>()
        };
        let have = crate::rules::holding(&[Item::Hookshot, Item::ZoraTunic]);
        let open = |have: &Have, era| into(era).iter().any(|e| e.need.met(have, era));
        assert!(!open(&have, Era::Adult), "no Iron Boots");
        let have = crate::rules::holding(&[Item::Hookshot, Item::ZoraTunic, Item::IronBoots]);
        assert!(open(&have, Era::Adult));
        assert!(!open(&have, Era::Child), "a child wears neither");
    }

    /// A shuffled exit into a region lands in it and takes the region's
    /// links: Hyrule Field's way into Gerudo Valley, led where the
    /// fortress's way out goes, lands on the valley's fortress side, which
    /// reaches the fortress but not the field side without the crossing.
    #[test]
    fn a_shuffled_exit_into_a_region_takes_its_links() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        // Any of the field's ways into the valley.
        let way_in = (table.exits().iter())
            .find(|e| e.id.starts_with("hyrule-field>gerudo-valley"))
            .unwrap();
        let led = [(way_in.id.as_str(), "gerudo-fortress>gerudo-valley")];
        let world = shuffled(&romfs, Entrances::led(&table, &led), &[]);
        let place = |node: &str| {
            let at = world
                .places
                .iter()
                .position(|p| p.0 == node && p.1 == Era::Adult);
            at.unwrap_or_else(|| panic!("no place {node}"))
        };
        let vanilla = shuffled(&romfs, Entrances::led(&table, &[]), &[]);
        let side = place(&valley_landing(
            &vanilla,
            map::GERUDO_FORTRESS_ADULT,
            Era::Adult,
        ));
        let field = place(map::HYRULE_FIELD_ADULT.get());
        let valley = place(&valley_landing(
            &vanilla,
            map::HYRULE_FIELD_ADULT,
            Era::Adult,
        ));
        let fortress = place(map::GERUDO_FORTRESS_ADULT.get());
        assert!(
            !needs(
                &world,
                (map::HYRULE_FIELD_ADULT, Era::Adult),
                (&world.places[side].0, Era::Adult)
            )
            .is_empty(),
            "the field's way in lands on the fortress side"
        );
        let have = Have::default();
        // Return to Start aside: it lands in the market, a walk from the field.
        let walking = |p: usize| !world.places[p].0.starts_with(map::MARKET_ADULT.get());
        let seen = world.seen_in(&[side], &walking, &have);
        assert!(seen[fortress], "the fortress's door stands on its side");
        assert!(!seen[valley] && !seen[field], "the bridge stands between");
        let have = crate::rules::holding(&[Item::Longshot]);
        let seen = world.seen_in(&[side], &walking, &have);
        assert!(seen[valley] && seen[field], "the Longshot crosses");
    }

    /// An exit led to an adult-only door's arrival leads adult there and
    /// child nowhere: the Gerudo Valley gate's block names a child map, the
    /// field, which has no such arrival.
    #[test]
    fn an_arrival_only_one_era_has_lands_the_other_at_its_counterpart() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let exits = table.exits();
        let gate = (exits.iter())
            .find(|e| {
                let pair = e.pair.map(|p| exits[p].from.as_str());
                e.from == "GerudoValley" && pair == Some("GerudoFortress")
            })
            .unwrap();
        let way = (exits.iter())
            .find(|e| e.id.starts_with("kakariko-village>hyrule-field"))
            .unwrap();
        let led = [(way.id.as_str(), gate.id.as_str())];
        let world = shuffled(&romfs, Entrances::led(&table, &led), &[]);
        let kakariko = |era| match era {
            Era::Child => map::KAKARIKO_VILLAGE_CHILD,
            Era::Adult => map::KAKARIKO_VILLAGE_ADULT,
        };
        let adult = needs(
            &world,
            (kakariko(Era::Adult), Era::Adult),
            (map::GERUDO_FORTRESS_ADULT, Era::Adult),
        );
        assert!(!adult.is_empty(), "adult reaches the fortress");
        let child = needs(
            &world,
            (kakariko(Era::Child), Era::Child),
            (map::GERUDO_VALLEY_CHILD, Era::Child),
        );
        assert!(!child.is_empty(), "child lands in the valley");
        let field = needs(
            &world,
            (kakariko(Era::Child), Era::Child),
            (map::HYRULE_FIELD_CHILD, Era::Child),
        );
        assert!(field.is_empty(), "the field's way moved: {field:?}");
    }

    /// The maps each edge from a place in map `from`, for `era`, lands in,
    /// with the place's region.
    fn lands_from(world: &World, from: &str, era: Era) -> Vec<String> {
        (world.edges.iter())
            .filter_map(|e| Some((&world.places[e.from?], &world.places[e.to])))
            .filter(|(f, t)| f.0.split('#').next() == Some(from) && f.1 == era && t.1 == era)
            .map(|(_, t)| t.0.clone())
            .collect()
    }

    /// Where a map's way into Gerudo Valley lands Link of an age.
    fn valley_landing(world: &World, from: &Name, era: Era) -> String {
        let valley = match era {
            Era::Adult => map::GERUDO_VALLEY_ADULT.get(),
            Era::Child => map::GERUDO_VALLEY_CHILD.get(),
        };
        (lands_from(world, from.get(), era).into_iter())
            .find(|t| t.split('#').next() == Some(valley))
            .unwrap_or_else(|| panic!("{from} leads {era:?} into no part of {valley}"))
    }

    /// A door in a map with no era boots a marker for a target landing by
    /// age, and the hook lands Link's age: adult out of the Bottom of the
    /// Well, led to the fortress's way into the valley, lands on the
    /// valley's fortress side, and child at the valley's field side.
    #[test]
    fn a_door_with_no_era_lands_each_age_at_its_own_landing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let led = [(
            "bottom-of-the-well>kakariko-village",
            "gerudo-fortress>gerudo-valley",
        )];
        let world = shuffled(&romfs, Entrances::led(&table, &led), &[]);
        let vanilla = shuffled(&romfs, Entrances::led(&table, &[]), &[]);
        let well = map::BOTTOM_OF_THE_WELL.get();
        let side = valley_landing(&vanilla, map::GERUDO_FORTRESS_ADULT, Era::Adult);
        let adult = lands_from(&world, well, Era::Adult);
        assert!(adult.contains(&side), "adult: {adult:?}");
        let child = lands_from(&world, well, Era::Child);
        let field_side = valley_landing(&vanilla, map::HYRULE_FIELD_CHILD, Era::Child);
        assert!(child.contains(&field_side), "child: {child:?}");
    }

    /// The Ice Cavern's way out lands at a spot only the adult's Zora's
    /// Fountain has, so child borrows the arrival from Zora's Domain: led
    /// there, the Deku Tree's way out lands adult in the adult fountain,
    /// and it and Jabu-Jabu's way out, whose own map is the child
    /// fountain, land child where Zora's Domain's way in does. Every door
    /// lands an age at a target alike, which the exported world relies on.
    #[test]
    fn the_ice_caverns_way_out_lands_child_at_the_arrival_from_zoras_domain() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let ice = "ice-cavern>zora-fountain@zora-fountain-from-ice-cavern";
        let (deku, jabu) = (map::INSIDE_THE_DEKU_TREE, map::INSIDE_JABU_JABU_BELLY);
        let led = [
            ("inside-the-deku-tree>kokiri-forest", ice),
            ("inside-jabu-jabu-belly>zora-fountain", ice),
        ];
        let world = shuffled(&romfs, Entrances::led(&table, &led), &[]);
        let vanilla = shuffled(&romfs, Entrances::led(&table, &[]), &[]);
        let in_map = |t: &String, map: &MapName| t.split('#').next() == Some(map.get());
        let adult = lands_from(&world, deku.get(), Era::Adult);
        assert!(adult.iter().any(|t| in_map(t, map::ZORA_FOUNTAIN_ADULT)));
        let domain = (lands_from(&vanilla, map::ZORA_DOMAIN_CHILD.get(), Era::Child).into_iter())
            .find(|t| in_map(t, map::ZORA_FOUNTAIN_CHILD))
            .expect("Zora's Domain leads child into the fountain");
        for from in [deku, jabu] {
            let child = lands_from(&world, from.get(), Era::Child);
            assert!(child.contains(&domain), "{from}: {child:?}");
        }
    }

    /// Child Link in Ganon's Castle grounds (a dungeon door into the
    /// castle) leaves through the gate to the child Market, not the adult
    /// one the gate's adult copy names.
    #[test]
    fn child_leaves_ganons_castle_grounds_for_the_child_market() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let world = shuffled(&romfs, Entrances::led(&table, &[]), &[]);
        let child = lands_from(&world, map::GANON_CASTLE.get(), Era::Child);
        let market = |m: &MapName| child.iter().any(|c| c.split('#').next() == Some(m.get()));
        assert!(market(map::MARKET_CHILD), "child: {child:?}");
        assert!(!market(map::MARKET_ADULT), "child: {child:?}");
    }

    /// Rolled overworld layouts, grottos among them, build a world in
    /// every mix: a rule whose exit leads nowhere for an era is still the
    /// data's own.
    #[test]
    fn rolled_overworld_layouts_build() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let mut rng = crate::rng::Rng::new(1);
        for (mixed, decoupled) in [(false, false), (true, false), (false, true), (true, true)] {
            let shuffle = crate::entrances::Shuffle {
                dungeons: DungeonEntrances::On,
                overworld: true,
                bosses: true,
                interiors: false,
                grottos: true,
                mixed,
                decoupled,
                spawns: false,
                songs: false,
                owls: false,
            };
            for _ in 0..3 {
                let rolled = Entrances::roll(&table, shuffle, &[], &mut rng).unwrap();
                shuffled(&romfs, rolled, &[]);
            }
        }
    }

    /// Dampé's race ends at the windmill's back door, in its own part of
    /// the village, burning or not: not where the field's way in lands.
    #[test]
    fn burning_kakariko_is_entered_where_its_exit_lands() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load()
            .unwrap()
            .with_live(Area::KakarikoVillage.word());
        let new_game = crate::settings::NewGame::default();
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let (alt, graveyard) = (
            map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE.get(),
            map::GRAVEYARD_ADULT.get(),
        );
        let name = |i: usize| world.places[i].0.as_str();
        let lands: std::collections::BTreeSet<&str> = (world.edges.iter())
            .filter(|e| e.from.is_some_and(|f| name(f).starts_with(graveyard)))
            .map(|e| name(e.to))
            .filter(|to| to.starts_with(alt))
            .collect();
        assert!(lands.contains(alt), "{lands:?}");
        assert!(lands.iter().any(|to| *to != alt), "{lands:?}");
    }

    /// The Door of Time's exits, which the rule files add, leave from the
    /// Master Sword's pedestal once the Market is live: child Link reaches
    /// the adult Market from the child one.
    #[test]
    fn the_master_sword_takes_link_between_the_markets() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load()
            .unwrap()
            .with_live(Area::Market.word());
        let new_game = crate::settings::NewGame::default();
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let (child, adult) = (map::MARKET_CHILD.get(), map::MARKET_ADULT.get());
        let name = |i: usize| world.places[i].0.as_str();
        let crosses = |from: &str, to: &str| {
            (world.edges.iter())
                .any(|e| e.from.is_some_and(|f| name(f).starts_with(from)) && name(e.to) == to)
        };
        assert!(crosses(child, adult));
        assert!(crosses(adult, child));
    }
}
