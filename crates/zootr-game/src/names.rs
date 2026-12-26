//! Display names from the game's English text, read from the dump at run
//! time. Anything without a name gets its id made readable.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{messages, paths};
use ounce_romfs::{ActorPack, Romfs};
use roead::sarc::Sarc;

use crate::copies::{self, MADE};
use crate::items::component;
use crate::known::{ItemName, field, item, ours};

pub const TEXT: &str = "Mals/USen.Product.110.sarc.zs";
pub const AREAS: &str = "LocationMsg/Location.msbt";
pub const ITEMS: &str = "ActorMsg/PouchContent.msbt";
/// The actor prefixes to strip from a name, longest first.
const PREFIXES: [&str; 4] = [MADE, "Item_", "TBox_", "Obj_"];

/// Items the game's text calls by another item's name: Ruto's Letter goes
/// by its bottle's.
const MISNAMED: [(&ItemName, &str); 1] = [(item::BOTTLE_LETTER, "Ruto's Letter")];

/// Items the game's text cuts short: a Gold Skulltula Token is a `Token`.
const SHORT: [(&ItemName, &str); 1] = [(item::TOKEN_GOLD, "Gold Skulltula Token")];

/// The name of an item the game's text calls by another's, in English: the
/// game has no word for it.
pub fn misnamed(item: &ItemName) -> Option<&'static str> {
    own(&MISNAMED, item)
}

fn own(names: &[(&ItemName, &'static str)], item: &ItemName) -> Option<&'static str> {
    names.iter().find(|(n, _)| *n == item).map(|(_, own)| *own)
}

/// What the game's text calls its areas and items. How a seed deals them
/// is zootr-seed's.
pub struct Names {
    areas: HashMap<String, String>,
    items: HashMap<ItemName, String>,
    /// Every item line, by its label.
    lines: HashMap<String, String>,
}

impl Names {
    /// Area names, and names for each of `items`.
    pub fn load<'a>(romfs: &Romfs, items: impl IntoIterator<Item = &'a ItemName>) -> Result<Self> {
        let sarc = Sarc::new(romfs.read(TEXT)?).with_context(|| format!("reading {TEXT}"))?;
        let text = |path: &str| -> Result<HashMap<String, String>> {
            let data = sarc
                .get_data(path)
                .with_context(|| format!("{TEXT} has no {path}"))?;
            messages(data).with_context(|| format!("reading {path}"))
        };
        let pouch = text(ITEMS)?;
        let areas = text(AREAS)?;
        let mut named = HashMap::new();
        for item in items {
            if !named.contains_key(item)
                && let Some(label) = name_label(romfs, item)?
                && let Some(name) = pouch.get(&label).cloned()
            {
                named.insert(*item, name);
            }
        }
        Ok(Self {
            areas,
            items: named,
            lines: pouch,
        })
    }

    /// Whether the game's text has a name for area `id`.
    pub fn knows_area(&self, id: &str) -> bool {
        self.areas.contains_key(id)
    }

    pub fn area(&self, id: &str) -> String {
        self.areas.get(id).cloned().unwrap_or_else(|| pretty(id))
    }

    /// What the game's text calls `item`, one of those it was loaded with.
    pub fn text(&self, item: &ItemName) -> Option<&str> {
        self.items.get(item).map(String::as_str)
    }

    /// The item line labelled `label`.
    pub fn line(&self, label: &str) -> Option<&str> {
        self.lines.get(label).map(String::as_str)
    }

    pub fn item(&self, item: &ItemName) -> String {
        (misnamed(item).or_else(|| own(&SHORT, item)))
            .or_else(|| self.text(item))
            .map_or_else(|| pretty(item), str::to_owned)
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

/// The label naming `item` in `ITEMS`, through the `ActorName` its param
/// points at: `?ActorSystem/ActorName/<stem>.engine__actor__ActorName.bgyml`
/// is named by `<stem>_Name`. An item the seed makes is named by its own
/// lines, but the beans' pack: a clone of the bean's, it reads as the bean.
pub fn name_label(romfs: &Romfs, item: &ItemName) -> Result<Option<String>> {
    let item = match item == ours::name::MAGIC_BEANS {
        true => item::MAGIC_BEAN,
        false => item,
    };
    if item.starts_with(MADE) {
        return Ok(Some(copies::label(item)));
    }
    let Some(param) = ActorPack::load(romfs, item)?.actor_param()? else {
        return Ok(None);
    };
    let named = component(&param, field::ACTOR_NAME_REF);
    Ok(named.map(|r| copies::label(&ItemName::of(paths::stem(r)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;

    #[test]
    fn dump_names_areas_and_items_and_tidies_unknown_ids() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let checks = crate::checks::scan(&romfs).unwrap();
        let names = Names::load(&romfs, checks.iter().map(|c| &c.item)).unwrap();
        let mut missing: Vec<&str> = checks
            .iter()
            .flat_map(|c| [crate::checks::area_of(&c.file), &c.item])
            .filter(|id| !names.knows_area(id) && names.text(&ItemName::of(id)).is_none())
            .collect();
        missing.sort();
        missing.dedup();
        assert_eq!(missing, Vec::<&str>::new());
        assert_eq!(names.area("NoPlace"), "No Place");
        assert_eq!(names.item(&ItemName::of("Fake_Thing")), "Fake Thing");
        assert_eq!(names.item(item::BOTTLE_LETTER), "Ruto's Letter");
        assert_eq!(names.item(item::TOKEN_GOLD), "Gold Skulltula Token");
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

    /// The beans' pack is only in the mod: it reads as the bean, whose
    /// pack it clones, so a shelf holding it takes the bean's caption.
    #[test]
    fn the_beans_pack_is_labelled_as_the_bean() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let label = |item| name_label(&romfs, item).unwrap();
        let bean = label(item::MAGIC_BEAN);
        assert!(bean.is_some());
        assert_eq!(label(ours::name::MAGIC_BEANS), bean);
    }

    #[test]
    fn ids_read_as_words() {
        needs_names!();
        assert_eq!(pretty(item::T_BOX_RUPEE_BLUE), "Rupee Blue");
        assert_eq!(pretty(item::OBJ_HEART_PIECE), "Heart Piece");
        assert_eq!(pretty(item::GLASS_TRUTH), "Glass Truth");
        assert_eq!(pretty(map::BOTTOM_OF_THE_WELL), "Bottom Of The Well");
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
