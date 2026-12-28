//! Talks between people with souls of their own: whoever Link speaks to
//! goes on without a friend whose soul is missing. The friend's lines and
//! moves are left out, and what the two do together the one does alone.

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart, Params, Value};

use super::scenes::ask_by;
use super::waits;
use crate::flows::{self, Model, Rewrites};
use crate::known::ours::name;
use crate::known::{ActorName, EntryName, ItemName, actor, entry, field, flow};
use crate::settings::NewGame;

/// Someone, and their soul.
type Friend = (&'static ActorName, &'static ItemName);

const FRIEND: Friend = (actor::NPC_HYLIA_002_CHILD, name::SOUL_DRAINPIPE_MANS_FRIEND);
const FRIEND_GROWN: Friend = (actor::NPC_HYLIA_002_ADULT, name::SOUL_DRAINPIPE_MANS_FRIEND);
const DRAINPIPE: Friend = (actor::NPC_HYLIA_003_CHILD, name::SOUL_DRAINPIPE_MAN);
const DRAINPIPE_GROWN: Friend = (actor::NPC_HYLIA_003_ADULT, name::SOUL_DRAINPIPE_MAN);
const STORYTELLER_GROWN: Friend = (actor::NPC_HYLIA_005_ADULT, name::SOUL_OLD_STORYTELLER);
const BEARDED_GROWN: Friend = (actor::NPC_HYLIA_007_ADULT, name::SOUL_BEARDED_GUY);
const HOUSEMATE: Friend = (actor::NPC_HYLIA_010_CHILD, name::SOUL_IMPAS_HOUSEMATE);
const HOUSEMATE_GROWN: Friend = (actor::NPC_HYLIA_010_ADULT, name::SOUL_IMPAS_HOUSEMATE);
const MUTOH: Friend = (actor::NPC_HYLIA_012_CHILD, name::SOUL_CARPENTER_BOSS);
const SPENDER: Friend = (actor::NPC_HYLIA_032_CHILD, name::SOUL_BIG_SPENDER);
const CAREFUL: Friend = (actor::NPC_HYLIA_033_CHILD, name::SOUL_CAREFUL_SHOPPER);
const FINE_GOODS: Friend = (actor::NPC_HYLIA_035_CHILD, name::SOUL_FINE_GOODS_SELLER);
const BEGGAR_GROWN: Friend = (actor::NPC_HYLIA_046_BOTTLE_SHOP_CHILD, name::SOUL_BEGGAR);
const GREETER: Friend = (actor::NPC_HYLIA_051_CHILD, name::SOUL_KAKARIKO_GREETER);
const GREETER_GROWN: Friend = (actor::NPC_HYLIA_051_ADULT, name::SOUL_KAKARIKO_GREETER);
const HURRIED: Friend = (actor::NPC_HYLIA_055_CHILD, name::SOUL_HURRIED_HYLIAN);
const GRABBER: Friend = (actor::NPC_HYLIA_056_CHILD, name::SOUL_SALE_GRABBER);
const STANDOFFISH: Friend = (actor::NPC_HYLIA_057_CHILD, name::SOUL_STANDOFFISH_HYLIAN);
const UNDECIDED: Friend = (actor::NPC_HYLIA_059_CHILD, name::SOUL_UNDECIDED_SHOPPER);
const OVERWHELMED: Friend = (actor::NPC_HYLIA_061_CHILD, name::SOUL_OVERWHELMED_SHOPPER);
const TALON: Friend = (actor::NPC_HYLIA_TALON_ADULT_KAKARIKO, name::SOUL_TALON);
const TEMPLE_GUIDE: Friend = (actor::NPC_HYLIA_062_CHILD, name::SOUL_TEMPLE_GUIDE);
const SINGER_GROWN: Friend = (actor::NPC_KOKIRI_009_ADULT, name::SOUL_RUPEE_SINGER);
const SHIELD_FAN_GROWN: Friend = (actor::NPC_KOKIRI_010_ADULT, name::SOUL_SHIELD_FAN);

