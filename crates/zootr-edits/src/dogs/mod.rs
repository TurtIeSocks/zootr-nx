//! The dogs a seed changes: an actor of its own for each that has to differ
//! from the others, since the game has two for the 11 strays and one model
//! for all 12, and each moved one's spot ([`place`]). Richard, moved out of
//! the Market, runs home once Link greets him ([`richard`]). A seed that
//! moves or hunts them, or shuffles their souls, keeps which ones Link has
//! greeted ([`greet`]). Each waits for its soul while those are shuffled
//! ([`souls`]).

mod greet;
pub mod place;
mod richard;
mod souls;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Flowchart, rename_whole};
use ounce_romfs::{ActorPack, ModBuilder};
use zootr_ids::dogs::{Dog, RICHARD, Spot, Spots, Stray};

use crate::actors::{CopyFile, Tables, actor_path, bytes, clone_pack, raw, rewrite, write_clone};
use crate::checks::GYAML;
use crate::copies::pointed_at;
use crate::dog_coat;
use crate::flows::{self, Rewrites};
use crate::gamedata::{GameData, Op};
use crate::grant::Models;
use crate::known::{ActorName, actor, field, flow, map};
use crate::paths::model_file;
use crate::rsdb::{Events, Tags};
use crate::settings::{self, NewGame, Setting};

/// What a seed does to the dogs.
pub struct Dogs {
    /// The dogs with a coat picked for them.
    painted: Vec<Dog>,
    /// Each moved dog's spot.
    spots: Spots,
    /// Whether they're out of the Market, at both ages and all day.
    roam: bool,
    /// Whether the save keeps which of them Link has found.
    finds: bool,
    /// Whether finding them all wins, so every one is always out.
    hunt: bool,
    /// What the game reads for the Kakariko gate being open.
    gate: String,
    /// Whether each waits for its soul.
    souls: bool,
}

impl Dogs {
    /// `new_game`'s, with a coat picked for each of `painted`.
    pub fn of(painted: Vec<Dog>, new_game: &NewGame) -> Self {
        Self {
            painted,
            spots: zootr_logic::dog_spots::drawn(new_game),
            roam: new_game.dogs == settings::Dogs::Anywhere,
            finds: new_game.finds_dogs(),
            hunt: new_game.dog_hunt,
            gate: crate::gate_letter::opens(&new_game.on),
            souls: new_game.on.has(Setting::DogSouls),
        }
    }

    /// The dogs that need a copy of their actor, and whether each has a coat
    /// picked.
    fn copies(&self) -> impl Iterator<Item = (Dog, bool)> {
        let each = |&dog: &Dog| (dog, self.painted.contains(&dog));
        let copied = |&(dog, painted): &(Dog, bool)| match dog.stray() {
            // Each greets by an event of its own to be found.
            Some(_) => painted || self.finds,
            // The Market's and Kakariko's keep his own actors.
            None => self.roam,
        };
        Dog::ALL.iter().map(each).filter(copied)
    }

    /// The strays a seed moved out of the Market's streets. The game makes
    /// each there at night whatever its map file says, so [`richard`] turns
    /// that off for them.
    fn out_of_market(&self) -> Vec<Dog> {
        let streets = |spot: &Spot| {
            spot.stands
                .iter()
                .any(|s| zootr_logic::dog_spots::place(s).is_ok_and(|(m, _)| m == *map::MARKET_CHILD))
        };
        let moved = |dog: &&Dog| dog.stray().is_some();
        let out = |dog: &&Dog| self.spots.get(dog).is_some_and(|s| !streets(s));
        Dog::ALL.iter().filter(moved).filter(out).copied().collect()
    }

    fn strays(&self) -> impl Iterator<Item = (Dog, Stray)> {
        self.copies()
            .filter_map(|(dog, _)| Some((dog, dog.stray()?)))
    }

    /// The Bools the seed adds: whether Link has found each dog.
    pub fn flags(&self) -> Vec<String> {
        let kept = Dog::ALL.iter().filter(|_| self.finds);
        kept.map(|dog| dog.found()).collect()
    }

    /// The BoolExps the seed adds.
    pub fn exps(&self, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
        let missing = self.finds.then(|| richard::missing(gd, &self.gate));
        missing.into_iter().collect()
    }

    /// Each stray with a copy is its copy where the game placed it.
    pub fn fields(&self) -> Vec<String> {
        let field =
            |(dog, stray): (Dog, Stray)| format!("{}.{GYAML}={}", stray.placed.hash(), dog.copy());
        self.strays().map(field).collect()
    }

