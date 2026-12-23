//! Items' names as a seed deals them: its key copies, pack sizes and
//! progressive lines, over what the game's text says ([`Names`]).

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::foreign::Foreign;
use crate::keys::KeyModes;
use crate::known::Name;
use crate::names::Names;
use crate::pack_rows;
use crate::packs::Packs;
use crate::progressive::Lines;

pub struct SeedNames {
    names: Names,
    /// What this seed calls an item in place of the game's text.
    own: HashMap<String, String>,
    /// One of each ammo, by its pack ([`Self::packs`]).
    singles: Vec<(&'static Name, String)>,
    /// The seed's lines, with progressive items on: [`Self::dealt`] names
    /// a level of a line they climb by its line.
    progressive: Option<Lines>,
    /// How the seed deals each dungeon's keys, which names its ring copy.
    keys: KeyModes,
}

impl SeedNames {
    /// Area names, and names for each of `actors`.
    pub fn load<'a>(romfs: &Romfs, actors: impl IntoIterator<Item = &'a str>) -> Result<Self> {
        let names = Names::load(romfs, actors)?;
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
            if let Some(name) = self.names.text(ammo.pack.get()) {
                let one = self.singles.iter().find(|(pack, _)| *pack == ammo.pack);
                let one = one.map(|(_, one)| one.as_str());
                let name = pack_rows::named(ammo, n, name, one)?;
                self.own.insert(ammo.pack.get().to_owned(), name);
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
            self.own.insert(f.actor.clone(), name);
        }
        self
    }

    pub fn area(&self, id: &str) -> String {
        self.names.area(id)
    }

    pub fn item(&self, actor: &str) -> String {
        let own = self.own.get(actor).cloned();
        own.unwrap_or_else(|| name_of(&self.names, actor, &self.keys))
    }

    /// What a check gives, as the seed deals it: with progressive items
    /// on, a level of a line they climb by its line's label
    /// (`Progressive Hookshot`), else [`Self::item`].
    pub fn dealt(&self, actor: &str) -> String {
        let label = self.progressive.and_then(|l| l.label(actor));
        label.map_or_else(|| self.item(actor), str::to_owned)
    }
}

/// A ring's, small key's or boss key copy's name, after its dungeon's:
/// `area` names one by its id. The ring copy is a single small key where
/// its dungeon's keys come one at a time.
pub fn copy_name(actor: &str, area: impl Fn(&str) -> String, modes: &KeyModes) -> Option<String> {
    if let Some(name) = crate::map_copies::copy_name(actor, &area) {
        return Some(name);
    }
    if let Some(name) = crate::holders::silver::english_name(actor) {
        return Some(name);
    }
    let (place, english) = crate::key_tints::english_name(actor, modes)?;
    Some(english.replace("{}", &area(place.name())))
}

/// `actor`'s name: a key's or another dungeon item's copy by its dungeon
/// ([`copy_name`]), any other item as the game's text has it.
pub fn name_of(names: &Names, actor: &str, modes: &KeyModes) -> String {
    copy_name(actor, |id| names.area(id), modes).unwrap_or_else(|| names.item(actor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::keys;
    use crate::known::item;
    use crate::settings::DungeonKeys;

    #[test]
    fn a_copy_is_named_after_its_dungeon() {
        let area = |id: &str| format!("<{id}>");
        let forest = Dungeon::ForestTemple;
        let named = |a: String| copy_name(&a, area, &KeyModes::fixed(DungeonKeys::Rings));
        assert_eq!(
            named(keys::ring(forest)).unwrap(),
            format!("<{}> Key Ring", forest.name())
        );
        assert_eq!(
            named(keys::boss(forest)).unwrap(),
            format!("<{}> Boss Key", forest.name())
        );
        assert!(named(item::HOOKSHOT.to_string()).is_none());
        assert_eq!(
            copy_name(
                &keys::ring(forest),
                area,
                &KeyModes::fixed(DungeonKeys::Singles)
            )
            .unwrap(),
            format!("<{}> Small Key", forest.name())
        );
    }
}
