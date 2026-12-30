//! Every loading zone in the game, read from the vanilla bancs: each one's
//! id, its destination block, its kind and its pair. What logic, the writer,
//! the spoiler and the tracker read (total entrance shuffle spec).

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;

use super::{BLOCK, Role, door_of_actor, role, water};
use crate::checks::{actors, bancs, str_field};
use crate::dungeon::Dungeon;
use crate::known::{AreaName, MapName, Name, field};
use crate::per_dump::PerDump;
use crate::world::{Era, eras_of, node_of};

mod boss;
pub(super) mod by_age;
mod grottos;
mod interiors;

/// A door's destination, a value or nothing for each of [`BLOCK`].
pub type Block = [Option<Byml>; BLOCK.len()];

pub(super) fn block_of(dynamic: &Byml) -> Block {
    BLOCK.map(|key| dynamic.look(key).cloned())
}

/// `block`'s field `key`, if it names one.
pub(super) fn field_of<'a>(block: &'a Block, key: &Name) -> Option<&'a str> {
    let at = BLOCK.iter().position(|k| *k == key)?;
    block[at].as_ref()?.as_string().ok().map(|s| s.as_str())
}

/// The map `era`'s Link loads through `block`.
pub(super) fn map_of(block: &Block, era: Era) -> Option<&str> {
    field_of(
        block,
        match era {
            Era::Child => field::NEXT_BANC_PARAM_NAME_CHILD,
            Era::Adult => field::NEXT_BANC_PARAM_NAME_ADULT,
        },
    )
}

/// What an exit is to the shuffle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A dungeon's front door or front exit.
    Dungeon(Role),
    /// Through a boss's doorway ([`super::boss`]), which only its setting
    /// makes a loading zone.
    Boss(Role),
    /// Between two overworld maps, with a way back.
    Overworld,
    /// The water of Zora's River beside an overworld exit between the same
    /// two maps, a door of its own in the game. It leads where that one
    /// does ([`Table::water_beside`]).
    Water,
    /// Through a room's doorway ([`super::interiors`]), which only its
    /// setting makes a loading zone.
    Interior(Role<usize>),
    /// Through a grotto's hole or bean leaf ([`super::grottos`]), which only
    /// its setting moves.
    Grotto(Role<usize>),
    /// Never shuffles: the endgame, the Spirit Temple's hands, the Ice
    /// Cavern's backdoor, anything without a way back.
    Fixed,
}

impl Kind {
    /// Whether it goes through a made door: a boss's, a room's or a
    /// grotto's.
    pub fn is_made(self) -> bool {
        matches!(self, Kind::Boss(_) | Kind::Interior(_) | Kind::Grotto(_))
    }

    /// Whether it leads out of a dungeon, a boss room, a room or a grotto.
    pub fn is_way_out(self) -> bool {
        matches!(
            self,
            Kind::Dungeon(Role::OutOf(_))
                | Kind::Boss(Role::OutOf(_))
                | Kind::Interior(Role::OutOf(_))
                | Kind::Grotto(Role::OutOf(_))
        )
    }
}

/// One way out of a map. Wide entrances (several trigger boxes) and the
/// child and adult copies of one door are one exit.
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    /// `from>to`, the maps' areas in kebab case, with `@start` where one
    /// pair of maps has several exits.
    pub id: String,
    /// The area it stands in.
    pub from: AreaName,
    /// Its placement's name, which is also the arrival point beside it.
    /// Empty for an unnamed one, like the Lost Woods' wrong turns.
    pub name: String,
    /// Where it leads, the child copy's then the adult's: the copies can
    /// name different arrival events.
    blocks: [Block; 2],
    /// Where the adult copy stands (area, name) when it isn't beside the
    /// child's: the castle's merged exits.
    adult_door: Option<(AreaName, String)>,
    /// Where each era lands through an exit that takes this one's target:
    /// its own block, or a counterpart's for an era its maps lack.
    lands: [Block; 2],
    /// The exit each era's landing is borrowed from, by id.
    lent: [Option<String>; 2],
    pub kind: Kind,
    /// The exit that lands beside this one, and beside which this one lands.
    pub pair: Option<usize>,
}

