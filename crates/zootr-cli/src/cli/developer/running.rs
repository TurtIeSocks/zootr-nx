//! The commands that talk to the running game: watching its GameData,
//! setting a value, giving an item and the dev panel's requests.

use std::fmt::Display;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use ounce_romfs::Romfs;
use serde::Serialize;

use super::dev_args::{DevCommand, MemCommand};
use crate::cli::connect::{RENEW, attach, stamp};
use crate::cli::lists::spawns;
use crate::cli::save::named;
use zootr_content::notice::Shown;
use zootr_derive::nav::bounds;
use zootr_game::gamedata::GameData;
use zootr_game::known::ItemName;
use zootr_live::dev::death::Died;
use zootr_live::dev::{self, Dev};
use zootr_live::live;
use zootr_live::nav::touched::{Touching, touched};
use zootr_live::nav::{act, drive, here, shove};
use zootr_live::play::{self, Input};
use zootr_services::config::{Config, Target, TestSetup};

/// The game's GameData values, printed as they change.
pub(super) fn live(romfs: &Romfs, grep: Option<String>, all: bool, only_named: bool) -> Result<()> {
    let gd = GameData::named(romfs)?;
    let game = attach(false)?;
    println!("watching, Ctrl-C stops");
    if !all {
        let (n, secs) = (live::BURST, live::WINDOW.as_secs());
        println!("values that change over {n} times in {secs}s are muted, --all shows them");
    }
    let start = Instant::now();
    let mut poll = live::Poll::new(game)?;
    loop {
        std::thread::sleep(live::TICK);
        let wanted = |h| named(&gd, grep.as_deref(), h) && (!only_named || gd.known(h));
        for c in poll.next(&gd, all, wanted)?.0 {
            println!("{} {c}", stamp(start));
        }
    }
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
    zootr_services::turn::hold(&zootr_services::turn::session())?;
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

pub(super) fn give(romfs: &Romfs, actor: &str, count: i32) -> Result<()> {
    use zootr_ids::pouch::Pouch;
    use zootr_services::save_editor::dealt;

    let gd = GameData::named(romfs)?;
    let pouch = dealt(&Pouch::load(romfs)?, None)?;
    let held = zootr_live::dev::Dev::new(attach(true)?)?.give(&gd, &pouch, actor, count)?;
    let gave = match held {
        Some(cap) => format!("x{cap}, all his bag holds"),
        None => format!("x{count}"),
    };
    println!("gave {actor} {gave}, open the menu again to see it");
    Ok(())
}

pub(super) fn click(romfs: &Romfs, label: &str, down: bool) -> Result<()> {
    use zootr_edits::inventory::{Intent, Inventory};
    use zootr_ids::pouch::Pouch;
    use zootr_services::save_editor::dealt;

    let inv = Inventory::new(romfs)?;
    let pouch = dealt(&Pouch::load(romfs)?, None)?;
    let at = (inv.cells().iter())
        .position(|c| c.label == label)
        .with_context(|| format!("no cell {label}"))?;
    let intent = if down { Intent::Down } else { Intent::Up };
    let view = zootr_live::dev::Dev::new(attach(true)?)?.click(&inv, &pouch, at, intent)?;
    println!("{label}: tier {}", view.cells[at].tier);
    Ok(())
}

pub(super) fn take(actor: &str) -> Result<()> {
    zootr_live::dev::Dev::new(attach(true)?)?.take_item(&ItemName::of(actor))?;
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

pub(super) fn dev(romfs: &Romfs, cmd: DevCommand) -> Result<()> {
    if matches!(cmd, DevCommand::Teleport { place: None, .. }) {
        return spawns(romfs);
    }
    let game = Dev::new(attach(!cmd.reads())?)?;
    if !cmd.plays() {
        println!("{}", done(&game, romfs, cmd)?);
        return Ok(());
    }
    game.alive()?;
    match done(&game, romfs, cmd) {
        Ok(said) => println!("{said}"),
        Err(e) if game.died().unwrap_or(false) => return Err(e.context(Died)),
        Err(e) => return Err(e),
    }
    game.alive()
}

/// `slay --follow`: each death as it comes, until a signal or the turn is
/// lost.
fn follow(game: &Dev, romfs: &Romfs, within: f32) -> Result<String> {
    let turn = zootr_services::turn::kept(zootr_services::turn::session(), RENEW);
    let stopped = stopped()?;
    println!("slaying within {within} m, Ctrl-C stops");
    let start = Instant::now();
    let mut died = 0;
    let stop = || stopped.load(Ordering::Relaxed) || zootr_services::turn::lost(&turn);
    game.follow(romfs, within, stop, |f| {
        died += i32::from(matches!(f, dev::Followed::Died(_)));
        println!("{} {f}", stamp(start));
    })?;
    let why = match zootr_services::turn::lost(&turn) {
        true => "the turn is lost",
        false => "stopped",
    };
    Ok(format!("{why}, {died} died"))
}

/// Whether a signal has asked this command to stop. Once caught, each stays
/// caught, so a second Ctrl-C can't cut its cleanup short.
fn stopped() -> Result<Arc<AtomicBool>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    // Caught from here on, before the first enemy is written.
    let signal = {
        let _in = runtime.enter();
        signal()?
    };
    let stopped = Arc::new(AtomicBool::new(false));
    let told = stopped.clone();
    std::thread::spawn(move || {
        runtime.block_on(signal);
        told.store(true, Ordering::Relaxed);
    });
    Ok(stopped)
}

/// The first Ctrl-C, or the signal a stopped background job gets.
#[cfg(unix)]
fn signal() -> std::io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}

