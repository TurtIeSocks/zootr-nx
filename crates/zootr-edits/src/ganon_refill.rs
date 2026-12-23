//! Ganondorf's fight refills Link's hearts and magic as it starts, but in
//! the game only when his entrance scene plays to the end: the "was it
//! skipped" switch after the scene sends a skip straight to the fight
//! (#709). A cutscene skip steps over the scene, and the switch then reads
//! whichever scene was skipped last, so Link fought him on what he came in
//! with. A seed that skips Ganon's Castle's scenes copies the refill into
//! the skipped case, so he starts the fight full.

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart, Link};
use ounce_romfs::Romfs;

use crate::cutscenes::{CUT_SHORT, PLAYED_OUT, SKIPPED};
use crate::flows::{self, Rewrites};
use crate::known::{ActorName, EntryName, actor, entry, flow};

/// The refill, hearts then magic, as the played case runs it.
const HEARTS: (&ActorName, &EntryName) = (actor::PLAYER_EVENT, entry::EVENT_TRIGGER_HEAL_LIFE_MAX);
const MAGIC: (&ActorName, &EntryName) =
    (actor::PLAYER_EVENT, entry::EVENT_TRIGGER_PLAYER_HEAL_MP_MAX);

/// Ganondorf's fight starts with the refill whether or not his entrance
/// scene was skipped.
pub fn write(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::DEFEAT_GANON, refill_skipped)
}

/// The skipped case of the switch that runs the refill, sent through a copy
/// of it first.
fn refill_skipped(f: &mut Flowchart) -> Result<()> {
    let hearts = flows::only(f, HEARTS)?;
    let magic = flows::only(f, MAGIC)?;
    ensure!(
        f.next(hearts) == Some(magic),
        "the hearts' refill doesn't run the magic's next"
    );
    let (switch, then) = skipped_case(f, hearts)?;
    let magic = f.copy(magic, Some(then));
    let hearts = f.copy(hearts, Some(magic));
    f.reroute(switch, CUT_SHORT, hearts)
}

/// The "was it skipped" switch whose played case runs `hearts`, and where a
/// skipped scene goes on to.
fn skipped_case(f: &Flowchart, hearts: u16) -> Result<(u16, u16)> {
    let [Link::Branch(switch, _)] = f.links_to(hearts)[..] else {
        anyhow::bail!("the refill isn't run by one switch's case alone");
    };
    let EventKind::Switch { actor, query, .. } = &f.events[switch as usize].kind else {
        anyhow::bail!("event {switch} isn't a switch");
    };
    ensure!(
        f.actor_of(*actor).queries[*query as usize] == SKIPPED,
        "the refill's switch doesn't ask whether the scene was skipped"
    );
    ensure!(
        f.case(switch, PLAYED_OUT)? == hearts,
        "the refill isn't the played case"
    );
    Ok((switch, f.case(switch, CUT_SHORT)?))
}

/// What the generator's tests ask of a seed's refill too.
#[cfg(any(test, feature = "fixture"))]
pub mod fixture {
    use super::*;

    /// Whether the events from `start` refill hearts and magic.
    fn refills(f: &Flowchart, start: u16) -> bool {
        let reached = flows::reachable_from(f, Some(start));
        let runs = |what| flows::running(f, what).iter().any(|e| reached.contains(e));
        runs(HEARTS) && runs(MAGIC)
    }

    /// Whether every case of the game's refill switch refills Link in `f`,
    /// a seed's copy of `vanilla`.
    pub fn every_case_refills(vanilla: &Flowchart, f: &Flowchart) -> bool {
        let hearts = flows::only(vanilla, HEARTS).unwrap();
        let (switch, _) = skipped_case(vanilla, hearts).unwrap();
        let mut after = f.events[switch as usize].kind.after();
        after.all(|to| refills(f, to))
    }

    /// The game's own.
    pub fn vanilla(romfs: &Romfs) -> Flowchart {
        flows::load(romfs, flow::DEFEAT_GANON).unwrap().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::{every_case_refills, vanilla};
    use super::*;

    #[test]
    fn ganondorfs_fight_refills_link_whether_his_scene_played_or_was_skipped() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = vanilla(&romfs);
        assert!(
            !every_case_refills(&game, &game),
            "the game refills a skip already"
        );
        let hearts = flows::only(&game, HEARTS).unwrap();
        let (switch, then) = skipped_case(&game, hearts).unwrap();

        let mut f = vanilla(&romfs);
        refill_skipped(&mut f).unwrap();
        assert!(every_case_refills(&game, &f));
        // The skipped case goes on as it did once Link is full.
        let hearts = f.case(switch, CUT_SHORT).unwrap();
        let magic = f.next(hearts).unwrap();
        assert_eq!(f.next(magic), Some(then));
    }
}
