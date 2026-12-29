//! An actor of its own for each dog that has to differ from the others: the
//! game has two for the 11 strays, and all 12 dogs share one model.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, Flowchart, rename_whole};
use ounce_romfs::{ActorPack, ModBuilder};
use zootr_ids::dogs::{Dog, RICHARD, Stray};

use crate::actors::{CopyFile, Tables, actor_path, bytes, clone_pack, raw, rewrite, write_clone};
use crate::checks::GYAML;
use crate::copies::pointed_at;
use crate::flows::{self, Rewrites};
use crate::known::{ActorName, actor, field, flow};
use crate::paths::model_file;
use crate::rsdb::Tags;

/// Each stray of `dogs`, at its spot, as its own copy.
pub fn fields(dogs: &[Dog]) -> Vec<String> {
    let strays = dogs.iter().filter_map(|dog| Some((dog, dog.stray()?)));
    let field =
        |(dog, stray): (&Dog, Stray)| format!("{}.{GYAML}={}", stray.placed.hash(), dog.copy());
    strays.map(field).collect()
}

/// The flows of Richard's owner, which look up the stray Link brought by its
/// actor, name the copies.
pub fn flows(rewrites: &mut Rewrites, dogs: &[Dog]) -> Result<()> {
    if dogs.iter().all(|dog| dog.stray().is_none()) {
        return Ok(());
    }
    for name in [
        flow::SUB_EVENT_FIND_RICHARD,
        actor::NPC_HYLIA_052_CHILD.flow(),
    ] {
        rewrites.edit(name, |flow| name_copies(flow, dogs))?;
    }
    Ok(())
}

fn name_copies(flow: &mut Flowchart, dogs: &[Dog]) -> Result<()> {
    for dog in dogs {
        let Some(stray) = dog.stray() else { continue };
        let named = flows::recast_one(flow, stray.actor, stray.instance, &dog.copy())?;
        ensure!(named > 0, "{} never names {}", flow.name, stray.instance);
    }
    Ok(())
}

/// Gives each of `dogs` a model of its own that names one coat, for Colors to
/// paint, and an actor that shows it: a stray a copy, Richard his own two.
pub fn write(
    builder: &mut ModBuilder,
    tables: &mut Tables,
    tags: &mut Tags,
    dogs: &[Dog],
) -> Result<()> {
    for &dog in dogs {
        model(builder, dog)?;
        match dog.stray() {
            Some(stray) => {
                copy(builder, tables, dog, stray.actor)?;
                tags.copy(&dog.copy(), stray.actor)?;
            }
            None => {
                for host in RICHARD {
                    repoint(builder, tables, dog, host)?;
                }
            }
        }
    }
    Ok(())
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
        let coat = |n: u8| format!("Mt_Body_{game}_Alb.{n}");
        model = rename_whole(&model, &coat(0), &coat(1))?;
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

/// A copy of stray `host` for `dog` alone.
fn copy(builder: &mut ModBuilder, tables: &mut Tables, dog: Dog, host: &ActorName) -> Result<()> {
    let name = dog.copy();
    let template = builder.pack(host)?;
    let [mut own, info] = shown(&template, &name, dog)?;
    // It names a part the stray's leaves to its parent: sized like the one
    // that names them all.
    own.like = actor_path(actor::ANIMAL_DOG_BASE);
    write_clone(builder, &template, &name, [own, info])?;
    tables.copy(&name, host)?;
    tables.name_itself(&name)?;
    row(tables, &name, dog)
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
        write(&mut builder, &mut tables, &mut tags, Dog::ALL).unwrap();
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
        flows(&mut rewrites, Dog::ALL).unwrap();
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

    #[test]
    fn only_the_dogs_asked_for_move_to_a_copy() {
        assert!(fields(&[Dog::Richard]).is_empty());
        let placed = fields(&[Dog::Noodle, Dog::Richard]);
        let spot = Dog::Noodle.stray().unwrap().placed.hash();
        assert_eq!(placed, [format!("{spot}.{GYAML}={}", Dog::Noodle.copy())]);
    }
}
