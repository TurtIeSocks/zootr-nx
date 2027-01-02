//! `zootr gauntlet`: every place loaded and every item kind tried at every
//! holder kind, on seeds with every check kind shuffled. It fails, with a
//! frame, on a hung load (the black screen players hit entering an area,
//! #425, #469), a crash, a stall or a wrong item. No vision model: each
//! verdict comes from memory, the process and frame pixels. Specs:
//! `docs/superpowers/specs/2026-11-25-gauntlet-design.md`, and
//! `2026-11-27-gauntlet-v2-design.md` beside it for the loads.

pub mod cast;
mod dealt;
pub mod effects;
pub mod grid;
pub mod hang;
pub mod loads;
pub mod nightly;
mod persist;
pub mod report;
mod reuse;
pub mod script;
pub mod state;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;
use serde_json::json;

use self::cast::Cast;
use self::dealt::dealt;
use self::effects::{Checks, Got, Reads};
use self::grid::{Cell, HOLDERS, ITEMS, Run};
use self::hang::{Hang, Limits, Watched};
use self::loads::Load;
use self::report::{Outcome, row};
use self::state::State;
use super::judge::Judge;
use super::night::{self, Known, Live, Night, Round};
use super::plan::Planned;
use super::rows::append;
use super::spot::teleport;
use super::ticks::Ticks;
use super::verdict::Verdict;
use crate::dev::{self, Place};
use crate::play::Input;
use zootr_edits::narrowing;
use zootr_game::known::ItemName;
use zootr_game::names::slug;
use zootr_ids::settings::{
    Bombchus, DungeonKeys, IceTraps, KeyMode, KeyRings, Setting, Settings, SilverMode,
    SilverRupees, WinCondition,
};
use zootr_ids::starting;
use zootr_ids::vocab::Item;
use zootr_logic::holders::silver;
use zootr_logic::keys;
use zootr_seed::generate::Extras;

/// What a gauntlet runs, and how it fails.
#[derive(Debug)]
pub struct Gauntlet {
    pub run: Run,
    /// Only these holder kinds, all with none.
    pub holders: Vec<String>,
    /// Only these item kinds, all with none.
    pub items: Vec<String>,
    /// The holder kinds that take the check their row names, not the one
    /// the seed picks.
    pub named: Vec<String>,
    /// Only these checks, by name, in place of the holder kinds.
    pub checks: Vec<String>,
    /// Link's state in every round, `None` for the one its seed gives.
    pub state: Option<State>,
    /// Tour only the places whose `MAP/SPOT` holds one of these, all with
    /// none.
    pub places: Vec<String>,
    /// Stop at the first failure.
    pub fail_fast: bool,
    /// Loads deal only [`loads::QUICK`].
    pub quick: bool,
    /// How long a black screen or a load may last.
    pub limits: Limits,
    /// The first round's seed, each next round's one more. `None` for one
    /// from the clock.
    pub seed: Option<u64>,
    /// The turn the run holds ([`zootr_services::turn::harness`]): once it's lost,
    /// the run stops before touching the game again. `None` in tests.
    pub turn: Option<std::sync::mpsc::Receiver<()>>,
}

impl Gauntlet {
    /// Whether the run has lost its game's turn.
    fn lost(&self) -> bool {
        self.turn.as_ref().is_some_and(zootr_services::turn::lost)
    }

    /// The first round's seed, one from the clock when none was asked for.
    fn first_seed(&self) -> u64 {
        (self.seed).unwrap_or_else(|| zootr_game::rng::time_seed() % 1_000_000)
    }
}

/// The file the report goes to, beside the rows.
pub const REPORT: &str = "report.md";

