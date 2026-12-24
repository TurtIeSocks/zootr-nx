//! The Status panel: Link's meters, gear, age and counters, each a save
//! value with the field it edits in.

use ounce_formats::Save;
use serde::Serialize;

use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, item};
use zootr_game::names;
use zootr_game::saved::{self, Saved, String64};
use zootr_game::savefile;
use zootr_game::value::{self, Input};
use zootr_ids::pouch::Pouch;
use zootr_ids::starting::{LIFE_PER_HEART, MOST_HEARTS};

/// The most hearts the game gives, in quarters.
const MAX_HEARTS: i32 = MOST_HEARTS * LIFE_PER_HEART;
/// [`LIFE_PER_HEART`], as a field counts it.
const QUARTERS: u32 = LIFE_PER_HEART as u32;

/// Where a field sits in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum StatusGroup {
    Meters,
    Gear,
    Age,
    Counters,
}

/// One value a choice field can take, and what it reads as.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StatusChoice {
    pub value: String,
    pub label: String,
}

/// One field of the panel.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StatusField {
    pub group: StatusGroup,
    pub label: String,
    pub hash: u32,
    pub input: Input,
    /// As the save holds it.
    pub value: String,
    pub choices: Vec<StatusChoice>,
    /// How many of the save's units make one shown: 4 for hearts, kept
    /// in quarters.
    pub per: u32,
    /// The most it takes, in the save's units.
    pub max: Option<i32>,
    /// Why the value looks wrong, without refusing it.
    pub warn: Option<String>,
}

/// What a field reads and how it's edited.
struct Spec {
    group: StatusGroup,
    label: &'static str,
    hash: u32,
    per: u32,
    /// For a choice of gear: each item and its label.
    gear: &'static [(&'static ItemName, &'static str)],
}

const fn number(group: StatusGroup, label: &'static str, id: Saved<saved::Int>, per: u32) -> Spec {
    Spec {
        group,
        label,
        hash: id.id(),
        per,
        gear: &[],
    }
}

const fn gear(
    label: &'static str,
    id: Saved<String64>,
    gear: &'static [(&'static ItemName, &'static str)],
) -> Spec {
    Spec {
        group: StatusGroup::Gear,
        label,
        hash: id.id(),
        per: 1,
        gear,
    }
}

const SWORDS: &[(&ItemName, &str)] = &[
    (item::WEAPON_SWORD_KOKIRI, "Kokiri Sword"),
    (item::WEAPON_SWORD_MASTER, "Master Sword"),
    (item::WEAPON_SWORD_GIANT, "Giant's Knife"),
    (item::WEAPON_SWORD_BIGGORON, "Biggoron's Sword"),
];
const SHIELDS: &[(&ItemName, &str)] = &[
    (item::WEAPON_SHIELD_DEKU, "Deku Shield"),
    (item::WEAPON_SHIELD_HYLIAN, "Hylian Shield"),
    (item::WEAPON_SHIELD_MIRROR, "Mirror Shield"),
];

use StatusGroup::*;

#[rustfmt::skip]
const FIELDS: &[Spec] = &[
    number(Meters, "Heart containers", saved::MAX_HEARTS, QUARTERS),
    number(Meters, "Health", saved::HEARTS, QUARTERS),
    number(Meters, "Magic meter", saved::MAX_MAGIC, 1),
    number(Meters, "Magic", saved::MAGIC, 1),
    number(Meters, "Rupees", saved::RUPEES, 1),
    gear("Sword", saved::SWORD, SWORDS),
    gear("Shield", saved::SHIELD, SHIELDS),
    gear("Tunic", saved::TUNIC, &[
        (item::ARMOR_ADULT_NORMAL, "Kokiri Tunic"),
        (item::ARMOR_ADULT_GORON, "Goron Tunic"),
        (item::ARMOR_ADULT_ZORA, "Zora Tunic"),
    ]),
    gear("Boots", saved::BOOTS, &[
        (item::ARMOR_ADULT_HEAVY_BOOT, "Iron Boots"),
        (item::ARMOR_ADULT_HOVER_BOOT, "Hover Boots"),
    ]),
    gear("Mask", saved::MASK, &[
        (item::ARMOR_CHILD_MASK_KEATON, "Keaton Mask"),
        (item::ARMOR_CHILD_MASK_SKULL, "Skull Mask"),
        (item::ARMOR_CHILD_MASK_SPOOKY, "Spooky Mask"),
        (item::ARMOR_CHILD_MASK_BUNNY, "Bunny Hood"),
        (item::ARMOR_CHILD_MASK_GORON, "Goron Mask"),
        (item::ARMOR_CHILD_MASK_ZORA, "Zora Mask"),
        (item::ARMOR_CHILD_MASK_GERUDO, "Gerudo Mask"),
        (item::ARMOR_CHILD_MASK_TRUTH, "Mask of Truth"),
    ]),
    gear("Ocarina", saved::OCARINA, &[
        (item::OCARINA_FAIRY, "Fairy Ocarina"),
        (item::OCARINA_TIME, "Ocarina of Time"),
    ]),
    gear("Other age's sword", saved::OTHER_SWORD, SWORDS),
    gear("Other age's shield", saved::OTHER_SHIELD, SHIELDS),
    number(Counters, "Giant's Knife hits left", saved::KNIFE_HITS, 1),
];

/// The most rupees `save`'s wallet holds.
pub(super) fn wallet_cap(pouch: &Pouch, save: &Save) -> Option<i32> {
    pouch.cap_of_bag(item::WALLET_SMALL, save)
}

