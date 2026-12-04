//! The hints the game says itself: each takes over one of its own lines
//! and names this seed's answer. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{Msbt, messages, replace_file};
use roead::sarc::Sarc;

use super::{paged, word};
use crate::generate::Spot;
use crate::known::{Name, flow, item};
use crate::names::{AREAS, ITEMS, pretty};
use crate::text;

/// The diary whose page describes the gravekeeper's keepsake.
const DIARY: &Name = flow::DIARY_HYLIA_DAMPE_ADULT;

/// One hint the game says itself: its setting, the item it names, the
/// message file and the labels it takes over, and our wording.
#[derive(Debug, PartialEq)]
pub struct Spec {
    /// Its setting id.
    pub id: &'static str,
    /// The items it names, in the order it names them.
    pub items: &'static [&'static Name],
    /// The message file it takes a line from, by its flow's name.
    pub file: &'static Name,
    /// The labels it takes over, in the order the scene reads them.
    pub labels: &'static [&'static str],
    /// Our English wording, `{item}` and `{area}` filled in.
    pub frame: &'static str,
}

/// Every dedicated hint, each beside its own setting.
pub const SPECS: &[Spec] = &[Spec {
    id: crate::settings::DAMPES_DIARY,
    items: &[item::HOOKSHOT],
    file: DIARY,
    labels: &["Talk_02"],
    frame: "Whoever reads this: the {item} I keep waits in {area}.\n--Dampé",
}];

/// A [`Spec`] with this seed's answer: the item it names, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dedicated {
    pub spec: &'static Spec,
    pub item: String,
    pub area: String,
    /// The spot holding it, when this seed has one.
    pub hash: Option<u64>,
}

/// Each dedicated hint whose setting is on, answered by `spots`. A hint
/// whose item isn't in this seed says nothing.
pub fn dedicated(spots: &[Spot], on: &BTreeSet<String>) -> Vec<Dedicated> {
    SPECS
        .iter()
        .filter(|s| on.contains(s.id))
        .filter_map(|s| answer(spots, s))
        .collect()
}

/// The spot holding one of `spec`'s items, as a [`Dedicated`].
fn answer(spots: &[Spot], spec: &'static Spec) -> Option<Dedicated> {
    let spot = (spec.items.iter())
        .filter_map(|i| spots.iter().find(|s| s.item == i.get()))
        .next()?;
    Some(Dedicated {
        spec,
        item: spot.item.clone(),
        area: spot.area.clone(),
        hash: Some(spot.hash),
    })
}

/// The items a dedicated hint already named, which no stone names again.
pub fn named(hints: &[Dedicated]) -> BTreeSet<&str> {
    hints.iter().map(|h| h.item.as_str()).collect()
}
/// The archive `data` (at `rel`) with each dedicated hint's vanilla line
/// replaced by this seed's answer, in the frame its language gets. `labels`
/// maps each item to its name's label.
pub(crate) fn spoken(
    data: &[u8],
    rel: &str,
    hints: &[Dedicated],
    labels: &HashMap<&str, String>,
) -> Result<Vec<u8>> {
    let (pouch, areas) = worded(data, rel)?;
    let mut data = data.to_vec();
    for hint in hints {
        let path = message(hint.spec.file);
        let file = {
            let sarc = Sarc::new(&data).with_context(|| format!("reading {rel}"))?;
            (sarc.get_data(&path))
                .with_context(|| format!("{rel} has no {path}"))?
                .to_vec()
        };
        let mut msbt = Msbt::parse(&file)?;
        let area = word(&areas, &hint.area).unwrap_or_else(|| pretty(&hint.area));
        let item = (labels.get(hint.item.as_str()))
            .and_then(|l| word(&pouch, l))
            .unwrap_or_else(|| pretty(&hint.item));
        let line = voiced(hint.spec, &item, &area, text::is_english(rel));
        for label in hint.spec.labels {
            msbt.set(label, &paged(&msbt, &line))?;
        }
        data = replace_file(&data, &path, &msbt.to_binary())?;
    }
    Ok(data)
}

/// A dedicated hint's message file, in an archive.
fn message(file: &Name) -> String {
    format!("EventFlowMsg/{file}.msbt")
}

/// The line a dedicated hint reads: our frame filled in for an English
/// archive, and the two names alone everywhere else.
fn voiced(spec: &Spec, item: &str, area: &str, english: bool) -> String {
    match english {
        true => spec.frame.replace("{item}", item).replace("{area}", area),
        false => format!("{item}:\n{area}"),
    }
}

