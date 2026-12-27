//! The feather Link wears, in a seed that shuffles jumping: each stage gets
//! an actor that puts one on his cap, at each age, on the bones that moved
//! his body's own, and that one comes off. The hook wears it (`zootr_hook`'s
//! `feather`).

use anyhow::Result;
use ounce_formats::{Byml, hide_shape, redraw, rename, shape_names, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};
use zootr_hook::{Feather, saved};

use super::look::{ADULT_CAP, CAP_MATERIAL, CHILD_CAP};
use super::{kaepora, rocs};
use crate::actors::{Tables, write_clone};
use crate::copies::pointed_at;
use crate::known::{ActorName, actor, item};
use crate::paint::{ALBEDO, NORMAL, flat};
use crate::paths::model_file;
use crate::textures::{marked_kind, path};

/// Link's two bodies: whether it's the child's, whose, and the shape of
/// the feather on its cap.
const BODIES: [(bool, &ActorName, &str); 2] = [
    (true, actor::PLAYER_CHILD, CHILD_CAP),
    (false, actor::PLAYER_ADULT, ADULT_CAP),
];
/// The mark on Roc's Feather's copies of the cap feather's textures.
const MARK: u8 = b'F';

/// Writes the four actors that wear a feather, with their rows in `tables`.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let roc = rocs::sheet(&kaepora(romfs)?)?;
    for (child, link, shape) in BODIES {
        let body = model_file(link, link);
        let mut only = builder.read(&body)?;
        for other in shape_names(&only).iter().filter(|s| *s != shape) {
            hide_shape(&mut only, other)?;
        }
        let mut rocs = roc.on_cap(&only, shape)?;
        // Its roughness is one value all over, so it stays.
        for kind in [ALBEDO, NORMAL] {
            let name = format!("{CAP_MATERIAL}_{link}_{kind}");
            let copy = marked_kind(&name, MARK)?;
            rocs = rename(&rocs, &name, &copy)?;
            let data = rename(&builder.read(&path(&name))?, &name, &copy)?;
            let top = top_level(&data)?;
            let texels = match kind {
                ALBEDO => rocs::albedo(&kaepora(romfs)?, top.width, top.height),
                // Its UVs aren't the cap feather's.
                _ => flat(kind, &top.rgba).repeat(top.width * top.height),
            };
            let drawn = redraw(&data, &texels, |_, _| false)?;
            builder.add(&path(&copy), &drawn, &path(&name))?;
        }
        for (stage, model) in [(Feather::Kokiris, only), (Feather::Rocs, rocs)] {
            let name = stage.on_cap(child).get().to_str()?;
            builder.add(&model_file(name, link), &model, &body)?;
            let template = ActorPack::load(romfs, item::ARMOR_MASK_BASE)?;
            let files = pointed_at(&template, name, name, link)?;
            write_clone(builder, &template, name, files)?;
            tables.copy(name, item::ARMOR_MASK_BASE)?;
            tables.name_itself(name)?;
            tables.point_at(name, name, link)?;
            // The mask's heaps hold no model as big as Link's.
            tables.add_heaps(name, item::ARMOR_ADULT_GORON)?;
        }
    }
    Ok(())
}

/// Takes the feather off Link's bodies and the Zora Tunic, once the mods are
/// laid: a file the seed changed before would win over theirs. A mod's model
/// with no such shape stays as it is.
pub fn bare(builder: &mut ModBuilder) -> Result<()> {
    let zora = model_file(item::ARMOR_ADULT_ZORA, item::ARMOR_ADULT_ZORA);
    let bodies = BODIES.map(|(_, link, shape)| (model_file(link, link), shape));
    for (path, feather) in bodies.into_iter().chain([(zora, ADULT_CAP)]) {
        let mut model = builder.read(&path)?;
        if shape_names(&model).iter().any(|s| s == feather) {
            hide_shape(&mut model, feather)?;
            builder.write(&path, &model)?;
        }
    }
    Ok(())
}

/// The value the save keeps the worn one in.
pub fn game_data(root: &mut Byml) -> Result<()> {
    crate::gamedata::add_ints(root, &[saved::FEATHER_WORN.name().into()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::triangles;

    /// How many triangles `shape` of the model `data` draws at its finest.
    fn drawn(data: &[u8], shape: &str) -> usize {
        triangles(data, shape).unwrap().len() / 3
    }

    #[test]
    fn the_cap_s_feather_moves_to_actors_of_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-worn-feather");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables).unwrap();
        bare(&mut builder).unwrap();
        let zora = model_file(item::ARMOR_ADULT_ZORA, item::ARMOR_ADULT_ZORA);
        assert_eq!(drawn(&builder.read(&zora).unwrap(), ADULT_CAP), 0);
        for (child, link, shape) in BODIES {
            let body = builder.read(&model_file(link, link)).unwrap();
            assert_eq!(drawn(&body, shape), 0, "{link}");
            for stage in Feather::ALL {
                let name = stage.on_cap(child).get().to_str().unwrap();
                let worn = builder.read(&model_file(name, link)).unwrap();
                for other in shape_names(&worn) {
                    let shown = drawn(&worn, &other) > 0;
                    assert_eq!(shown, other == shape, "{name}: {other}");
                }
                assert!(crate::actors::row(&tables.actor, name).is_ok());
            }
        }
    }

    #[test]
    fn a_mod_s_link_loses_only_his_feather() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-worn-feather-mod");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let (_, link, feather) = BODIES[1];
        let body = model_file(link, link);
        let mut theirs = builder.read(&body).unwrap();
        let changed = shape_names(&theirs).into_iter().find(|s| s != feather);
        let changed = changed.unwrap();
        hide_shape(&mut theirs, &changed).unwrap();
        builder.write(&body, &theirs).unwrap();
        // And one whose shapes have other names.
        let zora = model_file(item::ARMOR_ADULT_ZORA, item::ARMOR_ADULT_ZORA);
        let other = builder.read(&model_file(actor::PLAYER_CHILD, actor::PLAYER_CHILD));
        let other = other.unwrap();
        builder.write(&zora, &other).unwrap();
        bare(&mut builder).unwrap();
        let laid = builder.read(&body).unwrap();
        assert_eq!((drawn(&laid, &changed), drawn(&laid, feather)), (0, 0));
        assert_eq!(builder.read(&zora).unwrap(), other);
    }
}
