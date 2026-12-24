//! The Archipelago client: sends the checks Link makes, gives him what
//! other worlds find for him, and reports the goal. One core for the app
//! and `zootr ap connect`, which only start it and show its notes.
//!
//! The game side is [`super::game`]'s [`Game`] trait, so the core runs
//! against a fake in tests.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, ensure};
use archipelago_rs::{self as ap, ClientStatus, ConnectionOptions, ConnectionState, ItemHandling};
use ounce_romfs::Romfs;

use super::deal::Dealt;
use super::death::{Death, Deaths, Done};
pub use super::game::{Game, Landed};
use super::ids::Ids;
pub use super::note::Note;
use super::notice::Notices;
use super::room_state::Watch;
pub use super::room_state::{Elsewhere, RoomHints};
use super::trouble::{Source, Troubles};
use super::{ApSeed, GAME};
use zootr_game::known::ItemName;
pub use zootr_seed::tracker::RoomHint;

/// The seed's AP ids: each free check's location, each item's actor.
/// And whether the slot plays DeathLink.
pub struct Book {
    locations: HashMap<u64, i64>,
    /// Its reverse: each location's check.
    spots: HashMap<i64, u64>,
    actors: HashMap<i64, ItemName>,
    death_link: bool,
}

impl Book {
    pub fn new(romfs: &Romfs, seed: &ApSeed) -> Result<Self> {
        let dealt = Dealt::new(romfs, &seed.full_settings())?;
        let ids = Ids::load()?;
        let id = |n: u64| i64::try_from(n).context("an AP id past i64");
        let locations: HashMap<u64, i64> = (seed.placements.keys())
            .filter_map(|&h| Some((h, ids.location_id(h)?)))
            .map(|(h, l)| Ok((h, id(l)?)))
            .collect::<Result<_>>()?;
        let actors = (dealt.any_by_id(&ids)?)
            .into_iter()
            .map(|(i, a)| Ok((id(i)?, a)))
            .collect::<Result<_>>()?;
        let spots = locations.iter().map(|(&h, &l)| (l, h)).collect();
        Ok(Self {
            locations,
            spots,
            actors,
            death_link: seed.death_link,
        })
    }

    /// The AP location of `spot`, if AP placed it.
    pub fn location(&self, spot: u64) -> Option<i64> {
        self.locations.get(&spot).copied()
    }

    /// The check at AP location `id`, if it's one of ours.
    pub fn spot(&self, id: i64) -> Option<u64> {
        self.spots.get(&id).copied()
    }

    /// What of `spots` to send: each one AP placed whose location the
    /// server `knows`, with that location. Then the locations it doesn't
    /// know, which would make it refuse the whole send.
    fn sendable(&self, spots: &[u64], knows: impl Fn(i64) -> bool) -> (Vec<(u64, i64)>, Vec<i64>) {
        let (send, unknown): (Vec<_>, Vec<_>) = (spots.iter())
            .filter_map(|&h| Some((h, self.location(h)?)))
            .partition(|&(_, id)| knows(id));
        (send, unknown.into_iter().map(|(_, id)| id).collect())
    }
}

/// What the server already has from us this connection.
#[derive(Default)]
struct Ledger {
    /// Spots the server has from us this connection.
    sent: BTreeSet<u64>,
    goal: bool,
    /// The server has sent our items this connection. Until then its list
    /// reads empty.
    items: bool,
}

/// One look at the game, without the server: what to send, and whether the
/// goal is new.
#[derive(Debug, Default, PartialEq)]
struct Look {
    send: Vec<u64>,
    goal: bool,
}

impl Ledger {
    /// After a connect: the server may have lost what it had.
    fn reset(&mut self) {
        *self = Self::default();
    }

    /// What to send. Both reads come before anything is marked, so a
    /// failed read loses nothing.
    fn look(&mut self, game: &mut impl Game) -> Result<Look> {
        let checked = game.checked()?;
        let goal = !self.goal && game.goal()?;
        let send: Vec<u64> = checked.difference(&self.sent).copied().collect();
        self.sent.extend(&send);
        self.goal |= goal;
        Ok(Look { send, goal })
    }
}