/// The archive's item names and area names, each by its label.
fn worded(data: &[u8], rel: &str) -> Result<(HashMap<String, String>, HashMap<String, String>)> {
    let sarc = Sarc::new(data).with_context(|| format!("reading {rel}"))?;
    let get = |path: &str| {
        sarc.get_data(path)
            .with_context(|| format!("{rel} has no {path}"))
    };
    Ok((messages(get(ITEMS)?)?, messages(get(AREAS)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::{flag, item};
    use ounce_formats::{Msbt, Part};
    use roead::sarc::Sarc;
    use std::collections::HashMap;

    /// A seed with the Hookshot in Kokiri Forest, and its diary hint.
    fn diary() -> (Vec<Spot>, Vec<Dedicated>) {
        let spots = vec![Spot {
            hash: 7,
            area: flag::KOKIRI_FOREST.to_string(),
            item: item::HOOKSHOT.to_string(),
            ..Default::default()
        }];
        let on = BTreeSet::from([crate::settings::DAMPES_DIARY.to_owned()]);
        (spots.clone(), dedicated(&spots, &on))
    }

    #[test]
    fn the_diary_hint_follows_the_hookshot_and_its_own_setting() {
        needs_names!();
        let (spots, answered) = diary();
        assert_eq!(answered.len(), 1);
        assert_eq!(answered[0].item, item::HOOKSHOT.get());
        assert_eq!(answered[0].area, flag::KOKIRI_FOREST.get());
        assert_eq!(answered[0].hash, Some(7));
        assert_eq!(named(&answered), BTreeSet::from([item::HOOKSHOT.get()]));
        // Off, it says nothing.
        assert!(dedicated(&spots, &BTreeSet::new()).is_empty());
        // And with the Hookshot out of the pool, its setting says nothing.
        let none = Spot {
            item: item::HAMMER.to_string(),
            ..spots[0].clone()
        };
        let on = BTreeSet::from([crate::settings::DAMPES_DIARY.to_owned()]);
        assert!(dedicated(&[none], &on).is_empty());
    }

    #[test]
    fn the_diary_frame_names_the_item_and_where_it_is() {
        let spec = &SPECS[0];
        assert_eq!(
            voiced(spec, "Hookshot", "Kokiri Forest", true),
            "Whoever reads this: the Hookshot I keep waits in Kokiri Forest.\n--Dampé"
        );
        assert_eq!(
            voiced(spec, "Hookshot", "Kokiri Forest", false),
            "Hookshot:\nKokiri Forest"
        );
    }

    #[test]
    fn every_dedicated_hint_takes_over_a_line_the_dump_has() {
        let Some(romfs) = dev_dump() else { return };
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let sarc = Sarc::new(&data).unwrap();
            for spec in SPECS {
                let path = message(spec.file);
                let Ok(msbt) = Msbt::parse(sarc.get_data(&path).unwrap()) else {
                    panic!("{rel} has no readable {path}");
                };
                for label in spec.labels {
                    assert!(msbt.get(label).unwrap().is_some(), "{rel} has no {label}");
                }
            }
        }
    }

    #[test]
    fn the_diary_names_where_this_seeds_hookshot_is() {
        let Some(romfs) = dev_dump() else { return };
        let (_, answered) = diary();
        let name = crate::names::name_label(&romfs, item::HOOKSHOT.get()).unwrap();
        let labels = HashMap::from([(item::HOOKSHOT.get(), name.unwrap())]);
        let want = voiced(&SPECS[0], "Hookshot", "Kokiri Forest", true);
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let label = SPECS[0].labels[0];
            let before = said(&data, DIARY, label);
            let after = said(
                &spoken(&data, &rel, &answered, &labels).unwrap(),
                DIARY,
                label,
            );
            assert_ne!(after, before, "{rel}");
            if text::is_english(&rel) {
                let flat = |s: &str| s.replace(['\n', ' '], "");
                assert_eq!(flat(&after), flat(&want), "{after}");
            } else {
                assert!(after.contains('\n'), "{after}");
            }
        }
    }

    #[test]
    fn no_dedicated_hint_leaves_the_page_as_the_game_wrote_it() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        assert_eq!(spoken(&data, &rel, &[], &HashMap::new()).unwrap(), data);
    }
    /// The text a label holds in the archive `data`, at message file `file`.
    fn said(data: &[u8], file: &Name, label: &str) -> String {
        let sarc = Sarc::new(data).unwrap();
        let path = message(file);
        let msbt = Msbt::parse(sarc.get_data(&path).unwrap()).unwrap();
        let parts = msbt.get(label).unwrap().unwrap();
        (parts.iter())
            .filter_map(|p| match p {
                Part::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