/// The settings every gauntlet seed has: the sweep's widest mix, with keys
/// shuffled, ice traps, and the check kinds it leaves off. Link starts
/// without the Slingshot, so its cell is a first get (#548), and with what
/// has an item kind come as itself: arrows are a rupee until he has a bow, a
/// magic jar until he has the meter, and Bombchus take a bag. Everything
/// else a kind needs is one part of a choice: a dungeon's keys as a ring
/// and a puzzle's silver rupees as a pouch, the rest one by one.
pub fn settings() -> Result<Settings> {
    let (_, mut s) = night::mix(night::pinned("everything")?);
    let start: Vec<Item> = (night::START.into_iter())
        .filter(|&item| item != Item::Slingshot)
        .chain([Item::Bow, Item::MagicMeter, Item::BombchuBag])
        .chain([Item::KokirisFeather, Item::RocsFeather])
        .collect();
    s.set(Setting::StartInventory, &starting::Start::of(&start));
    s.set(Setting::Keys, DungeonKeys::Anywhere);
    s.set(Setting::IceTraps, IceTraps::Some);
    s.set(Setting::Bombchus, Bombchus::Bag);
    s.set(Setting::WinCondition, WinCondition::TriforceHunt);
    s.set(Setting::KeyRings, KeyRings::Random);
    for dungeon in keys::DUNGEONS {
        let mode = match dungeon == grid::RING_OF {
            true => KeyMode::Rings,
            false => KeyMode::Singles,
        };
        s.set(keys::part(dungeon), mode);
    }
    s.set(Setting::SilverRupees, SilverRupees::Mixed);
    for (nn, _) in silver::numbered() {
        let mode = match nn == grid::POUCH_OF {
            true => SilverMode::Pouches,
            false => SilverMode::Shuffled,
        };
        s.set(silver::part(nn), mode);
    }
    for id in [
        // Keys take the place of the key chests' rupees.
        Setting::Chests,
        Setting::ProgressiveItems,
        Setting::LooseItems,
        Setting::ShuffleMasks,
        Setting::TradeChain,
        Setting::ShuffleJump,
        Setting::RunningRace,
        Setting::Beggar,
        // Its first bag has a get text only while it's shuffled.
        Setting::ShuffleStickBag,
        Setting::MasterSwordShuffle,
        Setting::EnemyDropsSmall,
        Setting::EnemyDropsTough,
        Setting::EnemyDropsMiniBosses,
        Setting::Fairies,
        Setting::ButterflyFairies,
        Setting::Fishsanity,
        // `dev fish` reels as it needs: vanilla's fight shakes it off.
        Setting::FastFishing,
        // A cell can't wait three days for his sword.
        Setting::BiggoronNoClock,
    ] {
        s.set(id, true);
    }
    Ok(s)
}

/// A round's seed, installed with its cells placed.
struct Laid {
    /// The round and its seed.
    at: (usize, u64),
    /// What Link has in it.
    state: State,
    planned: Vec<Planned>,
    /// Its folder of shots.
    shots: PathBuf,
    known: Known,
    /// What ticks each of its checks.
    ticks: Ticks,
}

