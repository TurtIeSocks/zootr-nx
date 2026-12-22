//! Time Savers: each toggle takes the luck or the repeats out of one reward
//! minigame, so its check comes on the first try. Logic doesn't change but
//! for Skip Epona's Race and Kaepora Always Flies, nor does the hook patch: every edit is a flow's, a
//! logic graph's or a write in the opening. See
//! `docs/superpowers/specs/2026-12-09-time-savers-design.md`.

use std::collections::BTreeSet;

use anyhow::{Result, bail};
use oot_api::GetEpona;
use ounce_formats::{EventKind, Flowchart, Link, ModBuilder, Romfs, Value};

use crate::flows::{self, GAME_DATA, Rewrites};
use crate::known::{Name, actor, field, flow};
use crate::settings::{NewGame, Setting};
use crate::starting;
use crate::steps;

mod anju;
mod bowling;
mod chest;
mod dampe;
mod fishing;
mod memory;
mod owl;
mod poe;
mod talon;
#[cfg(test)]
mod walk;

pub(crate) use anju::ALL as CUCCOS;
pub(crate) use poe::ALL as BIG_POES;

/// The setter of a GameData Int.
const SET_INT: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_TRIGGER_SET_GAME_DATA_INT,
);

/// A comparison's cases ([`flows::IS_INT`]): the Int is less than its
/// `Value`, equal to it, or more.
const LESS: u32 = 0;
const EQUAL: u32 = 1;

/// The actors of the horses Link owns, a list of ten in the save.
const LINKS_HORSES: &str = "OwnedHorseList.ActorName";

/// A flow edit, by the toggle that turns it on.
type Edit = fn(&Romfs, &mut Rewrites) -> Result<()>;

/// Each toggle's flow edit.
const EDITS: [(Setting, Edit); 7] = [
    (Setting::DampeFirstDig, dampe::flow),
    (Setting::BowlingAllPrizes, bowling::flow),
    (Setting::MemoryGameOneRound, memory::flow),
    (Setting::FishingAnySize, fishing::flow),
    (Setting::TalonOneCucco, talon::flow),
    (Setting::BiggoronNoClock, crate::gifts::biggoron_ready),
    (Setting::OwlAlwaysFlies, owl::flow),
];

/// The quest steps a new game with `on` moves, as `(challenge, step)`: Skip
/// Epona's Race starts with Epona won, and [`opening`] makes her Link's.
/// Malon's song moves the quest back, so [`crate::steps::hold`] steps over
/// that move.
pub fn progress(on: &BTreeSet<String>) -> Vec<(String, String)> {
    match on.contains(Setting::SkipEponaRace.word()) {
        true => vec![steps::named(GetEpona::Complete)],
        false => Vec::new(),
    }
}

/// Skip Epona's Race: name Epona first in the save's list of Link's horses,
/// as her jump out of the ranch does, the one value it was seen to change
/// (live, 2026-12-17). With the quest over and the list empty, she hides at
/// the ranch and her song calls no horse. The game reads the list as a map
/// loads, so she comes from the first map after the opening.
pub fn opening(romfs: &Romfs, rewrites: &mut Rewrites, on: &BTreeSet<String>) -> Result<()> {
    if !on.contains(Setting::SkipEponaRace.word()) {
        return Ok(());
    }
    let epona = (
        flow::EVENT_TRIGGER_SET_GAME_DATA_STRING64.get(),
        LINKS_HORSES.to_owned(),
        0,
        flows::string(actor::ANIMAL_EPONA_ADULT.get()),
    );
    starting::write_data(romfs, rewrites, [epona])
}

/// Runs of a line's words, as `(old, new)`.
type Runs = &'static [(&'static str, &'static str)];

/// `lines` as `file`'s reworded lines, leaving out each whose label the
/// dump's names lack: 1.0.0's text has no Talk_21_1 to reword.
fn reworded(file: &'static str, lines: &[(&Name, Runs)]) -> crate::text::Copies<'static> {
    let line = |&(label, runs): &(&Name, _)| {
        let label = label.find()?;
        Some(crate::text::CopyLine {
            label: label.into(),
            sources: vec![label.into()],
            says: crate::text::Says::Reworded(runs),
        })
    };
    crate::text::Copies {
        file,
        new: lines.iter().filter_map(line).collect(),
    }
}

/// Rewrite the flows of each time saver `game` has.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites, game: &NewGame) -> Result<()> {
    for (id, edit) in EDITS {
        if game.on.contains(id.word()) {
            edit(romfs, rewrites)?;
        }
    }
    if let Some(n) = game.anju_cuccos {
        anju::flow(romfs, rewrites, n)?;
    }
    if let Some(n) = game.big_poes {
        poe::flow(romfs, rewrites, n)?;
    }
    Ok(())
}

