//! Every loading zone in the game, read from the vanilla bancs: each one's
//! id, its destination block, its kind and its pair. What logic, the writer,
//! the spoiler and the tracker read (total entrance shuffle spec).

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, Romfs};

use super::{BLOCK, DUNGEONS, Role, door_of_actor, role};
use crate::checks::{actors, bancs, str_field};
use crate::known::{Name, field};
use crate::per_dump::PerDump;
use crate::world::{Era, node_of};

/// A door's destination, a value or nothing for each of [`BLOCK`].
pub type Block = [Option<Byml>; BLOCK.len()];

pub(super) fn block_of(dynamic: &Byml) -> Block {
    BLOCK.map(|key| dynamic.as_map().ok()?.get(&**key).cloned())
}

/// `block`'s field `key`, if it names one.
fn field_of<'a>(block: &'a Block, key: &Name) -> Option<&'a str> {
    let at = BLOCK.iter().position(|k| *k == key)?;
    block[at].as_ref()?.as_string().ok().map(|s| s.as_str())
}

/// The map `era`'s Link loads through `block`.
fn map_of(block: &Block, era: Era) -> Option<&str> {
    field_of(
        block,
        match era {
            Era::Child => field::NEXT_BANC_PARAM_NAME_CHILD,
            Era::Adult => field::NEXT_BANC_PARAM_NAME_ADULT,
        },
    )
}

/// The Market's castle door, one per era file (child to Hyrule Castle,
/// adult to Ganon's Castle grounds), and its ways back: each pair of
/// single-era exits, by their arrivals (the child's, then the adult's),
/// becomes one exit with an id of its own, landing by age.
pub(super) const MERGED: [(&Name, &Name, &str); 2] = [
    (
        field::HYRULE_CASTLE_ENTRANCE,
        field::GANON_CASTLE_ENTRANCE,
        "market>castle-grounds",
    ),
    (
        field::MARKET_FRONT_OF_HYRULE_CASTLE,
        field::MARKET_ENTRANCE_FROM_CASTLE,
        "castle-grounds>market",
    ),
];

