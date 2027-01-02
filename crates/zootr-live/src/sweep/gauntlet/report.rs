//! The gauntlet's report: each place and cell's outcome from the rows a
//! run appends, as `report.md`, and the exit code an agent reads.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::grid::{self, HOLDERS, ITEMS};
use crate::sweep::verdict::Verdict;
use zootr_content::ice_traps;

/// A row's `gauntlet` field: what it records.
pub mod row {
    pub const PLACE: &str = "place";
    /// A map loaded with a load round's items at its module-made holders.
    pub const LOAD: &str = "load";
    pub const CELL: &str = "cell";
    /// A hang seen after a cell's sweep.
    pub const HANG: &str = "hang";
    /// A passing cell's get, missing effects it should have had.
    pub const EFFECT: &str = "effect";
    /// The sweep's row for a passing cell's holder used again.
    pub const REUSE: &str = "reuse";
    /// A passing cell whose holder gave again, or broke, once used again.
    pub const AGAIN: &str = "again";
    pub const REFUSED: &str = "refused";
    /// A cell whose holder the round's seed didn't plan.
    pub const UNPLANNED: &str = "unplanned";
    /// A `holders` cell reloaded, with its outcome.
    pub const PERSIST: &str = "persist";
    /// The sweep's row for a persist cell's use of its holder.
    pub const PERSIST_USE: &str = "persist-use";
    pub const ERROR: &str = "error";
}

/// How a place or cell came out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Outcome {
    Pass,
    Fail(String),
    /// The shuffle refuses the cell: EIE debt, listed, never failing.
    Refused(String),
    /// The sweep has no trigger for the holder yet.
    NoTrigger(String),
    /// The harness broke, not the game.
    Harness(String),
    /// A check lost on a reload with no save since its get: listed, not
    /// failed, until #551 decides what should happen.
    Lost(String),
    /// Failed, then passed in a new game: how it failed.
    Unsteady(String),
}

impl Outcome {
    /// Why it came out so: `pass` for a pass.
    pub fn why(&self) -> &str {
        match self {
            Outcome::Pass => "pass",
            Outcome::Fail(w)
            | Outcome::Refused(w)
            | Outcome::NoTrigger(w)
            | Outcome::Harness(w)
            | Outcome::Lost(w)
            | Outcome::Unsteady(w) => w,
        }
    }

    /// The same outcome, its why saying it came at `step`.
    pub fn during(self, step: &str) -> Self {
        let at = |w: String| format!("{step}: {w}");
        match self {
            Outcome::Pass => Outcome::Pass,
            Outcome::Fail(w) => Outcome::Fail(at(w)),
            Outcome::Refused(w) => Outcome::Refused(at(w)),
            Outcome::NoTrigger(w) => Outcome::NoTrigger(at(w)),
            Outcome::Harness(w) => Outcome::Harness(at(w)),
            Outcome::Lost(w) => Outcome::Lost(at(w)),
            Outcome::Unsteady(w) => Outcome::Unsteady(at(w)),
        }
    }

    /// Whether the game or the harness broke.
    pub fn failed(&self) -> bool {
        matches!(self, Outcome::Fail(_) | Outcome::Harness(_))
    }

    /// This failure and the `second` try's outcome as one: the game's
    /// failure stands over the harness breaking.
    pub fn again(self, second: Self) -> Self {
        match (self, second) {
            (first, Outcome::Pass) => Outcome::Unsteady(first.why().to_owned()),
            (first @ Outcome::Fail(_), Outcome::Harness(_)) => first,
            (_, second) => second,
        }
    }

    fn mark(&self) -> &'static str {
        match self {
            Outcome::Pass => "✅",
            Outcome::Fail(_) => "❌",
            Outcome::Refused(_) => "⛔",
            Outcome::NoTrigger(_) => "⏭",
            Outcome::Harness(_) => "⚠",
            Outcome::Lost(_) => "↩",
            Outcome::Unsteady(_) => "🔁",
        }
    }
}

/// A cell's sweep row as an outcome.
fn swept(row: &Value) -> Outcome {
    match Verdict::deserialize(&row["swept"]["verdict"]) {
        Ok(v) => outcome(&v, row["item_kind"] == grid::ICE_TRAP),
        Err(e) => Outcome::Harness(format!("an unreadable verdict: {e}")),
    }
}

