//! The hints the game says itself: each takes over one of its own lines
//! and names this seed's answer. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{Msbt, Part, messages, replace_file};
use roead::sarc::Sarc;

use super::{paged, word};
use crate::generate::Spot;
use crate::known::{Name, actor, flag, flow, item, map, scene};
use crate::names::{AREAS, ITEMS, pretty};
use crate::progressive::{LINES, Level};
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

/// How the message file names a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    /// The label as written, which is how an actor names its own talk.
    Label(&'static str),
    /// The label's own part. A cutscene names each of its lines for the
    /// cutscene, so its file's name goes in front.
    Scene(&'static str),
}

/// One line a hint takes over: what it answers and how we say it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub at: At,
    pub names: Names,
    /// The giver whose own check this line sits at. A hint whose answer is
    /// already at that check says nothing: the game's line is the true one.
    pub home: Option<&'static str>,
    /// Our English wording, `{item}` and `{where}` filled in. `{where}` is
    /// the place with its own preposition, as [`whereabouts`] says it. A
    /// blank line starts a page, so a hint never splits across two.
    pub frame: &'static str,
}

/// One hint the game says itself: its setting and the message file and
/// lines it takes over.
#[derive(Debug, PartialEq)]
pub struct Spec {
    /// Its setting id.
    pub id: &'static str,
    /// The message file it takes its lines from, named by its flow or by
    /// the actor or cutscene that speaks them.
    pub file: &'static Name,
    /// The lines it takes over.
    pub lines: &'static [Line],
}

/// Every dedicated hint, each beside its own setting.
///
/// The gold skulltula family is cured from the bottom up: the level module
/// keeps each cursed son while the token count is under his own threshold,
/// so the fifth son is freed at 10, the fourth at 20, the third at 30, the
/// second at 40 and the first at 50. Each says his own `Talk_00` while
/// cursed, before he's freed, which is when a token hint is worth reading.
///
/// The Temple of Time legend names each sage by where they woke, which says
/// which medallion that line hints for. The Light Medallion is Rauru's and
/// stays out of the legend.
pub const SPECS: &[Spec] = &[
    Spec {
        id: crate::settings::DAMPES_DIARY,
        file: DIARY,
        lines: &[Line {
            at: At::Label("Talk_02"),
            names: Names::Where(item::HOOKSHOT),
            home: None,
            frame: "Whoever reads this: my {item}\nwaits {where}. --Dampé",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_10,
        file: actor::NPC_SKULL_CHILD_005,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 10"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 10 tokens:\n{item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_20,
        file: actor::NPC_SKULL_CHILD_004,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 20"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 20 tokens:\n{item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_30,
        file: actor::NPC_SKULL_CHILD_003,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 30"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 30 tokens:\n{item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_40,
        file: actor::NPC_SKULL_CHILD_002,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 40"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 40 tokens:\n{item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_50,
        file: actor::NPC_SKULL_CHILD_001,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 50"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 50 tokens:\n{item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_100,
        file: actor::NPC_SKULL_DAD,
        lines: &[Line {
            at: At::Label("Talk_405"),
            names: Names::What("House of Skulltula: 100"),
            home: None,
            frame: "And one last gift for 100 tokens: {item}.",
        }],
    },
    Spec {
        id: crate::settings::ALTAR,
        file: scene::TIME_TEMPLE_0055,
        lines: &[
            Line {
                at: At::Scene("0006"),
                names: Names::Where(item::MEDAL_FOREST),
                home: None,
                frame: "\"One in the deep forest.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0007"),
                names: Names::Where(item::MEDAL_FIRE),
                home: None,
                frame: "\"One on the high mountain.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0008"),
                names: Names::Where(item::MEDAL_WATER),
                home: None,
                frame: "\"One beneath the vast lake.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0009"),
                names: Names::Where(item::MEDAL_SHADOW),
                home: None,
                frame: "\"One within the dark tomb.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0010"),
                names: Names::Where(item::MEDAL_SPIRIT),
                home: None,
                frame: "\"One upon the harsh sands.\n\nThe {item} waits {where}.",
            },
        ],
    },
    Spec {
        id: crate::settings::ZELDA_ARROWS,
        file: scene::TIME_TEMPLE_0125,
        lines: &[Line {
            at: At::Scene("Text_014_b"),
            names: Names::Where(item::ARROW_LIGHT),
            home: Some("Light Arrows"),
            frame: "The sacred light arrows are not mine to give.\nThey wait {where}.",
        }],
    },
    Spec {
        id: crate::settings::GANONDORF,
        file: scene::TIME_TEMPLE_0135,
        lines: &[Line {
            at: At::Scene("Text_028_b"),
            names: Names::Where(item::ARROW_LIGHT),
            home: Some("Light Arrows"),
            frame: "Prepare yourself, child.\n\nThe light arrows {where}\nwill not save you.",
        }],
    },
    Spec {
        id: crate::settings::OCARINA_TIME,
        file: scene::TIME_TEMPLE_0120,
        lines: &[Line {
            at: At::Scene("Text_001_b"),
            names: Names::Where(item::OCARINA_TIME),
            home: Some("Zelda"),
            frame: "I meant to entrust the Ocarina of Time to you.\nIt waits {where}.",
        }],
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

/// Every level a seed may deal for `item`, or none when it isn't a line.
/// An upgrade line is dealt as its first level, so the Fairy Ocarina is what
/// a seed places for the Ocarina of Time, read as `Progressive Ocarina`.
fn levels(item: &Name) -> &'static [Level] {
    (LINES.into_iter())
        .find(|l| (l.iter()).any(|(level, _)| *level == item))
        .unwrap_or(&[])
}

