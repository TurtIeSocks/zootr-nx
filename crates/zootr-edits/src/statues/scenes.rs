//! What a scene does without its people. Most start from a box on the
//! floor or a mark to play at, which stands only once every soul the scene
//! needs is found, so it plays the next time Link comes by. A few start from
//! a flow or on a flag, and those ask the soul there.

use anyhow::{Context, Result, ensure};
use oot_api::Placement;
use ounce_formats::{Byml, EventKind, Flowchart, Link};

use super::waits;
use crate::flags::played_flag;
use crate::flows::{self, Bools, GAME_DATA, IS_BOOL, Rewrites};
use crate::gamedata::{self, GameData, Op, got_flag};
use crate::known::ours::name;
use crate::known::{ActorName, FlagName, ItemName, actor, entry, field, flag, flow, scene};
use crate::settings::NewGame;
use crate::shows;

/// A placement a scene starts from.
struct Start {
    placement: Placement,
    /// Who the scene needs.
    souls: &'static [&'static ItemName],
    own: Own,
}

/// The gate a [`Start`] has in vanilla, whose negation it keeps.
enum Own {
    None,
    /// It stands, or doesn't, while this is on: only with the souls too.
    And(&'static FlagName),
    /// It stands, or doesn't, while this is on: without the souls too.
    OrMissing(&'static FlagName),
}

const fn at(placement: Placement, souls: &'static [&'static ItemName]) -> Start {
    Start {
        placement,
        souls,
        own: Own::None,
    }
}

/// The ice over adult King Zora. His gift comes from the hit that melts it,
/// so a hit spent on his statue would lose it.
const fn king_zoras_ice(placement: Placement) -> Start {
    Start {
        placement,
        souls: &[name::SOUL_KING_ZORA],
        own: Own::OrMissing(flag::SAGE_OF_WATER_IS_COMPLETED_EXP),
    }
}

/// A Great Fairy's mark, there until something else is played at it.
const fn fairy(placement: Placement) -> Start {
    Start {
        placement,
        souls: &[name::SOUL_GREAT_FAIRIES],
        own: Own::OrMissing(flag::FAIRY_FOUNTAIN_OCARINA_EVENT_OFF),
    }
}

/// A drawbridge, shut for Zelda's escape: it stays down until she can.
const fn bridge(placement: Placement) -> Start {
    Start {
        placement,
        souls: &[name::SOUL_ZELDA],
        own: Own::And(flag::IS_HYRULE_FIELD_BRIDGE_CLOSE),
    }
}

const STARTS: [Start; 42] = [
    at(
        Placement::KFMidoAndSariaBox,
        &[name::SOUL_MIDO, name::SOUL_SARIA],
    ),
    at(Placement::LWSariaOnBridgeBox, &[name::SOUL_SARIA]),
    at(Placement::SFMSariaBox, &[name::SOUL_SARIA]),
    at(Placement::GCDaruniaBox, &[name::SOUL_DARUNIA]),
    at(Placement::JabuRutoBox, &[name::SOUL_RUTO]),
    at(Placement::WaterTempleRutoBox, &[name::SOUL_RUTO]),
    at(Placement::SpiritTempleNabooruBox, &[name::SOUL_NABOORU]),
    king_zoras_ice(Placement::ZDFrozenKingZoraIce),
    king_zoras_ice(Placement::ZDThawedKingZoraIce),
    at(Placement::ZDFrozenKingZoraMeltBox, &[name::SOUL_KING_ZORA]),
    at(Placement::ZDThawedKingZoraMeltBox, &[name::SOUL_KING_ZORA]),
    at(Placement::ZDFrozenKingZoraTalkBox, &[name::SOUL_KING_ZORA]),
    at(Placement::ZDThawedKingZoraTalkBox, &[name::SOUL_KING_ZORA]),
    at(
        Placement::KakWindmillChildSongSpot,
        &[name::SOUL_WINDMILL_MAN],
    ),
    at(
        Placement::KakWindmillAdultSongSpot,
        &[name::SOUL_WINDMILL_MAN],
    ),
    at(
        Placement::KakWindmillBurnedSongSpot,
        &[name::SOUL_WINDMILL_MAN],
    ),
    at(Placement::HCImpaWall, &[name::SOUL_IMPA]),
    at(Placement::HCImpaTurnBackBox, &[name::SOUL_IMPA]),
    at(Placement::HCImpaStopsLinkBox1, &[name::SOUL_IMPA]),
    at(Placement::HCImpaStopsLinkBox2, &[name::SOUL_IMPA]),
    at(Placement::HCImpaLaterBox, &[name::SOUL_IMPA]),
    at(Placement::HCMeetZeldaBox, &[name::SOUL_ZELDA]),
    at(Placement::HFZeldasEscapeBox, &[name::SOUL_ZELDA]),
    at(Placement::MarketLightArrowsBox, &[name::SOUL_ZELDA]),
    bridge(Placement::HFDrawbridgeDown),
    bridge(Placement::HFDrawbridgeUp),
    bridge(Placement::MarketDrawbridgeDown),
    at(Placement::MarketSheikAtTempleBox, &[name::SOUL_SHEIK]),
    at(Placement::SFMSheikInForestBox, &[name::SOUL_SHEIK]),
    at(Placement::DMCSheikInCraterBox, &[name::SOUL_SHEIK]),
    at(Placement::ColossusSheikChildBox, &[name::SOUL_SHEIK]),
    at(Placement::ColossusSheikAdultBox, &[name::SOUL_SHEIK]),
    fairy(Placement::HCGreatFairyMark),
    fairy(Placement::OGCGreatFairyMark),
    fairy(Placement::DMTGreatFairyChildMark),
    fairy(Placement::DMTGreatFairyAdultMark),
    fairy(Placement::DMCGreatFairyChildMark),
    fairy(Placement::DMCGreatFairyAdultMark),
    fairy(Placement::ZFGreatFairyChildMark),
    fairy(Placement::ZFGreatFairyAdultMark),
    fairy(Placement::ColossusGreatFairyChildMark),
    fairy(Placement::ColossusGreatFairyAdultMark),
];

/// Each scene's start that waits in `new_game`, and the souls it waits for.
fn starts(new_game: &NewGame) -> impl Iterator<Item = (&'static Start, Vec<&'static ItemName>)> {
    STARTS.iter().filter_map(|s| {
        let souls = s.souls.iter().copied().filter(|soul| waits(new_game, soul));
        let souls: Vec<_> = souls.collect();
        (!souls.is_empty()).then_some((s, souls))
    })
}

/// The flag `start` stands on, if one the game has says it all.
fn plain(start: &Start, souls: &[&ItemName]) -> Option<String> {
    match (&start.own, souls) {
        (Own::None, [soul]) => Some(got_flag(soul)),
        _ => None,
    }
}

fn gate(start: &Start) -> String {
    format!("Rando_SoulScene_{}", start.placement.hash())
}

/// The placement fields that hold each scene back.
pub fn fields(new_game: &NewGame) -> Vec<String> {
    starts(new_game)
        .map(|(s, souls)| {
            let on = plain(s, &souls).unwrap_or_else(|| gate(s));
            let hash = s.placement.hash();
            format!("{hash}.Presence.{}={on}", field::FLAG_NAME)
        })
        .collect()
}

/// The BoolExps those that take more than one flag stand on.
pub fn exps(new_game: &NewGame, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    let more = starts(new_game).filter(|(s, souls)| plain(s, souls).is_none());
    more.map(|(s, souls)| {
        let found = shows::all(souls.iter().map(|soul| shows::owned(soul.get())));
        let program = match s.own {
            Own::None => found,
            Own::And(flag) => shows::and(vec![Op::read(gd, flag)?], found),
            Own::OrMissing(flag) => shows::or(vec![Op::read(gd, flag)?], shows::not(found)),
        };
        Ok((gate(s), program))
    })
    .collect()
}

/// Sheik's Nocturne scene in Kakariko, which the village's arrival starts
/// on this flag.
pub fn game_data(root: &mut Byml, new_game: &NewGame) -> Result<()> {
    if !waits(new_game, name::SOUL_SHEIK) {
        return Ok(());
    }
    let mut also = shows::owned(name::SOUL_SHEIK.get());
    also.push(Op::And);
    gamedata::extend(
        root,
        flag::SAGE_OF_SHADOW_BURNING_EVENT_SHOULD_PLAYED,
        &also,
    )
}

/// The flows that ask a soul before their scene, or before the part of it
/// a person has.
pub fn flows(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if waits(new_game, name::SOUL_ZELDA) {
        rewrites.edit(scene::SY_OCARINA, light_arrows)?;
    }
    if waits(new_game, name::SOUL_DARUNIA) {
        rewrites.edit(flow::GET_STONE_OF_FIRE, |f| {
            let (door, he) = (
                entry::GORON_CITY_PLAY_ZELDAS_LULLABY,
                actor::NPC_GORON_DARUNIA_CHILD,
            );
            let parts = without(f, f.start(door)?, he, name::SOUL_DARUNIA)?;
            ensure!(parts == 2, "Darunia has {parts} parts in his door's song");
            Ok(())
        })?;
    }
    Ok(())
}

/// A song at the Temple of Time starts Zelda's Light Arrows scene until
/// it's played: only once her soul is found.
fn light_arrows(f: &mut Flowchart) -> Result<()> {
    let played = played_flag(scene::TIME_TEMPLE_0090.get());
    let asks = flows::running_on(f, IS_BOOL, GAME_DATA, &played);
    let [ask] = asks[..] else {
        anyhow::bail!("{} questions on the Light Arrows scene", asks.len());
    };
    let EventKind::Switch { cases, .. } = &f.events[ask as usize].kind else {
        anyhow::bail!("the question isn't one");
    };
    let at = cases
        .iter()
        .position(|&(answer, _)| answer == EventKind::NO);
    let at = at.context("nothing plays the scene")?;
    let play = cases[at].1;
    let end = flows::ending(f).context("no quiet end")?;
    let owned = flows::string(&got_flag(name::SOUL_ZELDA));
    let ask_soul = Bools::load(f)?.ask(f, owned, play, end)?;
    f.link(Link::Branch(ask, at), Some(ask_soul))
}

/// Have each branch after `from` that starts with something `person` does
/// skip all they do in a row until `soul` is found. Returns how many.
fn without(f: &mut Flowchart, from: u16, person: &ActorName, soul: &ItemName) -> Result<usize> {
    let theirs = |f: &Flowchart, at: u16| match &f.events[at as usize].kind {
        EventKind::Action { actor, .. } => f.actor_of(*actor).name == person.get(),
        _ => false,
    };
    let mut parts = Vec::new();
    for at in flows::reachable_from(f, Some(from)) {
        if let EventKind::Fork { branches, .. } = &f.events[at as usize].kind {
            let own = branches.iter().enumerate().filter(|&(_, &b)| theirs(f, b));
            parts.extend(own.map(|(n, &b)| (Link::Branch(at, n), b)));
        }
    }
    let bools = Bools::load(f)?;
    let end = flows::ending(f).context("no quiet end")?;
    for (link, part) in &parts {
        let mut past = Some(*part);
        while let Some(at) = past.filter(|&at| theirs(f, at)) {
            past = f.next(at);
        }
        let owned = flows::string(&got_flag(soul));
        let ask = bools.ask(f, owned, *part, past.unwrap_or(end))?;
        f.link(*link, Some(ask))?;
    }
    Ok(parts.len())
}

/// Each start by its placement, and the gate it says the game gave it.
#[cfg(test)]
pub(super) fn owns() -> std::collections::HashMap<u64, Option<&'static FlagName>> {
    let own = |s: &Start| match s.own {
        Own::None => None,
        Own::And(flag) | Own::OrMissing(flag) => Some(flag),
    };
    STARTS
        .iter()
        .map(|s| (s.placement.hash(), own(s)))
        .collect()
}
