//! The rainbow bridge at a goal, or open, and Ganon's trials cleared.
//! See
//! `docs/superpowers/specs/2026-11-12-win-conditions-design.md` and
//! `docs/superpowers/specs/2026-11-21-basic-win-condition-design.md`.

use anyhow::{Context, Result, ensure};
use oot_api::{DefeatGanon, Step};
use ounce_formats::Byml;

use crate::cutscenes::played_set;
use crate::flows::{self, Rewrites};
use crate::gamedata::{self, GameData, Op};
use crate::goals::Goal;
use crate::known::{FlagName, FlowName, flag, flow};
use crate::settings::Trial;
use crate::steps;

/// The bridge's logic module arms its walk-in trigger while the Ganon step
/// is exactly Step01, read as "after Ready and not after this". Nothing else
/// reads this one.
pub const ARMED_UNTIL: &FlagName = flag::DEFEAT_GANON_IS_AFTER_STEP01_EXP;
/// The Ganon step from the start, so the trigger is armed whenever the
/// medallions are in.
const ARMED: Step = DefeatGanon::Step01;

/// The edit that starts Link at [`ARMED`].
pub fn start() -> String {
    steps::saving(ARMED)
}
/// The bridge up from the start: the walk-in scene counts as played, which
/// the bridge's module ORs into creating the bridge. Nothing else: no Light
/// Arrows, no sages, no Ganon step.
pub fn open() -> Vec<String> {
    vec![played_set(flow::GANON_CASTLE_ADULT_FIELD_RAINBOW)]
}
/// The flag saying `trial`'s barrier is removed.
pub(crate) fn removed(trial: Trial) -> String {
    let trial = trial.label();
    format!("InsideGanonCastle_Dungeon_BarrierRemove_{trial}")
}

/// Every barrier in Ganon's Castle down from the start ([`trials_cleared`]).
pub fn trials_done() -> Vec<String> {
    trials_cleared(&Trial::ALL)
}

/// The barriers of the trials in `down` removed from the start: what their
/// barrier scenes leave set, played and removed each, and the count of
/// barriers left. With all six, also all clear and the tower barrier's
/// scene played. That scene's flag is what the tower's lift waits on before
/// it answers a call from the lobby, and what the four pots by the barrier
/// wait on before they spawn (#582). Nothing else: no Ganon step, no
/// bridge.
pub fn trials_cleared(down: &[Trial]) -> Vec<String> {
    if down.is_empty() {
        return Vec::new();
    }
    let left = Trial::ALL.len() - down.len();
    let mut edits = vec![format!(
        "{}={left}",
        flag::INSIDE_GANON_CASTLE_DUNGEON_BARRIER_COUNT
    )];
    if left == 0 {
        edits.push(format!(
            "{}=true",
            flag::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR
        ));
        edits.push(format!(
            "{}=true",
            flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090
        ));
    }
    for &trial in down {
        let removed = removed(trial);
        edits.push(played_set(&removed));
        edits.push(format!("{removed}=true"));
    }
    edits
}

/// Zelda's Light Arrows scene, which also sets Step01.
const ARROWS: (&FlowName, &FlowName) = (flow::ALL_SAGE, flow::MARKET_ADULT_FIELD_GET_ARROW_LIGHT);

/// Keep the trigger armed past Step01 while `goal` isn't met:
/// `step > Step01 || !(goal)`.
pub fn need_goal(root: &mut Byml, gd: &GameData, goal: &Goal) -> Result<()> {
    let own = gamedata::program_mut(root, ARMED_UNTIL)?.len();
    ensure!(own == 2, "{ARMED_UNTIL} isn't one comparison");
    let mut unless_met = goal.program(gd)?;
    unless_met.extend([Op::Not, Op::Or]);
    gamedata::extend(root, ARMED_UNTIL, &unless_met)
}

/// Zelda's Light Arrows scene keeps the Ganon step where it is, so a
/// bridge raised before it isn't rolled back to Step01.
pub fn keep_step(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(ARROWS.0, |flow| {
        let reached = flows::reachable(flow, ARROWS.1)?;
        let armed = (steps::moves_to(flow, ARMED).into_iter())
            .find(|e| reached.contains(e))
            .context("the Light Arrows scene never moves the Ganon step")?;
        flows::step_over(flow, armed)
    })
}

