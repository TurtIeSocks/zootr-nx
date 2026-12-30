//! The items a seed makes, which no dump holds. Each item's own module says
//! what it is in a [`Made`], and a new item is a line in [`OURS`]: what
//! writes, saves, draws and measures our items walks it.

use std::ops::Deref;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlMap, Fields, Texture, redraw};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{Added, COMPONENTS, CopyFile, Tables, components, doc};
use crate::foreign::Foreign;
use crate::keys::KeyModes;
use crate::known::{ItemName, Name};
use crate::paint::Look;
use crate::paths;
use crate::rsdb;
use crate::settings::NewGame;
use crate::text::{Copies, CopyLine, Says};
use crate::{
    beans, bombchu_bags, bronze_scale, door_keys, feathers, foreign, ghosts, hunt, key_tints,
    magic, map_copies, notes, power_bracelet, silver_items, souls, starter_bags,
};

/// What a seed's items are built from: its new game, and the items standing
/// in for other players' and the traps. It reads as its new game.
pub struct Items<'a> {
    new_game: &'a NewGame,
    foreign: &'a [Foreign],
}

impl<'a> Items<'a> {
    pub fn new(new_game: &'a NewGame, foreign: &'a [Foreign]) -> Self {
        Self { new_game, foreign }
    }

    /// `item`'s pack, for a holder that shows or stands in for it: a key
    /// copy or another player's item the seed builds, or the dump's.
    pub fn pack(&self, romfs: &Romfs, item: &ItemName) -> Result<ActorPack> {
        let modes = KeyModes::of(self);
        if let Some(pack) = made_pack(romfs, item, &modes)? {
            return Ok(pack);
        }
        match foreign::pack(romfs, item, self.foreign, &modes)? {
            Some(pack) => Ok(pack),
            None => ActorPack::load(romfs, item),
        }
    }

    /// Rows for the traps and the other players' items, for what's measured
    /// before the seed writes its own. A copy of an item we make has none:
    /// that item has no row yet either.
    pub fn copied_rows(&self, tables: &mut Tables) -> Result<()> {
        if self.foreign.iter().any(|f| notes::note(&f.shows).is_some()) {
            notes::rows(tables)?;
        }
        foreign::rows(tables, self.foreign)
    }
}

impl Deref for Items<'_> {
    type Target = NewGame;

    fn deref(&self) -> &NewGame {
        self.new_game
    }
}

/// Writes our `items` into a mod, with their rows in the tables.
pub type Write = fn(&Romfs, &mut ModBuilder, &mut Tables, items: &[ItemName]) -> Result<()>;

/// Adds what the save keeps our `items` under to the game data.
pub type Save = fn(&mut Byml, items: &[ItemName]) -> Result<()>;

/// Models as a seed writes them: each one's name and bytes.
pub type Models = fn(&Romfs) -> Result<Vec<(String, Vec<u8>)>>;

/// An item of our own, or a family of them, that no dump holds. Each is
/// described in its own module, and [`OURS`] lists them.
pub struct Made {
    /// Every one of [`crate::known::ours`] it answers for.
    pub items: fn() -> Vec<ItemName>,
    /// The ones a seed of this new game writes, where its checks give or
    /// show `items`.
    pub in_seed: fn(new_game: &NewGame, items: &[ItemName]) -> Vec<ItemName>,
    /// `item`'s pack, if it's one of these, built as `write` writes it.
    pub pack: fn(&Romfs, item: &ItemName, &KeyModes) -> Result<Option<ActorPack>>,
    /// Writes the packs, models and icons of these items, and their rows.
    pub write: Write,
    /// The entries the save keeps these items under.
    pub game_data: Option<Save>,
    /// What the game says of these items, where a seed of this new game
    /// has them.
    pub captions: Option<fn(&NewGame, items: &[ItemName]) -> Copies<'static>>,
    /// `item`'s icon, where it's painted.
    pub icon: Option<fn(&Romfs, item: &ItemName) -> Result<Texture>>,
    /// The models with a mesh of their own, as the seed writes them.
    pub models: Option<Models>,
    /// The looks that keep their host's mesh ([`measured_as()`]).
    pub(crate) looks: &'static [Painted],
}