/// The spot one `spec` line answers for, as a [`Dedicated`].
fn answer(spots: &[Spot], spec: &'static Spec, line: &'static Line) -> Option<Dedicated> {
    let spot = match line.names {
        Names::Where(item) => {
            let levels = levels(item);
            (spots.iter()).find(|s| {
                s.item == item.get()
                    || (levels.iter()).any(|(level, _)| level.get() == s.item.as_str())
            })
        }
        Names::What(giver) => (spots.iter()).find(|s| s.holder == giver),
    }?;
    if line.home.is_some_and(|home| spot.holder == home) {
        return None;
    }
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
    // One read and one write per message file, however many lines it holds.
    let mut files: Vec<&Name> = Vec::new();
    for hint in hints {
        if !files.contains(&hint.spec.file) {
            files.push(hint.spec.file);
        }
    }
    for file in files {
        let path = message(file);
        let mut msbt = {
            let sarc = Sarc::new(&data).with_context(|| format!("reading {rel}"))?;
            let file = (sarc.get_data(&path)).with_context(|| format!("{rel} has no {path}"))?;
            Msbt::parse(file)?
        };
        for hint in hints.iter().filter(|h| h.spec.file == file) {
            let area = word(&areas, &hint.area).unwrap_or_else(|| pretty(&hint.area));
            let item = (labels.get(hint.item.as_str()))
                .and_then(|l| word(&pouch, l))
                .unwrap_or_else(|| pretty(&hint.item));
            let english = text::is_english(rel);
            let place = match english {
                true => whereabouts(&hint.area, &area),
                false => area,
            };
            let line = voiced(hint.line, &item, &place, english);
            let at = label(hint.spec.file, hint.line.at);
            let mut parts = opening(&msbt, &at)?;
            parts.extend(paged(&msbt, &line));
            msbt.set(&at, &parts)?;
        }
        data = replace_file(&data, &path, &msbt.to_binary())?;
    }
    Ok(data)
}

/// The tags `label`'s line opens with, before its first word: the voice
/// and the face its speaker says it with (Mido's call-out, a cursed son's
/// groan). Our line keeps them, so the speaker still sounds as the game has
/// him.
fn opening(msbt: &Msbt, label: &str) -> Result<Vec<Part>> {
    let parts = msbt.get(label)?.unwrap_or_default();
    Ok(parts
        .into_iter()
        .take_while(|p| matches!(p, Part::Tag(_)))
        .collect())
}

