//! The pass over every map: each edit the seed makes to its placed actors.

use std::collections::{HashMap, HashSet};

use anyhow::{Result, bail, ensure};
use ounce_formats::{BymlDoc, par_map, threads};
use ounce_romfs::ModBuilder;
use zootr_hook::Spot;

use super::Parts;
use crate::checks::{self, Dropped, Watched};
use crate::events::Flows;
use crate::known::{ItemName, MapName};
use crate::settings::{AdultJabu, Setting};
use crate::{
    adult_jabu, carpenters, chest_looks, chest_size, enemies, entrances, foe_drops, gifts,
    goron_door, goron_pot, jabu_body, jabu_mood, key_tints, picked, pickups, scrubs, shops,
    start_pos, twins, water_temple,
};

/// The map pass's inputs, worked out once, and what it gathers map by map.
pub(super) struct Banc<'p, 'a> {
    parts: &'p Parts<'a>,
    all: &'p Flows,
    shelves: &'p shops::Shelves<'a>,
    fields: &'p [String],
    /// Whether each event shows its item off, asked once per event.
    posed: HashMap<String, bool>,
    /// The drops placed as a chest's. A pickup's drop is its field, never
    /// the bare item. A cow's is its flow's grant, the Goron pot's its held
    /// stand-in.
    chest_drops: HashMap<u64, Dropped>,
    /// The drops carried by holders whose items moved, to clear.
    carried: &'static [u64],
    /// Each copy of a holder quiet groups make or watch, its steps' and its
    /// picked twin, by the holder: the groups run it too.
    ran: Vec<(u64, u64)>,
    /// A loud holder's copies and a driven sign's twin, which get nodes of
    /// their own instead.
    loud: Vec<(u64, u64)>,
    creators: HashMap<u64, Vec<(String, usize)>>,
    /// The dealt signs, by hash.
    signs: HashMap<u64, &'p crate::signs::Sign>,
    /// Each step copy that stands by its module's own gate instead, so it gets
    /// no name in the group and no node (`pickups::nodes::gates`).
    unbound: HashSet<u64>,
    wiring: pickups::nodes::Wiring,
    /// The holders whose tables go, a step's copy's with its holder's.
    tabled: HashSet<u64>,
    /// The holders whose own drops go.
    lifters: Vec<u64>,
    /// With the enemies quiet, the ones kept.
    kept: Option<HashSet<u64>>,
    chest_events: HashMap<String, Option<String>>,
    /// Changed maps waiting to be serialized a batch at a time.
    changed_maps: Vec<(String, BymlDoc)>,
    /// The carpenters' bridge actors placed, to check once at the end.
    valley: usize,
    thawed: usize,
    /// The walls taken off the Water Temple's mouth, to check likewise.
    mouths: usize,
    found: HashSet<u64>,
    actors: usize,
    spots: Vec<Spot>,
}