/// A look whose copies keep their host's mesh, with the one copy it paints
/// where another look shares its prefix (`None`: any number).
pub(crate) type Painted = (&'static Look, Option<usize>);

/// Every item of our own, in the order a seed's game data and text list
/// them: both files keep the order they're added in.
pub static OURS: [&Made; 12] = [
    &bombchu_bags::OURS,
    &magic::meter::OURS,
    &beans::OURS,
    &starter_bags::WALLET_OURS,
    &power_bracelet::OURS,
    &bronze_scale::OURS,
    &feathers::OURS,
    &souls::OURS,
    &hunt::piece::OURS,
    &hunt::dog::OURS,
    &door_keys::OURS,
    &ghosts::OURS,
];

/// Some of our items, each family with the ones wanted of it.
pub struct Wanted(Vec<(&'static Made, Vec<ItemName>)>);

impl Wanted {
    fn new(wanted: impl Fn(&Made) -> Vec<ItemName>) -> Self {
        let all = OURS.iter().map(|m| (*m, wanted(m)));
        Self(all.filter(|(_, items)| !items.is_empty()).collect())
    }

    /// Every item of ours.
    pub fn every() -> Self {
        Self::new(|m| (m.items)())
    }

    /// The ones a seed writes, where its checks give or show `items`.
    pub fn in_seed<'a>(new_game: &NewGame, items: impl Iterator<Item = &'a ItemName>) -> Self {
        let items: Vec<_> = items.copied().collect();
        Self::new(|m| (m.in_seed)(new_game, &items))
    }

    /// These up to `item`'s family, and the rest from it on.
    pub fn split_at(mut self, item: &ItemName) -> (Self, Self) {
        let at = self.0.iter().position(|(_, items)| items.contains(item));
        let rest = self.0.split_off(at.unwrap_or(self.0.len()));
        (self, Self(rest))
    }

    /// Writes them, with their rows in `tables`.
    pub fn write(
        &self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        tables: &mut Tables,
    ) -> Result<()> {
        (self.0.iter()).try_for_each(|(m, items)| (m.write)(romfs, builder, tables, items))
    }

    /// What a seed of `new_game` says of them.
    pub fn captions(&self, new_game: &NewGame) -> impl Iterator<Item = Copies<'static>> {
        (self.0.iter()).filter_map(move |(m, items)| Some(m.captions?(new_game, items)))
    }

    /// Adds what the save keeps them under to the game data `root`.
    pub fn game_data(&self, root: &mut Byml) -> Result<()> {
        (self.0.iter())
            .filter_map(|(m, items)| Some((m.game_data?, items)))
            .try_for_each(|(add, items)| add(root, items))
    }
}

/// `item`'s pack as the seed writes it, if the seed builds it: one of
/// [`OURS`], or a key, map or silver rupee copy. The dump doesn't have it.
pub fn made_pack(romfs: &Romfs, item: &ItemName, modes: &KeyModes) -> Result<Option<ActorPack>> {
    if let Some(pack) = key_tints::copy_pack(romfs, item, modes)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = map_copies::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = silver_items::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    for made in OURS {
        if let Some(pack) = (made.pack)(romfs, item, modes)? {
            return Ok(Some(pack));
        }
    }
    Ok(None)
}

/// Writes the copies among `items` that aren't in [`OURS`]: a key, map or
/// silver rupee copy another player's item shows, where this seed deals
/// none.
pub fn write_copies(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    items: &[ItemName],
    modes: &KeyModes,
) -> Result<()> {
    key_tints::write_copies(romfs, builder, tables, items, modes)?;
    map_copies::write_copies(romfs, builder, tables, items)?;
    silver_items::write_copies(romfs, builder, tables, items)
}

/// The looks of the copies that aren't in [`OURS`]. A copy's model has no
/// heights row of its own, so it measures as its host ([`measured_as()`]): on
/// the ActorInfo box the copy's row carries, a key sank a quarter metre into
/// its plank and the Bronze Scale into the ground. An item with a mesh of its
/// own ([`Made::models`]) is measured by `probe heights` as the seed writes
/// it.
static COPIES: [Painted; 5] = [
    (&key_tints::SMALL_LOOK, None),
    (&key_tints::BOSS_LOOK, None),
    // A ring measures as the small key, as tall as the ring and centred
    // where it is ([`key_tints::rings`]).
    (&key_tints::RING_LOOK, None),
    (&silver_items::LOOK, None),
    (&foreign::CLASS_LOOK, None),
];

/// Every look whose copies keep their host's mesh.
fn looks() -> impl Iterator<Item = &'static Painted> {
    COPIES.iter().chain(OURS.iter().flat_map(|m| m.looks))
}

/// The model a copy's model `model` measures as: the host it paints,
/// whose mesh it keeps. `None` for any other model.
pub(crate) fn measured_as(model: &str) -> Option<&'static ItemName> {
    let numbered = |n: &str| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit());
    looks()
        .find(|(look, only)| match only {
            Some(n) => look.name(*n) == model,
            None => model.strip_prefix(look.copy).is_some_and(numbered),
        })
        .map(|(look, _)| look.host)
}

