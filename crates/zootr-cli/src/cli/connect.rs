//! `zootr ap connect`, and what every command on the running game starts
//! with: the game itself, on this session's turn.

use std::time::Duration;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_game::gamedata::GameData;
use zootr_live::live;
use zootr_services::config::Config;

/// `[mm:ss]` since `start`.
pub(super) fn stamp(start: std::time::Instant) -> String {
    live::stamp(start.elapsed().as_secs())
}

/// The target's running game, on this session's turn. Only a command
/// that `plays` it renews the turn: one that only reads lets it lapse.
pub(super) fn attach(plays: bool) -> Result<live::Game> {
    let session = zootr_services::turn::session();
    match plays {
        true => zootr_services::turn::hold(&session)?,
        false => zootr_services::turn::sees(&session)?,
    }
    live::Game::attach(&Config::load()?.target()?)
}

/// How often a long-running command renews its hold on the game.
pub(super) const RENEW: Duration = Duration::from_secs(5 * 60);

/// `zootr ap connect`: the client core on the live game, its notes
/// printed until the process is stopped.
pub(super) fn ap_connect(
    romfs: &Romfs,
    server: String,
    slot: Option<String>,
    password: Option<String>,
    timings: Option<std::path::PathBuf>,
) -> Result<()> {
    use std::io::Write;

    use zootr_ap::client::{self, Room};
    let mut timings = timings.map(std::fs::File::create).transpose()?;
    let gd = GameData::named(romfs)?;
    let mut client = zootr_live::ap::live::installed(romfs, gd.into(), attach(true)?)?;
    let room = Room {
        server,
        slot: slot.unwrap_or(client.slot),
        password,
    };
    // Well inside the queue's 15 min lease. The core stops if a renewal
    // is refused.
    let stop = zootr_services::turn::kept(zootr_services::turn::session(), RENEW);
    let start = std::time::Instant::now();
    client::run(&room, &client.book, &mut client.game, &stop, &mut |note| {
        if let (Some(f), Some(line)) =
            (&mut timings, zootr_ap::timing::line(start.elapsed(), &note))
        {
            writeln!(f, "{line}").ok();
        }
        println!("{} {note}", stamp(start));
    });
    Ok(())
}
