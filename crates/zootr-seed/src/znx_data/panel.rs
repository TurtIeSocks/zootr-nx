//! The detail panel's data (znx menu spec, step 3), as lines of our
//! message file: `Dungeons` (each dungeon's area, its small key total and
//! counters, and the flags of its boss key, map, compass and reward),
//! `Stones` (the read flag of each stone and of each teller of a dedicated
//! hint, and the area each item it names is in), and the
//! names the panel shows once found: each reward's (`R<n>`) and each
//! hinted item's (`H<n>`).

use anyhow::Result;
use ounce_formats::murmur3;
use ounce_romfs::Romfs;
use zootr_hook::ui::znx::{
    self, Flag, HINT_ITEM, Label, MAX_AREAS, REWARD_NAME, encode_dungeon, encode_stone,
};

use super::data::{self, hook_flag, label};
use crate::boss_rewards;
use crate::dungeon::Dungeon;
use crate::gamedata::{GameData, got_flag};
use crate::generate::Spot;
use crate::gifts::Gift;
use crate::hints::{self, Dedicated, Hint};
use crate::keys::{self, IS_GET_BOSS_KEY, IS_GET_COMPASS, IS_GET_MAP, KeyModes, dungeon_flag};
use crate::known::{AreaName, ItemName};
use crate::seed_names::SeedNames;
use crate::settings::NewGame;
use crate::tracker::Tracker;

/// The area a hint naming no area on the page is given: none.
const NO_AREA: usize = MAX_AREAS;

/// The panel's lines for a seed's `spots` (their stand-ins' taken flags
/// on them), its stones' `hints` and those `spoken`, with the small keys
/// `new_game` deals.
pub fn lines(
    romfs: &Romfs,
    gd: &GameData,
    spots: &[Spot],
    (hints, spoken): (&[Hint], &[Dedicated]),
    new_game: &NewGame,
) -> Result<Vec<(String, String)>> {
    let (packs, modes) = (&new_game.packs, KeyModes::of(new_game));
    let tracker = Tracker::new(gd, spots)?;
    let (folders, _) = data::folders(spots);
    let rewards = || Dungeon::ALL.iter().map(|&d| reward(d));
    let items = (hints.iter().filter_map(|h| h.item.as_ref()))
        .chain(spoken.iter().map(|h| &h.item))
        .chain(rewards().flatten().map(|g| g.item));
    let names = SeedNames::load(romfs, items)?.packs(packs)?;

    let mut lines = vec![];
    let mut dungeons = String::new();
    let on_page = (Dungeon::ALL.iter().zip(rewards()))
        .filter_map(|(&d, r)| Some((d, *folders.get(&d.area())?, r)));
    for (i, (dungeon, area, gift)) in on_page.enumerate() {
        let (got, name) = match gift {
            Some(g) => match spots.iter().find(|s| s.hash == g.hash()) {
                // Dealt: whatever the seed put at the boss's check.
                Some(spot) => (ticks(&tracker, spot.hash), spot.item_name.clone()),
                None => (vec![bool_flag(&got_flag(g.item))], names.item(g.item)),
            },
            None => (vec![], String::new()),
        };
        if !got.is_empty() {
            lines.push((Label::new(REWARD_NAME, i as u32, 1).text().into(), name));
        }
        let held = |field| -> Vec<Flag> { vec![bool_flag(&dungeon_flag(dungeon.name(), field))] };
        let (boss, map) = (dungeon.boss_key(), dungeon.has_map());
        let none = vec![];
        encode_dungeon(
            &mut dungeons,
            area,
            small_keys(dungeon, &modes),
            [
                &if boss {
                    held(IS_GET_BOSS_KEY)
                } else {
                    none.clone()
                },
                &if map { held(IS_GET_MAP) } else { none.clone() },
                &if map { held(IS_GET_COMPASS) } else { none },
                &got,
            ],
        );
    }
    lines.push((label(znx::DUNGEONS), dungeons));

    let area_of = data::spot_areas(spots);
    let stones = hints::names(romfs)?;
    let mut text = String::new();
    // A hinted item is named as its check deals it: a progressive line's
    // level by its line.
    let dealt = |i: &ItemName| match spots
        .iter()
        .find(|s| s.item == i && !s.item_name.is_empty())
    {
        Some(spot) => spot.item_name.clone(),
        None => names.item(i),
    };
    let stones = hints::on_stones(&stones, hints, str::to_owned, dealt);
    let special = hints::special(spoken, spots, str::to_owned, dealt);
    // An entrance hint is none of its area's items.
    let read = (stones.iter()).map(|s| {
        (
            &s.name,
            s.way.is_none().then_some((&s.area, s.hash)),
            &s.item_name,
        )
    });
    let heard = (special.iter()).flat_map(|h| {
        h.says
            .iter()
            .map(|t| (&h.name, Some((&t.area, t.hash)), &t.item_name))
    });
    for (i, (name, at, item)) in read.chain(heard).enumerate() {
        let area = at.and_then(|(area, hash)| {
            (hash.and_then(|h| area_of.get(&h)))
                .or_else(|| folders.get(&AreaName::of(hints::area::folder(area))))
                .copied()
        });
        let read = murmur3(hints::read_flag(name));
        encode_stone(&mut text, read, area.unwrap_or(NO_AREA));
        let label = Label::new(HINT_ITEM, i as u32, 1).text().into();
        lines.push((label, item.clone()));
    }
    lines.push((label(znx::STONES), text));
    Ok(lines)
}

