//! A silver rupee is brought back by a hook and the Boomerang, in any
//! randomizer. The game's takes a touch already, but nothing in it can be
//! hit or held. It borrows its twin's body and hold, and its graph takes it
//! once it's caught ([`graph::fetched`]).

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file, pack_path, work};
use roead::sarc::{Sarc, SarcWriter};

use super::{graph, graph_path};
use crate::actors::{PHYSICS, bytes, controller_set, doc, path_of, reference, renamed, resolved};
use crate::known::{ActorName, GLOBAL_AI, Name, actor, field};
use crate::standins::touch::{BODY_FILES, TOUCHED, borrow, lend_take, param};
use crate::standins::{SHAPE_FILE, SHAPE_NAME};

/// The rupee in the rooms.
const RUPEE: &ActorName = actor::OBJ_RUPEE_TOKEN_SILVER;
/// How the shape of what a hook hits starts its name.
const TARGET: &str = "Tgt_";

/// The silver rupee's twin, a drop with the same mind. No room has one.
const TWIN: &ActorName = actor::OBJ_RUPEE_SILVER;

/// What else [`TWIN`] has that [`RUPEE`] lacks, and the folder its file is
/// in.
const HOLD: [(&Name, &[&str]); 4] = [
    (field::MODEL_BIND_REF, &["Component/ModelBindParam/"]),
    (field::REACTION_REF, &["Component/Reaction/"]),
    (
        field::PERCEPTION_RECEIVER_REF,
        &["Component/PerceptionReceiverParam/"],
    ),
    (
        field::PERIMETER_ANALYSER_REF,
        &["Component/PerimeterAnalyserParam/"],
    ),
];

/// The named shapes of controller set `set`.
fn shapes(set: &BymlMap) -> Result<&[Byml]> {
    let shapes = set.get(field::SHAPE_NAME_PATH_ARY.get());
    Ok(shapes.context("no shapes")?.as_array()?)
}

/// A named shape's name and its file.
fn named(shape: &Byml) -> Result<(String, String)> {
    let shape = shape.as_map()?;
    let text = |key: &str| anyhow::Ok(shape.get(key).context("half a shape")?.as_string()?);
    let file = pack_path(text(SHAPE_FILE.get())?);
    Ok((text(SHAPE_NAME)?.to_string(), file))
}

/// Lend `refs` the body of `twin`, in `pack`'s own shape: it floats higher
/// over its spot. What changes is in new files: a shuffled rupee's hidden
/// markers name the game's, and no hook may hit them.
fn body(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    twin: &ActorPack,
    writer: &mut SarcWriter,
    refs: &mut BymlMap,
) -> Result<()> {
    borrow(writer, refs, twin, PHYSICS, BODY_FILES)?;
    let own_set = resolved(pack, &controller_set(pack)?)?;
    let [own] = shapes(&own_set)? else {
        bail!("{} hasn't exactly one shape", pack.name);
    };
    let (met, own) = named(own)?;

    let mut add = |from: &ActorPack, at: &str, edit: &dyn Fn(&mut BymlMap) -> Result<()>| {
        let old = bytes(from, at)?;
        let like = BymlDoc::parse(old)?;
        let mut map = like.root.as_map()?.clone();
        edit(&mut map)?;
        let new = doc(map, &like).to_binary();
        let path = renamed(at, &format!("{}_Fetched", pack.name));
        builder.add_scaled_entry(&path, at, old.len(), new.len())?;
        writer.add_file(path.clone(), new);
        anyhow::Ok(path)
    };
    // What only Link meets is made of air, which a hook goes through.
    let at = controller_set(twin)?;
    let theirs = resolved(twin, &at)?;
    let solid = (shapes(&theirs)?.iter().map(named))
        .find(|shape| shape.as_ref().is_ok_and(|(name, _)| *name == met))
        .context("the twin meets Link with another shape")??;
    let solid = resolved(twin, &solid.1)?;
    let solid = capsules(&solid)?.first().context("no capsule")?.as_map()?;
    let solid = (solid.get(field::MATERIAL_PRESETS.get())).context("a capsule of nothing")?;
    let target = add(pack, &own, &|shape| {
        let capsules = shape.get_mut(field::CAPSULE.get()).context("no capsule")?;
        for capsule in capsules.as_mut_array()? {
            (capsule.as_mut_map()?).insert(field::MATERIAL_PRESETS.get().into(), solid.clone());
        }
        Ok(())
    })?;
    let set = add(twin, &at, &|set| {
        let mut all = shapes(set)?.to_vec();
        for shape in &mut all {
            let (name, _) = named(shape)?;
            let file = match name.starts_with(TARGET) {
                true => &target,
                false if name == met => &own,
                false => continue,
            };
            let file = Byml::String(work(file).into());
            (shape.as_mut_map()?).insert(SHAPE_FILE.get().into(), file);
        }
        set.insert(field::SHAPE_NAME_PATH_ARY.get().into(), Byml::Array(all));
        Ok(())
    })?;
    let physics = add(twin, &path_of(twin, PHYSICS)?, &|physics| {
        physics.insert(
            field::CONTROLLER_SET_PATH.get().into(),
            Byml::String(work(&set).into()),
        );
        Ok(())
    })?;
    refs.insert(PHYSICS.get().into(), reference(&physics));
    Ok(())
}

