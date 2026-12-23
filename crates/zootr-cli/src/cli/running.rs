//! The commands that talk to the running game: watching its GameData,
//! setting a value, giving an item and the dev panel's requests.

use std::fmt::Display;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use serde::Serialize;

use super::dev_args::{DevCommand, MemCommand};
use crate::config::{Config, Target, TestSetup};
use crate::dev::death::Died;
use crate::dev::{self, Dev};
use crate::nav::touched::touched;
use crate::nav::{act, bounds, drive, here, shove};
use crate::notice::Shown;
use crate::play::{self, Input};
use crate::{gamedata, live, recorder};

/// Whether `hash`'s name contains `grep`, or there's no `grep`.
pub(super) fn named(gd: &gamedata::GameData, grep: Option<&str>, hash: u32) -> bool {
    grep.is_none_or(|g| gd.name(hash).contains(g))
}

/// `[mm:ss]` since `start`.
pub(super) fn stamp(start: std::time::Instant) -> String {
    live::stamp(start.elapsed().as_secs())
}

/// The game's GameData values, printed as they change.
pub(super) fn live(romfs: &Romfs, grep: Option<String>, all: bool, only_named: bool) -> Result<()> {
    let gd = recorder::gamedata(romfs)?;
    let game = attach(false)?;
    println!("watching, Ctrl-C stops");
    if !all {
        let (n, secs) = (live::BURST, live::WINDOW.as_secs());
        println!("values that change over {n} times in {secs}s are muted, --all shows them");
    }
    let start = std::time::Instant::now();
    let mut poll = live::Poll::new(game)?;
    loop {
        std::thread::sleep(live::TICK);
        let wanted = |h| named(&gd, grep.as_deref(), h) && (!only_named || gd.known(h));
        for c in poll.next(&gd, all, wanted)?.0 {
            println!("{} {c}", stamp(start));
        }
    }
}

/// The target's running game, on this session's turn. Only a command
/// that `plays` it renews the turn: one that only reads lets it lapse.
pub(super) fn attach(plays: bool) -> Result<live::Game> {
    let session = crate::turn::session();
    match plays {
        true => crate::turn::hold(&session)?,
        false => crate::turn::sees(&session)?,
    }
    live::Game::attach(&Config::load()?.target()?)
}

/// The configured target, and its way of pressing buttons and pushing the
/// stick.
pub(super) fn target_input() -> Result<(Target, Box<dyn Input>)> {
    let config = Config::load()?;
    let target = config.target()?;
    let input = play::input(&target, config.game.as_deref())?;
    Ok((target, input))
}

/// The target's way of pressing buttons and pushing the stick, on this
/// session's turn.
fn input() -> Result<Box<dyn Input>> {
    crate::turn::hold(&crate::turn::session())?;
    Ok(target_input()?.1)
}

/// A frame of the game, through the target's own way of taking one, at
/// `out` or in a folder of its own.
fn shot(out: Option<std::path::PathBuf>) -> Result<std::path::PathBuf> {
    let to = match out {
        Some(out) => out,
        None => {
            let dir = play::folder("play", "shot")?;
            std::fs::create_dir_all(&dir)?;
            dir.join("shot.png")
        }
    };
    target_input()?.1.shot(&to)?;
    Ok(to)
}

/// A report as lines, or as one JSON object with `json`.
pub(super) fn said<T: Display + Serialize>(report: &T, json: bool) -> Result<String> {
    Ok(match json {
        true => serde_json::to_string(report)?,
        false => report.to_string(),
    })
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

    use crate::ap::client::{self, Room};
    let mut timings = timings.map(std::fs::File::create).transpose()?;
    let gd = recorder::gamedata(romfs)?;
    let mut client = crate::ap::live::installed(romfs, gd.into(), attach(true)?)?;
    let room = Room {
        server,
        slot: slot.unwrap_or(client.slot),
        password,
    };
    // Well inside the queue's 15 min lease. The core stops if a renewal
    // is refused.
    let stop = crate::turn::kept(crate::turn::session(), RENEW);
    let start = std::time::Instant::now();
    client::run(&room, &client.book, &mut client.game, &stop, &mut |note| {
        if let (Some(f), Some(line)) = (
            &mut timings,
            crate::ap::timing::line(start.elapsed(), &note),
        ) {
            writeln!(f, "{line}").ok();
        }
        println!("{} {note}", stamp(start));
    });
    Ok(())
}