    /// The flows of Richard's owner, which look up the stray Link brought by
    /// its actor, name the copies. Each dog's first greeting finds it, and
    /// Richard's sends him home from anywhere.
    pub fn flows(&self, rewrites: &mut Rewrites) -> Result<()> {
        if self.strays().next().is_some() {
            for name in [
                flow::SUB_EVENT_FIND_RICHARD,
                actor::NPC_HYLIA_052_CHILD.flow(),
            ] {
                rewrites.edit(name, |flow| self.name_copies(flow))?;
            }
        }
        if !self.finds {
            return Ok(());
        }
        let charts = Models::load(rewrites.romfs())?;
        let models = self.hunt.then(|| Models::of(charts.each_ref()));
        let counts = greet::Counts::load(rewrites, models.transpose()?)?;
        rewrites.edit(flow::ANIMAL_DOG, |flow| {
            counts.strays(flow, self.strays().map(|s| s.0))
        })?;
        match self.spots.get(&Dog::Richard).filter(|_| self.roam) {
            Some(spot) => richard::flows(rewrites, spot, &counts),
            None => rewrites.edit(flow::ANIMAL_DOG, |flow| {
                counts.richard(flow, richard::MISSING)
            }),
        }
    }

    /// The rows of the events the flows gained.
    pub fn events(&self, events: &mut Events) -> Result<()> {
        let found = self.strays().map(|s| s.0).filter(|_| self.finds);
        greet::events(found, events)
    }

    fn name_copies(&self, flow: &mut Flowchart) -> Result<()> {
        for (dog, stray) in self.strays() {
            let named = flows::recast_one(flow, stray.actor, stray.instance, &dog.copy())?;
            ensure!(named > 0, "{} never names {}", flow.name, stray.instance);
        }
        Ok(())
    }

    /// Gives each painted dog a model of its own that names one coat, for
    /// Colors to paint. A stray shows it in its copy, Richard in his own two
    /// actors, and in his copy once he roams.
    pub fn write(
        &self,
        builder: &mut ModBuilder,
        tables: &mut Tables,
        tags: &mut Tags,
    ) -> Result<()> {
        for &dog in &self.painted {
            model(builder, dog)?;
        }
        self.keep_hours(builder)?;
        if self.roam {
            place::all_day(builder)?;
            richard::waits(builder)?;
        }
        if self.hunt {
            richard::moves_nobody(builder)?;
        }
        let moved = self.out_of_market();
        if !moved.is_empty() {
            richard::moved_out(builder, &moved)?;
        }
        for (dog, painted) in self.copies() {
            let host = dog.host();
            self.copy(builder, tables, dog, host, painted)?;
            tags.copy(&dog.copy(), host)?;
        }
        if self.painted.contains(&Dog::Richard) {
            for host in RICHARD {
                repoint(builder, tables, Dog::Richard, host)?;
            }
        }
        Ok(())
    }

    /// A copy of `host` for `dog` alone, in its own coat when `painted`, and
    /// out all day once the dogs roam.
    fn copy(
        &self,
        builder: &mut ModBuilder,
        tables: &mut Tables,
        dog: Dog,
        host: &ActorName,
        painted: bool,
    ) -> Result<()> {
        let name = dog.copy();
        let template = builder.pack(host)?;
        let mut files = match painted {
            true => Vec::from(shown(&template, &name, dog)?),
            false => vec![CopyFile {
                path: actor_path(&name),
                doc: BymlDoc::parse(bytes(&template, &actor_path(host))?)?,
                like: String::new(),
            }],
        };
        let own = files.first_mut().context("no ActorParam")?;
        // It names a part the stray's leaves to its parent: sized like the
        // one that names them all.
        own.like = actor_path(actor::ANIMAL_DOG_BASE);
        if self.roam {
            own.doc.root = place::out_all_day(&own.doc.root)?;
        }
        if self.finds && dog.stray().is_some() {
            let greets = greet::greets(&template, dog, own)?;
            files.extend(greets);
        }
        write_clone(builder, &template, &name, files)?;
        tables.copy(&name, host)?;
        tables.name_itself(&name)?;
        match painted {
            true => row(tables, &name, dog),
            false => Ok(()),
        }
    }
}

