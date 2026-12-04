//! The hints the game says itself: each takes over one of its own lines
//! and names this seed's answer. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{Msbt, messages, replace_file};
use roead::sarc::Sarc;

use super::{paged, word};
use crate::generate::Spot;
use crate::known::{Name, actor, flow, item};
use crate::names::{AREAS, ITEMS, pretty};
use crate::text;

/// The diary whose page describes the gravekeeper's keepsake.
const DIARY: &Name = flow::DIARY_HYLIA_DAMPE_ADULT;

/// What one line answers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Names {
    /// Where this seed's copy of the item waits.
    Where(&'static Name),
    /// What this seed put at a gift's check, named by the giver the gifts
    /// table hands it over as.
    What(&'static str),
}

/// One line a hint takes over, and what it answers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub label: &'static str,
    pub names: Names,
}

/// One hint the game says itself: its setting, the message file and the
/// lines it takes over, and our wording.
#[derive(Debug, PartialEq)]
pub struct Spec {
    /// Its setting id.
    pub id: &'static str,
    /// The message file it takes its lines from, named by its flow or by
    /// the actor that speaks them.
    pub file: &'static Name,
    /// The lines it takes over.
    pub lines: &'static [Line],
    /// Our English wording, `{item}` and `{area}` filled in.
    pub frame: &'static str,
}

/// Every dedicated hint, each beside its own setting.
///
/// The gold skulltula family is cured from the bottom up: the level module
/// keeps each cursed son while the token count is under his own threshold,
/// so the fifth son is freed at 10, the fourth at 20, the third at 30, the
/// second at 40 and the first at 50. Each says his own `Talk_00` while
/// cursed, before he's freed, which is when a token hint is worth reading.
pub const SPECS: &[Spec] = &[
    Spec {
        id: crate::settings::DAMPES_DIARY,
        file: DIARY,
        lines: &[Line {
            label: "Talk_02",
            names: Names::Where(item::HOOKSHOT),
        }],
        frame: "Whoever reads this: the {item} I keep waits in {area}.\n--Dampé",
    },
    Spec {
        id: crate::settings::TOKEN_10,
        file: actor::NPC_SKULL_CHILD_005,
        lines: &[Line {
            label: "Talk_00",
            names: Names::What("House of Skulltula: 10"),
        }],
        frame: "Yeaaarrgh! I'm cursed!\nBring 10 tokens and my family will give you {item}.",
    },
    Spec {
        id: crate::settings::TOKEN_20,
        file: actor::NPC_SKULL_CHILD_004,
        lines: &[Line {
            label: "Talk_00",
            names: Names::What("House of Skulltula: 20"),
        }],
        frame: "Yeaaarrgh! I'm cursed!\nBring 20 tokens and my family will give you {item}.",
    },
    Spec {
        id: crate::settings::TOKEN_30,
        file: actor::NPC_SKULL_CHILD_003,
        lines: &[Line {
            label: "Talk_00",
            names: Names::What("House of Skulltula: 30"),
        }],
        frame: "Yeaaarrgh! I'm cursed!\nBring 30 tokens and my family will give you {item}.",
    },
    Spec {
        id: crate::settings::TOKEN_40,
        file: actor::NPC_SKULL_CHILD_002,
        lines: &[Line {
            label: "Talk_00",
            names: Names::What("House of Skulltula: 40"),
        }],
        frame: "Yeaaarrgh! I'm cursed!\nBring 40 tokens and my family will give you {item}.",
    },
    Spec {
        id: crate::settings::TOKEN_50,
        file: actor::NPC_SKULL_CHILD_001,
        lines: &[Line {
            label: "Talk_00",
            names: Names::What("House of Skulltula: 50"),
        }],
        frame: "Yeaaarrgh! I'm cursed!\nBring 50 tokens and my family will give you {item}.",
    },
    Spec {
        id: crate::settings::TOKEN_100,
        file: actor::NPC_SKULL_DAD,
        lines: &[Line {
            label: "Talk_405",
            names: Names::What("House of Skulltula: 100"),
        }],
        frame: "And one last gift for 100 tokens: {item}.",
    },
];

/// A [`Spec`] with this seed's answer: the item it names, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dedicated {
    pub spec: &'static Spec,
    pub line: &'static Line,
    pub item: String,
    pub area: String,
    /// The spot holding it.
    pub hash: u64,
}

/// Each dedicated hint whose setting is on, answered by `spots`. A hint
/// whose answer isn't in this seed says nothing.
pub fn dedicated(spots: &[Spot], on: &BTreeSet<String>) -> Vec<Dedicated> {
    SPECS
        .iter()
        .filter(|s| on.contains(s.id))
        .flat_map(|s| s.lines.iter().filter_map(|l| answer(spots, s, l)))
        .collect()
}

