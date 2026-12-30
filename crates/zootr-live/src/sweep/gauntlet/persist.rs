//! The gauntlet's persist pass (#551): whether a check stays got once the
//! game reloads. Each `holders` cell is got, then the game quits and
//! Continues twice: first with no save since the get, as a game over
//! reloads, then after [`autosave::EVENT`] has saved it.

use std::collections::BTreeSet;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use anyhow::{Result, bail};
use serde_json::json;

use super::dealt::dealt;
use super::grid::{self, Cell, ITEMS};
use super::report::{self, Outcome, row};
use super::{Gauntlet, Go};
use crate::dev::{Dev, Place, poll};
use crate::live;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::night::{self, HELD_OFF, LOOK, Live, Night, Round};
use crate::sweep::plan::{Planned, Trigger};
use crate::sweep::rows::append;
use crate::sweep::spot::press_through;
use crate::sweep::ticks::Ticks;
use crate::sweep::verdict::Verdict;
use zootr_edits::{autosave, fairies};
use zootr_game::gamedata::GameData;
use zootr_game::savefile;
use zootr_ids::settings::Settings;
use zootr_seed::tracker::Flag;

/// How a cell's check is reloaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// No save since the get: a game over's reload.
    Reload,
    /// After a save.
    Save,
}

impl Variant {
    fn name(self) -> &'static str {
        match self {
            Variant::Reload => "reload",
            Variant::Save => "save",
        }
    }
}

/// How a reload came out: `got`, the check's flag after it, and
/// `gave_again`, whether using the holder again gave its item. A check lost
/// on a reload with no save is its own outcome, not a fail, until #551
/// says what should happen.
pub fn judge(variant: Variant, got: bool, gave_again: bool) -> Outcome {
    match (variant, got, gave_again) {
        (_, _, true) => Outcome::Fail("gave again".into()),
        (_, true, false) => Outcome::Pass,
        (Variant::Reload, false, _) => Outcome::Lost("lost on reload".into()),
        (Variant::Save, false, _) => Outcome::Fail("lost after a save".into()),
    }
}

/// How long a save may take to reach the disk.
const SAVE_WAIT: Duration = Duration::from_secs(20);

/// How far persist's seed sits from the grid's and the loads'.
pub(super) const PERSIST_SEEDS: u64 = 2000;

/// When a save under `dir` last changed, `None` with none.
fn newest(dir: &Path) -> Result<Option<SystemTime>> {
    let mut most = None;
    for path in savefile::files(dir)? {
        most = most.max(Some(path.metadata()?.modified()?));
    }
    Ok(most)
}

/// Whether `flag`, a check's own, reads set.
fn got(dev: &Dev, gd: &GameData, flag: Flag) -> Result<bool> {
    Ok(match flag {
        Flag::Bool(hash) => super::effects::got(&dev.game().get(gd, hash)?),
        Flag::Key(key) => {
            live::key_value(dev.game(), dev.global(), key)?.is_some_and(|(_, v)| v != 0)
        }
    })
}