/// Whether the run goes on after a place or cell.
#[derive(PartialEq)]
enum Go {
    On,
    Stop,
}

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// Run `g` and write its report. Returns the exit code
    /// [`report::render`] gives.
    pub fn gauntlet(&mut self, g: &Gauntlet) -> Result<i32> {
        self.opened()?;
        let places = dev::places(self.romfs)?;
        let settings = settings()?;
        let seed = g.first_seed();
        let asked = match g.checks.is_empty() {
            true => None,
            false => {
                let planned = Cast::choices(self.romfs, &settings, &places, seed)?;
                Some(cast::asked(&g.checks, &g.items, &planned)?)
            }
        };
        let picked = |cells: Vec<Cell>| match &asked {
            Some(asked) if !cells.is_empty() => Ok(asked.clone()),
            _ => grid::filtered(cells, &g.holders, &g.items),
        };
        let (cells, persists) = (picked(g.run.cells())?, picked(g.run.persists())?);
        let cast = match g.run {
            // Each item in a chest that has never failed, so what fails is
            // the item.
            Run::Items => Cast::named(),
            _ if asked.is_some() || (cells.is_empty() && persists.is_empty()) => Cast::named(),
            _ => Cast::of(self.romfs, &settings, &places, (seed, &g.named))?,
        };
        let (cells, persists) = (cast.deal(cells), cast.deal(persists));
        let refused = refusals(self.romfs, &settings, &cells)?;
        let effects = Checks::all(self.gd, self.romfs)?;
        let mut rounds = grid::rounds(&cells);
        // The tour runs on round 0's seed: a seed is needed even with no cells.
        if g.run.tours() && rounds.is_empty() {
            rounds.push(vec![]);
        }
        eprintln!(
            "gauntlet {:?}: {} cells in {} rounds, seed {seed}",
            g.run,
            cells.len(),
            rounds.len()
        );
        let mut stopped = false;
        for (r, cells) in rounds.iter().enumerate() {
            let round = (r, seed.wrapping_add(r as u64));
            let cells = split(cells, &refused);
            let ran = self.gauntlet_round(g, round, cells, (&settings, &effects), &places);
            if self.ended(g, r, ran)? {
                stopped = true;
                break;
            }
        }
        let kinds = loads::kinds(g.run.loads(g.quick), &g.items);
        if !stopped && !kinds.is_empty() {
            let mut landed = BTreeMap::new();
            let mut holders = vec![];
            for h in loads::holders(self.romfs, &settings, &places)? {
                if !picks(&g.places, &format!("{}/{}", h.map, h.hash)) {
                    continue;
                }
                match places.iter().find(|p| p.map == h.map) {
                    Some(place) => _ = landed.insert(h.hash, place),
                    None => {
                        let why = format!("no arrival point in {}: an event's map", h.map);
                        let row = json!({"gauntlet": row::UNPLANNED, "load": true,
                            "name": format!("{} in {}", h.hash, h.map), "why": why});
                        append(&self.results(), &row)?;
                        continue;
                    }
                }
                holders.push(h);
            }
            let rounds = loads::rounds(&holders, &kinds);
            let maps: BTreeSet<_> = landed.values().map(|p| &p.map).collect();
            let (h, m, r) = (holders.len(), maps.len(), rounds.len());
            eprintln!("loads: {h} holders in {m} maps, {r} rounds");
            for (r, round) in rounds.iter().enumerate() {
                let at = (r, seed.wrapping_add(LOAD_SEEDS + r as u64));
                let ran = self.load_round(g, at, round, (&settings, &landed), &places);
                if self.ended(g, r, ran)? {
                    stopped = true;
                    break;
                }
            }
        }
        if !stopped && !persists.is_empty() {
            let refused = refusals(self.romfs, &settings, &persists)?;
            let (placed, refused) = split(&persists, &refused);
            for (c, why) in refused {
                let refused = Outcome::Refused(why.clone());
                let row = json!({"gauntlet": row::PERSIST, "name": c.name(), "outcome": refused});
                append(&self.results(), &row)?;
            }
            let at = seed.wrapping_add(persist::PERSIST_SEEDS);
            let ran = self.persist_round(g, at, &placed, (&settings, &places));
            self.ended(g, 0, ran)?;
        }
        self.stop();
        self.reported(g, seed)
    }

    /// Make the run's folder, which must hold no rows yet: the report reads
    /// every row there is.
    fn opened(&mut self) -> Result<()> {
        // Settling presses A through arrival text, and cells press buttons.
        self.input.keys().context("the gauntlet presses buttons")?;
        std::fs::create_dir_all(&self.dir)?;
        ensure!(
            !self.results().exists(),
            "{} holds an earlier run's rows: give this one a folder of its own",
            self.dir.display()
        );
        Ok(())
    }

    /// Write the report of the rows so far. Returns the exit code
    /// [`report::render`] gives.
    fn reported(&self, g: &Gauntlet, seed: u64) -> Result<i32> {
        let rows = match std::fs::read_to_string(self.results()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            rows => rows?,
        };
        let (md, code) = report::render(&rows, &format!("{:?}, seed {seed}", g.run));
        std::fs::write(self.dir.join(REPORT), md)?;
        Ok(code)
    }

    /// Round `r` on `seed`: its refused cells listed, the `placed` ones
    /// placed, the tour first in round 0 when the run tours, then each cell.
    fn gauntlet_round(
        &mut self,
        g: &Gauntlet,
        (r, seed): (usize, u64),
        (placed, refused): (Vec<Cell>, Vec<&(Cell, String)>),
        (settings, effects): (&Settings, &[Checks]),
        places: &BTreeSet<Place>,
    ) -> Result<Go> {
        let Some(laid) = self.lay(g, (r, seed), (&placed, &refused), settings, places)? else {
            return Ok(Go::Stop);
        };
        let shots = &laid.shots;
        let mut live = self.start()?;
        if r == 0 && g.run.tours() {
            if self.tour(g, &mut live, places, shots)? == Go::Stop {
                return Ok(Go::Stop);
            }
            // The cells start clean, on a new game of their own.
            if !placed.is_empty() {
                live = self.start()?;
            }
        }
        for c in &placed {
            if self.turn_lost(g)? {
                return Ok(Go::Stop);
            }
            let outcome = self.cell(g, &mut live, (&laid, effects, places), c, false)?;
            if g.fail_fast && matches!(outcome, Outcome::Fail(_)) {
                return Ok(Go::Stop);
            }
        }
        Ok(Go::On)
    }

    /// List round `r`'s `refused` cells, then install `seed` with the
    /// `placed` ones placed. `None` once the turn is lost.
    fn lay(
        &mut self,
        g: &Gauntlet,
        (r, seed): (usize, u64),
        (placed, refused): (&[Cell], &[&(Cell, String)]),
        settings: &Settings,
        places: &BTreeSet<Place>,
    ) -> Result<Option<Laid>> {
        for (c, why) in refused {
            let row = json!({"gauntlet": row::REFUSED, "cell": c.name(), "round": r, "why": why});
            append(&self.results(), &row)?;
        }
        let extras = dealt(self.romfs, placed)?;
        let state = g.state.unwrap_or_else(|| State::of(seed));
        let settings = &state.settings(settings);
        eprintln!(
            "round {r}: seed {seed}, Link {}, {} cells, {} refused",
            state.name(),
            placed.len(),
            refused.len()
        );
        // A seed installed without the hold replaces another session's.
        if self.turn_lost(g)? {
            return Ok(None);
        }
        self.stop();
        let planned = night::pool(self.romfs, self.target, seed, (settings, &extras), places)?;
        let shots = self.dir.join(format!("round-{r:02}-{seed}"));
        std::fs::create_dir_all(&shots)?;
        let spots: Vec<_> = planned.iter().map(|p| p.spot.clone()).collect();
        let ticks = Ticks::new(self.romfs, self.gd, &spots)?;
        Ok(Some(Laid {
            ticks,
            at: (r, seed),
            state,
            planned,
            shots,
            known: self.known(),
        }))
    }

    /// Try cell `c` of a `laid` round, `again` for a second try, and record
    /// how it came out.
    fn cell(
        &mut self,
        g: &Gauntlet,
        live: &mut Live,
        (laid, effects, places): (&Laid, &[Checks], &BTreeSet<Place>),
        c: &Cell,
        again: bool,
    ) -> Result<Outcome> {
        let (round, seed) = laid.at;
        let rows = self.results();
        let name = c.name();
        let Some(spot) = laid.planned.iter().find(|p| p.spot.hash == c.holder) else {
            let why = format!("the seed plans no spot at holder {}", c.holder);
            append(
                &rows,
                &json!({"gauntlet": row::UNPLANNED, "cell": name, "round": round, "why": why}),
            )?;
            return Ok(Outcome::Harness(why));
        };
        let at = Round {
            round,
            seed,
            mix: "gauntlet",
            places,
            shots: &laid.shots,
            rows: &rows,
            ticks: Some(&laid.ticks),
            spent: false,
        };
        // Said, not failed: the cell is worth a try all the same.
        let state = match self.ready(live, laid.state) {
            Ok(()) => laid.state.name(),
            Err(e) => format!("not {}: {e:#}", laid.state.name()),
        };
        let tag = json!({
            "gauntlet": row::CELL, "cell": name, "again": again, "state": state,
            "holder_kind": HOLDERS[c.holder_kind].name, "item_kind": ITEMS[c.item_kind].name,
        });
        let mut first = night::at_known(spot, &laid.known);
        if c.leads() && c.is_named() {
            first = first.by_sword();
        }
        let checks = &effects[c.item_kind];
        let effects = (checks, checks.read(&live.dev, self.gd));
        // A second try's frames stand beside the first's.
        let tried = if again {
            format!("{name} (again)")
        } else {
            name.clone()
        };
        let other = laid.state.aged(&mut first, spot.child);
        let mut verdict = self.spot(&live.dev, &at, &first, &tried, &tag)?;
        if let Some(other) = other
            && night::unused(&verdict)
        {
            first.child = Some(other);
            let name = format!("{tried} (at the other age)");
            verdict = self.spot(&live.dev, &at, &first, &name, &tag)?;
        }
        let got = Got {
            item: &ItemName::of(&spot.spot.item),
            full: laid.state == State::Full,
        };
        let outcome =
            self.after_cell(g, live, (&verdict, effects, got), (c, &name), &laid.shots)?;
        match outcome {
            Outcome::Pass => self.reused(live, &at, (c, &tried), &first),
            _ => Ok(outcome),
        }
    }

    /// Read a passing cell's `effects` against what they read before it,
    /// look for a hang after a cell that didn't give its item, record
    /// either, and restart the game when the cell broke it. How the cell
    /// came out, those two counted.
    fn after_cell(
        &mut self,
        g: &Gauntlet,
        live: &mut Live,
        (verdict, (checks, before), got): (&Verdict, (&Checks, Result<Reads>), Got),
        (c, name): (&Cell, &str),
        shots: &Path,
    ) -> Result<Outcome> {
        let trap = ITEMS[c.item_kind].name == grid::ICE_TRAP;
        let mut outcome = report::outcome(verdict, trap);
        let missed = match verdict {
            // What stood in for the item has none of its effects.
            Verdict::Pass => before
                .and_then(|was| Ok(checks.missed(got, &was, &checks.read(&live.dev, self.gd)?)))
                .unwrap_or_else(|e| vec![effects::unread(&e)]),
            _ => vec![],
        };
        if !missed.is_empty() {
            let row = json!({"gauntlet": row::EFFECT, "name": name, "missed": missed});
            outcome = Outcome::Fail(report::effect_words(&row));
            append(&self.results(), &row)?;
        }
        let hang = match outcome {
            Outcome::Pass | Outcome::NoTrigger(_) => None,
            _ => {
                let frame = shots.join(format!("{}-hang.png", slug(name)));
                hang::probe(&live.dev, &mut self.input, g.limits, &frame).map(|h| (h, frame))
            }
        };
        if let Some((hang, frame)) = &hang {
            dump(&mut self.input);
            outcome = Outcome::Fail(report::hang_words(&json!(hang)));
            let frame = frame.exists().then_some(frame);
            let row = json!({"gauntlet": row::HANG, "name": name, "hang": hang, "frame": frame});
            append(&self.results(), &row)?;
        }
        // The run ends here, with the game left as the failure had it.
        if g.fail_fast && matches!(outcome, Outcome::Fail(_)) {
            return Ok(outcome);
        }
        if live.after(verdict) || hang.is_some() || night::stuck(verdict) {
            *live = self.start()?;
        }
        Ok(outcome)
    }

    /// Whether a round's end, `ran`, ends the run: a stop, or an error
    /// under `--fail-fast`. An error is recorded either way.
    fn ended(&self, g: &Gauntlet, r: usize, ran: Result<Go>) -> Result<bool> {
        match ran {
            Ok(go) => Ok(go == Go::Stop),
            Err(e) => {
                self.errored(r, &e)?;
                Ok(g.fail_fast)
            }
        }
    }

    /// Record the error that ended round `r` early.
    fn errored(&self, r: usize, e: &anyhow::Error) -> Result<()> {
        eprintln!("round {r} ended early: {e:#}");
        let error = json!({"gauntlet": row::ERROR, "round": r, "error": format!("{e:#}")});
        append(&self.results(), &error)
    }

    /// Load round `r` on `seed`: `round`'s items pinned at their holders,
    /// then each map that holds one loaded once and watched.
    fn load_round(
        &mut self,
        g: &Gauntlet,
        (r, seed): (usize, u64),
        round: &[Load],
        (settings, landed): (&Settings, &BTreeMap<u64, &Place>),
        places: &BTreeSet<Place>,
    ) -> Result<Go> {
        let rows = self.results();
        let pins = load_pins(round);
        let mut placed = vec![];
        for (pin, why) in pins.iter().zip(refused(self.romfs, settings, &pins)?) {
            match why {
                Some(why) => append(&rows, &load_row(row::REFUSED, pin, r, &why))?,
                None => placed.push(*pin),
            }
        }
        eprintln!("load round {r}: seed {seed}, {} pinned", placed.len());
        if self.turn_lost(g)? {
            return Ok(Go::Stop);
        }
        self.stop();
        let mut maps: BTreeMap<&str, Vec<Pin>> = BTreeMap::new();
        for pin in &placed {
            maps.entry(&landed[&pin.0].map).or_default().push(*pin);
        }
        let extras = plando(&placed);
        night::pool(self.romfs, self.target, seed, (settings, &extras), places)?;
        let shots = self.dir.join(format!("loads-{r:02}-{seed}"));
        std::fs::create_dir_all(&shots)?;
        let mut live = self.start()?;
        for (i, (map, pins)) in maps.iter().enumerate() {
            let name = format!("{map} (round {r})");
            // A holder that deadlocks its map's load hangs it from every
            // spot, while a bad spot hangs only itself (the tour's to
            // find): a load fails once every try hung.
            let spots: Vec<&Place> = places.iter().filter(|p| p.map == **map).collect();
            let most = spots.len().clamp(*LOAD_TRIES.start(), *LOAD_TRIES.end());
            let (mut watched, mut tries) = (None, vec![]);
            for (t, place) in spots.iter().cycle().take(most).enumerate() {
                if self.turn_lost(g)? {
                    return Ok(Go::Stop);
                }
                let frame = shots.join(format!("{}-{t}.png", slug(&place.to_string())));
                let w = self.land(&live, place, g.limits, &frame);
                self.log(i, maps.len(), &format!("{place} (round {r})"), &w);
                tries.push(json!({"spot": place.spot, "hang": w.hang, "frame": w.frame}));
                let hung = w.hang.is_some();
                watched = Some(w);
                if !hung {
                    break;
                }
                if t + 1 < most {
                    dump(&mut self.input);
                    live = self.start()?;
                }
            }
            let Some(watched) = watched else { continue };
            let pins: Vec<_> = (pins.iter())
                .map(|&(holder, kind)| json!({"holder": holder.to_string(), "item_kind": ITEMS[kind].name}))
                .collect();
            let row = json!({
                "gauntlet": row::LOAD, "name": name, "round": r, "pins": pins, "tries": tries,
                "secs": watched.secs, "hang": watched.hang, "frame": watched.frame,
            });
            append(&rows, &row)?;
            if self.hung(g, &mut live, &watched)? == Go::Stop {
                return Ok(Go::Stop);
            }
        }
        Ok(Go::On)
    }

    /// Teleport to `place` and watch the load, `frame` its evidence. Asked
    /// again while the game takes no teleport yet, right after a start.
    fn land(&mut self, live: &Live, place: &Place, limits: Limits, frame: &Path) -> Watched {
        let started = std::time::Instant::now();
        match teleport(&live.dev, &mut self.input, place, None) {
            Ok(_) => hang::settle(&live.dev, &mut self.input, &place.map, limits, frame),
            Err(e) => Watched {
                secs: started.elapsed().as_secs_f32(),
                frame: None,
                hang: Some(Hang::Refused {
                    why: format!("{e:#}"),
                }),
            },
        }
    }

    /// One landing's line on the console, `i` of `of`.
    fn log(&self, i: usize, of: usize, name: &str, watched: &Watched) {
        let mark = if watched.hang.is_some() { "HANG" } else { "ok" };
        eprintln!("[{}/{of}] {name}: {mark} {:.1}s", i + 1, watched.secs);
    }

    /// After a landing that hung: the game's threads logged, then a stop
    /// under `--fail-fast`, else a new game.
    fn hung(&mut self, g: &Gauntlet, live: &mut Live, watched: &Watched) -> Result<Go> {
        if watched.hang.is_none() {
            return Ok(Go::On);
        }
        dump(&mut self.input);
        if g.fail_fast {
            return Ok(Go::Stop);
        }
        *live = self.start()?;
        Ok(Go::On)
    }

    /// Whether `g` has lost its game's turn, recorded as an error when so.
    fn turn_lost(&self, g: &Gauntlet) -> Result<bool> {
        if !g.lost() {
            return Ok(false);
        }
        let error = "the game's turn was lost: stopped before touching it again";
        eprintln!("{error}");
        append(
            &self.results(),
            &json!({"gauntlet": row::ERROR, "error": error}),
        )?;
        Ok(true)
    }

    /// Teleport to every place in turn and watch each load: child places,
    /// then adult, then those of no age, so Link changes age once.
    fn tour(
        &mut self,
        g: &Gauntlet,
        live: &mut Live,
        places: &BTreeSet<Place>,
        shots: &Path,
    ) -> Result<Go> {
        let order = tour_order(places, &g.places);
        for (i, place) in order.iter().enumerate() {
            if self.turn_lost(g)? {
                return Ok(Go::Stop);
            }
            let name = place.to_string();
            let frame = shots.join(format!("place-{}.png", slug(&name)));
            let watched = self.land(live, place, g.limits, &frame);
            self.log(i, order.len(), &name, &watched);
            let row = json!({
                "gauntlet": row::PLACE, "name": name, "secs": watched.secs,
                "hang": watched.hang, "frame": watched.frame,
            });
            append(&self.results(), &row)?;
            if self.hung(g, live, &watched)? == Go::Stop {
                return Ok(Go::Stop);
            }
        }
        Ok(Go::On)
    }
}

