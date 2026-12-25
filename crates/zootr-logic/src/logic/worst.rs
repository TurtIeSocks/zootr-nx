//! Each dungeon's key rules: the worst-order calculator
//! ([`crate::engine::worst`]) over the world logic plays, one part at each
//! age a node.

use std::collections::HashMap;

use anyhow::{Context, Result, bail, ensure};

use super::regions::map_of;
use super::rooms::RoomPlaces;
use super::scope::Scope;
use super::{Place, World};
use crate::dungeon::Dungeon;
use crate::engine::worst::{self, Form, Graph};
use crate::lang::setting_id;
use crate::rules::rooms::key_rules::KeyRule;
use crate::rules::rooms::tree;
use crate::rules::rooms::{LOCK, room_part};
use crate::rules::{ALWAYS, Book, Ctx, Expr, NEVER, Need};
use crate::settings::Setting;
use crate::vocab;
use crate::world::Era;

/// A word of the dungeon's links, at the one age it means anything at
/// when its rule names `adult` or `child`. `None` for a need built up
/// with no words (a gate's): the worst player meets it, and no rule
/// credits Link with it.
pub type Atom = Option<(String, Option<Era>)>;

/// The graph of one dungeon, and what each of its numbers stands for.
struct Build<'a> {
    book: &'a Book,
    ctx: &'a Ctx,
    /// The scope's places, by node.
    places: Vec<usize>,
    words: Vec<Atom>,
    locks: Vec<u64>,
    /// Each flag a source in the dungeon sets, by its resolved name.
    flags: HashMap<String, usize>,
    /// Each word's need, resolved once.
    resolved: HashMap<String, Need>,
}

pub use crate::lang::SETTING;
pub const OPEN: Setting = Setting::DungeonShortcuts;

/// Whether `need` asks for an age anywhere.
fn aged(need: &Need) -> bool {
    match need {
        Need::Era(_) => true,
        Need::All(ns) | Need::Any(ns) => ns.iter().any(aged),
        _ => false,
    }
}

fn all(forms: Vec<Form>) -> Form {
    let mut out = Vec::new();
    for f in forms {
        match f {
            Form::False => return Form::False,
            Form::True => {}
            Form::All(fs) => out.extend(fs),
            f => out.push(f),
        }
    }
    match out.len() {
        0 => Form::True,
        1 => out.remove(0),
        _ => Form::All(out),
    }
}

fn any(forms: Vec<Form>) -> Form {
    let mut out = Vec::new();
    for f in forms {
        match f {
            Form::True => return Form::True,
            Form::False => {}
            Form::Any(fs) => out.extend(fs),
            f => out.push(f),
        }
    }
    match out.len() {
        0 => Form::False,
        1 => out.remove(0),
        _ => Form::Any(out),
    }
}

impl Build<'_> {
    fn form(&mut self, expr: &Expr, era: Era) -> Result<Form> {
        Ok(match expr {
            Expr::Word(w) => self.word(w, era)?,
            Expr::All(es) => all(es
                .iter()
                .map(|e| self.form(e, era))
                .collect::<Result<_>>()?),
            Expr::Any(es) => any(es
                .iter()
                .map(|e| self.form(e, era))
                .collect::<Result<_>>()?),
        })
    }

    fn word(&mut self, w: &str, era: Era) -> Result<Form> {
        if let Some(id) = w.strip_prefix(LOCK) {
            let id: u64 = id.parse().with_context(|| format!("`{w}`"))?;
            let at = self.locks.iter().position(|&l| l == id);
            let at = at.unwrap_or_else(|| {
                self.locks.push(id);
                self.locks.len() - 1
            });
            return Ok(Form::Lock(at));
        }
        ensure!(
            !w.starts_with("keys:"),
            "`{w}`: a dungeon the calculator counts names its locks, not its keys"
        );
        match w {
            ALWAYS => return Ok(Form::True),
            NEVER => return Ok(Form::False),
            "adult" => {
                return Ok(if era == Era::Adult {
                    Form::True
                } else {
                    Form::False
                });
            }
            "child" => {
                return Ok(if era == Era::Child {
                    Form::True
                } else {
                    Form::False
                });
            }
            _ => {}
        }
        if !self.resolved.contains_key(w) {
            let need = self.book.need(&Expr::Word(w.into()), self.ctx)?;
            self.resolved.insert(w.into(), need);
        }
        let need = &self.resolved[w];
        if let Need::Flag(f) = need
            && let Some(&i) = self.flags.get(f)
        {
            return Ok(Form::Flag(i));
        }
        // The seed settles it, not the player: `logic keys` asks both ways.
        if w.strip_prefix(SETTING)
            .is_some_and(|s| setting_id(s) == OPEN.word())
        {
            match need {
                Need::Always => return Ok(Form::True),
                Need::Never => return Ok(Form::False),
                _ => {}
            }
        }
        Ok(self.atom(Some((w.to_owned(), aged(need).then_some(era)))))
    }

    fn atom(&mut self, atom: Atom) -> Form {
        let at = self.words.iter().position(|a| *a == atom);
        Form::Word(at.unwrap_or_else(|| {
            self.words.push(atom);
            self.words.len() - 1
        }))
    }
}

