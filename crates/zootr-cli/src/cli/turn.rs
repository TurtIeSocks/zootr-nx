//! `zootr turn`: whose turn it is on the game, or with a queue in the
//! config's `turn`, a place in line for one.

use anyhow::{Result, bail, ensure};

use super::args::TurnArgs;
use zootr_services::config::Config;
use zootr_services::turn::{self, Ask, Turn, TurnConfig};

/// Prints whose turn it is, after handing it to `to` when given, by Claude
/// session `session`. With a queue configured, `to` is a step in line.
pub(super) fn turn(args: TurnArgs) -> Result<()> {
    let config = Config::load()?.turn;
    if config.remote() {
        return queued(&config, args);
    }
    let TurnArgs {
        to,
        note,
        session,
        force,
        both,
        ..
    } = args;
    ensure!(
        !both,
        "`--both` needs a queue: set `turn.url` in the config"
    );
    if let Some(step @ ("join" | "wait" | "reserve" | "build" | "serve")) = to.as_deref() {
        bail!("`{step}` needs a queue: set `turn.url` in the config");
    }
    let now = match to {
        None => Turn::load()?,
        Some(to) => {
            let to = Turn::player(&to)?;
            let claude = turn::from_claude();
            let secs = jiff::Timestamp::now().as_second();
            Turn::edit(|now| now.hand(to, note, session, secs, claude, force))?
        }
    };
    println!("{now}");
    Ok(())
}

/// One step in the queue's line, then the queue as it stands.
fn queued(config: &TurnConfig, args: TurnArgs) -> Result<()> {
    let TurnArgs {
        to,
        note,
        session,
        urgent,
        both,
        on,
        patch,
        run,
        ..
    } = args;
    let claude = turn::from_claude();
    let theirs = |what: &str| -> Result<()> {
        ensure!(!claude, "only the maintainer {what}");
        Ok(())
    };
    match to.as_deref() {
        None => {}
        Some("serve") => return turn::serve::serve(config),
        Some("build") => {
            ensure!(!on.is_empty(), "name the machine with --on");
            let code = turn::build::run(config, &session, &on, &note, &run)?;
            std::process::exit(code);
        }
        Some("join") => {
            let patch = match patch {
                Some(path) => Some(turn::baked::hash_of(&path)?),
                None => None,
            };
            let place = config.ask(Ask::Join {
                session,
                note,
                urgent,
                both,
                on: (!on.is_empty()).then_some(on),
                patch,
            })?;
            println!("number {} in line", place.place.unwrap_or_default());
        }
        Some("wait") => {
            let granted = config.ask(Ask::Wait { session })?;
            println!("{}", granted.game.unwrap_or_default());
            return Ok(());
        }
        Some("free") if claude => {
            config.ask(Ask::Free { session })?;
        }
        Some("free") => {
            config.ask(Ask::Leave {
                game: config.here.clone(),
            })?;
        }
        Some("maintainer") => {
            theirs("takes a game for herself")?;
            config.ask(Ask::Take {
                game: config.here.clone(),
            })?;
        }
        Some("reserve") => {
            theirs("keeps a game for a session")?;
            ensure!(!on.is_empty(), "name the game with --on");
            let session = (!session.is_empty()).then_some(session);
            config.ask(Ask::Reserve { game: on, session })?;
        }
        Some("claude") => bail!("with a queue, `join` the line and `wait` for a game"),
        Some(other) => bail!("{other} isn't join, wait, free, reserve, maintainer, build or serve"),
    }
    let status = config.ask(Ask::Status)?;
    print!("{}", status.queue.unwrap_or_default());
    Ok(())
}
