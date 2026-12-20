//! The flags a shutter waits on, the rooms that set them, and what
//! setting each one needs, and the enemies an enemy counter waits on.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};

use super::all_of;
use super::floor::Floor;
use super::inputs::Whole;
use super::reach::{Reach, kill_reach, switch_reach};
use super::render::Traced;
use super::tuning::WITH;
use crate::derive::{ALWAYS, ENEMY_COUNTER};
use crate::enemies::shuffle::shuffles_hash;
use crate::gates::{Atom, Expr as GateExpr};
use crate::known::field;
use crate::nav::Level;
use crate::nav::graph::{Graph, dist};
use crate::rules::defeat::DEFEAT;
use crate::rules::kinds::Kind;
use crate::warp::Placement;

/// A flag a shutter waits on.
#[derive(Clone, Default)]
pub(in crate::derive) struct Lock {
    /// The game's name: code only, never written (the hook blocks it).
    pub name: String,
    /// The placements that set it: through a graph, or playing an event
    /// their params name.
    pub setters: BTreeSet<u64>,
    /// Each setter in words with its hash, for a setter with no kind.
    pub named: Vec<String>,
    /// Its room: its setters', or the room its name gives.
    pub room: Option<u32>,
    /// Whether clearing its room sets it: its setters are enemies to beat,
    /// or play an event (a fight, a talk), rather than a switch or torches.
    pub clears: bool,
    /// What reaches its hit switches where they hang, when a blade doesn't.
    pub reach: Option<Reach>,
    /// The one room it bars the door from, for a lattice on one side of
    /// its door (`side_of`): from the other side the door opens.
    pub side: Option<u32>,
    /// Its setters whose kind the seed may draw anew: its rule asks to
    /// `defeat` them rather than for their kinds' needs.
    pub defeats: Vec<u64>,
    /// The song every setter's event waits on before it sets it (a
    /// Triforce mark's), its word.
    pub song: Option<&'static str>,
}

impl Lock {
    pub fn hash(&self) -> u32 {
        murmur3(self.name.as_bytes())
    }

    /// Whether it holds the door from `from` to `to` shut. A flag only
    /// clearing a room sets (beating its enemies, an event its setters
    /// play) holds Link in that room; a flag a switch or torches set, or
    /// a fight elsewhere, holds the door shut both ways.
    pub fn holds(&self, from: u32, to: u32) -> bool {
        if self.side.is_some_and(|r| r != from) {
            return false;
        }
        let elsewhere = self.room.is_some_and(|r| r != from && r != to);
        (!self.setters.is_empty() && (!self.clears || elsewhere)) || self.room == Some(from)
    }
}

/// The room a door's lattice bars, for one placed on one side of its door
/// and named for that side: a door that locks Link in carries one each
/// side, each with the room index of its own side, and only the locked
/// side's waits on a flag (the Forest Temple's Bow Room). A lattice with
/// none of another room across its door (`placed`, within [`WITH`]) bars
/// it both ways: the Spirit Temple's silver rupee door numbers both its
/// lattices the Sun Block Room's, and stays shut from the alcove too,
/// where the statue switch's door numbers each its own side's. An area's
/// map numbers no rooms (`area`): its lattices keep their side.
pub(super) fn side_of(
    p: &Placement,
    placed: &[Placement],
    rooms_of: &HashMap<u64, u32>,
    area: bool,
) -> Option<u32> {
    let sides = [field::SWITCH_SHUTTER_MINUS_Z, field::SWITCH_SHUTTER_PLUS_Z];
    let sided =
        |q: &Placement| (q.label.as_deref()).is_some_and(|l| sides.iter().any(|s| s.get() == l));
    let room_of = |q: &Placement| rooms_of.get(&q.hash?).copied();
    let room = room_of(p).filter(|_| sided(p))?;
    if area {
        return Some(room);
    }
    let across = |q: &Placement| sided(q) && dist(q.pose.at, p.pose.at) < WITH;
    (placed.iter())
        .any(|q| across(q) && room_of(q).is_some_and(|r| r != room))
        .then_some(room)
}

