use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use zootr_mcp::{Ended, SENSE, Server, serve};

/// The MCP server player agents drive the game through.
#[derive(Parser)]
#[command(name = "zootr-mcp", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the play tools over standard input and output.
    Serve,
    /// Check the start `DIR/NAME.toml` before a player is spent on it:
    /// every name in it, and its seed built where nothing plays it. Prints
    /// the start back, or every bad name with the real ones nearest it.
    Check {
        name: String,
        /// The folder of start files.
        #[arg(long, value_name = "DIR")]
        starts: PathBuf,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Serve => served(),
        Command::Check { name, starts } => {
            let game = zootr::config::Config::load()?.dump();
            let (checked, placed) = zootr_mcp::check(&game, &starts, &name)?;
            println!("{checked}");
            let (seed, chests, changed) = (placed.seed, placed.chests, placed.changed);
            println!("seed {seed} builds: {chests} chests, {changed} changed");
            Ok(())
        }
    }
}

fn served() -> Result<()> {
    #[cfg(unix)]
    let writer = zootr_mcp::stream::protocol_out()?;
    #[cfg(not(unix))]
    let writer = tokio::io::stdout();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let ended = runtime.block_on(async {
        let signal = signal()?;
        serve(
            Server::new(SENSE),
            tokio::io::stdin(),
            writer,
            signal,
            cleanup,
        )
        .await
    });
    // A worker stuck on the game, or the read of standard input, can't hold
    // the exit.
    runtime.shutdown_background();
    ended.map(drop)
}

/// The first SIGINT or SIGTERM.
#[cfg(unix)]
fn signal() -> std::io::Result<impl Future<Output = Ended>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => Ended::Interrupted,
            _ = terminate.recv() => Ended::Terminated,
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
    #[cfg(unix)]
    println!("zootr-mcp stopped: {why}");
    #[cfg(not(unix))]
    eprintln!("zootr-mcp stopped: {why}");
}
