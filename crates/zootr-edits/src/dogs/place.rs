//! Each moved dog at its spot. A dog wanders along a closed path, by its
//! actor's schedule, and stands still past greeting with either missing
//! (played 2026-12-28).

use std::f32::consts::SQRT_2;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, BymlDoc, Fields, murmur3};
use ounce_romfs::ModBuilder;
use zootr_ids::dogs::{Dog, RICHARDS_PLACES, Stand};
use zootr_logic::dog_spots;

use super::{Dogs, richard};
use crate::actors::{component_path, with_ref};
use crate::checks::{self, GYAML, ROTATE, TRANSLATE};
use crate::known::{actor, field, flow, map};
use crate::{known, placed, world};

/// The schedule of every dog out all day.
fn schedule() -> String {
    let name = format!("{}_Rando", flow::ANIMAL_DOG);
    component_path(field::AI_SCHEDULE_PARAM, &name)
}

/// `param`, a dog's ActorParam, keeping [`all_day`]'s hours.
pub(super) fn out_all_day(param: &Byml) -> Result<Byml> {
    let own = with_ref(param.as_map()?, field::AI_SCHEDULE_REF, &schedule())?;
    Ok(Byml::Map(own))
}

/// A stray's schedule, wandering from midnight to midnight where the game's
/// comes out at 21:00 and runs home at 5:00.
pub(super) fn all_day(builder: &mut ModBuilder) -> Result<()> {
    let like = component_path(field::AI_SCHEDULE_PARAM, actor::ANIMAL_DOG_BROWN);
    let mut hours = BymlDoc::parse(&builder.read(&like)?)?;
    let list = (hours.root.as_mut_map()?)
        .get_mut(field::DEFAULT_SCHEDULE.get())
        .context("no hours")?
        .as_mut_map()?
        .get_mut(field::ACTION_SCHEDULE.get())
        .context("nothing to do")?
        .as_mut_array()?;
    let wanders = Byml::U32(murmur3(field::WANDER1));
    list.retain(|a| a.look(field::ACTION_TYPE.get()) == Some(&wanders));
    let [wander] = &mut list[..] else {
        bail!("{} hours to wander, not one", list.len());
    };
    let wander = wander.as_mut_map()?;
    wander.insert(field::START_TIME.get().into(), Byml::I32(0));
    let always = Byml::U32(murmur3(field::ALWAYS));
    wander.insert(field::ACTION_TIME_DIVISION.get().into(), always);
    builder.add(&schedule(), &hours.to_binary(), &like)
}

impl Dogs {
    /// Put each moved dog in `root`, the Banc file `rel`'s doc, where one of
    /// its spots is. In the Market, a stray is the game's own, which the
    /// map's logic makes and his owner's talk asks about. Whether it changed.
    pub fn place(&self, rel: &str, root: &mut Byml) -> Result<bool> {
        if !placed::is_static(rel) {
            return Ok(false);
        }
        let here = world::node_of(rel).0;
        let market = here == *map::MARKET_CHILD;
        if self.spots.is_empty() {
            let shares = self.hunt && market;
            return if shares { apart(root) } else { Ok(false) };
        }
        let mut changed = false;
        for (&dog, spot) in &self.spots {
            let on = |s: &&Stand| dog_spots::place(s).is_ok_and(|(m, _)| m == here);
            let stand = spot.stands.iter().find(on);
            // The dog's own in the Market, which it's led from.
            let own = match dog.stray() {
                Some(stray) => vec![stray.placed.hash()],
                None if self.roam => vec![],
                None => RICHARDS_PLACES.map(|p| p.hash()).to_vec(),
            };
            match stand {
                _ if !self.roam && !market => continue,
                Some(stand) if market && !own.is_empty() => {
                    let path = path(root, dog, stand, spot.loops)?;
                    each(root, &own, |a| {
                        let a = a.as_mut_map()?;
                        a.insert(TRANSLATE.into(), checks::triple(stand.at));
                        a.insert(ROTATE.into(), checks::triple([0.0; 3]));
                        a.insert(field::RAILS.get().into(), follows(path));
                        Ok(())
                    })?;
                }
                Some(stand) => {
                    let path = path(root, dog, stand, spot.loops)?;
                    let name = match dog.stray() {
                        Some(stray) => stray.instance.get().into(),
                        None => dog.copy(),
                    };
                    let mut new = checks::placement(
                        &dog.copy(),
                        placed_as(dog),
                        checks::triple(stand.at),
                        checks::triple([0.0; 3]),
                        vec![
                            ("Name", Byml::from(name.as_str())),
                            (field::RAILS.get(), follows(path)),
                        ],
                    );
                    if dog == Dog::Richard {
                        checks::gate_eager(&mut new, richard::MISSING, false)?;
                    }
                    let list = checks::actor_list(root)?.context("no actors")?;
                    list.push(new);
                    // Its logic group names the one left in the Market: eager,
                    // since a lazy gate read false there hangs the load.
                    if market {
                        gone(root, &own)?;
                    }
                }
                None if market => gone(root, &own)?,
                None => continue,
            }
            changed = true;
        }
        Ok(changed)
    }
}

