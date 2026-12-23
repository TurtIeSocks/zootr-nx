//! `zootr app`: opens this checkout's desktop app out of sight and drives
//! it. The app does the work itself (`app/src-tauri/src/hands`), so no
//! window takes focus and the cursor stays where it is.

use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand};
use serde_json::Value;

mod check;
mod instance;
pub mod wire;

use instance::Instance;
use wire::{At, Mark, Target, What};

#[derive(Debug, Subcommand)]
pub enum App {
    /// Build this checkout's app and open it out of sight, on a copy of
    /// your data made now. It quits after 15 minutes with no command.
    Start {
        name: String,
        /// Start with no data, for the welcome steps.
        #[arg(long)]
        fresh: bool,
    },
    /// Quit it.
    Stop { name: String },
    /// The instances running.
    List,
    /// List what's on the page, each with a mark (`@12`) to use it by.
    See(On),
    /// Save a picture of the page and print its path.
    Shot {
        #[command(flatten)]
        on: On,
        /// Only this: a name or a mark.
        #[arg(long)]
        of: Option<String>,
    },
    /// Print what a JavaScript expression comes to, awaited.
    Eval {
        #[command(flatten)]
        on: On,
        js: String,
    },
    /// Click a TARGET: a mark from `see`, the name it shows, or a place
    /// (`120,48`, in CSS pixels).
    Click {
        #[command(flatten)]
        on: On,
        #[arg(value_parser = target)]
        target: Target,
    },
    /// Hold the mouse over a TARGET.
    Hover {
        #[command(flatten)]
        on: On,
        #[arg(value_parser = target)]
        target: Target,
    },
    /// Drag from one TARGET to another.
    Drag {
        #[command(flatten)]
        on: On,
        #[arg(value_parser = target)]
        from: Target,
        #[arg(value_parser = target)]
        to: Target,
    },
    /// Scroll what's at a TARGET down by some pixels, up when negative.
    Scroll {
        #[command(flatten)]
        on: On,
        #[arg(value_parser = target)]
        target: Target,
        #[arg(allow_negative_numbers = true)]
        by: i32,
    },
    /// Type into the field with focus.
    Type {
        #[command(flatten)]
        on: On,
        text: String,
    },
    /// Press a key: `Enter`, `shift+Tab`, `cmd+k`.
    Key {
        #[command(flatten)]
        on: On,
        key: String,
    },
    /// Set a dropdown by what an option says, or a color (`#rrggbb`).
    Pick {
        #[command(flatten)]
        on: On,
        /// A name or a mark.
        target: String,
        value: String,
    },
    /// Wait up to 10 seconds for this text to show.
    Wait {
        #[command(flatten)]
        on: On,
        text: String,
    },
    /// Size the window's page, in CSS pixels.
    Size {
        #[command(flatten)]
        on: On,
        width: f64,
        height: f64,
    },
    /// The windows open, for `--window`.
    Windows { name: String },
    /// Pick this path in the next open or save dialog. With none given, a
    /// dialog is cancelled.
    Answer { name: String, path: PathBuf },
    /// Print the app's log, with every dialog, link, file and menu it
    /// would have opened, then what the page said to its console.
    Log(On),
    /// Its windows, and whether it ever took focus or keys.
    State { name: String },
    /// Start an instance, use every kind of input on it, and fail if it
    /// ever came forward, took the keyboard or could be seen.
    Check,
}

#[derive(Debug, Args)]
pub struct On {
    name: String,
    /// The window's label: `main`, `map`, `tracker`, `dev`.
    #[arg(long, default_value = "main")]
    window: String,
}

impl On {
    fn ask(&self, what: What) -> Result<Value> {
        Instance::named(&self.name)?.ask(&self.window, what)
    }

    /// Asks for an input, and says when the page never settled after it.
    fn act(&self, what: What) -> Result<()> {
        if self.ask(what)?["still"] == false {
            println!("done, but the page is still changing");
        }
        Ok(())
    }
}

pub fn run(cmd: App) -> Result<()> {
    match cmd {
        App::Start { name, fresh } => {
            Instance::named(&name)?.start(fresh)?;
            println!("{name} is up");
        }
        App::Stop { name } => Instance::named(&name)?.stop()?,
        App::List => {
            for one in Instance::running()? {
                println!("{}", one.name());
            }
        }
        App::See(on) => {
            for mark in serde_json::from_value::<Vec<Mark>>(on.ask(What::See)?)? {
                println!("{}", line(&mark));
            }
        }
        App::Shot { on, of } => {
            let to = Instance::named(&on.name)?.new_shot()?;
            on.ask(What::Shot {
                to: to.clone(),
                of: of.map(Target::Named),
            })?;
            println!("{}", to.display());
        }
        App::Eval { on, js } => println!("{}", on.ask(What::Eval(js))?),
        App::Click { on, target } => on.act(What::Click(target))?,
        App::Hover { on, target } => on.act(What::Hover(target))?,
        App::Drag { on, from, to } => on.act(What::Drag { from, to })?,
        App::Scroll { on, target, by } => on.act(What::Scroll { at: target, by })?,
        App::Type { on, text } => on.act(What::Type(text))?,
        App::Key { on, key } => on.act(What::Key(key))?,
        App::Pick { on, target, value } => on.act(What::Pick { target, value })?,
        App::Wait { on, text } => _ = on.ask(What::Wait(text))?,
        App::Size { on, width, height } => println!("{}", on.ask(What::Size { width, height })?),
        App::Windows { name } => {
            for window in Instance::named(&name)?.state()?.windows {
                let hidden = if window.shown { "" } else { "  (hidden)" };
                println!("{}{hidden}", window.label);
            }
        }
        App::Answer { name, path } => {
            let path = std::path::absolute(path)?;
            Instance::named(&name)?.ask("main", What::Answer(path))?;
        }
        App::Log(on) => {
            print!("{}", Instance::named(&on.name)?.log()?);
            println!("-- {}'s console", on.window);
            for said in serde_json::from_value::<Vec<String>>(on.ask(What::Console)?)? {
                println!("{said}");
            }
        }
        App::State { name } => {
            let state = Instance::named(&name)?.state()?;
            println!("{}", serde_json::to_string_pretty(&state)?);
        }
        App::Check => check::check()?,
    }
    Ok(())
}

/// One line of `see`.
fn line(mark: &Mark) -> String {
    let state = match mark.state.as_str() {
        "" => String::new(),
        state => format!("  ({state})"),
    };
    format!("{} {} {:?}{state}", mark.at, mark.role, mark.name)
}

/// `x,y` as a place on the page, and anything else as a name.
fn target(text: &str) -> Result<Target> {
    let place = text
        .split_once(',')
        .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)));
    let Some((x, y)) = place else {
        return Ok(Target::Named(text.to_owned()));
    };
    ensure!(x >= 0.0 && y >= 0.0, "{text} is off the page");
    Ok(At { x, y }.into())
}

/// The checkout the command is run in.
fn checkout() -> Result<PathBuf> {
    let here = std::env::current_dir()?;
    here.ancestors()
        .find(|d| d.join("app/src-tauri/tauri.conf.json").is_file())
        .map(PathBuf::from)
        .context("run this inside a checkout of the repo")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_a_place_or_a_name() {
        assert_eq!(target("12, 4.5").unwrap(), At { x: 12.0, y: 4.5 }.into());
        for name in ["@12", "Settings", "Logic, Access", "12"] {
            assert_eq!(target(name).unwrap(), Target::Named(name.into()));
        }
        for bad in ["-1,5", "5,NaN"] {
            assert!(target(bad).is_err(), "{bad}");
        }
    }
}