/// Whom Link speaks to, and who joins in.
pub(super) const TALKS: [(&ActorName, &[Friend]); 27] = [
    (FRIEND.0, &[DRAINPIPE]),
    (DRAINPIPE.0, &[FRIEND]),
    (FRIEND_GROWN.0, &[DRAINPIPE_GROWN]),
    (DRAINPIPE_GROWN.0, &[FRIEND_GROWN]),
    (STORYTELLER_GROWN.0, &[BEARDED_GROWN]),
    (
        BEARDED_GROWN.0,
        &[STORYTELLER_GROWN, HOUSEMATE_GROWN, GREETER_GROWN],
    ),
    (HOUSEMATE.0, &[GREETER]),
    (HOUSEMATE_GROWN.0, &[BEARDED_GROWN, GREETER_GROWN]),
    (GREETER.0, &[HOUSEMATE, MUTOH]),
    (
        GREETER_GROWN.0,
        &[BEARDED_GROWN, HOUSEMATE_GROWN, BEGGAR_GROWN, TALON],
    ),
    // She stays without her soul, so no one leaves her out.
    (actor::NPC_HYLIA_049_CHILD, &[HOUSEMATE]),
    (actor::NPC_HYLIA_049_ADULT, &[STORYTELLER_GROWN]),
    (CAREFUL.0, &[UNDECIDED]),
    (UNDECIDED.0, &[CAREFUL]),
    (actor::NPC_HYLIA_034_CHILD, &[FINE_GOODS]),
    (FINE_GOODS.0, &[SPENDER]),
    (actor::NPC_HYLIA_054_CHILD, &[FINE_GOODS]),
    (HURRIED.0, &[GRABBER]),
    (GRABBER.0, &[HURRIED]),
    (STANDOFFISH.0, &[OVERWHELMED, TEMPLE_GUIDE]),
    (OVERWHELMED.0, &[STANDOFFISH, TEMPLE_GUIDE]),
    (TEMPLE_GUIDE.0, &[STANDOFFISH, OVERWHELMED]),
    // He runs up to the shop, unless he's there already.
    (
        actor::NPC_HYLIA_021_SHOP_CHILD,
        &[(actor::NPC_HYLIA_031_CHILD, name::SOUL_WINDOW_SHOPPER)],
    ),
    (
        actor::NPC_HYLIA_006_ADULT,
        &[(actor::NPC_HYLIA_001_ADULT, name::SOUL_MAN_ON_THE_ROOF)],
    ),
    // The boy who plays at being him picks one of his three lines.
    (
        actor::NPC_HYLIA_DAMPE_001,
        &[(actor::NPC_HYLIA_030_CHILD, name::SOUL_GRAVEYARD_BOY)],
    ),
    (SINGER_GROWN.0, &[SHIELD_FAN_GROWN]),
    (SHIELD_FAN_GROWN.0, &[SINGER_GROWN]),
];