/// Adds `item`'s [`icon`].
pub(crate) fn write_icon(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    item: &ItemName,
    like: &str,
    paint: impl FnOnce(&[u8]) -> Result<Texture>,
) -> Result<()> {
    icon(romfs, item, like, paint)?.write(builder)
}

/// `item`'s pouch icon: the file at `like`, holding the texels `paint` makes
/// of it.
pub(crate) fn icon(
    romfs: &Romfs,
    item: &ItemName,
    like: &str,
    paint: impl FnOnce(&[u8]) -> Result<Texture>,
) -> Result<Added> {
    let data = romfs.read(like)?;
    let drawn = redraw(&data, &paint(&data)?.rgba, |_, _| false)?;
    Ok(Added::file(paths::icon_path(item), like, drawn))
}

/// The rows of `name`, an item of ours: `like`'s, under its own name and
/// showing `model`.
pub(crate) fn own_rows(
    tables: &mut Tables,
    name: &ItemName,
    like: &ItemName,
    model: &str,
) -> Result<()> {
    tables.copy_item(name, like)?;
    tables.name_itself(name)?;
    tables.show(name, like, model)
}

/// The pause menu caption of our item `name`, where `like`'s would be wrong.
pub(crate) fn caption(name: &ItemName, like: &ItemName, says: &str) -> CopyLine {
    CopyLine {
        label: format!("{name}_Caption"),
        sources: vec![format!("{like}_Caption")],
        says: Says::Text(says.into()),
    }
}

/// Takes `component` off the actor of `files`, the files of a copy of
/// another item's actor.
pub(crate) fn without_component(files: &mut [CopyFile], component: &Name) -> Result<()> {
    let actor = &mut files.first_mut().context("no actor")?.doc;
    let mut param = actor.root.as_map()?.clone();
    let mut refs = components(&param)?;
    ensure!(refs.remove(component.get()).is_some(), "no {component}");
    param.insert(COMPONENTS.into(), Byml::Map(refs));
    *actor = doc(param, actor);
    Ok(())
}

/// `edit` on `item`'s own pouch row, of which there is one.
pub(crate) fn edit_own_row(
    tables: &mut Tables,
    item: &ItemName,
    edit: impl Fn(&mut BymlMap),
) -> Result<()> {
    let rows = tables.edit_pouch(|row| {
        let own = row.text(rsdb::ROW_ID) == Some(item.get());
        if own {
            edit(row);
        }
        own
    })?;
    ensure!(rows == 1, "{rows} pouch rows of {item}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::heights::{self, Kind, Role, Shown};

    /// The list is whole: an item of ours without a line here would have no
    /// pack, no rows and no entry in the save.
    #[test]
    fn every_item_of_ours_is_listed_once() {
        let mut listed: Vec<_> = OURS.iter().flat_map(|m| (m.items)()).collect();
        let mut ours: Vec<_> = crate::known::ours().collect();
        listed.sort_unstable();
        ours.sort_unstable();
        assert_eq!(listed, ours);
    }

    /// Each painted copy measures as a host the heights table read from
    /// its mesh.
    #[test]
    fn every_painted_copy_measures_as_its_hosts_mesh() {
        let Some(_romfs) = dev_dump() else { return };
        for (look, only) in looks() {
            let copy = look.name(only.unwrap_or(1));
            let host = measured_as(&copy).unwrap_or_else(|| panic!("{copy} measures as itself"));
            assert_eq!(host, look.host, "{copy}");
            let shown = Shown {
                model: format!("{host}.{host}"),
                archives: Vec::new(),
                role: Role::Rest,
            };
            let kind = heights::rows(&shown).0;
            assert!(
                matches!(kind, Some(Kind::Mesh | Kind::Skinned)),
                "{copy} as {host}: {kind:?}"
            );
        }
    }

    /// The bags share a prefix, and the Small's bomb is a Bombchu, a mesh
    /// of its own: only the Medium and Large measure as their bomb bags.
    #[test]
    fn only_the_bags_that_keep_their_mesh_measure_as_it() {
        let Some(_romfs) = dev_dump() else { return };
        let bags = &crate::bombchu_bags::LOOKS;
        assert_eq!(measured_as(&bags[0].name(1)), None);
        assert_eq!(measured_as(&bags[1].name(2)), Some(bags[1].host));
        assert_eq!(measured_as(&bags[2].name(3)), Some(bags[2].host));
    }
}