/// Each place the game has Richard in shares its path with the stray that
/// gives way to him. A dog sets off from its path's first point wherever
/// it's placed, so with both out they'd walk as one dog. The stray gets the
/// path as its own, from halfway round.
fn apart(root: &mut Byml) -> Result<bool> {
    let walked = |root: &Byml, hash: u64| -> Result<u64> {
        let all = checks::actors(root)?;
        let dog = all.iter().find(|a| checks::hash_of(a) == Some(hash));
        let rails = dog.and_then(|d| d.look(field::RAILS.get()));
        let first = rails.context("a dog with no path")?.as_array()?.first();
        let to = first.and_then(|r| r.look("Dst"));
        Ok(to.context("a dog with no path")?.as_int()?)
    };
    let his = (RICHARDS_PLACES.iter())
        .map(|p| walked(root, p.hash()))
        .collect::<Result<Vec<_>>>()?;
    let mut moved = 0;
    for dog in Dog::ALL {
        let Some(stray) = dog.stray() else { continue };
        let stray = stray.placed.hash();
        let shared = walked(root, stray)?;
        if !his.contains(&shared) {
            continue;
        }
        let name = format!("Rando_DogPath_{dog}");
        let paths = checks::list_mut(root, field::RAILS)?;
        let path = paths.iter().find(|p| checks::hash_of(p) == Some(shared));
        let mut path = path.context("no such path")?.clone();
        let hash = known::hash(&name);
        let fields = path.as_mut_map()?;
        fields.insert("Hash".into(), Byml::U64(hash));
        let points = fields.get_mut(field::POINTS.get()).context("no points")?;
        let points = points.as_mut_array()?;
        let half = points.len() / 2;
        points.rotate_left(half);
        for (i, point) in points.iter_mut().enumerate() {
            let own = Byml::U64(known::hash(&format!("{name}_{i}")));
            point.as_mut_map()?.insert("Hash".into(), own);
        }
        paths.push(path);
        each(root, &[stray], |a| {
            a.as_mut_map()?
                .insert(field::RAILS.get().into(), follows(hash));
            Ok(())
        })?;
        moved += 1;
    }
    ensure!(
        moved == his.len(),
        "{moved} strays share a path with Richard"
    );
    Ok(true)
}

/// Runs `edit` on each placement of `hashes`, all of which `root` has.
fn each(root: &mut Byml, hashes: &[u64], edit: impl Fn(&mut Byml) -> Result<()>) -> Result<()> {
    let mut found = 0;
    for placed in checks::actors_mut(root)? {
        if checks::hash_of(placed).is_some_and(|h| hashes.contains(&h)) {
            edit(placed)?;
            found += 1;
        }
    }
    ensure!(found == hashes.len(), "{found} of the dogs {hashes:?}");
    Ok(())
}

/// Takes `hashes` out of `root`. A logic group names them, so they stay
/// placed, and their gate is eager: a lazy one read false hangs the load.
fn gone(root: &mut Byml, hashes: &[u64]) -> Result<()> {
    each(root, hashes, |a| {
        checks::gate_eager(a, checks::NEVER, false)
    })
}