impl<'p, 'a> Banc<'p, 'a> {
    pub(super) fn new(
        parts: &'p Parts<'a>,
        all: &'p Flows,
        shelves: &'p shops::Shelves<'a>,
        fields: &'p [String],
    ) -> Result<Self> {
        let (romfs, pieces, steps) = (parts.romfs, &parts.reads.pieces, &parts.steps);
        let cows = &parts.reads.cows;
        let signs: HashMap<u64, _> = parts.reads.signs.iter().map(|s| (s.hash, s)).collect();
        let chest_drops = (parts.drops.iter())
            .filter(|(h, _)| !pieces.iter().any(|p| p.hash == **h))
            .filter(|(h, _)| !cows.iter().any(|c| c.hash() == **h))
            .filter(|(h, _)| !signs.contains_key(h))
            .filter(|(h, _)| **h != goron_pot::HASH)
            .map(|(h, d)| (*h, d.clone()))
            .collect();
        let quiet: HashSet<u64> = (pieces.iter())
            .filter(|p| p.watched == Watched::Quiet)
            .map(|p| p.hash)
            .collect();
        let mut ran = picked::pairs(&parts.picked);
        ran.extend(steps.copies.iter().copied());
        let driven: Vec<(u64, u64)> = crate::signs::driven(&parts.reads.signs).collect();
        let loud: Vec<(u64, u64)> = (ran.iter().copied())
            .filter(|(of, _)| (pieces.iter()).any(|p| p.hash == *of && p.watched == Watched::Loud))
            .chain(driven.iter().copied())
            .collect();
        ran.retain(|(of, _)| quiet.contains(of));
        let creators = match loud.is_empty() {
            true => HashMap::new(),
            false => {
                let holders = loud.iter().map(|(of, _)| *of).collect();
                pickups::nodes::creators(romfs, &holders)?
            }
        };
        // A copy of a holder that lies until picked, whose module's gate a
        // program can read, stands by that gate: naming it in the module's
        // group or duplicating its node hung the map's load (issue #539).
        let unbound: HashSet<u64> = (steps.copies.iter())
            .filter(|(of, _)| parts.gates.contains_key(of))
            .map(|(_, copy)| *copy)
            .collect();
        let mut tabled = pickups::tabled(pieces);
        // A step's copy is placed with its holder's table, which goes too.
        let copied = steps.copies.iter().filter(|(of, _)| tabled.contains(of));
        tabled.extend(copied.map(|(_, copy)| *copy).collect::<Vec<_>>());
        Ok(Self {
            parts,
            all,
            shelves,
            fields,
            posed: HashMap::new(),
            chest_drops,
            carried: match parts.new_game.fortress_keys.moved() {
                true => &carpenters::CARRYING,
                false => &[],
            },
            ran,
            loud,
            creators,
            signs,
            unbound,
            wiring: pickups::nodes::Wiring::default(),
            tabled,
            lifters: pickups::lifters(pieces),
            kept: match parts.new_game.enemies {
                crate::settings::Enemies::None => {
                    Some(enemies::kept(romfs, &parts.dealt, &parts.steps.copies)?)
                }
                _ => None,
            },
            chest_events: HashMap::new(),
            changed_maps: Vec::new(),
            valley: 0,
            thawed: 0,
            mouths: 0,
            found: HashSet::new(),
            actors: 0,
            spots: Vec::new(),
        })
    }

