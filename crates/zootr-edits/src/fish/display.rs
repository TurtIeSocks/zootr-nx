//! What each fish shows (fishsanity spec, Display 1b): a fish clone per
//! item, drawing it ([`super::look`]), placed where the fish swims.
//!
//! A fish dealt a line's level or ammo shows what Link would get, as a pot
//! does ([`crate::pickups::steps`]): a placement per step, each standing
//! while its step is the one. Every one stands only until the fish gives
//! its item, and a plain fish, one more copy, stands from then on. The
//! gates are eager, so a fish already swimming swaps once Link levels up.
//! Every placement is a spot of the fish's, so the hook names the fish
//! whichever is landed. The fairies show theirs the same way
//! ([`Display::holder`]).

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, par_map, threads};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_path};
use zootr_hook::Spot;

use super::look::{self, Host};
use super::{Fish, VANILLA};
use crate::actors::{
    CopyFile, TABLE, Tables, component, doc, path_of, raw, renamed, resolved, with_ref, write_clone,
};
use crate::checks::{self, Dropped, GYAML, TRANSLATE, actors_mut, copy_hash, hash_of, triple};
use crate::gamedata::Op;
use crate::holder_steps;
use crate::known::field::{ASSIGNABLE_ITEM_PARAM, IS_POSSIBLE_TO_BOTTLE};
use crate::known::{ActorName, ItemName};
use crate::made::Items;
use crate::made_once;
use crate::progressive::Lines;
use crate::shown::Shown;
use crate::shows::{self, and, by_name, not};

/// One clone: the host it's like, its look's number, and what it draws.
struct Look {
    host: &'static Host,
    actor: String,
    look: usize,
    shown: Shown,
}

/// A placement to draw a dealt item at.
pub(crate) struct Holder<'a> {
    /// What draws the item.
    pub host: &'static Host,
    /// The actor the holder is drawn as once it has given.
    pub plain: &'a str,
    pub hash: u64,
    pub item: &'a ItemName,
}

/// Every placement of one kind of holder: each copy, what each is drawn
/// as, and the BoolExp each stands by.
pub struct Display {
    /// Each placement past a holder's own, by the placement it copies.
    copies: Vec<(u64, u64)>,
    /// The actor each placement is drawn as, by its hash: a clone, or the
    /// plain holder.
    gyamls: HashMap<u64, String>,
    /// Each placement's BoolExp, by its hash.
    gates: HashMap<u64, String>,
    /// Each placement's BoolExp and its program.
    pub exps: Vec<(String, Vec<Op>)>,
    pub spots: Vec<Spot>,
    clones: Vec<Look>,
    /// What each item a clone draws shows, read once.
    shown: HashMap<ItemName, Shown>,
    /// Where each copy standing apart from its holder stands, by its hash.
    moves: HashMap<u64, [f32; 3]>,
    /// The BoolExp a placement stands by, by its hash.
    gate: fn(u64) -> String,
}

/// The BoolExp a fish's placement stands by.
pub(crate) fn gate(placement: u64) -> String {
    format!("Rando_Fish_Shows_{placement}")
}

impl Display {
    /// No placements yet, each to stand by the BoolExp `gate` names.
    pub fn empty(gate: fn(u64) -> String) -> Self {
        Self {
            copies: Vec::new(),
            gyamls: HashMap::new(),
            gates: HashMap::new(),
            exps: Vec::new(),
            spots: Vec::new(),
            clones: Vec::new(),
            shown: HashMap::new(),
            moves: HashMap::new(),
            gate,
        }
    }

    /// Each of `fish` placed a step at a time, as `drops` deals them.
    pub fn new(
        romfs: &Romfs,
        fish: &[Fish],
        drops: &HashMap<u64, Dropped>,
        items: &Items,
    ) -> Result<Self> {
        let mut display = Self::empty(gate);
        for f in fish {
            let item = checks::item_at(drops, f.hash, VANILLA);
            let spot = f.spot();
            let holder = Holder {
                host: host_of(f),
                plain: &f.actor,
                hash: f.hash,
                item,
            };
            display.holder(romfs, holder, &f.got(), items, |_| spot)?;
        }
        Ok(display)
    }