impl Exit {
    /// An exit out of `from` with `id` and `blocks`, its other fields still to
    /// fill.
    fn with(id: String, from: AreaName, blocks: [Block; 2]) -> Self {
        Self {
            id,
            from,
            name: String::new(),
            lands: blocks.clone(),
            blocks,
            adult_door: None,
            lent: [None, None],
            kind: Kind::Fixed,
            pair: None,
        }
    }

    /// Where `era`'s copy leads.
    pub fn block(&self, era: Era) -> &Block {
        &self.blocks[era as usize]
    }

    /// The arrival events its block names: `NextEventName`, then
    /// `InitEventName` (the first time), `-` for none.
    pub fn events(&self) -> [&str; 2] {
        [field::NEXT_EVENT_NAME, field::INIT_EVENT_NAME]
            .map(|k| self.field(k).filter(|s| !s.is_empty()).unwrap_or("-"))
    }

    fn field(&self, key: &Name) -> Option<&str> {
        field_of(&self.blocks[0], key)
    }

    /// The map its `era` copy leads `era`'s Link to, if that era goes
    /// anywhere.
    pub fn map(&self, era: Era) -> Option<MapName> {
        map_of(self.block(era), era).map(MapName::of)
    }

    /// The arrival point its child copy lands at.
    pub fn start(&self) -> &str {
        self.start_of(Era::Child)
    }

    /// The arrival point its `era` copy lands at.
    pub fn start_of(&self, era: Era) -> &str {
        field_of(self.block(era), field::NEXT_START_POS_NAME).unwrap_or_default()
    }

    /// Where its `era` copy leads `era`'s Link in the game: the map, then
    /// the arrival point.
    pub fn leads(&self, era: Era) -> Option<(MapName, &str)> {
        Some((self.map(era)?, self.start_of(era)))
    }

    /// Where its `era` copy stands: its area and its name.
    pub fn door(&self, era: Era) -> (AreaName, &str) {
        match (era, &self.adult_door) {
            (Era::Adult, Some((from, name))) => (*from, name),
            _ => (self.from, &self.name),
        }
    }

    /// Which copy stands in `map`, which is the one the writer
    /// writes there: a map with no era holds the child's, unless only the
    /// adult's stands in its area.
    pub fn copy_in(&self, map: &MapName) -> Era {
        (eras_of(map).into_iter())
            .find(|&era| self.door(era).0 == *folder(map))
            .unwrap_or_default()
    }

    /// The block an exit's `copy` takes when it takes this exit's target.
    pub fn landing(&self, copy: Era) -> &Block {
        &self.lands[copy as usize]
    }

    /// Where `era`'s Link lands through an exit's `copy` that takes this
    /// exit's target: the map, then the arrival point.
    pub fn lands_at(&self, copy: Era, era: Era) -> Option<(MapName, &str)> {
        let block = self.landing(copy);
        Some((
            MapName::of(map_of(block, era)?),
            field_of(block, field::NEXT_START_POS_NAME).unwrap_or_default(),
        ))
    }

    /// The exit `era`'s landing is borrowed from, by id, if it is.
    pub fn lent(&self, era: Era) -> Option<&str> {
        self.lent[era as usize].as_deref()
    }

    /// Whether its landing differs by age: a merged castle exit's, or one
    /// with an era's landing borrowed.
    pub fn splits(&self) -> bool {
        self.adult_door.is_some() || self.lent.iter().any(Option::is_some)
    }

    fn maps(&self) -> impl Iterator<Item = MapName> {
        Era::BOTH.into_iter().filter_map(|era| self.map(era))
    }

    /// The area each era's copy leads into, as text: a table is built by
    /// comparing every exit's.
    fn folders(&self) -> impl Iterator<Item = &str> {
        (Era::BOTH.into_iter())
            .filter_map(|era| map_of(self.block(era), era))
            .map(super::folder)
    }

    /// The area it leads into.
    pub fn leads_to(&self) -> Option<AreaName> {
        self.folders().next().map(AreaName::of)
    }

