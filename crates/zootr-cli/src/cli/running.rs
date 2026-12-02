//! The commands that talk to the running game: watching its GameData,
//! setting a value, giving an item and the dev panel's requests.

use std::fmt::Display;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use ounce_formats::Romfs;
use serde::Serialize;

use super::dev_args::{DevCommand, MemCommand, Switch};
use crate::config::{Config, Target, TestSetup};
use crate::nav::{act, bounds, drive, shove};
use crate::notice::Shown;
use crate::play::{self, Input};
use crate::tracker::Flag;
use crate::{gamedata, live, recorder, steps, warp};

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

/// The installed seed's gamedata, or the game's own when there's no target
/// or the target has no seed installed.
pub(super) fn installed_gamedata(romfs: &Romfs) -> Result<gamedata::GameData> {
    let installed = Config::load()
        .and_then(|c| Ok(c.target()?.mod_dir.join("romfs").join(gamedata::PATH)))
        .and_then(|file| Ok(std::fs::read(file)?));
    match installed {
        Ok(raw) => gamedata::GameData::parse(&romfs.dicts().decompress(gamedata::PATH, &raw)?),
        Err(_) => gamedata::GameData::load(romfs),
    }
}

pub(super) fn set(romfs: &Romfs, name: &str, value: &str) -> Result<()> {
    use live::Memory;
    let gd = installed_gamedata(romfs)?;
    let info = gd.info(name)?;
    if value == "?" {
        if !info.choices.is_empty() {
            println!("{name} takes one of: {}", info.choices.join(", "));
        }
        if let Some(default) = &info.default {
            println!("default: {default}");
        }
    } else {
        info.check(name, value)?;
    }
    let hash = live::hash(name)?;
    let game = attach(value != "?")?;
    let located = live::locate(&game, game.global(), hash);
    // An array or a binary isn't held inline: read it whole instead.
    if let (Err(_), "?") = (&located, value) {
        println!("{name}: {}", live::read(&game, &gd, game.global(), hash)?);
        return Ok(());
    }
    let (kind, at, len) = located?;
    let show = |label: &str| -> Result<()> {
        let both = game.read(at, len * 2)?;
        println!("{label}: {:02x?} saved {:02x?}", &both[..len], &both[len..]);
        Ok(())
    };
    println!("{name} is a {kind} at {at:#x}");
    show("was")?;
    if value != "?" {
        game.set(hash, value)?;
        show("now")?;
    }
    Ok(())
}

