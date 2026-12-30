//! Rolling the entrances: which target each shuffled exit takes, coupled
//! or decoupled, in pools of one kind or all kinds mixed.

use std::collections::{BTreeMap, BTreeSet};

mod place;

use anyhow::{Context, Result, bail, ensure};

use super::{Kind, Role, Spawns, Table, Warps, boss, grottos, interiors, pool, public};
use crate::dungeon::Dungeon;
use crate::rng::Rng;
use crate::settings::{BossEntrances, DungeonEntrances, NewGame, Setting};

/// Which exits shuffle, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shuffle {
    pub dungeons: DungeonEntrances,
    pub overworld: bool,
    /// The boss doors ([`super::boss`]).
    pub bosses: bool,
    /// The rooms' doors ([`super::interiors`]).
    pub interiors: bool,
    /// The grottos' holes and leaves ([`super::grottos`]).
    pub grottos: bool,
    /// Every shuffled kind in one pool.
    pub mixed: bool,
    /// Each exit rolls on its own, instead of with its way back.
    pub decoupled: bool,
    /// Each age's start rolls ([`super::spawns`]).
    pub spawns: bool,
    /// Each warp song lands somewhere else ([`super::warps`]).
    pub songs: bool,
    /// Each owl lands somewhere else ([`super::warps`]).
    pub owls: bool,
    /// Zora's River's water exits roll apart from the land ones beside them:
    /// only in a layout from before they led the same way.
    pub water_apart: bool,
}

impl Shuffle {
    pub fn of(new_game: &NewGame) -> Self {
        Self {
            dungeons: new_game.dungeon_entrances,
            overworld: new_game.on.has(Setting::ShuffleOverworldEntrances),
            bosses: new_game.boss_entrances == BossEntrances::On,
            interiors: new_game.on.has(Setting::ShuffleInteriorEntrances),
            grottos: new_game.on.has(Setting::ShuffleGrottoEntrances),
            mixed: new_game.on.has(Setting::MixedEntrancePools),
            decoupled: new_game.on.has(Setting::DecoupledEntrances),
            spawns: new_game.on.has(Setting::ShuffleSpawns),
            songs: new_game.on.has(Setting::ShuffleWarpSongs),
            owls: new_game.on.has(Setting::ShuffleOwlDrops),
            water_apart: false,
        }
    }

    /// [`Self::of`] a seed whose exits lead as `entrances` says.
    pub fn laid(new_game: &NewGame, entrances: &Entrances) -> Self {
        Self {
            water_apart: entrances.water_apart,
            ..Self::of(new_game)
        }
    }

    /// The shuffle, with the water apart when `exits` name any of it.
    fn naming(self, table: &Table, mut exits: impl Iterator<Item = usize>) -> Self {
        Self {
            water_apart: self.water_apart || exits.any(|i| table.exit(i).kind == Kind::Water),
            ..self
        }
    }

    /// Every exit that trades targets.
    pub fn shuffled(&self, table: &Table) -> Result<Vec<usize>> {
        let pools = self.pools(table)?;
        Ok((pools.into_iter())
            .flat_map(|p| p.outside.into_iter().chain(p.inside))
            .collect())
    }

    /// The exits the spoiler lists and the tracker reveals: dungeon doors
    /// first, then every other shuffled exit. The way out of a dungeon or a
    /// boss room only leads back to its door unless pools mix or exits
    /// decouple, so it's listed only then. Each is also a target exactly one exit takes.
    pub fn listed(&self, table: &Table) -> Result<Vec<usize>> {
        let lone = self.mixed || self.decoupled;
        let mut out: Vec<usize> = (pool(self.dungeons).iter())
            .map(|&d| table.front_of(d))
            .collect::<Result<_>>()?;
        for i in self.shuffled(table)? {
            if !out.contains(&i) && (lone || !table.exit(i).kind.is_way_out()) {
                out.push(i);
            }
        }
        Ok(out)
    }

    /// Whether any exit moves.
    pub fn any(&self) -> bool {
        self.dungeons != DungeonEntrances::Off
            || self.overworld
            || self.bosses
            || self.interiors
            || self.grottos
    }

    /// Whether anything rolls: an exit, a start, a warp song or an owl. A
    /// seed rolls again until logic can beat what this rolls.
    pub fn rolls(&self) -> bool {
        self.any() || self.spawns || self.warps()
    }