    /// Its id in the spoiler and the tracker: a dungeon's front door goes
    /// by its dungeon, any other exit by its own id.
    pub fn row(&self) -> &str {
        match self.kind {
            Kind::Dungeon(Role::Into(d)) => d.word(),
            _ => &self.id,
        }
    }

    /// The dungeon its front door leads into, if it is one.
    pub fn dungeon_inside(&self) -> Option<Dungeon> {
        match self.kind {
            Kind::Dungeon(Role::Into(d)) => Some(d),
            _ => None,
        }
    }
}

/// The area `map` is in by its name alone, without the era and the
/// alternative copy. `zootr_game`'s `placed::area_of` asks the game's files.
pub fn shared_area(map: &MapName) -> AreaName {
    AreaName::of(folder(map))
}

/// [`shared_area`] as text, for a graph's node and where logic asks it over and
/// over.
pub fn folder(node: &str) -> &str {
    let node = crate::world::plain_map(node);
    (["_Child", "_Adult"].iter())
        .find_map(|era| node.strip_suffix(era))
        .unwrap_or(node)
}

/// The exit of a made way of `kind`, out of `from`'s maps, leading as `block`
/// says at both ages.
fn made_exit(from: AreaName, name: &str, kind: Kind, id: String, block: Block) -> Exit {
    Exit {
        name: name.to_owned(),
        kind,
        ..Exit::with(id, from, [block.clone(), block])
    }
}

/// A made way's id: `map>room` into `room` from `area`'s maps, `room>map` out
/// of it.
fn made_id<T>(way: Role<T>, area: &AreaName, room: &str) -> String {
    let map = kebab(area);
    match way {
        Role::Into(_) => format!("{map}>{room}"),
        Role::OutOf(_) => format!("{room}>{map}"),
    }
}

/// `KokiriForest` as `kokiri-forest`.
pub fn kebab(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// `id` as a world outside the app spells it: the start that tells two
/// exits apart kebab-cased, so no internal id shows.
pub fn public(id: &str) -> String {
    match id.split_once('@') {
        Some((base, start)) => format!("{base}@{}", kebab(&start.replace('_', ""))),
        None => id.to_owned(),
    }
}

/// Every exit, sorted by id.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    exits: Vec<Exit>,
}

impl Table {
    /// The table of `romfs`'s vanilla bancs. Kept per dump.
    pub fn read(romfs: &Romfs) -> Result<Self> {
        static KEPT: PerDump<Table> = PerDump::new();
        KEPT.get(romfs, || Self::scan(romfs))
    }

    fn scan(romfs: &Romfs) -> Result<Self> {
        // Each door once per area, destination and name, with each era
        // copy's block.
        type Seen = (MapName, [Option<Block>; 2]);
        let mut seen: BTreeMap<(AreaName, String, String), Seen> = BTreeMap::new();
        for (file, doc) in bancs(romfs)? {
            let doc = doc?;
            let (node, eras) = node_of(&file);
            for actor in actors(&doc.root)? {
                // A randomizer writes Goron City's trail door plain, so its
                // block lacks the first-visit scene.
                let plain = super::goron::plain_copy(actor)?;
                let actor = plain.as_ref().unwrap_or(actor);
                let Some(dynamic) = door_of_actor(actor) else {
                    continue;
                };
                let name = str_field(actor, "Name").unwrap_or_default().to_owned();
                if crate::world::unmade(&name) {
                    continue;
                }
                let block = block_of(dynamic);
                let to = format!(
                    "{:?} {}",
                    Era::BOTH.map(|era| map_of(&block, era)),
                    field_of(&block, field::NEXT_START_POS_NAME).unwrap_or_default()
                );
                let entry =
                    (seen.entry((shared_area(&node), to, name))).or_insert((node, [None, None]));
                for era in &eras {
                    entry.1[*era as usize].get_or_insert_with(|| block.clone());
                }
            }
        }
        let exits = seen
            .into_iter()
            .map(|((from, _, name), (node, [child, adult]))| {
                let (child, adult) = match (child, adult) {
                    (Some(c), Some(a)) => (c, a),
                    (Some(b), None) | (None, Some(b)) => (b.clone(), b),
                    (None, None) => unreachable!("an exit with no copy"),
                };
                (from, node, name, [child, adult])
            });
        Self::new(exits.collect())?
            .by_age()?
            .with_bosses()
            .with_interiors()?
            .with_grottos()
    }