/// A verdict as an outcome. A `trap` cell passes when its get names the
/// trap's disguise.
pub fn outcome(v: &Verdict, trap: bool) -> Outcome {
    match v {
        Verdict::Pass | Verdict::Substituted(_) => Outcome::Pass,
        Verdict::WrongItem(why) if trap && why.contains(ice_traps::POOLED) => Outcome::Pass,
        Verdict::NotSwept(why) => Outcome::NoTrigger(why.clone()),
        Verdict::SetupFailed(_) | Verdict::Neighbour(_) => Outcome::Harness(v.to_string()),
        _ => Outcome::Fail(v.to_string()),
    }
}

/// A hang's words: its signal and what it carries.
pub fn hang_words(hang: &Value) -> String {
    let signal = hang["signal"].as_str().unwrap_or("hang");
    let rest: Vec<String> = (hang.as_object().into_iter().flatten())
        .filter(|(k, _)| *k != "signal")
        .map(|(k, v)| format!("{k} {}", v.as_str().map_or(v.to_string(), str::to_owned)))
        .collect();
    format!("hang: {signal} ({})", rest.join(", "))
}

/// A missed effect's words: what it wanted and what it read.
pub fn effect_words(row: &Value) -> String {
    let text = |m: &Value, k: &str| m[k].as_str().unwrap_or_default().to_owned();
    let missed: Vec<String> = (row["missed"].as_array().into_iter().flatten())
        .map(|m| {
            format!(
                "{} wants {}, read {}",
                text(m, "effect"),
                text(m, "want"),
                text(m, "read")
            )
        })
        .collect();
    format!("effect: {}", missed.join("; "))
}

/// What happened to one place or cell, and its evidence.
#[derive(Debug)]
struct Seen {
    outcome: Outcome,
    evidence: Vec<String>,
}

/// The rows of a run, read into places and cells by name.
#[derive(Default)]
struct Read {
    places: BTreeMap<String, Seen>,
    cells: BTreeMap<String, Seen>,
    loads: BTreeMap<String, Seen>,
    persist: BTreeMap<String, Seen>,
    /// Loads that hung, then landed on a retry, with each hang.
    retried: Vec<(String, Vec<String>)>,
    errors: Vec<String>,
}

fn read(rows: &str) -> Read {
    let mut out = Read::default();
    for line in rows.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            out.errors.push(format!("an unreadable row: {line}"));
            continue;
        };
        let kind = row["gauntlet"].as_str().unwrap_or_default();
        let name = (row["name"].as_str().or(row["cell"].as_str()))
            .unwrap_or_default()
            .to_owned();
        let frame = row["frame"].as_str().map(str::to_owned);
        let why = row["why"].as_str().unwrap_or_default().to_owned();
        let load = row["load"].as_bool() == Some(true);
        match kind {
            row::PLACE | row::LOAD => {
                let outcome = match row.get("hang").filter(|h| !h.is_null()) {
                    Some(h) => Outcome::Fail(hang_words(h)),
                    None => Outcome::Pass,
                };
                // A load's pins say what its map held.
                let pins = (row["pins"].as_array().into_iter().flatten()).map(|p| {
                    let (holder, kind) = (&p["holder"], &p["item_kind"]);
                    format!(
                        "holder {} held {}",
                        holder.as_str().unwrap_or_default(),
                        kind.as_str().unwrap_or_default()
                    )
                });
                let hangs: Vec<String> = (row["tries"].as_array().into_iter().flatten())
                    .filter(|t| !t["hang"].is_null())
                    .map(|t| {
                        format!(
                            "from {}: {}",
                            t["spot"].as_str().unwrap_or_default(),
                            hang_words(&t["hang"])
                        )
                    })
                    .collect();
                if outcome == Outcome::Pass && !hangs.is_empty() {
                    out.retried.push((name.clone(), hangs));
                }
                let evidence = frame.into_iter().chain(pins).collect();
                let seen = Seen { outcome, evidence };
                match kind == row::LOAD {
                    true => out.loads.insert(name, seen),
                    false => out.places.insert(name, seen),
                };
            }
            row::CELL => {
                let cell = row["cell"].as_str().unwrap_or_default().to_owned();
                // Which check of its kind it was: the seed picks one.
                let spot = &row["spot"];
                let check = (spot["custom"].as_str().or(spot["chest_name"].as_str()))
                    .map(|c| format!("{c}, {}", spot["hash"].as_str().unwrap_or_default()));
                let state = row["state"].as_str().map(|s| format!("Link {s}"));
                let kept = (["shots", "notes"].iter())
                    .filter_map(|list| row["swept"][list].as_array())
                    .flatten()
                    .filter_map(|s| s.as_str().map(str::to_owned));
                let mut seen = Seen {
                    outcome: swept(&row),
                    evidence: check.into_iter().chain(state).chain(kept).collect(),
                };
                // The first try's frames stay beside the second's.
                if row["again"] == true
                    && let Some(first) = out.cells.remove(&cell)
                {
                    seen.outcome = first.outcome.again(seen.outcome);
                    seen.evidence = [first.evidence, seen.evidence].concat();
                }
                out.cells.insert(cell, seen);
            }
            row::HANG => {
                let seen = out.cells.entry(name).or_insert(Seen {
                    outcome: Outcome::Pass,
                    evidence: vec![],
                });
                seen.outcome = Outcome::Fail(hang_words(&row["hang"]));
                seen.evidence.extend(frame);
            }
            row::EFFECT => {
                if let Some(seen) = out.cells.get_mut(&name) {
                    seen.outcome = Outcome::Fail(effect_words(&row));
                }
            }
            row::REFUSED | row::UNPLANNED => {
                // A load's holder no teleport reaches waits on a way there.
                let outcome = match (kind == row::REFUSED, load) {
                    (true, _) => Outcome::Refused(why),
                    (false, true) => Outcome::NoTrigger(why),
                    (false, false) => Outcome::Harness(why),
                };
                let into = if load { &mut out.loads } else { &mut out.cells };
                into.insert(name, seen_of(outcome));
            }
            row::PERSIST => {
                out.persist.insert(name, seen_of(outcome_of(&row)));
            }
            row::AGAIN => {
                if let Some(seen) = out.cells.get_mut(&name) {
                    seen.outcome = outcome_of(&row);
                }
            }
            row::PERSIST_USE | row::REUSE => {}
            row::ERROR => out
                .errors
                .push(row["error"].as_str().unwrap_or_default().into()),
            // The sweep's own rows (its spot rows sit in the cell rows).
            "" => {}
            other => out.errors.push(format!("a row of no known kind {other:?}")),
        }
    }
    out
}