    /// Whether a warp song or an owl rolls.
    pub fn warps(&self) -> bool {
        self.songs || self.owls
    }

    /// The pools exits trade targets in.
    fn pools(&self, table: &Table) -> Result<Vec<Pool>> {
        let mut dungeons = Pool::default();
        for &d in pool(self.dungeons) {
            dungeons.outside.push(table.front_of(d)?);
            dungeons.inside.push(table.out_of(d)?);
        }
        let overworld = Pool {
            outside: match self.overworld {
                true => (table.of_kind(Kind::Overworld))
                    .chain(table.of_kind(Kind::Water).filter(|_| self.water_apart))
                    .collect(),
                false => vec![],
            },
            ..Pool::default()
        };
        let bosses = Pool::made(boss::ways().filter(|_| self.bosses), |w| table.boss(w))?;
        let interiors = interiors::ways().filter(|_| self.interiors);
        let interiors = Pool::made(interiors, |w| table.interior(w))?;
        let grottos = grottos::ways().filter(|_| self.grottos);
        let grottos = Pool::made(grottos, |w| table.grotto(w))?;
        let pools = vec![dungeons, overworld, bosses, interiors, grottos];
        Ok(match self.mixed {
            true => vec![Pool {
                outside: (pools.into_iter())
                    .flat_map(|p| [p.outside, p.inside].concat())
                    .collect(),
                inside: vec![],
            }],
            false => pools,
        })
    }
}

/// Exits that trade targets. With `inside`, each of `outside` lands beside
/// one of `inside` and back, as a dungeon's door and its front exit do.
/// Without, any exit lands beside any other.
#[derive(Default)]
struct Pool {
    outside: Vec<usize>,
    inside: Vec<usize>,
}

impl Pool {
    /// Made ways' exits, each found by `find`: the ways in outside, the
    /// ways out inside.
    fn made<T: Copy + std::fmt::Debug>(
        ways: impl Iterator<Item = Role<T>>,
        find: impl Fn(Role<T>) -> Option<usize>,
    ) -> Result<Self> {
        let mut pool = Self::default();
        for way in ways {
            let exit = find(way).with_context(|| format!("{way:?} not in the table"))?;
            match way {
                Role::Into(_) => pool.outside.push(exit),
                Role::OutOf(_) => pool.inside.push(exit),
            }
        }
        Ok(pool)
    }
}

/// Where each exit leads: the exit whose vanilla destination it takes, by
/// id. An exit not listed leads where it does in vanilla. The tracker hides
/// each exit Link hasn't been through: logic leads it nowhere. While
/// exits are placed one at a time, each one still open might lead to any
/// of the targets left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entrances {
    targets: BTreeMap<String, String>,
    hidden: BTreeSet<String>,
    open: BTreeMap<String, BTreeSet<String>>,
    /// [`Shuffle::water_apart`], as this layout has it.
    water_apart: bool,
    /// Where each age starts.
    pub spawns: Spawns,
    /// Where each warp song and owl lands.
    pub warps: Warps,
}

/// Exits still to land, after the pins. Each of `from` lands beside one of
/// `to`, the way back too when `TwoWay`. `Pairs` lands its exits beside
/// each other two by two.
#[derive(Clone)]
enum Lane {
    OneWay { from: Vec<usize>, to: Vec<usize> },
    TwoWay { from: Vec<usize>, to: Vec<usize> },
    Pairs(Vec<usize>),
}

impl Entrances {
    /// `shuffle`'s exits rolled, with each of `pins` (`EXIT=TARGET`: exit
    /// leads where target does in vanilla) holding and the rest rolled.
    /// `pins` alone, which must leave no exit `shuffle` moves to roll.
    pub fn all_pinned(table: &Table, shuffle: Shuffle, pins: &[String]) -> Result<Self> {
        let (out, lanes) = Self::pinned(table, shuffle, pins)?;
        let left: Vec<&str> = (lanes.iter())
            .flat_map(|l| l.sources())
            .map(|&e| table.exit(e).id.as_str())
            .collect();
        ensure!(left.is_empty(), "no pin for {}", left.join(", "));
        Ok(out)
    }