/// Every field `save` holds, read from it, with `pouch` saying what the
/// wallet allows.
pub fn status(gd: &GameData, pouch: &Pouch, save: &Save) -> Vec<StatusField> {
    let read = |hash: u32| -> Option<(String, String)> {
        let e = save.get(hash)?;
        Some((
            e.kind.to_owned(),
            value::decode(gd, e.kind, save.element(e, 0)?),
        ))
    };
    let age = saved::CHILDHOOD.id();
    let mut out: Vec<StatusField> = FIELDS
        .iter()
        .filter_map(|spec| {
            let (kind, value) = read(spec.hash)?;
            let max = match spec.hash {
                h if h == saved::MAX_HEARTS.id() => Some(MAX_HEARTS),
                h if h == saved::HEARTS.id() => savefile::read(save, saved::MAX_HEARTS),
                h if h == saved::MAGIC.id() => savefile::read(save, saved::MAX_MAGIC),
                h if h == saved::RUPEES.id() => wallet_cap(pouch, save),
                _ => None,
            };
            let over = max
                .zip(value.parse::<i32>().ok())
                .is_some_and(|(m, v)| v > m);
            let warn = (over && spec.hash != saved::MAX_HEARTS.id()).then(|| {
                let what = match spec.hash == saved::RUPEES.id() {
                    true => "wallet",
                    false => "meter",
                };
                format!("More than the {what} holds")
            });
            let input = match spec.gear.is_empty() {
                true => value::input(&kind),
                false => Input::Choice,
            };
            Some(StatusField {
                group: spec.group,
                label: spec.label.into(),
                hash: spec.hash,
                input,
                choices: choices(spec.gear, &value),
                value,
                per: spec.per,
                max,
                warn,
            })
        })
        .collect();
    if let Some((_, value)) = read(age) {
        let choice = |value: &str, label: &str| StatusChoice {
            value: value.into(),
            label: label.into(),
        };
        out.push(StatusField {
            group: Age,
            label: "Age".into(),
            hash: age,
            input: Input::Choice,
            value,
            choices: vec![choice("true", "Child"), choice("false", "Adult")],
            per: 1,
            max: None,
            warn: None,
        });
    }
    out
}

/// None, then each piece of gear, then `now` if it's something else, so
/// the field always shows what the save holds.
fn choices(gear: &[(&ItemName, &str)], now: &str) -> Vec<StatusChoice> {
    if gear.is_empty() {
        return Vec::new();
    }
    let none = StatusChoice {
        value: String::new(),
        label: "None".into(),
    };
    let mut out: Vec<StatusChoice> = std::iter::once(none)
        .chain(gear.iter().map(|(a, label)| StatusChoice {
            value: a.to_string(),
            label: (*label).into(),
        }))
        .collect();
    if !out.iter().any(|c| c.value == now) {
        out.push(StatusChoice {
            value: now.into(),
            label: names::pretty(now),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save with Ints `(hash, value)` and String64 `(hash, text)`.
    fn save(ints: &[(u32, u32)], strings: &[(u32, &str)]) -> Save {
        let mut pairs = vec![(0, 2)];
        pairs.extend(ints);
        pairs.push((0, 16));
        pairs.extend(strings.iter().map(|&(h, _)| (h, 0)));
        let mut b = Save::fixture(&pairs);
        let first = b.len() - strings.len() * 8;
        for (i, (_, text)) in strings.iter().enumerate() {
            let at = b.len() as u32;
            b[first + i * 8 + 4..first + i * 8 + 8].copy_from_slice(&at.to_le_bytes());
            let mut t = text.as_bytes().to_vec();
            t.resize(64, 0);
            b.extend(t);
        }
        Save::parse(b).unwrap()
    }

    fn field<'a>(fields: &'a [StatusField], label: &str) -> &'a StatusField {
        fields.iter().find(|f| f.label == label).unwrap()
    }

    #[test]
    fn meters_read_in_their_units_and_warn_past_their_limit() {
        let gd = GameData::default();
        let save = save(
            &[
                (saved::MAX_HEARTS.id(), 12),
                (saved::HEARTS.id(), 16),
                (saved::MAX_MAGIC.id(), 48),
                (saved::MAGIC.id(), 10),
            ],
            &[],
        );
        let fields = status(&gd, &Pouch::default(), &save);
        let hearts = field(&fields, "Heart containers");
        assert_eq!(
            (hearts.value.as_str(), hearts.per, hearts.max),
            ("12", 4, Some(80))
        );
        let health = field(&fields, "Health");
        assert_eq!(health.max, Some(12));
        assert!(health.warn.is_some());
        assert_eq!(field(&fields, "Magic").warn, None);
        assert!(fields.iter().all(|f| f.label != "Rupees"));
    }

    #[test]
    fn gear_offers_none_each_piece_and_whatever_the_save_holds() {
        zootr_game::needs_names!();
        let gd = GameData::default();
        let save = save(
            &[],
            &[
                (saved::SWORD.id(), item::WEAPON_SWORD_MASTER.get()),
                (saved::BOOTS.id(), ""),
                (saved::SHIELD.id(), "Fake_Shield_Odd"),
            ],
        );
        let fields = status(&gd, &Pouch::default(), &save);
        let sword = field(&fields, "Sword");
        assert_eq!(sword.input, Input::Choice);
        assert_eq!(sword.value, item::WEAPON_SWORD_MASTER.get());
        assert_eq!(sword.choices.len(), 5);
        assert_eq!(field(&fields, "Boots").choices[0].label, "None");
        let shield = field(&fields, "Shield");
        assert_eq!(shield.choices.last().unwrap().value, "Fake_Shield_Odd");
    }
}