/// What outlives a connection: the game goes on while the room is away.
#[derive(Default)]
struct Kept {
    /// The save's new count of items given, when writing it failed after a
    /// give: tried again before anything else is given.
    uncounted: Option<usize>,
    notices: Notices,
    deaths: Deaths,
    troubles: Troubles,
    /// The room's deaths, each with its time, not yet told from our own.
    heard: Vec<(SystemTime, Death)>,
    /// When we sent Link's last death, to know it when it comes back.
    sent: Option<SystemTime>,
}

/// Give Link the next received item, if he's in play and one is left:
/// its index and what he got. `received` is the server's full list of item ids
/// for this slot, `uncounted` is [`Kept::uncounted`]. Apart from
/// [`Ledger::look`], so a give that fails never holds up a send.
fn give_next(
    game: &mut impl Game,
    book: &Book,
    received: &[i64],
    uncounted: &mut Option<usize>,
) -> Result<Option<(usize, ItemName)>> {
    // Forgotten when the save can't be read or reads otherwise: the game
    // may have gone back to a save without the item.
    if let Some(count) = uncounted.take()
        && game.given()? + 1 == count
    {
        (game.count(count)).inspect_err(|_| *uncounted = Some(count))?;
    }
    if !game.ready()? {
        return Ok(None);
    }
    let given = game.given()?;
    let Some(&id) = received.get(given) else {
        ensure!(
            given <= received.len(),
            "the save has {given} items given, but the server sent {}: is it another room's save?",
            received.len()
        );
        return Ok(None);
    };
    let item = (book.actors.get(&id)).with_context(|| format!("no item of ours has AP id {id}"))?;
    // A give that reached Link counts, even when what came after it
    // failed: else every pass gives it again.
    let got = game.give(item);
    let landed = got.as_ref().map_or_else(|e| e.is::<Landed>(), |_| true);
    if landed && game.count(given + 1).is_err() {
        *uncounted = Some(given + 1);
    }
    Ok(Some((given, got?)))
}

/// Give the next item owed, if any, and show the notice due. True when an
/// item was given. `whose` says who sent an index: the note to say as it's
/// given, and their slot. `received` is `None` until the server's items are
/// in: nothing is given then, so a save with items given isn't held against
/// an empty list.
///
/// One give a pass, so the room is answered between gives: the server
/// drops a client that leaves its keepalive unanswered for 20 s, and a
/// burst over a bridge takes longer than that.
fn give_one(
    game: &mut impl Game,
    book: &Book,
    received: Option<&[i64]>,
    kept: &mut Kept,
    whose: impl FnOnce(usize) -> Option<(Note, u32)>,
    note: &mut impl FnMut(Note),
) -> bool {
    let gave = match received {
        Some(received) => give_next(game, book, received, &mut kept.uncounted),
        None => Ok(None),
    };
    let gave = kept.troubles.take(Source::Give, gave, note).flatten();
    if let Some((index, got)) = &gave
        && let Some((from, slot)) = whose(*index)
    {
        note(from);
        kept.notices.got(got, slot);
    }
    // Even after a give that failed: what Link has already got still shows.
    let shown = (kept.notices).look(game, Instant::now(), gave.is_some());
    kept.troubles.take(Source::Notice, shown, note);
    gave.is_some()
}

/// Whether a death the room tells of is the one we `sent`, come back: our
/// alias, at our time. The room keeps the time to the second.
fn own_death(source: &str, at: SystemTime, me: &str, sent: Option<SystemTime>) -> bool {
    let near = |sent| {
        let apart = at.duration_since(sent).unwrap_or_else(|e| e.duration());
        apart <= Duration::from_secs(1)
    };
    source == me && sent.is_some_and(near)
}

/// Where and as whom to connect.
#[derive(Clone)]
pub struct Room {
    /// `host[:port]` or a `ws://`/`wss://` url.
    pub server: String,
    pub slot: String,
    pub password: Option<String>,
}

/// As derived, but for the password.
impl fmt::Debug for Room {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("Room")
            .field("server", &self.server)
            .field("slot", &self.slot)
            .field("password", &self.password.as_ref().map(|_| "***"))
            .finish()
    }
}

impl Room {
    /// The server to dial: [`Room::server`] without the spaces a paste
    /// brings, which would make it a bad url that reads as a lost
    /// connection.
    fn address(&self) -> &str {
        self.server.trim()
    }
}

