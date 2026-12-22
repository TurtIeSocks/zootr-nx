//! Ganondorf's fight refills Link's hearts and magic as it starts, but in
//! the game only when his entrance scene plays to the end: the "was it
//! skipped" switch after the scene sends a skip straight to the fight
//! (#709). A cutscene skip steps over the scene, and the switch then reads
//! whichever scene was skipped last, so Link fought him on what he came in
//! with. A seed that skips Ganon's Castle's scenes copies the refill into
//! the skipped case, so he starts the fight full.

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart, Link};
use ounce_romfs::Romfs;

use crate::flows::{self, Rewrites};
use crate::known::{Name, actor, flow};

/// The refill, hearts then magic, as the played case runs it.
const HEARTS: (&Name, &Name) = (actor::PLAYER_EVENT, flow::EVENT_TRIGGER_HEAL_LIFE_MAX);
const MAGIC: (&Name, &Name) = (actor::PLAYER_EVENT, flow::EVENT_TRIGGER_PLAYER_HEAL_MP_MAX);
const SKIPPED: &Name = flow::EVENT_QUERY_IS_EVENT_SKIPED_MOST_RECENT;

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
        next(f, hearts) == Some(magic),
        "the hearts' refill doesn't run the magic's next"
    );
    let (switch, skipped, then) = skipped_case(f, hearts)?;
    let magic = copy(f, magic, Some(then));
    let hearts = copy(f, hearts, Some(magic));
    f.link(Link::Branch(switch, skipped), Some(hearts))
}

/// The "was it skipped" switch whose played case runs `hearts`: the switch,
/// its skipped case's index and that case's event.
fn skipped_case(f: &Flowchart, hearts: u16) -> Result<(u16, usize, u16)> {
    let [Link::Branch(switch, played)] = f.links_to(hearts)[..] else {
        anyhow::bail!("the refill isn't run by one switch's case alone");
    };
    let EventKind::Switch {
        actor,
        query,
        cases,
        ..
    } = &f.events[switch as usize].kind
    else {
        anyhow::bail!("event {switch} isn't a switch");
    };
    ensure!(
        f.actor_of(*actor).queries[*query as usize] == SKIPPED,
        "the refill's switch doesn't ask whether the scene was skipped"
    );
    ensure!(cases[played].0 == 0, "the refill isn't the played case");
    let (skipped, &(_, then)) = (cases.iter().enumerate())
        .find(|(_, c)| c.0 == 1)
        .context("the refill's switch has no skipped case")?;
    Ok((switch, skipped, then))
}

/// Action `e`'s next.
fn next(f: &Flowchart, e: u16) -> Option<u16> {
    match &f.events[e as usize].kind {
        EventKind::Action { next, .. } => *next,
        _ => None,
    }
}

/// A copy of action `e` running `next` after it.
fn copy(f: &mut Flowchart, e: u16, then: Option<u16>) -> u16 {
    let mut kind = f.events[e as usize].kind.clone();
    if let EventKind::Action { next, .. } = &mut kind {
        *next = then;
    }
    f.push(kind)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Whether the events from `start` refill hearts and magic.
    fn refills(f: &Flowchart, start: u16) -> bool {
        let reached = flows::reachable_from(f, Some(start));
        let runs = |what| flows::running(f, what).iter().any(|e| reached.contains(e));
        runs(HEARTS) && runs(MAGIC)
    }

    /// Whether every case of the game's refill switch refills Link in `f`,
    /// a seed's copy of `vanilla`.
    pub(crate) fn every_case_refills(vanilla: &Flowchart, f: &Flowchart) -> bool {
        let hearts = flows::only(vanilla, HEARTS).unwrap();
        let (switch, ..) = skipped_case(vanilla, hearts).unwrap();
        let EventKind::Switch { cases, .. } = &f.events[switch as usize].kind else {
            return false;
        };
        cases.iter().all(|&(_, to)| refills(f, to))
    }

    pub(crate) fn vanilla(romfs: &Romfs) -> Flowchart {
        flows::load(romfs, flow::DEFEAT_GANON).unwrap().unwrap()
    }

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
        let (switch, skipped, then) = skipped_case(&game, hearts).unwrap();

        let mut f = vanilla(&romfs);
        refill_skipped(&mut f).unwrap();
        assert!(every_case_refills(&game, &f));
        // The skipped case goes on as it did once Link is full.
        let EventKind::Switch { cases, .. } = &f.events[switch as usize].kind else {
            panic!("event {switch} isn't a switch");
        };
        let magic = next(&f, cases[skipped].1).unwrap();
        assert_eq!(next(&f, magic), Some(then));
    }
}
