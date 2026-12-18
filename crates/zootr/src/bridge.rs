//! The rainbow bridge at a goal, or open, and Ganon's trials done.
//! See
//! `docs/superpowers/specs/2026-11-12-win-conditions-design.md` and
//! `docs/superpowers/specs/2026-11-21-basic-win-condition-design.md`.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, EventKind, Romfs};

use crate::cutscenes::played_set;
use crate::flows::{self, Rewrites};
use crate::gamedata::{self, GameData, op};
use crate::goals::Goal;
use crate::known::{Name, field, flag, flow};

/// The bridge's logic module arms its walk-in trigger while the Ganon step
/// is exactly Step01, read as "after Ready and not after this". Nothing else
/// reads this one.
pub(crate) const ARMED_UNTIL: &Name = flag::DEFEAT_GANON_IS_AFTER_STEP01_EXP;
/// Step01 from the start, so the trigger is armed whenever the medallions
/// are in.
pub fn start() -> String {
    crate::steps::at(flow::DEFEAT_GANON, "Step01")
}
/// The bridge up from the start: the walk-in scene counts as played, which
/// the bridge's module ORs into creating the bridge. Nothing else: no Light
/// Arrows, no sages, no Ganon step.
pub fn open() -> Vec<String> {
    vec![played_set(field::GANON_CASTLE_ADULT_FIELD_RAINBOW)]
}
/// The six trials in Ganon's Castle, as their barrier flags name them.
const TRIALS: [&str; 6] = ["Light", "Forest", "Water", "Shadow", "Fire", "Spirit"];

/// Every barrier in Ganon's Castle down from the start: what the six
/// barrier scenes leave set, played and removed each, none left and all
/// clear, and the tower barrier's scene played. That scene's flag is what
/// the tower's lift waits on before it answers a call from the lobby, and
/// what the four pots by the barrier wait on before they spawn (#582).
/// Nothing else: no Ganon step, no bridge.
pub fn trials_done() -> Vec<String> {
    let mut edits = vec![
        format!("{}=0", field::INSIDE_GANON_CASTLE_DUNGEON_BARRIER_COUNT),
        format!("{}=true", field::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR),
        format!(
            "{}=true",
            flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090
        ),
    ];
    for trial in TRIALS {
        let removed = format!("InsideGanonCastle_Dungeon_BarrierRemove_{trial}");
        edits.push(played_set(&removed));
        edits.push(format!("{removed}=true"));
    }
    edits
}

/// The six medallions, in the old Six Medallions program's order.
#[cfg(test)]
pub const MEDALLIONS: [&Name; 6] = {
    use crate::known::item;
    [
        item::MEDAL_FOREST,
        item::MEDAL_FIRE,
        item::MEDAL_WATER,
        item::MEDAL_SPIRIT,
        item::MEDAL_SHADOW,
        item::MEDAL_LIGHT,
    ]
};
/// Zelda's Light Arrows scene, which also sets Step01.
const ARROWS: (&Name, &Name) = (flow::ALL_SAGE, field::MARKET_ADULT_FIELD_GET_ARROW_LIGHT);
const STEP: (&Name, &Name) = (
    field::CHALLENGE_SYSTEM_ACTOR,
    flow::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP,
);

/// Keep the trigger armed past Step01 while `goal` isn't met:
/// `step > Step01 || !(goal)`.
pub fn need_goal(root: &mut Byml, gd: &GameData, goal: &Goal) -> Result<()> {
    let program = goal.program(gd)?;
    let values = gamedata::program(root, ARMED_UNTIL)?;
    ensure!(values.len() == 2, "{ARMED_UNTIL} isn't one comparison");
    let first = values[0].as_array()?.to_vec();
    values.extend(gamedata::instructions(&first, &program)?);
    values.push(gamedata::instruction(&first, op::NOT, None)?);
    values.push(gamedata::instruction(&first, op::OR, None)?);
    Ok(())
}

/// Zelda's Light Arrows scene keeps the Ganon step where it is, so a
/// bridge raised before it isn't rolled back to Step01.
pub fn keep_step(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, ARROWS.0, |flow| {
        let reached = flows::reachable(flow, ARROWS.1)?;
        let step01 = flows::running(flow, (STEP.0, STEP.1))
            .into_iter()
            .find(|&e| {
                reached.contains(&e)
                    && match &flow.events[e as usize].kind {
                        EventKind::Action { params, .. } => {
                            flows::param(params, field::CHALLENGE_NAME)
                                .is_some_and(|v| v == flow::DEFEAT_GANON)
                                && flows::param(params, field::STEP_NAME) == Some("Step01")
                        }
                        _ => false,
                    }
            });
        flows::step_over(
            flow,
            step01.context("the Light Arrows scene sets no Step01")?,
        )
    })
}

#[cfg(test)]
mod tests {
    use ounce_formats::{BymlDoc, murmur3};

    use crate::known::item;
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::{self, GameData};
    use crate::known::{field, flag, flow};
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{NewGame, Settings};
    use crate::world::Era;

