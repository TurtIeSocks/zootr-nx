//! What a locked door says when Link tries it without its key. Most doors
//! say the line their placement names. A shop's door runs an event of its
//! own, about the hour, which asks for the key first.

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart, Value};
use ounce_romfs::Romfs;

use crate::buildings::{BUILDINGS, Building};
use crate::flows::{self, Bools, Model, Rewrites, set, string};
use crate::gamedata::got_flag;
use crate::known::{Name, actor, field, flow, scene};
use crate::return_start::Models;
use crate::text::{Copies, CopyLine, Says};
use crate::vocab::Item;

/// The doors' message file.
const TEXT: &str = "EventFlowMsg/RestrictedDoor";
/// The line of it each of ours is made from.
const SOURCE: &Name = flow::RESTRICTED_DOOR_COMMON_76;

/// Whose door an event stands at.
enum Doors {
    One(Item),
    /// The child's and the adult's.
    Ages(Item, Item),
}
use Doors::{Ages, One};

/// Each event a door's refusal runs: its flow, its entry point and the keys
/// of its doors.
const REFUSALS: [(&Name, &Name, Doors); 9] = [
    (
        flow::NPC_HYLIA_018_SHOP_CHILD,
        flow::CHECK_RESTRICTED_DOOR,
        One(Item::MarketBazaarKey),
    ),
    (
        flow::NPC_HYLIA_020_SHOP_CHILD,
        flow::CHECK_RESTRICTED_DOOR,
        One(Item::MarketPotionShopKey),
    ),
    (
        flow::NPC_HYLIA_021_SHOP_CHILD,
        flow::CHECK_RESTRICTED_DOOR,
        One(Item::BombchuShopKey),
    ),
    (
        flow::NPC_HYLIA_023_SHOP_CHILD,
        flow::CHECK_RESTRICTED_DOOR,
        One(Item::MaskShopKey),
    ),
    (
        flow::NPC_HYLIA_018_SHOP_ADULT,
        flow::CHECK_RESTRICTED_DOOR,
        One(Item::KakarikoBazaarKey),
    ),
    (
        flow::NPC_HYLIA_020_SHOP_ADULT,
        flow::CHECK_RESTRICTED_DOOR_ADULT,
        One(Item::KakarikoPotionShopKey),
    ),
    (
        flow::GIMMICK_FLOW_GRAVE_YARD,
        flow::CHECK_RESTRICTED_DOOR,
        One(Item::DampesHutKey),
    ),
    (
        flow::MINI_GAME_SEQUENTIAL_CHOICE_TREASURE,
        flow::CHECK_RESTRICTED_DOOR,
        One(Item::TreasureChestGameKey),
    ),
    (
        flow::MINI_GAME_HIT_TARGET,
        flow::CHECK_RESTRICTED_DOOR,
        Ages(
            Item::MarketShootingGalleryKey,
            Item::KakarikoShootingGalleryKey,
        ),
    ),
];

const IS_CHILD: (&Name, &Name) = (actor::PLAYER_EVENT, flow::EVENT_QUERY_PLAYER_IS_CHILD);

/// The line `building`'s doors say locked.
pub(super) fn label(building: &Building) -> String {
    let key = building.actor.trim_start_matches("Item_Rando_Key");
    format!("Rando_Locked_{key}")
}

/// Every building's line.
pub fn captions() -> Copies<'static> {
    let line = |b: &Building| CopyLine {
        label: label(b),
        sources: vec![SOURCE.to_string()],
        says: Says::Text(format!("It's locked. You need {}.", b.called())),
    };
    Copies {
        file: TEXT,
        new: BUILDINGS.iter().map(line).collect(),
    }
}

/// Has each door's own refusal ask for its key before the hour.
pub fn ask(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let talk = Models::of(&flows::timeline(romfs, scene::SY_OCARINA)?)?.plain;
    for (name, entry, doors) in REFUSALS {
        flows::edit(romfs, rewrites, name, |f| refuse(f, entry, &doors, &talk))?;
    }
    Ok(())
}