/// The capsules of `shape`.
fn capsules(shape: &BymlMap) -> Result<&[Byml]> {
    let capsules = shape.get(field::CAPSULE.get());
    Ok(capsules.context("no capsule")?.as_array()?)
}

/// Lend [`RUPEE`] its twin's body, and a hook's hold.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let pack = builder.pack(RUPEE)?;
    let twin = ActorPack::load(romfs, TWIN)?;
    let mut writer = pack.writer();
    let mut lent = BymlMap::default();
    body(builder, &pack, &twin, &mut writer, &mut lent)?;
    lend_take(romfs, TOUCHED, &pack, &mut writer, &mut lent)?;
    for (key, folders) in HOLD {
        borrow(&mut writer, &mut lent, &twin, key, folders)?;
    }
    param(builder, &pack, &mut writer, |refs| {
        refs.extend(lent);
        Ok(())
    })?;
    builder.write(&pack_file(RUPEE), &writer.to_binary())?;

    // Both run the one graph, and whichever pack loads first serves it.
    let global = romfs.read(GLOBAL_AI)?;
    let at = graph_path(&pack)?;
    let old = bytes(&pack, &at)?;
    let new = graph::fetched(&Sarc::new(&global)?, old)?;
    for name in [RUPEE, TWIN] {
        let pack = builder.pack(name)?;
        let mut edited = pack.writer().with_file(at.as_str(), new.clone());
        builder.write(&pack_file(name), &edited.to_binary())?;
    }
    builder.resize(&at, old.len(), new.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::raw;
    use crate::game::dev_dump;
    use crate::standins::touch::{fetched, unasked};

    #[test]
    fn a_hook_can_hit_and_hold_the_rupee_where_its_drawn() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-silver-hold");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        let silver = builder.pack(RUPEE).unwrap();
        assert_eq!(unasked(&silver).unwrap(), Some(true));
        assert!(fetched(&silver).unwrap());
        // Its twin's bodies, with what Link meets and what a hook hits both
        // as high as its own shape, where it's drawn.
        let vanilla = ActorPack::load(&romfs, RUPEE).unwrap();
        let own = resolved(&vanilla, &controller_set(&vanilla).unwrap()).unwrap();
        let height = |pack: &ActorPack, shape: &Byml| {
            let (_, file) = named(shape).unwrap();
            resolved(pack, &file).unwrap()[field::AUTO_CALC.get()].clone()
        };
        let [own] = shapes(&own).unwrap() else {
            panic!("{RUPEE} hasn't one shape");
        };
        let set = resolved(&silver, &controller_set(&silver).unwrap()).unwrap();
        let raised = |s: &&Byml| height(&silver, s) == height(&vanilla, own);
        let raised: Vec<_> = (shapes(&set).unwrap().iter().filter(raised))
            .map(|s| named(s).unwrap().0)
            .collect();
        assert_eq!(raised.len(), 2, "{raised:?}");
        assert!(raised.contains(&named(own).unwrap().0));
        assert!(raised.iter().any(|name| name.starts_with(TARGET)));
        // The game's own files stay, for the hidden markers that name them.
        for at in [
            controller_set(&vanilla).unwrap(),
            path_of(&vanilla, PHYSICS).unwrap(),
        ] {
            assert_eq!(raw(&silver, &at).unwrap(), raw(&vanilla, &at).unwrap());
        }
        let at = graph_path(&vanilla).unwrap();
        let graph = raw(&silver, &at).unwrap();
        assert_ne!(graph, raw(&vanilla, &at).unwrap());
        assert_eq!(graph, raw(&builder.pack(TWIN).unwrap(), &at).unwrap());
    }
}
