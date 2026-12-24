//! Items' names as a seed deals them: its key copies, pack sizes and
//! progressive lines, over what the game's text says ([`Names`]).

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::foreign::Foreign;
use crate::keys::KeyModes;
use crate::keys::copies::name_of;
use crate::known::ItemName;
use crate::names::Names;
use crate::pack_rows;
use crate::packs::Packs;
use crate::progressive::Lines;

/// The English names a seed calls areas and items by.
pub struct SeedNames {
    names: Names,
    /// What this seed calls an item in place of the game's text.
    own: HashMap<ItemName, String>,
    /// One of each ammo, by its pack ([`Self::packs`]).
    singles: Vec<(&'static ItemName, String)>,
    /// The seed's lines, with progressive items on: [`Self::dealt`] names
    /// a level of a line they climb by its line.
    progressive: Option<Lines>,
    /// How the seed deals each dungeon's keys, which names its ring copy.
    keys: KeyModes,
}

impl SeedNames {
    /// Area names, and names for each of `items`.
    pub fn load<'a>(romfs: &Romfs, items: impl IntoIterator<Item = &'a ItemName>) -> Result<Self> {
        let names = Names::load(romfs, items)?;
        Ok(Self {
            singles: pack_rows::singles(|label| names.line(label).map(str::to_owned)),
            names,
            own: HashMap::new(),
            progressive: None,
            keys: KeyModes::unrolled(),
        })
    }

    /// Name dealt items as a seed with `lines` deals them.
    pub fn progressive(self, lines: Lines) -> Self {
        Self {
            progressive: lines.progressive.then_some(lines),
            ..self
        }
    }

    /// Name each ammo pack by what it gives. Before [`Self::foreign`], whose
    /// traps pass for packs.
    pub fn packs(mut self, packs: &Packs) -> Result<Self> {
        for (ammo, n) in packs.changed() {
            if let Some(name) = self.names.text(ammo.pack) {
                let one = self.singles.iter().find(|(pack, _)| *pack == ammo.pack);
                let one = one.map(|(_, one)| one.as_str());
                let name = pack_rows::named(ammo, n, name, one)?;
                self.own.insert(*ammo.pack, name);
            }
        }
        Ok(self)
    }

    /// Name key copies as a seed with `keys` deals each dungeon's.
    pub fn keys(self, keys: KeyModes) -> Self {
        Self { keys, ..self }
    }

    /// Name each copy: another player's by its item and player, a trap by
    /// its disguise.
    pub fn foreign(mut self, foreign: &[Foreign]) -> Self {
        for f in foreign {
            let name = f.name(|shown| self.item(shown));
            self.own.insert(f.actor, name);
        }
        self
    }

    /// The English name of the area `id`.
    pub fn area(&self, id: &str) -> String {
        self.names.area(id)
    }

    /// The English name this seed gives `item`.
    pub fn item(&self, item: &ItemName) -> String {
        let own = self.own.get(item).cloned();
        own.unwrap_or_else(|| name_of(&self.names, item, &self.keys))
    }

    /// What a check gives, as the seed deals it: with progressive items
    /// on, a level of a line they climb by its line's label
    /// (`Progressive Hookshot`), else [`Self::item`].
    pub fn dealt(&self, item: &ItemName) -> String {
        let label = self.progressive.and_then(|l| l.label(item));
        label.map_or_else(|| self.item(item), str::to_owned)
    }
}