    pub fn roll(table: &Table, shuffle: Shuffle, pins: &[String], rng: &mut Rng) -> Result<Self> {
        let (mut out, lanes) = Self::pinned(table, shuffle, pins)?;
        for lane in lanes {
            let couples = lane.couples();
            match lane {
                Lane::OneWay { from, mut to } | Lane::TwoWay { from, mut to } => {
                    rng.shuffle(&mut to);
                    for (a, b) in from.into_iter().zip(to) {
                        out.join(table, a, b, couples);
                    }
                }
                Lane::Pairs(mut exits) => {
                    rng.shuffle(&mut exits);
                    for pair in exits.chunks(2) {
                        let [a, b] = pair else {
                            bail!("an odd number of two-way exits");
                        };
                        out.join(table, *a, *b, couples);
                    }
                }
            }
        }
        Ok(out)
    }

    /// `pins` landed, and the lanes left to land in `shuffle`'s pools.
    fn pinned(table: &Table, shuffle: Shuffle, pins: &[String]) -> Result<(Self, Vec<Lane>)> {
        let pins: Vec<(usize, usize)> = (pins.iter())
            .map(|pin| {
                let (exit, target) = pin
                    .split_once('=')
                    .with_context(|| format!("{pin} isn't EXIT=TARGET"))?;
                let (exit, target) = (table.resolve(exit)?, table.resolve(target)?);
                let beside = table.exit(target).pair;
                Ok((exit, beside.with_context(|| format!("{pin}: no way back"))?))
            })
            .collect::<Result<_>>()?;
        let shuffle = shuffle.naming(table, pins.iter().flat_map(|&(e, b)| [e, b]));
        let mut out = Self {
            water_apart: shuffle.water_apart,
            ..Self::default()
        };
        let mut used = vec![false; pins.len()];
        let mut lanes = Vec::new();
        for pool in shuffle.pools(table)? {
            lanes.extend(out.pin(table, pool, shuffle.decoupled, &pins, &mut used)?);
        }
        if let Some(i) = used.iter().position(|u| !u) {
            bail!(
                "{}: both must be shuffled, and each pinned once",
                pins_of(table, pins[i])
            );
        }
        Ok((out, lanes))
    }

    /// Lands `pins` (exit, the exit it lands beside) that fall in `pool`,
    /// and gives back the lanes its other exits land in. A pin of a way
    /// back an earlier coupled pin already landed holds as well.
    fn pin(
        &mut self,
        table: &Table,
        pool: Pool,
        decoupled: bool,
        pins: &[(usize, usize)],
        used: &mut [bool],
    ) -> Result<Vec<Lane>> {
        let Pool {
            mut outside,
            mut inside,
        } = pool;
        let directed = !inside.is_empty();
        // Sources and the exits they land beside: outside to inside and
        // inside to outside, or every exit to any.
        let mut lanes: Vec<(Vec<usize>, Vec<usize>)> = match (directed, decoupled) {
            (true, true) => vec![
                (outside.clone(), inside.clone()),
                (inside.clone(), outside.clone()),
            ],
            (false, true) => vec![(outside.clone(), outside.clone())],
            (_, false) => vec![],
        };
        let mut back = BTreeSet::new();
        for (i, &(exit, beside)) in pins.iter().enumerate() {
            if back.remove(&(exit, beside)) {
                used[i] = true;
                continue;
            }
            let taken = match decoupled {
                true => lanes
                    .iter_mut()
                    .any(|(from, to)| take_both(from, exit, to, beside)),
                false if directed => {
                    take_both(&mut outside, exit, &mut inside, beside)
                        || take_both(&mut inside, exit, &mut outside, beside)
                }
                false => {
                    exit != beside
                        && outside.contains(&beside)
                        && take(&mut outside, exit)
                        && take(&mut outside, beside)
                }
            };
            if !taken {
                continue;
            }
            ensure!(
                !used[i],
                "{} is pinned twice",
                pins_of(table, (exit, beside))
            );
            used[i] = true;
            self.join(table, exit, beside, !decoupled);
            if !decoupled {
                back.insert((beside, exit));
            }
        }
        Ok(match (decoupled, directed) {
            (true, _) => (lanes.into_iter())
                .map(|(from, to)| Lane::OneWay { from, to })
                .collect(),
            (false, true) => vec![Lane::TwoWay {
                from: outside,
                to: inside,
            }],
            (false, false) => vec![Lane::Pairs(outside)],
        })
    }