/// How often the core looks at the game.
const LOOK: Duration = Duration::from_millis(500);
/// How often it lets the connection answer.
const POLL: Duration = Duration::from_millis(50);
/// The waits before each reconnect, the last repeating.
const BACKOFF: [u64; 4] = [2, 5, 10, 30];

/// The reconnects tried since the room last answered.
#[derive(Default)]
struct Tries(usize);

impl Tries {
    /// The wait before the next one, after a session that `connected` or not.
    fn wait(&mut self, connected: bool) -> Duration {
        if connected {
            self.0 = 0;
        }
        let secs = BACKOFF[self.0.min(BACKOFF.len() - 1)];
        self.0 += 1;
        Duration::from_secs(secs)
    }
}

/// Run the client until `stop` sends or closes. Never returns early on a
/// lost connection: it reconnects. A refusal ends it.
pub fn run(
    room: &Room,
    book: &Book,
    game: &mut impl Game,
    stop: &Receiver<()>,
    note: &mut impl FnMut(Note),
) {
    // The app's reqwest brings rustls' ring backend and this crate its
    // aws-lc one. With both, rustls can't pick and panics on connect.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut tries = Tries::default();
    let mut kept = Kept::default();
    loop {
        note(Note::Connecting);
        match session(room, book, game, &mut kept, stop, note) {
            End::Stopped => return,
            End::Refused(why) => return note(Note::Refused(why)),
            End::Lost(why, connected) => {
                let wait = tries.wait(connected);
                note(Note::Lost(why, wait));
                if waited_out(stop, wait) {
                    return;
                }
            }
        }
    }
}

enum End {
    Stopped,
    Refused(String),
    /// Why, and whether it had connected.
    Lost(String, bool),
}

/// Sleep `wait`, or less if `stop` sends: true then.
fn waited_out(stop: &Receiver<()>, wait: Duration) -> bool {
    !matches!(
        stop.recv_timeout(wait),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
    )
}

/// One connection, from connecting to its end.
fn session(
    room: &Room,
    book: &Book,
    game: &mut impl Game,
    kept: &mut Kept,
    stop: &Receiver<()>,
    note: &mut impl FnMut(Note),
) -> End {
    // Other worlds' finds alone would be `starting_inventory: false`, but
    // archipelago_rs 3.0.1 then sends no items flag at all, and the server
    // sends nothing. So take the start inventory too, and skip it: the mod
    // already gives it.
    let mut options = ConnectionOptions::new().receive_items(ItemHandling::OtherWorlds {
        own_world: false,
        starting_inventory: true,
    });
    if let Some(p) = &room.password {
        options = options.password(p.clone());
    }
    if book.death_link {
        options = options.tags([ap::tags::DEATH_LINK]);
    }
    let mut conn: ap::Connection =
        ap::Connection::new(room.address(), room.slot.clone(), Some(GAME), options);
    let mut ledger = Ledger::default();
    let mut printed = Vec::new();
    let mut connected = false;
    let mut watch = Watch::default();
    let mut next_look = Instant::now();
    // An item may still be owed: give it on the next pass, unslept.
    let mut owed = false;
    loop {
        if !matches!(stop.try_recv(), Err(TryRecvError::Empty)) {
            return End::Stopped;
        }
        for event in conn.update() {
            match event {
                ap::Event::Connected => {
                    if let ConnectionState::Connected(client) = conn.state()
                        && let Err(e) = super::check_room(client.slot_data())
                    {
                        return End::Refused(e.to_string());
                    }
                    connected = true;
                    ledger.reset();
                    note(Note::Connected);
                    if let ConnectionState::Connected(client) = conn.state_mut() {
                        watch.connected(client, book, note);
                    }
                }
                ap::Event::Updated(fields) => {
                    for field in fields {
                        if let ap::UpdatedField::CheckedLocations(locations) = field {
                            let ids = locations.iter().map(|l| l.id()).collect();
                            Watch::checked(book, ids, note);
                        }
                    }
                }
                ap::Event::KeyChanged { key, new_value, .. } => {
                    if let ConnectionState::Connected(client) = conn.state() {
                        watch.changed(client, book, &key, &new_value, note);
                    }
                }
                ap::Event::Error(e) if !conn.is_disconnected() => {
                    note(Note::Trouble(e.to_string()))
                }
                // Something for Link: look now rather than at the next tick.
                ap::Event::ReceivedItems(_) => {
                    ledger.items = true;
                    next_look = Instant::now();
                }
                ap::Event::Print(ap::Print::ItemSend { item, .. }) => printed.push(item),
                ap::Event::DeathLink {
                    source,
                    cause,
                    time,
                    ..
                } if book.death_link => {
                    kept.heard.push((time, Death { source, cause }));
                    next_look = Instant::now();
                }
                _ => {}
            }
        }
        if let ConnectionState::Connected(client) = conn.state() {
            watch.poll(client, book, note);
        }
        if let ConnectionState::Connected(client) = conn.state_mut()
            && let Some(names) = ours(client, &mut printed)
        {
            note(Note::Confirmed(names));
        }
        match conn.state_mut() {
            ConnectionState::Disconnected(e) => {
                return match e {
                    ap::Error::ConnectionRefused(_) => End::Refused(e.to_string()),
                    _ => End::Lost(e.to_string(), connected),
                };
            }
            ConnectionState::Connected(client) if owed || Instant::now() >= next_look => {
                next_look = Instant::now() + LOOK;
                owed = tick(client, book, game, &mut ledger, kept, note);
                if book.death_link {
                    // The room's own bounce comes back to us too.
                    let me = client.this_player().alias().to_string();
                    (kept.heard.drain(..))
                        .filter(|(at, d)| !own_death(&d.source, *at, &me, kept.sent))
                        .for_each(|(_, d)| kept.deaths.hold(d));
                    // A game that can't be read has said so already.
                    if kept.troubles.reachable() {
                        death_link(client, game, kept, &me, note);
                    }
                }
            }
            _ => owed = false,
        }
        if !owed {
            thread::sleep(POLL);
        }
    }
}

