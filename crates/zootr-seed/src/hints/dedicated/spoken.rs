//! How a dedicated hint is written into the game's text: each line's
//! frame filled in for its archive's language, with the place said as the
//! game's English says it, laid onto the line the hint takes over.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{Msbt, Part, messages, replace_file};
use roead::sarc::Sarc;

use super::super::Place;
use super::super::{PAGE, door, fits, item_word, paged, word};
use super::{At, Dedicated, Line, Names};
use crate::known::{ItemName, Name, area, field};
use crate::names::{AREAS, ITEMS, pretty};
use crate::text;

/// The archive `data` (at `rel`) with each dedicated hint's vanilla line
/// replaced by this seed's answer, in the frame its language gets. `labels`
/// maps each item to its name's label.
pub(crate) fn spoken(
    data: &[u8],
    rel: &str,
    hints: &[Dedicated],
    labels: &HashMap<ItemName, String>,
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
        let ours: Vec<&Dedicated> = hints.iter().filter(|h| h.spec.file == file).collect();
        for hints in ours.chunk_by(|a, b| a.line.at == b.line.at) {
            let line = (hints.iter())
                .map(|h| reads(h, (&pouch, &areas), labels, text::is_english(rel)))
                .collect::<Vec<_>>()
                .join("\n\n");
            let at = label(file, hints[0].line.at);
            let (mut parts, rest) = match hints[0].line.at {
                At::After(_) => (whole(&msbt, &at)?, line),
                _ => kept(&msbt, &at, &line)?,
            };
            parts.extend(paged(&msbt, &rest));
            msbt.set(&at, &parts)?;
        }
        data = replace_file(&data, &path, &msbt.to_binary())?;
    }
    Ok(data)
}

/// The game's whole line at `label`, and the break to a page after it.
fn whole(msbt: &Msbt, label: &str) -> Result<Vec<Part>> {
    let mut parts = msbt.get(label)?.unwrap_or_default();
    parts.push(msbt.tag(PAGE.0, PAGE.1));
    Ok(parts)
}

/// What our `line` keeps of the game's line at `label`, and the rest of
/// it still to page. The tags the game's line opens with stay, so the
/// speaker sounds as the game has him (Mido's call-out, a cursed son's
/// groan). Where our first page says the game's first page word for word,
/// that whole page stays, its colours with it (Mido's "Mr. No Fairy").
fn kept(msbt: &Msbt, label: &str, line: &str) -> Result<(Vec<Part>, String)> {
    let parts = msbt.get(label)?.unwrap_or_default();
    let page = msbt.tag(PAGE.0, PAGE.1);
    let first: Vec<Part> = parts.iter().take_while(|p| **p != page).cloned().collect();
    let words: String = (first.iter())
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.as_str()),
            Part::Tag(_) => None,
        })
        .collect();
    if let Some((head, rest)) = line.split_once("\n\n")
        && head == words
    {
        let mut first = first;
        first.push(page);
        return Ok((first, rest.to_owned()));
    }
    Ok((opening(&parts), line.to_owned()))
}

/// The tags `parts` open with, before their first word.
fn opening(parts: &[Part]) -> Vec<Part> {
    (parts.iter())
        .take_while(|p| matches!(p, Part::Tag(_)))
        .cloned()
        .collect()
}

/// The label a line's text lives under in `file`'s message file.
fn label(file: &Name, at: At) -> String {
    match at {
        At::Label(label) | At::After(label) => label.to_owned(),
        At::Scene(part) | At::Subtitle(part) => format!("{file}_{part}"),
    }
}

/// A dedicated hint's message file, in an archive.
fn message(file: &Name) -> String {
    format!("EventFlowMsg/{file}.msbt")
}

/// The areas the game's English names with "the" in front, as its own
/// lines do: "the Lost Woods", "the Fire Temple", "the Great Deku Tree".
const THE: &[&Name] = &[
    area::BOTTOM_OF_THE_WELL.name(),
    area::DESERT_COLOSSUS.name(),
    area::DREAM_WORLD.name(),
    area::FIRE_TEMPLE.name(),
    area::FOREST_TEMPLE.name(),
    area::GERUDO_TRAINING_GROUND.name(),
    area::GRAVEYARD.name(),
    area::HOUNTED_WASTELAND.name(),
    area::ICE_CAVERN.name(),
    area::INSIDE_THE_DEKU_TREE.name(),
    area::LOST_WOOD.name(),
    area::SACRED_FOREST_MEADOW.name(),
    area::SHADOW_TEMPLE.name(),
    area::SPIRIT_TEMPLE.name(),
    field::TIME_TEMPLE,
    area::WATER_TEMPLE.name(),
    area::ZORA_RIVER.name(),
];