/// Has each talk ask its friends' souls, by the question `asks` where its
/// flow has none.
pub(super) fn flows(rewrites: &mut Rewrites, new_game: &NewGame, asks: &Model) -> Result<()> {
    let common = flows::timeline(rewrites.romfs(), flow::NPC_COMMON)?;
    let says = saying(&common)?;
    for (host, friends) in TALKS {
        for (friend, soul) in friends.iter().filter(|f| waits(new_game, f.1)) {
            rewrites.edit(host.flow(), |f| {
                let parts = alone(f, asks, &says, friend, soul)?;
                ensure!(parts > 0, "{friend} has no part in {host}'s talk");
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// How a pair's shared call has the one who speaks say their line.
fn saying(common: &Flowchart) -> Result<Model> {
    let lines = flows::events(common, SAY).into_iter();
    let of_pair = |p: &Params| {
        let line = flows::held(p, field::MESSAGE_ID);
        matches!(line, Some(Value::Argument(a)) if a == field::WASHA_MESSAGE_ID.get())
    };
    let pair = flows::reachable(common, entry::MULTIPLE_EVENT_TALK_PAIR)?;
    let lines = lines.filter(|(at, p)| pair.contains(at) && of_pair(p));
    let (at, _) = flows::single(lines, "a pair's line")?;
    flows::model(common, SAY, at)
}

const SAY: (&ActorName, &EntryName) = (actor::NPC_EVENT_STARTER, entry::EVENT_TALK);

/// Whether event `at` has `person` do, answer or be part of something, or
/// has another look for them. A
/// call into their flow alone isn't: some borrow a camera move kept there.
pub(super) fn involves(f: &Flowchart, at: u16, person: &str) -> bool {
    let kind = &f.events[at as usize].kind;
    let does = matches!(kind, EventKind::Action { actor, .. } | EventKind::Switch { actor, .. }
        if f.actor_of(*actor).name == person);
    let is = |v: &Value| match v {
        Value::ActorId { name, .. } => name == person,
        Value::String(names) => names.iter().any(|name| name == person),
        _ => false,
    };
    does || flows::params_of(kind).is_some_and(|p| p.iter().any(|(_, v)| is(v)))
}

/// Have each part `friend` has in `f` wait for `soul`. Returns how many.
fn alone(
    f: &mut Flowchart,
    asks: &Model,
    says: &Model,
    friend: &ActorName,
    soul: &ItemName,
) -> Result<usize> {
    let theirs: Vec<u16> = (0..f.events.len() as u16)
        .filter(|&at| involves(f, at, friend))
        .collect();
    for &at in &theirs {
        let links = f.links_to(at);
        let instead = match without(f, says, at, friend)? {
            Some(instead) => Some(instead),
            None => past(f, at),
        };
        let ask = f.events.len();
        ask_by(f, asks, soul, links, at, instead.unwrap_or(at))?;
        // An answer with no case of its own ends the branch.
        if instead.is_none()
            && let EventKind::Switch { cases, .. } = &mut f.events[ask].kind
        {
            cases.retain(|c| c.0 == EventKind::YES);
        }
    }
    Ok(theirs.len())
}

/// Where the talk goes on past event `at`. Someone who isn't there has gone
/// home, where the game asks that, and any other question about them is
/// answered no.
fn past(f: &mut Flowchart, at: u16) -> Option<u16> {
    match &f.events[at as usize].kind {
        EventKind::Switch {
            actor,
            query,
            cases,
            ..
        } => {
            let asked = &f.actor_of(*actor).queries[*query as usize];
            let home = *asked == *entry::EVENT_QUERY_IS_GO_BACK_HOME.get();
            let answer = if home { EventKind::YES } else { EventKind::NO };
            cases.iter().find(|c| c.0 == answer).map(|c| c.1)
        }
        _ => f.next(at).or_else(|| flows::ending_or_new(f)),
    }
}

/// What the one Link speaks to does alone in the place of event `at`, a
/// call for the two of them: their greeting, or a line of their own.
fn without(f: &mut Flowchart, says: &Model, at: u16, friend: &ActorName) -> Result<Option<u16>> {
    let EventKind::SubFlow {
        next,
        params,
        entry_point,
        ..
    } = f.events[at as usize].kind.clone()
    else {
        return Ok(None);
    };
    let held = |key: &str| flows::held(&params, key).cloned();
    if GREETINGS.iter().any(|e| e.get() == entry_point) {
        let how = [field::ARG_TURN, field::ARG_GREETING].map(|key| {
            (
                key.to_string(),
                held(key).unwrap_or(Value::Int(vec![TURNS])),
            )
        });
        return Ok(Some(f.push(EventKind::SubFlow {
            next,
            params: how.into(),
            flowchart: flow::INIT_TALK.to_string(),
            entry_point: flow::INIT_TALK.entry().to_string(),
        })));
    }
    if entry_point != entry::MULTIPLE_EVENT_TALK_PAIR.get() {
        return Ok(None);
    }
    let speaks = |who: &ActorName| matches!(held(field::WASHA_ACTOR), Some(Value::ActorId { name, .. }) if name == who.get());
    if speaks(friend) {
        return Ok(None);
    }
    let line = held(field::WASHA_MESSAGE_ID).is_some();
    ensure!(line, "{} event {at} has no line", f.name);
    let own = |key| held(key).unwrap_or_else(|| flows::string(""));
    let sets = [
        (field::MESSAGE_ID, own(field::WASHA_MESSAGE_ID)),
        (field::AS_NAME, own(field::WASHA_AS_NAME)),
    ];
    says.push(f, sets, next).map(Some)
}

/// How one who's greeted alone turns to Link and greets him, in most talks.
const TURNS: i32 = 4;

/// The ways several start a talk together.
const GREETINGS: [&EntryName; 4] = [
    entry::INIT_TALK_PAIR,
    entry::INIT_TALK_PAIR_NO_SPEAKER_NPC_PLAY_AS,
    entry::INIT_TALK_TRIO_NO_SPEAKER_NPC_PLAY_AS,
    entry::IS_GATHERING_NPC_INIT_TALK_PAIR_MOVE_TALK,
];