#[cfg(test)]
mod tests {
    use oot_api::Check;
    use ounce_formats::{EventKind, murmur3};

    use crate::dungeon::Dungeon;
    use crate::known::item;
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::{self, GameData};
    use crate::known::{field, flag, flow};
    use crate::rules::{Book, Ctx, Have, MEDALLIONS};
    use crate::settings::{Bombchus, Setting, Settings};
    use crate::world::Era;
    use ounce_romfs::Romfs;

    /// The program Six Medallions wrote before goals: each medallion's
    /// count above 0, ANDed in order, then `NOT`, `OR`.
    fn medallions_as_before(root: &mut Byml) -> Result<()> {
        let mut unless_all = Vec::new();
        for (i, medal) in MEDALLIONS.iter().enumerate() {
            let count = murmur3(gamedata::stock_flag(medal));
            unless_all.push(Op::IntAbove(count, 0));
            if i > 0 {
                unless_all.push(Op::And);
            }
        }
        unless_all.extend([Op::Not, Op::Or]);
        gamedata::extend(root, ARMED_UNTIL, &unless_all)
    }

    /// What arms the trigger once `edit` is made to the game's own data.
    fn armed_until(romfs: &Romfs, edit: impl FnOnce(&mut Byml) -> Result<()>) -> String {
        let gd = GameData::edited(romfs, edit).unwrap();
        gd.expr(ARMED_UNTIL).unwrap().unwrap()
    }