/// Where something is in English: area `label`, named `name`, with the
/// preposition and article its name takes. A name that says "Inside"
/// already, and the Great Deku Tree, are gone inside.
pub(crate) fn whereabouts(label: &str, name: &str) -> String {
    let inside = *area::INSIDE_THE_DEKU_TREE == *label;
    let at = if inside { "inside" } else { "in" };
    phrase(label, name, at, "inside")
}

/// Area `label`, named `name`, after `prep` and its article, or after
/// `into` in place of the "Inside" its name already says.
pub(crate) fn phrase(label: &str, name: &str, prep: &str, into: &str) -> String {
    match name.strip_prefix("Inside ") {
        Some(rest) => format!("{into} {rest}"),
        None => format!("{prep} {}{name}", article(label)),
    }
}

/// The article the English name of area `label` takes: "the " or nothing.
pub(crate) fn article(label: &str) -> &'static str {
    match THE.iter().any(|n| **n == *label) {
        true => "the ",
        false => "",
    }
}

/// The line `hint` reads in an archive naming items and areas by `words`
/// (its pouch's and its areas'), English when `english`. Another world's
/// place and another player's item read as AP names them, in every
/// language.
fn reads(
    hint: &Dedicated,
    (pouch, areas): (&HashMap<String, String>, &HashMap<String, String>),
    labels: &HashMap<ItemName, String>,
    english: bool,
) -> String {
    let item = (hint.named.clone()).unwrap_or_else(|| item_word(pouch, labels, &hint.item));
    let place = match (&hint.place, english) {
        // A dedicated hint never tells of a way: one reads as its area.
        (
            Place::Area(id)
            | Place::Check { area: id, .. }
            | Place::Way(door::Way { from: id, .. }),
            english,
        ) => {
            let area = word(areas, id).unwrap_or_else(|| pretty(id));
            if english {
                whereabouts(id, &area)
            } else {
                area
            }
        }
        (Place::Words(words), true) => format!("at {words}"),
        (Place::Words(words), false) => words.clone(),
    };
    let said = voiced(hint.line, &item, &place, english);
    // A subtitle never turns its page, and another world's place can be long:
    // then it's the names alone, on both its lines.
    match (hint.line.at, &hint.place) {
        (At::Subtitle(_), Place::Words(words)) if !fits(&said) => format!("{item}: {words}"),
        _ => said,
    }
}