/// The model of `dog`'s own. The game's names the white coat, and an
/// animation swaps in the brown.
fn model(builder: &mut ModBuilder, dog: Dog) -> Result<()> {
    let game = flow::ANIMAL_DOG;
    let path = model_file(game, game);
    let was = builder.read(&path)?;
    let (from, to) = (
        format!("{game}.{game}"),
        format!("{}.{game}", dog.project()),
    );
    let mut model = rename_whole(&was, &from, &to)?;
    if dog
        .stray()
        .is_some_and(|s| s.actor == actor::ANIMAL_DOG_BROWN)
    {
        model = dog_coat::brown(&model)?;
    }
    builder.add(&dog.model(), &model, &path)
}

/// `host`'s ActorParam and ModelInfo as `name`'s own, showing `dog`'s model
/// with no animation to swap its coat.
fn shown(host: &ActorPack, name: &str, dog: Dog) -> Result<[CopyFile; 2]> {
    let [actor, mut info] = pointed_at(host, name, &dog.project(), flow::ANIMAL_DOG)?;
    let none = Byml::Array(Vec::new());
    (info.doc.root.as_mut_map()?).insert(field::MODEL_VARIATION_ANIMS.get().into(), none);
    Ok([actor, info])
}

/// `dog`'s row names its own model, and no animation.
fn row(tables: &mut Tables, name: &str, dog: Dog) -> Result<()> {
    tables.point_at(name, &dog.project(), flow::ANIMAL_DOG)?;
    tables.edit(name, |actor, game| {
        actor.remove(field::MODEL_VARIATION_FMAB_NAME.get());
        actor.remove(field::MODEL_VARIATION_FMAB_FRAME.get());
        game.remove(field::MODEL_VARIATION_ANIMS.get());
    })
}