/// Adds `dog`'s path to `root`: a closed loop round `stand`, as wide as
/// `reach`. Returns its hash.
fn path(root: &mut Byml, dog: Dog, stand: &Stand, reach: f32) -> Result<u64> {
    let name = format!("Rando_DogPath_{dog}");
    let guide = Byml::from(field::GUIDE.get());
    let side = Byml::Float(reach * SQRT_2);
    let [x, y, z] = stand.at;
    let corners = [(reach, 0.0), (0.0, reach), (-reach, 0.0), (0.0, -reach)];
    let points = corners.iter().enumerate().map(|(i, (dx, dz))| {
        Byml::from_iter([
            (GYAML, guide.clone()),
            ("Hash", Byml::U64(known::hash(&format!("{name}_{i}")))),
            (field::NEXT_DISTANCE.get(), side.clone()),
            (field::PREV_DISTANCE.get(), side.clone()),
            (TRANSLATE, checks::triple([x + dx, y, z + dz])),
        ])
    });
    let hash = known::hash(&name);
    let path = Byml::from_iter([
        (GYAML, guide.clone()),
        ("Hash", Byml::U64(hash)),
        (field::IS_CLOSED.get(), Byml::Bool(true)),
        ("Name", guide.clone()),
        (field::POINTS.get(), Byml::Array(points.collect())),
    ]);
    checks::list_mut(root, field::RAILS)?.push(path);
    Ok(hash)
}

/// The hash `dog` is placed under away from the Market's own.
pub(super) fn placed_as(dog: Dog) -> u64 {
    known::hash(&format!("Rando_Dog_{dog}"))
}