/// The label a line's text lives under in `file`'s message file.
fn label(file: &Name, at: At) -> String {
    match at {
        At::Label(label) => label.to_owned(),
        At::Scene(part) => format!("{file}_{part}"),
    }
}

/// A dedicated hint's message file, in an archive.
fn message(file: &Name) -> String {
    format!("EventFlowMsg/{file}.msbt")
}

/// The areas the game's English names with "the" in front, as its own
/// lines do: "the Lost Woods", "the Fire Temple", "the Great Deku Tree".
const THE: &[&Name] = &[
    flow::BOTTOM_OF_THE_WELL,
    flag::DESERT_COLOSSUS,
    map::DREAM_WORLD,
    flag::FIRE_TEMPLE,
    flag::FOREST_TEMPLE,
    flag::GERUDO_TRAINING_GROUND,
    flag::GRAVEYARD,
    flag::HOUNTED_WASTELAND,
    flag::ICE_CAVERN,
    flag::INSIDE_THE_DEKU_TREE,
    flag::LOST_WOOD,
    flow::SACRED_FOREST_MEADOW,
    flag::SHADOW_TEMPLE,
    flag::SPIRIT_TEMPLE,
    map::TIME_TEMPLE,
    flag::WATER_TEMPLE,
    flag::ZORA_RIVER,
];

/// Where something is in English: area `label`, named `name`, with the
/// preposition and article its name takes. A name that says "Inside"
/// already, and the Great Deku Tree, are gone inside.
fn whereabouts(label: &str, name: &str) -> String {
    if let Some(rest) = name.strip_prefix("Inside ") {
        return format!("inside {rest}");
    }
    let the = if THE.iter().any(|n| **n == *label) {
        "the "
    } else {
        ""
    };
    let inside = *flag::INSIDE_THE_DEKU_TREE == *label;
    format!("{} {the}{name}", if inside { "inside" } else { "in" })
}