/// One look, what it sends, the next give and the notice due. True when it
/// gave one, so another may be owed.
fn tick(
    client: &mut ap::Client,
    book: &Book,
    game: &mut impl Game,
    ledger: &mut Ledger,
    kept: &mut Kept,
    note: &mut impl FnMut(Note),
) -> bool {
    let Some(look) = kept.troubles.take(Source::Game, ledger.look(game), note) else {
        return false;
    };
    let (send, unknown) = book.sendable(&look.send, |id| client.this_game().has_location(id));
    if !unknown.is_empty() {
        // Left in the ledger, so said once and never tried again.
        note(Note::Trouble(format!(
            "the room doesn't know locations {unknown:?}: is it another seed's room? Not sent"
        )));
    }
    if !send.is_empty() {
        let names = send
            .iter()
            .map(|&(_, id)| location_name(client, id))
            .collect();
        // Ones the client knows are marked go again: the server may have lost
        // them while we were away.
        let sent = client.mark_checked(send.iter().map(|&(_, id)| id));
        match kept
            .troubles
            .take(Source::Send, sent.map_err(Into::into), note)
        {
            Some(()) => note(Note::Sent(names)),
            None => send.iter().for_each(|(h, _)| {
                ledger.sent.remove(h);
            }),
        }
    }
    if look.goal {
        let set = client.set_status(ClientStatus::Goal);
        match kept
            .troubles
            .take(Source::Goal, set.map_err(Into::into), note)
        {
            Some(()) => note(Note::Goal),
            None => ledger.goal = false,
        }
    }
    let received: Option<Vec<i64>> =
        (ledger.items).then(|| found(client).map(|r| r.item().id()).collect());
    let whose = |index| {
        let r = found(client).nth(index)?;
        let note = Note::Received {
            item: r.item().name().to_string(),
            from: r.sender().name().to_string(),
        };
        Some((note, r.sender().slot()))
    };
    give_one(game, book, received.as_deref(), kept, whose, note)
}

/// Send Link's death to the room, or kill him for one of the room's.
fn death_link(
    client: &mut ap::Client,
    game: &mut impl Game,
    kept: &mut Kept,
    me: &str,
    note: &mut impl FnMut(Note),
) {
    let look = kept.deaths.look(game);
    let said = match kept.troubles.take(Source::Death, look, note).flatten() {
        Some(Done::Died) => {
            let now = SystemTime::now();
            let options = ap::DeathLinkOptions::new()
                .cause(format!("{me} died."))
                .time(now);
            kept.sent = Some(now);
            let sent = client.death_link(options).map_err(Into::into);
            (kept.troubles)
                .take(Source::DeathSent, sent, note)
                .map(|()| Note::Died)
        }
        Some(Done::Killed(d)) => Some(Note::Killed {
            from: d.source,
            cause: d.cause,
        }),
        None => None,
    };
    said.into_iter().for_each(note);
}