    #[test]
    fn six_medallions_waits_as_it_did_before_goals() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let vanilla = gd.expr(ARMED_UNTIL).unwrap().unwrap();
        let goal = Goal::parse("6 of medallions").unwrap();
        let before = armed_until(&romfs, medallions_as_before);
        let text = armed_until(&romfs, |root| need_goal(root, &gd, &goal));
        // The same six terms ANDed, in the goal's group order.
        let terms = |text: &str| {
            let mut terms: Vec<String> = text.split(" && ").map(str::to_owned).collect();
            terms.sort();
            terms
        };
        assert_eq!(terms(&text), terms(&before));
        assert!(
            text.starts_with(&vanilla) && text.contains("|| !("),
            "{text}"
        );
    }

    #[test]
    fn a_custom_goal_keeps_the_vanilla_step_and_reads_its_terms() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let vanilla = gd.expr(ARMED_UNTIL).unwrap().unwrap();
        let goal = Goal::parse("2 of medallions and beat:gohma").unwrap();
        let text = armed_until(&romfs, |root| need_goal(root, &gd, &goal));
        assert!(
            text.starts_with(&vanilla) && text.contains("|| !("),
            "{text}"
        );
        assert_eq!(text.matches(" > 0").count(), 2 * 15 + 1, "{text}");
    }

    #[test]
    fn a_trial_cleared_alone_leaves_the_tower_barrier_up() {
        let edits = trials_cleared(&[Trial::Water]);
        let count = flag::INSIDE_GANON_CASTLE_DUNGEON_BARRIER_COUNT;
        assert_eq!(edits[0], format!("{count}=5"));
        assert!(edits.contains(&format!("{}=true", removed(Trial::Water))));
        assert!(!edits.contains(&format!("{}=true", removed(Trial::Fire))));
        let clear = flag::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR.get();
        let tower = flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090.get();
        assert!(!edits.iter().any(|e| e.contains(clear) || e.contains(tower)));
        assert!(trials_cleared(&[]).is_empty());
    }

    #[test]
    fn open_and_done_set_flags_the_game_has() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc = gamedata::document(&romfs).unwrap();
        crate::presets::apply(&gd, &mut doc.root, &open()).unwrap();
        crate::presets::apply(&gd, &mut doc.root, &trials_done()).unwrap();
    }

    /// The tower's lift (its lobby call) and the four barrier pots wait on
    /// the tower barrier's scene, which Trials Done marks played (#582).
    #[test]
    fn the_tower_lift_and_barrier_pots_wait_on_the_scene_done_marks() {
        let Some(romfs) = dev_dump() else { return };
        let tower = flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090;
        assert!(trials_done().contains(&format!("{tower}=true")));
        for module in [
            crate::known::module::INSIDE_GANON_CASTLE_LEVEL_ROOM_01_PREFAB_75AF,
            crate::known::module::INSIDE_GANON_CASTLE_LEVEL_ROOM_01_PREFAB_E183,
        ] {
            let graph = Graph::parse(&romfs.read(&crate::graphs::logic(module)).unwrap()).unwrap();
            let reads = graph
                .nodes
                .iter()
                .any(|n| n.str(field::GAME_DATA_NAME_BOOL) == Some(tower.get()));
            assert!(reads, "{module} no longer reads {tower}");
        }
    }

    #[test]
    fn the_four_barrier_pots_require_the_trials_only_on_all_six() {
        let Some(_) = dev_dump() else { return };
        let book = Book::built_in().unwrap();
        let context = |trials: &str| {
            let settings = Settings::from([
                (Setting::GanonsTrials, trials.into()),
                (Setting::Bombchus, Bombchus::Free.into()),
            ]);
            Ctx::unrolled(&crate::start_edits::new_game(&settings).unwrap())
        };
        let all_six = context("all-six");
        let done = context("done");
        let empty = Have::default();
        let mut tools = Have::default();
        for tool in [
            crate::magic::meter::METER,
            item::ARROW_LIGHT,
            item::BOMBCHU_BUNDLE_SMALL,
            item::BOTTLE,
            item::DIN_FIRE,
            item::GAUNTLET_GOLD,
            item::GAUNTLET_SILVER,
            item::GLASS_TRUTH,
            item::HAMMER,
            item::HOOKSHOT,
            item::HOVER_BOOT,
            item::LONGSHOT,
            item::RANGE_BOW,
            item::SHIELD_MIRROR,
        ] {
            tools.add(tool);
        }
        // The castle's small keys, which the light trial's doors ask.
        let castle = Dungeon::GanonsCastle;
        for _ in 0..castle.keys() {
            tools.add(&crate::keys::ring(castle));
        }
        // The trials' silver rupees, each taken: a search sets them as it
        // reaches each rupee's route.
        for slug in [
            "inside-ganon-castle-forest-trial-fan-room",
            "inside-ganon-castle-fire-trial-room",
            "inside-ganon-castle-light-trial-boulder-room",
            "inside-ganon-castle-spirit-trial-armos-room",
        ] {
            book.rupees_of(slug).iter().for_each(|w| tools.set(w));
        }
        for hash in [
            Check::GanonsCastleBarrierPot1,
            Check::GanonsCastleBarrierPot2,
            Check::GanonsCastleBarrierPot3,
            Check::GanonsCastleBarrierPot4,
        ]
        .map(|p| p.hash())
        {
            let rule = book
                .check(hash)
                .unwrap_or_else(|| panic!("no rule for pot {hash}"));
            let cleared = book.need(&rule.needs, &all_six).unwrap();
            assert!(!cleared.met(&empty, Era::Adult));
            assert!(cleared.met(&tools, Era::Adult));
            assert!(
                book.need(&rule.needs, &done)
                    .unwrap()
                    .met(&empty, Era::Adult)
            );
        }
    }

    #[test]
    fn the_light_arrows_leave_the_ganon_step_alone() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        keep_step(&mut rewrites).unwrap();
        let flow = ounce_formats::Flowchart::parse(&rewrites[&flows::rel(ARROWS.0)])
            .unwrap()
            .unwrap();
        let reached = flows::reachable(&flow, ARROWS.1).unwrap();
        let sets = |e: &u16| match &flow.events[*e as usize].kind {
            EventKind::Action { params, .. } => {
                flows::param(params, field::CHALLENGE_NAME).is_some_and(|v| v == flow::DEFEAT_GANON)
            }
            _ => false,
        };
        let moves = flows::running(&flow, steps::PROGRESS);
        assert!(!moves.iter().filter(|e| reached.contains(e)).any(sets));
        assert!(moves.iter().any(|e| reached.contains(e)));
    }
}
