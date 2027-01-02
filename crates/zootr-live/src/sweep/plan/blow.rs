//! What brings a holder down.

use zootr_logic::holders::pickups;

/// How a holder Link can't just use is brought down: an enemy beaten, a
/// beehive shot off its roof, a boulder blown up, a butterfly lured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blow {
    /// By its Life at 0, which runs its own death.
    Life,
    /// By Link's sword, its Life brought down to one hit first: a sword's
    /// death can run what a Life at 0 doesn't.
    Sword,
    /// By a shot: it hangs out of a sword's reach and has no Life.
    Shot,
    /// By one of Link's bombs: a boulder.
    Bomb,
    /// By the Megaton Hammer: a red boulder, which stood through a bomb
    /// going off beside it (other machine, 2026-12-30).
    Hammer,
    /// By the gauntlets, which lift a heavy rock.
    Lift,
    /// By a Deku Stick held still near it, which it turns on: a butterfly.
    Stick,
}

impl Blow {
    /// The one that brings `holder` down, for a holder that needs one.
    pub(super) fn on(holder: &str) -> Option<Self> {
        match () {
            _ if pickups::HIVES.places(holder) => Some(Blow::Shot),
            _ if pickups::BUTTERFLIES.places(holder) => Some(Blow::Stick),
            _ if pickups::BOULDERS.places(holder) => Some(Blow::Bomb),
            _ if pickups::RED_BOULDERS.places(holder) => Some(Blow::Hammer),
            _ if pickups::SILVER_ROCKS.places(holder) => Some(Blow::Lift),
            _ if pickups::GOLD_ROCKS.places(holder) => Some(Blow::Lift),
            _ => pickups::beaten(holder).then_some(Blow::Life),
        }
    }

    /// Whether what it brings down is a rock as big as Link.
    pub(super) fn heavy(self) -> bool {
        matches!(self, Blow::Bomb | Blow::Hammer | Blow::Lift)
    }

    /// Whether only a child or only an adult can deal it.
    pub(super) fn child(self) -> Option<bool> {
        (self == Blow::Hammer).then_some(false)
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::known::actor;

    use super::*;

    #[test]
    fn each_rock_is_brought_down_by_what_moves_it() {
        for (rock, by) in [
            (actor::OBJ_BROKEN_ROCK_A_01, Blow::Bomb),
            (actor::OBJ_GORON_BROKEN_ROCK_A_01, Blow::Bomb),
            (actor::OBJ_BROKEN_ROCK_A_02, Blow::Hammer),
            (actor::OBJ_LIFT_ROCK_B_01, Blow::Lift),
            (actor::OBJ_LIFT_ROCK_C_01, Blow::Lift),
        ] {
            let Some(name) = rock.find() else { return };
            assert_eq!(Blow::on(name), Some(by), "{name}");
        }
        for wall in pickups::WALLS.actors {
            let Some(name) = wall.find() else { return };
            assert_eq!(Blow::on(name), None, "{name} can't be lifted");
        }
        assert_eq!(Blow::Hammer.child(), Some(false), "only an adult swings it");
        assert_eq!(Blow::Bomb.child(), None);
    }
}