/// The locations of ours among `printed`'s item sends, which it empties.
fn ours(client: &ap::Client, printed: &mut Vec<ap::LocatedItem>) -> Option<Vec<String>> {
    let me = client.this_player().slot();
    let names: Vec<String> = (printed.drain(..))
        .filter(|i| i.sender().slot() == me)
        .map(|i| i.location().name().to_string())
        .collect();
    (!names.is_empty()).then_some(names)
}

/// AP's location for an item in the start inventory.
const START: i64 = -2;

/// What other worlds found for Link, in the server's order.
fn found(client: &ap::Client) -> impl Iterator<Item = &ap::ReceivedItem> {
    (client.received_items().iter()).filter(|r| r.location().id() != START)
}

fn location_name(client: &ap::Client, id: i64) -> String {
    (client.this_game().location(id)).map_or_else(|| id.to_string(), |l| l.name().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::Fake;

    fn book() -> Book {
        Book {
            locations: [(10, 100), (20, 200)].into(),
            spots: [(100, 10), (200, 20)].into(),
            actors: [(1, "Item_FakeBow"), (2, "Item_FakeHook")]
                .map(|(id, item)| (id, ItemName::of(item)))
                .into(),
            death_link: false,
        }
    }

    #[test]
    fn a_location_maps_back_to_its_check() {
        assert_eq!(book().spot(200), Some(20));
        assert_eq!(book().spot(300), None);
    }

    #[test]
    fn a_check_is_sent_once_per_connection() {
        let (mut game, mut ledger) = (Fake::default(), Ledger::default());
        game.checked = [10].into();
        assert_eq!(ledger.look(&mut game).unwrap().send, [10]);
        game.checked.insert(20);
        assert_eq!(ledger.look(&mut game).unwrap().send, [20]);
        assert!(ledger.look(&mut game).unwrap().send.is_empty());
        ledger.reset();
        assert_eq!(ledger.look(&mut game).unwrap().send, [10, 20]);
    }

    #[test]
    fn a_spot_ap_didnt_place_has_no_location() {
        let (send, unknown) = book().sendable(&[10, 30, 20], |_| true);
        assert_eq!(send, [(10, 100), (20, 200)]);
        assert!(unknown.is_empty());
    }

    /// The server checks every id of a send, and refuses the lot for one
    /// it doesn't know: that one goes nowhere, the rest go.
    #[test]
    fn a_location_the_server_doesnt_know_is_kept_out_of_the_send() {
        let (send, unknown) = book().sendable(&[10, 20], |id| id == 100);
        assert_eq!((send, unknown), (vec![(10, 100)], vec![200]));
    }

    #[test]
    fn items_are_given_once_each_in_order_and_only_in_play() {
        let (mut game, book) = (Fake::default(), book());
        let received = [2, 1, 2];
        game.busy = true;
        assert_eq!(
            give_next(&mut game, &book, &received, &mut None).unwrap(),
            None
        );
        game.busy = false;
        for _ in 0..5 {
            give_next(&mut game, &book, &received, &mut None).unwrap();
        }
        assert_eq!(
            game.given,
            ["Item_FakeHook", "Item_FakeBow", "Item_FakeHook"]
        );
    }

    /// A pass of [`give_one`], every item from slot 0, and what it noted.
    fn pass(game: &mut Fake, kept: &mut Kept, received: Option<&[i64]>) -> (bool, Vec<Note>) {
        let mut notes = vec![];
        let whose = |_| Some((Note::Connected, 0));
        let gave = give_one(game, &book(), received, kept, whose, &mut |n| notes.push(n));
        (gave, notes)
    }

    #[test]
    fn a_pass_gives_one_item_so_the_room_is_answered_between() {
        let (mut game, mut kept) = (Fake::default(), Kept::default());
        let gave: Vec<_> = (0..4)
            .map(|_| {
                (
                    pass(&mut game, &mut kept, Some(&[2, 1, 2])).0,
                    game.given.len(),
                )
            })
            .collect();
        assert_eq!(gave, [(true, 1), (true, 2), (true, 3), (false, 3)]);
    }

    #[test]
    fn a_burst_shows_its_first_notice_before_the_rest_are_given() {
        let (mut game, mut kept) = (Fake::default(), Kept::default());
        pass(&mut game, &mut kept, Some(&[2, 1, 2]));
        assert_eq!(game.notices.len(), 1);
        pass(&mut game, &mut kept, Some(&[2, 1, 2]));
        assert_eq!(game.notices.len(), 1, "paced after");
    }

    /// An item that can't be given holds up only what comes after it.
    #[test]
    fn a_failed_give_still_shows_what_link_got_before_it() {
        let (mut game, mut kept) = (Fake::default(), Kept::default());
        game.fail_notice = true;
        let (gave, notes) = pass(&mut game, &mut kept, Some(&[1, 9]));
        assert!(gave, "a notice that fails isn't a give that fails");
        assert!(matches!(notes[..], [Note::Connected, Note::Trouble(_)]));
        game.fail_notice = false;
        assert!(!pass(&mut game, &mut kept, Some(&[1, 9])).0);
        assert_eq!(game.notices.len(), 1);
    }

    /// The count is a write of its own: when only that fails, the item is
    /// with Link already.
    #[test]
    fn a_give_whose_count_fails_is_never_given_again() {
        let (mut game, mut kept) = (Fake::default(), Kept::default());
        game.fail_count = true;
        for _ in 0..3 {
            pass(&mut game, &mut kept, Some(&[1, 2]));
        }
        assert_eq!(game.given, ["Item_FakeBow"]);
        game.fail_count = false;
        pass(&mut game, &mut kept, Some(&[1, 2]));
        assert_eq!(game.given, ["Item_FakeBow", "Item_FakeHook"]);
        assert_eq!(game.counted, 2);
    }

    /// Back on a save from before the give, Link doesn't have the item.
    #[test]
    fn a_count_that_failed_is_forgotten_on_another_save() {
        let (mut game, mut kept) = (Fake::default(), Kept::default());
        game.counted = 1;
        game.fail_count = true;
        pass(&mut game, &mut kept, Some(&[1, 2]));
        (game.fail_count, game.counted) = (false, 0);
        pass(&mut game, &mut kept, Some(&[1, 2]));
        assert_eq!(game.given, ["Item_FakeHook", "Item_FakeBow"]);
        assert_eq!(game.counted, 1);
    }

    #[test]
    fn a_reconnect_resending_the_list_gives_nothing_twice() {
        let (mut game, book) = (Fake::default(), book());
        give_next(&mut game, &book, &[1], &mut None).unwrap();
        let gave = give_next(&mut game, &book, &[1, 2], &mut None).unwrap();
        assert_eq!(gave, Some((1, ItemName::of("Item_FakeHook"))));
        assert_eq!(game.given.len(), 2);
    }

    #[test]
    fn a_save_ahead_of_the_server_gives_nothing_and_says_so() {
        let (mut game, book) = (Fake::default(), book());
        game.counted = 3;
        let err = give_next(&mut game, &book, &[1], &mut None).unwrap_err();
        assert!(err.to_string().contains("another room"), "{err}");
        assert!(game.given.is_empty());
    }

    /// Right after a connect the server's items may not be in yet: the
    /// save isn't held against an empty list.
    #[test]
    fn nothing_is_compared_before_the_server_sends_its_items() {
        let (mut game, mut kept) = (Fake::default(), Kept::default());
        game.counted = 3;
        assert_eq!(pass(&mut game, &mut kept, None), (false, vec![]));
    }

    /// A give whose wait after it fails still counts, or every pass gives
    /// it again.
    #[test]
    fn a_give_that_lands_then_fails_is_counted() {
        let (mut game, book) = (Fake::default(), book());
        game.fail_landed = true;
        assert!(give_next(&mut game, &book, &[1, 2], &mut None).is_err());
        game.fail_landed = false;
        give_next(&mut game, &book, &[1, 2], &mut None).unwrap();
        assert_eq!(game.given, ["Item_FakeBow", "Item_FakeHook"]);
    }

    #[test]
    fn an_unknown_item_stops_the_queue_on_it() {
        let (mut game, book) = (Fake::default(), book());
        assert!(give_next(&mut game, &book, &[9, 1], &mut None).is_err());
        assert!(game.given.is_empty());
    }

    /// A host's `/send` can grant any item the world names, not only the
    /// pool's: Link gets it, so it holds up nothing behind it.
    #[test]
    fn an_item_outside_the_pool_is_given() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let seed = ApSeed::from_zip(zootr_seed::ap_seed::SAMPLE).unwrap();
        let book = Book::new(&romfs, &seed).unwrap();
        // The fixture deals no medallions.
        let medal = zootr_game::known::item::MEDAL_LIGHT;
        let id = Ids::load().unwrap().item_id(medal).unwrap() as i64;
        let mut game = Fake::default();
        give_next(&mut game, &book, &[id], &mut None).unwrap();
        assert_eq!(game.given, [medal]);
    }

    #[test]
    fn the_goal_is_sent_once() {
        let (mut game, mut ledger) = (Fake::default(), Ledger::default());
        assert!(!ledger.look(&mut game).unwrap().goal);
        game.goal = true;
        assert!(ledger.look(&mut game).unwrap().goal);
        assert!(!ledger.look(&mut game).unwrap().goal);
    }

    #[test]
    fn a_pasted_server_s_spaces_are_dropped() {
        let room = Room {
            server: " localhost:38281 \n".into(),
            slot: "FakeSlot".into(),
            password: None,
        };
        assert_eq!(room.address(), "localhost:38281");
    }

    #[test]
    fn reconnects_back_off_then_hold() {
        let mut tries = Tries::default();
        let mut secs = |connected| tries.wait(connected).as_secs();
        let waits: Vec<u64> = (0..5).map(|_| secs(false)).collect();
        assert_eq!(waits, [2, 5, 10, 30, 30]);
        assert_eq!([secs(true), secs(false), secs(false)], [2, 5, 10]);
    }

    #[test]
    fn every_item_the_seed_places_for_us_has_an_actor() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let seed = ApSeed::from_zip(zootr_seed::ap_seed::SAMPLE).unwrap();
        let book = Book::new(&romfs, &seed).unwrap();
        let ours: Vec<i64> = (seed.placements.values())
            .filter_map(|p| match p {
                super::super::Placed::Own(id) => Some(*id as i64),
                super::super::Placed::Foreign(_) => None,
            })
            .collect();
        assert!(!ours.is_empty());
        let missing: Vec<_> = ours
            .iter()
            .filter(|id| !book.actors.contains_key(id))
            .collect();
        assert!(missing.is_empty(), "no actor for {missing:?}");
        assert!(
            seed.placements
                .keys()
                .all(|h| book.locations.contains_key(h))
        );
    }

    /// The core on `game` as `seed`'s slot, against the room at `server`,
    /// for `secs`.
    fn played(server: &str, seed: &ApSeed, mut game: Fake, secs: u64) -> (Fake, Vec<Note>) {
        let romfs = zootr_game::game::dev_dump().expect("the dump");
        let book = Book::new(&romfs, seed).unwrap();
        let room = Room {
            server: server.into(),
            slot: seed.slot.clone(),
            password: None,
        };
        let (send, stop) = std::sync::mpsc::channel();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_secs(secs));
            drop(send);
        });
        let mut notes = vec![];
        run(&room, &book, &mut game, &stop, &mut |n| notes.push(n));
        stopper.join().unwrap();
        (game, notes)
    }

    /// The room's server and the `.apznx` files in `ZOOTR_AP_SEED`
    /// (comma-separated).
    fn room() -> (String, Vec<ApSeed>) {
        let (Ok(server), Ok(paths)) = (
            std::env::var("ZOOTR_AP_SERVER"),
            std::env::var("ZOOTR_AP_SEED"),
        ) else {
            panic!("set ZOOTR_AP_SERVER and ZOOTR_AP_SEED");
        };
        let seeds = (paths.split(','))
            .map(|p| ApSeed::read(std::path::Path::new(p)).unwrap())
            .collect();
        (server, seeds)
    }

    /// The notes say it connected, sent, reached the goal, and never had
    /// trouble.
    fn went_well(notes: &[Note]) {
        let said = |f: fn(&Note) -> bool| notes.iter().any(f);
        assert!(said(|n| matches!(n, Note::Connected)), "{notes:?}");
        assert!(
            said(|n| matches!(n, Note::Sent(s) if !s.is_empty())),
            "{notes:?}"
        );
        assert!(said(|n| matches!(n, Note::Goal)), "{notes:?}");
        assert!(!said(|n| matches!(n, Note::Trouble(_))), "{notes:?}");
    }

    /// Against a real room: `ZOOTR_AP_SERVER` hosting the `.apznx` at
    /// `ZOOTR_AP_SEED`, whose other slot is ChecksFinder's `Finder`. The core
    /// sends checks and the goal, and gives what Finder's checks find for us.
    #[test]
    #[ignore = "needs a running Archipelago room"]
    fn a_room_takes_checks_and_the_goal_and_sends_items() {
        let (server, seeds) = room();
        let seed = &seeds[0];
        let finder_server = server.clone();
        let finder = thread::spawn(move || {
            let mut conn: ap::Connection = ap::Connection::new(
                finder_server,
                "Finder",
                Some("ChecksFinder"),
                ConnectionOptions::new(),
            );
            let until = Instant::now() + Duration::from_secs(8);
            let mut done = false;
            while Instant::now() < until {
                conn.update();
                if let ConnectionState::Connected(c) = conn.state_mut()
                    && !done
                {
                    let all: Vec<_> = c.unchecked_locations().collect();
                    c.mark_checked(all).unwrap();
                    done = true;
                }
                thread::sleep(POLL);
            }
            assert!(done, "Finder never connected");
        });
        let game = Fake {
            checked: seed.placements.keys().take(3).copied().collect(),
            goal: true,
            ..Fake::default()
        };
        let (game, notes) = played(&server, seed, game, 10);
        finder.join().unwrap();
        went_well(&notes);
        assert!(
            notes
                .iter()
                .any(|n| matches!(n, Note::Sent(s) if s.len() == 3)),
            "{notes:?}"
        );
        assert!(!game.given.is_empty(), "nothing given: {notes:?}");
    }

    /// M4 without the games: two of our slots in one room
    /// (`ZOOTR_AP_SEED=a.apznx,b.apznx`), each on a fake game that has
    /// made every check. Each gets the items the other's checks hold for it,
    /// once each, and both reach the goal.
    #[test]
    #[ignore = "needs a running Archipelago room"]
    fn two_of_ours_trade_items_both_ways() {
        let (server, seeds) = room();
        assert_eq!(seeds.len(), 2, "two .apznx in ZOOTR_AP_SEED");
        let runs: Vec<_> = (seeds.iter().cloned())
            .map(|seed| {
                let server = server.clone();
                thread::spawn(move || {
                    let game = Fake {
                        checked: seed.placements.keys().copied().collect(),
                        goal: true,
                        ..Fake::default()
                    };
                    played(&server, &seed, game, 15)
                })
            })
            .collect();
        let romfs = zootr_game::game::dev_dump().expect("the dump");
        for ((seed, other), run) in seeds.iter().zip(seeds.iter().rev()).zip(runs) {
            let (mut game, notes) = run.join().unwrap();
            went_well(&notes);
            let book = Book::new(&romfs, seed).unwrap();
            let mut held: Vec<_> = (other.placements.values())
                .filter_map(|p| match p {
                    super::super::Placed::Foreign(f) => f.id,
                    super::super::Placed::Own(_) => None,
                })
                .map(|id| book.actors[&(id as i64)])
                .collect();
            assert!(!held.is_empty(), "{} holds nothing for it", other.slot);
            held.sort();
            game.given.sort();
            assert_eq!(game.given, held, "what {} holds for it", other.slot);
        }
    }

    #[test]
    fn only_the_death_we_sent_comes_back_as_our_own() {
        let sent = SystemTime::now();
        let own = |source, at| own_death(source, at, "FakeSlot", Some(sent));
        // The room keeps the time to the second.
        assert!(own("FakeSlot", sent + Duration::from_millis(500)));
        assert!(own("FakeSlot", sent - Duration::from_millis(500)));
        let later = sent + Duration::from_secs(3);
        assert!(!own("FakeSlot", later), "a namesake's");
        assert!(!own("Fake2", sent));
        assert!(!own_death("FakeSlot", sent, "FakeSlot", None));
    }

    #[test]
    fn a_room_printed_for_debugging_hides_its_password() {
        let room = Room {
            server: "localhost".into(),
            slot: "FakeSlot".into(),
            password: Some("FakeSecret".into()),
        };
        let shown = format!("{room:?}");
        assert!(!shown.contains("FakeSecret"), "{shown}");
    }
}
