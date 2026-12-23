//! The targets' status, polled: whether each is there and running, its
//! build, and the run whose seed its mod holds.

use serde::Serialize;
use specta::Type;
use zootr_services::build;
use zootr_services::config::{Config, Target};
use zootr_services::history::History;
use zootr_services::playthroughs::{Holds, Runs};

use crate::{Res, blocking};

/// What a target whose mod holds a seed no run has warns.
const FOREIGN: &str =
    "The mod folder holds a seed none of your playthroughs has. Playing a run puts its own back.";

#[derive(Serialize, Type)]
pub(crate) struct TargetStatus {
    name: String,
    app: bool,
    mod_dir: bool,
    running: bool,
    /// For a game that bakes the hook patch in at build time, whether its
    /// build has the installed one.
    #[serde(skip_serializing_if = "Option::is_none")]
    build: Option<Build>,
    /// The run whose seed its mod holds, by its stamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    run: Option<String>,
    /// What to warn when its mod holds a seed no run has.
    #[serde(skip_serializing_if = "Option::is_none")]
    foreign: Option<String>,
    /// Its last run crashed, so its next start runs without the hook.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hook_off: bool,
}

#[derive(Serialize, Type)]
pub(crate) struct Build {
    status: build::Status,
    /// What the user is told, when the build isn't current.
    text: Option<String>,
    /// The target has a rebuild command.
    command: bool,
}

impl Build {
    fn of(target: &Target) -> Option<Build> {
        let status = build::status(target)?;
        Some(Build {
            text: status.text(&target.name),
            status,
            command: target
                .rebuild
                .as_ref()
                .is_some_and(|r| !r.command.is_empty()),
        })
    }
}

#[derive(Serialize, Type)]
pub(crate) struct Status {
    /// The game dump's path exists. Save already extracted it.
    game: bool,
    targets: Vec<TargetStatus>,
}

/// Polled, so off the main thread: it probes processes and user paths.
#[tauri::command]
#[specta::specta]
pub(crate) async fn status() -> Res<Status> {
    blocking(|| {
        let config = Config::load()?;
        let held = History::load().and_then(|h| Ok((Runs::load()?, h)));
        if let Err(e) = &held {
            log::warn!("What the targets hold couldn't be read: {e:#}");
        }
        let holds = |t: &Target| match &held {
            Ok((runs, history)) => runs.holding(&config, history, t),
            Err(_) => Holds::Nothing,
        };
        let targets: Vec<_> = config
            .targets
            .iter()
            .map(|t| {
                let running = crate::running::running(t);
                let holds = holds(t);
                TargetStatus {
                    name: t.name.clone(),
                    app: t.app.exists(),
                    mod_dir: t.mod_dir.is_dir(),
                    running,
                    build: Build::of(t),
                    foreign: (holds == Holds::Foreign).then(|| FOREIGN.to_owned()),
                    run: match holds {
                        Holds::Run(id) => Some(id),
                        _ => None,
                    },
                    hook_off: !running && t.hook_held_off(),
                }
            })
            .collect();
        Ok(Status {
            game: config.game.is_some_and(|g| g.exists()),
            targets,
        })
    })
    .await
}
