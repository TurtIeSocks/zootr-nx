//! Which checks a spot ticked: its own, and no other.

use std::collections::BTreeSet;

use anyhow::Result;
use oot_api::Check;
use ounce_romfs::Romfs;

use super::mates::Mates;
use super::verdict::Verdict;
use crate::dev::Dev;
use crate::live::{self, Value};
use zootr_edits::picked;
use zootr_game::gamedata::GameData;
use zootr_seed::generate::Spot;
use zootr_seed::tracker::{Flag, Tracker, set_in};

/// The checks that come with another once it's got. Link wakes adult to
/// Rauru, then to Sheik if he holds the Forest Medallion. The Fire Trial's
/// rock lies on a silver rupee, where Link stands once he has thrown it.
const FOLLOW: [(Check, &[Check]); 2] = [
    (
        Check::MarketToTMasterSword,
        &[Check::MarketGiftFromRauru, Check::MarketSheikAtTemple],
    ),
    (
        Check::GanonsCastleFireTrialGoldRock,
        &[Check::GanonsCastleFireTrialRoomSilverRupee1],
    ),
];

/// What ticks each check of a seed, and which checks Link could take in
/// another's place.
pub(super) struct Ticks {
    tracker: Tracker,
    mates: Mates,
    /// The checks Link gets by walking into what lies there.
    lying: BTreeSet<u64>,
}

impl Ticks {
    pub(super) fn new(romfs: &Romfs, gd: &GameData, spots: &[Spot]) -> Result<Self> {
        Ok(Self {
            tracker: Tracker::new(gd, spots)?,
            mates: Mates::find(romfs)?,
            lying: (spots.iter())
                .filter(|s| picked::known_at(&s.holder))
                .map(|s| s.hash)
                .collect(),
        })
    }

    /// The check `holder` and those Link could take in its place.
    fn taken(&self, holder: u64) -> impl Iterator<Item = u64> {
        let others = self.mates.of(holder).into_iter();
        std::iter::once(holder).chain(others.filter(move |&h| h != holder))
    }

    /// The flag of `holder`'s check, then of each one Link could take in
    /// its place. None when no flag says it was checked.
    pub(super) fn flags(&self, holder: u64) -> Option<Vec<Flag>> {
        self.tracker.flag(holder)?;
        let flags = self.taken(holder).filter_map(|h| self.tracker.flag(h));
        Some(flags.collect())
    }

    /// Whether `other` comes with `holder`, by [`FOLLOW`].
    fn follows(holder: u64, other: u64) -> bool {
        FOLLOW
            .iter()
            .filter(|(first, _)| first.hash() == holder)
            .any(|(_, then)| then.iter().any(|c| c.hash() == other))
    }

    /// The checks got, among the game's `values`.
    pub(super) fn got(&self, dev: &Dev, values: &[Value]) -> Result<BTreeSet<u64>> {
        let keys = live::keys(dev.game(), dev.global())?;
        let words = live::words(values);
        let set = set_in(|h| words.get(&h).copied(), |k| keys.contains(&k));
        Ok(self.tracker.ticked(set))
    }