/// Richard's actor `host` shows his own model. His quest's flows call him by
/// name, so he keeps his actors. Their ModelInfo is every dog's, which the
/// game loads once, so each gets a file of its own.
fn repoint(
    builder: &mut ModBuilder,
    tables: &mut Tables,
    dog: Dog,
    host: &ActorName,
) -> Result<()> {
    let pack = builder.pack(host)?;
    let [own, info] = shown(&pack, host, dog)?;
    let was = raw(&pack, &own.path).with_context(|| own.path.clone())?;
    let size = info.doc.to_binary().len();
    let like = bytes(&pack, &info.like)?.len();
    builder.add_scaled_entry(&info.path, &info.like, like, size)?;
    let pack = clone_pack(&pack, host, [info])?;
    rewrite(builder, &pack, [(own.path, was, own.doc.to_binary())])?;
    row(tables, host, dog)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::Fields;

    use super::*;
    use crate::actors::{path_of, resolved, shown_model};

    #[test]
    fn each_dog_shows_its_own_model_and_is_the_same_dog_otherwise() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-dogs");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let mut tags = Tags::load(&romfs).unwrap();
        let dogs = seeded(Dog::ALL, settings::Dogs::Vanilla);
        dogs.write(&mut builder, &mut tables, &mut tags).unwrap();
        for &dog in Dog::ALL {
            let pairs: Vec<(String, &ActorName)> = match dog.stray() {
                Some(stray) => vec![(dog.copy(), stray.actor)],
                None => RICHARD.iter().map(|a| (a.to_string(), *a)).collect(),
            };
            for (name, host) in pairs {
                let own = builder.pack(&name).unwrap();
                let model = (dog.project(), flow::ANIMAL_DOG.to_string());
                assert_eq!(shown_model(&own).unwrap(), Some(model), "{name}");
                let info = path_of(&own, crate::actors::MODEL).unwrap();
                let info = resolved(&own, &info).unwrap();
                let anims = &info[field::MODEL_VARIATION_ANIMS.get()];
                assert!(anims.as_array().unwrap().is_empty(), "{name}");
                // Every file of the dog it copies is there, unchanged but for
                // Richard's ActorParam.
                let was = ActorPack::load(&romfs, host).unwrap();
                let files: BTreeSet<_> = own.files().into_iter().collect();
                for file in was.files() {
                    assert!(files.contains(&file), "{name} has no {file}");
                    let same = own.raw(&file) == was.raw(&file);
                    assert_eq!(same, file != actor_path(&name), "{name}: {file}");
                }
            }
        }
    }

    #[test]
    fn richards_owner_knows_every_copy() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::new(&romfs);
        let dogs = seeded(Dog::ALL, settings::Dogs::Vanilla);
        dogs.flows(&mut rewrites).unwrap();
        for name in [
            flow::SUB_EVENT_FIND_RICHARD,
            actor::NPC_HYLIA_052_CHILD.flow(),
        ] {
            let flow = rewrites.flow(name).unwrap();
            let undeclared = flows::undeclared(&flow);
            let copies = Dog::ALL.iter().filter(|d| d.stray().is_some());
            for copy in copies.map(|dog| dog.copy()) {
                assert!(flow.actors.iter().any(|a| a.name == copy), "{name} {copy}");
                assert!(!undeclared.iter().any(|u| u.contains(&copy)), "{copy}");
            }
        }
    }

    /// The dogs with a coat picked for each of `painted`, placed by `at`.
    fn seeded(painted: &[Dog], at: settings::Dogs) -> Dogs {
        let new_game = NewGame {
            dogs: at,
            ..NewGame::default()
        };
        Dogs::of(painted.to_vec(), &new_game)
    }

    /// Every stray the seed put outside the Market's streets, and none that
    /// stays in them or that the game keeps where it has them.
    #[test]
    fn only_the_dogs_moved_out_of_the_market_are_kept_out() {
        for at in [settings::Dogs::Vanilla, settings::Dogs::Market] {
            assert!(seeded(&[], at).out_of_market().is_empty(), "{at:?}");
        }
        let dogs = seeded(&[], settings::Dogs::Anywhere);
        let out = dogs.out_of_market();
        let in_market = (dogs.spots.iter())
            .filter(|(_, spot)| {
                spot.stands
                    .iter()
                    .any(|s| zootr_logic::dog_spots::place(s).is_ok_and(|(m, _)| m == *map::MARKET_CHILD))
            })
            .map(|(dog, _)| *dog)
            .collect::<Vec<_>>();
        assert!(!out.is_empty() && !in_market.is_empty());
        assert_eq!(out.len() + in_market.len(), Dog::ALL.len() - 1);
        assert!(out.iter().all(|d| !in_market.contains(d)));
    }

    #[test]
    fn only_the_dogs_asked_for_move_to_a_copy() {
        let vanilla = settings::Dogs::Vanilla;
        assert!(seeded(&[Dog::Richard], vanilla).fields().is_empty());
        let placed = seeded(&[Dog::Noodle, Dog::Richard], vanilla).fields();
        let spot = Dog::Noodle.stray().unwrap().placed.hash();
        assert_eq!(placed, [format!("{spot}.{GYAML}={}", Dog::Noodle.copy())]);
        // Each greets by itself once the save keeps which are found.
        for at in [settings::Dogs::Market, settings::Dogs::Anywhere] {
            assert_eq!(seeded(&[], at).fields().len(), Dog::ALL.len() - 1);
        }
        let hunt = NewGame {
            dog_hunt: true,
            ..NewGame::default()
        };
        let hunted = Dogs::of(vec![], &hunt);
        assert_eq!(hunted.fields().len(), Dog::ALL.len() - 1);
        assert_eq!(hunted.flags().len(), Dog::ALL.len());
        assert!(seeded(Dog::ALL, vanilla).flags().is_empty());
    }

    #[test]
    fn a_dog_moved_anywhere_is_out_all_day_in_its_own_coat() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-dogs-out");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let mut tags = Tags::load(&romfs).unwrap();
        let dogs = seeded(&[Dog::Noodle, Dog::Richard], settings::Dogs::Anywhere);
        dogs.write(&mut builder, &mut tables, &mut tags).unwrap();
        for &dog in Dog::ALL {
            let own = builder.pack(&dog.copy()).unwrap();
            let host = dog.stray().map_or(RICHARD[0], |s| s.actor);
            let was = ActorPack::load(&romfs, host).unwrap();
            let painted = [Dog::Noodle, Dog::Richard].contains(&dog);
            let same = shown_model(&own).unwrap() == shown_model(&was).unwrap();
            assert_eq!(same, !painted, "{dog}");
            let hours = path_of(&own, field::AI_SCHEDULE_REF).unwrap();
            assert_ne!(hours, path_of(&was, field::AI_SCHEDULE_REF).unwrap());
            let hours = BymlDoc::parse(&builder.read(&hours).unwrap()).unwrap();
            let list = hours.root.look(field::DEFAULT_SCHEDULE.get()).unwrap();
            let list = list.look(field::ACTION_SCHEDULE.get()).unwrap();
            let [wanders] = list.as_array().unwrap() else {
                panic!("{dog} has hours besides the one");
            };
            assert_eq!(wanders.look(field::START_TIME.get()), Some(&Byml::I32(0)));
        }
    }
}