/// The spot one `spec` line answers for, as a [`Dedicated`].
fn answer(spots: &[Spot], spec: &'static Spec, line: &'static Line) -> Option<Dedicated> {
    let spot = match line.names {
        Names::Where(item) => (spots.iter()).find(|s| s.item == item.get()),
        Names::What(giver) => (spots.iter()).find(|s| s.holder == giver),
    }?;
    Some(Dedicated {
        spec,
        line,
        item: spot.item.clone(),
        area: spot.area.clone(),
        hash: spot.hash,
    })
}

/// The items a dedicated hint already named where it is, which no stone
/// names again. A hint naming what a check holds says no place, so it
/// leaves its item for the stones.
pub fn named(hints: &[Dedicated]) -> BTreeSet<&str> {
    hints
        .iter()
        .filter(|h| matches!(h.line.names, Names::Where(_)))
        .map(|h| h.item.as_str())
        .collect()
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
        let line = voiced(hint.spec, hint.line, &item, &area, text::is_english(rel));
        for label in hint.spec.lines.iter().map(|l| l.label) {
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
/// archive, and the names it answers with, alone, everywhere else.
fn voiced(spec: &Spec, line: &Line, item: &str, area: &str, english: bool) -> String {
    match (english, line.names) {
        (true, _) => spec.frame.replace("{item}", item).replace("{area}", area),
        (false, Names::Where(_)) => format!("{item}:\n{area}"),
        (false, Names::What(_)) => item.to_owned(),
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
    use crate::gifts;
    use crate::known::{actor, flag, item};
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

    /// The token counts, each reward holding its own item.
    fn tokens() -> Vec<Spot> {
        let held = [
            ("10", item::WALLET_MEDIUM),
            ("20", item::AGONY_STONE),
            ("30", item::WALLET_LARGE),
            ("40", item::BOMBCHU_BUNDLE_LARGE),
            ("50", item::HAMMER),
            ("100", item::BOOMERANG),
        ];
        held.iter()
            .enumerate()
            .map(|(n, (count, item))| Spot {
                hash: n as u64,
                area: flag::KAKARIKO_VILLAGE.to_string(),
                holder: format!("House of Skulltula: {count}"),
                item: item.get().to_string(),
                ..Default::default()
            })
            .collect()
    }

    /// Every token hint's setting id.
    fn token_settings() -> BTreeSet<String> {
        [
            crate::settings::TOKEN_10,
            crate::settings::TOKEN_20,
            crate::settings::TOKEN_30,
            crate::settings::TOKEN_40,
            crate::settings::TOKEN_50,
            crate::settings::TOKEN_100,
        ]
        .into_iter()
        .map(String::from)
        .collect()
    }

    #[test]
    fn the_diary_hint_follows_the_hookshot_and_its_own_setting() {
        needs_names!();
        let (spots, answered) = diary();
        assert_eq!(answered.len(), 1);
        assert_eq!(answered[0].item, item::HOOKSHOT.get());
        assert_eq!(answered[0].area, flag::KOKIRI_FOREST.get());
        assert_eq!(answered[0].hash, 7);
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
    fn each_token_hint_names_its_own_reward() {
        let spots = tokens();
        let answered = dedicated(&spots, &token_settings());
        assert_eq!(answered.len(), 6);
        for spec in SPECS.iter().skip(1) {
            let hint = answered.iter().find(|h| h.spec.id == spec.id).unwrap();
            let giver = match spec.lines[0].names {
                Names::What(giver) => giver,
                _ => panic!("{} names no giver", spec.id),
            };
            let want = (spots.iter()).find(|s| s.holder == giver).unwrap();
            assert_eq!(hint.item, want.item, "{}", spec.id);
            assert_eq!(hint.hash, want.hash, "{}", spec.id);
        }
        // Off, none of them speak.
        assert!(dedicated(&spots, &BTreeSet::new()).is_empty());
        // A reward out of this seed's shuffle leaves its hint silent.
        let one = dedicated(&spots[..2], &token_settings());
        assert_eq!(one.len(), 2);
    }

    /// A hint naming what a check holds says no place, so it names nothing
    /// the stones would repeat.
    #[test]
    fn a_token_hint_leaves_its_item_to_the_stones() {
        let answered = dedicated(&tokens(), &token_settings());
        assert!(named(&answered).is_empty());
    }

    #[test]
    fn the_diary_frame_names_the_item_and_where_it_is() {
        let spec = &SPECS[0];
        assert_eq!(
            voiced(spec, &spec.lines[0], "Hookshot", "Kokiri Forest", true),
            "Whoever reads this: the Hookshot I keep waits in Kokiri Forest.\n--Dampé"
        );
        assert_eq!(
            voiced(spec, &spec.lines[0], "Hookshot", "Kokiri Forest", false),
            "Hookshot:\nKokiri Forest"
        );
    }

    #[test]
    fn a_token_frame_names_the_count_and_the_item() {
        let ten = &SPECS[1];
        assert_eq!(
            voiced(
                ten,
                &ten.lines[0],
                "Megaton Wallet",
                "Kakariko Village",
                true
            ),
            "Yeaaarrgh! I'm cursed!\nBring 10 tokens and my family will give you Megaton Wallet."
        );
        // A token hint names an item and no place, so a language we can't
        // write speaks the item alone.
        assert_eq!(
            voiced(
                ten,
                &ten.lines[0],
                "Megaton Wallet",
                "Kakariko Village",
                false
            ),
            "Megaton Wallet"
        );
    }

    /// Each token hint's giver is still a gift the gifts table hands over.
    #[test]
    fn every_token_hint_names_a_gift_the_table_hands_over() {
        let givers = (gifts::checks())
            .into_iter()
            .map(|c| c.holder)
            .collect::<Vec<_>>();
        for spec in SPECS {
            for line in spec.lines {
                if let Names::What(giver) = line.names {
                    assert!(givers.iter().any(|g| g.as_str() == giver), "{giver}");
                }
            }
        }
    }

    /// No two dedicated hints take the same line.
    #[test]
    fn no_two_dedicated_hints_take_the_same_line() {
        let taken: Vec<(&Name, &str)> = SPECS
            .iter()
            .flat_map(|s| s.lines.iter().map(|l| (s.file, l.label)))
            .collect();
        for (file, label) in &taken {
            let twice = taken.iter().filter(|t| **t == (file, label)).count();
            assert_eq!(twice, 1, "{file}:{label}");
        }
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
                for line in spec.lines {
                    assert!(
                        msbt.get(line.label).unwrap().is_some(),
                        "{rel} has no {}",
                        line.label
                    );
                }
            }
        }
    }

    /// Each line we take over is one the game wrote, so a hint lands on the
    /// talk we read it in.
    #[test]
    fn each_dedicated_hint_takes_the_line_we_read_it_in() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        let sons = [
            actor::NPC_SKULL_CHILD_005,
            actor::NPC_SKULL_CHILD_004,
            actor::NPC_SKULL_CHILD_003,
            actor::NPC_SKULL_CHILD_002,
            actor::NPC_SKULL_CHILD_001,
        ];
        for son in sons {
            assert_eq!(
                said(&data, son, "Talk_00"),
                "Yeaaarrgh! I'm cursed!",
                "{son}"
            );
        }
        assert_eq!(
            said(&data, actor::NPC_SKULL_DAD, "Talk_405"),
            "And one last thing for you. Please, take it!"
        );
    }

    #[test]
    fn the_diary_names_where_this_seeds_hookshot_is() {
        let Some(romfs) = dev_dump() else { return };
        let (_, answered) = diary();
        let name = crate::names::name_label(&romfs, item::HOOKSHOT.get()).unwrap();
        let labels = HashMap::from([(item::HOOKSHOT.get(), name.unwrap())]);
        let want = voiced(
            &SPECS[0],
            &SPECS[0].lines[0],
            "Hookshot",
            "Kokiri Forest",
            true,
        );
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let label = SPECS[0].lines[0].label;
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

    /// Every dedicated hint on, each answered, rewrites its own line and
    /// nothing else.
    #[test]
    fn every_hint_together_rewrites_only_its_own_lines() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        let spots = (tokens()).into_iter().chain(diary().0).collect::<Vec<_>>();
        let mut on = token_settings();
        on.insert(crate::settings::DAMPES_DIARY.to_owned());
        let answered = dedicated(&spots, &on);
        assert_eq!(answered.len(), 7);
        let labels = HashMap::new();
        let after = spoken(&data, &rel, &answered, &labels).unwrap();
        for spec in SPECS {
            for line in spec.lines {
                let before = said(&data, spec.file, line.label);
                let now = said(&after, spec.file, line.label);
                assert_ne!(now, before, "{}", spec.id);
                // A frame longer than a line turns the page mid-name, so the
                // names are read with the breaks taken back out.
                let flat = |s: &str| s.replace(['\n', ' '], "");
                assert!(
                    flat(&now).contains(&flat(&answered_item(&answered, spec))),
                    "{}: {now}",
                    spec.id
                );
            }
        }
        // A line no hint takes keeps what the game wrote.
        let kept = (actor::NPC_SKULL_DAD, "Talk_00");
        assert_eq!(said(&after, kept.0, kept.1), said(&data, kept.0, kept.1));
    }

    /// The item `spec`'s hint names in this seed.
    fn answered_item(answered: &[Dedicated], spec: &'static Spec) -> String {
        let item = (answered.iter())
            .find(|h| h.spec.id == spec.id)
            .unwrap()
            .item
            .clone();
        crate::names::pretty(&item)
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