/// The outcome a row carries.
fn outcome_of(row: &Value) -> Outcome {
    serde_json::from_value(row["outcome"].clone())
        .unwrap_or_else(|e| Outcome::Harness(format!("an unreadable outcome: {e}")))
}

fn seen_of(outcome: Outcome) -> Seen {
    Seen {
        outcome,
        evidence: vec![],
    }
}

/// `report.md` for the rows of a run named `run`, and its exit code: 1
/// when anything failed, else 2 when the harness broke, a cell or load
/// has no trigger yet or nothing was tried at all, else 0.
pub fn render(rows: &str, run: &str) -> (String, i32) {
    let mut read = read(rows);
    let tried = [&read.places, &read.cells, &read.loads, &read.persist];
    if read.errors.is_empty() && tried.iter().all(|seen| seen.is_empty()) {
        let none = "nothing was tried: no place, cell or load fits what was asked";
        read.errors.push(none.into());
    }
    let mut md = format!("# Gauntlet: {run}\n\n");
    let all = || {
        (read.places.values())
            .chain(read.cells.values())
            .chain(read.loads.values())
            .chain(read.persist.values())
    };
    let count = |f: fn(&Outcome) -> bool| all().filter(|s| f(&s.outcome)).count();
    let fails = count(|o| matches!(o, Outcome::Fail(_)));
    let harness = count(|o| matches!(o, Outcome::Harness(_))) + read.errors.len();
    let untriggered = count(|o| matches!(o, Outcome::NoTrigger(_)));
    let tally = |seen: &BTreeMap<String, Seen>, f: fn(&Outcome) -> bool| {
        seen.values().filter(|s| f(&s.outcome)).count()
    };
    md += "| | Pass | Fail | Refused | No trigger | Harness | Lost | Unsteady |\n|---|---|---|---|---|---|---|---|\n";
    let loads = (!read.loads.is_empty()).then_some(("Loads", &read.loads));
    let persist = (!read.persist.is_empty()).then_some(("Persist", &read.persist));
    let tables = [("Places", &read.places), ("Cells", &read.cells)]
        .into_iter()
        .chain(loads)
        .chain(persist);
    for (label, seen) in tables {
        let _ = writeln!(
            md,
            "| {label} | {} | {} | {} | {} | {} | {} | {} |",
            tally(seen, |o| *o == Outcome::Pass),
            tally(seen, |o| matches!(o, Outcome::Fail(_))),
            tally(seen, |o| matches!(o, Outcome::Refused(_))),
            tally(seen, |o| matches!(o, Outcome::NoTrigger(_))),
            tally(seen, |o| matches!(o, Outcome::Harness(_))),
            tally(seen, |o| matches!(o, Outcome::Lost(_))),
            tally(seen, |o| matches!(o, Outcome::Unsteady(_))),
        );
    }
    if !read.cells.is_empty() {
        grid(&mut md, &read.cells);
    }
    let section = |md: &mut String, title: &str, f: fn(&Outcome) -> Option<&String>| {
        let items: Vec<_> = (read.places.iter().chain(&read.cells))
            .chain(read.loads.iter().chain(&read.persist))
            .filter_map(|(name, s)| Some((name, f(&s.outcome)?, &s.evidence)))
            .collect();
        if items.is_empty() {
            return;
        }
        let _ = writeln!(md, "\n## {title}\n");
        for (name, why, evidence) in items {
            let _ = writeln!(md, "- **{name}**: {why}");
            for e in evidence {
                let _ = writeln!(md, "  - `{e}`");
            }
        }
    };
    section(&mut md, "Failures", |o| match o {
        Outcome::Fail(w) => Some(w),
        _ => None,
    });
    section(&mut md, "Harness", |o| match o {
        Outcome::Harness(w) => Some(w),
        _ => None,
    });
    section(
        &mut md,
        "Unsteady: failed, then passed in a new game",
        |o| match o {
            Outcome::Unsteady(w) => Some(w),
            _ => None,
        },
    );
    if !read.retried.is_empty() {
        let _ = writeln!(md, "\n## Hung, then loaded on a retry\n");
        for (name, hangs) in &read.retried {
            let _ = writeln!(md, "- **{name}**: {}", hangs.join("; "));
        }
    }
    if !read.errors.is_empty() {
        let _ = writeln!(md, "\n## Errors\n");
        for e in &read.errors {
            let _ = writeln!(md, "- {e}");
        }
    }
    section(&mut md, "No trigger yet", |o| match o {
        Outcome::NoTrigger(w) => Some(w),
        _ => None,
    });
    section(&mut md, "Refused (EIE debt)", |o| match o {
        Outcome::Refused(w) => Some(w),
        _ => None,
    });
    section(&mut md, "Lost on reload (#551)", |o| match o {
        Outcome::Lost(w) => Some(w),
        _ => None,
    });
    let code = match (fails, harness + untriggered) {
        (0, 0) => 0,
        (0, _) => 2,
        _ => 1,
    };
    (md, code)
}