/// The reward gift of `dungeon`, if a boss there gives one.
fn reward(dungeon: Dungeon) -> Option<&'static Gift> {
    boss_rewards::givers().find(|g| *g.area == dungeon.area())
}

/// How many of a dungeon's small keys there are to find as `modes` deals
/// them, its spare counted, and the hashes of the Ints counting those
/// held and those found. None for a dungeon without keys.
fn small_keys(dungeon: Dungeon, modes: &KeyModes) -> (u8, [u32; 2]) {
    match modes.pool(dungeon) {
        0 => (0, [0; 2]),
        total => (
            total as u8,
            [keys::small_flag(dungeon), keys::found_flag(dungeon)].map(murmur3),
        ),
    }
}

fn bool_flag(name: &str) -> Flag {
    Flag::Bool(murmur3(name))
}

/// What ticks check `hash`, as the hook reads it.
fn ticks(tracker: &Tracker, hash: u64) -> Vec<Flag> {
    tracker.ticks(hash).map(hook_flag).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::game::dev_dump;
    use crate::hints::{Kind, Place};
    use crate::known::{area, field, item};
    use crate::progressive::Lines;
    use crate::saved::{Int, Saved};
    use crate::settings::{DungeonKeys, Setting, Words};
    use zootr_hook::ui::znx::{LINES, Line, Part, Reads};

    fn spot(hash: u64, area: &str, item: &str) -> Spot {
        Spot {
            hash,
            area: area.into(),
            item: item.into(),
            ..Spot::default()
        }
    }

    /// The panel the hook would show for area `area` with `set` flags,
    /// 3 of its keys found and 1 held.
    fn panel(lines: &BTreeMap<String, String>, area: usize, set: &[Flag]) -> Vec<Line> {
        let (d, s) = (&lines["Dungeons"], &lines["Stones"]);
        let mut out = [Line::Hint(0); LINES];
        let mut game = Game { set };
        let n = znx::lines((d.as_bytes(), s.as_bytes()), area, &mut game, &mut out);
        out[..n].to_vec()
    }

    /// A game with 3 of the Forest Temple's keys found and 1 held, whose
    /// `set` flags are set.
    struct Game<'a> {
        set: &'a [Flag],
    }

    impl Reads for Game<'_> {
        fn int(&mut self, id: Saved<Int>) -> u32 {
            let [held, found] = small_keys(Dungeon::ForestTemple, &KeyModes::default()).1;
            match id.id() {
                h if h == held => 1,
                h if h == found => 3,
                _ => 0,
            }
        }
        fn done(&mut self, flag: Flag) -> bool {
            self.set.contains(&flag)
        }
    }

    /// The total is every key there is to find, a spare with the rest.
    #[test]
    fn a_spared_dungeon_s_total_counts_its_spare_key() {
        let water = Dungeon::WaterTemple;
        let none = KeyModes::default();
        let spared = KeyModes::fixed(DungeonKeys::Anywhere).with_spare(true);
        assert_eq!(u32::from(small_keys(water, &none).0), water.keys());
        assert_eq!(u32::from(small_keys(water, &spared).0), water.keys() + 1);
        assert_eq!(small_keys(water, &spared).1, small_keys(water, &none).1);
    }

    #[test]
    fn a_dungeon_s_panel_reads_its_own_flags_and_its_read_hints() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let forest = area::FOREST_TEMPLE.get();
        let spots = [
            spot(1, forest, item::HOOKSHOT.get()),
            spot(2, "FakeHill", ""),
        ];
        let hints = [Hint {
            kind: Kind::Item,
            place: Place::Area(forest.into()),
            item: Some(*item::HOOKSHOT),
            hash: Some(1),
        }];
        let lines: BTreeMap<String, String> =
            lines(&romfs, &gd, &spots, (&hints, &[]), &NewGame::default())
                .unwrap()
                .into_iter()
                .collect();
        // A to Z, the hill then the forest, the one dungeon. Its reward isn't
        // dealt: the medallion's own flag says Link has it.
        let medal = bool_flag(&got_flag(item::MEDAL_FOREST));
        let map = bool_flag(&dungeon_flag(forest, IS_GET_MAP));
        let stone = bool_flag(&hints::read_flag(&hints::names(&romfs).unwrap()[0]));
        assert_eq!(
            panel(&lines, 1, &[medal, map, stone]),
            [
                Line::Keys {
                    held: 1,
                    found: 3,
                    total: 5
                },
                Line::Has(Part::BossKey, false),
                Line::Has(Part::Map, true),
                Line::Has(Part::Compass, false),
                Line::Reward(Some(0)),
                Line::Hint(0),
            ]
        );
        assert_eq!(lines["R0"], "Forest Medallion");
        assert_eq!(lines["H0"], "Hookshot");
        // Every stone repeats the one hint; only the read one shows.
        assert_eq!(lines["H39"], "Hookshot");
        assert_eq!(
            panel(&lines, 0, &[stone]),
            [],
            "the hill: no dungeon, no hint"
        );
    }

    /// A teller's hint shows under each area it names once it's heard, after
    /// the stones'.
    #[test]
    fn a_heard_hint_shows_under_its_items_area() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let spots = [
            spot(1, "FakeHill", item::STONE_FOREST.get()),
            spot(2, "FakeIsle", item::STONE_FIRE.get()),
        ];
        let new_game = NewGame::default();
        let on = Words::of([Setting::AltarHint]);
        let keys = KeyModes::of(&new_game);
        let spoken = hints::dedicated(&spots, &on, None, &[], Lines::default(), &keys);
        let lines: BTreeMap<_, _> = (lines(&romfs, &gd, &spots, (&[], &spoken), &new_game)
            .unwrap())
        .into_iter()
        .collect();
        let heard = bool_flag(&hints::read_flag(spoken[0].line.by.name));
        assert_eq!(panel(&lines, 0, &[]), []);
        assert_eq!(panel(&lines, 0, &[heard]), [Line::Hint(0)]);
        assert_eq!(panel(&lines, 1, &[heard]), [Line::Hint(1)]);
        assert_eq!(lines["H0"], "Kokiri Emerald");
    }

    /// A stone names the pause map's area. The page lists the Temple of
    /// Time's checks under the Market, whose maps it shares.
    #[test]
    fn a_barren_hint_shows_with_the_area_its_checks_are_listed_under() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let spots = [spot(1, area::MARKET.get(), "")];
        let hints = [Hint {
            kind: Kind::Barren,
            place: Place::Area(field::TIME_TEMPLE.to_string()),
            item: None,
            hash: None,
        }];
        let lines: BTreeMap<_, _> =
            (lines(&romfs, &gd, &spots, (&hints, &[]), &NewGame::default()).unwrap())
                .into_iter()
                .collect();
        let stone = bool_flag(&hints::read_flag(&hints::names(&romfs).unwrap()[0]));
        assert_eq!(panel(&lines, 0, &[stone]), [Line::Hint(0)]);
    }

    #[test]
    fn a_hint_names_its_item_as_its_check_deals_it() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let forest = area::FOREST_TEMPLE.get();
        let spots = [Spot {
            item_name: "Progressive Hookshot".into(),
            ..spot(1, forest, item::HOOKSHOT.get())
        }];
        let hints = [Hint {
            kind: Kind::Item,
            place: Place::Area(forest.into()),
            item: Some(*item::HOOKSHOT),
            hash: Some(1),
        }];
        let lines: BTreeMap<_, _> =
            (lines(&romfs, &gd, &spots, (&hints, &[]), &NewGame::default()).unwrap())
                .into_iter()
                .collect();
        assert_eq!(lines["H0"], "Progressive Hookshot");
    }
}