    /// The table of `exits`: each one's area, a map it stands in,
    /// its name and its blocks. Works out ids, kinds and pairs.
    pub(crate) fn new(exits: Vec<(AreaName, MapName, String, [Block; 2])>) -> Result<Self> {
        let mut exits: Vec<(Exit, MapName)> = exits
            .into_iter()
            .map(|(from, node, name, blocks)| {
                let exit = Exit {
                    name,
                    ..Exit::with(String::new(), from, blocks)
                };
                (exit, node)
            })
            .collect();
        // Ids: `from>to`, made unique by the start where needed.
        let base = |e: &Exit| -> String {
            let to = e.folders().next().unwrap_or("nowhere");
            format!("{}>{}", kebab(&e.from), kebab(to))
        };
        let mut uses: BTreeMap<String, usize> = BTreeMap::new();
        for (e, _) in &exits {
            *uses.entry(base(e)).or_default() += 1;
        }
        for (e, _) in &mut exits {
            let b = base(e);
            e.id = match uses[&b] {
                1 => b,
                _ => format!("{b}@{}", e.start()),
            };
        }
        // Exits that still share an id, like the Lost Woods' wrong turns
        // beside its real way back to Kokiri Forest: the named one keeps
        // it, the rest count on.
        exits.sort_by(|a, b| {
            (a.0.id.as_str(), a.0.name.is_empty(), &a.0.name).cmp(&(
                b.0.id.as_str(),
                b.0.name.is_empty(),
                &b.0.name,
            ))
        });
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for (e, _) in &mut exits {
            let n = seen.entry(e.id.clone()).or_default();
            *n += 1;
            if *n > 1 {
                e.id = format!("{}#{n}", e.id);
            }
        }
        exits.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        // Pairs: each lands at the arrival point named after the other.
        let pairs: Vec<Option<usize>> = (exits.iter())
            .map(|(e, _)| {
                let back = (exits.iter()).position(|(r, _)| {
                    !r.name.is_empty()
                        && r.name == e.start()
                        && e.folders().any(|f| r.from == *f)
                        && r.folders().any(|f| e.from == *f)
                })?;
                (exits[back].0.start() == e.name).then_some(back)
            })
            .collect();
        let dungeon = |name: &str| Dungeon::from_name(name).is_some();
        for (i, (e, map)) in exits.iter_mut().enumerate() {
            e.pair = pairs[i];
            e.kind = match role(map, e.maps(), e.start()) {
                Some(r) => Kind::Dungeon(r),
                None if e.pair.is_some() && !dungeon(&e.from) && !e.folders().any(dungeon) => {
                    match water::dry(e.start()) {
                        Some(_) => Kind::Water,
                        None => Kind::Overworld,
                    }
                }
                None => Kind::Fixed,
            };
        }
        let exits: Vec<Exit> = exits.into_iter().map(|(e, _)| e).collect();
        for (i, e) in exits.iter().enumerate() {
            if let Some(p) = e.pair {
                ensure!(
                    exits[p].pair == Some(i),
                    "{}'s pair doesn't pair back",
                    e.id
                );
            }
        }
        Ok(Self { exits })
    }

    pub fn exits(&self) -> &[Exit] {
        &self.exits
    }

    pub fn exit(&self, i: usize) -> &Exit {
        &self.exits[i]
    }

    /// The exit with id `id`.
    pub fn index(&self, id: &str) -> Option<usize> {
        self.exits.binary_search_by(|e| e.id.as_str().cmp(id)).ok()
    }