/// A dungeon's graph, and what each of its numbers stands for.
pub struct Built {
    pub graph: Graph,
    /// Each node's place in the world.
    pub places: Vec<usize>,
    pub words: Vec<Atom>,
    /// Each word's need, resolved.
    pub resolved: HashMap<String, Need>,
    /// Each gate's arc, with the need and age of the edge it stands for:
    /// the gates share one word, which no rule credits Link with.
    pub gates: Vec<(usize, Need, Era)>,
}

/// The graph of `dungeon`, which `scope` holds in `world`.
pub fn graph(
    world: &World,
    book: &Book,
    ctx: &Ctx,
    scope: &Scope,
    dungeon: Dungeon,
) -> Result<Built> {
    let node = dungeon.name().get();
    let places: Vec<usize> = (0..world.places.len()).filter(|&i| scope.kept[i]).collect();
    let at: HashMap<usize, usize> = places.iter().enumerate().map(|(n, &p)| (p, n)).collect();
    let mut b = Build {
        book,
        ctx,
        places,
        words: Vec::new(),
        locks: Vec::new(),
        flags: HashMap::new(),
        resolved: HashMap::new(),
    };
    let set: Vec<_> = (world.sources.iter())
        .filter(|s| s.gives == super::Gives::Flag)
        .filter(|s| s.places.iter().any(|p| at.contains_key(p)))
        .collect();
    for s in &set {
        let next = b.flags.len();
        b.flags.entry(s.item.clone()).or_insert(next);
    }
    let mut sources = Vec::new();
    for s in set {
        let expr = (s.words.as_ref()).with_context(|| format!("source {}: no words", s.name))?;
        for &p in s.places.iter().filter(|p| at.contains_key(p)) {
            let need = b.form(expr, world.places[p].1)?;
            let flag = b.flags[&s.item];
            sources.push(worst::Source {
                at: vec![at[&p]],
                need,
                flag,
            });
        }
    }
    let boss = dungeon.boss().map(|r| r.get());
    let boss_rule = |to: &str| {
        let rules: Vec<_> = (book.exits.iter())
            .filter(|r| r.from == node && r.to == to)
            .collect();
        match rules[..] {
            [r] => Ok(&r.expr),
            _ => bail!("{} exits from {node} to {to}", rules.len()),
        }
    };
    let mut arcs = Vec::new();
    let mut gates = Vec::new();
    let links = world.boss_links();
    for (i, e) in world.edges.iter().enumerate() {
        let Some(from) = e.from else { continue };
        let (Some(&f), Some(&t)) = (at.get(&from), at.get(&e.to)) else {
            continue;
        };
        let (to, era) = (&world.places[e.to].0, world.places[from].1);
        let need = match e.words.as_ref().or(links.get(&i).copied()) {
            Some(words) => b.form(words, era)?,
            None if Some(to.as_str()) == boss => b.form(boss_rule(to)?, era)?,
            // A door between maps that asks nothing.
            None if e.need == Need::Always => Form::True,
            None => {
                gates.push((arcs.len(), e.need.clone(), era));
                b.atom(None)
            }
        };
        if need != Form::False {
            arcs.push(worst::Arc {
                from: f,
                to: t,
                need,
            });
        }
    }
    let starts = (scope.from.iter().flatten())
        .filter_map(|p| at.get(p).copied())
        .collect();
    ensure!(
        b.words.len() <= worst::MAX_WORDS,
        "{node}: {} words",
        b.words.len()
    );
    let graph = Graph {
        nodes: b.places.len(),
        starts,
        arcs,
        sources,
        words: b.words.len(),
        locks: b.locks.len(),
        flags: b.flags.len(),
    };
    Ok(Built {
        graph,
        places: b.places,
        words: b.words,
        resolved: b.resolved,
        gates,
    })
}

