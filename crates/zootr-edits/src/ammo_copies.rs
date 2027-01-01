//! The rupee copies a seed writes in place of the ammo Link can't use yet:
//! each is the seed's stand-in rupee's own pack, under the copy's name, with
//! that rupee's rows, so the game gives and names that rupee, as a small key
//! copy counts as a small key. Which drops need one, and what each copy is
//! named, is [`ammo`]'s ([`ammo::need`], [`ammo::copied`]).

use anyhow::Result;
use ounce_formats::BymlDoc;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors;
use crate::ammo;
use crate::known;
use crate::progressive;

/// Writes each rupee copy: the seed's rupee's pack ([`ammo::without`]) under
/// its name, with that rupee's rows, so the game gives and names that rupee,
/// as a small key copy counts as a small key.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut actors::Tables,
    copies: &[known::ItemName],
    lines: progressive::Lines,
) -> Result<()> {
    if copies.is_empty() {
        return Ok(());
    }
    let template = ActorPack::load(romfs, ammo::without(lines).get())?;
    let like = actors::actor_path(&template.name);
    for copy in copies {
        let param = BymlDoc::parse(&actors::raw(&template, &like)?)?;
        let file = actors::CopyFile {
            path: actors::actor_path(copy),
            doc: param,
            like: like.clone(),
        };
        actors::write_clone(builder, &template, copy, [file])?;
        tables.copy_item(copy, &known::ItemName::of(&template.name))?;
    }
    Ok(())
}