    /// Why the checks got before the spot at `holder`, `was`, and after it,
    /// `now`, don't fit one get: its own didn't tick, or another moved. One
    /// got before the spot can't tick, and one ticked by the holder's own
    /// flag always moves with it. When the others were only got, and all
    /// lie in the open, Link may have walked into them: a neighbour. The
    /// foes `beaten` for the spot give their own.
    pub(super) fn odd(
        &self,
        holder: u64,
        was: &BTreeSet<u64>,
        now: &BTreeSet<u64>,
        beaten: &[u64],
    ) -> Option<Verdict> {
        let own: BTreeSet<u64> = self.taken(holder).collect();
        let flags: Vec<Flag> = own.iter().flat_map(|&h| self.tracker.ticks(h)).collect();
        let shared = |hash: u64| self.tracker.ticks(hash).any(|f| flags.contains(&f));
        if !flags.is_empty() && !own.iter().any(|h| now.contains(h)) {
            return Some(Verdict::Ticks("its own check didn't tick".into()));
        }
        let due = |h: u64| Self::follows(holder, h) || beaten.contains(&h);
        let others: Vec<u64> = (was.symmetric_difference(now).copied())
            .filter(|h| !own.contains(h) && !shared(*h))
            .filter(|&h| !(now.contains(&h) && due(h)))
            .collect();
        let names = others.iter().map(u64::to_string).collect::<Vec<_>>();
        let touched = |h: &u64| now.contains(h) && self.lying.contains(h);
        match others.is_empty() {
            true => None,
            false if others.iter().all(touched) => Some(Verdict::Neighbour(names.join(", "))),
            false => {
                let why = format!("moved another check: {}", names.join(", "));
                Some(Verdict::Ticks(why))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::game::dev_dump;
    use zootr_game::known::{ActorName, actor};

    #[test]
    fn a_get_ticks_its_own_check_and_moves_no_other() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let [own, other] =
            [Check::KFMidosTopLeftChest, Check::KFMidosTopRightChest].map(|c| c.hash());
        let spots = [own, other].map(|hash| Spot {
            hash,
            ..Default::default()
        });
        let ticks = Ticks::new(&romfs, &gd, &spots).unwrap();
        let odd = |was: &[u64], now: &[u64]| {
            let [was, now] = [was, now].map(|got| got.iter().copied().collect());
            ticks.odd(own, &was, &now, &[])
        };
        assert_eq!(odd(&[], &[own]), None);
        assert_eq!(odd(&[other], &[own, other]), None);
        let silent = Verdict::Ticks("its own check didn't tick".into());
        assert_eq!(odd(&[], &[]), Some(silent));
        let moved = Some(Verdict::Ticks(format!("moved another check: {other}")));
        assert_eq!(odd(&[], &[own, other]), moved);
        assert_eq!(odd(&[other], &[own]), moved);
    }

    /// Hopping for the room's high rupee, Link lands on another and walks
    /// over the drop of an Armos. One that's lost again isn't his doing.
    #[test]
    fn a_check_link_walked_into_is_a_neighbour() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let own = Check::GanonsCastleSpiritTrialArmosRoomSilverRupee4.hash();
        let rupee = Check::GanonsCastleSpiritTrialArmosRoomSilverRupee3.hash();
        let armos = Check::GanonsCastleSpiritTrialArmos.hash();
        let at = |hash, holder: &ActorName| Spot {
            hash,
            holder: holder.to_string(),
            ..Default::default()
        };
        let spots = [
            at(own, actor::OBJ_RUPEE_TOKEN_SILVER),
            at(rupee, actor::OBJ_RUPEE_TOKEN_SILVER),
            at(armos, actor::ENEMY_AMOS),
        ];
        let ticks = Ticks::new(&romfs, &gd, &spots).unwrap();
        let [none, one, all] =
            [vec![], vec![own], vec![own, rupee, armos]].map(BTreeSet::from_iter);
        let mut names = [rupee, armos];
        names.sort_unstable();
        let near = format!("{}, {}", names[0], names[1]);
        let odd = |was, now, beaten: &[u64]| ticks.odd(own, was, now, beaten);
        assert_eq!(odd(&none, &all, &[]), Some(Verdict::Neighbour(near)));
        assert_eq!(odd(&none, &all, &names), None, "the way to it");
        let lost = odd(&all, &one, &names);
        assert!(matches!(lost, Some(Verdict::Ticks(_))), "{lost:?}");
    }

    #[test]
    fn a_check_that_comes_with_the_get_ticks_too() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        for (first, then) in FOLLOW {
            let [own, with] = [first.hash(), then[0].hash()];
            let spots = [own, with].map(|hash| Spot {
                hash,
                ..Default::default()
            });
            let ticks = Ticks::new(&romfs, &gd, &spots).unwrap();
            let [none, one, both] = [vec![], vec![own], vec![own, with]].map(BTreeSet::from_iter);
            assert_eq!(ticks.odd(own, &none, &both, &[]), None);
            let lost = ticks.odd(own, &both, &one, &[]);
            assert!(matches!(lost, Some(Verdict::Ticks(_))), "{lost:?}");
            let other = ticks.odd(with, &none, &both, &[]);
            assert!(matches!(other, Some(Verdict::Ticks(_))), "{other:?}");
        }
    }

    /// A chest the tracker has no flag for says nothing either way.
    #[test]
    fn a_check_no_flag_ticks_is_not_judged() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let ticks = Ticks::new(&romfs, &gd, &[]).unwrap();
        assert_eq!(ticks.odd(1, &BTreeSet::new(), &BTreeSet::new(), &[]), None);
        assert_eq!(ticks.flags(1), None);
    }
}
