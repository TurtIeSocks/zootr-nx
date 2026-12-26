//! Sheik's Serenade scene plays as Link opens the Ice Cavern's last chest,
//! which he can only do once. Without Sheik's soul the chest just opens, and
//! the scene waits: with the soul found, walking up to the chest plays it.

use anyhow::{Context, Result};
use ounce_formats::{Byml, EventKind, Link};

use super::waits;
use crate::checks::{self, SCALE, placement, referring, triple};
use crate::entrances::set_module;
use crate::flows::{self, Bools, Rewrites};
use crate::gamedata::{GameData, Op, got_flag};
use crate::known::ours::name;
use crate::known::{self, actor, area, entry, field, flag, flow, map, module, scene};
use crate::placed::static_file;
use crate::rsdb;
use crate::settings::NewGame;
use crate::shows;

/// The scene by itself: its event and its flow's entry.
const LATE: &str = "Rando_SoulSerenade";
/// The chest was opened without the soul.
const OPENED: &str = "Rando_SoulSerenadeOpened";
/// What the spot stands on.
const WAITS: &str = "Rando_SoulSerenadeWaits";

/// The point between the chest and where the scene has Link stand, and how
/// far the spot reaches from it: any nearer the door, he'd stand behind Sheik.
const AT: [f32; 3] = [-46.2, 109.2, 38.0];
const REACH: [f32; 3] = [8.0, 3.0, 4.5];

fn on(new_game: &NewGame) -> bool {
    waits(new_game, name::SOUL_SHEIK)
}

pub fn flags(new_game: &NewGame) -> Option<String> {
    on(new_game).then(|| OPENED.to_owned())
}

pub fn exps(new_game: &NewGame, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    if !on(new_game) {
        return Ok(Vec::new());
    }
    let learned = vec![Op::read(gd, flag::SAGE_OF_WATER_GET_WATER_SERENADE)?];
    let waits = [
        shows::by_name(OPENED, Op::Bool),
        shows::owned(name::SOUL_SHEIK.get()),
        shows::not(learned),
    ];
    Ok(vec![(WAITS.to_owned(), shows::all(waits.into_iter()))])
}

pub fn event(events: &mut rsdb::Events, new_game: &NewGame) -> Result<()> {
    match on(new_game) {
        true => events.copy(LATE, flow::SAGE_OF_WATER_MELODY_GET_WATER),
        false => Ok(()),
    }
}

/// Split the chest's event where Sheik comes in.
pub fn split(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if !on(new_game) {
        return Ok(());
    }
    rewrites.edit(flow::SAGE_OF_WATER, |f| {
        let open = f.start(entry::ICE_CAVERN_WATER_SERENADE)?;
        let chest = f.next(open).context("the chest's event does nothing")?;
        let starts = |e: &EventKind| match e {
            EventKind::Action { params, .. } => {
                flows::param(params, field::EVENT_NAME) == Some(scene::SY_TREASUREBOX.get())
            }
            _ => false,
        };
        let opens = starts(&f.events[chest as usize].kind);
        anyhow::ensure!(opens, "the Serenade's chest opens some other way");
        let song = f.next(chest).context("no scene after the chest")?;
        let late = f.copy(open, Some(song));
        f.add_entry(LATE, late)?;
        let mark = flows::set_true(f, OPENED, None)?;
        // The scene would have faded the screen in.
        let fade = flows::fade_in(f, Some(mark));
        let owned = flows::string(&got_flag(name::SOUL_SHEIK));
        let ask = Bools::load(f)?.ask(f, owned, song, fade)?;
        f.link(Link::Next(chest), Some(ask))
    })
}

/// Put the spot by the chest in `root`, the Banc `rel`.
pub fn place(rel: &str, root: &mut Byml, new_game: &NewGame) -> Result<bool> {
    if !on(new_game) || rel != static_file(area::ICE_CAVERN, map::ICE_CAVERN) {
        return Ok(false);
    }
    let [spot, starts, group] =
        ["Spot", "Starts", "Group"].map(|part| known::hash(&format!("{LATE}_{part}")));
    let flat = || triple([0.0; 3]);
    let zone = vec![(SCALE, triple(REACH))];
    let zone = placement(actor::AREA.get(), spot, triple(AT), flat(), zone);
    let event = Byml::from_iter([(field::REQUEST_EVENT_NAME.get(), Byml::from(LATE))]);
    let request = actor::EVENT_REQUEST_ACTOR.get();
    let event = vec![(checks::DYNAMIC, event)];
    let mut request = placement(request, starts, triple(AT), flat(), event);
    // Logic runs it, so its gate is read as the map loads.
    checks::gate_eager(&mut request, WAITS, false)?;
    checks::actor_list(root)?
        .context("no actors")?
        .extend([zone, request]);

    let slot = |id: &known::Name, hash| referring(id.get(), id.get(), hash);
    let references = vec![
        slot(field::AREA_6674, spot),
        slot(
            field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR_57CF,
            starts,
        ),
    ];
    let module = set_module(module::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1.get())?;
    let group = Byml::from_iter([
        (field::HASH.get(), Byml::U64(group)),
        ("Logic", module.into()),
        ("References", Byml::Array(references)),
    ]);
    let groups = root.as_mut_map()?.get_mut(field::AI_GROUPS.get());
    let groups = groups.context("no logic groups")?;
    groups.as_mut_array()?.push(group);
    Ok(true)
}