    /// The program Six Medallions wrote before goals: each medallion's
    /// count above 0, ANDed in order, then `NOT`, `OR`.
    fn medallions_as_before(root: &mut Byml) {
        let values = gamedata::program(root, ARMED_UNTIL).unwrap();
        let first = values[0].as_array().unwrap().to_vec();
        let ins = |code, operand| gamedata::instruction(&first, code, operand).unwrap();
        for (i, medal) in MEDALLIONS.iter().enumerate() {
            let count = murmur3(format!("PouchData.{medal}.{}", flag::STOCK_NUM).as_bytes());
            values.push(ins(op::INT_GREATER, Some(i64::from(count))));
            values.push(ins(op::INT_CONSTANT, Some(0)));
            if i > 0 {
                values.push(ins(op::AND, None));
            }
        }
        values.push(ins(op::NOT, None));
        values.push(ins(op::OR, None));
    }

    #[test]
    fn six_medallions_waits_as_it_did_before_goals() {
        let Some(romfs) = dev_dump() else { return };
        let mut gd = GameData::load(&romfs).unwrap();
        for medal in MEDALLIONS {
            gd.learn(&format!("PouchData.{medal}.{}", flag::STOCK_NUM));
        }
        let fresh = || BymlDoc::parse(&romfs.read(gamedata::PATH).unwrap()).unwrap();
        let (mut before, mut now) = (fresh(), fresh());
        let vanilla = gd.expr(ARMED_UNTIL).unwrap().unwrap();
        medallions_as_before(&mut before.root);
        let goal = Goal::parse("6 of medallions").unwrap();
        need_goal(&mut now.root, &gd, &goal).unwrap();
        // The same six terms ANDed, in the goal's group order.
        let terms = |root: &Byml| {
            let text = render(&gd, root);
            let mut terms: Vec<String> = text.split(" && ").map(str::to_owned).collect();
            terms.sort();
            terms
        };
        assert_eq!(terms(&now.root), terms(&before.root));
        let text = render(&gd, &now.root);
        assert!(
            text.starts_with(&vanilla) && text.contains("|| !("),
            "{text}"
        );
    }

    #[test]
    fn a_custom_goal_keeps_the_vanilla_step_and_reads_its_terms() {
        let Some(romfs) = dev_dump() else { return };
        let mut doc = BymlDoc::parse(&romfs.read(gamedata::PATH).unwrap()).unwrap();
        let gd = GameData::load(&romfs).unwrap();
        let vanilla = gd.expr(ARMED_UNTIL).unwrap().unwrap();
        let goal = Goal::parse("2 of medallions and beat:gohma").unwrap();
        need_goal(&mut doc.root, &gd, &goal).unwrap();
        let text = render(&gd, &doc.root);
        assert!(
            text.starts_with(&vanilla) && text.contains("|| !("),
            "{text}"
        );
        assert_eq!(text.matches(" > 0").count(), 2 * 15 + 1, "{text}");
    }

    #[test]
    fn open_and_done_set_flags_the_game_has() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc = BymlDoc::parse(&romfs.read(gamedata::PATH).unwrap()).unwrap();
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
            crate::known::map::INSIDE_GANON_CASTLE_LEVEL_ROOM_01_PREFAB_75AF,
            crate::known::map::INSIDE_GANON_CASTLE_LEVEL_ROOM_01_PREFAB_E183,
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
        let book = Book::load().unwrap();
        let context = |trials: &str| {
            let settings = Settings::from([
                (crate::settings::TRIALS.into(), trials.into()),
                (crate::settings::BOMBCHUS.into(), "free".into()),
            ]);
            Ctx::new(&NewGame::from_settings(&settings, &[]).unwrap())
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
        let castle = crate::keys::dungeon_in(flag::INSIDE_GANON_CASTLE.get()).unwrap();
        for _ in 0..crate::keys::dungeon(castle).keys {
            tools.add(&crate::key_tints::ring(castle));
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
            13727300571360846696,
            10177407372807102311,
            4656702765770784238,
            9619715366192254862,
        ] {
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

    /// The edited BoolExp, rendered the way `probe data` shows it.
    fn render(gd: &GameData, root: &Byml) -> String {
        let hash = i64::from(murmur3(ARMED_UNTIL.as_bytes()));
        let table = root.as_map().unwrap()["Data"].as_map().unwrap()[flag::BOOL_EXP.get()]
            .as_array()
            .unwrap();
        let entry = table
            .iter()
            .find(|e| e["Hash"].as_int::<i64>().is_ok_and(|h| h == hash))
            .unwrap();
        gd.render(entry).unwrap()
    }

    #[test]
    fn the_light_arrows_leave_the_ganon_step_alone() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        keep_step(&romfs, &mut rewrites).unwrap();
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
        let steps = flows::running(&flow, (STEP.0, STEP.1));
        assert!(!steps.iter().filter(|e| reached.contains(e)).any(sets));
        assert!(steps.iter().any(|e| reached.contains(e)));
    }
}