    /// The ids of the exits whose vanilla destinations exit `id` might
    /// take: its target, or every one left while it's open.
    pub fn targets<'a>(&'a self, id: &'a str) -> Vec<&'a str> {
        match self.open.get(id) {
            Some(open) => open.iter().map(String::as_str).collect(),
            None => vec![self.target(id)],
        }
    }

    /// Lands `exit` beside `beside`, and the way back too when they couple.
    fn join(&mut self, table: &Table, exit: usize, beside: usize, couples: bool) {
        self.land(table, exit, beside);
        if couples {
            self.land(table, beside, exit);
        }
    }

    /// `exit` leads to the arrival beside `beside`: the destination of
    /// `beside`'s way back.
    fn land(&mut self, table: &Table, exit: usize, beside: usize) {
        self.lead(table, exit, table.exit(beside).pair.unwrap_or(beside));
    }

    /// `exit`, and the water beside it, leads where `target` does in vanilla.
    fn lead(&mut self, table: &Table, exit: usize, target: usize) {
        for exit in self.along(table, exit) {
            let id = table.exit(exit).id.clone();
            match exit == target {
                true => self.targets.remove(&id),
                false => self.targets.insert(id, table.exit(target).id.clone()),
            };
        }
    }

    /// `exit`, then the water beside it unless that leads its own way.
    fn along(&self, table: &Table, exit: usize) -> impl Iterator<Item = usize> + use<> {
        let water = table.water_beside(exit).filter(|_| !self.water_apart);
        std::iter::once(exit).chain(water)
    }

    /// The exits `shuffle` shuffles as far as the player knows them: each
    /// of `known` (exit and target, by spoiler row id: a dungeon's for its
    /// front door) where it leads, with its way back when exits couple,
    /// every other shuffled exit hidden. A pick that clashes with an
    /// earlier one stays hidden.
    pub fn known(table: &Table, shuffle: &Shuffle, known: &[(&str, &str)]) -> Result<Self> {
        let named = known.iter().flat_map(|&(e, t)| [e, t]);
        let shuffle = shuffle.naming(table, named.filter_map(|id| table.resolve(id).ok()));
        let mut out = Self {
            water_apart: shuffle.water_apart,
            ..Self::default()
        };
        let mut open: Vec<usize> = shuffle.shuffled(table)?;
        let mut targets = open.clone();
        for (exit, target) in known {
            let (Ok(exit), Ok(target)) = (table.resolve(exit), table.resolve(target)) else {
                continue;
            };
            // The exit leads beside the target's way back, and coupled, that
            // way back leads beside the exit.
            let back = table.exit(target).pair.unwrap_or(target);
            let ways = match shuffle.decoupled {
                true => vec![(exit, back)],
                false => vec![(exit, back), (back, exit)],
            };
            let free = |open: &[usize], targets: &[usize]| {
                (ways.iter()).all(|&(e, b)| {
                    let t = table.exit(b).pair.unwrap_or(b);
                    open.contains(&e) && targets.contains(&t)
                })
            };
            if exit == back && !shuffle.decoupled || !free(&open, &targets) {
                continue;
            }
            for &(e, b) in &ways {
                take(&mut open, e);
                take(&mut targets, table.exit(b).pair.unwrap_or(b));
                out.land(table, e, b);
            }
        }
        for exit in open {
            for exit in out.along(table, exit) {
                out.hidden.insert(table.exit(exit).id.clone());
            }
        }
        Ok(out)
    }

    /// Where each exit `shuffle` places leads, its own target included,
    /// as `EXIT=TARGET` in [`public`] ids: what [`Self::all_pinned`] takes.
    /// A way back an earlier pin couples isn't pinned again.
    pub fn pins(&self, table: &Table, shuffle: Shuffle) -> Result<Vec<String>> {
        let shuffle = Shuffle {
            water_apart: self.water_apart,
            ..shuffle
        };
        let (_, lanes) = Self::pinned(table, shuffle, &[])?;
        let mut back = BTreeSet::new();
        let mut out = Vec::new();
        for &exit in lanes.iter().flat_map(Lane::sources) {
            let id = &table.exit(exit).id;
            let target = (table.index(self.target(id))).context("a target not in the table")?;
            let beside = table.exit(target).pair.unwrap_or(target);
            if back.contains(&(exit, beside)) {
                continue;
            }
            if !shuffle.decoupled {
                back.insert((beside, exit));
            }
            out.push(format!("{}={}", public(id), public(self.target(id))));
        }
        Ok(out)
    }

