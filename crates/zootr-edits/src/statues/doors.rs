//! Doors whose scene brings the room's enemy in, soul or not: Fire's two
//! Flare Dancers came alive beside their statues (live, 2026-12-27). Without
//! the soul each door opens as a plain one that shuts behind Link does.

use anyhow::{Context, Result};
use ounce_formats::{EventKind, Flowchart};

use super::waits;
use crate::flows::{self, Rewrites};
use crate::gamedata::got_flag;
use crate::known::ours::name;
use crate::known::{EntryName, entry, flow};
use crate::settings::NewGame;

/// Each way to open one, and the plain door's event it does without them.
const WAYS: [(&EntryName, &EntryName); 3] = [
    (
        entry::LOCKED_MOVE_TO_PLUS_Z_FOCUS_FLARE_DANCER,
        entry::LOCKED_MOVE_TO_PLUS_Z,
    ),
    // For a key.
    (
        entry::LOCKED_MOVE_TO_PLUS_Z_FOCUS_FLARE_DANCER_02,
        entry::UNLOCK_MOVE_TO_THEN_LOCKED,
    ),
    (
        entry::LOCKED_MOVE_TO_PLUS_Z_FOCUS_FLARE_DANCER_02_B,
        entry::LOCKED_MOVE_TO_PLUS_Z,
    ),
];

/// The one call `way` makes to open its door.
fn opening(f: &Flowchart, way: &EntryName) -> Result<u16> {
    let opens = |e: &u16| {
        matches!(&f.events[*e as usize].kind, EventKind::SubFlow { flowchart, .. }
            if flowchart == flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE.get())
    };
    let calls = flows::reachable(f, way)?.into_iter().filter(opens);
    flows::single(calls, format!("{way}'s door"))
}

/// Have each door ask for their soul before it calls them.
pub fn plain(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    let soul = name::SOUL_FLARE_DANCER;
    if !waits(new_game, soul) {
        return Ok(());
    }
    rewrites.edit(flow::FIRE_TEMPLE_GIMMICK, |f| {
        for (way, opens) in WAYS {
            let call = opening(f, way)?;
            let without = f.copy(call, None);
            let EventKind::SubFlow { entry_point, .. } = &mut f.events[without as usize].kind
            else {
                unreachable!("a copy of a call")
            };
            *entry_point = opens.get().to_owned();
            let scene = f.start(way)?;
            let ask = flows::ask_bool(f, &got_flag(soul), scene, without)
                .with_context(|| way.to_string())?;
            f.set_start(way, Some(ask))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use ounce_formats::Value;

    use super::*;
    use crate::flows::{held, params_of};
    use crate::game::dev_dump;
    use crate::settings::Words;

    /// Without the soul each does nothing but open its door, told where as
    /// the scene is. With it the scene is the game's own.
    #[test]
    fn a_soulless_door_only_opens() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of(zootr_ids::foes::SETTINGS),
            ..Default::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        plain(&mut rewrites, &new_game).unwrap();
        let fire = flow::FIRE_TEMPLE_GIMMICK;
        let was = flows::load(&romfs, fire).unwrap().unwrap();
        let now = rewrites.flow(fire.get()).unwrap();
        let doors = flows::load(&romfs, flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE);
        let doors = doors.unwrap().unwrap();
        for (way, opens) in WAYS {
            let ask = now.start(way).unwrap();
            let scene = now.case(ask, EventKind::YES).unwrap();
            assert_eq!(scene, was.start(way).unwrap(), "{way}");
            let without = now.case(ask, EventKind::NO).unwrap();
            assert_eq!(now.next(without), None, "{way}");
            let EventKind::SubFlow { entry_point, .. } = &now.events[without as usize].kind else {
                panic!("{way} opens nothing");
            };
            assert_eq!(entry_point, opens.get());
            // Whatever the plain event asks its caller for, the call says.
            let told = params_of(&now.events[without as usize].kind).unwrap();
            let mut asked = 0;
            for e in doors.calls_from(Some(doors.start(opens).unwrap())) {
                for (_, value) in params_of(&doors.events[e as usize].kind).unwrap() {
                    if let Value::Argument(name) = value {
                        assert!(held(told, name).is_some(), "{way} doesn't say {name}");
                        asked += 1;
                    }
                }
            }
            assert!(asked > 0, "{way}");
        }
    }
}
