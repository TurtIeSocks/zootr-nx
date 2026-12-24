//! A run's seed built and put on its target: its next one, or the one it
//! has in its draft's looks. Whoever asks does the building, so it can show
//! the steps and stop them.

use anyhow::{Context, Result};
use zootr_seed::generate::Report;

use super::{Build, Playthrough, Runs, Why};
use crate::config::{Config, Target};
use crate::history::{History, Label};
use crate::install::{Job, Place};

/// How a run's next seed comes.
#[derive(Clone, Copy)]
pub enum Next {
    /// A first seed, or a new one for a run that hasn't started.
    Generate,
    /// A change of seed, which wipes the save once the seed is built.
    Reroll,
}

/// Builds run `id`'s next seed (`seed`: a number, a share code, or blank
/// to draw) with `build` and installs it onto its target, then points the
/// run at it. A reroll wipes the save only once the seed is built.
pub fn next_seed(
    id: &str,
    how: Next,
    seed: Option<&str>,
    build: impl FnOnce(Job) -> Result<Option<Report>>,
) -> Result<Playthrough> {
    let config = Config::load()?;
    let runs = Runs::load()?;
    let next = match how {
        Next::Generate => runs.to_generate(&config, id, seed)?,
        Next::Reroll => runs.to_reroll(&config, id, seed, Target::running)?,
    };
    let (target, logs) = (&runs.get(id)?.target, &runs.logs(id)?);
    let report = build(Job {
        seed: next.seed,
        settings: &next.settings,
        extras: &next.extras,
        frozen: None,
        place: Place::Install,
        run: Some((target, logs)),
    })?;
    let report = report.context("a new seed is always built")?;
    let (settings, extras) = (next.settings.clone(), next.extras.clone());
    let made = History::record(settings, extras, Label::default(), report, true)?;
    Runs::edit(|runs| {
        History::edit(|history| {
            match how {
                Next::Generate => runs.generated(id, made.id, history)?,
                Next::Reroll => runs.rerolled(&config, id, made.id, history, Target::running)?,
            }
            runs.take_shared(id, &next)?;
            runs.save()
        })?;
        Ok(runs.get(id)?.clone())
    })
}

/// Installs run `id`'s seed onto its target in its draft's colors and
/// audio, built with `build` from its stored report with every placement
/// pinned. Unless `always`, a target holding an install of it Continue
/// keeps is left as it is: a test run keeps any build of its seed, any
/// other run one this version or a newer one built. Its save is snapshotted
/// first, and a snapshot that fails stops it.
pub fn restyle(
    id: &str,
    always: bool,
    build: impl FnOnce(Job) -> Result<Option<Report>>,
) -> Result<()> {
    let config = Config::load()?;
    Runs::edit(|runs| runs.snapshot(&config, id, Why::Reinstall))?;
    let history = History::load()?;
    let runs = Runs::load()?;
    let (entry, styled) = runs.to_restyle(id, &history)?;
    let (run, logs) = (runs.get(id)?, &runs.logs(id)?);
    // Read only once a build is due ([`Job::frozen`]).
    let report = || history.report(entry);
    let Build {
        seed,
        settings,
        extras,
        ..
    } = styled;
    build(Job {
        seed,
        settings: &settings,
        extras: &extras,
        frozen: Some(&report),
        place: match always {
            true => Place::Install,
            false => Place::Reinstall { test: run.test },
        },
        run: Some((&run.target, logs)),
    })?;
    History::edit(|history| {
        history.restyle(entry, extras)?;
        history.install(Some(entry));
        Ok(())
    })
}