/// The first Ctrl-C.
#[cfg(not(unix))]
fn signal() -> std::io::Result<impl Future<Output = ()>> {
    let mut interrupt = tokio::signal::windows::ctrl_c()?;
    Ok(async move {
        interrupt.recv().await;
    })
}

/// Which way the camera looks. Over `secs`, read as often as the map reads
/// it: each change as it comes, then how long a read took.
fn camera(game: &Dev, secs: Option<f32>) -> Result<String> {
    let Some(secs) = secs else {
        return Ok(game.looking()?.to_string());
    };
    let start = Instant::now();
    let (mut last, mut took) = (String::new(), Vec::new());
    while start.elapsed().as_secs_f32() < secs {
        let asked = Instant::now();
        let look = game.looking();
        took.push(asked.elapsed());
        let now = look.map_or_else(|e| format!("{e:#}"), |look| look.to_string());
        if now != last {
            println!("{:6.2} s: {now}", start.elapsed().as_secs_f32());
            last = now;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    took.sort();
    let at = |share: usize| took.get((took.len() * share / 100).min(took.len().saturating_sub(1)));
    let [Some(middle), Some(slow), Some(most)] = [at(50), at(95), at(100)] else {
        bail!("no time to read it in");
    };
    Ok(format!(
        "{} reads: {middle:.2?} in the middle, 95 in 100 within {slow:.2?}, {most:.2?} at most",
        took.len()
    ))
}

/// What `cmd` did or read, as `dev` prints it.
fn done(game: &Dev, romfs: &Romfs, cmd: DevCommand) -> Result<String> {
    let said = match cmd {
        DevCommand::State => said(&game.stated()?, false)?,
        DevCommand::Shot { out } => shot(out)?.display().to_string(),
        DevCommand::Here { json } => said(&game.here()?, json)?,
        DevCommand::Camera { secs } => camera(game, secs)?,
        DevCommand::Where { json } => said(&here::read(game, romfs)?, json)?,
        DevCommand::Teleport { place: None, .. } => bail!("no place to go"),
        DevCommand::Teleport {
            place: Some(place),
            near,
            side,
            age,
            hold,
        } if !hold.is_empty() => {
            let reader = bounds::Reader::new(romfs.clone())?;
            let to = place.parse()?;
            let warp = dev::arrive::Warp {
                near: near.as_deref(),
                side,
                age,
                hold: &hold,
            };
            let arrived = dev::arrive::arrive(game, &reader, &to, &warp)?;
            said(&arrived, false)?
        }
        DevCommand::Teleport {
            place: Some(place),
            near,
            side,
            age,
            ..
        } => {
            let teleported = game.teleport(romfs, &place, near.as_deref(), side, age)?;
            said(&teleported, false)?
        }
        DevCommand::Warp { actor, side } => {
            let warped = dev::stand::warp(game, romfs, &actor, side)?;
            said(&here::after(game, romfs, warped, false), false)?
        }
        DevCommand::Around {
            radius,
            live: true,
            json,
            ..
        } => said(&zootr_live::around::surveyed(game, romfs, radius)?, json)?,
        DevCommand::Around {
            radius, all, json, ..
        } => said(&zootr_live::around::read(game, romfs, radius, all)?, json)?,
        DevCommand::Scene { radius, json } => {
            said(&zootr_live::nav::scene::read(game, romfs, radius)?, json)?
        }
        DevCommand::Go {
            target,
            plan: true,
            json,
            ..
        } => {
            let picked = target.picked(game, romfs)?;
            said(&zootr_live::nav::plan::read(game, romfs, &picked)?, json)?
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
            let gone = drive::go(game, &mut input()?, romfs, &picked, &how)?;
            // No route from where he stands: say where that is, in bounds
            // or not.
            let stuck = gone.went.reason == Some(zootr_live::nav::went::Reason::NoRoute);
            said(&here::after(game, romfs, gone, stuck), json)?
        }
        DevCommand::Move { hour, secs, json } => {
            let moved = shove::moved(game, &mut input()?, romfs, hour, secs)?;
            said(&here::after(game, romfs, moved, false), json)?
        }
        DevCommand::Trace {
            steps,
            settle,
            out,
            json,
        } => said(
            &zootr_live::nav::trace::trace(game, &mut input()?, &steps, settle, out.as_deref())?,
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
            let leap = zootr_live::nav::leap::leap(
                game,
                &mut input()?,
                (from, to),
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
            let plan = zootr_live::nav::reach::ReachPlan {
                angles,
                far,
                near,
                step,
                word,
            };
            let reach = zootr_live::nav::reach::reach(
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
            let gd = GameData::named(romfs)?;
            let equipped = zootr_live::gear::equip_item(
                game,
                &gd,
                &mut input()?,
                &zootr_live::gear::named(&item),
            )?;
            said(&equipped, false)?
        }
        DevCommand::Face { target } => {
            let faced = act::faced(game, &mut input()?, romfs, &target)?;
            said(&faced, false)?
        }
        DevCommand::Aim { target, item, json } => {
            let gd = GameData::named(romfs)?;
            let aimed = dev::aim::aim(game, &gd, &mut input()?, romfs, &target, item)?;
            said(&aimed, json)?
        }
        DevCommand::Item { name, at, json } => {
            let gd = GameData::named(romfs)?;
            let input = &mut input()?;
            let wielded = zootr_live::gear::item(game, &gd, input, romfs, &name, at.as_ref())?;
            said(&wielded, json)?
        }
        DevCommand::Collect { target, json } => {
            let pickup = target.which(game, romfs)?;
            let gd = GameData::named(romfs)?;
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
                (Some(to), _) => Toward::Goal(to.spot(game, romfs)?),
                (None, Some(hour)) => Toward::Hour(hour),
                (None, None) => anyhow::bail!("push needs --to or --dir"),
            };
            let way = if pull { Way::Pull } else { Way::Push };
            let pushed = dev::push::push(game, &mut input()?, romfs, hash, toward, way, max.get())?;
            said(&pushed, json)?
        }
        DevCommand::Climb { target, way, json } => {
            let hash = target.hash(game, romfs)?;
            let climbed = dev::climb::climb(game, &mut input()?, romfs, hash, way)?;
            said(&climbed, json)?
        }
        DevCommand::Ocarina { song, json } => {
            let gd = GameData::named(romfs)?;
            said(&dev::ocarina::play(game, &gd, &mut input()?, song)?, json)?
        }
        DevCommand::Act {
            r#move,
            target,
            json,
        } => match (r#move, target) {
            (dev::moves::Move::Slash, Some(target)) => {
                let hash = target.hash(game, romfs)?;
                let gd = GameData::named(romfs)?;
                let input = &mut input()?;
                said(&dev::fight::slash(game, &gd, input, romfs, hash)?, json)?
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
            let stop = zootr_services::turn::kept(zootr_services::turn::session(), RENEW);
            let lost = || zootr_services::turn::lost(&stop);
            let fished = zootr_live::nav::fish::fish(
                game,
                &mut input()?,
                romfs,
                Some(hash),
                false,
                budget,
                &lost,
            )?;
            said(&fished, json)?
        }
        DevCommand::Use {
            target,
            close: true,
            json,
        } => {
            let gd = GameData::named(romfs)?;
            let which = target.which(game, romfs)?;
            let asked = Touching {
                romfs,
                target: &target,
                shot: Some(act::frame(which)?),
                under: false,
            };
            let touched = touched(game, &gd, &mut input()?, asked, |_| Ok(()))?;
            said(&touched, json)?
        }
        DevCommand::Use { target, json, .. } => {
            let hash = target.hash(game, romfs)?;
            said(&act::used(game, &mut input()?, romfs, hash)?, json)?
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
                (Some(item), _) => Shown::item(&ItemName::of(&item), from),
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
            within,
            follow: true,
            ..
        } => follow(game, romfs, within)?,
        DevCommand::Slay {
            target,
            within,
            list,
            budget,
            json,
            follow: false,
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
        } => {
            let to = dev::Reserved {
                map: &map,
                spot: &spot,
                event: &event,
                starter: &starter,
            };
            game.redirect(&to, secs, after)?
        }
        DevCommand::Step { challenge, step } => {
            let stepped = game.stepped(&GameData::named(romfs)?, &challenge, &step)?;
            said(&stepped, false)?
        }
        DevCommand::Play { event } => said(&game.play(romfs, &event)?, false)?,
        DevCommand::Apply { name } => said(&game.apply_in(romfs, &saved_test(&name)?)?, false)?,
        DevCommand::Checked { hash } => said(&game.checked(romfs, hash)?, false)?,
        DevCommand::Goals { name } => {
            let setup = saved_test(&name)?;
            let goals = game.goals(&GameData::named(romfs)?, &setup)?;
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
pub(super) fn find(
    romfs: &Romfs,
    kind: zootr_live::find::Kind,
    text: &str,
    json: bool,
) -> Result<()> {
    use zootr_live::find::{Kind, LinksMap, find};
    let here = match kind {
        Kind::Thing => (attach(false).and_then(zootr_live::dev::Dev::new))
            .and_then(|game| LinksMap::read(&game, romfs))
            .ok(),
        _ => None,
    };
    println!("{}", said(&find(romfs, text, kind, here.as_ref())?, json)?);
    Ok(())
}

/// The saved test setup called `name`, else the dev shortcut of that label.
pub(super) fn saved_test(name: &str) -> Result<TestSetup> {
    (Config::load()?.saved_tests.remove(name))
        .or_else(|| zootr_live::dev::shortcut::named(name).map(|s| s.setup))
        .with_context(|| format!("no saved test setup or shortcut is named {name}"))
}

/// Where the game's window sits, which needs no attaching.
fn game_window() -> Result<()> {
    let target = Config::load()?.target()?;
    let frame = zootr_live::game_window::frame(&target)?.context("the game has no window")?;
    println!("{} {} {} {}", frame.x, frame.y, frame.width, frame.height);
    Ok(())
}

pub(super) fn mem(cmd: MemCommand) -> Result<()> {
    use live::Memory;
    use live::search::{READ, Search, WRITE};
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
                    Memory::write(&game, at, &[u8::from(value)])?;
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
            let search = Search {
                needle,
                writable,
                from: from.as_deref().map(address).transpose()?.unwrap_or(0),
                to: to.as_deref().map(address).transpose()?.unwrap_or(u64::MAX),
                limit,
            };
            let regions = search.regions(game.regions())?;
            let hits = search.run(&game, &regions, |hit| {
                let (start, _, prot) = hit.region;
                println!("{:#x} (region {start:#x}, prot {prot})", hit.at);
            })?;
            println!("{hits} found");
        }
        MemCommand::Read { at, len } => {
            let at = address(&at)?;
            for (i, row) in Memory::read(&game, at, len)?.chunks(16).enumerate() {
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
            let start = Instant::now();
            let mut last = String::new();
            while start.elapsed().as_secs_f64() < secs {
                let line = (game.read_many(&ranges)?.iter())
                    .map(|data| ounce_formats::hex(data))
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
            let dir = snap_dir(&zootr_game::game::cache()?, &name)?;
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
            println!("was {:02x?}", Memory::read(&game, at, data.len())?);
            Memory::write(&game, at, &data)?;
            println!("now {:02x?}", Memory::read(&game, at, data.len())?);
        }
    }
    Ok(())
}

/// Where snap `name` is kept in `cache`. Its own folder only: `--new`
/// deletes it whole.
fn snap_dir(cache: &std::path::Path, name: &str) -> Result<std::path::PathBuf> {
    anyhow::ensure!(
        zootr_services::kept::plain(name),
        "{name} can't name a snap: use one word, with no slash or leading dot"
    );
    Ok(cache.join("mem").join(name))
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

/// Hex bytes, or `s:` and text.
fn bytes(text: &str) -> Result<Vec<u8>> {
    if let Some(s) = text.strip_prefix("s:") {
        return Ok(s.as_bytes().to_vec());
    }
    let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    anyhow::ensure!(
        digits.len().is_multiple_of(2),
        "{text} has an odd number of hex digits"
    );
    ounce_formats::unhex(&digits).with_context(|| format!("{text} isn't hex"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `mem snap .. --new` would delete the whole cache.
    #[test]
    fn a_snap_stays_in_a_folder_of_its_own() {
        let cache = std::path::Path::new("/fake");
        assert_eq!(snap_dir(cache, "hp").unwrap(), cache.join("mem").join("hp"));
        for name in ["", ".", "..", "../romfs", "/fake/home", "a/b"] {
            assert!(snap_dir(cache, name).is_err(), "{name}");
        }
    }

    #[test]
    fn a_needle_is_hex_or_text() {
        assert_eq!(bytes("0f 1e").unwrap(), [0x0f, 0x1e]);
        assert_eq!(bytes("0f1e").unwrap(), [0x0f, 0x1e]);
        assert_eq!(bytes("s:Ab").unwrap(), b"Ab");
        assert!(bytes("0f1").is_err());
        assert!(bytes("a\u{e9}b").is_err(), "not hex, and no panic");
        assert_eq!(address("0x7f21d600e0", 1).unwrap(), 0x007f_21d6_00e0);
        assert_eq!(address("main+0x10", 0x1000).unwrap(), 0x1010);
        assert!(address("main+zz", 0x1000).is_err());
        assert_eq!(range("main+0x10:8", 0x1000).unwrap(), (0x1010, 8));
        assert!(range("0x10", 0).is_err());
        assert!(range("0x10:x", 0).is_err());
    }
}