/// How a keys file names `place`, beside dungeon `node`'s map: its room
/// and part (`12b`), else its map's place word and part
/// (`desert-colossus-adult#01d`), never a map's name.
pub fn label(rooms: &RoomPlaces, node: &str, place: &str) -> Result<String> {
    match rooms.part_at(node, place) {
        Some((room, part)) => Ok(room_part(room, part)),
        None => past(place),
    }
}

/// How a keys file names `place`, past a dungeon's rooms ([`label`]).
fn past(place: &str) -> Result<String> {
    let (map, part) = place
        .split_once('#')
        .map_or((place, None), |(m, p)| (m, Some(p)));
    let word = vocab::Place::from_name(map).with_context(|| format!("{place}: no place word"))?;
    Ok(match part {
        Some(p) => format!("{word}#{p}"),
        None => word.to_string(),
    })
}

/// The small key rule `place` takes from its dungeon's keys file: `None`
/// where no dungeon's rules reach it (outside the dungeons, or one that
/// keeps its hand table), and `Some(None)` where its dungeon's rules ask
/// it no key. A boss room is its dungeon's.
pub fn rule_at<'b>(
    book: &'b Book,
    rooms: &RoomPlaces,
    (name, era): &Place,
) -> Result<Option<Option<&'b KeyRule>>> {
    let map = map_of(name);
    let find = |p: &'b tree::Place, part: &str| {
        let at = |e: Option<Era>| p.keys.iter().find(|r| r.part == part && r.era == e);
        at(Some(*era)).or_else(|| at(None))
    };
    let own = crate::keys::boss_room_of(map).map_or(map, |d| d.name().get());
    Ok(
        match book.places.iter().find(|p| p.rooms.as_deref() == Some(own)) {
            Some(p) if p.keys.is_empty() => None,
            Some(p) => Some(find(p, &label(rooms, own, name)?)),
            // An area's map is no dungeon's, though its places number rooms.
            // No keys file can name one with no place word.
            None => past(name).ok().and_then(|part| {
                let mut derived = book.places.iter().filter(|p| !p.keys.is_empty());
                derived.find_map(|p| find(p, &part)).map(Some)
            }),
        },
    )
}

/// The small keys `place` asks by [`rule_at`], resolved for `ctx`.
pub(super) fn small_keys(
    book: &Book,
    rooms: &RoomPlaces,
    place: &Place,
    ctx: &Ctx,
) -> Result<Option<Option<Need>>> {
    let Some(rule) = rule_at(book, rooms, place)? else {
        return Ok(None);
    };
    Ok(Some(rule.map(|r| book.need(&r.expr, ctx)).transpose()?))
}

/// What the way into `room` at `era` adds where it's a boss room: its
/// boss key and the small keys its rule asks, or its hand table's count
/// ([`crate::key_rooms::boss_door`]) where its dungeon keeps one.
pub(super) fn boss_door_need(
    book: &Book,
    rooms: &RoomPlaces,
    room: &str,
    era: Era,
    ctx: &Ctx,
) -> Result<Option<Need>> {
    door_need(book, rooms, room, &(room.to_owned(), era), ctx)
}

/// [`boss_door_need`] by the small key rule of `place`, the first past the
/// door.
pub(super) fn door_need(
    book: &Book,
    rooms: &RoomPlaces,
    room: &str,
    place: &Place,
    ctx: &Ctx,
) -> Result<Option<Need>> {
    let Some(dungeon) = crate::keys::boss_room_of(room) else {
        return Ok(None);
    };
    let small = match small_keys(book, rooms, place, ctx)? {
        Some(small) => small,
        None => crate::keys::smalls(dungeon, crate::key_rooms::boss_door(dungeon), ctx),
    };
    // Ganon's Castle's key may come from a goal: its word says which.
    let key = match dungeon == Dungeon::GanonsCastle {
        true => book.resolve(Setting::GanonsBossKey.word(), ctx)?,
        false => crate::keys::boss_key(dungeon),
    };
    Ok(Some(crate::keys::boss_door(key, small)))
}