/// The placement fields of each time saver `game` has, as
/// `HASH.PATH=VALUE` ([`crate::checks::set_fields`]).
pub fn fields(romfs: &Romfs, game: &NewGame) -> Result<Vec<String>> {
    match game.on.contains(Setting::ChestGameSureWin.word()) {
        true => chest::fields(romfs),
        false => Ok(vec![]),
    }
}

/// Write the logic graphs of each time saver `game` has.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, game: &NewGame) -> Result<()> {
    if let Some(n) = game.anju_cuccos {
        anju::write(romfs, builder, n)?;
    }
    Ok(())
}

/// The lines the time savers `game` has reword.
pub fn captions(game: &NewGame) -> Vec<crate::text::Copies<'static>> {
    let cuccos = game.anju_cuccos.map(anju::captions);
    cuccos
        .into_iter()
        .chain(game.big_poes.map(poe::captions))
        .collect()
}

/// The Bools the time savers `game` has set, which a new game adds to its
/// save data.
pub fn flags(game: &NewGame) -> Result<Vec<String>> {
    match game.big_poes {
        Some(_) => poe::flags(&game.on),
        None => Ok(Vec::new()),
    }
}

/// The events of `flow` running `what` on GameData `name` with `Value`
/// `value`.
fn valued(flow: &Flowchart, what: (&Name, &Name), name: &Name, value: i32) -> Vec<u16> {
    let at = |p: &ounce_formats::Params| {
        flows::param(p, GAME_DATA) == Some(name.get()) && flows::int(p, field::VALUE) == Some(value)
    };
    (flows::events(flow, what).into_iter())
        .filter(|(_, p)| at(p))
        .map(|(i, _)| i)
        .collect()
}

/// Set the `Value` of `flow`'s one event running `what` on `name` with
/// `Value` `from` to `to`.
fn revalue(
    flow: &mut Flowchart,
    what: (&Name, &Name),
    name: &Name,
    from: i32,
    to: i32,
) -> Result<()> {
    let at = match valued(flow, what, name, from)[..] {
        [at] => at,
        ref all => bail!(
            "{} runs {} on {name} = {from} {} times, not once",
            flow.name,
            what.1,
            all.len()
        ),
    };
    let params = flows::params_mut(&mut flow.events[at as usize].kind);
    flows::set(params, field::VALUE, Value::Int(vec![to]))
}

/// The event switch `at` runs on `case`.
fn case(flow: &Flowchart, at: u16, case: u32) -> Result<u16> {
    match &flow.events[at as usize].kind {
        EventKind::Switch { cases, .. } => match cases.iter().find(|c| c.0 == case) {
            Some(&(_, to)) => Ok(to),
            None => bail!("{} event {at} has no case {case}", flow.name),
        },
        _ => bail!("{} event {at} isn't a question", flow.name),
    }
}

