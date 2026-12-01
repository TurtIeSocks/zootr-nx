//! A painted texture written into the build: in place, or as a copy
//! under a marked name that the models naming it are renamed to read.

use anyhow::{Context, Result, ensure};
use ounce_formats::{ModBuilder, redraw, rename, top_level};

use super::files::{Copy, Tex};
use super::{Job, paint, paint_jobs};

/// The textures in the file at `path`, each with its jobs: a file of one,
/// or the UI's atlas, whose textures are redrawn in turn and the file
/// written once (it's 64 MB).
pub(super) fn paint_file(
    builder: &mut ModBuilder,
    path: &str,
    textures: &[(&Tex, Vec<Job>)],
    checked: bool,
) -> Result<()> {
    if let [(texture, jobs)] = textures
        && texture.name.is_none()
    {
        return paint_texture(builder, texture, jobs, checked);
    }
    let mut data = builder.read(path)?;
    for (texture, jobs) in textures {
        let mut rgba = texture.texels(&data)?.rgba;
        paint_jobs(&mut rgba, jobs, checked)?;
        data = texture.redrawn(&data, &rgba)?;
    }
    builder.write(path, &data)
}

fn paint_texture(
    builder: &mut ModBuilder,
    texture: &Tex,
    jobs: &[Job],
    checked: bool,
) -> Result<()> {
    let paint = |data: &[u8], checked: bool| {
        let mut rgba = top_level(data)?.rgba;
        paint_jobs(&mut rgba, jobs, checked)?;
        redraw(data, &rgba, |_, _| false)
    };
    let drawn = paint(&builder.read(texture.path)?, checked)?;
    let copy = texture.copy.as_ref();
    let names = copy.map(|c| (c.mark, copies(texture.path, c).collect()));
    // A mod's own file under an alias isn't the game's, so it isn't checked.
    write_painted(builder, texture.path, &drawn, names, &|d| paint(d, false))?;
    if let Some(metal) = texture.metal {
        let matte = |data: &[u8]| {
            let mut rgba = top_level(data)?.rgba;
            paint::matte(&mut rgba);
            redraw(data, &rgba, |_, _| false)
        };
        let drawn = matte(&builder.read(metal)?)?;
        // A copied albedo's metal map is shared too, so it's copied with it.
        let names = copy.map(|c| (c.mark, vec![(name(metal), c.models)]));
        write_painted(builder, metal, &drawn, names, &matte)?;
    }
    Ok(())
}

/// A name a texture goes by, with the models that name it.
type Named<'a> = (&'a str, &'static [&'static str]);

/// A painted texture, written in place, or as a copy: each name its
/// models know it by (with its mark and the models) gets the copy under
/// its own marked name, renamed in those models. The file inside keeps
/// the copy's name: the texture table already serves one file under
/// another name. An alias a mod gave a file of its own (the game has
/// none) gets that file painted by `repaint` instead, or as it is when it
/// can't be.
fn write_painted(
    builder: &mut ModBuilder,
    path: &str,
    drawn: &[u8],
    copy: Option<(u8, Vec<Named>)>,
    repaint: &dyn Fn(&[u8]) -> Result<Vec<u8>>,
) -> Result<()> {
    let Some((mark, names)) = copy else {
        return builder.write(path, drawn);
    };
    let (name, to) = (name(path), marked(name(path), mark)?);
    let drawn = rename(drawn, name, &to)?;
    for (alias, models) in names {
        let alias_to = marked(alias, mark)?;
        let own = (alias != name)
            .then(|| builder.read(&path.replace(name, alias)).ok())
            .flatten();
        let drawn = match own {
            None => drawn.clone(),
            Some(own) => {
                let painted = repaint(&own).unwrap_or_else(|e| {
                    log::warn!("Colors left a mod's {alias} unpainted: {e:#}");
                    own.clone()
                });
                rename(&painted, alias, &alias_to).unwrap_or(painted)
            }
        };
        builder.add(&path.replace(name, &alias_to), &drawn, path)?;
        for model in models {
            let data = builder.read(model)?;
            builder.write(model, &rename(&data, alias, &alias_to)?)?;
        }
    }
    Ok(())
}