/// The places whose name holds one of `only` (all with none), in tour
/// order: child maps, then adult, then maps of no age, each group in name
/// order.
fn tour_order(places: &BTreeSet<Place>, only: &[String]) -> Vec<Place> {
    let rank = |p: &Place| match p.child() {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    };
    let kept = |p: &&Place| picks(only, &p.to_string());
    let mut order: Vec<Place> = places.iter().filter(kept).cloned().collect();
    order.sort_by_key(|p| rank(p));
    order
}

/// Whether `--place`'s `only` keeps `name`: all with none.
fn picks(only: &[String], name: &str) -> bool {
    only.is_empty() || only.iter().any(|o| name.contains(o.as_str()))
}

/// `cells` split into those to place and those of `refused`, with why.
fn split<'a>(
    cells: &[Cell],
    refused: &'a [(Cell, String)],
) -> (Vec<Cell>, Vec<&'a (Cell, String)>) {
    let refused_here: Vec<_> = refused.iter().filter(|(c, _)| cells.contains(c)).collect();
    let placed = (cells.iter())
        .filter(|c| !refused_here.iter().any(|(o, _)| o == *c))
        .copied()
        .collect();
    (placed, refused_here)
}

/// The thread dump after a hang, or why there's none.
fn dump(input: &mut impl Input) {
    if let Err(e) = input.dump() {
        eprintln!("no thread dump: {e:#}");
    }
}