    /// The exit `name` names: its id, its [`public`] id, a dungeon's id for
    /// its front door, a boss room's word for the door into it, or an id without its `@start` when only one exit has
    /// it.
    pub fn resolve(&self, name: &str) -> Result<usize> {
        if let Some(i) = self.index(name) {
            return Ok(i);
        }
        if let Some(i) = self.exits.iter().position(|e| public(&e.id) == name) {
            return Ok(i);
        }
        if let Some(d) = Dungeon::from_word(name) {
            return self.front_of(d);
        }
        if let Some(i) = self.boss_named(name) {
            return Ok(i);
        }
        let prefix = format!("{name}@");
        let mut found = (self.exits.iter().enumerate()).filter(|(_, e)| e.id.starts_with(&prefix));
        match (found.next(), found.next()) {
            (Some((i, _)), None) => Ok(i),
            (Some(_), Some(_)) => bail!("{name} names several exits: add its @start"),
            _ => bail!("no exit {name}"),
        }
    }

    /// `d`'s front door.
    pub fn front_of(&self, d: Dungeon) -> Result<usize> {
        self.of(Role::Into(d))
    }

    /// `d`'s front exit.
    pub fn out_of(&self, d: Dungeon) -> Result<usize> {
        self.of(Role::OutOf(d))
    }

    fn of(&self, role: Role) -> Result<usize> {
        self.one(Kind::Dungeon(role))
            .with_context(|| format!("{role:?} not in the table"))
    }

    /// The one exit of `kind`.
    fn one(&self, kind: Kind) -> Option<usize> {
        self.exits.iter().position(|e| e.kind == kind)
    }

    /// Each exit's pair, by id, so pairs survive a change to the exits.
    fn pairs(&self) -> BTreeMap<String, String> {
        (self.exits.iter())
            .filter_map(|e| Some((e.id.clone(), self.exits[e.pair?].id.clone())))
            .collect()
    }

    /// The table with `made` added, each exit with its way back's id.
    fn with_made(mut self, made: Vec<(Exit, String)>) -> Self {
        let mut pairs = self.pairs();
        for (exit, back) in made {
            pairs.insert(exit.id.clone(), back);
            self.exits.push(exit);
        }
        self.resort(&pairs);
        self
    }

    /// Where a made way into `area`'s maps leads until a roll moves it:
    /// like an overworld door into them, at `arrival`. One whose child
    /// block leads both ages there first: a field door into Hyrule Field
    /// can send an adult to Gerudo's Fortress instead.
    fn aimed_into(&self, area: &AreaName, arrival: &str) -> Result<Block> {
        let doors = || {
            (self.exits.iter()).filter(|e| {
                e.kind == Kind::Overworld && e.folders().next().is_some_and(|f| *area == *f)
            })
        };
        let both = |e: &&Exit| {
            let block = e.block(Era::Child);
            (Era::BOTH.into_iter())
                .all(|era| map_of(block, era).is_some_and(|m| *area == *folder(m)))
        };
        let like = (doors().find(both).or_else(|| doors().next()))
            .with_context(|| format!("no door into {area}"))?;
        Ok(super::made::aimed(like.block(Era::Child), arrival))
    }

    /// Sorts the exits by id again, each with its pair in `pairs`.
    fn resort(&mut self, pairs: &BTreeMap<String, String>) {
        self.exits.sort_by(|a, b| a.id.cmp(&b.id));
        for i in 0..self.exits.len() {
            let pair = pairs.get(&self.exits[i].id);
            self.exits[i].pair = pair.and_then(|p| self.index(p));
        }
    }

    /// The exit in map `from` that leads `era`'s Link to `to`, at `start`,
    /// from a placement named `name`.
    pub fn find(
        &self,
        from: &MapName,
        era: Era,
        to: &MapName,
        start: &str,
        name: Option<&str>,
    ) -> Option<usize> {
        let (from, to) = (shared_area(from), to.get());
        let name = name.unwrap_or_default();
        (self.exits.iter()).position(|e| {
            Era::BOTH.into_iter().any(|copy| {
                e.door(copy) == (from, name)
                    && e.start_of(copy) == start
                    && map_of(e.block(copy), era) == Some(to)
            })
        })
    }

