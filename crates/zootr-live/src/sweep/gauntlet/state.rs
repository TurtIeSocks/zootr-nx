//! What Link has and how old he is in a round: a stepped item, a full
//! wallet and an As Needed drop each went wrong at the ends of his bags.

use std::thread::sleep;

use anyhow::Result;
use clap::ValueEnum;
use serde::Serialize;

use crate::dev::{self, Dev};
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::night::{HELD_OFF, LOOK, Live, Night, SWITCHES};
use crate::sweep::plan::Planned;
use crate::sweep::spot::press_through;
use zootr_game::gamedata::got_flag;
use zootr_game::known::ours::name as ours;
use zootr_game::known::{ItemName, item};
use zootr_ids::pouch::Pouch;
use zootr_ids::progressive;
use zootr_ids::settings::{Setting, Settings};
use zootr_ids::starting;
use zootr_ids::vocab::Item;

/// Link as a round's cells find him.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// With what [`super::settings`] starts him with.
    Usual,
    /// With no bag, no magic and no wallet.
    Nothing,
    /// With every bag at its biggest and every count at its limit.
    Full,
    /// A child wherever either age will do.
    Child,
    /// An adult wherever either age will do.
    Adult,
}

/// The lines whose top holds the most of something Link counts.
const COUNTED: [&ItemName; 8] = [
    item::WALLET_LARGE,
    item::BOMB_BAG_LARGE,
    item::QUIVER_LARGE,
    item::BULLET_BAG_LARGE,
    item::STICK_BAG_LARGE,
    item::NUT_BAG_LARGE,
    ours::BOMBCHU_BAG_LARGE,
    item::FAIRY_BLESS_MP_DOUBLE,
];

/// What Link starts with when he has nothing: what a cell takes to reach
/// its holder and use it.
const BARE: [Item; 5] = [
    Item::KokiriSword,
    Item::DekuShield,
    Item::FairyOcarina,
    Item::KokirisFeather,
    Item::RocsFeather,
];

impl State {
    /// The state of a round on `seed`, so a round run again on its seed
    /// has it again.
    pub fn of(seed: u64) -> Self {
        let all = Self::value_variants();
        all[(seed % all.len() as u64) as usize]
    }

    /// Its name on the command line and in a report.
    pub fn name(self) -> String {
        let value = self.to_possible_value();
        value.map_or_else(String::new, |v| v.get_name().to_owned())
    }

    /// The round's settings, from what every round has.
    pub fn settings(self, base: &Settings) -> Settings {
        let mut s = base.clone();
        if self == State::Nothing {
            s.set(Setting::StartInventory, &starting::Start::of(&BARE));
            s.set(Setting::ShuffleKokiriWallet, true);
            s.set(Setting::ShuffleMagicMeter, true);
        }
        s
    }

    /// The age it asks for, `None` for any.
    fn child(self) -> Option<bool> {
        match self {
            State::Child => Some(true),
            State::Adult => Some(false),
            _ => None,
        }
    }

    /// Put `first` at this state's age when its plan `asks` for none. The
    /// other comes back unless `first` last worked at this one: its room
    /// may take only that, so a try Link never got to use goes on to it.
    pub(super) fn aged(self, first: &mut Planned, asks: Option<bool>) -> Option<bool> {
        let (None, Some(mine)) = (asks, self.child()) else {
            return None;
        };
        let known = first.child.replace(mine);
        (known != Some(mine)).then_some(!mine)
    }
}

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// Fill Link's bags before a cell in `state`, when it asks for that. A
    /// new game has none of it, and a cell spends some of it.
    pub(super) fn ready(&mut self, live: &Live, state: State) -> Result<()> {
        let dev = &live.dev;
        if state == State::Full {
            let pouch = Pouch::load(self.romfs)?;
            for top in COUNTED {
                self.top_up(dev, &pouch, top)?;
            }
            let resources = true;
            dev.set_switches(dev::Switches {
                resources,
                ..SWITCHES
            })?;
            sleep(LOOK);
            dev.set_switches(SWITCHES)?;
        }
        Ok(())
    }

    /// Give Link every level of the line that ends in `top`, unless he has
    /// it.
    fn top_up(&mut self, dev: &Dev, pouch: &Pouch, top: &ItemName) -> Result<()> {
        let flag = crate::live::hash(&got_flag(top))?;
        if dev.game().get(self.gd, flag)? == "true" {
            return Ok(());
        }
        let Some(line) = progressive::named(top) else {
            return Ok(());
        };
        let levels = line.levels.len() as i32;
        press_through(&mut self.input, HELD_OFF, || {
            dev.give(self.gd, pouch, &line.word(), levels)
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::map;

    #[test]
    fn five_rounds_go_through_every_state() {
        let mut seen: Vec<String> = (7..12).map(|seed| State::of(seed).name()).collect();
        assert_eq!(State::of(7), State::of(12));
        seen.sort();
        assert_eq!(seen, ["adult", "child", "full", "nothing", "usual"]);
    }

    #[test]
    fn a_round_tries_its_own_age_then_the_other_unless_it_worked() {
        let tried = |state: State, asks, known| {
            let mut first = Planned::open(map::SPIRIT_TEMPLE);
            first.child = known;
            let then = state.aged(&mut first, asks);
            (first.child, then)
        };
        let (child, adult) = (Some(true), Some(false));
        assert_eq!(tried(State::Child, None, adult), (child, adult));
        assert_eq!(tried(State::Child, None, child), (child, None));
        assert_eq!(tried(State::Child, adult, adult), (adult, None));
        assert_eq!(tried(State::Child, None, None), (child, adult));
        assert_eq!(tried(State::Full, None, adult), (adult, None));
    }

    #[test]
    fn a_link_with_nothing_starts_with_no_bag() {
        let base = super::super::settings().unwrap();
        let start = |state: State| state.settings(&base).get(Setting::StartInventory).cloned();
        assert_ne!(start(State::Nothing), start(State::Usual));
        for state in [State::Full, State::Child, State::Adult] {
            assert_eq!(state.settings(&base), base);
        }
        let wallet = State::Nothing.settings(&base);
        assert_eq!(wallet.get(Setting::ShuffleKokiriWallet), Some(&true.into()));
    }

    #[test]
    fn every_counted_thing_tops_a_line() {
        needs_names!();
        for top in COUNTED {
            let line = progressive::named(top).unwrap();
            assert_eq!(line.top(), top);
        }
    }
}