pub(super) fn dev(romfs: &Romfs, game_path: &Path, cmd: DevCommand) -> Result<()> {
    use crate::dev::{self, Dev, Place, Request};
    let reads = matches!(
        cmd,
        DevCommand::State
            | DevCommand::Here { .. }
            | DevCommand::Where { .. }
            | DevCommand::Around { .. }
            | DevCommand::Scene { .. }
            | DevCommand::Go { plan: true, .. }
            | DevCommand::Checked { .. }
            | DevCommand::Nearby { .. }
    );
    let game = Dev::new(attach(!reads)?)?;
    let said = match cmd {
        DevCommand::State => {
            let s = game.state()?;
            let age = if s.child { "child" } else { "adult" };
            let busy = [(s.loading, ", loading"), (s.event, ", event playing")];
            let busy: String = busy.iter().filter(|b| b.0).map(|b| b.1).collect();
            let rescue = game.rescue()?.map(|r| format!("\n{r}")).unwrap_or_default();
            format!("{} as {age}{busy}{rescue}", s.map)
        }
        DevCommand::Here { json } => said(&game.here()?, json)?,
        DevCommand::Where { json } => said(&bounds::read(&game, romfs, game_path)?, json)?,
        DevCommand::Teleport {
            place,
            near,
            side,
            age,
        } => {
            let place = Place::parse(&place)?;
            dev::known(&place, &dev::places(romfs)?)?;
            let at = (near.as_deref())
                .map(|actor| warp::spot(romfs, &place.map, actor, side))
                .transpose()?;
            let went = game.go_as(&place, age.map(|a| a == crate::world::Era::Child))?;
            match near.zip(at) {
                Some((actor, at)) => {
                    game.land(&place.map)?;
                    let warped = game.warp(at)?;
                    format!("{went}, then {warped} beside {actor}")
                }
                None => went.into(),
            }
        }
        DevCommand::Warp { actor, side } => {
            let warped = dev::stand::warp(&game, romfs, game_path, &actor, side)?;
            bounds::after(&game, romfs, game_path, warped, false, false)
        }
        DevCommand::Around { radius, all, json } => {
            said(&crate::around::read(&game, romfs, radius, all)?, json)?
        }
        DevCommand::Scene { radius, json } => said(
            &crate::nav::scene::read(&game, romfs, game_path, radius)?,
            json,
        )?,
        DevCommand::Go {
            hash,
            plan: true,
            json,
            ..
        } => said(
            &crate::nav::route::read(&game, romfs, game_path, hash)?,
            json,
        )?,
        DevCommand::Go {
            hash,
            use_it,
            warp,
            budget,
            json,
            ..
        } => {
            let how = drive::How {
                then_use: use_it,
                warp,
                budget: Duration::from_secs(budget),
            };
            let gone = drive::go(&game, &mut input()?, romfs, game_path, hash, &how)?;
            // No route from where he stands: say where that is, in bounds
            // or not.
            let stuck = gone.went.reason == Some(crate::nav::went::Reason::NoRoute);
            bounds::after(&game, romfs, game_path, said(&gone, json)?, json, stuck)
        }
        DevCommand::Move { hour, secs, json } => {
            let moved = shove::moved(&game, &mut input()?, romfs, game_path, hour, secs)?;
            bounds::after(&game, romfs, game_path, said(&moved, json)?, json, false)
        }
        DevCommand::Trace {
            steps,
            settle,
            out,
            json,
        } => said(
            &crate::nav::trace::trace(&game, &mut input()?, &steps, settle, out.as_deref())?,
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
                &game,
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
            hash,
            word,
            angles,
            far,
            near,
            step,
            out,
            vision,
            json,
        } => {
            let plan = crate::nav::reach::Plan {
                angles,
                far,
                near,
                step,
                word,
            };
            let reach = crate::nav::reach::reach(
                &game,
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
            match dev::aim::weapon(&item) {
                Some(w) => dev::aim::equip(&game, &gd, &mut input()?, w)?,
                None => crate::gear::equip(&game, &gd, &mut input()?, &item)?,
            }
            crate::gear::equipped(&game, &gd, &item)?
        }
        DevCommand::Face { target } => {
            let (faced, off) = act::faced(&game, &mut input()?, romfs, game_path, &target)?;
            let word = if faced { "facing" } else { "not facing" };
            format!("{word} {target}, {off:.1} m off")
        }
        DevCommand::Aim { target, item, json } => {
            let gd = recorder::gamedata(romfs)?;
            let aimed = dev::aim::aim(&game, &gd, &mut input()?, romfs, game_path, &target, item)?;
            said(&aimed, json)?
        }
        DevCommand::Collect { hash, json } => {
            let gd = recorder::gamedata(romfs)?;
            said(
                &dev::collect::collect(&game, &gd, &mut input()?, hash)?,
                json,
            )?
        }
        DevCommand::Push {
            hash,
            to,
            dir,
            pull,
            max,
            json,
        } => {
            use dev::push::{Toward, Way};
            let toward = match (to, dir) {
                (Some(to), _) => Toward::Goal(dev::aim::spot(&game, romfs, game_path, &to)?),
                (None, Some(hour)) => Toward::Hour(hour),
                (None, None) => anyhow::bail!("push needs --to or --dir"),
            };
            let way = if pull { Way::Pull } else { Way::Push };
            let pushed = dev::push::push(&game, &mut input()?, romfs, hash, toward, way, max)?;
            said(&pushed, json)?
        }
        DevCommand::Ocarina { song, json } => {
            let gd = recorder::gamedata(romfs)?;
            said(&dev::ocarina::play(&game, &gd, &mut input()?, song)?, json)?
        }
        DevCommand::Act {
            r#move,
            target,
            json,
        } => match (r#move, target) {
            (dev::moves::Move::Slash, Some(hash)) => {
                let gd = recorder::gamedata(romfs)?;
                let input = &mut input()?;
                said(
                    &dev::fight::slash(&game, &gd, input, (romfs, game_path), hash)?,
                    json,
                )?
            }
            (_, Some(_)) => anyhow::bail!("only slash takes a target"),
            (_, None) => said(&dev::moves::act(&game, &mut input()?, r#move)?, json)?,
        },
        DevCommand::Fish { hash, budget, json } => {
            let budget = std::time::Duration::from_secs(budget);
            // A run can outlast the queue's lease: renew it, and stop once a
            // renewal is refused.
            let stop = crate::turn::kept(crate::turn::session(), RENEW);
            let lost = || crate::turn::lost(&stop);
            let fished = crate::nav::fish::fish(
                &game,
                &mut input()?,
                romfs,
                game_path,
                hash,
                budget,
                &lost,
            )?;
            said(&fished, json)?
        }
        DevCommand::Use { hash, json } => said(
            &act::used(&game, &mut input()?, romfs, game_path, hash)?,
            json,
        )?,
        DevCommand::Switches { on, off } => {
            if off || !on.is_empty() {
                game.set_switches(dev::Switches {
                    health: on.contains(&Switch::Health),
                    magic: on.contains(&Switch::Magic),
                    resources: on.contains(&Switch::Resources),
                })?;
            }
            let s = game.switches()?;
            let held = [
                ("health", s.health),
                ("magic", s.magic),
                ("resources", s.resources),
            ];
            let on: Vec<_> = held.iter().filter(|(_, on)| *on).map(|(n, _)| *n).collect();
            match on.is_empty() {
                true => "no switches on".into(),
                false => format!("on: {}", on.join(", ")),
            }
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
                    let target = dev::Target::parse(&t);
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
        DevCommand::Age => game.switch_age(romfs, &dev::places(romfs)?)?,
        DevCommand::Time { hour } => game.ask(&Request::Time(hour))?.into(),
        DevCommand::Redirect {
            map,
            spot,
            event,
            secs,
            after,
        } => game.redirect([&map, &spot, &event], secs, after)?,
        DevCommand::Step { challenge, step } => {
            steps::check(&recorder::gamedata(romfs)?, &challenge, &step)?;
            let done = game.ask(&Request::Step(challenge.clone(), step.clone()))?;
            format!("{done} {challenge}={step}")
        }
        DevCommand::Play { event } => match game.play(&event)? {
            true => format!("played {event}"),
            false => format!(
                "sent {event}, but no event started: the game may hold it back (a door not \
                 opened, a quest step not reached)"
            ),
        },
        DevCommand::Apply { name } => {
            let setup = saved_test(&name)?;
            let near = crate::dev::near(romfs, &setup, || Ok(game.state()?.map))?;
            let applied = game.apply(&recorder::gamedata(romfs)?, &setup, near)?;
            let held = applied
                .held
                .iter()
                .map(|g| format!("{g} held before Apply"));
            applied
                .done
                .into_iter()
                .chain(held)
                .collect::<Vec<_>>()
                .join("\n")
        }
        DevCommand::Checked { hash } => {
            let gd = installed_gamedata(romfs)?;
            let history = crate::history::History::load()?;
            let spots = match history.installed().id.map(|id| history.report(id)) {
                Some(report) => report?.spots,
                None => Vec::new(),
            };
            match crate::ledger::seed_flag(romfs, &gd, &spots, hash)? {
                None => "no flag".into(),
                // A pickup's Bool exists only in a seed that shuffles it.
                Some(Flag::Bool(h)) if gd.entry(h).is_none() => "no flag in this seed".into(),
                Some(Flag::Bool(h)) => (game.game().get(&gd, h)? == "true").to_string(),
                Some(Flag::Key(k)) => {
                    let g = game.game();
                    live::keys(g, g.global())?.contains(&k).to_string()
                }
            }
        }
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
    println!("{said}");
    Ok(())
}

pub(super) fn saved_test(name: &str) -> Result<TestSetup> {
    (Config::load()?.saved_tests.remove(name))
        .with_context(|| format!("no saved test setup is named {name}"))
}

/// How far a search reads at once, so a big region never stalls the game.
const CHUNK: usize = 1 << 20;

/// The protection bits [`live::Game::regions`] gives.
const READ: i32 = 1;
const WRITE: i32 = 2;

pub(super) fn mem(cmd: MemCommand) -> Result<()> {
    use live::Memory;
    let writes = matches!(
        cmd,
        MemCommand::Write { .. } | MemCommand::Key { set: Some(_), .. }
    );
    let game = attach(writes)?;
    let main = game.global() - u64::from(crate::patch::OFFSETS.got.gamedata);
    let address = |text: &str| address(text, main);
    match cmd {
        MemCommand::Actors { prefix } => {
            let wanted = |name: &str| {
                prefix.is_empty() || prefix.iter().any(|p| name.starts_with(p.as_str()))
            };
            game.deadline().within(live::SENSE);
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
                .map(|r| range(r, main))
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
    use crate::game;
    use crate::known::flag;

    #[test]
    fn set_refuses_a_bad_enum_or_bool_before_looking_for_the_game() {
        let Some(romfs) = game::dev_dump() else {
            return;
        };
        for (name, value, valid) in [
            (
                crate::steps::saved(crate::known::flow::GOTO_HYRULE_CASTLE).as_str(),
                "Step1",
                format!("{}, Ready, Step01", flag::NOT_READY).as_str(),
            ),
            (flag::HYRULE_FIELD_ARRIVE_ENTRANCE, "yes", "true, false"),
        ] {
            let said = set(&romfs, name, value).unwrap_err().to_string();
            assert!(
                said.contains(format!("{value} isn't a value of {name}").as_str()),
                "{said}"
            );
            assert!(said.contains(valid), "{said}");
        }
    }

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
