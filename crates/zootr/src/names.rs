//! Display names from the game's English text, read from the dump at run
//! time. Anything without a name gets its id made readable.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::messages;
use ounce_romfs::{ActorPack, Romfs};
use roead::sarc::Sarc;

use crate::items::component;
use crate::keys::KeyModes;
use crate::known::{Name, field, item};
use crate::settings::DungeonKeys;

/// Every dungeon dealing a ring, for naming a copy before any seed's own
/// roll is known.
fn rings() -> KeyModes {
    KeyModes::roll(DungeonKeys::Rings, 0)
}

pub const TEXT: &str = "Mals/USen.Product.110.sarc.zs";
pub const AREAS: &str = "LocationMsg/Location.msbt";
pub(crate) const ITEMS: &str = "ActorMsg/PouchContent.msbt";
/// Actor prefixes that mean nothing to a player.
/// Longest first: our own items (`Item_Rando_`) have no game text to name
/// them, and the prefix says nothing to a player.
const PREFIXES: [&str; 4] = ["Item_Rando_", "Item_", "TBox_", "Obj_"];

/// Items whose game text names something else: Ruto's Letter goes by its
/// bottle's name, a Gold Skulltula Token by `Token`.
const OWN: [(&Name, &str); 2] = [
    (item::BOTTLE_LETTER, "Ruto's Letter"),
    (item::TOKEN_GOLD, "Gold Skulltula Token"),
];

pub struct Names {
    areas: HashMap<String, String>,
    items: HashMap<String, String>,
    /// One of each ammo, by its pack ([`Self::packs`]).
    singles: Vec<(&'static Name, String)>,
    /// The seed's lines, with progressive items on: [`Self::dealt`] names
    /// a level of a line they climb by its line.
    progressive: Option<crate::progressive::Lines>,
    /// How the seed deals each dungeon's keys, which names its ring copy.
    keys: KeyModes,
}

impl Names {
    /// Area names, and names for each of `actors`.
    pub fn load<'a>(romfs: &Romfs, actors: impl IntoIterator<Item = &'a str>) -> Result<Self> {
        let sarc = Sarc::new(romfs.read(TEXT)?).with_context(|| format!("reading {TEXT}"))?;
        let text = |path: &str| -> Result<HashMap<String, String>> {
            let data = sarc
                .get_data(path)
                .with_context(|| format!("{TEXT} has no {path}"))?;
            messages(data).with_context(|| format!("reading {path}"))
        };
        let pouch = text(ITEMS)?;
        let areas = text(AREAS)?;
        let area = |id: &str| areas.get(id).cloned().unwrap_or_else(|| pretty(id));
        let mut items = HashMap::new();
        for actor in actors {
            if crate::keys::copy_name(actor, area, &rings()).is_none()
                && !items.contains_key(actor)
                && let Some(label) = name_label(romfs, actor)?
                && let Some(name) = pouch.get(&label).cloned()
            {
                items.insert(actor.to_owned(), name);
            }
        }
        let singles = crate::packs::singles(|label| pouch.get(label).cloned());
        Ok(Self {
            areas,
            items,
            singles,
            progressive: None,
            keys: rings(),
        })
    }

    /// Name dealt items as a seed with `lines` deals them.
    pub fn progressive(self, lines: crate::progressive::Lines) -> Self {
        Self {
            progressive: lines.progressive.then_some(lines),
            ..self
        }
    }