    /// Make every edit to map `rel`, and keep it to write if it changed.
    pub(super) fn edit(
        &mut self,
        builder: &mut ModBuilder,
        rel: String,
        mut doc: BymlDoc,
    ) -> Result<()> {
        let parts = self.parts;
        let (romfs, new_game) = (parts.romfs, parts.new_game);
        let root = &mut doc.root;
        // Before any edit adds a placement: the game's own there stop
        // waiting for Morpha, while Jabu's copies may be set to.
        let thawed = match new_game.on.has(Setting::ZorasDomainThawed) {
            true => crate::thaw::banc(&rel, root)?,
            false => 0,
        };
        self.thawed += thawed;
        // Before every edit below, so Jabu's copies in the adult fountain
        // take the same fields and door rewrite as the child's.
        let mut edited = adult_jabu::copy(romfs, &rel, root, new_game.adult_jabu)?;
        // Before every check edit below: each silver rupee's check is a
        // copy at its spot, which the fields give what's dealt there.
        edited |= crate::silver::place(root, new_game.silver_rupees)?;
        // First, so a check placed in its twin's map takes its drop below.
        edited |= twins::place(&rel, root, &parts.twins)? > 0;
        // Before the holders, so a drawn enemy's twin and marked copy are of
        // the kind drawn.
        let drawn = enemies::shuffle::place(root, &parts.enemies)?;
        // Before the fields, so each twin keeps its holder's vanilla drop.
        edited |= picked::place(root, &parts.picked)? > 0;
        // After the twins, and before the steps' copies and the spots, which
        // read what each holder drops.
        edited |= !checks::clear_drops(root, &self.lifters)?.is_empty();
        // Before the fields, which give each cow its gold copy and each
        // plain cow's twin its clone.
        edited |= crate::cows::place(root, &parts.reads.cows)?;
        // Before the statues: Sheik waits for a soul too.
        if parts.reads.castle_sheik {
            edited |= crate::castle_sheik::place(&rel, root)?;
        }
        edited |= parts.dogs.place(&rel, root)?;
        edited |= crate::statues::place(root, &parts.reads.people)?;
        edited |= crate::statues::spawns::place(&rel, root, new_game)?;
        edited |= crate::statues::serenade::place(&rel, root, new_game)?;
        edited |= crate::statues::locked::place(&rel, root, new_game, &parts.reads.people)?;
        // Before the signs, one of which it moves to the map's other file.
        edited |= entrances::Shuffle::of(new_game).interiors
            && entrances::let_out::place(romfs, &rel, root)?;
        // Before the fields too, so each sign's twin keeps its vanilla read.
        edited |= crate::signs::place(root, &self.signs)? > 0;
        // Before the step gates and the fields, which give each seat its
        // gate and its pickup.
        edited |= parts.seats.place(root)?;
        // After the twins, so each step is a copy of a holder standing until
        // picked, and before the fields, which give each step its stand-in.
        edited |= parts.steps.place(root)?;
        edited |= parts.fish.place_in(root)?;
        edited |= parts.fairies.place_in(root)?;
        edited |= pickups::groups::copy(root, &self.ran)?;
        edited |= self
            .wiring
            .refer(root, &self.loud, &self.creators, &self.unbound)?;
        // Before the fields, which give each step's copy its stand-in.
        edited |= self.shelves.place(root)?;
        if !self.shelves.sold.is_empty() {
            edited |= shops::forest::place(root)?;
        }
        let mut changed = checks::set_fields(root, self.fields)?;
        changed.extend(drawn);
        // After the fields, which name what each drops.
        edited |= foe_drops::lay(root, &parts.picked)?;
        let (map, copies) = (&MapName::of(crate::placed::map_of(&rel)), &parts.copies);
        self.spots
            .extend(picked::spots(map, root, &parts.picked, copies)?);
        self.spots.extend(picked::walkups(
            map,
            root,
            &parts.picked,
            &parts.reads.pieces,
        )?);
        changed.extend(checks::gone_once(root, &parts.gone)?);
        let leaves = scrubs::leaves(root, &parts.gone)?;
        changed.extend(checks::gone_once(root, &leaves)?);
        if let Some(kept) = &self.kept {
            changed.extend(enemies::hide(root, kept)?);
        }
        // The wall over the temple's mouth, so the entrance is reachable the
        // way its logic rule already says it is (`water_temple`).
        let opened = water_temple::open(root, new_game.randomized)?;
        self.mouths += usize::from(opened);
        edited |= opened;
        edited |= crate::masks::shut(root, new_game)?;
        // Before the door rewrite, which moves this door's block when it's shuffled.
        edited |= new_game.randomized && goron_door::place(root)?;
        edited |= new_game.randomized && crate::lizalfos::place(root)?;
        edited |= crate::door_keys::place(romfs, &rel, root, new_game)?;
        edited |= crate::trial_doors::place(&rel, root, new_game)?;
        edited |= crate::boss_doors::place(&rel, root, new_game)?;
        changed.extend(checks::clear_drops(root, self.carried)?);
        changed.extend(checks::clear_tables(root, &self.tabled)?);
        let (all, posed) = (self.all, &mut self.posed);
        let shows_off = |e: &str| {
            *posed
                .entry(e.to_owned())
                .or_insert_with(|| all.shows_off(e))
        };
        changed.extend(checks::set_drops(root, &self.chest_drops, shows_off)?);
        let resize =
            |size, drop: &ItemName| chest_size::resized(new_game, &new_game.foreign, size, drop);
        edited |= checks::resize_chests(root, resize)? > 0;
        // The game's own chests each open by the event they name.
        let resizes =
            new_game.randomized || new_game.chest_size != crate::settings::ChestSize::Vanilla;
        edited |= resizes && parts.reads.twins.name(root)? > 0;
        edited |= new_game.on.has(Setting::KeyColors) && key_tints::swap(&rel, root, true)? > 0;
        // After resizing: a resized chest runs its new size's flow.
        let levels = &parts.reads.levels;
        edited |= levels.name(romfs, root, &mut self.chest_events)? > 0;
        // Last: everything above reads a chest by its host's name.
        edited |= chest_looks::swap(&rel, root, new_game, &new_game.foreign)? > 0;
        let bridged = match carpenters::apart(new_game) {
            true => carpenters::valley::banc(&rel, root)?,
            false => 0,
        };
        self.valley += bridged;
        // The game has no loading zone at a boss door, so the doors are made
        // first, for the rewrite to point.
        let shuffle = entrances::Shuffle::of(new_game);
        edited |= shuffle.bosses
            && (entrances::boss::place(&rel, root)? | entrances::locks::place(&rel, root)?);
        edited |= match (&parts.reads.doors, shuffle.interiors) {
            (Some(d), true) => entrances::interiors::place(&rel, root, &d.table)?,
            _ => false,
        };
        // Before the rewrite, which points a grotto made a door.
        edited |= match (&parts.reads.doors, shuffle.grottos) {
            (Some(d), true) => {
                entrances::grottos::place(&rel, root, &d.table, &new_game.entrances, &d.flags)?
                    | entrances::grottos::land_in(romfs, &rel, root)?
            }
            _ => false,
        };
        edited |= crate::course::place(&rel, root, new_game.course.as_ref())?;
        edited |= match &parts.reads.doors {
            Some(d) => entrances::rewrite(&rel, root, &new_game.entrances, &d.table)? > 0,
            None => false,
        };
        // After the rewrite, which may point this exit at itself.
        edited |= shuffle.overworld && entrances::frozen_lake::place(&rel, root)?;
        edited |= crate::signs::leave_solid(root, &self.signs)? > 0;
        edited |= bridged > 0 || thawed > 0 || !changed.is_empty();
        if edited {
            self.actors += changed.len();
            self.found.extend(changed);
            self.changed_maps.push((rel, doc));
            if self.changed_maps.len() >= 2 * threads() {
                write_maps(builder, &mut self.changed_maps)?;
            }
        }
        Ok(())
    }