/// The line a dedicated hint reads: our frame filled in for an English
/// archive, and the names it answers with, alone, everywhere else. `place`
/// is [`whereabouts`]' phrase in English and the area's name elsewhere.
fn voiced(line: &Line, item: &str, place: &str, english: bool) -> String {
    match (english, line.names) {
        (true, _) => line.frame.replace("{item}", item).replace("{where}", place),
        (false, Names::Where(_)) => format!("{item}:\n{place}"),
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

    /// The five medallions, each in its own area.
    fn medals() -> Vec<Spot> {
        // Each one placed somewhere other than its own sage's temple, so a
        // hint that followed the legend instead of the seed would show.
        let held = [
            (item::MEDAL_FOREST, flag::WATER_TEMPLE),
            (item::MEDAL_FIRE, flag::SPIRIT_TEMPLE),
            (item::MEDAL_WATER, flag::SHADOW_TEMPLE),
            (item::MEDAL_SHADOW, flag::FIRE_TEMPLE),
            (item::MEDAL_SPIRIT, flag::FOREST_TEMPLE),
        ];
        held.iter()
            .enumerate()
            .map(|(n, (item, area))| Spot {
                hash: 100 + n as u64,
                area: area.get().to_string(),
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
        for spec in SPECS
            .iter()
            .filter(|s| matches!(s.lines[0].names, Names::What(_)))
        {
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

    /// The altar's spec.
    fn altar() -> &'static Spec {
        SPECS
            .iter()
            .find(|s| s.id == crate::settings::ALTAR)
            .unwrap()
    }

    #[test]
    fn the_altar_hint_names_where_each_medallion_is() {
        needs_names!();
        let spots = medals();
        let on = BTreeSet::from([crate::settings::ALTAR.to_owned()]);
        let answered = dedicated(&spots, &on);
        assert_eq!(answered.len(), altar().lines.len());
        for line in altar().lines {
            let hint = (answered.iter()).find(|h| h.line.at == line.at).unwrap();
            let item = match line.names {
                Names::Where(item) => item,
                _ => panic!("{:?} names no item", line.at),
            };
            let spot = (spots.iter()).find(|s| s.item == item.get()).unwrap();
            assert_eq!(hint.item, item.get(), "{:?}", line.at);
            assert_eq!(hint.area, spot.area, "{:?}", line.at);
        }
        // The forest medallion sits in the Water Temple here, so the hint
        // followed this seed and not the legend's own home.
        let forest = (answered.iter())
            .find(|h| h.item == item::MEDAL_FOREST.get())
            .unwrap();
        assert_eq!(forest.area, flag::WATER_TEMPLE.get());
        // A Where hint keeps its medallions off the stones.
        assert_eq!(named(&answered).len(), 5);
        // Off, the legend says nothing, and neither does a seed with no
        // medallions in its pool.
        assert!(dedicated(&spots, &BTreeSet::new()).is_empty());
        assert!(dedicated(&tokens(), &on).is_empty());
    }

    #[test]
    fn the_altar_frame_keeps_the_legend_and_adds_the_place() {
        let line = &altar().lines[0];
        assert_eq!(
            voiced(line, "Forest Medallion", "in Lake Hylia", true),
            "\"One in the deep forest.\n\nThe Forest Medallion waits in Lake Hylia."
        );
        assert_eq!(
            voiced(line, "Forest Medallion", "Lake Hylia", false),
            "Forest Medallion:\nLake Hylia"
        );
    }

    #[test]
    fn the_diary_frame_names_the_item_and_where_it_is() {
        let spec = &SPECS[0];
        assert_eq!(
            voiced(&spec.lines[0], "Hookshot", "in Kokiri Forest", true),
            "Whoever reads this: my Hookshot\nwaits in Kokiri Forest. --Dampé"
        );
        assert_eq!(
            voiced(&spec.lines[0], "Hookshot", "Kokiri Forest", false),
            "Hookshot:\nKokiri Forest"
        );
    }

    #[test]
    fn a_place_takes_the_words_the_game_gives_it() {
        // Without a dump a label reads as its hash, which names no area.
        let Some(_) = dev_dump() else { return };
        let at = |label: &Name, name| whereabouts(label.get(), name);
        assert_eq!(at(flag::KOKIRI_FOREST, "Kokiri Forest"), "in Kokiri Forest");
        assert_eq!(
            at(flag::SPIRIT_TEMPLE, "Spirit Temple"),
            "in the Spirit Temple"
        );
        assert_eq!(
            at(map::TIME_TEMPLE, "Temple of Time"),
            "in the Temple of Time"
        );
        assert_eq!(
            at(flag::INSIDE_GANON_CASTLE, "Inside Ganondorf's Castle"),
            "inside Ganondorf's Castle"
        );
        assert_eq!(
            at(flag::INSIDE_THE_DEKU_TREE, "Great Deku Tree"),
            "inside the Great Deku Tree"
        );
    }

    /// Every English frame, filled with the longest names it can get, keeps
    /// each page to two lines of [`super::super::WIDEST`]: no hint's
    /// sentence runs onto a page of its own.
    #[test]
    fn every_frame_fits_its_pages() {
        let place = "in the Gerudo Proving Grounds";
        for line in SPECS.iter().flat_map(|s| s.lines) {
            let text = voiced(line, "Shadow Medallion", place, true);
            for page in text.split("\n\n") {
                let lines: Vec<_> = page.lines().flat_map(super::super::wrapped).collect();
                assert!(lines.len() <= super::super::PER_PAGE, "{text:?}");
            }
        }
    }

    #[test]
    fn a_token_frame_names_the_count_and_the_item() {
        let ten = &SPECS[1];
        assert_eq!(
            voiced(&ten.lines[0], "Megaton Wallet", "Kakariko Village", true),
            "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 10 tokens:\nMegaton Wallet."
        );
        // A token hint names an item and no place, so a language we can't
        // write speaks the item alone.
        assert_eq!(
            voiced(&ten.lines[0], "Megaton Wallet", "Kakariko Village", false),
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
        let taken: Vec<(&Name, String)> = SPECS
            .iter()
            .flat_map(|s| s.lines.iter().map(|l| (s.file, label(s.file, l.at))))
            .collect();
        for (file, name) in &taken {
            let twice = taken
                .iter()
                .filter(|t| t.0 == *file && &t.1 == name)
                .count();
            assert_eq!(twice, 1, "{file}:{name}");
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
                    let name = label(spec.file, line.at);
                    assert!(msbt.get(&name).unwrap().is_some(), "{rel} has no {name}");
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
        let legend = [
            "\"One in the deep forest.",
            "\"One on the high mountain.",
            "\"One beneath the vast lake.",
            "\"One within the dark tomb.",
            "\"One upon the harsh sands.",
        ];
        for (line, wrote) in altar().lines.iter().zip(legend) {
            let name = label(altar().file, line.at);
            assert_eq!(said(&data, altar().file, &name), wrote, "{name}");
        }
    }

    #[test]
    fn the_diary_names_where_this_seeds_hookshot_is() {
        let Some(romfs) = dev_dump() else { return };
        let (_, answered) = diary();
        let name = crate::names::name_label(&romfs, item::HOOKSHOT.get()).unwrap();
        let labels = HashMap::from([(item::HOOKSHOT.get(), name.unwrap())]);
        let want = voiced(&SPECS[0].lines[0], "Hookshot", "in Kokiri Forest", true);
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let took = label(SPECS[0].file, SPECS[0].lines[0].at);
            let before = said(&data, DIARY, &took);
            let after = said(
                &spoken(&data, &rel, &answered, &labels).unwrap(),
                DIARY,
                &took,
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

    /// The five legend lines, in every language, each naming its own
    /// medallion's place.
    #[test]
    fn the_altar_names_each_medallion_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let on = BTreeSet::from([crate::settings::ALTAR.to_owned()]);
        let answered = dedicated(&medals(), &on);
        assert_eq!(answered.len(), 5);
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let after = spoken(&data, &rel, &answered, &HashMap::new()).unwrap();
            for line in altar().lines {
                let took = label(altar().file, line.at);
                let before = said(&data, altar().file, &took);
                let now = said(&after, altar().file, &took);
                assert_ne!(now, before, "{rel} {took}");
                if text::is_english(&rel) {
                    assert!(now.contains("waits in the "), "{now}");
                } else {
                    assert!(now.contains('\n'), "{now}");
                }
            }
        }
    }

    /// The reveal's two items, each placed away from the check its line sits
    /// at.
    fn reveal() -> Vec<Spot> {
        vec![
            Spot {
                hash: 200,
                area: flag::SPIRIT_TEMPLE.to_string(),
                holder: "Spirit Temple: Armos Knights".to_string(),
                item: item::ARROW_LIGHT.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 201,
                area: flag::FOREST_TEMPLE.to_string(),
                holder: "Forest Temple: Well".to_string(),
                item: item::OCARINA_TIME.to_string(),
                ..Default::default()
            },
        ]
    }

    /// Every reveal hint's setting id.
    fn reveal_settings() -> BTreeSet<String> {
        [
            crate::settings::ZELDA_ARROWS,
            crate::settings::GANONDORF,
            crate::settings::OCARINA_TIME,
        ]
        .into_iter()
        .map(String::from)
        .collect()
    }

    /// The spec a setting belongs to.
    fn spec(id: &str) -> &'static Spec {
        SPECS.iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn the_reveal_hints_name_where_this_seeds_items_are() {
        let spots = reveal();
        let answered = dedicated(&spots, &reveal_settings());
        assert_eq!(answered.len(), 3);
        for hint in &answered {
            let want = if hint.item == item::ARROW_LIGHT.get() {
                flag::SPIRIT_TEMPLE.get()
            } else {
                flag::FOREST_TEMPLE.get()
            };
            assert_eq!(hint.area, want, "{}", hint.spec.id);
        }
        // Zelda and Ganondorf each answer for the same item.
        let arrows = (answered.iter())
            .filter(|h| h.item == item::ARROW_LIGHT.get())
            .count();
        assert_eq!(arrows, 2);
        // Off, none of them speak, and neither does a seed holding neither.
        assert!(dedicated(&spots, &BTreeSet::new()).is_empty());
        let none = Spot {
            item: item::HAMMER.to_string(),
            ..spots[0].clone()
        };
        assert!(dedicated(&[none], &reveal_settings()).is_empty());
        // Each one keeps its item off the stones.
        assert_eq!(
            named(&answered),
            BTreeSet::from([item::ARROW_LIGHT.get(), item::OCARINA_TIME.get()])
        );
    }

    /// A fill never deals an upgrade line as anything but its first level, so
    /// no seed ever places the Ocarina of Time itself. The hint follows the
    /// line and names the copy this seed actually holds.
    #[test]
    fn the_ocarina_hint_follows_the_progressive_line() {
        let spots = vec![Spot {
            hash: 202,
            area: flag::WATER_TEMPLE.to_string(),
            holder: "Water Temple: Longshot Chest".to_string(),
            item: item::OCARINA_FAIRY.to_string(),
            ..Default::default()
        }];
        let on = BTreeSet::from([crate::settings::OCARINA_TIME.to_string()]);
        let answered = dedicated(&spots, &on);
        assert_eq!(answered.len(), 1, "the ocarina line's first level answers");
        assert_eq!(answered[0].item, item::OCARINA_FAIRY.get());
        assert_eq!(answered[0].area, flag::WATER_TEMPLE.get());
        assert_eq!(
            named(&answered),
            BTreeSet::from([item::OCARINA_FAIRY.get()])
        );
    }

    /// A hint whose item is already at the check its own line sits at says
    /// nothing: the game's line is the true one there.
    #[test]
    fn a_reveal_hint_at_its_own_check_says_nothing() {
        let spots = vec![
            Spot {
                hash: 300,
                area: flag::MARKET.to_string(),
                holder: "Light Arrows".to_string(),
                item: item::ARROW_LIGHT.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 301,
                area: flag::HYRULE_FIELD.to_string(),
                holder: "Zelda".to_string(),
                item: item::OCARINA_TIME.to_string(),
                ..Default::default()
            },
        ];
        assert!(dedicated(&spots, &reveal_settings()).is_empty());
        // Away from home, the same seed speaks.
        let away = (spots.into_iter())
            .map(|mut s| {
                s.holder = "Gerudo Fortress: Bridge".to_string();
                s
            })
            .collect::<Vec<_>>();
        assert_eq!(dedicated(&away, &reveal_settings()).len(), 3);
    }

    #[test]
    fn the_reveal_frames_keep_the_speaker_s_own_line() {
        let zelda = &spec(crate::settings::ZELDA_ARROWS).lines[0];
        assert_eq!(
            voiced(zelda, "Light Arrows", "in the Spirit Temple", true),
            "The sacred light arrows are not mine to give.\nThey wait in the Spirit Temple."
        );
        let ganon = &spec(crate::settings::GANONDORF).lines[0];
        assert_eq!(
            voiced(ganon, "Light Arrows", "in the Spirit Temple", true),
            "Prepare yourself, child.\n\nThe light arrows in the Spirit Temple\nwill not save you."
        );
        let oot = &spec(crate::settings::OCARINA_TIME).lines[0];
        assert_eq!(
            voiced(oot, "Ocarina of Time", "in the Forest Temple", true),
            "I meant to entrust the Ocarina of Time to you.\nIt waits in the Forest Temple."
        );
        // A language we can't write names the item and the place.
        assert_eq!(
            voiced(oot, "Ocarina of Time", "Forest Temple", false),
            "Ocarina of Time:\nForest Temple"
        );
    }

    /// Each reveal line is one the game wrote, so a hint lands on the talk we
    /// read it in.
    #[test]
    fn each_reveal_hint_takes_the_line_we_read_it_in() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        let wrote = [
            (
                spec(crate::settings::OCARINA_TIME).file,
                "Text_001_b",
                "In that moment, I knew I had to\nentrust the Ocarina of Time to you.",
            ),
            (
                spec(crate::settings::ZELDA_ARROWS).file,
                "Text_014_b",
                "I offer you the sacred light arrows!",
            ),
            (
                spec(crate::settings::GANONDORF).file,
                "Text_028_b",
                "Prepare yourself, child.",
            ),
        ];
        for (file, part, line) in wrote {
            assert_eq!(said(&data, file, &label(file, At::Scene(part))), line);
        }
    }

    /// The reveal's three lines, in every language.
    #[test]
    fn the_reveal_hints_speak_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let answered = dedicated(&reveal(), &reveal_settings());
        assert_eq!(answered.len(), 3);
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let after = spoken(&data, &rel, &answered, &HashMap::new()).unwrap();
            for hint in &answered {
                let took = label(hint.spec.file, hint.line.at);
                let before = said(&data, hint.spec.file, &took);
                let now = said(&after, hint.spec.file, &took);
                assert_ne!(now, before, "{rel} {took}");
                if text::is_english(&rel) {
                    assert!(now.contains(" in "), "{now}");
                } else {
                    assert!(now.contains('\n'), "{now}");
                }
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
        let spots = (tokens())
            .into_iter()
            .chain(medals())
            .chain(diary().0)
            .chain(reveal())
            .collect::<Vec<_>>();
        let mut on = token_settings();
        for id in [
            crate::settings::DAMPES_DIARY,
            crate::settings::ALTAR,
            crate::settings::ZELDA_ARROWS,
            crate::settings::GANONDORF,
            crate::settings::OCARINA_TIME,
        ] {
            on.insert(id.to_owned());
        }
        let answered = dedicated(&spots, &on);
        assert_eq!(
            answered.len(),
            SPECS.iter().map(|s| s.lines.len()).sum::<usize>()
        );
        let labels = HashMap::new();
        let after = spoken(&data, &rel, &answered, &labels).unwrap();
        // Each line reads as its frame, filled with this archive's own words.
        let (pouch, areas) = worded(&data, &rel).unwrap();
        let flat = |s: &str| s.replace(['\n', ' '], "");
        for hint in &answered {
            let took = label(hint.spec.file, hint.line.at);
            let item = (labels.get(hint.item.as_str()))
                .and_then(|l| word(&pouch, l))
                .unwrap_or_else(|| pretty(&hint.item));
            let area = word(&areas, &hint.area).unwrap_or_else(|| pretty(&hint.area));
            let want = voiced(hint.line, &item, &whereabouts(&hint.area, &area), true);
            let before = said(&data, hint.spec.file, &took);
            let now = said(&after, hint.spec.file, &took);
            // Wrapping and the page breaks split the frame's lines, so it's
            // read with the breaks taken back out.
            assert_ne!(now, before, "{}", hint.spec.id);
            assert_eq!(flat(&now), flat(&want), "{}: {now}", hint.spec.id);
        }
        // A line no hint takes keeps what the game wrote.
        let kept = (actor::NPC_SKULL_DAD, "Talk_00");
        assert_eq!(said(&after, kept.0, kept.1), said(&data, kept.0, kept.1));
    }

    /// A line that opens with its speaker's voice keeps it: the fourth
    /// son's groan before "Yeaaarrgh!".
    #[test]
    fn a_hint_keeps_the_tags_its_line_opens_with() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        let answered = dedicated(&tokens(), &token_settings());
        let after = spoken(&data, &rel, &answered, &HashMap::new()).unwrap();
        let son = actor::NPC_SKULL_CHILD_004;
        let tags = |data: &[u8]| {
            let sarc = Sarc::new(data).unwrap();
            let msbt = Msbt::parse(sarc.get_data(&message(son)).unwrap()).unwrap();
            opening(&msbt, "Talk_00").unwrap()
        };
        assert!(!tags(&data).is_empty(), "the game's line opens with a tag");
        assert_eq!(tags(&after), tags(&data));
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
