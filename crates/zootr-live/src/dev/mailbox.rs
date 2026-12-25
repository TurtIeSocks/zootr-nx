//! The requests left in the hook's mailbox: what each asks, how the hook
//! answers, and the words for a refusal.

use std::fmt;
use std::mem::offset_of;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, ensure};
use zootr_hook::{Ask, GUARD, Mailbox, NAME, Notice, Outcome, Shared};

use super::{Dev, Place};
use crate::live::Memory;
use crate::time;
use zootr_game::checks::Swap;
use zootr_game::known::{FlowName, scene};
use zootr_ids::ammo;

/// The arrival event a teleport plays. Some areas may want their own.
const ARRIVE: &FlowName = scene::SY_BANC_CHANGE_ARRIVE;
/// How long Link has to pick a request up.
const WAIT: Duration = Duration::from_secs(3);
/// An age swap in place takes about 2 s, 20 at worst (made, given up,
/// made again).
pub(super) const SWAP_WAIT: Duration = Duration::from_secs(25);
/// The least time between looks for the hook's answer.
const POLL: Duration = Duration::from_millis(20);
/// A request for the hook.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Land at a place, playing an arrival event there, else the usual one.
    Teleport(Place, Option<String>),
    /// Switch age and land at a place, as [`Request::Teleport`] does.
    Age(Place, Option<String>),
    /// Switch age where Link stands, with no area load.
    AgeHere,
    Time(u32),
    /// Move a quest to one of its steps.
    Step(String, String),
    /// Grant an item actor, equipped or not, as the game does.
    Give(String, bool),
    /// Take one of an item actor, as the game takes a sold mask.
    Take(String),
    /// Grant the level of the actor's progressive line Link needs next, or
    /// with a swap, its `then` until Link owns what fires it.
    GiveLevel(String, Option<Swap>),
    /// Start an event by name, with Link as its starter.
    Play(String),
    /// Move Link to a point of the current map, and turn him to a yaw.
    Warp([f32; 3], Option<f32>),
    /// Where Link stands.
    Where,
    /// A received item's banner, with the popup for the item actor of a
    /// [`Notice::Item`]. Its words are GameData: see [`Dev::notice`].
    Notice(String, Notice),
}

/// Why the hook refused a request while an event plays.
pub const EVENT_PLAYING: &str = "an event is playing";

/// The hook refused a request because an event is playing: a typed
/// failure of [`Dev::ask`], its words [`EVENT_PLAYING`].
#[derive(Debug)]
pub struct EventPlaying;

impl fmt::Display for EventPlaying {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(EVENT_PLAYING)
    }
}

impl std::error::Error for EventPlaying {}

/// Link never picked a request up, as in a paused game or a menu: a typed
/// failure of [`Dev::ask`].
#[derive(Debug)]
pub struct Unpicked;

impl fmt::Display for Unpicked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Link didn't pick the request up. Is the game paused or in a menu?")
    }
}

impl std::error::Error for Unpicked {}

/// The event manager answered 0 to a give, take or quest step: nothing ran,
/// so asking again can't do it twice. A typed failure.
#[derive(Debug)]
pub struct Declined;

impl fmt::Display for Declined {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(UNANSWERED)
    }
}

impl std::error::Error for Declined {}

/// What a request the event manager answered 0 to did: it answers so only
/// when it queues nothing.
const UNANSWERED: &str = "sent, but the event manager answered 0";

/// What's left to say of a request that wasn't answered or taken back.
const MAYBE: &str = "it may still take effect";

/// The error for a refusal, or `None` when the hook did it.
fn refusal(outcome: Outcome) -> Option<anyhow::Error> {
    let why = match outcome {
        Outcome::Done | Outcome::Unanswered => return None,
        Outcome::Event => return Some(EventPlaying.into()),
        Outcome::Soon => {
            format!("another teleport in the last {GUARD} s, or an age swap under way")
        }
        Outcome::NoGame => "the game isn't up yet".into(),
        Outcome::Loading => "a map is loading".into(),
        Outcome::NotBuilt => "the request didn't take its arguments".into(),
        Outcome::NoAge => "the game has no age flag yet".into(),
        Outcome::NoClock => "there's no clock here".into(),
        Outcome::NoController => "Link's character controller isn't where the warp looks".into(),
        Outcome::NoResident => {
            "no area has loaded since the game started: go through a door".into()
        }
        Outcome::Stuck => "the new Link never came, so Link went back to his age".into(),
        Outcome::Unknown => {
            "the installed seed's hook is older than this request: install a seed built since"
                .into()
        }
    };
    Some(anyhow!(why))
}