/// The room a flag's name gives: `..._RoomB_...` is room 1.
pub(super) fn room_in_name(name: &str) -> Option<u32> {
    let (_, rest) = name.split_once("_Room")?;
    let mut chars = rest.chars();
    let letter = chars.next().filter(char::is_ascii_uppercase)?;
    matches!(chars.next(), Some('_') | None).then(|| letter as u32 - 'A' as u32)
}

/// The flags `expr` waits on, with the placements that set each. A flag
/// read only negated (`!flag`) holds nothing: the door is open until
/// something sets it, so it shuts behind Link at most, on the way he came.
pub(in crate::derive) fn locks_in(expr: &GateExpr, out: &mut BTreeMap<String, BTreeSet<u64>>) {
    walk(expr, false, out);
}

fn walk(expr: &GateExpr, negated: bool, out: &mut BTreeMap<String, BTreeSet<u64>>) {
    match expr {
        GateExpr::SetFlag(..) | GateExpr::Atom(Atom::Flag(_)) if negated => {}
        GateExpr::SetFlag(name, drives) => {
            let setters = drives
                .iter()
                .flat_map(GateExpr::atoms)
                .filter_map(|a| match a {
                    Atom::Actor { hash, .. } => *hash,
                    _ => None,
                });
            out.entry(name.clone()).or_default().extend(setters);
        }
        GateExpr::Atom(Atom::Flag(name)) => {
            out.entry(name.clone()).or_default();
        }
        GateExpr::And(v) | GateExpr::Or(v) => v.iter().for_each(|e| walk(e, negated, out)),
        GateExpr::Not(e) => walk(e, !negated, out),
        GateExpr::Const(_) | GateExpr::Atom(_) => {}
    }
}

/// Each enemy counter among `placed` with its lock's name and the enemies
/// its links (`links`) name: it stands in its doorway until they're beaten,
/// with no flag between (the Ice Cavern's Freezard bars), so they set its
/// lock as they would a flag.
pub(in crate::derive) fn counter_locks(
    placed: &[Placement],
    links: impl Fn(u64) -> Result<Vec<u64>>,
) -> Result<Vec<(u64, String, BTreeSet<u64>)>> {
    let counters = placed.iter().filter(|p| p.name.contains(ENEMY_COUNTER));
    counters
        .filter_map(|p| Some((p.hash?, &p.name)))
        .map(|(h, name)| Ok((h, format!("{name}_{h}"), links(h)?.into_iter().collect())))
        .collect()
}

/// A flag's needs, why and whether it's a guess, from what sets it. A
/// silver counter sets it once its puzzle's rupees are taken: `silver:`
/// its slug, each rupee named from `sets` (each puzzle's, by its slug).
pub(in crate::derive) fn flag_rule(
    lock: &Lock,
    kinds: &[&Kind],
    sets: &BTreeMap<String, Vec<u64>>,
) -> (String, String, bool) {
    let counters: Vec<&crate::silver::Puzzle> = (crate::silver::PUZZLES.iter())
        .filter(|p| lock.setters.contains(&p.counter))
        .collect();
    if !counters.is_empty() {
        let each = |p: &&crate::silver::Puzzle| {
            let rupees: Vec<String> = (sets.get(&p.slug).into_iter().flatten())
                .map(u64::to_string)
                .collect();
            format!(
                "silver rupee counter {} sets it once its rupees are taken ({})",
                p.counter,
                rupees.join(", ")
            )
        };
        let words: Vec<String> = counters
            .iter()
            .map(|p| format!("silver:{}", p.slug))
            .collect();
        let why = counters.iter().map(each).collect::<Vec<_>>().join("; or ");
        return (words.join(" or "), why, false);
    }
    if lock.setters.is_empty() {
        let why = "set by clearing the room: what clears it isn't traced yet".to_owned();
        return (ALWAYS.into(), why, true);
    }
    if kinds.is_empty() {
        if let Some(song) = lock.song {
            let why = format!("{} sets it on {song}", lock.named.join(", "));
            return (song.into(), why, false);
        }
        let why = format!(
            "clearing its room sets it ({}): what that takes isn't traced yet",
            lock.named.join(", ")
        );
        return (ALWAYS.into(), why, true);
    }
    let hit = |k: &Kind| lock.reach.is_some() && k.hit();
    // A kind the seed may draw anew is `defeat`'s, read per seed.
    let drawn = |k: &Kind| !lock.defeats.is_empty() && shuffles_hash(k.hash);
    let mut uses: Vec<&str> = (kinds.iter().filter(|k| !hit(k) && !drawn(k)))
        .map(|k| k.needs.as_str())
        .collect();
    if !lock.defeats.is_empty() {
        uses.push(DEFEAT);
    }
    let mut seen = BTreeSet::new();
    let mut why = (kinds.iter())
        .filter(|k| seen.insert(k.hash))
        .map(|k| format!("{} sets it ({}): {}", k.name, lock.setters.len(), k.needs))
        .collect::<Vec<_>>()
        .join("; ");
    if let Some(song) = lock.song {
        uses.push(song);
        write!(why, "; its event waits on {song}").unwrap();
    }
    let mut guess = kinds.iter().any(|k| k.guess);
    if let Some(reach) = &lock.reach {
        uses.push(&reach.needs);
        why = format!("{why}; {}", reach.why);
        guess |= reach.guess;
    }
    (all_of(&uses), why, guess)
}