/// Targets only one era's maps can arrive at, by their arrival: the other
/// era lands at a counterpart's in the same area. Gerudo Fortress has no
/// child map, and child Link in the adult one reads adult to every door
/// after it, so child lands in the valley.
pub(super) const BORROWED: [(&Name, Era, &Name); 7] = [
    (
        field::GRAVE_YARD_KAKARIKO_WINDMILL_SIDE,
        Era::Child,
        field::GRAVE_YARD_KAKARIKO_SIDE,
    ),
    (
        field::KAKARIKO_WINDMILL_GRAVE_YARD_SIDE,
        Era::Child,
        field::KAKARIKO_GRAVE_YARD_SIDE,
    ),
    (
        field::GERUDO_VALLEY_FROM_GERUDO_FORTRESS,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
    (
        field::HOUNTED_WASTELAND_FROM_GERUDO_FORTRESS,
        Era::Child,
        field::HOUNTED_WASTELAND_FROM_DESERT_COLOSSUS,
    ),
    (
        field::GERUDO_FORTRESS_FROM_GERUDO_VALLEY,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
    (
        field::GERUDO_FORTRESS_FROM_HOUNTED_WASTELAND,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
    // The Gerudo Training Ground's way out, once child can come in.
    (
        field::GERUDO_FORTRESS_FROM_GERUDO_TRAINING_GROUND,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
];

/// What an exit is to the shuffle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A dungeon's front door or front exit.
    Dungeon(Role),
    /// Between two overworld maps, with a way back.
    Overworld,
    /// Never shuffles: the endgame, the Spirit Temple's hands, the Ice
    /// Cavern's backdoor, anything without a way back.
    Fixed,
}

/// One way out of a map. Wide entrances (several trigger boxes) and the
/// child and adult copies of one door are one exit.
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    /// `from>to`, the maps' folders in kebab case, with `@start` where one
    /// pair of maps has several exits.
    pub id: String,
    /// The Banc folder it stands in.
    pub from: String,
    /// Its placement's name, which is also the arrival point beside it.
    /// Empty for an unnamed one, like the Lost Woods' wrong turns.
    pub name: String,
    /// Where it leads, the child copy's then the adult's: the copies can
    /// name different arrival events.
    blocks: [Block; 2],
    /// Where the adult copy stands (folder, name) when it isn't beside the
    /// child's: the castle's merged exits.
    adult_door: Option<(String, String)>,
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
    /// An exit with `id` and `blocks`, its other fields still to fill.
    fn with(id: String, blocks: [Block; 2]) -> Self {
        Self {
            id,
            from: String::new(),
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
    pub fn map(&self, era: Era) -> Option<&str> {
        map_of(self.block(era), era)
    }

    /// The arrival point its child copy lands at.
    pub fn start(&self) -> &str {
        self.start_of(Era::Child)
    }

    /// The arrival point its `era` copy lands at.
    pub fn start_of(&self, era: Era) -> &str {
        field_of(self.block(era), field::NEXT_START_POS_NAME).unwrap_or_default()
    }

    /// Where its `era` copy stands: its folder and its name.
    pub fn door(&self, era: Era) -> (&str, &str) {
        match (era, &self.adult_door) {
            (Era::Adult, Some((from, name))) => (from, name),
            _ => (&self.from, &self.name),
        }
    }

    /// Which copy stands in map `node`, which is the one the writer
    /// writes there: a map with no era holds the child's, unless only the
    /// adult's stands in its folder.
    pub fn copy_in(&self, node: &str) -> Era {
        let (_, eras) = node_of(node);
        (eras.into_iter())
            .find(|&era| self.door(era).0 == folder(node))
            .unwrap_or_default()
    }

    /// The block an exit's `copy` takes when it takes this exit's target.
    pub fn landing(&self, copy: Era) -> &Block {
        &self.lands[copy as usize]
    }

    /// Where `era`'s Link lands through an exit's `copy` that takes this
    /// exit's target: the map, then the arrival point.
    pub fn lands_at(&self, copy: Era, era: Era) -> Option<(&str, &str)> {
        let block = self.landing(copy);
        Some((
            map_of(block, era)?,
            field_of(block, field::NEXT_START_POS_NAME).unwrap_or_default(),
        ))
    }

    /// The exit `era`'s landing is borrowed from, by id, if it is.
    pub fn lent(&self, era: Era) -> Option<&str> {
        self.lent[era as usize].as_deref()
    }

    fn maps(&self) -> impl Iterator<Item = &str> {
        Era::BOTH.into_iter().filter_map(|era| self.map(era))
    }

    /// The Banc folder it leads into.
    pub fn leads_to(&self) -> Option<&str> {
        self.maps().next().map(super::folder)
    }

    /// The dungeon its front door leads into, if it is one.
    pub fn dungeon_inside(&self) -> Option<usize> {
        match self.kind {
            Kind::Dungeon(Role::Into(d)) => Some(d),
            _ => None,
        }
    }
}

/// The folder a map node is in: its name without the era and the
/// alternative copy.
pub fn folder(node: &str) -> &str {
    let node = node.strip_suffix("_Alternative").unwrap_or(node);
    (["_Child", "_Adult"].iter())
        .find_map(|era| node.strip_suffix(era))
        .unwrap_or(node)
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
        // Each door once per folder, destination and name, with each era
        // copy's block.
        type Seen = (String, [Option<Block>; 2]);
        let mut seen: BTreeMap<(String, String, String), Seen> = BTreeMap::new();
        for (file, doc) in bancs(romfs)? {
            let doc = doc?;
            let (node, eras) = node_of(&file);
            for actor in actors(&doc.root)? {
                let Some(dynamic) = door_of_actor(actor) else {
                    continue;
                };
                let block = block_of(dynamic);
                let name = str_field(actor, "Name").unwrap_or_default().to_owned();
                let to = Exit::with(String::new(), [block.clone(), block.clone()]);
                let to = format!("{:?} {}", Era::BOTH.map(|era| to.map(era)), to.start());
                let entry = (seen.entry((folder(&node).to_owned(), to, name)))
                    .or_insert_with(|| (node.clone(), [None, None]));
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
        let merged = MERGED.map(|(c, a, id)| (c.get(), a.get(), id));
        let borrowed = BORROWED.map(|(t, era, by)| (t.get(), era, by.get()));
        Self::new(exits.collect())?.by_age(&merged, &borrowed)
    }

    /// The table of `exits`: each one's folder, a map node it stands in,
    /// its name and its blocks. Works out ids, kinds and pairs.
    pub(crate) fn new(exits: Vec<(String, String, String, [Block; 2])>) -> Result<Self> {
        let mut exits: Vec<(Exit, String)> = exits
            .into_iter()
            .map(|(from, node, name, blocks)| {
                let exit = Exit {
                    from,
                    name,
                    ..Exit::with(String::new(), blocks)
                };
                (exit, node)
            })
            .collect();
        // Ids: `from>to`, made unique by the start where needed.
        let base = |e: &Exit| -> String {
            let to = e.maps().next().map(folder).unwrap_or("nowhere");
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
        if let Some(w) = exits.windows(2).find(|w| w[0].0.id == w[1].0.id) {
            bail!("two exits named {}", w[0].0.id);
        }
        // Pairs: each lands at the arrival point named after the other.
        let pairs: Vec<Option<usize>> = (exits.iter())
            .map(|(e, _)| {
                let back = (exits.iter()).position(|(r, _)| {
                    !r.name.is_empty()
                        && r.name == e.start()
                        && e.maps().any(|m| folder(m) == r.from)
                        && r.maps().any(|m| folder(m) == e.from)
                })?;
                (exits[back].0.start() == e.name).then_some(back)
            })
            .collect();
        // By string: a test without the dump names them by placeholder.
        let dungeon = |name: &str| DUNGEONS.iter().any(|d| d.node.get() == name);
        for (i, (e, node)) in exits.iter_mut().enumerate() {
            e.pair = pairs[i];
            e.kind = match role(node, e.maps(), e.start()) {
                Some(r) => Kind::Dungeon(r),
                None if e.pair.is_some()
                    && !dungeon(&e.from)
                    && !e.maps().any(|m| dungeon(folder(m))) =>
                {
                    Kind::Overworld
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

    /// Lands every target both ages somewhere real (landing by age):
    /// each of `merged`'s pairs of single-era exits, by their arrivals,
    /// the child's then the adult's, becomes one exit with the id given;
    /// each of `borrowed`'s targets, by its arrival, lands an era at a
    /// counterpart's arrival.
    pub(super) fn by_age(
        mut self,
        merged: &[(&str, &str, &str)],
        borrowed: &[(&str, Era, &str)],
    ) -> Result<Self> {
        let one = |exits: &[Exit], start: &str| -> Result<usize> {
            let mut found = (exits.iter().enumerate()).filter(|(_, e)| e.start() == start);
            match (found.next(), found.next()) {
                (Some((i, _)), None) => Ok(i),
                (Some(_), Some(_)) => bail!("several exits land at {start}"),
                (None, _) => bail!("no exit lands at {start}"),
            }
        };
        // Pairs by id, so they survive the merge.
        let mut pairs: BTreeMap<String, String> = (self.exits.iter())
            .filter_map(|e| Some((e.id.clone(), self.exits[e.pair?].id.clone())))
            .collect();
        for &(child, adult, id) in merged {
            let (c, a) = (one(&self.exits, child)?, one(&self.exits, adult)?);
            let adult = self.exits[a].clone();
            let renamed = [self.exits[c].id.clone(), adult.id.clone()];
            let e = &mut self.exits[c];
            e.id = id.to_owned();
            e.blocks[Era::Adult as usize] = adult.blocks[Era::Adult as usize].clone();
            e.lands = e.blocks.clone();
            e.adult_door = Some((adult.from, adult.name));
            self.exits.remove(a);
            for old in renamed {
                if let Some(pair) = pairs.remove(&old) {
                    pairs.insert(id.to_owned(), pair);
                }
                for pair in pairs.values_mut().filter(|p| **p == old) {
                    *pair = id.to_owned();
                }
            }
        }
        self.exits.sort_by(|a, b| a.id.cmp(&b.id));
        for i in 0..self.exits.len() {
            let pair = pairs.get(&self.exits[i].id);
            self.exits[i].pair = pair.and_then(|p| self.index(p));
        }
        for &(target, era, by) in borrowed {
            let (t, by) = (one(&self.exits, target)?, one(&self.exits, by)?);
            let (lands, lent) = (self.exits[by].block(era).clone(), self.exits[by].id.clone());
            self.exits[t].lands[era as usize] = lands;
            self.exits[t].lent[era as usize] = Some(lent);
        }
        Ok(self)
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

    /// The exit `name` names: its id, a dungeon's id for its front door, or
    /// an id without its `@start` when only one exit has it.
    pub fn resolve(&self, name: &str) -> Result<usize> {
        if let Some(i) = self.index(name) {
            return Ok(i);
        }
        if let Some(d) = DUNGEONS.iter().position(|d| d.id == name) {
            return self.front_of(d);
        }
        let prefix = format!("{name}@");
        let mut found = (self.exits.iter().enumerate()).filter(|(_, e)| e.id.starts_with(&prefix));
        match (found.next(), found.next()) {
            (Some((i, _)), None) => Ok(i),
            (Some(_), Some(_)) => bail!("{name} names several exits: add its @start"),
            _ => bail!("no exit {name}"),
        }
    }

    /// The front door of dungeon `d` of [`DUNGEONS`].
    pub fn front_of(&self, d: usize) -> Result<usize> {
        self.of(Role::Into(d))
    }

    /// The front exit of dungeon `d` of [`DUNGEONS`].
    pub fn out_of(&self, d: usize) -> Result<usize> {
        self.of(Role::OutOf(d))
    }

    fn of(&self, role: Role) -> Result<usize> {
        (self.exits.iter())
            .position(|e| e.kind == Kind::Dungeon(role))
            .with_context(|| format!("no {role:?} for {}", DUNGEONS[role.dungeon()].label))
    }

    /// The exit in map `node` that leads `era`'s Link to `to`, at `start`,
    /// from a placement named `name`.
    pub fn find(
        &self,
        node: &str,
        era: Era,
        to: &str,
        start: &str,
        name: Option<&str>,
    ) -> Option<usize> {
        let from = folder(node);
        let name = name.unwrap_or_default();
        (self.exits.iter()).position(|e| {
            Era::BOTH.into_iter().any(|copy| {
                e.door(copy) == (from, name)
                    && e.start_of(copy) == start
                    && map_of(e.block(copy), era) == Some(to)
            })
        })
    }

    /// The exit a door `actor` is, in map `node`: by where it leads and
    /// its name, so a block whose arrival event the reveal renamed still
    /// finds its doors.
    pub(super) fn find_door(&self, node: &str, actor: &Byml, dynamic: &Byml) -> Option<usize> {
        let block = block_of(dynamic);
        let door = Exit::with(String::new(), [block.clone(), block]);
        let name = str_field(actor, "Name").unwrap_or_default();
        let from = folder(node);
        (self.exits.iter()).position(|e| {
            Era::BOTH.into_iter().any(|copy| {
                e.door(copy) == (from, name)
                    && e.start_of(copy) == door.start()
                    && (Era::BOTH.iter()).all(|&era| map_of(e.block(copy), era) == door.map(era))
            })
        })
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
                    from.to_string(),
                    format!("{from}_Child"),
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
                "FakeHill_Adult",
                Era::Adult,
                "FakeVale_Adult",
                "FakeVale_ToFakeHill",
                Some("FakeHill_ToFakeVale")
            ),
            Some(hill)
        );
    }

    #[test]
    fn an_exit_without_a_way_back_is_fixed() {
        let mut exits = vec![(
            "FakeHill".to_string(),
            "FakeHill_Child".to_string(),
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
                    e.from.clone(),
                    format!("{}_Child", e.from),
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
    }

    /// A one-era exit from `from` to `to` at `start`, standing in `from`'s
    /// `era` map, named after where it lands back.
    fn one_era(
        from: &str,
        era: &str,
        to: &str,
        start: &str,
        name: &str,
    ) -> (String, String, String, [Block; 2]) {
        (
            from.into(),
            format!("{from}_{era}"),
            name.into(),
            fake_blocks(&format!("{to}_Child"), &format!("{to}_Adult"), start),
        )
    }

    #[test]
    fn merged_exits_are_one_each_way_and_borrowed_landings_lend() {
        let mut exits = vec![
            one_era(
                "FakeTown",
                "Child",
                "FakeKeep",
                "FakeKeep_Gate",
                "FakeTown_Keep",
            ),
            one_era(
                "FakeKeep",
                "Child",
                "FakeTown",
                "FakeTown_Keep",
                "FakeKeep_Gate",
            ),
            one_era(
                "FakeTown",
                "Adult",
                "FakeKeep",
                "FakeRuin_Gate",
                "FakeTown_Ruin",
            ),
            one_era(
                "FakeRuin",
                "Adult",
                "FakeTown",
                "FakeTown_Ruin",
                "FakeRuin_Gate",
            ),
        ];
        let table = fake_table(&[("FakeHill", "FakeVale")]);
        for e in table.exits() {
            exits.push((
                e.from.clone(),
                format!("{}_Child", e.from),
                e.name.clone(),
                e.blocks.clone(),
            ));
        }
        let table = Table::new(exits).unwrap();
        let merged = [
            ("FakeKeep_Gate", "FakeRuin_Gate", "fake-town>fake-grounds"),
            ("FakeTown_Keep", "FakeTown_Ruin", "fake-grounds>fake-town"),
        ];
        let borrowed = [("FakeHill_ToFakeVale", Era::Child, "FakeKeep_Gate")];
        let table = table.by_age(&merged, &borrowed).unwrap();
        assert_eq!(table.exits().len(), 4);
        let (into, back) = (
            table.index("fake-town>fake-grounds").unwrap(),
            table.index("fake-grounds>fake-town").unwrap(),
        );
        assert_eq!(table.exit(into).pair, Some(back));
        assert_eq!(table.exit(back).pair, Some(into));
        let back = table.exit(back);
        assert_eq!(back.door(Era::Child), ("FakeKeep", "FakeKeep_Gate"));
        assert_eq!(back.door(Era::Adult), ("FakeRuin", "FakeRuin_Gate"));
        assert_eq!(back.copy_in("FakeRuin"), Era::Adult);
        assert_eq!(back.copy_in("FakeKeep"), Era::Child);
        let into = table.exit(into);
        assert_eq!(
            into.lands_at(Era::Child, Era::Child),
            Some(("FakeKeep_Child", "FakeKeep_Gate"))
        );
        assert_eq!(
            into.lands_at(Era::Adult, Era::Adult),
            Some(("FakeKeep_Adult", "FakeRuin_Gate"))
        );
        assert_eq!(
            table.find(
                "FakeTown_Adult",
                Era::Adult,
                "FakeKeep_Adult",
                "FakeRuin_Gate",
                Some("FakeTown_Ruin")
            ),
            table.index("fake-town>fake-grounds")
        );
        // The hill's way back lands child at the keep, adult at home.
        let hill = table.exit(table.index("fake-vale>fake-hill").unwrap());
        assert_eq!(hill.lent(Era::Child), Some("fake-town>fake-grounds"));
        assert_eq!(
            hill.lands_at(Era::Child, Era::Child),
            Some(("FakeKeep_Child", "FakeKeep_Gate"))
        );
        assert_eq!(
            hill.lands_at(Era::Adult, Era::Adult),
            Some(("FakeHill_Adult", "FakeHill_ToFakeVale"))
        );
        assert_eq!(
            hill.start(),
            "FakeHill_ToFakeVale",
            "its own door is unchanged"
        );
        assert!(
            fake_table(&[])
                .by_age(&[], &[("FakeNowhere", Era::Child, "FakeKeep_Gate")])
                .is_err()
        );
    }

    #[test]
    fn the_castle_is_one_exit_each_way_and_every_borrowed_landing_is_its_counterparts() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        for (child, adult, id) in MERGED {
            let e = table.exit(table.index(id).unwrap());
            assert_eq!(e.start_of(Era::Child), child.get(), "{id}");
            assert_eq!(e.start_of(Era::Adult), adult.get(), "{id}");
            assert_eq!(e.kind, Kind::Overworld, "{id}");
            assert!(
                table
                    .exits()
                    .iter()
                    .all(|o| o.id == id || ![child.get(), adult.get()].contains(&o.start()))
            );
        }
        let into = table.index(MERGED[0].2).unwrap();
        assert_eq!(table.exit(into).pair, table.index(MERGED[1].2));
        for (target, era, by) in BORROWED {
            let t = table
                .exits()
                .iter()
                .find(|e| e.start() == target.get())
                .unwrap();
            let by = table
                .exits()
                .iter()
                .find(|e| e.start() == by.get())
                .unwrap();
            assert_eq!(t.lent(era), Some(by.id.as_str()));
            assert_eq!(t.landing(era), by.block(era));
            assert_eq!(t.lands_at(era, era).unwrap().1, by.start());
        }
    }

    #[test]
    fn every_loading_zone_is_in_the_table() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        for (d, dungeon) in DUNGEONS.iter().enumerate() {
            let (front, out) = (table.front_of(d).unwrap(), table.out_of(d).unwrap());
            assert_eq!(table.exit(front).pair, Some(out), "{}", dungeon.label);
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