/// Each dungeon the calculator counts: all with keys but the Water Temple,
/// which keeps its hand table until its levels are derived.
pub fn counted() -> impl Iterator<Item = Dungeon> {
    (crate::keys::DUNGEONS.into_iter()).filter(|&d| d != Dungeon::WaterTemple)
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::map;
    use crate::rules::Have;
    use crate::settings::NewGame;

    /// A place a keys file can't name is an error, not a dungeon that
    /// keeps its hand table.
    #[test]
    fn a_place_no_keys_file_can_name_is_an_error() {
        needs_names!();
        let mut book = Book::load().unwrap();
        let keyed = book.places.iter_mut().find(|p| !p.keys.is_empty()).unwrap();
        keyed.rooms = Some("FakeHall".into());
        let place = ("FakeHall".to_owned(), Era::Adult);
        let got = small_keys(&book, &RoomPlaces::default(), &place, &Ctx::for_checks());
        assert!(format!("{:#}", got.unwrap_err()).contains("no place word"));
    }

    /// The dungeon shortcuts give the worst player more doors to waste keys
    /// on: only a seed with them open asks for those keys.
    #[test]
    fn shut_shortcuts_ask_for_no_more_keys() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let shadow = (book.places.iter())
            .find(|p| p.rooms.as_deref() == Some(map::SHADOW_TEMPLE.get()))
            .unwrap();
        let rule = shadow.keys.iter().find(|r| r.part == "8").unwrap();
        let ctx = |on: bool| {
            let mut settings = crate::settings::favorites::randomizer();
            settings.extend([(OPEN, on.into())]);
            Ctx::unrolled(&NewGame::from_settings(&settings).unwrap())
        };
        let (shut, open) = (ctx(false), ctx(true));
        let one = Expr::Word("keys:shadow-temple:1".into());
        let met = |ctx: &Ctx| {
            let held = match book.need(&one, ctx).unwrap() {
                Need::Items { actors, count } => (actors[0].clone(), count),
                need => panic!("{need:?}"),
            };
            let mut have = Have::default();
            have.items.insert(held.0, held.1);
            let need = book.need(&rule.expr, ctx).unwrap();
            need.met(&have, Era::Adult)
        };
        assert!(met(&shut), "one key, as in the vanilla dungeon");
        assert!(!met(&open));
    }

    /// The Training Ground's maze right side opens from the lava room's
    /// west ledge with no key (the maintainer's play, 2026-12-08), or off
    /// the maze lobby on every key: in the worst order, Link spends the
    /// rest down the left side before its two doors (the key calculator).
    /// The maze path asks 4 either way.
    #[test]
    fn maze_right_opens_by_the_west_door_or_every_key() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::built_in().unwrap();
        // The Door of Time open, so adult Link goes without the Song of Time.
        let new_game = crate::settings::NewGame {
            keys: crate::settings::DungeonKeys::Singles,
            on: crate::settings::Words::of([crate::settings::DoorOfTime::Open]),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::unrolled(&new_game);
        let world = super::super::World::build(&romfs, book, &ctx, &checks).unwrap();
        let ring = crate::keys::ring(Dungeon::TrainingGround);
        let song = crate::known::item::MELODY_TIME_SONG.get();
        // The Maze Right Central, Side and Key Chests, then the Maze Path
        // First Chest.
        let chests = [
            Check::GerudoTrainingGroundMazeRightCentralChest,
            Check::GerudoTrainingGroundMazeRightSideChest,
            Check::GerudoTrainingGroundMazeRightKeyChest,
            Check::GerudoTrainingGroundMazePathFirstChest,
        ]
        .map(|p| p.hash());
        let got = |keys: u32, song_of_time: bool| {
            let mut all = crate::logic::held::all_of(&new_game, &checks);
            all.items.insert(ring.to_string(), keys);
            if !song_of_time {
                all.items.remove(song);
            }
            let sources =
                |s: &super::super::Source| s.item != ring && (song_of_time || s.item != song);
            let at = [world.start];
            let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
            let seen = world.seen(&play.have);
            chests.map(|hash| {
                (world.locations.iter())
                    .filter(|l| l.hash == hash && seen[l.place])
                    .any(|l| l.need.met(&play.have, Era::Adult))
            })
        };
        assert_eq!(got(0, true), [true, true, true, false]);
        assert_eq!(got(9, false), [true; 4]);
        assert_eq!(got(8, false), [false, false, false, true]);
        assert_eq!(got(3, false), [false; 4]);
    }
}