/// The line a dedicated hint reads: our frame filled in for an English
/// archive, and the names it answers with, alone, everywhere else. `place`
/// is [`whereabouts`]' phrase in English and the area's name elsewhere.
fn voiced(line: &Line, item: &str, place: &str, english: bool) -> String {
    match (english, line.names) {
        (true, _) => line.frame.replace("{item}", item).replace("{where}", place),
        (false, Names::What(_)) => item.to_owned(),
        (false, _) => format!("{item}:\n{place}"),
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
    use super::super::tests::*;
    use super::super::{DIARY, SPECS};
    use super::*;
    use crate::altar as altar_lines;
    use crate::boss_doors;
    use crate::game::dev_dump;
    use crate::generate::Spot;
    use crate::keys::KeyModes;
    use crate::known::{actor, item};
    use crate::mido;
    use crate::progressive::Lines;
    use crate::settings::{BossKeys, NewGame, Setting, Words};
    use crate::trial_doors;
    use ounce_romfs::Romfs;

    #[test]
    fn the_altar_frame_names_the_item_and_where_it_is() {
        let line = &altar().lines[4];
        assert_eq!(
            voiced(line, "Forest Medallion", "in Lake Hylia", true),
            "The Forest Medallion waits in Lake Hylia."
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
        assert_eq!(at(area::KOKIRI_FOREST, "Kokiri Forest"), "in Kokiri Forest");
        assert_eq!(
            at(area::SPIRIT_TEMPLE, "Spirit Temple"),
            "in the Spirit Temple"
        );
        assert_eq!(
            at(field::TIME_TEMPLE, "Temple of Time"),
            "in the Temple of Time"
        );
        assert_eq!(
            at(area::INSIDE_GANON_CASTLE, "Inside Ganondorf's Castle"),
            "inside Ganondorf's Castle"
        );
        assert_eq!(
            at(area::INSIDE_THE_DEKU_TREE, "Great Deku Tree"),
            "inside the Great Deku Tree"
        );
    }

    /// Every English frame, filled with a long item and a long place, keeps
    /// each page to two lines of [`crate::hints::WIDEST`]: no hint's
    /// sentence runs onto a page of its own.
    #[test]
    fn every_frame_fits_its_pages() {
        let place = "in the Gerudo Proving Grounds";
        for line in SPECS.iter().flat_map(|s| s.lines) {
            let text = voiced(line, "Shadow Medallion", place, true);
            if matches!(line.at, At::Subtitle(_)) {
                assert!(
                    !text.contains("\n\n"),
                    "a subtitle shows one page: {text:?}"
                );
            }
            for page in text.split("\n\n") {
                let lines: Vec<_> = page.lines().flat_map(crate::hints::wrapped).collect();
                assert!(lines.len() <= crate::hints::PER_PAGE, "{text:?}");
            }
        }
    }

    /// A subtitle never turns its page, and another world's place may be
    /// longer than its frame leaves room for.
    #[test]
    fn a_subtitle_shows_a_long_place_whole() {
        let place = "Gerudo Training Ground Red Rupee (20) Chest 2 (Fake Player)";
        let none = (&HashMap::new(), &HashMap::new());
        for spec in SPECS {
            for line in spec.lines {
                let hint = Dedicated {
                    spec,
                    line,
                    item: *item::ARROW_LIGHT,
                    named: Some("Progressive Ocarina".into()),
                    place: Place::Words(place.into()),
                    hash: None,
                };
                for english in [true, false] {
                    let said = reads(&hint, none, &HashMap::new(), english);
                    if !matches!(line.at, At::Subtitle(_)) {
                        continue;
                    }
                    assert!(crate::hints::fits(&said), "{said:?}");
                    assert!(said.contains(place), "{said:?}");
                    assert!(said.contains("Progressive Ocarina"), "{said:?}");
                }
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

    /// The archive at `rel` with the lines we add for a hint to take over.
    fn with_ours(romfs: &Romfs, rel: &str) -> Vec<u8> {
        let data = romfs.read(rel).unwrap();
        let game = NewGame::default();
        let ours = [
            trial_doors::captions(),
            boss_doors::captions(&game),
            mido::captions(),
            altar_lines::captions(),
        ];
        (ours.iter()).fold(data, |data, ours| text::copied(&data, rel, ours).unwrap())
    }

    /// A door's hint opens with the line it has without one.
    #[test]
    fn a_boss_door_s_hint_adds_to_its_own_line() {
        let ours = boss_doors::captions(&NewGame::default());
        let hint = spec(Setting::BossDoorHints);
        assert_eq!(hint.lines.len(), 2 * ours.new.len());
        for line in hint.lines {
            let At::Label(label) = line.at else {
                panic!("{:?} is no label", line.at)
            };
            let own = ours.new.iter().find(|l| l.label == label).unwrap();
            let text::Says::Text(says) = &own.says else {
                panic!("{} is no line of ours", own.label)
            };
            let (first, _) = line.frame.split_once("\n\n").unwrap();
            assert_eq!(first.replace('\n', " "), *says);
        }
    }

    #[test]
    fn every_dedicated_hint_takes_over_a_line_it_finds() {
        let Some(romfs) = dev_dump() else { return };
        for rel in text::archives(&romfs).unwrap() {
            let data = with_ours(&romfs, &rel);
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
    }

    #[test]
    fn the_diary_names_where_this_seeds_hookshot_is() {
        let Some(romfs) = dev_dump() else { return };
        let (_, answered) = diary();
        let name = crate::names::name_label(&romfs, item::HOOKSHOT).unwrap();
        let labels = HashMap::from([(*item::HOOKSHOT, name.unwrap())]);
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

    /// Each age's line keeps the game's words as its first page, then turns
    /// one for each of its items, in every language.
    #[test]
    fn the_altar_adds_a_page_for_each_of_an_ages_items() {
        let Some(romfs) = dev_dump() else { return };
        let on = Words::of([Setting::AltarHint]);
        let answered = dedicated(&altar_held(), &on);
        for rel in text::archives(&romfs).unwrap() {
            let data = with_ours(&romfs, &rel);
            let after = spoken(&data, &rel, &answered, &HashMap::new()).unwrap();
            let parts = |data: &[u8], label: &str| {
                let sarc = Sarc::new(data).unwrap();
                let msbt = Msbt::parse(sarc.get_data(&message(altar().file)).unwrap()).unwrap();
                let page = msbt.tag(PAGE.0, PAGE.1);
                (msbt.get(label).unwrap().unwrap(), page)
            };
            for (label, items) in [(altar_lines::STONES, 3), (altar_lines::MEDALLIONS, 6)] {
                let (game, page) = parts(&data, label);
                let (now, _) = parts(&after, label);
                assert_eq!(now[..game.len()], game[..], "{rel} {label}");
                let pages: Vec<_> = now[game.len()..].split(|p| *p == page).collect();
                // Nothing before the break that ends the game's page.
                assert!(pages[0].is_empty(), "{rel} {label}");
                assert_eq!(pages.len(), 1 + items, "{rel} {label}");
                if text::is_english(&rel) {
                    let said = |p: &&[Part]| matches!(p, [Part::Text(t)] if t.contains("waits"));
                    assert!(pages[1..].iter().all(said), "{pages:?}");
                }
            }
        }
    }

    #[test]
    fn the_reveal_frames_keep_the_speaker_s_own_line() {
        let zelda = &spec(Setting::ZeldaLightArrowsHint).lines[0];
        assert_eq!(
            voiced(zelda, "Light Arrows", "in the Spirit Temple", true),
            "The sacred light arrows are not mine to give.\nThey wait in the Spirit Temple."
        );
        let ganon = &spec(Setting::GanondorfHint).lines[0];
        assert_eq!(
            voiced(ganon, "Light Arrows", "in the Spirit Temple", true),
            "Prepare yourself, child. The light arrows\nin the Spirit Temple will not save you."
        );
        let oot = &spec(Setting::OcarinaOfTimeHint).lines[0];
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
                spec(Setting::OcarinaOfTimeHint).file,
                "Text_001_b",
                "In that moment, I knew I had to\nentrust the Ocarina of Time to you.",
            ),
            (
                spec(Setting::ZeldaLightArrowsHint).file,
                "Text_014_b",
                "I offer you the sacred light arrows!",
            ),
            (
                spec(Setting::GanondorfHint).file,
                "Text_028_b",
                "Prepare yourself, child.",
            ),
        ];
        for (file, part, line) in wrote {
            assert_eq!(said(&data, file, &label(file, At::Subtitle(part))), line);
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
                    assert!(now.replace('\n', " ").contains(" in "), "{now}");
                } else {
                    assert!(now.contains('\n'), "{now}");
                }
            }
        }
    }

    #[test]
    fn the_mido_and_biggoron_frames_keep_their_own_lines() {
        let mido = spec(Setting::MidoHint).lines[0];
        assert_eq!(
            voiced(&mido, "Kokiri Sword", "in the Lost Woods", true),
            "Stop right there, Mr. No Fairy!\n\nThe Kokiri Sword you need waits in the Lost Woods."
        );
        let biggoron = spec(Setting::BiggoronHint).lines[0];
        assert_eq!(
            voiced(
                &biggoron,
                "Biggoron Sword",
                "inside Ganondorf's Castle",
                true
            ),
            "The Biggoron Sword you ordered isn't heeere...\nIt waits inside Ganondorf's Castle."
        );
        assert_eq!(
            voiced(&biggoron, "Biggoron Sword", "Ganondorf's Castle", false),
            "Biggoron Sword:\nGanondorf's Castle"
        );
    }

    /// Both lines are one the game wrote, so each hint lands on the talk we
    /// read it in.
    #[test]
    fn each_sword_hint_takes_the_line_we_read_it_in() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        // The game's own line breaks fall mid-phrase, so each line is read
        // with the breaks taken back out.
        let flat = |s: &str| s.replace(['\n', ' '], "");
        let mido = spec(Setting::MidoHint).file;
        let took = label(mido, At::Label("Talk_00"));
        assert!(
            flat(&said(&data, mido, &took)).starts_with("Stoprightthere,Mr.NoFairy!"),
            "{took}"
        );
        let biggoron = spec(Setting::BiggoronHint).file;
        let took = label(biggoron, At::Label("Talk_312"));
        assert!(
            flat(&said(&data, biggoron, &took)).starts_with("Itmightbealittlebigforyouuu"),
            "{took}"
        );
    }

    /// Every dedicated hint on, each answered, rewrites its own line and
    /// nothing else.
    #[test]
    fn every_hint_together_rewrites_only_its_own_lines() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = with_ours(&romfs, &rel);
        let spots = (tokens())
            .into_iter()
            .chain(altar_held())
            .chain(diary().0)
            .chain(reveal())
            .chain(swords())
            .chain(theater())
            .chain(sun())
            .chain(boss_keys())
            .collect::<Vec<_>>();
        let mut on = token_settings();
        for id in [
            Setting::DampesDiary,
            Setting::AltarHint,
            Setting::ZeldaLightArrowsHint,
            Setting::GanondorfHint,
            Setting::OcarinaOfTimeHint,
            Setting::MidoHint,
            Setting::BiggoronHint,
            Setting::MaskShopHint,
            Setting::StoneBirdHint,
            Setting::TrialsNeedMedallions,
            Setting::BossDoorHints,
        ] {
            on.insert(id);
        }
        // The temples' boss keys on their rings, the castle's on its own: one
        // door of each kind.
        let keys = KeyModes::ringed().with_bosses(BossKeys::Rings);
        let answered = super::super::dedicated(&spots, &on, None, &[], Lines::default(), &keys);
        let whole = SPECS.iter().filter(|s| s.id != Setting::BossDoorHints);
        assert_eq!(
            answered.len(),
            whole.map(|s| s.lines.len()).sum::<usize>() + 2
        );
        let labels = HashMap::new();
        let after = spoken(&data, &rel, &answered, &labels).unwrap();
        // Each line reads as its frame, filled with this archive's own words.
        let (pouch, areas) = worded(&data, &rel).unwrap();
        let flat = |s: &str| s.replace(['\n', ' '], "");
        for hint in &answered {
            let took = label(hint.spec.file, hint.line.at);
            let want = reads(hint, (&pouch, &areas), &labels, true);
            let before = said(&data, hint.spec.file, &took);
            let now = said(&after, hint.spec.file, &took);
            // Wrapping and the page breaks split the frame's lines, so it's
            // read with the breaks taken back out.
            assert_ne!(now, before, "{}", hint.spec.id);
            // A shared line holds each of its answers.
            assert!(flat(&now).contains(&flat(&want)), "{}: {now}", hint.spec.id);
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
            opening(&msbt.get("Talk_00").unwrap().unwrap())
        };
        assert!(!tags(&data).is_empty(), "the game's line opens with a tag");
        assert_eq!(tags(&after), tags(&data));
    }

    /// Mido's first page is the game's own, so "Mr. No Fairy" keeps its
    /// colour, and our answer follows on the next page.
    #[test]
    fn mido_keeps_the_game_s_first_page_whole() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        let mut on = token_settings();
        on.insert(Setting::MidoHint);
        let answered = dedicated(&swords(), &on);
        let after = spoken(&data, &rel, &answered, &HashMap::new()).unwrap();
        let mido = spec(Setting::MidoHint).file;
        let parts = |data: &[u8]| {
            let sarc = Sarc::new(data).unwrap();
            let msbt = Msbt::parse(sarc.get_data(&message(mido)).unwrap()).unwrap();
            let page = msbt.tag(PAGE.0, PAGE.1);
            let parts = msbt.get("Talk_00").unwrap().unwrap();
            let at = parts.iter().position(|p| *p == page).unwrap();
            (parts[..at].to_vec(), parts[at + 1..].to_vec())
        };
        let (game, _) = parts(&data);
        let (ours, answer) = parts(&after);
        let tags = |p: &[Part]| p.iter().filter(|p| matches!(p, Part::Tag(_))).count();
        assert!(
            tags(&game) > opening(&game).len(),
            "the game colours a word"
        );
        assert_eq!(ours, game);
        assert!(
            matches!(&answer[..], [Part::Text(t)] if t.starts_with("The ")),
            "{answer:?}"
        );
    }

    /// The mask shop's sign holds both theater rewards, a page each, in every
    /// language, and one page when the seed shuffles only one.
    #[test]
    fn the_mask_shop_sign_gives_each_theater_reward_a_page() {
        let Some(romfs) = dev_dump() else { return };
        let on = Words::of([Setting::MaskShopHint]);
        let file = spec(Setting::MaskShopHint).file;
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let pages = |spots: &[Spot]| {
                let answered = dedicated(spots, &on);
                let after = spoken(&data, &rel, &answered, &HashMap::new()).unwrap();
                let sarc = Sarc::new(&after).unwrap();
                let msbt = Msbt::parse(sarc.get_data(&message(file)).unwrap()).unwrap();
                let page = msbt.tag(PAGE.0, PAGE.1);
                let parts = msbt.get("HrlCity_001").unwrap().unwrap();
                (parts.split(|p| *p == page))
                    .map(|p| format!("{p:?}"))
                    .collect::<Vec<_>>()
            };
            let both = pages(&theater());
            assert_eq!(both.len(), 2, "{rel} {both:?}");
            assert_ne!(both[0], both[1], "{rel}");
            if text::is_english(&rel) {
                assert!(both[0].contains("Skull Mask"), "{both:?}");
                assert!(both[1].contains("Mask of Truth"), "{both:?}");
            }
            assert_eq!(pages(&theater()[1..]).len(), 1, "{rel}");
        }
    }

    /// Each of the stone bird's lines keeps the hour it tells as its first
    /// page, its colour with it, in English. Every other language tells
    /// the song's place alone.
    #[test]
    fn the_stone_bird_tells_the_hour_then_where_the_sun_s_song_is() {
        let Some(romfs) = dev_dump() else { return };
        let on = Words::of([Setting::StoneBirdHint]);
        let answered = dedicated(&sun(), &on);
        let bird = spec(Setting::StoneBirdHint);
        let song = item::MELODY_SUN_SONG;
        let name = crate::names::name_label(&romfs, song).unwrap();
        let labels = HashMap::from([(*song, name.unwrap())]);
        let flat = |s: &str| s.replace(['\n', ' '], "");
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let after = spoken(&data, &rel, &answered, &labels).unwrap();
            let parts = |data: &[u8], label: &str| {
                let sarc = Sarc::new(data).unwrap();
                let msbt = Msbt::parse(sarc.get_data(&message(bird.file)).unwrap()).unwrap();
                let page = msbt.tag(PAGE.0, PAGE.1);
                (msbt.get(label).unwrap().unwrap(), page)
            };
            for line in bird.lines {
                let took = label(bird.file, line.at);
                let (game, page) = parts(&data, &took);
                let (now, _) = parts(&after, &took);
                assert_ne!(now, game, "{rel} {took}");
                if !text::is_english(&rel) {
                    continue;
                }
                let tags = |p: &[Part]| p.iter().filter(|p| matches!(p, Part::Tag(_))).count();
                assert!(tags(&game) > 0, "the game colours the hour");
                let at = now.iter().position(|p| *p == page).unwrap();
                assert_eq!(now[..at], game[..], "{took}");
                let answer = flat(&said(&after, bird.file, &took));
                let want = flat("The Sun's Song waits in the Fire Temple.");
                assert!(answer.ends_with(&want), "{answer}");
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

    /// No two dedicated hints take the same line. One hint's own lines may
    /// share it, a page each, and then they stand together.
    #[test]
    fn no_two_dedicated_hints_take_the_same_line() {
        let taken: Vec<(&Name, String)> = SPECS
            .iter()
            .flat_map(|s| {
                s.lines
                    .chunk_by(|a, b| a.at == b.at)
                    .map(|l| (s.file, label(s.file, l[0].at)))
            })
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
    fn another_worlds_place_and_item_read_as_archipelago_names_them() {
        let (_, mut answered) = diary();
        let hint = &mut answered[0];
        hint.place = Place::Words("Fake Pot 3 (Zelda)".into());
        hint.named = Some("Fake Gem for Zelda".into());
        let (none, labels) = (HashMap::new(), HashMap::new());
        let english = reads(hint, (&none, &none), &labels, true);
        let want =
            "Whoever reads this: my Fake Gem for Zelda\nwaits at Fake Pot 3 (Zelda). --Dampé";
        assert_eq!(english, want);
        let other = reads(hint, (&none, &none), &labels, false);
        assert_eq!(other, "Fake Gem for Zelda:\nFake Pot 3 (Zelda)");
    }

    #[test]
    fn a_dedicated_hint_calls_ruto_s_letter_by_its_own_name() {
        let (_, mut answered) = diary();
        let hint = &mut answered[0];
        hint.place = Place::Words("Fake Pot 3".into());
        hint.item = *item::BOTTLE_LETTER;
        hint.named = None;
        let (none, labels) = (HashMap::new(), HashMap::new());
        let other = reads(hint, (&none, &none), &labels, false);
        assert_eq!(other, "Ruto's Letter:\nFake Pot 3");
    }
}