    /// A clone a step of `holder`'s item, each standing while its step is
    /// the one and `got` isn't set, then the holder itself once it is.
    /// `spot` is a placement's spot by the actor it's drawn as.
    pub(crate) fn holder(
        &mut self,
        romfs: &Romfs,
        holder: Holder,
        got: &str,
        items: &Items,
        spot: impl Fn(&str) -> Spot,
    ) -> Result<()> {
        let got = by_name(got, Op::Bool);
        let stand = not(got.clone());
        let k = self.steps(romfs, &holder, 0, &stand, items, &spot)?;
        let Holder { plain, hash, .. } = holder;
        self.place(hash, k, plain.to_owned(), got, spot(plain));
        Ok(())
    }

    /// A holder which shows only once it's called up: itself once `got` is
    /// set, and before that a clone a step of its item after it, at `at`,
    /// each standing while its step is the one and `call` holds. Holding
    /// its host's own item, the host itself stands there.
    pub(crate) fn called(
        &mut self,
        romfs: &Romfs,
        holder: Holder,
        (got, call): (&str, Vec<Op>),
        at: [f32; 3],
        items: &Items,
        spot: impl Fn(&str) -> Spot,
    ) -> Result<()> {
        let got = by_name(got, Op::Bool);
        let stand = and(call, not(got.clone()));
        let Holder {
            host, plain, hash, ..
        } = holder;
        self.place(hash, 0, plain.to_owned(), got, spot(plain));
        let own = host.actor.get();
        let end = if holder.item.get() == own {
            self.place(hash, 1, own.to_owned(), stand, spot(own));
            2
        } else {
            self.steps(romfs, &holder, 1, &stand, items, &spot)?
        };
        (1..end).for_each(|k| _ = self.moves.insert(copy_hash(hash, k), at));
        Ok(())
    }

    /// The steps of `holder`'s item, from placement `from` on, each a clone
    /// standing while its step is the one and `stand` holds. The placement
    /// after the last.
    fn steps(
        &mut self,
        romfs: &Romfs,
        holder: &Holder,
        from: usize,
        stand: &[Op],
        items: &Items,
        spot: &impl Fn(&str) -> Spot,
    ) -> Result<usize> {
        let &Holder {
            host, hash, item, ..
        } = holder;
        let steps =
            shows::steps(item, Lines::of(items)).unwrap_or_else(|| vec![(item, Vec::new())]);
        let end = from + steps.len();
        for (k, (shows, program)) in (from..).zip(steps) {
            let program = match program.is_empty() {
                true => stand.to_vec(),
                false => and(program, stand.to_vec()),
            };
            let shown = match self.shown.get(shows) {
                Some(shown) => shown.clone(),
                None => {
                    let shown = look::shown(romfs, shows, items)?;
                    self.shown.entry(*shows).or_insert(shown).clone()
                }
            };
            let actor = self.clone_of(host, shown)?;
            let spot = spot(&actor);
            self.place(hash, k, actor, program, spot);
        }
        Ok(end)
    }

    /// Draw placement `hash` as `actor`, ungated.
    pub(crate) fn draw(&mut self, hash: u64, actor: String) {
        self.gyamls.insert(hash, actor);
    }

    /// The clone of `host` drawing `shown`, made the first time it's asked.
    fn clone_of(&mut self, host: &'static Host, shown: Shown) -> Result<String> {
        if let Some(c) =
            (self.clones.iter()).find(|c| std::ptr::eq(c.host, host) && c.shown == shown)
        {
            return Ok(c.actor.clone());
        }
        // Hosts sharing their maps' names number their looks together.
        let n = (self.clones.iter())
            .filter(|c| c.host.shares_maps(host))
            .count()
            + 1;
        let actor = format!("{}_Rando{n:03}", host.actor.get());
        self.clones.push(Look {
            host,
            actor: actor.clone(),
            look: n,
            shown,
        });
        Ok(actor)
    }