/// A placement's `Rails`, walking `path` alone.
fn follows(path: u64) -> Byml {
    let reference = Byml::from(field::REFERENCE.get());
    Byml::Array(vec![Byml::from_iter([
        ("Dst", Byml::U64(path)),
        (GYAML, reference.clone()),
        ("Name", reference),
    ])])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::settings::{self, NewGame, Setting, Words};

    /// Every dog's place in the game's map files with the dogs `dogs`, and
    /// the files' docs.
    fn put(dogs: settings::Dogs, seed: u64) -> Option<(Dogs, Vec<(String, Byml)>)> {
        let romfs = crate::game::dev_dump()?;
        let new_game = NewGame {
            dogs,
            seed,
            on: Words::of([Setting::DogsInDungeons]),
            ..NewGame::default()
        };
        let dogs = Dogs::of(vec![], &new_game);
        let on: BTreeSet<_> = (dogs.spots.values().flat_map(|s| &s.stands))
            .map(|s| dog_spots::place(s).unwrap().0)
            .chain([*map::MARKET_CHILD])
            .collect();
        let mut docs = vec![];
        for rel in on.iter().flat_map(|m| placed::files_of(&romfs, m).unwrap()) {
            let mut root = BymlDoc::parse(&romfs.read(&rel).unwrap()).unwrap().root;
            if dogs.place(&rel, &mut root).unwrap() {
                docs.push((rel, root));
            }
        }
        Some((dogs, docs))
    }

    fn at(root: &Byml, hash: u64) -> &Byml {
        let all = checks::actors(root).unwrap();
        all.iter()
            .find(|a| checks::hash_of(a) == Some(hash))
            .unwrap()
    }

    /// The path `dog` walks is in `root`, closed, round where it stands.
    fn walks(root: &Byml, dog: &Byml) {
        let dst = |r: &Byml| r.look("Dst").unwrap().as_int::<u64>().unwrap();
        let on = dog.look(field::RAILS.get()).unwrap().as_array().unwrap();
        assert_eq!(on.len(), 1);
        let paths = root.look(field::RAILS.get()).unwrap().as_array().unwrap();
        let hash = |p: &Byml| p.look("Hash").unwrap().as_int::<u64>().unwrap();
        let path = paths.iter().find(|p| hash(p) == dst(&on[0])).unwrap();
        assert_eq!(path.look(field::IS_CLOSED.get()), Some(&Byml::Bool(true)));
        let points = path.look(field::POINTS.get()).unwrap();
        assert_eq!(points.as_array().unwrap().len(), 4);
    }

    #[test]
    fn within_the_market_the_games_own_dogs_move() {
        let Some((dogs, docs)) = put(settings::Dogs::Market, 3) else {
            return;
        };
        let [(_, root)] = &docs[..] else {
            panic!("{} files changed", docs.len());
        };
        for (dog, spot) in &dogs.spots {
            let own = match dog.stray() {
                Some(stray) => vec![stray.placed.hash()],
                None => RICHARDS_PLACES.map(|p| p.hash()).to_vec(),
            };
            let child = |s: &&Stand| dog_spots::place(s).unwrap().0 == *map::MARKET_CHILD;
            let stand = spot.stands.iter().find(child).unwrap();
            for hash in own {
                let placed = at(root, hash);
                let to = checks::triple(stand.at);
                assert_eq!(placed.look(TRANSLATE), Some(&to), "{dog}");
                assert!(placed.look(checks::PRESENCE).is_none(), "{dog}");
                walks(root, placed);
            }
        }
    }

    #[test]
    fn anywhere_each_dog_stands_on_every_map_of_its_spot() {
        let Some((dogs, docs)) = put(settings::Dogs::Anywhere, 5) else {
            return;
        };
        assert_eq!(dogs.copies().count(), Dog::ALL.len());
        for (&dog, spot) in &dogs.spots {
            let hash = placed_as(dog);
            for stand in &spot.stands {
                let here = dog_spots::place(stand).unwrap().0;
                let files = docs.iter().filter(|(rel, _)| world::node_of(rel).0 == here);
                let mut stood = 0;
                for (_, root) in files {
                    let own = dog.stray().filter(|_| here == *map::MARKET_CHILD);
                    let placed = at(root, own.map_or(hash, |s| s.placed.hash()));
                    assert_eq!(placed.look(TRANSLATE), Some(&checks::triple(stand.at)));
                    let waits = placed.look(checks::PRESENCE).is_some();
                    assert_eq!(waits, dog == Dog::Richard, "{dog}");
                    walks(root, placed);
                    stood += 1;
                }
                assert!(stood > 0, "{dog} on {}", stand.map);
            }
        }
        // The Market keeps none that moved out.
        let market = |(rel, _): &&(String, Byml)| world::node_of(rel).0 == *map::MARKET_CHILD;
        let (_, root) = docs.iter().find(market).unwrap();
        for (dog, stray) in dogs.strays() {
            let stands = &dogs.spots[&dog].stands;
            let stays = stands
                .iter()
                .any(|s| dog_spots::place(s).unwrap().0 == *map::MARKET_CHILD);
            let placed = at(root, stray.placed.hash());
            assert_eq!(placed.look(checks::PRESENCE).is_none(), stays, "{dog}");
        }
    }

    /// The first point of the path `hash` walks, where it sets off from.
    fn sets_off(root: &Byml, hash: u64) -> Byml {
        let on = at(root, hash).look(field::RAILS.get()).unwrap();
        let to = on.as_array().unwrap()[0].look("Dst").unwrap();
        let paths = root.look(field::RAILS.get()).unwrap().as_array().unwrap();
        let path = paths.iter().find(|p| p.look("Hash") == Some(to)).unwrap();
        let points = path.look(field::POINTS.get()).unwrap();
        points.as_array().unwrap()[0]
            .look(TRANSLATE)
            .unwrap()
            .clone()
    }

    #[test]
    fn in_a_hunt_no_stray_walks_in_richards_steps() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let hunt = NewGame {
            dog_hunt: true,
            ..NewGame::default()
        };
        let dogs = Dogs::of(vec![], &hunt);
        let mut moved = 0;
        for rel in placed::files_of(&romfs, map::MARKET_CHILD).unwrap() {
            let mut root = BymlDoc::parse(&romfs.read(&rel).unwrap()).unwrap().root;
            let was = root.clone();
            if !dogs.place(&rel, &mut root).unwrap() {
                continue;
            }
            let strays: Vec<u64> = (Dog::ALL.iter())
                .filter_map(|d| Some(d.stray()?.placed.hash()))
                .collect();
            for his in RICHARDS_PLACES.map(|p| p.hash()) {
                let start = sets_off(&root, his);
                assert_eq!(start, sets_off(&was, his));
                let with = |root: &Byml| {
                    strays
                        .iter()
                        .filter(|&&s| sets_off(root, s) == start)
                        .count()
                };
                assert_eq!((with(&was), with(&root)), (1, 0));
            }
            for (his, dog) in RICHARDS_PLACES.iter().zip(richard::LEFT_OUT) {
                let its = dog.stray().unwrap().placed.hash();
                assert_eq!(sets_off(&was, its), sets_off(&was, his.hash()), "{dog}");
            }
            moved += 1;
        }
        assert_eq!(moved, 1);
    }

    #[test]
    fn vanilla_dogs_change_no_map() {
        if let Some((_, docs)) = put(settings::Dogs::Vanilla, 5) {
            assert!(docs.is_empty());
        }
    }
}