/// Each name a copied texture goes by, its own first, with the models
/// that name it.
pub(crate) fn copies<'a>(
    path: &'a str,
    copy: &'a Copy,
) -> impl Iterator<Item = (&'a str, &'static [&'static str])> {
    [(name(path), copy.models)]
        .into_iter()
        .chain(copy.aliases.iter().copied())
}

/// The texture at `path`, as its name.
pub(crate) fn name(path: &str) -> &str {
    let name = path.strip_prefix("Tex/").unwrap_or(path);
    name.strip_suffix(".bntx.zs").unwrap_or(name)
}

/// `name` with the letter before its `_Alb` (or a gradient's `_Gn0`, a
/// metal map's `_Mtl`) made `mark`: a copy's name, as long as the
/// texture's, as a rename needs.
pub(crate) fn marked(name: &str, mark: u8) -> Result<String> {
    let kind = name.rsplit_once('_').map(|(_, k)| k);
    ensure!(
        matches!(kind, Some("Alb" | "Gn0" | "Mtl")),
        "{name} isn't an albedo, a gradient or a metal map"
    );
    marked_kind(name, mark)
}

/// `name` with the letter before its last `_` (its kind: `_Rgh`, `_AO`)
/// made `mark`, as long as the texture's name, as a rename needs. Refuses
/// a mark that only changes that letter's case: a case-blind file system
/// (the Mac's) reads the copy as the game's own file.
pub(crate) fn marked_kind(name: &str, mark: u8) -> Result<String> {
    let under = name.rfind('_').context("no kind")?;
    let at = under.checked_sub(1).context("too short")?;
    ensure!(
        name.is_char_boundary(at),
        "{name}: not a letter before its kind"
    );
    ensure!(
        !name.as_bytes()[at].eq_ignore_ascii_case(&mark),
        "{name}: marking it {} changes only a letter's case",
        mark as char
    );
    Ok(format!("{}{}{}", &name[..at], mark as char, &name[under..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::{Colors, Picked, files, write};

    #[test]
    fn a_mark_that_only_changes_case_is_refused() {
        assert_eq!(marked_kind("Fake_Goron_AO", b'X').unwrap(), "Fake_GoroX_AO");
        // A case-blind file system reads Fake_GoroN_AO as the game's own file.
        assert!(marked_kind("Fake_Goron_AO", b'N').is_err());
    }

    #[test]
    fn a_copy_is_named_as_long_as_its_texture() {
        assert_eq!(marked("Fake_Tile_A_Alb", b'K').unwrap(), "Fake_Tile_K_Alb");
        assert_eq!(marked("Fake_Hair_A_Gn0", b'L').unwrap(), "Fake_Hair_L_Gn0");
        assert_eq!(marked("Fake_Tile_A_Mtl", b'S').unwrap(), "Fake_Tile_S_Mtl");
        assert!(marked("Fake_Tile_A_Nrm", b'K').is_err());
        assert_eq!(name("Tex/Fake_Tile_A_Alb.bntx.zs"), "Fake_Tile_A_Alb");
    }

    /// A mod that gives the child's hair a file of its own (the game
    /// serves the child Link's through the texture table) gets that file
    /// painted for the child's copy, not Link's art.
    #[test]
    fn a_mods_own_file_under_an_alias_is_painted_for_its_copy() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-colors-alias");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let (alias, models) = files::HAIR.copy.as_ref().unwrap().aliases[0];
        let own = format!("Tex/{alias}.bntx.zs");
        assert!(romfs.read(&own).is_err(), "the game has no {own}");
        // Another texture stands in for the mod's hair: its size tells it
        // from Link's.
        let theirs = romfs.read(files::KOKIRI_SWORD.path).unwrap();
        let hair = top_level(&romfs.read(files::HAIR.path).unwrap()).unwrap();
        let stand_in = top_level(&theirs).unwrap();
        assert_ne!((stand_in.width, stand_in.height), (hair.width, hair.height));
        builder.add_unlisted(&own, &theirs).unwrap();
        let colors: Colors = [("hair".to_owned(), Picked::of([40, 70, 230]))].into();
        write(&mut builder, &colors, &[]).unwrap();
        builder.finish().unwrap();
        let copy = format!("Tex/{}.bntx.zs", marked(alias, b'L').unwrap());
        let got = top_level(&crate::game::read_built(&romfs, &dir, &copy)).unwrap();
        assert_eq!((got.width, got.height), (stand_in.width, stand_in.height));
        assert_ne!(got.rgba, stand_in.rgba, "painted");
        let to = marked(alias, b'L').unwrap();
        for model in models {
            let data = crate::game::read_built(&romfs, &dir, model);
            assert!(
                data.windows(to.len()).any(|w| w == to.as_bytes()),
                "{model}"
            );
        }
    }
}