    /// Holder `holder`'s placement `k`, drawn as `actor`, standing by
    /// `program`, found by the hook as `spot`.
    fn place(&mut self, holder: u64, k: usize, actor: String, program: Vec<Op>, spot: Spot) {
        let hash = copy_hash(holder, k);
        if k > 0 {
            self.copies.push((holder, hash));
        }
        let gate = (self.gate)(hash);
        self.gyamls.insert(hash, actor);
        self.gates.insert(hash, gate.clone());
        self.exps.push((gate, program));
        self.spots.push(Spot {
            placed: hash,
            ..spot
        });
    }

    /// Copy in each holder's placements past its own, draw each as its
    /// actor, move each standing apart, and gate each on its BoolExp. Whether `root`, a map's doc,
    /// changed.
    pub fn place_in(&self, root: &mut Byml) -> Result<bool> {
        let copied = holder_steps::copy_in(root, &self.copies)?;
        let mut drawn = false;
        for actor in actors_mut(root)? {
            let Some(hash) = hash_of(actor) else {
                continue;
            };
            let map = actor.as_mut_map()?;
            if let Some(gyaml) = self.gyamls.get(&hash) {
                map.insert(GYAML.into(), Byml::String(gyaml.as_str().into()));
                drawn = true;
            }
            if let Some(at) = self.moves.get(&hash) {
                map.insert(TRANSLATE.into(), triple(*at));
            }
        }
        Ok(holder_steps::gate(root, &self.gates, |_| false)? || copied || drawn)
    }

    /// Each placement past a holder's own, by the placement it copies.
    pub fn copies(&self) -> &[(u64, u64)] {
        &self.copies
    }

    /// Each look's actor, by the actor it copies.
    pub fn looks(&self) -> Vec<(&'static ActorName, &str)> {
        (self.clones.iter())
            .map(|c| (c.host.actor, c.actor.as_str()))
            .collect()
    }

    /// Each clone's files: its look, read as the mod has it so far (a key
    /// copy's model is the seed's), and its host's pack pointed at it, in
    /// the host's own model project.
    /// Run once every model a look may draw is written.
    pub fn write(
        &self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        tables: &mut Tables,
    ) -> Result<()> {
        // A look draws no other look, so a few are made at once.
        for some in self.clones.chunks(2 * threads()) {
            let made = par_map(some, |c| {
                let what = format!("{} {} as {:?}", c.host.actor, c.look, c.shown);
                let read = |path: &str| builder.read(path);
                made_once::files_from(romfs, &what, &read, |read| {
                    c.host.build(&read, &c.shown, c.look)
                })
            });
            for (c, files) in some.iter().zip(made) {
                let files =
                    files.with_context(|| format!("{}'s look ({})", c.actor, c.shown.fmdb))?;
                (files.iter()).try_for_each(|file| file.write(builder))?;
            }
        }
        // Each host's pack, read once for all its clones.
        let mut hosts: HashMap<&str, ActorPack> = HashMap::new();
        for c in &self.clones {
            let host = c.host.actor.get();
            let template = match hosts.entry(host) {
                Entry::Occupied(read) => read.into_mut(),
                Entry::Vacant(new) => new.insert(ActorPack::load(romfs, host)?),
            };
            let (project, model) = (c.host.model.get(), c.host.look_name(c.look)?);
            let mut files = Vec::from(crate::copies::pointed_at(
                template, &c.actor, project, &model,
            )?);
            if let Some([table, assign]) = unbottled(template, &c.actor)? {
                let actor = &mut files[0].doc;
                actor.root = Byml::Map(with_ref(actor.root.as_map()?, TABLE, &table.path)?);
                files.extend([table, assign]);
            }
            write_clone(builder, template, &c.actor, files)?;
            tables.copy(&c.actor, host)?;
            tables.point_at(&c.actor, project, &model)?;
        }
        Ok(())
    }
}

