//! The Spirit Temple door between the statue hall and the Lizalfos sun room
//! opens from the hall side whatever the sun switch says. The remake locks
//! both sides of its shutter until the cracked wall is blown and the sun
//! lights the switch, so a Link who came in from the gauntlets block — the
//! way a seed can bring him — stood at a shut door with no bars on it and
//! no Open. The original game bars only the Lizalfos side, and Ship's
//! access has the statue room's way back ask nothing. Ours leaves the hall
//! side of the shutter unlocked, and the sun's own side as it is.

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::graphs::logic;
use crate::known::{ModuleName, Name, field, module};

/// The statue hall's room graph, whose prefab holds the door.
const ROOM: &ModuleName = module::SPIRIT_TEMPLE_LEVEL_ROOM_07_PREFAB_7380;
/// The shutter the room's prefab runs.
const SHUTTER: &Name = field::DUNGEON_SWITCH_SHUTTER_LARGE_WITH_LOCK_SET_5539_LOGIC_MODULE;

pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let rel = logic(ROOM);
    builder.write(&rel, &from_the_hall(&romfs.read(&rel)?)?)?;
    Ok(())
}

/// `room` with the shutter's hall side (`LockPlusZ`) standing unlocked:
/// what fed it from the sun switch's latch goes, and the input holds false.
/// Its `MinusZ` side, the Lizalfos one, keeps reading the latch.
fn from_the_hall(room: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(room)?;
    let shutter = one_of(&f.graph()?, SHUTTER)?;
    f.unlink(shutter, field::LOCK_PLUS_Z.get(), &Value::Bool(false))?;
    f.to_bytes()
}

/// The one node of class `class`.
fn one_of(g: &Graph, class: &Name) -> Result<usize> {
    let mut found = (0..).zip(&g.nodes).filter(|(_, n)| n.name == class);
    let (i, _) = found.next().with_context(|| format!("no {class}"))?;
    ensure!(found.next().is_none(), "two {class}");
    Ok(i)
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::check;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::Name;

    /// What feeds `input` of the shutter node in `g`.
    fn feeds(g: &Graph, input: &Name) -> Vec<(usize, String)> {
        let at = one_of(g, SHUTTER).unwrap();
        let input = g.nodes[at].input(input.get()).unwrap();
        (input.sources.iter())
            .map(|s| (s.node, s.output.clone()))
            .collect()
    }

    /// The hall side starts locked, and the edit leaves it unlinked and
    /// false, the Lizalfos side still reading the sun switch's latch.
    #[test]
    fn the_hall_side_opens_whatever_the_sun_says() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let bytes = romfs.read(&logic(ROOM)).unwrap();
        let vanilla = Graph::parse(&bytes).unwrap();
        assert_eq!(feeds(&vanilla, field::LOCK_PLUS_Z).len(), 1);
        assert_eq!(feeds(&vanilla, field::LOCK_MINUS_Z).len(), 1);

        let edited = from_the_hall(&bytes).unwrap();
        check(&edited).unwrap();
        let g = Graph::parse(&edited).unwrap();
        let at = one_of(&g, SHUTTER).unwrap();
        let hall = g.nodes[at].input(field::LOCK_PLUS_Z.get()).unwrap();
        assert!(hall.sources.is_empty(), "{hall:?}");
        assert_eq!(hall.value, Value::Bool(false));
        assert_eq!(
            feeds(&g, field::LOCK_MINUS_Z),
            feeds(&vanilla, field::LOCK_MINUS_Z)
        );
    }
}