/// The request's three names, each NUL padded to the mailbox's size.
fn names(texts: [&str; 3]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(3 * NAME);
    for (i, name) in texts.into_iter().enumerate() {
        ensure!(name.len() < NAME, "{name} is over {} bytes", NAME - 1);
        out.extend(name.bytes());
        out.resize((i + 1) * NAME, 0);
    }
    Ok(out)
}

impl<M: Memory> Dev<M> {
    /// Where the hook's mailbox sits.
    pub(super) fn mailbox(&self) -> u64 {
        self.main.shared(offset_of!(Shared, dev))
    }

    /// Leave `request` for the hook and wait for its answer: what it did,
    /// or an error in the words of its refusal.
    pub fn ask(&self, request: &Request) -> Result<&'static str> {
        let mut outcome = self.send(request)?;
        if outcome == Outcome::Soon {
            // The hook keeps teleports `GUARD` s apart: wait it out once.
            time::sleep(Duration::from_secs(GUARD));
            outcome = self.send(request)?;
        }
        if let Some(refused) = refusal(outcome) {
            return Err(refused);
        }
        Ok(match (request, outcome) {
            (_, Outcome::Unanswered) => UNANSWERED,
            (Request::Time(_), _) => "set",
            (Request::Step(..) | Request::Give(..) | Request::GiveLevel(..), _) => "ran",
            (Request::Warp(..), _) => "warped",
            (Request::Where, _) => "found",
            (Request::Notice(..), _) => "shown",
            (Request::AgeHere, _) => "swapped in place",
            _ => "sent",
        })
    }

    /// [`Dev::ask`] for a request whose event has to run: fails with
    /// [`Declined`] when the event manager answered 0.
    pub(super) fn ask_run(&self, request: &Request) -> Result<&'static str> {
        let done = self.ask(request)?;
        ensure!(done != UNANSWERED, Declined);
        Ok(done)
    }

    /// Hand `request` to the hook and wait for its answer.
    pub(super) fn send(&self, request: &Request) -> Result<Outcome> {
        let _one = zootr_game::lock(&self.asking);
        let mail = self.mailbox();
        let field = |off: usize| mail + off as u64;
        let (ask, hour, texts) = match request {
            Request::Teleport(p, arrive) | Request::Age(p, arrive) => {
                let ask = match request {
                    Request::Age(..) => Ask::Age,
                    _ => Ask::Teleport,
                };
                let arrive = arrive.as_deref().unwrap_or(ARRIVE);
                (ask, 0, Some([&*p.map, &p.spot, arrive]))
            }
            Request::Time(h) => {
                ensure!(*h < 24, "an hour is 0 to 23");
                (Ask::Time, *h, None)
            }
            Request::Step(challenge, step) => (Ask::Step, 0, Some([&**challenge, step, ""])),
            Request::Give(actor, equip) => (Ask::Give, u32::from(*equip), Some([&**actor, "", ""])),
            Request::Take(actor) => (Ask::Take, 0, Some([&**actor, "", ""])),
            Request::GiveLevel(actor, swap) => {
                let (check, then) = swap.map_or(("", ""), |s| {
                    (s.check.get(), ammo::without(Default::default()).get())
                });
                (Ask::GiveLevel, 0, Some([&**actor, check, then]))
            }
            Request::Play(event) => (Ask::Play, 0, Some([&**event, "", ""])),
            Request::Warp(..) => (Ask::Warp, 0, None),
            Request::Where => (Ask::Where, 0, None),
            Request::AgeHere => (Ask::AgeHere, 0, None),
            Request::Notice(actor, kind) => (Ask::Notice, *kind as u32, Some([&**actor, "", ""])),
        };
        // The request's fields go in with the read of `asked`, then
        // `asked` alone, since that write is what tells the hook to act.
        let mut writes = Vec::new();
        if let Some(texts) = texts {
            writes.push((field(offset_of!(Mailbox, map)), names(texts)?));
        }
        if let Request::Warp(at, yaw) = request {
            writes.push((
                field(offset_of!(Mailbox, at)),
                at.map(f32::to_le_bytes).concat(),
            ));
            let facing = yaw.map_or([f32::NAN; 2], |y| [y.sin(), y.cos()]);
            writes.push((
                field(offset_of!(Mailbox, facing)),
                facing.map(f32::to_le_bytes).concat(),
            ));
        }
        let words = [ask as u32, hour].map(u32::to_le_bytes).concat();
        writes.push((field(offset_of!(Mailbox, ask)), words));
        let writes: Vec<_> = writes.iter().map(|(at, b)| (*at, &b[..])).collect();
        let read = self
            .game
            .batch(&writes, &[(field(offset_of!(Mailbox, asked)), 4)])?;
        let asked = u32::from_le_bytes(read[0][..].try_into()?) + 1;
        self.game
            .write(field(offset_of!(Mailbox, asked)), &asked.to_le_bytes())?;
        // `answered` and `outcome` sit side by side: one read for both.
        let (answered, outcome) = (offset_of!(Mailbox, answered), offset_of!(Mailbox, outcome));
        let start = time::now();
        let wait = match request {
            // The new Link's model loads first, and he may be made twice.
            Request::AgeHere => SWAP_WAIT,
            _ => WAIT,
        };
        // A request nobody waits on any more mustn't run later, and what
        // ended the wait may be the caller's own time.
        let cancel = || (self.game).write_late(field(offset_of!(Mailbox, ask)), &[0; 4]);
        loop {
            let polled = time::now();
            let both =
                (self.game.read(field(answered), outcome + 4 - answered)).map_err(
                    |e| match cancel() {
                        Ok(()) => e,
                        Err(_) => e.context(format!("the request couldn't be taken back: {MAYBE}")),
                    },
                )?;
            let word =
                |at: usize| u32::from_le_bytes(both[at - answered..][..4].try_into().unwrap());
            if word(answered) == asked {
                return Outcome::from_word(word(outcome))
                    .context("the hook gave an unknown answer");
            }
            if time::since(start) > wait {
                // Should Link pick it up later, the hook refuses it.
                cancel()?;
                let taken = self.game.u32(field(offset_of!(Mailbox, taken)))?;
                ensure!(
                    taken != asked,
                    "Link picked the request up and hasn't answered: {MAYBE}"
                );
                return Err(Unpicked.into());
            }
            // A read over a bridge waits a frame already.
            time::sleep(POLL.saturating_sub(time::since(polled)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    use crate::dev::tests::{fake_main, hooked, hooked_on};
    use crate::live::OutOfTime;
    use crate::live::tests::Fake;
    use oot_api::GotoHyruleCastle;
    use ounce_formats::until_nul;
    use zootr_game::game::Release;
    use zootr_game::known::item;

    #[test]
    fn a_request_is_asked_only_once_its_fields_are_in() {
        let dev = hooked();
        let mail = dev.mailbox();
        let give = Request::Give("Item_FakeSword".into(), false);
        assert_eq!(dev.send(&give).unwrap(), Outcome::Done);
        assert_eq!(dev.send(&give).unwrap(), Outcome::Done);
        let fields = [
            offset_of!(Mailbox, map),
            offset_of!(Mailbox, ask),
            offset_of!(Mailbox, asked),
        ];
        assert_eq!(*dev.game.2.borrow(), [fields, fields].concat());
        assert_eq!(dev.game.u32(mail).unwrap(), 2);
    }

    #[test]
    fn names_fill_their_slots_and_refuse_overflow() {
        let bytes = names(["Map", "Spot", ARRIVE]).unwrap();
        assert_eq!(bytes.len(), 3 * NAME);
        assert_eq!(&bytes[..4], b"Map\0");
        assert_eq!(&bytes[NAME..NAME + 5], b"Spot\0");
        assert!(bytes[2 * NAME..].starts_with(ARRIVE.as_bytes()));
        let long = "M".repeat(NAME);
        assert!(names([&long, "Spot", ARRIVE]).is_err());
        let (quest, name) = zootr_ids::steps::named(GotoHyruleCastle::Step02);
        let step = names([&quest, &name, ""]).unwrap();
        assert_eq!(until_nul(&step[NAME..2 * NAME]), name.as_bytes());
        assert!(step[2 * NAME..].iter().all(|&b| b == 0));
    }

    #[test]
    fn only_refusals_have_words() {
        assert!(refusal(Outcome::Done).is_none());
        assert!(refusal(Outcome::Unanswered).is_none());
        let event = refusal(Outcome::Event).unwrap();
        assert!(event.is::<EventPlaying>(), "{event}");
        assert_eq!(event.to_string(), "an event is playing");
        assert_eq!(
            refusal(Outcome::Soon).unwrap().to_string(),
            "another teleport in the last 8 s, or an age swap under way"
        );
    }

    #[test]
    fn a_request_too_soon_after_a_teleport_is_sent_again_once_the_guard_is_over() {
        let mut dev = hooked();
        dev.game.3 = vec![Outcome::Soon, Outcome::Done, Outcome::Soon];
        let start = time::now();
        assert_eq!(dev.ask(&Request::Where).unwrap(), "found");
        assert!(time::since(start) >= Duration::from_secs(GUARD));
        let twice = dev.ask(&Request::Where).unwrap_err();
        assert!(twice.to_string().contains("another teleport"), "{twice}");
    }

    #[test]
    fn a_request_nobody_picks_up_fails_as_unpicked() {
        let main = fake_main(Release::V111);
        let mail = main.shared(offset_of!(Shared, dev));
        let dev = Dev::unchecked(Fake::new(vec![(mail, vec![0; size_of::<Mailbox>()])]), main);
        let err = dev.link().unwrap_err();
        assert!(err.is::<Unpicked>(), "{err:#}");
        assert!(err.to_string().contains("paused or in a menu"), "{err}");
    }

    #[test]
    fn a_give_request_names_its_actor_and_flags_the_equip() {
        for release in [Release::V100, Release::V111] {
            a_give_request_on(release);
        }
    }

    fn a_give_request_on(release: Release) {
        let dev = hooked_on(release, |_| Vec::new());
        let mail = dev.mailbox();
        let give = Request::Give(item::SWORD_KOKIRI.to_string(), true);
        assert_eq!(dev.send(&give).unwrap(), Outcome::Done);
        let named = dev
            .game
            .read(mail + offset_of!(Mailbox, map) as u64, NAME)
            .unwrap();
        assert!(named.starts_with(format!("{}\0", item::SWORD_KOKIRI).as_bytes()));
        // The equip flag rides in the hour's word.
        let equip = mail + offset_of!(Mailbox, hour) as u64;
        assert_eq!(dev.game.u32(equip).unwrap(), 1);
    }

    /// A hook that claims a request and never answers it, or one whose
    /// answer can't be read: the caller is out of time, so nothing but a
    /// late write goes out after, if `listens`.
    struct Stalls {
        fake: Fake,
        mail: u64,
        claims: bool,
        listens: bool,
        late: Cell<bool>,
    }

    impl Memory for Stalls {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            let answer = self.mail + offset_of!(Mailbox, answered) as u64;
            if !self.claims && at == answer {
                self.late.set(true);
                return Err(OutOfTime.into());
            }
            self.fake.read(at, len)
        }

        fn write_late(&self, at: u64, data: &[u8]) -> Result<()> {
            ensure!(self.listens, "the game is gone");
            self.fake.write(at, data)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            if self.late.get() {
                return Err(OutOfTime.into());
            }
            self.fake.write(at, data)?;
            if self.claims && at == self.mail + offset_of!(Mailbox, asked) as u64 {
                let taken = self.mail + offset_of!(Mailbox, taken) as u64;
                self.fake.write(taken, data)?;
            }
            Ok(())
        }
    }

    fn stalling(claims: bool, listens: bool) -> Dev<Stalls> {
        let main = fake_main(Release::V111);
        let mail = main.shared(offset_of!(Shared, dev));
        let fake = Fake::new(vec![(mail, vec![0; size_of::<Mailbox>()])]);
        let late = Cell::new(false);
        let stalls = Stalls {
            fake,
            mail,
            claims,
            listens,
            late,
        };
        Dev::unchecked(stalls, main)
    }

    #[test]
    fn a_request_the_hook_claimed_isnt_reported_unpicked() {
        let err = stalling(true, true).link().unwrap_err();
        assert!(!err.is::<Unpicked>(), "{err:#}");
        assert!(err.to_string().contains("may still take effect"), "{err}");
    }

    #[test]
    fn a_request_whose_caller_ran_out_of_time_is_taken_back() {
        let dev = stalling(false, true);
        assert_eq!(dev.link().unwrap_err().to_string(), "out of time");
        let ask = dev.mailbox() + offset_of!(Mailbox, ask) as u64;
        assert_eq!(dev.game.u32(ask).unwrap(), 0);
    }

    #[test]
    fn a_request_that_cant_be_taken_back_says_so() {
        let err = stalling(false, false).link().unwrap_err();
        assert!(err.to_string().contains(MAYBE), "{err}");
        assert!(err.is::<OutOfTime>(), "{err:#}");
    }
}