/// Clone `name`'s own parameter table and assignable item param, when
/// `template`'s lets Link bottle it: refusing the bottle, since a clone shows
/// another item than the one a bottle would hold.
fn unbottled(template: &ActorPack, name: &str) -> Result<Option<[CopyFile; 2]>> {
    let table_like = path_of(template, TABLE)?;
    let table_doc = BymlDoc::parse(&raw(template, &table_like)?)?;
    let Some(assign) = component(&resolved(template, &table_like)?, ASSIGNABLE_ITEM_PARAM) else {
        return Ok(None);
    };
    let like = pack_path(&assign);
    let bottles =
        resolved(template, &like)?.get(&**IS_POSSIBLE_TO_BOTTLE) == Some(&Byml::Bool(true));
    if !bottles {
        return Ok(None);
    }
    let assign_doc = BymlDoc::parse(&raw(template, &like)?)?;
    let mut own = assign_doc.root.as_map()?.clone();
    own.insert(IS_POSSIBLE_TO_BOTTLE.get().into(), Byml::Bool(false));
    let assign = CopyFile {
        path: renamed(&like, name),
        doc: doc(own, &assign_doc),
        like,
    };
    let table = with_ref(
        table_doc.root.as_map()?,
        ASSIGNABLE_ITEM_PARAM,
        &assign.path,
    )?;
    let table = CopyFile {
        path: renamed(&table_like, name),
        doc: doc(table, &table_doc),
        like: table_like,
    };
    Ok(Some([table, assign]))
}

fn host_of(f: &Fish) -> &'static Host {
    match f.actor == **super::LOACH {
        true => &look::LOACH,
        false => &look::BASS,
    }
}

