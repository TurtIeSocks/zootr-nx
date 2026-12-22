//! Kaepora Always Flies. On the trail's summit the owl asks whether Link
//! has Din's Fire (the summit Great Fairy's gift): with it he offers his
//! flight down to Kakariko, without it he only talks of her fountain. The
//! question's "lacks" case goes where its "has" does, so he always offers
//! the flight (#1541).

use anyhow::{Result, bail};
use ounce_formats::Flowchart;
use ounce_romfs::Romfs;

use super::{case, reroute};
use crate::flows::{self, GAME_DATA, IS_BOOL, Rewrites};
use crate::known::{Name, flag, flow};

/// [`IS_BOOL`]'s cases: the Bool is set, or not.
const HAS: u32 = 0;
const LACKS: u32 = 1;

const OWL: &Name = flow::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL;

pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, OWL, always_flies)
}

fn always_flies(f: &mut Flowchart) -> Result<()> {
    let asks = asks(f)?;
    let offers = case(f, asks, HAS)?;
    reroute(f, asks, LACKS, offers)
}

/// The owl's one question whether Link has Din's Fire.
fn asks(f: &Flowchart) -> Result<u16> {
    let din = (flows::events(f, IS_BOOL).into_iter())
        .filter(|(_, p)| flows::param(p, GAME_DATA) == Some(flag::IS_GET_ITEM_DIN_FIRE.get()))
        .map(|(i, _)| i);
    match din.collect::<Vec<_>>()[..] {
        [at] => Ok(at),
        ref all => bail!(
            "{} asks for Din's Fire {} times, not once",
            f.name,
            all.len()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::settings::Setting;

    /// Whether talking to the owl, holding Din's Fire or not, ends on his
    /// flight's change of map.
    fn flies(flow: &Flowchart, din: bool) -> bool {
        let mut walk = Walk::new(flow);
        if din {
            walk.bools.insert(flag::IS_GET_ITEM_DIN_FIRE.get().into());
        }
        walk.run("Talk");
        let banc = flows::running(flow, flows::BANC_CHANGE);
        walk.ran.iter().any(|e| banc.contains(e))
    }

    #[test]
    fn the_summit_owl_flies_link_without_dins_fire() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = flows::timeline(&romfs, OWL).unwrap();
        assert!(flies(&vanilla, true));
        assert!(!flies(&vanilla, false));
        let game = on(&[Setting::OwlAlwaysFlies]);
        let flow = written(&romfs, &game, OWL);
        assert!(flies(&flow, true));
        assert!(flies(&flow, false));
    }
}