    /// The id of the exit whose vanilla destination exit `id` takes.
    pub fn target<'a>(&'a self, id: &'a str) -> &'a str {
        self.targets.get(id).map_or(id, String::as_str)
    }

    /// Whether the player doesn't know where exit `id` leads yet.
    pub fn hidden(&self, id: &str) -> bool {
        self.hidden.contains(id)
    }

    /// The dungeon behind `door`'s front door, unless it leads somewhere
    /// else.
    pub fn behind(&self, table: &Table, door: Dungeon) -> Result<Option<Dungeon>> {
        let into = table.exit(table.front_of(door)?);
        let target = table
            .index(self.target(&into.id))
            .context("a target not in the table")?;
        Ok(table.exit(target).dungeon_inside())
    }

    pub fn is_vanilla(&self) -> bool {
        self.targets.is_empty()
    }

    /// Dungeons `a` and `b` swapped, and nothing else.
    #[cfg(any(test, feature = "fixture"))]
    pub fn swapped(table: &Table, a: Dungeon, b: Dungeon) -> Self {
        Self::cycled(table, &[a, b])
    }

    /// Each of `led`, `(exit, target)`, leading where its target does in
    /// vanilla, and nothing else.
    #[cfg(any(test, feature = "fixture"))]
    pub fn led(table: &Table, led: &[(&str, &str)]) -> Self {
        let mut out = Self::default();
        for (exit, target) in led {
            let at = |name: &str| table.resolve(name).unwrap();
            out.lead(table, at(exit), at(target));
        }
        out
    }

    /// Each of `dungeons`' doors leading into the next one's dungeon, the
    /// last into the first's, and nothing else.
    #[cfg(any(test, feature = "fixture"))]
    pub fn cycled(table: &Table, dungeons: &[Dungeon]) -> Self {
        let mut out = Self::default();
        for (i, &door) in dungeons.iter().enumerate() {
            let (into, out_of) = (
                table.front_of(door).unwrap(),
                table.out_of(dungeons[(i + 1) % dungeons.len()]).unwrap(),
            );
            out.land(table, into, out_of);
            out.land(table, out_of, into);
        }
        out
    }
}

/// Takes `x` out of `list`, saying whether it was there.
fn take(list: &mut Vec<usize>, x: usize) -> bool {
    match list.iter().position(|&y| y == x) {
        Some(i) => {
            list.remove(i);
            true
        }
        None => false,
    }
}

/// Takes `x` out of `a` and `y` out of `b`, or neither when either is gone.
fn take_both(a: &mut Vec<usize>, x: usize, b: &mut Vec<usize>, y: usize) -> bool {
    a.contains(&x) && b.contains(&y) && take(a, x) && take(b, y)
}