pub(super) fn give(romfs: &Romfs, actor: &str, count: i32) -> Result<()> {
    let gd = recorder::gamedata(romfs)?;
    crate::dev::Dev::new(attach(true)?)?.give(&gd, actor, count)?;
    println!("gave {actor} x{count}, open the menu again to see it");
    Ok(())
}

pub(super) fn click(romfs: &Romfs, label: &str, down: bool) -> Result<()> {
    use zootr::history::History;
    use zootr::inventory::{Intent, Inventory};
    use zootr::pouch::Pouch;
    use zootr::settings::NewGame;

    let inv = Inventory::new(romfs)?;
    let settings = History::load()?.installed_entry()?.settings.clone();
    let pouch = zootr::inventory::seeded(
        Pouch::load(romfs)?,
        &NewGame::from_settings(&settings, &[])?,
    );
    let at = (inv.cells().iter())
        .position(|c| c.label == label)
        .with_context(|| format!("no cell {label}"))?;
    let intent = if down { Intent::Down } else { Intent::Up };
    let view = crate::dev::Dev::new(attach(true)?)?.click(&inv, &pouch, at, intent)?;
    println!("{label}: tier {}", view.cells[at].tier);
    Ok(())
}

pub(super) fn take(actor: &str) -> Result<()> {
    crate::dev::Dev::new(attach(true)?)?.take_item(actor)?;
    println!("took {actor}, open the menu again to see it");
    Ok(())
}

pub(super) fn set(romfs: &Romfs, name: &str, value: &str) -> Result<()> {
    match live::set_named(romfs, name, value, attach) {
        Ok(set) => println!("{}", said(&set, false)?),
        Err(failed) => {
            // What was learned before the failure still prints.
            let lines = said(&failed.set, false)?;
            if !lines.is_empty() {
                println!("{lines}");
            }
            return Err(failed.source);
        }
    }
    Ok(())
}

pub(super) fn dev(romfs: &Romfs, game_path: &Path, cmd: DevCommand) -> Result<()> {
    let reads = matches!(
        cmd,
        DevCommand::State
            | DevCommand::Shot { .. }
            | DevCommand::Here { .. }
            | DevCommand::Where { .. }
            | DevCommand::Around { .. }
            | DevCommand::Scene { .. }
            | DevCommand::Go { plan: true, .. }
            | DevCommand::Checked { .. }
            | DevCommand::Nearby { .. }
    );
    let game = Dev::new(attach(!reads)?)?;
    if !cmd.plays() {
        println!("{}", done(&game, romfs, game_path, cmd)?);
        return Ok(());
    }
    game.alive()?;
    match done(&game, romfs, game_path, cmd) {
        Ok(said) => println!("{said}"),
        Err(e) if game.died().unwrap_or(false) => return Err(e.context(Died)),
        Err(e) => return Err(e),
    }
    game.alive()
}