    /// Write the maps still waiting and the files the pass gathered, and
    /// check every field and drop found its actor. Returns how many
    /// placements changed, and each holder's spot.
    pub(super) fn finish(mut self, builder: &mut ModBuilder) -> Result<(usize, Vec<Spot>)> {
        let parts = self.parts;
        let (romfs, adult_jabu) = (parts.romfs, parts.new_game.adult_jabu);
        write_maps(builder, &mut self.changed_maps)?;
        if carpenters::apart(parts.new_game) {
            carpenters::valley::check_banc(self.valley)?;
            carpenters::write(romfs, builder)?;
        }
        if parts.new_game.on.has(Setting::ZorasDomainThawed) {
            crate::thaw::check_banc(self.thawed)?;
        }
        if parts.new_game.randomized {
            water_temple::check_banc(self.mouths)?;
        }
        let shuffle = entrances::Shuffle::of(parts.new_game);
        if shuffle.bosses || shuffle.interiors || shuffle.grottos || adult_jabu != AdultJabu::Off {
            start_pos::edit(romfs, builder, |root| {
                adult_jabu::arrival(root, adult_jabu)?;
                if shuffle.bosses {
                    entrances::boss::arrivals(root)?;
                }
                if shuffle.grottos {
                    entrances::grottos::arrivals(romfs, root)?;
                }
                match shuffle.interiors {
                    true => entrances::interiors::arrivals(root),
                    false => Ok(()),
                }
            })?;
        }
        adult_jabu::strip_foliage(romfs, builder, adult_jabu)?;
        jabu_mood::write(builder, adult_jabu)?;
        jabu_body::write(builder, adult_jabu)?;
        self.wiring.write(romfs, builder)?;
        foe_drops::write(romfs, builder, &parts.picked)?;
        for f in self.fields {
            let hash = checks::parse_field(f)?.hash;
            ensure!(
                self.found.contains(&hash),
                "no actor with hash {hash} for {f}"
            );
        }
        // Checks that aren't a placed actor's drop.
        let gift = |h: &u64| {
            gifts::by_hash(*h).is_some()
                || scrubs::SCRUBS.iter().any(|s| s.hash() == *h)
                || parts.reads.pieces.iter().any(|p| p.hash == *h)
                || parts.reads.cows.iter().any(|c| c.hash() == *h)
                || parts.reads.fish.iter().any(|f| f.hash == *h)
                || parts.reads.signs.iter().any(|s| s.hash == *h)
                || parts.reads.fairies.iter().any(|f| f.hash == *h)
                || *h == goron_pot::HASH
        };
        let found = &self.found;
        if let Some(missing) = parts.drops.keys().find(|h| !found.contains(*h) && !gift(h)) {
            bail!("no actor with hash {missing} has a {}", checks::DROP_ACTOR);
        }
        Ok((self.actors, self.spots))
    }
}

/// Write each of `maps`, serialized on every core, in order, and empty it.
fn write_maps(builder: &mut ModBuilder, maps: &mut Vec<(String, BymlDoc)>) -> Result<()> {
    let bins = par_map(maps, |(_, doc)| doc.to_binary());
    for ((rel, _), bin) in maps.drain(..).zip(bins) {
        builder.write(&rel, &bin)?;
    }
    Ok(())
}
