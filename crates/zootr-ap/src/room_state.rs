//! What the room knows that Link's game doesn't: checks done there (another
//! player's `!collect`, our own `!release`), which change no flag in the
//! game, and the room's hints at our checks and at our items elsewhere.

use archipelago_rs as ap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::client::{Book, Note};
use zootr_seed::tracker::RoomHint;

/// A room hint at one of our items in another player's world.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Elsewhere {
    /// As our game names it.
    pub item: String,
    /// The finding player's alias.
    pub player: String,
    /// As the finding player's game names it.
    pub location: String,
    pub found: bool,
}

/// The room's hints that matter to us: at our checks, and at our items
/// in other worlds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomHints {
    pub ours: Vec<RoomHint>,
    pub elsewhere: Vec<Elsewhere>,
}

/// One entry of the room's `_read_hints_` list, the fields we read.
#[derive(Deserialize)]
struct Raw {
    receiving_player: u32,
    finding_player: u32,
    location: i64,
    item: i64,
    #[serde(default)]
    found: bool,
    #[serde(default)]
    status: u32,
}

/// A hint's status once its item is found.
const FOUND: u32 = 40;

/// The entries of the room's hint `list`, and why the first one that
/// won't read doesn't. A slot nobody hinted at has no list, `Null`.
fn entries(list: &Value) -> (Vec<Raw>, Option<serde_json::Error>) {
    if list.is_null() {
        return (Vec::new(), None);
    }
    let Some(list) = list.as_array() else {
        return (Vec::new(), Vec::<Raw>::deserialize(list).err());
    };
    let (mut read, mut why) = (Vec::new(), None);
    for entry in list {
        match Raw::deserialize(entry) {
            Ok(hint) => read.push(hint),
            Err(e) => why = why.or(Some(e)),
        }
    }
    (read, why)
}

/// The hints in `raw` that matter to slot `me`. Ours: found by `me`, not
/// found yet, at a location `spot` knows. Elsewhere: our items another slot
/// finds, found or not. `name` gives a hint's item and its receiver,
/// `place` its finder and location.
fn room_hints(
    raw: &[Raw],
    me: u32,
    spot: impl Fn(i64) -> Option<u64>,
    name: impl Fn(u32, i64) -> (String, String),
    place: impl Fn(u32, i64) -> (String, String),
) -> RoomHints {
    let found = |h: &Raw| h.found || h.status == FOUND;
    let elsewhere = (raw.iter())
        .filter(|h| h.receiving_player == me && h.finding_player != me)
        .map(|h| {
            let (player, location) = place(h.finding_player, h.location);
            Elsewhere {
                item: name(me, h.item).0,
                player,
                location,
                found: found(h),
            }
        })
        .collect();
    let ours = (raw.iter())
        .filter(|h| h.finding_player == me && !found(h))
        .filter_map(|h| {
            let hash = spot(h.location)?;
            let (item, player) = name(h.receiving_player, h.item);
            let player = if h.receiving_player == me {
                "you".to_owned()
            } else {
                player
            };
            Some(RoomHint { hash, item, player })
        })
        .collect();
    RoomHints { ours, elsewhere }
}

/// Asked until it gives the room's hint list, or why it won't come.
type First = Box<dyn FnMut() -> Option<Result<Value, ap::Error>>>;

/// The room's checks and hints for one connection.
#[derive(Default)]
pub(super) struct Watch {
    /// The room's hint list key for our slot.
    key: String,
    /// The list's first value, or why it won't come, until either does.
    first: Option<First>,
}

impl Watch {
    /// Just connected: say every check the room has, and start on its
    /// hints.
    pub(super) fn connected(
        &mut self,
        client: &mut ap::Client,
        book: &Book,
        note: &mut impl FnMut(Note),
    ) {
        let checked: Vec<_> = client.checked_locations().map(|l| l.id()).collect();
        Self::checked(book, checked, note);
        let me = client.this_player();
        self.key = format!("_read_hints_{}_{}", me.team(), me.slot());
        // A watch only says the changes: the list so far is a get.
        if let Err(e) = client.watch([self.key.clone()]) {
            note(Note::Trouble(format!(
                "new hints of the room's won't show: {e}"
            )));
        }
        let reply = client.get([self.key.clone()]);
        let key = self.key.clone();
        self.first = Some(Box::new(move || {
            let keys = reply.try_recv().ok()?;
            Some(keys.map(|mut keys| keys.remove(&key).unwrap_or(Value::Null)))
        }));
    }

    /// The room marked these locations checked.
    pub(super) fn checked(book: &Book, ids: Vec<i64>, note: &mut impl FnMut(Note)) {
        let hashes: Vec<u64> = ids.into_iter().filter_map(|id| book.spot(id)).collect();
        if !hashes.is_empty() {
            note(Note::RoomChecked(hashes));
        }
    }

    /// A key changed: when it's our hint list, say the hints. A first
    /// value still to come is older, so it's let go.
    pub(super) fn changed(
        &mut self,
        client: &ap::Client,
        book: &Book,
        key: &str,
        value: &Value,
        note: &mut impl FnMut(Note),
    ) {
        if !self.key.is_empty() && key == self.key {
            self.first = None;
            Self::hints(client, book, value, note);
        }
    }