/// An item kind pinned at a holder: a cell's or a load's.
pub type Pin = (u64, usize);

/// The plando that pins each of `pins`' items at its holder. The rounds
/// keep one pin a holder.
pub fn plando(pins: &[Pin]) -> Extras {
    let place: zootr_seed::shuffle::Fixed = (pins.iter())
        .map(|&(holder, kind)| (holder, ITEMS[kind].item().to_string()))
        .collect();
    debug_assert_eq!(place.len(), pins.len(), "two pins at one holder");
    Extras {
        place,
        ..Extras::default()
    }
}

/// `cells` as pins.
fn pins(cells: &[Cell]) -> Vec<Pin> {
    cells.iter().map(|c| (c.holder, c.item_kind)).collect()
}

/// A load round as pins.
fn load_pins(round: &[Load]) -> Vec<Pin> {
    round.iter().map(|l| (l.holder, l.item_kind)).collect()
}

/// How many times a load lands in a map before its hang counts: once
/// from each of its spots, twice at least (a map of one spot tries it
/// again) and five at most. Zora's Fountain loads only from its fourth.
const LOAD_TRIES: std::ops::RangeInclusive<usize> = 2..=5;

/// How far load rounds' seeds sit from the grid's, so neither repeats
/// the other's.
const LOAD_SEEDS: u64 = 1000;

