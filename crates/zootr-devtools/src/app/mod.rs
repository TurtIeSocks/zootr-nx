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
use wire::{At, What};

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
    /// Save a picture of the page and print its path.
    Shot(On),
    /// Print what a JavaScript expression comes to, awaited.
    Eval {
        #[command(flatten)]
        on: On,
        js: String,
    },
    /// Click a place on the page: `120,48`, in CSS pixels.
    Click {
        #[command(flatten)]
        on: On,
        #[arg(value_parser = at)]
        at: At,
    },
    /// Pick this path in the next open or save dialog. With none given, a
    /// dialog is cancelled.
    Answer { name: String, path: PathBuf },
    /// Print the app's log, with every dialog, link, file and menu it
    /// would have opened.
    Log { name: String },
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
        App::Shot(on) => {
            let to = Instance::named(&on.name)?.new_shot()?;
            on.ask(What::Shot(to.clone()))?;
            println!("{}", to.display());
        }
        App::Eval { on, js } => println!("{}", on.ask(What::Eval(js))?),
        App::Click { on, at } => _ = on.ask(What::Click(at))?,
        App::Answer { name, path } => {
            let path = std::path::absolute(path)?;
            Instance::named(&name)?.ask("main", What::Answer(path))?;
        }
        App::Log { name } => print!("{}", Instance::named(&name)?.log()?),
        App::State { name } => {
            let state = Instance::named(&name)?.state()?;
            println!("{}", serde_json::to_string_pretty(&state)?);
        }
        App::Check => check::check()?,
    }
    Ok(())
}

/// `x,y` as a place on the page.
fn at(text: &str) -> Result<At> {
    let (x, y) = text.split_once(',').context("a place is `x,y`")?;
    let at = At {
        x: x.trim().parse()?,
        y: y.trim().parse()?,
    };
    ensure!(at.x >= 0.0 && at.y >= 0.0, "{text} is off the page");
    Ok(at)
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
    fn a_place_is_two_numbers_on_the_page() {
        assert_eq!(at("12, 4.5").unwrap(), At { x: 12.0, y: 4.5 });
        for bad in ["12", "a,b", "-1,5", "5,NaN"] {
            assert!(at(bad).is_err(), "{bad}");
        }
    }
}