    /// Say the hint list once its first value comes.
    pub(super) fn poll(&mut self, client: &ap::Client, book: &Book, note: &mut impl FnMut(Note)) {
        let Some(value) = self.first.as_mut().and_then(|f| f()) else {
            return;
        };
        self.first = None;
        match value {
            Ok(value) => Self::hints(client, book, &value, note),
            Err(e) => note(Note::Trouble(format!(
                "the room's hints so far didn't come: {e}"
            ))),
        }
    }

    fn hints(client: &ap::Client, book: &Book, list: &Value, note: &mut impl FnMut(Note)) {
        let me = client.this_player();
        let name = |player: u32, item: i64| {
            let to = client.teammate(player);
            let item = (to.and_then(|p| client.game(p.game())))
                .and_then(|g| g.item(item))
                .map_or_else(|| format!("item {item}"), |i| i.name().to_string());
            let player = to.map_or_else(|| format!("player {player}"), |p| p.alias().to_owned());
            (item, player)
        };
        let place = |player: u32, location: i64| {
            let from = client.teammate(player);
            let location = (from.and_then(|p| client.game(p.game())))
                .and_then(|g| g.location(location))
                .map_or_else(|| format!("location {location}"), |l| l.name().to_string());
            let player = from.map_or_else(|| format!("player {player}"), |p| p.alias().to_owned());
            (player, location)
        };
        let (raw, unread) = entries(list);
        if let Some(why) = unread {
            note(Note::Trouble(format!(
                "a hint of the room's won't read: {why}"
            )));
        }
        let hints = room_hints(&raw, me.slot(), |id| book.spot(id), name, place);
        note(Note::RoomHints(hints));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn hint(finder: u32, receiver: u32, location: i64, found: bool) -> Value {
        json!({
            "receiving_player": receiver, "finding_player": finder,
            "location": location, "item": 7, "found": found,
            "entrance": "", "item_flags": 1, "status": if found { 40 } else { 0 },
        })
    }

    #[test]
    fn only_our_unfound_hints_at_known_checks() {
        let list = json!([
            hint(1, 2, 100, false), // for Zelda, at our check
            hint(1, 1, 101, false), // our own item, at our check
            hint(1, 2, 102, true),  // found already
            hint(2, 1, 100, false), // in Zelda's world
            hint(1, 2, 999, false), // a location we don't know
        ]);
        let spot = |id: i64| (id < 200).then(|| id as u64 * 10);
        let name = |p: u32, i: i64| (format!("item {i}"), format!("p{p}"));
        let place = |p: u32, l: i64| (format!("p{p}"), format!("pot {l}"));
        let hints = room_hints(&entries(&list).0, 1, spot, name, place).ours;
        let got: Vec<_> = (hints.iter())
            .map(|h| (h.hash, h.player.as_str(), h.item.as_str()))
            .collect();
        assert_eq!(got, [(1000, "p2", "item 7"), (1010, "you", "item 7")]);
    }

    #[test]
    fn elsewhere_keeps_our_items_another_slot_finds() {
        let list = json!([
            hint(2, 1, 100, false), // ours, in Zelda's world
            hint(3, 1, 101, true),  // ours, found in Saria's
            hint(1, 1, 102, false), // ours, at our check
            hint(1, 2, 103, false), // Zelda's, at our check
            hint(2, 3, 104, false), // neither finds nor gets ours
        ]);
        let spot = |id: i64| Some(id as u64);
        let name = |p: u32, i: i64| (format!("item {i} of p{p}"), format!("p{p}"));
        let place = |p: u32, l: i64| (format!("p{p}"), format!("pot {l} of p{p}"));
        let hints = room_hints(&entries(&list).0, 1, spot, name, place);
        let item = "item 7 of p1".to_string();
        let elsewhere = |player: &str, location: &str, found| Elsewhere {
            item: item.clone(),
            player: player.into(),
            location: location.into(),
            found,
        };
        assert_eq!(
            hints.elsewhere,
            [
                elsewhere("p2", "pot 100 of p2", false),
                elsewhere("p3", "pot 101 of p3", true),
            ]
        );
        let ours: Vec<_> = hints.ours.iter().map(|h| h.hash).collect();
        assert_eq!(ours, [102, 103], "ours stays as before");
    }

    #[test]
    fn one_hint_that_wont_read_leaves_the_rest() {
        let list = json!([hint(1, 2, 100, false), {"item": 7}, hint(1, 2, 101, false)]);
        let (raw, why) = entries(&list);
        assert_eq!(
            raw.iter().map(|h| h.location).collect::<Vec<_>>(),
            [100, 101]
        );
        assert!(why.is_some());
    }

    /// A slot with no hints yet is no trouble. Anything else but a list is.
    #[test]
    fn a_list_that_isnt_one_reads_as_no_hints() {
        for (list, trouble) in [
            (Value::Null, false),
            (json!([]), false),
            (json!("Fake"), true),
        ] {
            let (raw, why) = entries(&list);
            assert_eq!((raw.len(), why.is_some()), (0, trouble), "{list}");
        }
    }
}