/// A `kind` row for a load's `pin` in round `r`, saying `why`.
fn load_row(kind: &str, &(holder, item): &Pin, r: usize, why: &str) -> serde_json::Value {
    let name = format!("{holder} × {} (round {r})", ITEMS[item].name);
    json!({"gauntlet": kind, "load": true, "name": name, "round": r, "why": why})
}

/// Why a cell whose holder the settings don't make a check is refused.
const NOT_A_CHECK: &str = "isn't a check with these settings";

/// Each of `cells` the shuffle refuses with `settings`, and why: an EIE
/// narrowing, or a holder that isn't a check with them.
fn refusals(romfs: &Romfs, settings: &Settings, cells: &[Cell]) -> Result<Vec<(Cell, String)>> {
    let why = refused(romfs, settings, &pins(cells))?;
    Ok((cells.iter().zip(why))
        .filter_map(|(c, why)| Some((*c, why?)))
        .collect())
}

/// Why the shuffle refuses each of `pins`, `None` for one it takes.
pub fn refused(romfs: &Romfs, settings: &Settings, pins: &[Pin]) -> Result<Vec<Option<String>>> {
    let new_game = zootr_edits::start_edits::new_game(settings)?;
    let dealt = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let why = |&(holder, kind): &Pin| {
        let item = ITEMS[kind].item();
        match dealt.iter().find(|check| check.hash == holder) {
            None => Some(format!("holder {holder} {NOT_A_CHECK}")),
            Some(check) => narrowing::refusal(check, &item)
                .map(|n| format!("{n:?} (EIE debt row {})", n.number())),
        }
    };
    Ok(pins.iter().map(why).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tour_takes_child_places_then_adult_then_ageless() {
        let place = |text: &str| Place::parse(text).unwrap();
        let places: BTreeSet<Place> = [
            "FakeDungeon/FakeSpot",
            "FakeHill_Adult/FakeSpot",
            "FakeHill_Child/FakeSpot",
        ]
        .map(place)
        .into();
        let order: Vec<String> = (tour_order(&places, &[]).iter())
            .map(|p| p.map.clone())
            .collect();
        assert_eq!(order, ["FakeHill_Child", "FakeHill_Adult", "FakeDungeon"]);
        let only = tour_order(&places, &["Hill_A".into()]);
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].map, "FakeHill_Adult");
    }

    #[test]
    fn a_run_whose_renewals_stopped_has_lost_its_turn() {
        let g = |turn| Gauntlet {
            run: Run::Places,
            holders: vec![],
            items: vec![],
            named: vec![],
            checks: vec![],
            state: None,
            places: vec![],
            fail_fast: false,
            quick: false,
            limits: Limits {
                black: std::time::Duration::from_secs(2),
                load: std::time::Duration::from_secs(45),
            },
            seed: None,
            turn,
        };
        assert!(!g(None).lost());
        let (keep, turn) = std::sync::mpsc::channel();
        let held = g(Some(turn));
        assert!(!held.lost());
        drop(keep);
        assert!(held.lost());
    }

    #[test]
    fn a_round_places_its_cells_but_the_refused_ones() {
        let cells = Run::Holders.cells();
        let refused = vec![
            (cells[1], "fake refusal".to_string()),
            (Run::Items.cells()[5], "x".into()),
        ];
        let (placed, refused_here) = split(&cells, &refused);
        assert_eq!(placed.len(), cells.len() - 1);
        assert!(!placed.contains(&cells[1]));
        assert_eq!(refused_here, [&refused[0]]);
        let extras = plando(&pins(&placed));
        assert_eq!(extras.place.len(), placed.len());
        assert_eq!(
            extras.place[&cells[0].holder],
            ITEMS[cells[0].item_kind].item().get()
        );
    }

    #[test]
    fn every_cell_holder_is_a_check_with_the_gauntlets_settings() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let settings = settings().unwrap();
        let cells = Run::Full.cells();
        let refused = refusals(&romfs, &settings, &cells).unwrap();
        let missing: Vec<_> = (refused.iter())
            .filter(|(_, why)| why.contains(NOT_A_CHECK))
            .map(|(c, _)| c.name())
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
        let items = refusals(&romfs, &settings, &Run::Items.cells()).unwrap();
        assert!(
            items.is_empty(),
            "a small chest takes every item: {items:?}"
        );
    }
}
