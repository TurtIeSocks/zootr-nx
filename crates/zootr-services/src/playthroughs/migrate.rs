//! The first load: History's installed seed becomes a started run, its
//! starred ones Ready runs. History itself is left as it is.

use anyhow::Result;

use super::{Kind, Runs};
use crate::config::{Config, Draft, Overlay, Target};
use crate::history::{Entry, History};
use zootr_seed::generate::Report;

/// Adds to `runs` a started run for `history`'s installed seed, on the
/// picked target or the first whose mod holds it, its save the target's
/// own folder; and a Ready run for each starred seed, on the picked
/// target or the first of its game version. A seed with no such target
/// stays in History only.
pub(super) fn from_history(runs: &mut Runs, config: &Config, history: &History) -> Result<()> {
    let installed = history.installed();
    let entry = installed.id.and_then(|id| history.get(id).ok());
    if let Some(entry) = entry
        && let Some(target) = installed_on(config, entry)
    {
        let mut run = run_for(runs, target, entry);
        run.started = Some(u64::from(installed.at.unwrap_or(entry.time)));
        if let Some(save) = &target.save_dir {
            run.save = save.clone();
        }
        runs.add(target, run)?;
    }
    let starred = (history.entries.iter()).filter(|e| e.starred && Some(e.id) != installed.id);
    for entry in starred {
        if let Some(target) = taking(config, entry).next() {
            let run = run_for(runs, target, entry);
            runs.add(target, run)?;
        }
    }
    Ok(())
}

/// The targets that take `entry`'s game version, the picked one first.
pub(super) fn taking<'a>(config: &'a Config, entry: &Entry) -> impl Iterator<Item = &'a Target> {
    let release = entry.brief.release;
    let picked = (config.targets.iter()).filter(|t| config.picked.as_ref() == Some(&t.name));
    (picked.chain(&config.targets)).filter(move |t| t.skips(release).is_none())
}

/// Where the installed seed `entry` is: the picked target, else the first
/// whose mod folder holds it.
fn installed_on<'a>(config: &'a Config, entry: &Entry) -> Option<&'a Target> {
    let mut taking = taking(config, entry);
    let first = taking.next()?;
    if config.picked.as_ref() == Some(&first.name) {
        return Some(first);
    }
    std::iter::once(first)
        .chain(taking)
        .find(|t| holds(t, entry))
}

/// Whether `target`'s mod holds the seed of `entry`, by the seed its
/// spoiler names.
pub(super) fn holds(target: &Target, entry: &Entry) -> bool {
    let spoiler = std::fs::read_to_string(target.mod_dir.join(zootr_seed::generate::SPOILER));
    spoiler.ok().and_then(|s| Report::spoiler_seed(&s)) == Some(entry.brief.seed)
}

/// A Ready run on `target` for the seed `entry`, named and drafted as the
/// seed was made.
pub(super) fn run_for(runs: &Runs, target: &Target, entry: &Entry) -> super::Playthrough {
    let kind = match entry.extras.ap {
        Some(_) => Kind::Ap {
            file: Default::default(),
        },
        None => Kind::Standard,
    };
    let label = &entry.label;
    let mut run = runs.blank(target, &label.name, &label.note, kind, draft(entry));
    run.created = u64::from(entry.time);
    run.seed = Some(entry.id.to_string());
    run
}

/// The draft seed `entry` was made with.
fn draft(entry: &Entry) -> Draft {
    let (extras, asked) = (&entry.extras, entry.extras.asked());
    Draft {
        settings: entry.settings.clone(),
        place: extras.place.clone(),
        exclude: extras.exclude.clone(),
        colors: asked.colors,
        audio: asked.audio,
        season: asked.season,
        christmas_lights: asked.christmas_lights,
        overlays: (extras.overlays.iter())
            .map(|path| Overlay {
                path: path.clone(),
                on: true,
            })
            .collect(),
        music_folders: extras.music_folders.clone(),
        n64_rom: extras.n64_rom.clone(),
        no_randomizer_tab: extras.no_randomizer_tab,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::target;
    use crate::playthroughs::State;
    use crate::playthroughs::store::INDEX;
    use zootr_game::game::Release;
    use zootr_seed::generate::fixture::report;

    #[test]
    fn the_installed_seed_and_two_starred_become_one_started_and_two_ready_runs() {
        let dir = scratch::dir("zootr-runs-migrate");
        let saves = dir.join("target-saves");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("option.sav"), "options").unwrap();
        let config = Config {
            targets: vec![Target {
                release: Some(Release::V111),
                ..target("FakeTarget", saves.to_str())
            }],
            picked: Some("FakeTarget".into()),
            ..Default::default()
        };
        let mut history = History::default();
        let mut add = |name: &str, release| {
            let mut report = report(1);
            report.written.release = release;
            let label = crate::history::Label {
                name: name.into(),
                note: String::new(),
            };
            (history.add(Default::default(), Default::default(), label, report)).id
        };
        let installed = add("FakeInstalled", Release::V111);
        let starred = [add("", Release::V111), add("FakeStarred", Release::V111)];
        let other_build = add("FakeOld", Release::V100);
        add("FakePlain", Release::V111);
        history.install(Some(installed));
        let stars = [installed, starred[0], starred[1], other_build];
        history.star(&stars, true).unwrap();
        let before = serde_json::to_vec(&history).unwrap();

        let root = dir.join("playthroughs");
        let runs = Runs::open(&root, &config, &history).unwrap();
        let seeds = |state| {
            (runs.runs.iter())
                .filter(|r| r.state() == state)
                .map(|r| r.seed_id().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(seeds(State::Started), [installed]);
        assert_eq!(seeds(State::Ready), starred);
        let started = &runs.runs[0];
        assert_eq!(started.name, "FakeInstalled");
        assert_eq!(
            runs.save_dir(started),
            saves,
            "its save is the target's own"
        );
        let ready = &runs.runs[1];
        assert_eq!(ready.name, "Playthrough 2");
        assert_eq!(ready.target, "FakeTarget");
        let own = runs.save_dir(ready);
        assert_eq!(own, root.join(&ready.id).join("save"));
        assert_eq!(
            std::fs::read_to_string(own.join("option.sav")).unwrap(),
            "options"
        );
        assert_eq!(
            serde_json::to_vec(&history).unwrap(),
            before,
            "history as it was"
        );

        let index = std::fs::read(root.join(INDEX)).unwrap();
        let again = Runs::open(&root, &config, &history).unwrap();
        assert_eq!(again.runs, runs.runs, "a second load changes nothing");
        assert_eq!(std::fs::read(root.join(INDEX)).unwrap(), index);
    }
}