/// Whether any of `flags` reads set.
fn any_got(dev: &Dev, gd: &GameData, flags: &[Flag]) -> Result<bool> {
    for &flag in flags {
        if got(dev, gd, flag)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `why` names what `holder` gives once its check is got: a taken
/// fairy stands plain, and heals as the game's own.
fn plain(holder: &str, why: &str) -> bool {
    fairies::is_holder(holder) && why.ends_with(fairies::VANILLA.get())
}

/// Whether `p`, a holder that gave its item before, gave one again when its
/// use came to `verdict`. `None` for a use that broke. A holder that can't
/// be used any more, gone from its map say, gives nothing, and one broken
/// again may leave the game's own drop. A fairy dealt a fairy gives the same
/// taken or not, so its second one says nothing.
pub(super) fn gave(p: &Planned, verdict: &Verdict) -> Option<bool> {
    match verdict {
        Verdict::Nothing | Verdict::SetupFailed(_) => Some(false),
        Verdict::WrongItem(why) => Some(!p.trigger.drops() && !plain(&p.spot.holder, why)),
        Verdict::Pass if plain(&p.spot.holder, &p.spot.item) => Some(false),
        Verdict::Pass | Verdict::Ticks(_) | Verdict::Substituted(_) | Verdict::Mismatch(_) => {
            Some(true)
        }
        _ => None,
    }
}

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// Save the game through [`autosave::EVENT`], pressing A through any
    /// event that holds it off, and wait for the save to land.
    fn save(&mut self, live: &Live) -> Result<()> {
        let Some(dir) = live.save.as_deref() else {
            bail!("the game's save folder isn't known");
        };
        let before = newest(dir)?;
        // A menu or shop screen can take the event without saving: back out
        // of it and ask once more.
        for _ in 0..2 {
            press_through(&mut self.input, HELD_OFF, || {
                live.dev.start(autosave::EVENT)
            })?;
            if poll(SAVE_WAIT, LOOK / 4, || Ok(newest(dir)? > before))? {
                return Ok(());
            }
            for _ in 0..3 {
                self.input.press("B")?;
                sleep(LOOK);
            }
        }
        bail!(
            "{} didn't save within {SAVE_WAIT:?}, twice",
            autosave::EVENT
        )
    }

    /// The persist pass on `seed`: each of `cells` got, reloaded with no
    /// save, got again if lost, then saved and reloaded and used again.
    pub(super) fn persist_round(
        &mut self,
        g: &Gauntlet,
        seed: u64,
        cells: &[Cell],
        (settings, places): (&Settings, &BTreeSet<Place>),
    ) -> Result<Go> {
        let rows = self.results();
        eprintln!("persist: seed {seed}, {} cells", cells.len());
        if self.turn_lost(g)? {
            return Ok(Go::Stop);
        }
        self.stop();
        let extras = dealt(self.romfs, cells)?;
        let planned = night::pool(self.romfs, self.target, seed, (settings, &extras), places)?;
        let spots: Vec<_> = planned.iter().map(|p| p.spot.clone()).collect();
        let ticks = Ticks::new(self.romfs, self.gd, &spots)?;
        let shots = self.dir.join(format!("persist-{seed}"));
        std::fs::create_dir_all(&shots)?;
        let at = Round {
            round: 0,
            seed,
            mix: "gauntlet",
            places,
            shots: &shots,
            rows: &rows,
            ticks: Some(&ticks),
            spent: false,
        };
        let known = self.known();
        let mut live = self.start()?;
        self.save(&live)?;
        for c in cells {
            if self.turn_lost(g)? {
                return Ok(Go::Stop);
            }
            let name = c.name();
            // The pass's own row: an unplanned one is the grid's cell.
            let unplanned = |why: String| recorded(&name, &Outcome::Harness(why));
            let Some(spot) = planned.iter().find(|p| p.spot.hash == c.holder) else {
                let why = format!("the seed plans no spot at holder {}", c.holder);
                append(&rows, &unplanned(why))?;
                continue;
            };
            let Some(flags) = ticks.flags(c.holder) else {
                let why = format!("no flag says holder {} was checked", c.holder);
                append(&rows, &unplanned(why))?;
                continue;
            };
            let cell = Persisted {
                first: night::at_known(spot, &known),
                trap: ITEMS[c.item_kind].name == grid::ICE_TRAP,
                name,
                flags,
            };
            let clean = match self.persist_cell(&mut live, &at, &cell) {
                Ok(clean) => clean,
                Err(e) => {
                    cell.record(&at, None, &Outcome::Harness(format!("{e:#}")))?;
                    false
                }
            };
            if !clean {
                live = self.start()?;
                self.save(&live)?;
            }
        }
        Ok(Go::On)
    }

    /// Set the rest of a check's `flags` once one is got, so a use after
    /// can't give the item of one Link left.
    pub(super) fn spend(&self, live: &Live, flags: &[Flag]) -> Result<()> {
        if any_got(&live.dev, self.gd, flags)? {
            for flag in flags {
                if let &Flag::Bool(hash) = flag {
                    live.dev.game().set(hash, "true")?;
                }
            }
        }
        Ok(())
    }

    /// Persist `cell` on `live`'s game: its get, the reload with no save,
    /// then the saved reload and its holder used again, unless its trigger
    /// plays the event itself. Whether the game is still fit for the next
    /// cell.
    fn persist_cell(&mut self, live: &mut Live, at: &Round, cell: &Persisted) -> Result<bool> {
        let verdict = self.used(live, at, cell, "get")?;
        match cell.outcome(&verdict) {
            Outcome::Pass => {}
            // Nothing was got, so nothing reloads.
            o @ (Outcome::NoTrigger(_) | Outcome::Refused(_)) => {
                cell.record(at, None, &o)?;
                return Ok(true);
            }
            o => {
                cell.record(at, None, &o.during("the get"))?;
                return Ok(!verdict.broke() && !night::stuck(&verdict));
            }
        }
        *live = self.resume(live)?;
        let kept = any_got(&live.dev, self.gd, &cell.flags)?;
        let reload = Variant::Reload;
        cell.record(at, Some(reload), &judge(reload, kept, false))?;
        if !kept {
            let again = self.used(live, at, cell, "get again")?;
            let outcome = cell.outcome(&again);
            if outcome != Outcome::Pass {
                cell.record(at, None, &outcome.during("the get again"))?;
                return Ok(false);
            }
        }
        self.spend(live, &cell.flags)?;
        self.save(live)?;
        *live = self.resume(live)?;
        let kept = any_got(&live.dev, self.gd, &cell.flags)?;
        let gave = match cell.first.trigger {
            // Playing the event skips the holder's own check (a Great
            // Fairy's appeared flag), so it gives whatever the save holds.
            Trigger::Play { .. } => false,
            _ => {
                let at = Round { spent: true, ..*at };
                let verdict = self.used(live, &at, cell, "use again")?;
                match gave(&cell.first, &verdict) {
                    Some(gave) => gave,
                    None => {
                        let broke = cell.outcome(&verdict).during("the use again");
                        cell.record(&at, None, &broke)?;
                        return Ok(false);
                    }
                }
            }
        };
        cell.record(at, Some(Variant::Save), &judge(Variant::Save, kept, gave))?;
        Ok(true)
    }

    /// Sweep `cell`'s holder once, the row tagged `why`.
    fn used(&mut self, live: &Live, at: &Round, cell: &Persisted, why: &str) -> Result<Verdict> {
        let tag = json!({"gauntlet": row::PERSIST_USE, "cell": cell.name, "use": why});
        let name = format!("{} ({why})", cell.name);
        self.spot(&live.dev, at, &cell.first, &name, &tag)
    }
}

/// A `holders` cell the persist pass reloads.
struct Persisted {
    name: String,
    /// Its spot, from the side earlier nights reached it.
    first: Planned,
    /// Its check's own flag, then those of the holders Link could have
    /// taken in its place.
    flags: Vec<Flag>,
    /// It holds an ice trap.
    trap: bool,
}

impl Persisted {
    fn outcome(&self, v: &Verdict) -> Outcome {
        report::outcome(v, self.trap)
    }

    /// Its row for `variant`, or for the cell when none was reached.
    fn record(&self, at: &Round, variant: Option<Variant>, outcome: &Outcome) -> Result<()> {
        let name = match variant {
            Some(v) => format!("{} ({})", self.name, v.name()),
            None => self.name.clone(),
        };
        append(at.rows, &recorded(&name, outcome))
    }
}

/// The pass's row for `name`.
fn recorded(name: &str, outcome: &Outcome) -> serde_json::Value {
    json!({"gauntlet": row::PERSIST, "name": name, "outcome": outcome})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sweep::watch::MESSAGE;
    use zootr_game::known::map;

    #[test]
    fn a_reload_keeps_passes_and_a_loss_is_its_own_outcome_or_a_fail() {
        assert_eq!(judge(Variant::Reload, true, false), Outcome::Pass);
        assert_eq!(judge(Variant::Save, true, false), Outcome::Pass);
        assert_eq!(
            judge(Variant::Reload, false, false),
            Outcome::Lost("lost on reload".into())
        );
        assert_eq!(
            judge(Variant::Save, false, false),
            Outcome::Fail("lost after a save".into())
        );
        for (variant, got) in [(Variant::Save, true), (Variant::Save, false)] {
            assert_eq!(
                judge(variant, got, true),
                Outcome::Fail("gave again".into())
            );
        }
    }

    #[test]
    fn only_a_taken_fairys_heal_is_no_second_give() {
        let heal = format!("{MESSAGE} {}", fairies::VANILLA);
        assert!(plain(fairies::VANILLA.get(), &heal));
        assert!(!plain(fairies::VANILLA.get(), "Item_Fake"));
        assert!(!plain("Obj_Fake", &heal));
    }

    #[test]
    fn a_spent_holder_gives_nothing_but_a_broken_ones_own_drop() {
        let chest = Planned::open(map::KOKIRI_FOREST_CHILD);
        let mut pot = chest.clone();
        if let Trigger::Open { broken, .. } = &mut pot.trigger {
            *broken = true;
        }
        let wrong = Verdict::WrongItem("Item_Fake".into());
        for (verdict, by_chest, by_pot) in [
            (Verdict::Nothing, Some(false), Some(false)),
            (
                Verdict::SetupFailed(String::new()),
                Some(false),
                Some(false),
            ),
            (Verdict::Pass, Some(true), Some(true)),
            (Verdict::Ticks(String::new()), Some(true), Some(true)),
            (wrong, Some(true), Some(false)),
            (Verdict::Stall, None, None),
        ] {
            assert_eq!(gave(&chest, &verdict), by_chest, "{verdict}");
            assert_eq!(gave(&pot, &verdict), by_pot, "{verdict}");
        }
        let mut fairy = chest;
        fairy.spot.holder = fairies::VANILLA.to_string();
        assert_eq!(gave(&fairy, &Verdict::Pass), Some(true));
        fairy.spot.item = fairies::VANILLA.to_string();
        assert_eq!(gave(&fairy, &Verdict::Pass), Some(false));
    }

    #[test]
    fn a_game_that_failed_a_step_fails_the_cell_not_the_harness() {
        let wrong = Outcome::Fail("wrong_item: Item_Fake".into()).during("the get");
        let row = recorded("pot × song", &wrong);
        let (md, code) = report::render(&format!("{row}\n"), "fake");
        assert_eq!(code, 1, "{md}");
        assert!(md.contains("the get: wrong_item"), "{md}");
        let menu = Outcome::Harness("setup_failed: a menu".into()).during("the get");
        let row = recorded("pot × song", &menu);
        assert_eq!(report::render(&format!("{row}\n"), "fake").1, 2);
    }

    #[test]
    fn a_holder_persist_cant_plan_leaves_the_grids_result() {
        let cell = json!({"gauntlet": row::CELL, "cell": "pot × song", "item_kind": "song",
            "swept": {"verdict": {"verdict": "nothing"}, "shots": []}});
        let unplanned = recorded("pot × song", &Outcome::Harness("no flag".into()));
        let (md, code) = report::render(&format!("{cell}\n{unplanned}\n"), "fake");
        assert_eq!(code, 1, "{md}");
    }

    #[test]
    fn the_newest_save_is_the_latest_progress_file() {
        let dir = scratch::dir("zootr-test-persist-newest");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(newest(&dir).unwrap(), None);
        std::fs::create_dir_all(dir.join("slot_00")).unwrap();
        std::fs::write(dir.join("slot_00/caption.sav"), b"x").unwrap();
        assert_eq!(newest(&dir).unwrap(), None, "only progress saves count");
        std::fs::write(dir.join("slot_00/progress.sav"), b"x").unwrap();
        assert!(newest(&dir).unwrap().is_some());
    }
}