/// The Bool the hook sets as fish `f` is landed, whichever of its
/// placements was.
#[cfg(test)]
fn landed_flag(f: &Fish) -> u32 {
    ounce_formats::murmur3(f.landed())
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;

    use super::*;
    use crate::checks::load_banc;
    use crate::game::dev_dump;
    use crate::known::{actor, item};
    use crate::settings::{NewGame, Setting, Words};
    use crate::world::presence_of;

    fn exp(d: &Display, hash: u64) -> &[Op] {
        let e = d.exps.iter().find(|(n, _)| *n == gate(hash));
        &e.unwrap_or_else(|| panic!("no BoolExp for {hash}")).1
    }

    #[test]
    fn a_fish_dealt_the_hookshot_swims_a_step_at_a_time_then_plain() {
        let Some(romfs) = dev_dump() else { return };
        let fish = super::super::find(&romfs).unwrap();
        let bass = fish
            .iter()
            .find(|f| f.actor == **actor::ANIMAL_FISH_BASS)
            .unwrap();
        let loach = fish
            .iter()
            .find(|f| f.actor == **actor::ANIMAL_FISH_LOACH)
            .unwrap();
        let drops = HashMap::from([
            (bass.hash, Dropped::from(item::HOOKSHOT)),
            (loach.hash, Dropped::from(item::HOOKSHOT)),
        ]);
        let new_game = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..Default::default()
        };
        let d = Display::new(
            &romfs,
            &[bass.clone(), loach.clone()],
            &drops,
            &Items::new(&new_game, &[]),
        )
        .unwrap();
        let (hookshot, longshot, plain) =
            (bass.hash, copy_hash(bass.hash, 1), copy_hash(bass.hash, 2));
        // Two looks a host: the Hookshot, the Longshot.
        assert_eq!(d.clones.len(), 4);
        let drawn = |h: u64| d.gyamls[&h].clone();
        assert!(drawn(hookshot).starts_with(&format!("{}_Rando", actor::ANIMAL_FISH_BASS.get())));
        assert_ne!(drawn(hookshot), drawn(longshot));
        assert_eq!(drawn(plain), actor::ANIMAL_FISH_BASS.get());
        assert_eq!(
            drawn(copy_hash(loach.hash, 2)),
            actor::ANIMAL_FISH_LOACH.get()
        );
        // Each step stands while it's the one and the fish hasn't given;
        // the plain fish once it has.
        let got = Op::Bool(murmur3(bass.got()));
        let steps = shows::steps(item::HOOKSHOT, Lines::of(&new_game)).unwrap();
        for (k, h) in [hookshot, longshot].into_iter().enumerate() {
            let want = and(steps[k].1.clone(), not(vec![got]));
            assert_eq!(exp(&d, h), want.as_slice(), "step {k}");
        }
        assert_eq!(exp(&d, plain), [got]);
        // The hook names the fish whichever placement is landed.
        let spots: Vec<&Spot> = d
            .spots
            .iter()
            .filter(|s| s.flag == landed_flag(bass))
            .collect();
        let placed: Vec<u64> = spots.iter().map(|s| s.placed).collect();
        assert_eq!(placed, [hookshot, longshot, plain]);
        // Placed in the pond's file.
        let mut doc = load_banc(&romfs, &bass.file).unwrap();
        assert!(d.place_in(&mut doc.root).unwrap());
        let actors = checks::actors(&doc.root).unwrap();
        for h in [hookshot, longshot, plain] {
            let a = actors.iter().find(|a| hash_of(a) == Some(h)).unwrap();
            assert_eq!(checks::str_field(a, GYAML), Some(drawn(h).as_str()));
            assert_eq!(presence_of(a).unwrap().flag, gate(h));
        }
    }

    #[test]
    fn a_fish_dealt_a_rupee_draws_it_until_it_gives() {
        let Some(romfs) = dev_dump() else { return };
        let fish = super::super::find(&romfs).unwrap();
        let d = Display::new(
            &romfs,
            &fish,
            &HashMap::new(),
            &Items::new(&NewGame::default(), &[]),
        )
        .unwrap();
        // Every bass shares one clone, as does the loach: the Blue Rupee.
        assert_eq!(d.clones.len(), 2);
        assert_eq!(d.spots.len(), 2 * fish.len());
        assert_eq!(d.copies.len(), fish.len());
        let f = &fish[0];
        let got = Op::Bool(murmur3(f.got()));
        assert_eq!(exp(&d, f.hash), [got, Op::Not]);
    }

    /// A fairy's clone refuses the bottle: Link can't bottle a fairy
    /// showing another item. A bass has nothing to refuse.
    #[test]
    fn a_fairy_clone_refuses_the_bottle() {
        let Some(romfs) = dev_dump() else { return };
        let fairy = ActorPack::load(&romfs, item::OBJ_FAIRY).unwrap();
        let [table, assign] = unbottled(&fairy, "FakeFairy_Rando").unwrap().unwrap();
        let (table_at, assign_at) = (table.path, assign.path);
        let (table, assign) = (table.doc, assign.doc);
        assert!(table_at.contains("FakeFairy_Rando") && assign_at.contains("FakeFairy_Rando"));
        assert_eq!(
            component(table.root.as_map().unwrap(), ASSIGNABLE_ITEM_PARAM).map(|r| pack_path(&r)),
            Some(assign_at)
        );
        let own = assign.root.as_map().unwrap();
        assert_eq!(own.get(&**IS_POSSIBLE_TO_BOTTLE), Some(&Byml::Bool(false)));
        let bass = ActorPack::load(&romfs, actor::ANIMAL_FISH_BASS).unwrap();
        assert!(unbottled(&bass, "FakeBass_Rando").unwrap().is_none());
    }
}