/// What a map's locks read of it: the flag map, its placements, its graph
/// and its rooms.
pub(in crate::derive) struct Setters<'a, 'k> {
    pub flagmap: &'a crate::flagmap::Graph,
    pub level: &'a Level,
    pub graph: &'a Graph<'a>,
    pub room: &'a [Option<u32>],
    pub whole: &'a Whole,
    pub kind_at: &'a dyn Fn(&Placement) -> Option<&'k Kind>,
    pub room_at: &'a dyn Fn(&Placement) -> Option<u32>,
}

impl<'k> Setters<'_, 'k> {
    /// The flag `name` and what sets it: the placements a graph names
    /// (`setters`), or else those playing an event, and a song spot
    /// beside a graph's setters that have no kind. Beating enemies or
    /// playing an event clears the setters' room.
    pub fn lock(
        &self,
        name: &str,
        mut setters: BTreeSet<u64>,
        side: Option<u32>,
    ) -> (Lock, Vec<&'k Kind>) {
        let (level, graph, room) = (self.level, self.graph, self.room);
        let (kind_at, room_at) = (self.kind_at, self.room_at);
        let played = setters.is_empty();
        // A graph's setters with no kind (an event proxy) pass on what an
        // event asks: a song spot whose event sets the flag on its song
        // joins them.
        let kindless = !played
            && (setters.iter()).all(|h| level.placement(*h).ok().and_then(kind_at).is_none());
        let mut songs = BTreeSet::new();
        if played || kindless {
            let placed = self.flagmap.played_with(name).into_iter();
            for (h, song) in placed.filter(|(h, _)| level.placement(*h).is_ok()) {
                if played || song.is_some() {
                    setters.insert(h);
                    songs.insert(song);
                }
            }
        }
        // A song only when every setter's event waits on the one.
        let song = match songs.into_iter().collect::<Vec<_>>()[..] {
            [song] => song,
            _ => None,
        };
        let placed = || setters.iter().filter_map(|h| level.placement(*h).ok());
        let foes = !setters.is_empty()
            && placed().count() == setters.len()
            && placed().all(|p| p.name.starts_with(crate::enemies::ENEMY));
        let setter_room = placed().filter_map(room_at).next();
        let named = (setters.iter())
            .filter_map(|h| {
                Some(format!(
                    "{} {h}",
                    crate::derive::words(&level.placement(*h).ok()?.name)
                ))
            })
            .collect();
        let kinds: Vec<&Kind> = placed().filter_map(kind_at).collect();
        // A hit switch hung past a blade's reach needs a weapon that
        // gets there from its room's floor.
        // An enemy out of melee reach needs what kills it from there,
        // unless the seed draws it anew (`defeat`).
        let drawn = |p: &Placement| crate::enemies::shuffle::shuffles(&p.name);
        let reaches: Vec<Reach> = placed()
            .filter(|p| !drawn(p))
            .filter_map(|p| {
                let (r, k) = (room_at(p)?, kind_at(p)?);
                let stands = |f: usize| room[f] == Some(r) && !graph.deep(graph.centers[f]);
                match k.hit() {
                    true => switch_reach(graph, stands, p.pose.at),
                    false => kill_reach(
                        graph,
                        stands,
                        p.pose.at,
                        &self.whole.kills,
                        &p.name,
                        &k.needs,
                    ),
                }
            })
            .collect();
        let reach = (!reaches.is_empty()).then(|| Reach {
            needs: all_of(&reaches.iter().map(|r| r.needs.as_str()).collect::<Vec<_>>()),
            why: reaches
                .iter()
                .map(|r| r.why.as_str())
                .collect::<Vec<_>>()
                .join("; "),
            guess: reaches.iter().any(|r| r.guess),
        });
        let defeats = (setters.iter())
            .filter(|h| {
                (level.placement(**h)).is_ok_and(|p| crate::enemies::shuffle::shuffles(&p.name))
            })
            .copied()
            .collect();
        let lock = Lock {
            room: setter_room.or_else(|| room_in_name(name)),
            name: name.to_owned(),
            defeats,
            setters,
            named,
            clears: played || foes,
            reach,
            side,
            song,
        };
        (lock, kinds)
    }

    /// Each shutter's flags, and the rooms that set them, then each enemy
    /// counter's, which its enemies set, into `traced` for `map`.
    pub(super) fn gates(
        &self,
        romfs: &Romfs,
        map: &str,
        floor: &Floor,
        area: bool,
        traced: &mut Traced<'k>,
    ) -> Result<()> {
        let level = self.level;
        let gates = self.whole.shutters.iter().chain(&self.whole.lifts);
        let mut found = vec![];
        for (gate, p) in gates.filter_map(|g| Some((g, level.placement(g.hash).ok()?))) {
            let mut flags = BTreeMap::new();
            locks_in(&gate.expr, &mut flags);
            let side = side_of(p, &level.placed, &floor.rooms_of, area);
            found.extend(flags.into_iter().map(|(n, s)| (gate.hash, n, s, side)));
        }
        let counters = counter_locks(&level.placed, |h| crate::warp::linked(romfs, map, h, None))?;
        found.extend(counters.into_iter().map(|(h, n, s)| (h, n, s, None)));
        for (h, name, setters, side) in found {
            let (lock, kinds) = self.lock(&name, setters, side);
            traced
                .flags
                .entry((name, map.to_owned()))
                .or_insert((lock.clone(), kinds));
            traced.locks.entry(h).or_default().push(lock);
        }
        // A shutter's leaves wait on its flags, but its frame carries none:
        // an obstacle with no locks of its own shares a locked one's that
        // stands with it.
        for (h, _, _) in &floor.obstacles {
            let Ok(p) = level.placement(*h) else { continue };
            if traced.locks.contains_key(h) {
                continue;
            }
            let shared: Vec<Lock> = (traced.locks.iter())
                .filter(|(g, _)| {
                    level
                        .placement(**g)
                        .is_ok_and(|q| dist(q.pose.at, p.pose.at) < WITH)
                })
                .flat_map(|(_, l)| l.iter().cloned())
                .collect();
            if !shared.is_empty() {
                traced.locks.insert(*h, shared);
            }
        }
        Ok(())
    }

    /// Each obstacle's locks on `map`, by its placement, as [`Self::gates`]
    /// traces them.
    pub(in crate::derive) fn locks(
        &self,
        romfs: &Romfs,
        map: &str,
        floor: &Floor,
        area: bool,
    ) -> Result<HashMap<u64, Vec<Lock>>> {
        let mut traced = Traced::default();
        self.gates(romfs, map, floor, area, &mut traced)?;
        Ok(traced.locks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::Name;

    fn fake_lock(room: u32, clears: bool) -> Lock {
        Lock {
            name: "FakeTemple_Cleared".into(),
            setters: [1].into(),
            named: vec![],
            room: Some(room),
            clears,
            reach: None,
            side: None,
            defeats: vec![],
            song: None,
        }
    }

    /// A lattice barring the door from room 4 alone lets Link in from 3.
    #[test]
    fn a_lattice_on_one_side_bars_only_that_side() {
        let lattice = Lock {
            side: Some(4),
            ..fake_lock(4, false)
        };
        assert!(lattice.holds(4, 3), "leaving waits on its flag");
        assert!(!lattice.holds(3, 4), "entering doesn't");
    }

    fn fake_lattice(hash: u64, z: f32, label: &Name) -> Placement {
        Placement {
            name: "Obj_FakeShutter".into(),
            hash: Some(hash),
            label: Some(label.get().into()),
            pose: crate::warp::Pose {
                at: [0.0, 0.0, z],
                rotate: [0.0; 3],
                scale: [1.0; 3],
            },
            presence: None,
        }
    }

    /// A door with a lattice of each side's room bars it from the locked
    /// one's room alone; a lattice with none across, or one numbered its
    /// own room, bars it both ways. An area's keep their side.
    #[test]
    fn a_lattice_bars_one_side_only_with_another_across_its_door() {
        let minus = fake_lattice(1, -0.4, field::SWITCH_SHUTTER_MINUS_Z);
        let plus = fake_lattice(2, 0.4, field::SWITCH_SHUTTER_PLUS_Z);
        let rooms_of = HashMap::from([(1, 7), (2, 8)]);
        let both = [minus.clone(), plus.clone()];
        assert_eq!(side_of(&minus, &both, &rooms_of, false), Some(7));
        assert_eq!(side_of(&plus, &both, &rooms_of, false), Some(8));
        assert_eq!(
            side_of(&plus, std::slice::from_ref(&plus), &rooms_of, false),
            None
        );
        let far = fake_lattice(1, -9.0, field::SWITCH_SHUTTER_MINUS_Z);
        assert_eq!(side_of(&plus, &[far, plus.clone()], &rooms_of, false), None);
        let one_room = HashMap::from([(1, 9), (2, 9)]);
        assert_eq!(side_of(&plus, &both, &one_room, false), None);
        assert_eq!(side_of(&plus, &both, &one_room, true), Some(9));
    }

    #[test]
    fn a_room_that_clears_holds_link_in_but_not_out() {
        let fight = fake_lock(4, true);
        assert!(fight.holds(4, 3), "leaving waits on the fight");
        assert!(!fight.holds(3, 4), "entering doesn't");
        assert!(fight.holds(5, 6), "a door elsewhere waits both ways");
        assert!(fight.holds(6, 5));
        let switch = fake_lock(4, false);
        assert!(switch.holds(4, 3) && switch.holds(3, 4));
    }

    #[test]
    fn a_flag_read_only_negated_holds_nothing() {
        let flag = |n: &str| GateExpr::Atom(Atom::Flag(n.into()));
        let not = |e| GateExpr::Not(Box::new(e));
        let gate = GateExpr::Or(vec![
            not(flag("FakeTemple_DoorLock")),
            not(not(flag("FakeTemple_Beaten"))),
        ]);
        let mut found = BTreeMap::new();
        locks_in(&gate, &mut found);
        assert_eq!(found.keys().collect::<Vec<_>>(), ["FakeTemple_Beaten"]);
    }

    /// A door an enemy counter stands in waits on the enemies it links,
    /// with no flag between, as a flag their kill sets would.
    #[test]
    fn a_door_an_enemy_counter_drives_waits_on_its_enemies_kill() {
        use super::super::seen::{Seen, link};
        use crate::derive::rooms::render::Traced;
        use crate::rules::rooms::Via;
        let kind = |name: &str, needs: &str, sets: &str| -> Kind {
            let text = format!(
                "hash = 1\nname = \"{name}\"\nneeds = \"{needs}\"\nsets = \"{sets}\"\nwhy = \"fake\""
            );
            toml::from_str(&text).unwrap()
        };
        let place = |name: &str, hash| Placement {
            name: name.into(),
            hash: Some(hash),
            label: None,
            pose: crate::warp::Pose {
                at: [0.0; 3],
                rotate: [0.0; 3],
                scale: [1.0; 3],
            },
            presence: None,
        };
        let links = |h| Ok(if h == 7 { vec![11, 12] } else { vec![] });
        let placed = [place("Obj_FakeEnemyCounter", 7), place("Obj_FakeDoor", 8)];
        let found = counter_locks(&placed, links).unwrap();
        let [(7, name, foes)] = &found[..] else {
            panic!("one counter, its own lock")
        };
        assert_eq!(foes, &BTreeSet::from([11, 12]));
        let lock = Lock {
            name: name.clone(),
            setters: foes.clone(),
            room: Some(4),
            clears: true,
            ..Lock::default()
        };
        let foe = kind("Fake Foe", "slingshot", "defeat");
        assert_eq!(
            flag_rule(&lock, &[&foe, &foe], &BTreeMap::new()).0,
            "slingshot"
        );
        let counter = kind("Fake Enemy Counter", ALWAYS, "opens");
        let mut s = Seen::default();
        s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        s.on.insert(7, &counter);
        let traced = Traced {
            locks: HashMap::from([(7, vec![lock.clone()])]),
            ..Traced::default()
        };
        let flag = format!("flag:#{:08x}", lock.hash());
        assert_eq!(link(Via::Walk, (4, 3), &s, &traced).0, flag);
        assert_eq!(link(Via::Walk, (3, 4), &s, &traced).0, ALWAYS);
    }

    /// A flag a silver counter sets waits on its puzzle's rupees, named.
    #[test]
    fn a_lock_a_silver_counter_sets_asks_for_its_rupees() {
        let lava = crate::silver::by_slug("gerudo-training-ground-lava-room")
            .unwrap()
            .1;
        let lock = Lock {
            setters: [lava.counter].into(),
            ..fake_lock(6, false)
        };
        let sets = BTreeMap::from([(lava.slug.clone(), vec![11, 12, 13, 14, 15])]);
        let (needs, why, guess) = flag_rule(&lock, &[], &sets);
        assert_eq!(needs, "silver:gerudo-training-ground-lava-room");
        assert!(why.contains("11, 12, 13, 14, 15"), "{why}");
        assert!(!guess);
        // Any other setter keeps its own rule.
        let (needs, ..) = flag_rule(&fake_lock(6, false), &[], &sets);
        assert_eq!(needs, ALWAYS);
    }

    /// A flag a Triforce mark sets waits on the song its event asks for,
    /// beside what the mark itself needs (nothing).
    #[test]
    fn a_flag_a_mark_sets_waits_on_its_song() {
        let mark: Kind = toml::from_str(
            "hash = 1\nname = \"Fake Mark\"\nneeds = \"always\"\nsets = \"none\"\nwhy = \"fake\"",
        )
        .unwrap();
        let lock = Lock {
            song: Some("zeldas-lullaby"),
            clears: true,
            ..fake_lock(15, true)
        };
        let (needs, why, guess) = flag_rule(&lock, &[&mark], &BTreeMap::new());
        assert_eq!(needs, "zeldas-lullaby");
        assert!(why.contains("waits on zeldas-lullaby"), "{why}");
        assert!(!guess);
        let named = Lock {
            named: vec!["Fake Mark 1".into()],
            ..lock
        };
        assert_eq!(flag_rule(&named, &[], &BTreeMap::new()).0, "zeldas-lullaby");
    }

    #[test]
    fn a_flag_names_its_room_by_letter() {
        assert_eq!(room_in_name("FakeTemple_RoomB_Cleared"), Some(1));
        assert_eq!(room_in_name("FakeTemple_RoomA"), Some(0));
        assert_eq!(room_in_name("FakeTemple_Roomy_Cleared"), None);
        assert_eq!(room_in_name("FakeTemple_Cleared"), None);
    }
}
