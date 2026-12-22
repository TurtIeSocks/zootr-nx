//! The checks whose item is our choice, since the game puts nothing there, or
//! nothing the pool can hold, and what each brings instead.

/// What kind of check holds the filler.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Filler {
    /// A fish in the pond.
    Fish,
    Signs,
    /// A bush, or a tree with no item of its own.
    Plants,
    /// A boulder or a silver rock.
    Rocks,
    /// A pot, crate, small rock, shrub or beehive with no set drop.
    Drops,
    /// The Beggar's and the pond owner's thanks, and each of the frogs' songs.
    Thanks,
    /// A shop's bottle refill, and a scrub that sells forever.
    Refills,
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashSet};

    use super::*;
    use crate::checks;
    use crate::known::actor;
    use crate::settings::{NewGame, Settings};

    /// How many checks each source fills with everything shuffled.
    #[test]
    fn every_source_fills_its_checks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut seen = HashSet::new();
        let mut counts: BTreeMap<_, usize> = BTreeMap::new();
        let on = [
            "chests",
            "freestanding",
            "loose-items",
            "fairies",
            "trees",
            "signs",
            "rocks",
            "hives",
            "fishsanity",
            "butterfly-fairies",
            "shopsanity",
            "merchants",
            "cows",
            "npc-gifts",
            "songs",
            "bushes",
            "boss-hearts",
            "crates",
            "beggar",
            "grass",
            "pots",
            "gold-skulltulas",
            "running-race",
            "fishermans-hat",
        ];
        let mut settings: Settings = on.map(|id| (id.to_owned(), true.into())).into();
        for (id, pick) in [("frogs", "all"), ("scrubs", "all")] {
            settings.insert(id.into(), pick.into());
        }
        let all = NewGame::from_settings(&settings, &[]).unwrap();
        for c in checks::dealt(&romfs, &all).unwrap() {
            if let Some(f) = c.filler.filter(|_| seen.insert(c.hash)) {
                *counts.entry((f, c.item)).or_default() += 1;
            }
        }
        let want = [
            (Filler::Fish, actor::T_BOX_RUPEE_BLUE, 38),
            (Filler::Signs, actor::OBJ_RUPEE_GREEN, 114),
            (Filler::Plants, actor::OBJ_RUPEE_GREEN, 210),
            (Filler::Rocks, actor::OBJ_RUPEE_GREEN, 104),
            (Filler::Drops, actor::OBJ_HEART, 575),
            (Filler::Thanks, actor::OBJ_RUPEE_PURPLE, 7),
            (Filler::Refills, actor::T_BOX_RUPEE_RED, 20),
        ];
        let want = want.map(|(f, item, n)| ((f, item.get().to_owned()), n));
        assert_eq!(counts, want.into());
    }
}
