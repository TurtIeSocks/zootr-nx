//! The words the hook reads on Link's update beside its mailbox: the dev
//! switches, with the minimap's and a kill's bits in the same word, and the
//! left stick's clicks it counts for the app's overlays.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::mem::offset_of;
use std::time::Duration;

use zootr_hook::{Shared, overlay, switches};

use super::{Dev, StillBusy, Switch, TICK, wait_while};
use crate::live::Memory;

/// How long a kill in the switches word gets to be taken: Link updates many
/// times in that, unless the game is paused.
const TAKE: Duration = Duration::from_millis(250);

/// The dev switches: what the hook keeps at its cap on Link's update.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "DevSwitches")]
pub struct Switches {
    pub health: bool,
    pub magic: bool,
    /// Every ammo kind and rupees.
    pub resources: bool,
}

impl Switches {
    /// The word the hook reads.
    pub fn word(self) -> u32 {
        let on = [
            (Switch::Health, self.health),
            (Switch::Magic, self.magic),
            (Switch::Resources, self.resources),
        ];
        (on.iter().filter(|(_, on)| *on)).fold(0, |word, (switch, _)| word | switch.bit())
    }

    /// The switches on in the hook's `word`.
    pub fn from_word(word: u32) -> Self {
        let on = |switch: Switch| word & switch.bit() != 0;
        Self {
            health: on(Switch::Health),
            magic: on(Switch::Magic),
            resources: on(Switch::Resources),
        }
    }
}

/// The left stick's clicks so far, and whether it's held now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stick {
    pub clicks: u32,
    pub held: bool,
}

impl<M: Memory> Dev<M> {
    /// The dev switches the hook holds.
    pub fn switches(&self) -> Result<Switches> {
        let word = self
            .game
            .u32(self.main.shared(offset_of!(Shared, switches)))?;
        Ok(Switches::from_word(word))
    }

    /// Turn the dev switches on or off. The hook reads them on Link's
    /// next update. The word's other bits stay as they are: the minimap's,
    /// and a kill the hook hasn't taken yet.
    pub fn set_switches(&self, switches: Switches) -> Result<()> {
        let at = self.main.shared(offset_of!(Shared, switches));
        let every = switches::HEALTH | switches::MAGIC | switches::RESOURCES;
        let keep = self.switch_word()? & !every;
        self.game.write(at, &(switches.word() | keep).to_le_bytes())
    }

    /// The switches word to write over, read once the hook has taken a kill
    /// in it: writing the bit back after that would kill Link again. A kill
    /// still there after [`TAKE`] waits on a Link who isn't updating.
    fn switch_word(&self) -> Result<u32> {
        let at = self.main.shared(offset_of!(Shared, switches));
        let mut word = 0;
        let untaken = || {
            word = self.game.u32(at)?;
            Ok(word & switches::KILL != 0)
        };
        match wait_while(untaken, TAKE, TICK) {
            Err(e) if !e.is::<StillBusy>() => Err(e),
            _ => Ok(word),
        }
    }

    /// The left stick's clicks, as the hook counts them for the app's
    /// overlays.
    pub fn stick(&self) -> Result<Stick> {
        let word = self.game.u32(self.main.shared(offset_of!(Shared, stick)))?;
        Ok(Stick {
            clicks: word & !overlay::HELD,
            held: word & overlay::HELD != 0,
        })
    }

    /// Take `buttons` from the game for the app's dev panel, renewing the
    /// take's lease, or let go of them with none. Call it at least every
    /// half second while taking, or the hook lets go. False, writing
    /// nothing, while the Randomizer tab's page holds the controller: it's
    /// the game's own.
    pub fn take(&self, buttons: u32) -> Result<bool> {
        let at = self.main.shared(offset_of!(Shared, takes));
        let now = self.game.u32(at)?;
        if now != 0 && now & overlay::BY_APP == 0 {
            return Ok(false);
        }
        let next = match buttons & !overlay::APP_BITS {
            0 => 0,
            b => b | overlay::APP_BITS,
        };
        if next != now {
            self.game.write(at, &next.to_le_bytes())?;
        }
        Ok(true)
    }

    /// The buttons held as the controller last read while any were taken,
    /// in `nn::hid`'s bit order, the stick's leans among them.
    pub fn held(&self) -> Result<u32> {
        self.game.u32(self.main.shared(offset_of!(Shared, held)))
    }

    /// Hide the game's minimap (in any seed, held on Link's update) for
    /// the app's own, or show it again.
    pub fn hide_minimap(&self, hide: bool) -> Result<()> {
        let at = self.main.shared(offset_of!(Shared, switches));
        let word = self.switch_word()?;
        let next = match hide {
            true => word | switches::HIDE_MINIMAP,
            false => word & !switches::HIDE_MINIMAP,
        };
        if next != word {
            self.game.write(at, &next.to_le_bytes())?;
        }
        if hide {
            return Ok(());
        }
        // The hook only ever held it hidden: showing it is the app's. Written
        // even with the switch already off, since a save made while it was
        // on keeps the minimap hidden after the app quits.
        self.write(zootr_game::saved::NO_MINIMAP, false)
    }