/// Has `flow`'s `entry` say a door is locked while Link lacks its key.
fn refuse(flow: &mut Flowchart, entry: &Name, doors: &Doors, talk: &Model) -> Result<()> {
    let at = (flow.entry_points.iter())
        .position(|e| e.name == entry.get())
        .with_context(|| format!("no {entry}"))?;
    let hour = (flow.entry_points[at].main).context("a refusal that does nothing")?;
    let start = match *doors {
        One(key) => keyed(flow, key, hour, talk)?,
        Ages(child, adult) => {
            let asks = flows::switch(flow, IS_CHILD).context("no question about Link's age")?;
            let asks = flows::model(flow, IS_CHILD, asks)?;
            let (child, adult) = (
                keyed(flow, child, hour, talk)?,
                keyed(flow, adult, hour, talk)?,
            );
            let (actor, query) = flow.query(&asks.actor, asks.name);
            flow.push(EventKind::Switch {
                actor,
                query,
                params: asks.params,
                cases: vec![(0, child), (1, adult)],
            })
        }
    };
    flow.entry_points[at].main = Some(start);
    Ok(())
}

/// Adds the question whether Link holds the key `item`: `hour` if he does,
/// else its building's line. Returns the question.
fn keyed(flow: &mut Flowchart, item: Item, hour: u16, talk: &Model) -> Result<u16> {
    let building = (BUILDINGS.iter().find(|b| b.item == item)).context("no such key")?;
    let mut params = talk.params.clone();
    let id = format!("{TEXT}:{}", label(building));
    set(&mut params, field::MESSAGE_ID, string(&id))?;
    set(&mut params, field::IS_CLOSE_DIALOG, Value::Bool(vec![true]))?;
    let (actor, action) = flow.action(&talk.actor, talk.name);
    let says = flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params,
    });
    // Link stands before the door as he does for the flow's own lines.
    let door: &str = flow::INIT_TALK_DOOR;
    let stands = |e: &&ounce_formats::Event| matches!(&e.kind, EventKind::SubFlow { entry_point, .. } if entry_point == door);
    let mut stand: Vec<EventKind> = (flow.events.iter().filter(stands))
        .map(|e| e.kind.clone())
        .collect();
    stand.dedup();
    ensure!(!stand.is_empty(), "nothing stands Link at the door");
    let mut stand = stand.swap_remove(0);
    if let EventKind::SubFlow { next, .. } = &mut stand {
        *next = Some(says);
    }
    let refuses = flow.push(stand);
    Bools::load(flow)?.ask(flow, string(&got_flag(building.actor)), hour, refuses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// The line each refusal says without a key, and where it goes with it.
    #[test]
    fn each_refusal_asks_its_own_key_first() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        ask(&romfs, &mut rewrites).unwrap();
        for (name, entry, doors) in REFUSALS {
            let start = |f: &Flowchart| {
                let found = f.entry_points.iter().find(|e| e.name == entry.get());
                found.unwrap().main.unwrap()
            };
            let before = start(&flows::timeline(&romfs, name).unwrap());
            let after = flows::current(&romfs, &rewrites, name).unwrap();
            let cases = |at: u16| match &after.events[at as usize].kind {
                EventKind::Switch { cases, .. } => cases.clone(),
                _ => panic!("{name} #{at} asks nothing"),
            };
            let asks = |at: u16, key: Item| {
                let building = BUILDINGS.iter().find(|b| b.item == key).unwrap();
                let held = format!("{:?}", flows::params_of(&after.events[at as usize].kind));
                assert!(held.contains(&got_flag(building.actor)), "{name}");
                let [(0, yes), (1, no)] = cases(at)[..] else {
                    panic!("{name} has other answers");
                };
                assert_eq!(yes, before, "{name}");
                let EventKind::SubFlow {
                    next: Some(says), ..
                } = after.events[no as usize].kind
                else {
                    panic!("{name} never stands Link at the door");
                };
                let says = format!("{:?}", flows::params_of(&after.events[says as usize].kind));
                assert!(says.contains(&label(building)), "{name}");
            };
            match doors {
                One(key) => asks(start(&after), key),
                Ages(child, adult) => {
                    let ages = cases(start(&after));
                    asks(ages[0].1, child);
                    asks(ages[1].1, adult);
                }
            }
        }
    }
}
