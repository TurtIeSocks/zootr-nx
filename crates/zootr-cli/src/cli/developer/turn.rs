//! `zootr turn`: whose turn it is on the game, or with a queue in the
//! config's `turn`, a place in line for one.

use anyhow::{Result, bail, ensure};

use super::args::{Step, TurnArgs};
use zootr_services::config::Config;
use zootr_services::turn::{self, Ask, JoinRequest, Player, Turn, TurnConfig, Who};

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
    let now = match to {
        None => Turn::load()?,
        Some(step) => {
            let to = match step {
                Step::Claude => Some(Player::Claude),
                Step::Maintainer => Some(Player::Maintainer),
                Step::Free => None,
                _ => bail!("`{step}` needs a queue: set `turn.url` in the config"),
            };
            let who = match turn::from_claude() && !force {
                true => Who::Claude,
                false => Who::Maintainer,
            };
            let secs = zootr_game::clock::now() as i64;
            Turn::edit(|now| now.hand(to, note, session, secs, who))?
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
    match to {
        None => {}
        Some(Step::Serve) => return turn::serve::serve(config),
        Some(Step::Build) => {
            ensure!(!on.is_empty(), "name the machine with --on");
            let code = turn::build::run(config, &session, &on, &note, &run)?;
            std::process::exit(code);
        }
        Some(Step::Join) => {
            let patch = match patch {
                Some(path) => Some(turn::baked::hash_of(&path)?),
                None => None,
            };
            let place = config.ask(Ask::Join(JoinRequest {
                session,
                note,
                urgent,
                both,
                on: (!on.is_empty()).then_some(on),
                patch,
            }))?;
            println!("number {} in line", place.place.unwrap_or_default());
        }
        Some(Step::Wait) => {
            let granted = config.ask(Ask::Wait { session })?;
            println!("{}", granted.game.unwrap_or_default());
            return Ok(());
        }
        Some(Step::Free) if claude => {
            config.ask(Ask::Free { session })?;
        }
        Some(Step::Free) => {
            config.ask(Ask::Leave {
                game: config.here.clone(),
            })?;
        }
        Some(Step::Maintainer) => {
            theirs("takes a game for herself")?;
            config.ask(Ask::Take {
                game: config.here.clone(),
            })?;
        }
        Some(Step::Reserve) => {
            theirs("keeps a game for a session")?;
            ensure!(!on.is_empty(), "name the game with --on");
            let session = (!session.is_empty()).then_some(session);
            config.ask(Ask::Reserve { game: on, session })?;
        }
        Some(Step::Claude) => bail!("with a queue, `join` the line and `wait` for a game"),
    }
    let status = config.ask(Ask::Status)?;
    print!("{}", status.queue.unwrap_or_default());
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::args::Cli;
    use crate::cli::developer::{Command, parsed};

    #[test]
    fn turn_takes_its_steps_by_their_words() {
        let steps = "claude maintainer free join wait reserve build serve";
        for word in steps.split(' ') {
            let Command::Turn(args) = parsed(["zootr", "turn", word]) else {
                panic!("{word}");
            };
            assert_eq!(args.to.map(|step| step.to_string()).as_deref(), Some(word));
        }
        assert!(Cli::try_parse_from(["zootr", "turn", "fake"]).is_err());
    }
}