    /// Drop Link's hearts to zero on his next update, as a last hit would.
    pub fn kill(&self) -> Result<()> {
        let at = self.main.shared(offset_of!(Shared, switches));
        let word = self.game.u32(at)? | switches::KILL;
        self.game.write(at, &word.to_le_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::tests::fake_main;
    use crate::live::tests::Fake;
    use zootr_game::game::Release;

    /// A dev over a fake game, built as `release`, holding the hook's whole
    /// shared page.
    fn shared_on(release: Release) -> Dev<Fake> {
        let main = fake_main(release);
        let page = vec![0; size_of::<Shared>()];
        Dev::unchecked(Fake::new(vec![(main.shared(0), page)]), main)
    }

    fn shared() -> Dev<Fake> {
        shared_on(Release::V111)
    }

    #[test]
    fn the_dev_switches_leave_the_minimap_hidden() {
        for release in [Release::V100, Release::V111] {
            the_dev_switches_on(release);
        }
    }

    #[test]
    fn the_dev_switches_leave_a_kill_waiting() {
        let dev = shared();
        dev.kill().unwrap();
        dev.set_switches(Switches::default()).unwrap();
        let word = dev.main.shared(offset_of!(Shared, switches));
        assert_eq!(dev.game.u32(word).unwrap(), switches::KILL);
    }

    /// The hook taking a kill just after the app reads the switches word.
    struct Takes {
        fake: Fake,
        word: u64,
    }

    impl Memory for Takes {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            let got = self.fake.read(at, len)?;
            if at == self.word {
                let word = self.fake.u32(at)? & !switches::KILL;
                self.fake.write(at, &word.to_le_bytes())?;
            }
            Ok(got)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.fake.write(at, data)
        }
    }

    /// A call that sets another of the switch word's bits.
    type Toggle = fn(&Dev<Takes>) -> Result<()>;

    #[test]
    fn a_toggle_never_arms_again_a_kill_the_game_just_took() {
        let toggles: [Toggle; 2] = [
            |dev| dev.hide_minimap(true),
            |dev| dev.set_switches(Switches::default()),
        ];
        for toggle in toggles {
            let main = fake_main(Release::V111);
            let word = main.shared(offset_of!(Shared, switches));
            let fake = Fake::new(vec![(main.shared(0), vec![0; size_of::<Shared>()])]);
            let dev = Dev::unchecked(Takes { fake, word }, main);
            dev.kill().unwrap();
            toggle(&dev).unwrap();
            assert_eq!(dev.game.fake.u32(word).unwrap() & switches::KILL, 0);
        }
    }

    fn the_dev_switches_on(release: Release) {
        let dev = shared_on(release);
        dev.hide_minimap(true).unwrap();
        dev.set_switches(Switches {
            health: true,
            ..Switches::default()
        })
        .unwrap();
        let word = dev
            .game
            .u32(dev.main.shared(offset_of!(Shared, switches)))
            .unwrap();
        assert_eq!(word, switches::HEALTH | switches::HIDE_MINIMAP);
        assert!(dev.switches().unwrap().health);
    }

    #[test]
    fn the_app_takes_marked_and_leaves_the_pages_take_alone() {
        let dev = shared();
        let at = dev.main.shared(offset_of!(Shared, takes));
        assert!(dev.take(0b11).unwrap());
        assert_eq!(dev.game.u32(at).unwrap(), 0b11 | overlay::APP_BITS);
        // A read spent some of the lease: the next take renews it.
        let spent = overlay::spend_lease(0b11 | overlay::APP_BITS).unwrap();
        dev.game.write(at, &spent.to_le_bytes()).unwrap();
        assert!(dev.take(0b11).unwrap());
        assert_eq!(dev.game.u32(at).unwrap(), 0b11 | overlay::APP_BITS);
        assert!(dev.take(0).unwrap());
        assert_eq!(dev.game.u32(at).unwrap(), 0);
        // The Randomizer tab's page holds it.
        dev.game.write(at, &0b100_u32.to_le_bytes()).unwrap();
        assert!(!dev.take(0b11).unwrap());
        assert_eq!(dev.game.u32(at).unwrap(), 0b100);
    }

    #[test]
    fn the_stick_word_reads_as_clicks_and_held() {
        let dev = shared();
        let at = dev.main.shared(offset_of!(Shared, stick));
        dev.game
            .write(at, &(3 | overlay::HELD).to_le_bytes())
            .unwrap();
        assert_eq!(
            dev.stick().unwrap(),
            Stick {
                clicks: 3,
                held: true
            }
        );
    }

    #[test]
    fn switches_are_the_hooks_bits() {
        let all = Switches {
            health: true,
            magic: true,
            resources: true,
        };
        assert_eq!(all.word(), 7);
        assert_eq!(Switches::default().word(), 0);
        let magic = Switches {
            magic: true,
            ..Switches::default()
        };
        assert_eq!(magic.word(), switches::MAGIC);
        for word in 0..8 {
            assert_eq!(Switches::from_word(word).word(), word);
        }
    }
}
