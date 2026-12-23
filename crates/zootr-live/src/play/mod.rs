//! The play harness: runs a script against the running game and writes
//! a verdict with its evidence. It talks to the game only through
//! [`live::Memory`](crate::live::Memory) and [`Input`].

use std::path::{Path, PathBuf};

use anyhow::Result;

use zootr_services::config::Target;

pub mod boot;
mod input;
mod mac;
mod native;
pub(crate) mod peer;
mod report;
mod run;
mod script;
mod watch;

pub use boot::Start;
pub use input::{Boot, Closed, Input, PRESS, check_buttons, stick};
pub use mac::{Mac, line};
pub use native::Native;
pub use report::Report;
pub use run::{Run, run, session};
pub use script::{Kind, Launch, Script, Step};

/// The target's game as an [`Input`]: through its bridge when the target
/// has one, else read directly. `game` is the dump `{game}` names. Only a
/// harness target's: the maintainer's games are never the harness's.
pub fn input(target: &Target, game: Option<&Path>) -> Result<Box<dyn Input + Send>> {
    anyhow::ensure!(
        target.harness,
        "{} isn't a harness target: the harness plays only on its own \
         (`zootr target harness`)",
        target.name
    );
    let (app, args, env) = (
        target.app.clone(),
        target.launch_args(game)?,
        target.harness_env()?,
    );
    Ok(match &target.bridge {
        Some(socket) => Box::new(Native::new(app, args, env, socket.clone()).claiming(target)),
        None => {
            let log = target.save_dir.as_deref().and_then(mac::log_beside);
            Box::new(
                Mac::new(app, args, env, target.control.clone())
                    .logging(log)
                    .claiming(target),
            )
        }
    })
}

/// A run's own folder, `<kind>/<time>-<name>/` beside the app's live
/// logs.
pub fn folder(kind: &str, name: &str) -> Result<PathBuf> {
    let time = jiff::Zoned::now().strftime("%Y-%m-%d-%H%M%S");
    let slug: String = (name.chars())
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug
        .split('-')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    Ok(crate::recorder::logs()?
        .with_file_name(kind)
        .join(format!("{time}-{slug}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_harness_never_takes_a_target_that_isnt_its_own() {
        let own = Target {
            name: "FakeOwn".into(),
            app: "/a.app".into(),
            mod_dir: "/mods/FakeOwn".into(),
            settings_file: None,
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
            harness: false,
        };
        let refused = input(&own, None).err().expect("refused");
        assert!(
            refused
                .to_string()
                .contains("FakeOwn isn't a harness target"),
            "{refused}"
        );
        let harness = Target {
            harness: true,
            ..own
        };
        assert!(input(&harness, None).is_ok());
    }
}
