//! One super cucco for Talon. Each find asks how many he has counted so
//! far: none and one cheer and count it, two is the clear (the timer
//! stays stopped, the step moves to the finish, and the first win's milk).
//! The find's none and one go where two does. His shout on the find asks
//! the same count: its none takes the two's shout, so he cheers the finish.

use anyhow::{Result, bail};
use ounce_formats::{EventKind, Flowchart};
use ounce_romfs::Romfs;

use super::{case, reroute, valued};
use crate::flows::{self, GAME_DATA, Rewrites};
use crate::known::{Name, field, flag, flow};

const COUNT: &Name = flag::MINIGAME_FIND_OUT_CUCCO_COUNTER;
/// The query branching on an Int by its value.
const BRANCH: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_QUERY_GAME_DATA_INT_BRANCH,
);
/// The adder of an Int.
const ADD: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_TRIGGER_ADD_OR_SUB_GAME_DATA_INT,
);

/// The count's cases: no cucco counted yet, one, and two.
const NONE: u32 = 0;
const ONE: u32 = 1;
const TWO: u32 = 2;

pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::MINIGAME_FIND_OUT_CUCCO, one_cucco)
}

fn one_cucco(f: &mut Flowchart) -> Result<()> {
    let (find, shout) = asks(f)?;
    let clear = case(f, find, TWO)?;
    reroute(f, find, NONE, clear)?;
    reroute(f, find, ONE, clear)?;
    let finish = case(f, shout, TWO)?;
    reroute(f, shout, NONE, finish)
}

/// The find's question on the count, whose none cheers and goes on to
/// count the find, and his shout's, the other one.
fn asks(f: &Flowchart) -> Result<(u16, u16)> {
    let [add] = valued(f, ADD, COUNT, 1)[..] else {
        bail!("{} doesn't count a find once", f.name);
    };
    let after = |at: u16| match f.events[at as usize].kind {
        EventKind::Action { next, .. } => next,
        _ => None,
    };
    let counts = |q: &u16| case(f, *q, NONE).is_ok_and(|cheer| after(cheer) == Some(add));
    let all = (flows::events(f, BRANCH).into_iter())
        .filter(|(_, p)| flows::param(p, GAME_DATA) == Some(COUNT.get()))
        .map(|(i, _)| i);
    let (finds, shouts): (Vec<u16>, Vec<u16>) = all.partition(counts);
    match (&finds[..], &shouts[..]) {
        ([find], [shout]) => Ok((*find, *shout)),
        _ => bail!(
            "{} asks {COUNT} {} times on a find and {} elsewhere, not once each",
            f.name,
            finds.len(),
            shouts.len()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{FAKE, dealt, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::flows;
    use crate::known::{flow, item};
    use crate::settings::Setting;

    /// The first super cucco found: the milk and the dealt item handed
    /// over, and the events run.
    fn first_find(flow: &Flowchart) -> (Vec<u16>, Vec<u16>, Vec<u16>) {
        let mut walk = Walk::new(flow);
        walk.run(flow::MINIGAME_FIND_OUT_CUCCO_HIT);
        let given = (walk.given(item::BOTTLE_MILK), walk.given(FAKE));
        (given.0, given.1, walk.ran)
    }

    #[test]
    fn the_first_super_cucco_found_wins_the_milk() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let name = flow::MINIGAME_FIND_OUT_CUCCO;
        let (milk, _, _) = first_find(&written(&romfs, &on(&[Setting::TalonOneCucco]), name));
        assert_eq!(milk.len(), 1);
        let vanilla = flows::timeline(&romfs, name).unwrap();
        let (milk, _, _) = first_find(&vanilla);
        assert!(milk.is_empty(), "the game's first find counts one");
        // The gift still finds its grant.
        let (milk, fake, _) = first_find(&dealt(
            &romfs,
            &on(&[Setting::TalonOneCucco]),
            "Talon's cuccos",
        ));
        assert!(milk.is_empty());
        assert_eq!(fake.len(), 1);
    }

    #[test]
    fn talon_shouts_the_finish_at_the_first_find() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let name = flow::MINIGAME_FIND_OUT_CUCCO;
        let vanilla = flows::timeline(&romfs, name).unwrap();
        let (_, shout) = asks(&vanilla).unwrap();
        let (first, last) = (
            case(&vanilla, shout, NONE).unwrap(),
            case(&vanilla, shout, TWO).unwrap(),
        );
        let (_, _, ran) = first_find(&vanilla);
        assert!(ran.contains(&first) && !ran.contains(&last));
        let (_, _, ran) = first_find(&written(&romfs, &on(&[Setting::TalonOneCucco]), name));
        assert!(ran.contains(&last) && !ran.contains(&first));
    }
}
