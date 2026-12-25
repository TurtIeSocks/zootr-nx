//! A seed's rows: each spot with the item it's dealt, and each shuffled
//! door. What an edit writes for a spot, the generator reports and the
//! tracker follows are all read from these.

use serde::{Deserialize, Serialize};

use crate::checks::ItemCheck;
use crate::known::ItemName;
use crate::names::pretty;
use crate::seed_names::SeedNames;
use crate::{checks, gifts, shops};

pub mod kind;
pub mod u64_text;

/// A check and the item it's dealt.
#[derive(Clone, Copy)]
pub struct Placement<'a> {
    pub check: &'a ItemCheck,
    pub item: ItemName,
}

/// One check in a seed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Spot {
    #[serde(with = "u64_text")]
    #[cfg_attr(feature = "specta", specta(type = String))]
    pub hash: u64,
    /// The Banc folder the check is placed in.
    pub area: String,
    pub holder: String,
    pub vanilla: String,
    pub item: String,
    /// Names from the game's text. Loading history fills in readable ids
    /// for seeds from before they were kept.
    #[serde(default)]
    pub area_name: String,
    /// What it held in the vanilla game, plus "(big)" for a big chest.
    #[serde(default)]
    pub chest_name: String,
    #[serde(default)]
    pub item_name: String,
    /// The name of the item an ice trap passes for, which is all Link sees
    /// until its get. Empty for any other item.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub passes_for: String,
    /// Where it is, e.g. "Mido's House Back Left". Empty for gifts and for
    /// seeds from before it was kept.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// Its hand-written name (`check_names`), shown in place of `place`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub custom: String,
    /// The playthrough round that collects it, from 1, for a check logic
    /// placed whose item a rule names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<u16>,
    /// On the Way of the Hero.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hero: bool,
    /// The rule at its location, eras joined with "or". Empty where logic
    /// has no location.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub need: String,
    /// The item ids that rule names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub need_items: Vec<String>,
    /// That rule as people read it, ability words read back in
    /// (`Explosives` for every bomb bag and bombchu). `need` stays item by
    /// item: the Spoiler Log's glow reads it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub need_words: String,
    /// `Some(true)` when only a child can get it by logic, `Some(false)`
    /// only an adult. `None` for both, or when logic can't tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<bool>,
    /// Given in the opening, as a setting keeps its scene from playing
    /// (`gifts::pocket`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub given: bool,
    /// Holds its own item without a shuffle: a setting kept it, or the
    /// seed is vanilla (`shuffle::Deal::kept`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub kept: bool,
    /// Impossible on its seed: its `[[check]]` says `impossible`, and logic
    /// holding every item in the pool reaches no copy of it. It keeps its
    /// own item, out of the shuffle and the tracker (`fill::impossible`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub impossible: bool,
    /// On the player's exclusion list and dealt on its seed: it holds
    /// filler only. The tracker dims it and leaves it out of its totals,
    /// and it still ticks (`fill::Filled::excluded`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub excluded: bool,
    /// Both ages have a copy of it, one check with Merge Child and Adult
    /// Checks on: either's take ticks it, by a Bool of the seed's own.
    #[serde(default, skip_serializing_if = "is_false")]
    pub shared: bool,
    /// The Bools its stand-ins set once taken, which tick it without the
    /// hook (`pickups::taken`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<String>,
    /// What holds it, for the map's icon. `None` in seeds from before it
    /// was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<kind::CheckKind>,
}

fn is_false(b: &bool) -> bool {
    !b
}

impl Spot {
    pub fn new(p: &Placement, names: &SeedNames) -> Self {
        let area = &p.check.area;
        Self {
            hash: p.check.hash,
            area: area.to_string(),
            holder: p.check.holder.clone(),
            vanilla: p.check.item.to_string(),
            item: p.item.to_string(),
            area_name: names.area(area),
            chest_name: chest_name(names.item(&p.check.item), &p.check.holder),
            item_name: names.dealt(&p.item),
            kind: Some(kind::of(p.check)),
            ..Default::default()
        }
    }

    /// `Area: place -> item`.
    pub fn line(&self) -> String {
        format!("{}: {} -> {}", self.area_name, self.name(), self.got())
    }

    /// Its item's name, then "(given at start)" for a check the opening
    /// gives.
    pub fn got(&self) -> String {
        match self.given {
            true => format!("{} (given at start)", self.item_name),
            false => self.item_name.clone(),
        }
    }

    /// Its hand-written name, else the place, else what it held in the
    /// vanilla game.
    pub fn name(&self) -> &str {
        [&self.custom, &self.place, &self.chest_name]
            .into_iter()
            .find(|n| !n.is_empty())
            .map_or("", String::as_str)
    }

    /// Readable ids for names a seed from before they were kept is missing.
    pub fn fill_names(&mut self) {
        if self.area_name.is_empty() {
            self.area_name = pretty(&self.area);
        }
        if self.chest_name.is_empty() {
            self.chest_name = chest_name(pretty(&self.vanilla), &self.holder);
        }
        if self.item_name.is_empty() {
            self.item_name = pretty(&self.item);
        }
    }
}

/// What the check held in the vanilla game, plus "(big)" for a big chest
/// or a gift's giver. A shop slot is its shop and number.
fn chest_name(vanilla: String, holder: &str) -> String {
    if shops::is_holder(holder) {
        return holder.to_owned();
    }
    if gifts::is_giver(holder) {
        return format!("{vanilla} ({holder})");
    }
    match checks::is_big(holder) {
        true => vanilla + " (big)",
        false => vanilla,
    }
}

/// What kind of way a shuffled [`Door`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
pub enum DoorKind {
    #[default]
    Dungeon,
    Overworld,
    /// A door into a dungeon boss's room, or the way back out.
    Boss,
}

/// A shuffled door and what's behind it: a dungeon door and its dungeon,
/// or any other way and the arrival it takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Door {
    /// The door, by `--door`'s id: the dungeon behind it in vanilla.
    pub id: String,
    /// Where the door stands, by name.
    pub area: String,
    /// The dungeon behind it in vanilla, by name.
    pub vanilla: String,
    /// The dungeon behind it in this seed: its id, then its name. For a
    /// way that isn't a dungeon door, the exit whose arrival it takes, by
    /// id, and that arrival by name.
    pub dungeon: String,
    pub dungeon_name: String,
    /// Dungeon for a report from before other kinds shuffled.
    #[serde(default)]
    pub kind: DoorKind,
    /// The Bool its target sets as Link arrives, which reveals it. Empty in
    /// a report from before every target revealed: its dungeon's Bool.
    #[serde(default)]
    pub flag: String,
}

impl Door {
    /// `Area, Dungeon door` for a dungeon door, `Area to Where` for any
    /// other way.
    pub fn name(&self) -> String {
        match self.kind {
            DoorKind::Dungeon => format!("{}, {} door", self.area, self.vanilla),
            DoorKind::Overworld | DoorKind::Boss => {
                format!("{} to {}", self.area, self.vanilla)
            }
        }
    }
}