    /// Name each ammo pack by what it gives. Before [`Self::foreign`], whose
    /// traps pass for packs.
    pub fn packs(mut self, packs: &crate::packs::Packs) -> Result<Self> {
        for (ammo, n) in packs.changed() {
            if let Some(name) = self.items.get_mut(ammo.pack.get()) {
                let one = self.singles.iter().find(|(pack, _)| *pack == ammo.pack);
                let one = one.map(|(_, one)| one.as_str());
                *name = crate::packs::named(ammo, n, name, one)?;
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
    pub fn foreign(mut self, foreign: &[crate::foreign::Foreign]) -> Self {
        for f in foreign {
            let name = f.name(|shown| self.item(shown));
            self.items.insert(f.actor.clone(), name);
        }
        self
    }

    /// Whether the game's text has a name for area `id`.
    pub fn knows_area(&self, id: &str) -> bool {
        self.areas.contains_key(id)
    }

    pub fn area(&self, id: &str) -> String {
        self.areas.get(id).cloned().unwrap_or_else(|| pretty(id))
    }

    pub fn item(&self, actor: &str) -> String {
        if let Some((_, own)) = OWN.iter().find(|(n, _)| n.get() == actor) {
            return (*own).to_owned();
        }
        let copy = || crate::keys::copy_name(actor, |id| self.area(id), &self.keys);
        (self.items.get(actor).cloned())
            .or_else(copy)
            .unwrap_or_else(|| pretty(actor))
    }

    /// What a check gives, as the seed deals it: with progressive items
    /// on, a level of a line they climb by its line's label
    /// (`Progressive Hookshot`), else [`Self::item`].
    pub fn dealt(&self, actor: &str) -> String {
        let label = self.progressive.and_then(|l| l.label(actor));
        label.map_or_else(|| self.item(actor), str::to_owned)
    }
}

/// An id made readable: `Fake_Rupee_Blue` reads `Rupee Blue`, `KokiriForest`
/// reads `Kokiri Forest`.
pub fn pretty(id: &str) -> String {
    let id = PREFIXES
        .iter()
        .find_map(|p| id.strip_prefix(p))
        .unwrap_or(id);
    let mut out = String::new();
    let mut after_lower = false;
    for c in id.chars() {
        if c == '_' || (c.is_uppercase() && after_lower) {
            out.push(' ');
        }
        if c != '_' {
            out.push(c);
        }
        after_lower = c.is_lowercase();
    }
    out
}

/// `name` fit for a file name.
pub fn slug(name: &str) -> String {
    let s: String = (name.chars())
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    s.split('-')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The label naming an actor in `ITEMS`, through the `ActorName` its param
/// points at: `?ActorSystem/ActorName/<stem>.engine__actor__ActorName.bgyml`
/// is named by `<stem>_Name`. A key copy is named by its own lines.
pub(crate) fn name_label(romfs: &Romfs, actor: &str) -> Result<Option<String>> {
    let actor = crate::beans::named(actor);
    let copy = (crate::key_tints::name_label(actor))
        .or_else(|| crate::map_copies::name_label(actor))
        .or_else(|| crate::foreign::name_label(actor))
        .or_else(|| crate::bombchu_bags::name_label(actor))
        .or_else(|| crate::magic::meter::name_label(actor))
        .or_else(|| crate::starter_bags::wallet_label(actor))
        .or_else(|| crate::power_bracelet::name_label(actor))
        .or_else(|| crate::bronze_scale::name_label(actor))
        .or_else(|| crate::rocs_feather::name_label(actor))
        .or_else(|| crate::silver::items::name_label(actor))
        .or_else(|| crate::hunt::piece::name_label(actor))
        .or_else(|| crate::souls::name_label(actor))
        .or_else(|| crate::door_keys::name_label(actor));
    if let Some(label) = copy {
        return Ok(Some(label));
    }
    let Some(param) = ActorPack::load(romfs, actor)?.actor_param()? else {
        return Ok(None);
    };
    let stem = component(&param, field::ACTOR_NAME_REF)
        .and_then(|r| r.rsplit('/').next())
        .and_then(|r| r.split('.').next());
    Ok(stem.map(|s| format!("{s}_Name")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{actor, flow};

    #[test]
    fn dump_names_areas_and_items_and_tidies_unknown_ids() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let checks = crate::checks::scan(&romfs).unwrap();
        let names = Names::load(&romfs, checks.iter().map(|c| c.item.as_str())).unwrap();
        let mut missing: Vec<&str> = checks
            .iter()
            .flat_map(|c| [crate::checks::area_of(&c.file), &c.item])
            .filter(|id| !names.areas.contains_key(*id) && !names.items.contains_key(*id))
            .collect();
        missing.sort();
        missing.dedup();
        assert_eq!(missing, Vec::<&str>::new());
        assert_eq!(names.area("NoPlace"), "No Place");
        assert_eq!(names.item("Fake_Thing"), "Fake Thing");
        assert_eq!(names.item(item::BOTTLE_LETTER.get()), "Ruto's Letter");
        assert_eq!(names.item(item::TOKEN_GOLD.get()), "Gold Skulltula Token");
    }

    #[test]
    fn every_message_file_writes_back_unchanged() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sarc = Sarc::new(romfs.read(TEXT).unwrap()).unwrap();
        for f in sarc.files() {
            let msbt = ounce_formats::Msbt::parse(f.data()).unwrap();
            assert_eq!(msbt.to_binary(), f.data(), "{:?}", f.name());
            assert!(msbt.misplaced().is_empty(), "{:?}", f.name());
        }
    }

    #[test]
    fn the_text_archive_writes_back_unchanged() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = romfs.read(TEXT).unwrap();
        for f in Sarc::new(&data).unwrap().files() {
            let name = f.name().unwrap();
            let same = ounce_formats::replace_file(&data, name, f.data()).unwrap();
            assert!(same == data, "{name}");
        }
    }

    #[test]
    fn a_key_copy_is_labelled_by_its_own_lines() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let label = |a: &str| name_label(&romfs, a).unwrap();
        assert!(label(crate::keys::SMALL).is_some());
        let ring = crate::key_tints::ring(1);
        assert_eq!(label(&ring), Some(format!("{ring}_Name")));
        let boss = (1..=crate::keys::DUNGEONS.len()).find(|n| crate::keys::has_boss(*n));
        let boss = crate::key_tints::boss(boss.unwrap());
        assert_eq!(label(&boss), Some(format!("{boss}_Name")));
    }

    /// The beans' pack is only in the mod: it reads as the bean, whose
    /// pack it clones, so a shelf holding it takes the bean's caption.
    #[test]
    fn the_beans_pack_is_labelled_as_the_bean() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let label = |a: &str| name_label(&romfs, a).unwrap();
        let bean = label(crate::known::item::MAGIC_BEAN.get());
        assert!(bean.is_some());
        assert_eq!(label(crate::beans::PACK_ACTOR), bean);
    }

    #[test]
    fn ids_read_as_words() {
        needs_names!();
        assert_eq!(pretty(actor::T_BOX_RUPEE_BLUE), "Rupee Blue");
        assert_eq!(pretty(actor::OBJ_HEART_PIECE), "Heart Piece");
        assert_eq!(pretty(item::GLASS_TRUTH), "Glass Truth");
        assert_eq!(pretty(flow::BOTTOM_OF_THE_WELL), "Bottom Of The Well");
        assert_eq!(pretty("Arrow_10"), "Arrow 10");
        assert_eq!(pretty("Item_Rando_FakeMeter"), "Fake Meter");
    }

    #[test]
    fn slugs_are_file_names() {
        assert_eq!(slug("Mido's House: Back Left"), "mido-s-house-back-left");
        // The other age's try names its frames apart from the first's.
        assert_ne!(
            slug("Ice Cavern Red Rupee"),
            slug("Ice Cavern Red Rupee (as child)")
        );
    }
}
