use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Result, anyhow};
use clap::{Args, Parser, Subcommand};
use zootr::vision::VisionArgs;
use zootr_mcp::{Build, Ended, Files, Looker, SENSE, Server, Slot, Times, serve};

/// The MCP server player agents drive the game through.
#[derive(Parser)]
#[command(name = "zootr-mcp", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Which build this binary is.
#[derive(Args)]
struct Built {
    /// Which build this binary is. A start for another build is refused.
    #[arg(long, value_name = "NAME", value_parser = zootr_mcp::build_word)]
    build: Option<String>,
    /// Free text about the build, for the report: a short commit, say.
    #[arg(long, value_name = "TEXT")]
    commit: Option<String>,
}

impl From<Built> for Build {
    fn from(built: Built) -> Self {
        Build::new(built.build, built.commit)
    }
}

#[derive(Subcommand)]
enum Command {
    /// Serve the play tools over standard input and output, for one run
    /// of session `NAME` on a start from `DIR`.
    Serve {
        /// The folder of start files.
        #[arg(long, value_name = "DIR")]
        starts: PathBuf,
        /// The session the run holds its turn as.
        #[arg(long, value_name = "NAME")]
        session: String,
        /// Log each call's milliseconds, and its parts', on standard error.
        #[arg(long)]
        timings: bool,
        /// The folder each run's own folder goes in, the newest 10 kept.
        /// Beside the folders a boot keeps when not given.
        #[arg(long, value_name = "DIR")]
        plays: Option<PathBuf>,
        /// This run's folder's name. The session's when not given.
        #[arg(long, value_name = "NAME")]
        run: Option<String>,
        /// Where the evidence folder is copied to, as answers name it.
        #[arg(long, value_name = "DIR")]
        mirror: Option<PathBuf>,
        /// The game to wait for, by its name in the turn queue, when a
        /// start names none. Any free one when not given.
        #[arg(long, value_name = "GAME")]
        on: Option<String>,
        #[command(flatten)]
        built: Built,
        /// The vision model `look` asks. Without a key file the server has
        /// none, and `look` refuses.
        #[command(flatten)]
        vision: Box<VisionArgs>,
    },
    /// Serve the play tools for a lead's whole session: each start is
    /// checked, then played by a fresh `serve` of its build, both through
    /// `WRAPPER`. A start may come inline, written to `DIR` first.
    Relay {
        /// The folder of start files.
        #[arg(long, value_name = "DIR")]
        starts: PathBuf,
        /// The wrapper whose `check NAME` and `serve` play each run.
        #[arg(long, value_name = "PATH")]
        wrapper: PathBuf,
    },
    /// Check the start `DIR/NAME.toml` before a player is spent on it:
    /// every name in it, and its seed built where nothing plays it. Prints
    /// the start back, or every bad name with the real ones nearest it.
    Check {
        name: String,
        /// The folder of start files.
        #[arg(long, value_name = "DIR")]
        starts: PathBuf,
        #[command(flatten)]
        built: Built,
    },
}

fn main() -> Result<()> {
    zootr::config::Side::Harness.take();
    match Cli::parse().command {
        Command::Serve {
            starts,
            session,
            timings,
            plays,
            run,
            mirror,
            on,
            built,
            vision,
        } => {
            if timings {
                zootr_mcp::timings::on();
            }
            let files = Files {
                plays: plays.map_or_else(
                    || Ok(zootr::logging::logs()?.with_file_name("plays")),
                    anyhow::Ok,
                )?,
                run: run.unwrap_or_else(|| session.clone()),
                session: session.clone(),
                mirror,
                build: built.into(),
            };
            served(starts, session, on, files, looker(*vision)?)
        }
        Command::Relay { starts, wrapper } => relayed(starts, wrapper),
        Command::Check {
            name,
            starts,
            built,
        } => {
            let game = zootr::config::Config::load()?.dump();
            let build = Build::from(built);
            let (checked, placed) = zootr_mcp::check(&game, &starts, &name, &build)?;
            println!("build: {build}");
            println!("{checked}");
            let (seed, chests, changed) = (placed.seed, placed.chests, placed.changed);
            println!("seed {seed} builds: {chests} chests, {changed} changed");
            Ok(())
        }
    }
}

/// `look`'s vision model from the flags, none without a key file.
fn looker(vision: VisionArgs) -> Result<Option<Looker>> {
    let Some(vision) = vision.given()? else {
        return Ok(None);
    };
    let looker: Looker = Arc::new(move |frame, questions| {
        use anyhow::Context;
        let looked = zootr_live::look::look_at(&vision, frame, questions);
        looked.with_context(|| format!("{} at {} didn't answer", vision.model, vision.url))
    });
    Ok(Some(looker))
}

fn served(
    starts: PathBuf,
    session: String,
    on: Option<String>,
    files: Files,
    looker: Option<Looker>,
) -> Result<()> {
    zootr::turn::name_session(&session)?;
    let world = Arc::new(Slot::new(starts, session, on));
    #[cfg(unix)]
    let writer = zootr_mcp::stream::protocol_out()?;
    #[cfg(not(unix))]
    let writer = tokio::io::stdout();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    // A panic, in the cleanup or anywhere, still ends at the exit below.
    let ended = catch_unwind(AssertUnwindSafe(|| {
        runtime.block_on(async {
            let signal = signal()?;
            serve(
                Server::new(SENSE, world, Times::default(), files, looker),
                tokio::io::stdin(),
                writer,
                signal,
                cleanup,
            )
            .await
        })
    }));
    // A worker stuck on the game, or the read of standard input, can't hold
    // the exit.
    runtime.shutdown_background();
    ended.map_err(|_| anyhow!("the server crashed"))?.map(drop)
}

fn relayed(starts: PathBuf, wrapper: PathBuf) -> Result<()> {
    use zootr_mcp::relay::{Relay, Wrapper};
    #[cfg(unix)]
    let writer = zootr_mcp::stream::protocol_out()?;
    #[cfg(not(unix))]
    let writer = tokio::io::stdout();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let relay = Relay::new(starts, Wrapper(wrapper));
        let signal = signal()?;
        let running = rmcp::ServiceExt::serve(relay.clone(), (tokio::io::stdin(), writer)).await?;
        let why = tokio::select! {
            _ = running.waiting() => Ended::Closed,
            why = signal => why,
        };
        // The run under way ends as a player's does when its client goes.
        relay.close().await;
        cleanup(why);
        anyhow::Ok(())
    })
}

/// The first SIGINT, SIGTERM or SIGHUP. Once caught, each stays caught,
/// so one that comes while the run ends doesn't end the process.
#[cfg(unix)]
fn signal() -> std::io::Result<impl Future<Output = Ended>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut hangup = signal(SignalKind::hangup())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => Ended::Interrupted,
            _ = terminate.recv() => Ended::Terminated,
            _ = hangup.recv() => Ended::HungUp,
        }
    })
}

/// The first Ctrl-C.
#[cfg(not(unix))]
fn signal() -> std::io::Result<impl Future<Output = Ended>> {
    Ok(async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
        Ended::Interrupted
    })
}

/// What every end of serving runs, once.
fn cleanup(why: Ended) {
    // Standard output is standard error by now, so this is also the stray
    // print the stream test watches stay off the protocol.
    // A write that fails is dropped: standard error goes when the
    // connection it was served over does.
    #[cfg(unix)]
    let _ = writeln!(std::io::stdout(), "zootr-mcp stopped: {why}");
    #[cfg(not(unix))]
    let _ = writeln!(std::io::stderr(), "zootr-mcp stopped: {why}");
}