/// What `cmd` did or read, as `dev` prints it.
fn done(game: &Dev, romfs: &Romfs, game_path: &Path, cmd: DevCommand) -> Result<String> {
    let said = match cmd {
        DevCommand::State => said(&game.stated()?, false)?,
        DevCommand::Shot { out } => shot(out)?.display().to_string(),
        DevCommand::Here { json } => said(&game.here()?, json)?,
        DevCommand::Where { json } => said(&here::read(game, romfs, game_path)?, json)?,
        DevCommand::Teleport {
            place,
            near,
            side,
            age,
            hold,
        } if !hold.is_empty() => {
            let reader = bounds::Reader::new(romfs.clone(), game_path)?;
            let to = place.parse()?;
            let arrived =
                dev::arrive::arrive(game, &reader, &to, near.as_deref(), side, age, &hold)?;
            said(&arrived, false)?
        }
        DevCommand::Teleport {
            place,
            near,
            side,
            age,
            ..
        } => {
            let teleported = game.teleport(romfs, game_path, &place, near.as_deref(), side, age)?;
            said(&teleported, false)?
        }
        DevCommand::Warp { actor, side } => {
            let warped = dev::stand::warp(game, romfs, game_path, &actor, side)?;
            said(&here::after(game, romfs, game_path, warped, false), false)?
        }
        DevCommand::Around {
            radius,
            live: true,
            json,
            ..
        } => said(
            &crate::around::surveyed(game, romfs, game_path, radius)?,
            json,
        )?,
        DevCommand::Around {
            radius, all, json, ..
        } => said(&crate::around::read(game, romfs, radius, all)?, json)?,
        DevCommand::Scene { radius, json } => said(
            &crate::nav::scene::read(game, romfs, game_path, radius)?,
            json,
        )?,
        DevCommand::Go {
            target,
            plan: true,
            json,
            ..
        } => {
            let picked = target.picked(game, romfs)?;
            said(
                &crate::nav::plan::read(game, romfs, game_path, &picked)?,
                json,
            )?
        }
        DevCommand::Go {
            target,
            use_it,
            warp,
            budget,
            json,
            ..
        } => {
            let picked = target.picked(game, romfs)?;
            let how = drive::How {
                then_use: use_it,
                warp,
                budget: Duration::from_secs(budget),
            };
            let gone = drive::go(game, &mut input()?, romfs, game_path, &picked, &how)?;
            // No route from where he stands: say where that is, in bounds
            // or not.
            let stuck = gone.went.reason == Some(crate::nav::went::Reason::NoRoute);
            said(&here::after(game, romfs, game_path, gone, stuck), json)?
        }
        DevCommand::Move { hour, secs, json } => {
            let moved = shove::moved(game, &mut input()?, romfs, game_path, hour, secs)?;
            said(&here::after(game, romfs, game_path, moved, false), json)?
        }
        DevCommand::Trace {
            steps,
            settle,
            out,
            json,
        } => said(
            &crate::nav::trace::trace(game, &mut input()?, &steps, settle, out.as_deref())?,
            json,
        )?,
        DevCommand::Leap {
            from,
            to,
            run,
            past,
            settle,
            out,
            json,
        } => {
            let spot = |s: &str| crate::warp::point(s).with_context(|| format!("{s}: not x,y,z"));
            let ends = (spot(&from)?, spot(&to)?);
            let leap = crate::nav::leap::leap(
                game,
                &mut input()?,
                ends,
                run,
                past,
                settle,
                out.as_deref(),
            )?;
            said(&leap, json)?
        }
        DevCommand::Reach {
            target,
            word,
            angles,
            far,
            near,
            step,
            out,
            vision,
            json,
        } => {
            let hash = target.hash(game, romfs)?;
            let plan = crate::nav::reach::Plan {
                angles,
                far,
                near,
                step,
                word,
            };
            let reach = crate::nav::reach::reach(
                game,
                &mut input()?,
                romfs,
                &vision.vision()?,
                hash,
                &plan,
                out.as_deref(),
            )?;
            said(&reach, json)?
        }
        DevCommand::Equip { item } => {
            let gd = recorder::gamedata(romfs)?;
            let equipped = crate::gear::equip_item(game, &gd, &mut input()?, &item)?;
            said(&equipped, false)?
        }
        DevCommand::Face { target } => {
            let faced = act::faced(game, &mut input()?, romfs, game_path, &target)?;
            said(&faced, false)?
        }
        DevCommand::Aim { target, item, json } => {
            let gd = recorder::gamedata(romfs)?;
            let aimed = dev::aim::aim(game, &gd, &mut input()?, romfs, game_path, &target, item)?;
            said(&aimed, json)?
        }
        DevCommand::Item { name, at, json } => {
            let gd = recorder::gamedata(romfs)?;
            let input = &mut input()?;
            let wielded =
                crate::gear::item(game, &gd, input, romfs, game_path, &name, at.as_ref())?;
            said(&wielded, json)?
        }
        DevCommand::Collect { target, json } => {
            let pickup = target.which(game, romfs)?;
            let gd = recorder::gamedata(romfs)?;
            said(
                &dev::collect::collect(game, &gd, &mut input()?, &pickup)?,
                json,
            )?
        }
        DevCommand::Push {
            target,
            to,
            dir,
            pull,
            max,
            json,
        } => {
            use dev::push::{Toward, Way};
            let hash = target.hash(game, romfs)?;
            let toward = match (to, dir) {
                (Some(to), _) => Toward::Goal(to.spot(game, romfs, game_path)?),
                (None, Some(hour)) => Toward::Hour(hour),
                (None, None) => anyhow::bail!("push needs --to or --dir"),
            };
            let way = if pull { Way::Pull } else { Way::Push };
            let pushed = dev::push::push(game, &mut input()?, romfs, hash, toward, way, max)?;
            said(&pushed, json)?
        }
        DevCommand::Climb { target, way, json } => {
            let hash = target.hash(game, romfs)?;
            let climbed = dev::climb::climb(game, &mut input()?, romfs, game_path, hash, way)?;
            said(&climbed, json)?
        }
        DevCommand::Ocarina { song, json } => {
            let gd = recorder::gamedata(romfs)?;
            said(&dev::ocarina::play(game, &gd, &mut input()?, song)?, json)?
        }
        DevCommand::Act {
            r#move,
            target,
            json,
        } => match (r#move, target) {
            (dev::moves::Move::Slash, Some(target)) => {
                let hash = target.hash(game, romfs)?;
                let gd = recorder::gamedata(romfs)?;
                let input = &mut input()?;
                said(
                    &dev::fight::slash(game, &gd, input, (romfs, game_path), hash)?,
                    json,
                )?
            }
            (_, Some(_)) => anyhow::bail!("only slash takes a target"),
            (_, None) => said(&dev::moves::act(game, &mut input()?, r#move)?, json)?,
        },
        DevCommand::Fish {
            target,
            budget,
            json,
        } => {
            let hash = target.hash(game, romfs)?;
            let budget = std::time::Duration::from_secs(budget);
            // A run can outlast the queue's lease: renew it, and stop once a
            // renewal is refused.
            let stop = crate::turn::kept(crate::turn::session(), RENEW);
            let lost = || crate::turn::lost(&stop);
            let fished =
                crate::nav::fish::fish(game, &mut input()?, romfs, game_path, hash, budget, &lost)?;
            said(&fished, json)?
        }
        DevCommand::Use {
            target,
            close: true,
            json,
        } => {
            let gd = recorder::gamedata(romfs)?;
            let which = target.which(game, romfs)?;
            let (input, paths, shot) = (&mut input()?, (romfs, game_path), act::frame(which)?);
            let touched = touched(game, &gd, input, paths, &target, Some(shot), |_| Ok(()))?;
            said(&touched, json)?
        }
        DevCommand::Use { target, json, .. } => {
            let hash = target.hash(game, romfs)?;
            said(
                &act::used(game, &mut input()?, romfs, game_path, hash)?,
                json,
            )?
        }
        DevCommand::Switches { on, off } => {
            let set = (off || !on.is_empty()).then(|| dev::Switches::of(&on));
            said(&game.switched(set)?, false)?
        }
        DevCommand::Notice {
            item,
            from,
            count,
            mixed,
        } => {
            let shown = match (item, count) {
                (Some(item), _) => Shown::item(&item, from),
                (None, count) => Shown::summary((!mixed).then_some(from), count.unwrap_or(1)),
            };
            game.notice(&shown)?;
            "shown".into()
        }
        DevCommand::Kill => {
            game.kill()?;
            "sent".into()
        }
        DevCommand::Slay {
            target,
            within,
            list,
            budget,
            json,
        } => {
            let budget = Duration::from_secs(budget);
            game.game().deadline().within(budget + live::GRACE);
            match (target, list) {
                (_, true) => said(&game.foes(within)?, json)?,
                (Some(t), false) => {
                    let target = dev::Quarry::parse(&t);
                    said(&game.slay(romfs, &target, within, budget)?, json)?
                }
                (None, false) => said(&game.slay_all(romfs, within, budget)?, json)?,
            }
        }
        DevCommand::Nearby {
            grep,
            limit,
            unplaced,
            json,
        } => {
            let mut near = game.nearby(unplaced)?;
            if let Some(text) = grep {
                near.0.retain(|n| n.name.contains(&text));
            }
            near.0.truncate(limit);
            said(&near, json)?
        }
        DevCommand::Hide { hashes, show } => {
            let found = game.hide(&hashes, !show)?;
            let missing: Vec<String> = (hashes.iter())
                .filter(|h| !found.contains(h))
                .map(u64::to_string)
                .collect();
            let done = if show { "showed" } else { "hid" };
            let mut lines = vec![format!("{done} {} of {}", found.len(), hashes.len())];
            if !missing.is_empty() {
                lines.push(format!("not live: {}", missing.join(" ")));
            }
            lines.join("\n")
        }
        DevCommand::Freeze => match game.freeze()? {
            0 => "sent".into(),
            n => format!("sent, after {n} still waiting"),
        },
        DevCommand::Age => said(&game.switch_age_in(romfs)?, false)?,
        DevCommand::Time { hour: Some(hour) } => said(&game.set_time(hour)?, false)?,
        DevCommand::Time { hour: None } => said(&game.clock()?, false)?,
        DevCommand::Redirect {
            map,
            spot,
            event,
            secs,
            after,
            starter,
        } => game.redirect([&map, &spot, &event, &starter], secs, after)?,
        DevCommand::Step { challenge, step } => {
            let stepped = game.stepped(&recorder::gamedata(romfs)?, &challenge, &step)?;
            said(&stepped, false)?
        }
        DevCommand::Play { event } => said(&game.play(romfs, &event)?, false)?,
        DevCommand::Apply { name } => said(&game.apply_in(romfs, &saved_test(&name)?)?, false)?,
        DevCommand::Checked { hash } => said(&game.checked(romfs, hash)?, false)?,
        DevCommand::Goals { name } => {
            let setup = saved_test(&name)?;
            let goals = game.goals(&recorder::gamedata(romfs)?, &setup);
            let lines = goals.iter().map(|g| {
                let now = g.now.as_deref().or(g.error.as_deref()).unwrap_or("");
                format!(
                    "{} {}={} ({now})",
                    if g.met { "✓" } else { "✗" },
                    g.name,
                    g.want
                )
            });
            lines
                .chain((!setup.expect.is_empty()).then(|| format!("expect: {}", setup.expect)))
                .collect::<Vec<_>>()
                .join("\n")
        }
    };
    Ok(said)
}

/// `dev find`, which needs no game: things are Link's map's when one is
/// up, else every map's.
pub(super) fn find(romfs: &Romfs, kind: crate::find::Kind, text: &str, json: bool) -> Result<()> {
    use crate::find::{Here, Kind, find};
    let here = match kind {
        Kind::Thing => (attach(false).and_then(crate::dev::Dev::new))
            .and_then(|game| Here::read(&game, romfs))
            .ok(),
        _ => None,
    };
    println!("{}", said(&find(romfs, text, kind, here.as_ref())?, json)?);
    Ok(())
}

/// The saved test setup called `name`, else the dev shortcut of that label.
pub(super) fn saved_test(name: &str) -> Result<TestSetup> {
    (Config::load()?.saved_tests.remove(name))
        .or_else(|| crate::dev::shortcut::named(name).map(|s| s.setup))
        .with_context(|| format!("no saved test setup or shortcut is named {name}"))
}

/// How far a search reads at once, so a big region never stalls the game.
const CHUNK: usize = 1 << 20;

/// The protection bits [`live::Game::regions`] gives.
const READ: i32 = 1;
const WRITE: i32 = 2;

/// Where the game's window sits, which needs no attaching.
fn game_window() -> Result<()> {
    let app = Config::load()?.target()?.app;
    let frame = crate::game_window::frame(&app)?.context("the game has no window")?;
    println!("{} {} {} {}", frame.x, frame.y, frame.width, frame.height);
    Ok(())
}

pub(super) fn mem(cmd: MemCommand) -> Result<()> {
    use live::Memory;
    if let MemCommand::Window = cmd {
        return game_window();
    }
    let writes = matches!(
        cmd,
        MemCommand::Write { .. } | MemCommand::Key { set: Some(_), .. }
    );
    let game = attach(writes)?;
    let main = game.main();
    let address = |text: &str| address(text, main.base);
    match cmd {
        MemCommand::Window => unreachable!("answered before attaching"),
        MemCommand::Actors { prefix } => {
            let wanted = |name: &str| {
                prefix.is_empty() || prefix.iter().any(|p| name.starts_with(p.as_str()))
            };
            for actor in live::actors::actors(&game, main)? {
                if !wanted(&actor.name) {
                    continue;
                }
                let [x, y, z] = actor.pos;
                print!("{:#x} {} ({x:.2}, {y:.2}, {z:.2})", actor.at, actor.name);
                if let Some(life) = actor.life(&game, main)? {
                    print!(" life {}/{} at {:#x}", life.left, life.most, life.left_at());
                }
                println!();
            }
        }
        MemCommand::Heaps { prefix } => {
            println!("{:>9} {:>9} {:>9}  heap", "size", "used", "free");
            for h in live::heaps::rows(live::heaps::heaps(&game, main)?) {
                if prefix
                    .as_ref()
                    .is_none_or(|p| h.name.starts_with(p.as_str()))
                {
                    println!("{h}");
                }
            }
        }
        MemCommand::Swim => println!("{}", live::swim::swim(&game, main)?),
        MemCommand::Keys => {
            for key in live::keys(&game, game.global())? {
                println!("{key}");
            }
        }
        MemCommand::Key { hash, set } => {
            let (at, was) = live::key_value(&game, game.global(), hash)?
                .with_context(|| format!("GameData has no key for placement {hash}"))?;
            match set {
                Some(value) => {
                    game.write(at, &[u8::from(value)])?;
                    println!("{hash} at {at:#x}: {was} -> {}", u8::from(value));
                }
                None => println!("{hash} at {at:#x}: {was}"),
            }
        }
        MemCommand::Exp { hash } => {
            let hash = u32::from_str_radix(hash.trim_start_matches('#'), 16)?;
            let (at, ops) = live::exp_ops(&game, game.global(), hash)?
                .with_context(|| format!("GameData has no BoolExp {hash:#010x}"))?;
            println!("{hash:#010x} at {at:#x}, {} ops", ops.len());
            for (kind, operand, value) in ops {
                println!("  op {kind:>2} {operand:#010x} {value}");
            }
        }
        MemCommand::Regions { min } => {
            for (start, size, prot) in game.regions()? {
                if size >= min << 20 {
                    let end = start + size as u64;
                    println!("{start:#x}..{end:#x} {:>8} KB prot {prot}", size >> 10);
                }
            }
        }
        MemCommand::Find {
            needle,
            writable,
            limit,
            from,
            to,
        } => {
            let needle = bytes(&needle)?;
            anyhow::ensure!(!needle.is_empty(), "nothing to find");
            let wanted = if writable { READ | WRITE } else { READ };
            let from = from.as_deref().map(address).transpose()?.unwrap_or(0);
            let to = to.as_deref().map(address).transpose()?.unwrap_or(u64::MAX);
            let mut hits = 0;
            // A bridge can't list regions: scan the range given as one
            // readable region, skipping chunks that don't read.
            let regions = match game.regions() {
                Ok(regions) => regions,
                Err(_) if to != u64::MAX => vec![(from, span(from, to)?, READ | WRITE)],
                Err(e) => return Err(e.context("give --from and --to to scan without regions")),
            };
            for (start, size, prot) in regions {
                if prot & wanted != wanted {
                    continue;
                }
                let end = (start + size as u64).min(to);
                let mut at = start.max(from);
                while at < end && hits < limit {
                    let len = CHUNK.min((end - at) as usize);
                    // Overlap chunks so a match across a seam is still seen.
                    let len = (len + needle.len() - 1).min((end - at) as usize);
                    let Ok(data) = game.read(at, len) else {
                        at += CHUNK as u64;
                        continue;
                    };
                    for i in memchr::memmem::find_iter(&data, &needle) {
                        println!("{:#x} (region {start:#x}, prot {prot})", at + i as u64);
                        hits += 1;
                        if hits == limit {
                            break;
                        }
                    }
                    at += CHUNK as u64;
                }
            }
            println!("{hits} found");
        }
        MemCommand::Read { at, len } => {
            let at = address(&at)?;
            for (i, row) in game.read(at, len)?.chunks(16).enumerate() {
                let hex: Vec<_> = row.iter().map(|b| format!("{b:02x}")).collect();
                let text: String = (row.iter())
                    .map(|&b| if b.is_ascii_graphic() { b as char } else { '.' })
                    .collect();
                println!("{:#x}  {:<47}  {text}", at + 16 * i as u64, hex.join(" "));
            }
        }
        MemCommand::Watch { ranges, secs } => {
            let ranges = (ranges.iter())
                .map(|r| range(r, main.base))
                .collect::<Result<Vec<_>>>()?;
            let start = std::time::Instant::now();
            let mut last = String::new();
            while start.elapsed().as_secs_f64() < secs {
                let line = (game.read_many(&ranges)?.iter())
                    .map(|data| data.iter().map(|b| format!("{b:02x}")).collect::<String>())
                    .collect::<Vec<_>>()
                    .join(" ");
                if line != last {
                    println!("{:>6} {line}", start.elapsed().as_millis());
                    last = line;
                }
            }
        }
        MemCommand::Snap {
            name,
            state,
            new,
            show,
        } => {
            let dir = crate::game::cache()?.join("mem").join(&name);
            if new && dir.exists() {
                std::fs::remove_dir_all(&dir)?;
            }
            let regions: Vec<_> = (game.regions()?.into_iter())
                .filter(|&(_, _, prot)| prot & (READ | WRITE) == READ | WRITE)
                .map(|(start, size, _)| (start, size))
                .collect();
            match live::snap::snap(&game, &regions, &dir, &state)? {
                live::snap::Snapped::Saved(bytes) => {
                    println!(
                        "saved {} MB as {state}: snap the other state next",
                        bytes >> 20
                    );
                }
                live::snap::Snapped::Left([a, b], values) => {
                    println!("{} left between {a} and {b}", values.len());
                    if values.len() <= show {
                        for v in values {
                            let [x, y] = v.reads;
                            println!("{:#x}  {a} {x:#010x}  {b} {y:#010x}", v.at);
                        }
                    }
                }
            }
        }
        MemCommand::Write { at, bytes: hex } => {
            let (at, data) = (address(&at)?, bytes(&hex)?);
            println!("was {:02x?}", game.read(at, data.len())?);
            game.write(at, &data)?;
            println!("now {:02x?}", game.read(at, data.len())?);
        }
    }
    Ok(())
}

/// A 0x address, or `main+0x…` for an offset into `main`, which loads at
/// `main`.
fn address(text: &str, main: u64) -> Result<u64> {
    let (base, offset) = match text.strip_prefix("main+") {
        Some(offset) => (main, offset),
        None => (0, text),
    };
    let digits = offset.trim_start_matches("0x");
    let n =
        u64::from_str_radix(digits, 16).with_context(|| format!("{text} isn't a hex address"))?;
    Ok(base + n)
}

/// An `ADDR:LEN` range: an [`address`], then a byte count.
fn range(text: &str, main: u64) -> Result<(u64, usize)> {
    let (at, len) = (text.split_once(':')).with_context(|| format!("{text} isn't ADDR:LEN"))?;
    let len = len
        .parse()
        .with_context(|| format!("{len} isn't a byte count"))?;
    Ok((address(at, main)?, len))
}

/// The bytes from `from` up to `to`, refused when `to` comes first.
fn span(from: u64, to: u64) -> Result<usize> {
    let size = (to.checked_sub(from))
        .with_context(|| format!("--to {to:#x} is below --from {from:#x}"))?;
    Ok(usize::try_from(size)?)
}

/// Hex bytes, or `s:` and text.
fn bytes(text: &str) -> Result<Vec<u8>> {
    if let Some(s) = text.strip_prefix("s:") {
        return Ok(s.as_bytes().to_vec());
    }
    let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    anyhow::ensure!(
        digits.chars().all(|c| c.is_ascii_hexdigit()),
        "{text} isn't hex"
    );
    anyhow::ensure!(
        digits.len().is_multiple_of(2),
        "{text} has an odd number of hex digits"
    );
    (digits.as_bytes().chunks(2))
        .map(|pair| Ok(u8::from_str_radix(std::str::from_utf8(pair)?, 16)?))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_needle_is_hex_or_text() {
        assert_eq!(bytes("0f 1e").unwrap(), [0x0f, 0x1e]);
        assert_eq!(bytes("0f1e").unwrap(), [0x0f, 0x1e]);
        assert_eq!(bytes("s:Ab").unwrap(), b"Ab");
        assert!(bytes("0f1").is_err());
        assert!(bytes("a\u{e9}b").is_err(), "not hex, and no panic");
        assert_eq!(span(0x10, 0x30).unwrap(), 0x20);
        assert!(span(0x30, 0x10).is_err());
        assert_eq!(address("0x7f21d600e0", 1).unwrap(), 0x007f_21d6_00e0);
        assert_eq!(address("main+0x10", 0x1000).unwrap(), 0x1010);
        assert!(address("main+zz", 0x1000).is_err());
        assert_eq!(range("main+0x10:8", 0x1000).unwrap(), (0x1010, 8));
        assert!(range("0x10", 0).is_err());
        assert!(range("0x10:x", 0).is_err());
    }
}