    /// The exit a door `actor` is, in `map`: by where it leads and
    /// its name, so a block whose arrival event the reveal renamed still
    /// finds its doors.
    pub(super) fn find_door(&self, map: &MapName, actor: &Byml, dynamic: &Byml) -> Option<usize> {
        let block = block_of(dynamic);
        let start = field_of(&block, field::NEXT_START_POS_NAME).unwrap_or_default();
        let name = str_field(actor, "Name").unwrap_or_default();
        let from = shared_area(map);
        (self.exits.iter()).position(|e| {
            Era::BOTH.into_iter().any(|copy| {
                e.door(copy) == (from, name)
                    && e.start_of(copy) == start
                    && (Era::BOTH.iter())
                        .all(|&era| map_of(e.block(copy), era) == map_of(&block, era))
            })
        })
    }

    /// The exit whose child copy stands in `from`, named `name`.
    pub fn door_named(&self, from: &AreaName, name: &str) -> Option<usize> {
        (self.exits.iter()).position(|e| e.door(Era::Child) == (*from, name))
    }

    /// Give exit `i`'s child copy, and whatever door takes its target, the
    /// first arrival (`arrivals::first`) gives a door: `event`
    /// until its played flag is set. The door rewrite then keeps it on the
    /// door that leads there.
    pub fn first_arrival(&mut self, i: usize, event: &str) {
        let flag = crate::flags::played_flag(event);
        let child = Era::Child as usize;
        let exit = &mut self.exits[i];
        for block in [&mut exit.blocks[child], &mut exit.lands[child]] {
            for (key, value) in [
                (field::INIT_EVENT_NAME, event),
                (field::INIT_EVENT_FLAG, &flag),
            ] {
                let at = BLOCK.iter().position(|k| *k == key);
                let at = at.expect("the init event is in a door's block");
                block[at] = Some(Byml::String(value.into()));
            }
        }
    }

    /// Exit `i`'s landings, for the writer's copy to rename arrival events
    /// in.
    pub(super) fn lands_mut(&mut self, i: usize) -> &mut [Block; 2] {
        &mut self.exits[i].lands
    }

    /// Each exit of `kind`.
    pub fn of_kind(&self, kind: Kind) -> impl Iterator<Item = usize> + '_ {
        (self.exits.iter().enumerate())
            .filter(move |(_, e)| e.kind == kind)
            .map(|(i, _)| i)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A block into `child` and `adult` at `start`.
    pub(crate) fn fake_block(child: &str, adult: &str, start: &str) -> Block {
        let mut block: Block = Default::default();
        let s = |v: &str| Some(Byml::String(v.into()));
        for (key, value) in [
            (field::NEXT_BANC_PARAM_NAME_CHILD, child),
            (field::NEXT_BANC_PARAM_NAME_ADULT, adult),
            (field::NEXT_START_POS_NAME, start),
        ] {
            block[BLOCK.iter().position(|k| *k == key).unwrap()] = s(value);
        }
        block
    }

    /// [`fake_block`] for both eras.
    pub(crate) fn fake_blocks(child: &str, adult: &str, start: &str) -> [Block; 2] {
        let block = fake_block(child, adult, start);
        [block.clone(), block]
    }

    /// Two-way exits between made-up maps: each `(a, b)` a pair, each map
    /// with a child and an adult copy.
    pub(crate) fn fake_table(links: &[(&str, &str)]) -> Table {
        let mut exits = Vec::new();
        for (a, b) in links {
            for (from, to) in [(a, b), (b, a)] {
                exits.push((
                    AreaName::of(from),
                    MapName::of(&format!("{from}_Child")),
                    format!("{from}_To{to}"),
                    fake_blocks(
                        &format!("{to}_Child"),
                        &format!("{to}_Adult"),
                        &format!("{to}_To{from}"),
                    ),
                ));
            }
        }
        Table::new(exits).unwrap()
    }

    #[test]
    fn folders_and_ids() {
        assert_eq!(folder("FakeHill_Child"), "FakeHill");
        assert_eq!(folder("FakeHill_Adult_Alternative"), "FakeHill");
        assert_eq!(folder("FakeCave"), "FakeCave");
        let area = shared_area(&MapName::of("FakeHill_Adult_Alternative"));
        assert_eq!(area, AreaName::of("FakeHill"));
        assert_eq!(kebab("FakeHillTop"), "fake-hill-top");
    }