/// The holder × item table: a mark a cell, `·` for one not run.
fn grid(md: &mut String, cells: &BTreeMap<String, Seen>) {
    let _ = writeln!(
        md,
        "\n## Grid\n\n✅ pass · ❌ fail · ⛔ refused · ⏭ no trigger · ⚠ harness · 🔁 unsteady\n"
    );
    let head: Vec<&str> = ITEMS.iter().map(|k| k.name).collect();
    let _ = writeln!(md, "| holder | {} |", head.join(" | "));
    let _ = writeln!(md, "|---|{}", "---|".repeat(head.len()));
    for h in &HOLDERS {
        let marks: Vec<&str> = (ITEMS.iter())
            .map(|i| {
                let name = format!("{} × {}", h.name, i.name);
                cells.get(&name).map_or("·", |s| s.outcome.mark())
            })
            .collect();
        if marks.iter().any(|m| *m != "·") {
            let _ = writeln!(md, "| {} | {} |", h.name, marks.join(" | "));
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn lines(rows: &[Value]) -> String {
        rows.iter().map(|r| format!("{r}\n")).collect()
    }

    fn cell(name: &str, item_kind: &str, verdict: Value) -> Value {
        json!({"gauntlet": "cell", "cell": name, "item_kind": item_kind,
               "swept": {"verdict": verdict, "shots": ["end.png"]}})
    }

    #[test]
    fn all_passing_exits_zero() {
        let rows = lines(&[
            json!({"gauntlet": "place", "name": "FakeMap/FakeSpot", "hang": null}),
            cell("pot × song", "song", json!({"verdict": "pass"})),
        ]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 0, "{md}");
        assert!(md.contains("| pot |"), "{md}");
    }

    #[test]
    fn a_hung_load_fails_naming_what_its_map_held() {
        let pins = json!([{"holder": "123", "item_kind": "ammo"}]);
        let rows = lines(&[
            json!({"gauntlet": "load", "name": "FakeMap (round 0)", "pins": pins,
                "hang": {"signal": "black", "secs": 2.0}, "frame": "f.png"}),
            json!({"gauntlet": "refused", "load": true, "name": "9 × song (round 0)", "why": "Fake"}),
            json!({"gauntlet": "unplanned", "load": true, "name": "8 in FakeMap", "why": "no arrival point"}),
        ]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 1, "{md}");
        assert!(md.contains("| Loads | 0 | 1 | 1 | 1 | 0 |"), "{md}");
        assert!(md.contains("holder 123 held ammo"), "{md}");
        // A refused load isn't a cell.
        assert!(md.contains("| Cells | 0 | 0 | 0 | 0 | 0 |"), "{md}");
    }

    #[test]
    fn a_load_that_lands_on_a_retry_passes_naming_the_hang() {
        let tries = json!([{"spot": "FakeSpot", "hang": {"signal": "black"}}, {"spot": "FakeSpot", "hang": null}]);
        let rows = lines(&[
            json!({"gauntlet": "load", "name": "FakeMap (round 0)", "tries": tries, "hang": null}),
        ]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 0, "{md}");
        assert!(
            md.contains("- **FakeMap (round 0)**: from FakeSpot: hang: black"),
            "{md}"
        );
    }

    #[test]
    fn a_hung_place_or_a_wrong_item_fails() {
        let rows = lines(&[json!({"gauntlet": "place", "name": "FakeMap/FakeSpot",
            "hang": {"signal": "black", "secs": 2.4, "map": "FakeMap"}, "frame": "f.png"})]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 1);
        assert!(md.contains("hang: black") && md.contains("`f.png`"), "{md}");
        let rows = lines(&[cell(
            "cow × bottle",
            "bottle",
            json!({"verdict": "wrong_item", "why": "IsGet.Item_Fake"}),
        )]);
        assert_eq!(render(&rows, "fake").1, 1);
    }

    #[test]
    fn a_failure_that_passes_in_a_new_game_is_unsteady() {
        let with = |second: Value| {
            let mut again = cell("pot × song", "song", second);
            again["again"] = json!(true);
            let first = cell("pot × song", "song", json!({"verdict": "nothing"}));
            render(&lines(&[first, again]), "fake")
        };
        let (md, code) = with(json!({"verdict": "pass"}));
        assert_eq!(code, 0, "{md}");
        assert!(
            md.contains("## Unsteady") && !md.contains("## Failures"),
            "{md}"
        );
        let (md, code) = with(json!({"verdict": "setup_failed", "why": "fake"}));
        assert_eq!(code, 1, "the game's failure stands: {md}");
    }

    #[test]
    fn a_failure_names_the_check_that_stood_for_its_kind() {
        let mut row = cell("pot × song", "song", json!({"verdict": "nothing"}));
        row["spot"] = json!({"custom": "Fake Hill Pot 2", "hash": "123"});
        let (md, _) = render(&lines(&[row]), "fake");
        assert!(md.contains("  - `Fake Hill Pot 2, 123`"), "{md}");
    }

    #[test]
    fn round_errors_unplanned_cells_and_bad_rows_break_the_harness() {
        for row in [
            json!({"gauntlet": "error", "round": 0, "error": "too few key chests"}).to_string(),
            json!({"gauntlet": "unplanned", "cell": "pot × song", "why": "no spot"}).to_string(),
            json!({"gauntlet": "fake kind"}).to_string(),
            "{not json".into(),
        ] {
            let (md, code) = render(&format!("{row}\n"), "fake");
            assert_eq!(code, 2, "{md}");
        }
        let rows =
            lines(&[json!({"gauntlet": "error", "round": 0, "error": "too few key chests"})]);
        let (md, _) = render(&rows, "fake");
        assert!(md.contains("## Errors\n\n- too few key chests"), "{md}");
    }

    #[test]
    fn a_hang_after_a_cell_overrides_its_verdict() {
        let rows = lines(&[
            cell("pot × song", "song", json!({"verdict": "nothing"})),
            json!({"gauntlet": "hang", "name": "pot × song", "hang": {"signal": "unread", "why": "x"}}),
        ]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 1);
        assert!(md.contains("hang: unread"), "{md}");
    }

    #[test]
    fn a_get_missing_an_effect_fails_naming_it_and_its_read() {
        let missed = json!([{"effect": "capacity", "want": "Item_FakeBag", "read": "\"\""}]);
        let rows = lines(&[
            cell(
                "small-chest × slingshot",
                "slingshot",
                json!({"verdict": "pass"}),
            ),
            json!({"gauntlet": "effect", "name": "small-chest × slingshot", "missed": missed}),
        ]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 1, "{md}");
        assert!(
            md.contains("effect: capacity wants Item_FakeBag, read \"\""),
            "{md}"
        );
    }

    #[test]
    fn a_check_lost_on_reload_is_listed_but_one_given_again_fails() {
        let persist = |name: &str, outcome: Outcome| json!({"gauntlet": row::PERSIST, "name": name, "outcome": outcome});
        let lost = persist(
            "pot × song (reload)",
            Outcome::Lost("lost on reload".into()),
        );
        let rows = lines(&[
            lost.clone(),
            persist("pot × song (save)", Outcome::Pass),
            json!({"gauntlet": row::PERSIST_USE, "cell": "pot × song", "swept": {}}),
        ]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 0, "{md}");
        assert!(md.contains("| Persist | 1 | 0 | 0 | 0 | 0 | 1 |"), "{md}");
        assert!(md.contains("## Lost on reload (#551)"), "{md}");
        let again = persist("pot × song (save)", Outcome::Fail("gave again".into()));
        let (md, code) = render(&lines(&[lost, again]), "fake");
        assert_eq!(code, 1, "{md}");
        assert!(md.contains("**pot × song (save)**: gave again"), "{md}");
    }

    #[test]
    fn a_get_that_moved_another_check_or_came_twice_fails() {
        let moved = json!({"verdict": "ticks", "why": "moved another check: 7"});
        let (md, code) = render(&lines(&[cell("pot × song", "song", moved)]), "fake");
        assert_eq!(code, 1, "{md}");
        assert!(md.contains("moved another check: 7"), "{md}");
        let again = Outcome::Fail("gave again: pass".into());
        let rows = lines(&[
            cell("pot × song", "song", json!({"verdict": "pass"})),
            json!({"gauntlet": row::REUSE, "cell": "pot × song", "swept": {}}),
            json!({"gauntlet": row::AGAIN, "name": "pot × song", "outcome": again}),
        ]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 1, "{md}");
        assert!(md.contains("gave again"), "{md}");
    }

    #[test]
    fn refused_cells_never_fail_and_untriggered_ones_exit_two() {
        let rows = lines(&[
            json!({"gauntlet": "refused", "cell": "pot × small-key", "why": "uncredited"}),
            cell("pot × song", "song", json!({"verdict": "pass"})),
        ]);
        assert_eq!(render(&rows, "fake").1, 0);
        let rows = lines(&[cell(
            "beehive × song",
            "song",
            json!({"verdict": "not_swept", "why": "out of scope"}),
        )]);
        let (md, code) = render(&rows, "fake");
        assert_eq!(code, 2);
        assert!(md.contains("No trigger yet"), "{md}");
    }

    #[test]
    fn a_run_that_tried_nothing_doesnt_pass() {
        let (md, code) = render("", "fake");
        assert_eq!(code, 2);
        assert!(md.contains("nothing was tried"), "{md}");
    }

    #[test]
    fn a_failed_cell_lists_what_went_wrong_on_the_way() {
        let mut row = cell("shop × song", "song", json!({"verdict": "nothing"}));
        row["swept"]["notes"] = json!(["no shelf shows it"]);
        let (md, _) = render(&lines(&[row]), "fake");
        assert!(md.contains("  - `no shelf shows it`"), "{md}");
    }

    #[test]
    fn a_trap_landing_as_its_disguise_passes_and_a_stall_fails() {
        let trap = format!("{}001", ice_traps::POOLED);
        let rows = lines(&[cell(
            "pot × ice-trap",
            "ice-trap",
            json!({"verdict": "wrong_item", "why": trap}),
        )]);
        assert_eq!(render(&rows, "fake").1, 0);
        let rows = lines(&[cell("cow × song", "song", json!({"verdict": "stall"}))]);
        assert_eq!(render(&rows, "fake").1, 1);
    }
}