fn pins_of(table: &Table, (exit, beside): (usize, usize)) -> String {
    let target = table.exit(beside).pair.unwrap_or(beside);
    format!("{}={}", table.exit(exit).id, table.exit(target).id)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::table::tests::{fake_blocks, fake_table};
    use super::*;
    use crate::known::{AreaName, MapName};

    /// Every dungeon behind a made-up door, as the data pairs them.
    pub(super) fn dungeon_table() -> Table {
        let mut exits = Vec::new();
        for (i, d) in Dungeon::ALL.iter().enumerate() {
            let door = format!("FakeDoor{i}");
            exits.push((
                AreaName::of(&door),
                MapName::of(&format!("{door}_Child")),
                d.outside().to_string(),
                fake_blocks(d.name(), d.name(), d.inside()),
            ));
            exits.push((
                d.area(),
                *d.name(),
                d.inside().to_string(),
                fake_blocks(
                    &format!("{door}_Child"),
                    &format!("{door}_Adult"),
                    d.outside(),
                ),
            ));
        }
        Table::new(exits).unwrap()
    }

    pub(super) fn dungeons(mode: DungeonEntrances) -> Shuffle {
        Shuffle {
            dungeons: mode,
            ..Shuffle::default()
        }
    }

    /// The dungeon behind each door.
    pub(super) fn behind(table: &Table, e: &Entrances) -> Vec<Dungeon> {
        (Dungeon::ALL.iter())
            .map(|&d| e.behind(table, d).unwrap().unwrap())
            .collect()
    }

    #[test]
    fn a_dungeon_roll_repeats_the_old_doors() {
        let table = dungeon_table();
        let roll = |mode, pins: &[String], seed| -> Vec<usize> {
            let mut rng = Rng::new(seed);
            let rolled = Entrances::roll(&table, dungeons(mode), pins, &mut rng).unwrap();
            (behind(&table, &rolled).into_iter())
                .map(|d| d as usize)
                .collect()
        };
        use DungeonEntrances::{On, OnGanon};
        // As `Doors::roll` dealt them before the total entrance shuffle.
        assert_eq!(roll(On, &[], 1), [7, 6, 4, 1, 0, 2, 5, 8, 3, 10, 9, 11]);
        assert_eq!(roll(On, &[], 2), [1, 7, 8, 5, 2, 9, 3, 4, 0, 10, 6, 11]);
        assert_eq!(roll(On, &[], 77), [8, 2, 6, 7, 1, 4, 5, 3, 9, 10, 0, 11]);
        assert_eq!(
            roll(OnGanon, &[], 5),
            [7, 1, 8, 10, 6, 9, 0, 5, 11, 3, 4, 2]
        );
        let pins = ["deku-tree=fire-temple".to_string()];
        assert_eq!(roll(On, &pins, 9), [4, 3, 2, 1, 10, 8, 6, 0, 7, 5, 9, 11]);
    }

    #[test]
    fn known_doors_lead_where_known_and_the_rest_hide() {
        let table = dungeon_table();
        let (deku, ground) = (Dungeon::DekuTree, Dungeon::TrainingGround);
        let jabu = Dungeon::JabuJabu;
        let doors = Entrances::known(
            &table,
            &dungeons(DungeonEntrances::On),
            &[
                (deku.word(), ground.word()),
                ("fake-door", deku.word()),
                (jabu.word(), ground.word()),
            ],
        )
        .unwrap();
        assert_eq!(doors.behind(&table, deku).unwrap(), Some(ground));
        let id_of = |exit: Result<usize>| table.exit(exit.unwrap()).id.clone();
        assert!(!doors.hidden(&id_of(table.front_of(deku))));
        assert!(!doors.hidden(&id_of(table.out_of(ground))));
        for &d in pool(DungeonEntrances::On).iter().filter(|d| **d != deku) {
            assert!(
                doors.hidden(&id_of(table.front_of(d))),
                "every unknown door hides"
            );
        }
        assert!(
            doors.hidden(&id_of(table.out_of(deku))),
            "Deku's own exit too"
        );
    }

    #[test]
    fn a_roll_deals_each_dungeon_once_and_repeats_per_seed() {
        let table = dungeon_table();
        let roll = |seed| {
            Entrances::roll(
                &table,
                dungeons(DungeonEntrances::On),
                &[],
                &mut Rng::new(seed),
            )
            .unwrap()
        };
        assert_eq!(roll(7), roll(7));
        assert_ne!(roll(7), roll(8));
        let mut dealt = behind(&table, &roll(7));
        assert_eq!(
            dealt.last(),
            Some(&Dungeon::GanonsCastle),
            "on keeps Ganon's Castle"
        );
        dealt.sort();
        assert_eq!(dealt, Dungeon::ALL);
        assert_coupled(&table, &roll(7));
    }

    /// Each pool's shape: dungeon doors, the overworld coupled and not,
    /// and every kind mixed, coupled and not.
    fn shapes() -> Vec<(Table, Shuffle)> {
        let mixed = Shuffle {
            overworld: true,
            mixed: true,
            ..dungeons(DungeonEntrances::OnGanon)
        };
        let decoupled = Shuffle {
            decoupled: true,
            ..mixed
        };
        vec![
            (dungeon_table(), dungeons(DungeonEntrances::On)),
            (hills(), overworld(false)),
            (hills(), overworld(true)),
            (mixed_table(), mixed),
            (mixed_table(), decoupled),
        ]
    }

    #[test]
    fn a_roll_s_pins_restore_it_whole_and_nothing_less_does() {
        for (table, shuffle) in shapes() {
            let rolled = Entrances::roll(&table, shuffle, &[], &mut Rng::new(3)).unwrap();
            let pins = rolled.pins(&table, shuffle).unwrap();
            assert_eq!(
                Entrances::all_pinned(&table, shuffle, &pins).unwrap(),
                rolled
            );
            // Every shuffled exit's pin, each way back too, in any order.
            let pin = |&e: &usize| {
                let id = &table.exit(e).id;
                format!("{}={}", public(id), public(rolled.target(id)))
            };
            let mut every: Vec<String> =
                shuffle.shuffled(&table).unwrap().iter().map(pin).collect();
            every.reverse();
            assert_eq!(
                Entrances::all_pinned(&table, shuffle, &every).unwrap(),
                rolled
            );
            let short = Entrances::all_pinned(&table, shuffle, &pins[1..]);
            let err = short.unwrap_err().to_string();
            assert!(err.contains("no pin for"), "{shuffle:?}: {err}");
        }
    }

    #[test]
    fn off_moves_nothing() {
        let table = dungeon_table();
        let e = Entrances::roll(&table, Shuffle::default(), &[], &mut Rng::new(1)).unwrap();
        assert!(e.is_vanilla());
    }

    #[test]
    fn a_pin_holds_its_dungeon() {
        let table = dungeon_table();
        let (deku, fire) = (Dungeon::DekuTree, Dungeon::FireTemple);
        let pins = [format!("{deku}={fire}"), format!("{fire}={deku}")];
        for seed in 0..20 {
            let e = Entrances::roll(
                &table,
                dungeons(DungeonEntrances::On),
                &pins,
                &mut Rng::new(seed),
            )
            .unwrap();
            assert_eq!(e.behind(&table, deku).unwrap(), Some(fire));
            assert_eq!(e.behind(&table, fire).unwrap(), Some(deku));
        }
    }

    #[test]
    fn a_pin_must_be_shuffled_and_pinned_once() {
        let table = dungeon_table();
        let roll =
            |mode, pins: &[String]| Entrances::roll(&table, dungeons(mode), pins, &mut Rng::new(1));
        let (deku, dodongo) = (Dungeon::DekuTree, Dungeon::DodongosCavern);
        let ganon = format!("{deku}={}", Dungeon::GanonsCastle);
        assert!(roll(DungeonEntrances::On, std::slice::from_ref(&ganon)).is_err());
        assert!(roll(DungeonEntrances::OnGanon, &[ganon]).is_ok());
        assert!(roll(DungeonEntrances::Off, &[format!("{deku}={dodongo}")]).is_err());
        let twice = [deku, Dungeon::JabuJabu].map(|d| format!("{d}={dodongo}"));
        assert!(roll(DungeonEntrances::On, &twice).is_err());
        assert!(roll(DungeonEntrances::On, &["nowhere=deku-tree".into()]).is_err());
    }

    /// Where each exit lands: beside its target's way back.
    pub(in crate::entrances) fn beside(table: &Table, e: &Entrances, exit: usize) -> usize {
        let target = table.index(e.target(&table.exit(exit).id)).unwrap();
        table.exit(target).pair.unwrap()
    }

    /// Every exit's way back leads back out beside it.
    pub(super) fn assert_coupled(table: &Table, e: &Entrances) {
        for (i, exit) in table.exits().iter().enumerate() {
            let there = beside(table, e, i);
            assert_eq!(beside(table, e, there), i, "{} doesn't lead back", exit.id);
        }
    }

    /// Each target is taken once.
    fn assert_dealt_once(table: &Table, e: &Entrances) {
        let mut targets: Vec<&str> = table.exits().iter().map(|x| e.target(&x.id)).collect();
        targets.sort();
        let mut ids: Vec<&str> = table.exits().iter().map(|x| x.id.as_str()).collect();
        ids.sort();
        assert_eq!(targets, ids);
    }

    fn hills() -> Table {
        fake_table(&[
            ("FakeHill", "FakeVale"),
            ("FakeVale", "FakeLake"),
            ("FakeLake", "FakeHill"),
            ("FakeHill", "FakeCave"),
            ("FakeMarsh", "FakeVale"),
        ])
    }

    pub(in crate::entrances) fn overworld(decoupled: bool) -> Shuffle {
        Shuffle {
            overworld: true,
            decoupled,
            ..Shuffle::default()
        }
    }

    #[test]
    fn a_known_way_leads_back_only_while_coupled_and_a_clash_stays_hidden() {
        let table = hills();
        let id = |i: usize| table.exit(i).id.as_str();
        let pair = |i: usize| table.exit(i).pair.unwrap();
        let (a, b) = (0, 2);
        // Any exit apart from those two ways: it can't take b too.
        let c = (0..table.exits().len())
            .find(|&i| ![a, b, pair(a), pair(b)].contains(&i))
            .unwrap();
        let known = [(id(a), id(b)), (id(c), id(b))];
        let shuffled = overworld(false).shuffled(&table).unwrap();
        for decoupled in [false, true] {
            let e = Entrances::known(&table, &overworld(decoupled), &known).unwrap();
            assert_eq!(e.target(id(a)), id(b));
            assert!(!e.hidden(id(a)));
            assert_eq!(e.hidden(id(pair(b))), decoupled, "the way back");
            if !decoupled {
                assert_eq!(e.target(id(pair(b))), id(pair(a)));
            }
            assert!(e.hidden(id(c)), "{} clashes, so it hides", id(c));
            let open = shuffled.iter().filter(|&&i| !e.hidden(id(i))).count();
            assert_eq!(open, if decoupled { 1 } else { 2 });
        }
    }

    #[test]
    fn coupled_overworld_exits_lead_back_the_way_they_came() {
        let table = hills();
        let mut moved = false;
        for seed in 0..30 {
            let e = Entrances::roll(&table, overworld(false), &[], &mut Rng::new(seed)).unwrap();
            assert_coupled(&table, &e);
            assert_dealt_once(&table, &e);
            moved |= !e.is_vanilla();
        }
        assert!(moved);
    }

    #[test]
    fn decoupled_exits_each_take_one_target() {
        let table = hills();
        let mut broke = false;
        for seed in 0..30 {
            let e = Entrances::roll(&table, overworld(true), &[], &mut Rng::new(seed)).unwrap();
            assert_dealt_once(&table, &e);
            broke |=
                (0..table.exits().len()).any(|i| beside(&table, &e, beside(&table, &e, i)) != i);
        }
        assert!(broke, "some way back leads elsewhere");
    }

    #[test]
    fn decoupled_dungeon_doors_still_lead_into_dungeons() {
        let table = dungeon_table();
        let shuffle = Shuffle {
            decoupled: true,
            ..dungeons(DungeonEntrances::OnGanon)
        };
        let e = Entrances::roll(&table, shuffle, &[], &mut Rng::new(3)).unwrap();
        assert_dealt_once(&table, &e);
        for &d in Dungeon::ALL {
            assert!(e.behind(&table, d).unwrap().is_some());
        }
    }

    #[test]
    fn a_pinned_exit_and_its_way_back_hold() {
        let table = hills();
        let pins = ["fake-hill>fake-vale=fake-marsh>fake-vale".to_string()];
        for seed in 0..10 {
            let e = Entrances::roll(&table, overworld(false), &pins, &mut Rng::new(seed)).unwrap();
            assert_eq!(e.target("fake-hill>fake-vale"), "fake-marsh>fake-vale");
            assert_eq!(e.target("fake-vale>fake-marsh"), "fake-vale>fake-hill");
            assert_coupled(&table, &e);
        }
    }

    /// The fake dungeons and the hills in one table.
    fn mixed_table() -> Table {
        let mut exits: Vec<_> = (dungeon_table().exits().iter())
            .chain(hills().exits())
            .map(|e| {
                let blocks = crate::world::Era::BOTH.map(|era| e.block(era).clone());
                (
                    e.from,
                    MapName::of(&format!("{}_Child", e.from)),
                    e.name.clone(),
                    blocks,
                )
            })
            .collect();
        // A dungeon's own map has no era.
        for x in &mut exits {
            if Dungeon::from_name(&x.0).is_some() {
                x.1 = MapName::of(&x.0);
            }
        }
        Table::new(exits).unwrap()
    }

    #[test]
    fn mixed_pools_put_every_kind_together() {
        let table = mixed_table();
        let shuffle = Shuffle {
            overworld: true,
            mixed: true,
            ..dungeons(DungeonEntrances::OnGanon)
        };
        let mut crossed = false;
        for seed in 0..20 {
            let e = Entrances::roll(&table, shuffle, &[], &mut Rng::new(seed)).unwrap();
            assert_coupled(&table, &e);
            crossed |= Dungeon::ALL
                .iter()
                .any(|&d| e.behind(&table, d).unwrap().is_none());
        }
        assert!(crossed, "some dungeon door leads to the overworld");
    }
}