    #[test]
    fn two_way_exits_pair_and_are_overworld() {
        let table = fake_table(&[("FakeHill", "FakeVale"), ("FakeVale", "FakeLake")]);
        assert_eq!(table.exits().len(), 4);
        let hill = table.index("fake-hill>fake-vale").unwrap();
        let back = table.index("fake-vale>fake-hill").unwrap();
        assert_eq!(table.exit(hill).pair, Some(back));
        assert_eq!(table.exit(back).pair, Some(hill));
        assert!(table.exits().iter().all(|e| e.kind == Kind::Overworld));
        assert_eq!(
            table.find(
                &MapName::of("FakeHill_Adult"),
                Era::Adult,
                &MapName::of("FakeVale_Adult"),
                "FakeVale_ToFakeHill",
                Some("FakeHill_ToFakeVale")
            ),
            Some(hill)
        );
    }

    #[test]
    fn an_exit_without_a_way_back_is_fixed() {
        let mut exits = vec![(
            AreaName::of("FakeHill"),
            MapName::of("FakeHill_Child"),
            "FakeHill_Drop".to_string(),
            fake_blocks("FakeVale_Child", "FakeVale_Adult", "Nowhere"),
        )];
        exits.push(exits[0].clone());
        exits[1].3 = fake_blocks("FakeLake_Child", "FakeLake_Adult", "Nowhere");
        let table = Table::new(exits).unwrap();
        assert!(table.exits().iter().all(|e| e.kind == Kind::Fixed));
        assert!(table.exits().iter().all(|e| e.pair.is_none()));
    }

    #[test]
    fn exits_sharing_maps_take_their_start() {
        let mut table = fake_table(&[("FakeHill", "FakeVale")]);
        let mut exits: Vec<_> = (table.exits.drain(..))
            .map(|e| {
                (
                    e.from,
                    MapName::of(&format!("{}_Child", e.from)),
                    e.name,
                    e.blocks,
                )
            })
            .collect();
        let mut second = exits[0].clone();
        second.3 = fake_blocks("FakeVale_Child", "FakeVale_Adult", "FakeVale_Side");
        second.2 = "FakeHill_Side".into();
        exits.push(second);
        let table = Table::new(exits).unwrap();
        let ids: Vec<&str> = table.exits().iter().map(|e| e.id.as_str()).collect();
        assert!(
            ids.contains(&"fake-hill>fake-vale@FakeVale_Side"),
            "{ids:?}"
        );
        assert!(table.resolve("fake-hill>fake-vale").is_err(), "two of them");
        assert!(table.resolve("fake-vale>fake-hill").is_ok());
        // Spelled for a world outside the app, and read back.
        let side = public("fake-hill>fake-vale@FakeVale_Side");
        assert_eq!(side, "fake-hill>fake-vale@fake-vale-side");
        let i = table.resolve(&side).unwrap();
        assert_eq!(table.exit(i).id, "fake-hill>fake-vale@FakeVale_Side");
        assert_eq!(public("fake-vale>fake-hill"), "fake-vale>fake-hill");
    }

    #[test]
    fn every_loading_zone_is_in_the_table() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        for &d in Dungeon::ALL {
            let (front, out) = (table.front_of(d).unwrap(), table.out_of(d).unwrap());
            assert_eq!(table.exit(front).pair, Some(out), "{d}");
        }
        let overworld = table.of_kind(Kind::Overworld).count();
        assert!(overworld >= 40, "{overworld} overworld exits");
        assert_eq!(overworld % 2, 0, "every overworld exit has its pair");
        for e in table.exits() {
            if e.kind == Kind::Overworld {
                let p = table.exit(e.pair.unwrap());
                assert_eq!(p.kind, Kind::Overworld, "{} and {}", e.id, p.id);
            }
        }
        for world in crate::world::exits(&romfs).unwrap() {
            assert!(
                (table.find(
                    &world.from,
                    world.era,
                    &world.to,
                    &world.to_start,
                    world.name.as_deref()
                ))
                .is_some(),
                "{} to {} at {}",
                world.from,
                world.to,
                world.to_start
            );
        }
    }
}