/// Send switch `at`'s `case` to event `to`.
fn reroute(flow: &mut Flowchart, at: u16, case: u32, to: u16) -> Result<()> {
    let n = match &flow.events[at as usize].kind {
        EventKind::Switch { cases, .. } => cases.iter().position(|c| c.0 == case),
        _ => None,
    };
    let Some(n) = n else {
        bail!("{} event {at} has no case {case}", flow.name);
    };
    flow.link(Link::Branch(at, n), Some(to))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::checks::Drop;
    use crate::events::Flows;
    use crate::gifts::{GIFTS, give_all};

    /// A made-up item, to mark where a gift's grant is.
    pub(super) const FAKE: &str = "Item_FakePrize";

    /// A new game with the toggles `ids` on.
    pub(super) fn on(ids: &[Setting]) -> NewGame {
        NewGame {
            on: ids.iter().map(|id| id.to_string()).collect(),
            ..NewGame::default()
        }
    }

    /// The flow of the gift `giver` as a seed writes it for `game`, the
    /// time savers then the gifts, with [`FAKE`] dealt to that gift.
    pub(super) fn dealt(romfs: &Romfs, game: &NewGame, giver: &str) -> Flowchart {
        let gift =
            (GIFTS.iter().find(|g| g.giver == giver)).unwrap_or_else(|| panic!("no gift {giver}"));
        let mut rewrites = Rewrites::default();
        flows(romfs, &mut rewrites, game).unwrap();
        let all = Flows::shared(romfs).unwrap();
        let drops = HashMap::from([(gift.hash(), Drop::from(FAKE.to_owned()))]);
        give_all(
            romfs,
            &all,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&game.on),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        flows::current(romfs, &rewrites, gift.flow).unwrap()
    }

    /// The line `label` in the archive `rel` as `copies` writes it, and as
    /// the game has it: its words and its tags.
    pub(super) fn line(
        romfs: &Romfs,
        rel: &str,
        copies: &crate::text::Copies,
        label: &str,
    ) -> [(String, usize); 2] {
        let data = romfs.read(rel).unwrap();
        let written = crate::text::copied(&data, rel, copies).unwrap();
        let path = format!("{}.msbt", copies.file);
        let read = |data: &[u8]| {
            let sarc = roead::sarc::Sarc::new(data).unwrap();
            let msbt = ounce_formats::Msbt::parse(sarc.get_data(&path).unwrap()).unwrap();
            // A language without the line has nothing to keep.
            let parts = msbt.get(label).unwrap().unwrap_or_default();
            let words = (parts.iter()).filter_map(|p| match p {
                ounce_formats::Part::Text(t) => Some(t.as_str()),
                ounce_formats::Part::Tag(_) => None,
            });
            let tags = parts
                .iter()
                .filter(|p| matches!(p, ounce_formats::Part::Tag(_)));
            (words.collect(), tags.count())
        };
        [read(&written), read(&data)]
    }

    /// The flow `name` as the time savers of `game` write it.
    pub(super) fn written(romfs: &Romfs, game: &NewGame, name: &Name) -> Flowchart {
        let mut rewrites = Rewrites::default();
        flows(romfs, &mut rewrites, game).unwrap();
        flows::current(romfs, &rewrites, name).unwrap()
    }

    #[test]
    fn skip_eponas_race_starts_with_her_quest_over() {
        needs_names!();
        assert!(progress(&on(&[]).on).is_empty());
        let over = steps::named(GetEpona::Complete);
        assert_eq!(progress(&on(&[Setting::SkipEponaRace]).on), [over]);
    }

    #[test]
    fn skip_eponas_race_gives_link_epona_before_the_first_save() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        let list = ounce_formats::murmur3(LINKS_HORSES.as_bytes());
        assert_eq!(gd.kind(list), Some("String64Array"));
        let mut rewrites = Rewrites::default();
        opening(&romfs, &mut rewrites, &on(&[]).on).unwrap();
        assert!(rewrites.is_empty());
        opening(&romfs, &mut rewrites, &on(&[Setting::SkipEponaRace]).on).unwrap();
        let flow = flows::current(&romfs, &rewrites, starting::OPENING).unwrap();
        let set = (
            field::GAME_DATA_ACTOR,
            flow::EVENT_TRIGGER_SET_GAME_DATA_STRING64,
        );
        let save = flows::only(&flow, starting::AUTOSAVE).unwrap();
        let written = flows::running(&flow, set).into_iter().find_map(|e| {
            let EventKind::Action { params, next, .. } = &flow.events[e as usize].kind else {
                return None;
            };
            (*next == Some(save)).then(|| params.clone())
        });
        let want = [
            (field::GAME_DATA_NAME, flows::string(LINKS_HORSES)),
            (field::VALUE, flows::string(actor::ANIMAL_EPONA_ADULT.get())),
            (field::INDEX, Value::Int(vec![0])),
        ];
        let written = written.unwrap();
        for (key, value) in want {
            let got = written.iter().find(|(k, _)| k == key.get());
            assert_eq!(got.map(|(_, v)| v), Some(&value), "{key}");
        }
    }

    #[test]
    fn no_toggle_writes_nothing_and_each_writes_its_own_flow_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        flows(&romfs, &mut rewrites, &on(&[])).unwrap();
        assert!(rewrites.is_empty());
        let named = [
            (
                Setting::DampeFirstDig,
                crate::known::actor::NPC_HYLIA_DAMPE_001,
            ),
            (Setting::BowlingAllPrizes, flow::MINI_GAME_BOMBCHU_BOWLING),
            (
                Setting::MemoryGameOneRound,
                crate::known::actor::NPC_SKULL_KID_CHILD_02,
            ),
            (Setting::FishingAnySize, flow::MINI_GAME_FISHING),
            (Setting::TalonOneCucco, flow::MINIGAME_FIND_OUT_CUCCO),
            (
                Setting::OwlAlwaysFlies,
                flow::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL,
            ),
        ];
        for (id, name) in named {
            let mut rewrites = Rewrites::default();
            flows(&romfs, &mut rewrites, &on(&[id])).unwrap();
            let keys: Vec<&String> = rewrites.keys().collect();
            assert_eq!(keys, [&flows::rel(name)], "{id}");
        }
        // The chest game's edit is placement data alone.
        let mut rewrites = Rewrites::default();
        flows(&romfs, &mut rewrites, &on(&[Setting::ChestGameSureWin])).unwrap();
        assert!(rewrites.is_empty());
    }
}
