//! How a seed deals its keys: each dungeon's small keys as a ring or one
//! at a time, the boss keys by their own setting, and the Gerudo
//! Fortress's keys after them.

use super::*;
use crate::settings::{KeyMode, NewGame};

/// Each dungeon's [`KeyMode`], as a seed deals its keys, and the Gerudo
/// Fortress's. `mixed` rolls one per dungeon
/// from the seed; every other value gives all eight the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyModes {
    /// The setting's value, for what every dungeon shares
    setting: DungeonKeys,
    /// Where the temples' boss keys are
    bosses: BossKeys,
    /// Ganon's Castle's boss key comes from a goal (`ganons-boss-key`).
    ganon_goal: bool,
    /// Each dungeon's, in [`DUNGEONS`] order.
    modes: [KeyMode; DUNGEONS.len()],
    /// The Fortress's setting and mode, and how many cells start jailed:
    /// one key for each, and none past Gerudo Fortress Freed.
    fortress: FortressKeys,
    fortress_mode: KeyMode,
    jailed: u32,
    /// Small keys land inside their own dungeon, and the temples'
    /// shuffled boss keys inside theirs ([`NewGame::keys_inside`]).
    smalls_inside: bool,
    bosses_inside: bool,
    /// Each of [`SPARED`] gets one small key more than it has locks,
    /// where its keys come one at a time ([`NewGame::spare_keys`]).
    spare: bool,
}

/// The dungeons Spare Small Keys gives a key over. With a key for each
/// lock and no more, a key of the Water Temple's can lie at under a
/// quarter of its checks (`zootr logic keys --spots`).
pub const SPARED: [Dungeon; 2] = [Dungeon::WaterTemple, Dungeon::SpiritTemple];

impl KeyModes {
    /// How each dungeon's small keys come in `new_game`, its keys setting
    /// read with the mixed roll done off its seed. A pure function of the
    /// two, so a seed always deals the same keys and a door reroll can't
    /// shift them.
    pub fn of(new_game: &NewGame) -> Self {
        Self::roll(new_game.keys, new_game.seed)
            .with_parts(&new_game.key_parts)
            .with_bosses(new_game.boss_keys)
            .with_ganon_goal(new_game.ganons_boss_key.preset().is_some())
            .with_inside(new_game.keys_inside(), new_game.boss_keys_inside())
            .with_spare(new_game.spare_keys())
            .with_fortress(
                new_game.fortress_keys,
                new_game.gerudo_fortress.jailed(),
                new_game.seed,
            )
    }

    /// Every dungeon dealing a ring, for naming a copy before any seed's
    /// own roll is known.
    pub fn unrolled() -> Self {
        Self::roll(DungeonKeys::Rings, 0)
    }

    /// The modes `keys` deals by, with a mixed roll off `seed`. One `Rng`
    /// off a rotation no other roll uses (`StartingAge` takes 17, a door
    /// roll 29), drawing one bit per dungeon in [`DUNGEONS`] order. The
    /// boss keys go where `keys` put them before they had a setting
    /// ([`BossKeys::following`]) until [`Self::with_bosses`] says.
    pub fn roll(keys: DungeonKeys, seed: u64) -> Self {
        let mut rng = Rng::new(seed.rotate_left(41));
        let modes = DUNGEONS.map(|_| match keys {
            DungeonKeys::Rings => KeyMode::Rings,
            DungeonKeys::Mixed => KeyMode::flip(&mut rng),
            DungeonKeys::Vanilla | DungeonKeys::Start | DungeonKeys::Singles => KeyMode::Singles,
        });
        Self {
            setting: keys,
            bosses: BossKeys::following(keys),
            ganon_goal: false,
            modes,
            fortress: FortressKeys::Vanilla,
            fortress_mode: KeyMode::Singles,
            jailed: KeyPlace::Fortress.keys(),
            smalls_inside: false,
            bosses_inside: false,
            spare: false,
        }
    }

    /// These modes with each dungeon `parts` carries in place of Mixed's
    /// roll. Other settings deal every dungeon alike and ignore them.
    pub fn with_parts(mut self, parts: &[Option<KeyMode>; DUNGEONS.len()]) -> Self {
        if self.setting == DungeonKeys::Mixed {
            for (mode, part) in self.modes.iter_mut().zip(parts) {
                *mode = part.unwrap_or(*mode);
            }
        }
        self
    }

    /// These modes with the temples' boss keys where `bosses` says.
    pub fn with_bosses(self, bosses: BossKeys) -> Self {
        Self { bosses, ..self }
    }

    /// These modes with Ganon's Castle's boss key given by a goal.
    pub fn with_ganon_goal(self, ganon_goal: bool) -> Self {
        Self { ganon_goal, ..self }
    }

    /// These modes with small keys kept inside their own dungeon
    /// (`smalls`), and the temples' shuffled boss keys inside theirs
    /// (`bosses`).
    pub fn with_inside(self, smalls: bool, bosses: bool) -> Self {
        Self {
            smalls_inside: smalls,
            bosses_inside: bosses,
            ..self
        }
    }

    /// These modes with a spare small key for each of [`SPARED`].
    pub fn with_spare(self, spare: bool) -> Self {
        Self { spare, ..self }
    }

    /// Whether `dungeon` gets a spare small key: one of [`SPARED`] whose
    /// keys the seed deals one at a time. A ring opens every lock alone.
    pub fn spared(&self, dungeon: Dungeon) -> bool {
        let singles = || self.copies() && self.mode(dungeon) == KeyMode::Singles;
        self.spare && SPARED.contains(&dungeon) && singles()
    }

    /// How many small keys of `dungeon` there are for Link to find: one
    /// for each lock ([`Dungeon::keys`]), and its spare.
    pub fn pool(&self, dungeon: Dungeon) -> u32 {
        dungeon.keys() + u32::from(self.spared(dungeon))
    }

    /// The spare small key copies the seed adds to its pool. Each takes a
    /// junk item's place, as what other settings add does: no key chest
    /// brought a rupee for it.
    pub fn spares(&self) -> Vec<ItemName> {
        let spared = SPARED.into_iter().filter(|&d| self.spared(d));
        spared.map(|d| *copy_in(&*RINGS, d)).collect()
    }

    /// Whether the seed keeps any key inside its own dungeon.
    pub fn keeps_inside(&self) -> bool {
        self.smalls_inside || self.bosses_inside
    }

    /// The dungeon the copy `item` has to land inside, where the seed
    /// keeps it there: a small key or a ring with small keys kept inside,
    /// a boss key that goes where they do (Ganon's Castle's, and one set
    /// on a ring its dungeon doesn't deal), and a temple's shuffled boss
    /// key with boss keys kept inside.
    pub fn pinned(&self, item: &ItemName) -> Option<Dungeon> {
        let with_smalls = |d| boss_with_smalls(d) || self.bosses == BossKeys::Rings;
        DUNGEONS.into_iter().find(|&d| {
            let small = copy_in(&*RINGS, d) == item && self.smalls_inside;
            let inside = match with_smalls(d) {
                true => self.smalls_inside,
                false => self.bosses_inside,
            };
            small || (copy_in(&*BOSSES, d) == item && inside)
        })
    }

    /// Whether `dungeon`'s small keys come one at a time and stay inside
    /// it.
    pub fn singles_inside(&self, dungeon: Dungeon) -> bool {
        self.smalls_inside && self.mode(dungeon) == KeyMode::Singles
    }

    /// Where `dungeon`'s boss key is, `None` when a goal gives it. With no
    /// ring to be on, it's shuffled.
    pub fn boss(&self, dungeon: Dungeon) -> Option<BossKeys> {
        let boss = boss_of(dungeon, self.setting, self.bosses, self.ganon_goal)?;
        Some(match (boss, self.mode(dungeon)) {
            (BossKeys::Rings, KeyMode::Singles) => BossKeys::Shuffled,
            _ => boss,
        })
    }

    /// Whether `place`'s key ring gives its boss key too.
    pub fn boss_on_ring(&self, place: impl Into<KeyPlace>) -> bool {
        match place.into() {
            KeyPlace::Dungeon(d) => d.boss_key() && self.boss(d) == Some(BossKeys::Rings),
            KeyPlace::Fortress => false,
        }
    }

    /// Whether finding `item` gives a boss key: its copy, or a ring that
    /// holds one.
    pub fn gives_boss(&self, item: &ItemName) -> bool {
        is_boss(item)
            || (DUNGEONS.into_iter()).any(|d| self.boss_on_ring(d) && copy_in(&*RINGS, d) == item)
    }

    /// These modes with the Fortress's keys dealt as `keys` says for
    /// `jailed` cells, a mixed roll off `seed` with a rotation of its own.
    pub fn with_fortress(self, keys: FortressKeys, jailed: usize, seed: u64) -> Self {
        let fortress_mode = match keys {
            FortressKeys::Rings => KeyMode::Rings,
            FortressKeys::Mixed => KeyMode::flip(&mut Rng::new(seed.rotate_left(47))),
            FortressKeys::Vanilla | FortressKeys::Start | FortressKeys::Singles => KeyMode::Singles,
        };
        Self {
            fortress: keys,
            fortress_mode,
            jailed: jailed as u32,
            ..self
        }
    }

    /// How the thieves' keys are dealt.
    pub fn fortress(&self) -> FortressKeys {
        self.fortress
    }

    /// Whether the thieves' keys are checks: moved, with a cell jailed.
    pub fn fortress_moved(&self) -> bool {
        self.fortress.moved() && self.jailed > 0
    }

    /// Whether the thieves' keys come as copies the hook credits.
    pub fn fortress_copies(&self) -> bool {
        self.fortress.copies() && self.jailed > 0
    }

    /// How many cells start jailed, each with its thief and key.
    pub fn jailed(&self) -> u32 {
        self.jailed
    }

    /// The Fortress key copies the seed deals: its ring, or one key for
    /// each jailed cell.
    pub fn fortress_dealt(&self) -> Vec<ItemName> {
        match self.fortress_copies() {
            true => vec![*FORTRESS_COPY; self.fortress_mode.count(self.jailed) as usize],
            false => Vec::new(),
        }
    }

    /// The setting every dungeon shares.
    pub fn setting(&self) -> DungeonKeys {
        self.setting
    }

    /// How `place`'s small keys come.
    pub fn mode(&self, place: impl Into<KeyPlace>) -> KeyMode {
        match place.into() {
            KeyPlace::Fortress => self.fortress_mode,
            place => self.modes[place.number() - 1],
        }
    }

    /// Whether the chests that held keys are checks.
    pub fn moved(&self) -> bool {
        self.setting.moved()
    }

    /// Whether small keys come as copies the hook credits to their own
    /// dungeon, dealt to any chest.
    pub fn copies(&self) -> bool {
        self.setting.copies()
    }

    /// Every key copy the seed deals into a key chest's place: each
    /// dungeon's small keys as its mode deals them when they come as
    /// copies, and each boss key shuffled. Each id comes from [`RINGS`]
    /// and [`BOSSES`], so it lives as long as the pool that holds it.
    pub fn dealt(&self) -> Vec<ItemName> {
        self.copies_of(self.copies(), BossKeys::Shuffled)
    }

    /// Every key copy Link starts with: each dungeon's small keys with
    /// keys from the start, and each boss key held from it.
    pub fn started(&self) -> Vec<ItemName> {
        self.copies_of(self.setting == DungeonKeys::Start, BossKeys::Start)
    }

    /// Every dungeon's small key copies with `smalls`, as its mode counts
    /// them, and the boss key copies that are where `bosses` says.
    fn copies_of(&self, smalls: bool, bosses: BossKeys) -> Vec<ItemName> {
        let small = DUNGEONS.into_iter().filter(|_| smalls).flat_map(|d| {
            let count = self.mode(d).count(d.keys()) as usize;
            std::iter::repeat_n(*copy_in(&*RINGS, d), count)
        });
        let boss = (DUNGEONS.into_iter())
            .filter(|&d| d.boss_key() && self.boss(d) == Some(bosses))
            .map(|d| *copy_in(&*BOSSES, d));
        small.chain(boss).collect()
    }

    /// Every dungeon dealing as `keys` says, for a test that names no seed.
    #[cfg(any(test, feature = "fixture"))]
    pub fn fixed(keys: DungeonKeys) -> Self {
        Self::roll(keys, 0)
    }

    /// Each dungeon whose small keys come as a ring: all eight
    /// with key rings, the rolled ones when mixed, none otherwise.
    pub fn rings(&self) -> Vec<Dungeon> {
        (DUNGEONS.into_iter())
            .filter(|&d| self.mode(d) == KeyMode::Rings)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_and_boss_keys_deal_and_start_by_their_own_settings() {
        needs_names!();
        let castle = copy_in(&*BOSSES, Dungeon::GanonsCastle);
        let temples: Vec<ItemName> = (DUNGEONS.into_iter())
            .filter(|&d| d.boss_key() && d != Dungeon::GanonsCastle)
            .map(|d| *copy_in(&*BOSSES, d))
            .collect();
        assert_eq!(temples.len(), 5);
        let modes = |k, b| KeyModes::fixed(k).with_bosses(b);
        // Boss keys alone: the five temples' copies, no small key's.
        let alone = modes(DungeonKeys::Vanilla, BossKeys::Shuffled);
        assert_eq!(alone.dealt(), temples);
        assert!(alone.started().is_empty());
        // Small keys alone: Ganon's Castle's boss key goes with them.
        let smalls = modes(DungeonKeys::Singles, BossKeys::Vanilla).dealt();
        assert!(!temples.iter().any(|t| smalls.contains(t)));
        assert!(smalls.contains(castle));
        assert_eq!(smalls.len(), SINGLES.len() - 5);
        // From the start, each by its own.
        let held = modes(DungeonKeys::Vanilla, BossKeys::Start);
        assert_eq!(held.started(), temples);
        assert!(held.dealt().is_empty());
        let start = modes(DungeonKeys::Start, BossKeys::Shuffled);
        assert_eq!(start.dealt(), temples);
        assert_eq!(start.started().len(), 39 + 1);
    }

    /// The row gives the Water and Spirit Temples a key over their locks
    /// where their keys come one at a time, and no other dungeon one.
    #[test]
    fn a_spare_joins_the_two_temples_keys_dealt_one_at_a_time() {
        needs_names!();
        let (water, forest) = (Dungeon::WaterTemple, Dungeon::ForestTemple);
        let spared = KeyModes::fixed(DungeonKeys::Singles).with_spare(true);
        assert_eq!(spared.pool(water), water.keys() + 1);
        assert_eq!(spared.pool(forest), forest.keys());
        assert_eq!(spared.spares(), SPARED.map(|d| *copy_in(&*RINGS, d)));
        // A key chest's place is dealt a copy for each lock, as without it.
        assert_eq!(spared.dealt(), spared.with_spare(false).dealt());
        // A ring opens every lock alone, and the other settings deal none.
        for keys in [DungeonKeys::Rings, DungeonKeys::Vanilla, DungeonKeys::Start] {
            let modes = KeyModes::fixed(keys).with_spare(true);
            assert!(modes.spares().is_empty(), "{keys:?}");
            assert_eq!(modes.pool(water), water.keys(), "{keys:?}");
        }
        assert!(KeyModes::fixed(DungeonKeys::Singles).spares().is_empty());
        // Mixed spares the temples it rolled single keys for.
        let mixed = (0..8).map(|seed| KeyModes::roll(DungeonKeys::Mixed, seed).with_spare(true));
        for modes in mixed {
            let single = |d: &Dungeon| modes.mode(*d) == KeyMode::Singles;
            assert_eq!(
                modes.spares().len(),
                SPARED.iter().filter(|d| single(d)).count()
            );
        }
    }

    /// Each row pins its own keys, and Ganon's Castle's boss key goes
    /// where the small keys do, as does a boss key set on a ring its
    /// dungeon doesn't deal.
    #[test]
    fn a_key_kept_inside_names_its_dungeon() {
        needs_names!();
        let (water, castle) = (Dungeon::WaterTemple, Dungeon::GanonsCastle);
        let [ring, boss] = [&*RINGS, &*BOSSES].map(|c| copy_in(c, water));
        let castle_boss = copy_in(&*BOSSES, castle);
        let modes = |b, smalls, bosses| {
            (KeyModes::fixed(DungeonKeys::Singles).with_bosses(b)).with_inside(smalls, bosses)
        };
        let off = modes(BossKeys::Shuffled, false, false);
        assert!(
            [ring, boss, castle_boss]
                .iter()
                .all(|i| off.pinned(i).is_none())
        );
        assert!(!off.singles_inside(water));
        let smalls = modes(BossKeys::Shuffled, true, false);
        assert!(smalls.singles_inside(water));
        assert_eq!(smalls.pinned(ring), Some(water));
        assert_eq!(smalls.pinned(boss), None);
        assert_eq!(smalls.pinned(castle_boss), Some(castle));
        let bosses = modes(BossKeys::Shuffled, false, true);
        assert_eq!(bosses.pinned(ring), None);
        assert_eq!(bosses.pinned(boss), Some(water));
        assert_eq!(bosses.pinned(castle_boss), None);
        // On Keyrings with no ring dealt: the boss key follows the small.
        assert_eq!(
            modes(BossKeys::Rings, true, false).pinned(boss),
            Some(water)
        );
        assert_eq!(modes(BossKeys::Rings, false, false).pinned(boss), None);
        let rings = KeyModes::fixed(DungeonKeys::Rings).with_inside(true, false);
        assert_eq!(rings.pinned(ring), Some(water));
        assert!(!rings.singles_inside(water));
    }

    /// On Keyrings: a dungeon that deals a ring deals no boss key copy, and
    /// one that deals single keys deals its own. Ganon's Castle's goes with
    /// its row.
    #[test]
    fn a_boss_key_on_a_ring_is_dealt_with_it_and_alone_where_there_is_none() {
        needs_names!();
        for (keys, seed) in [(DungeonKeys::Rings, 0), (DungeonKeys::Mixed, 7)] {
            let modes = KeyModes::roll(keys, seed).with_bosses(BossKeys::Rings);
            let dealt = modes.dealt();
            assert!(modes.started().is_empty());
            for d in DUNGEONS.into_iter().filter(|d| d.boss_key()) {
                let (ring, copy) = (copy_in(&*RINGS, d), copy_in(&*BOSSES, d));
                let on_ring = modes.mode(d) == KeyMode::Rings && d != Dungeon::GanonsCastle;
                assert_eq!(modes.boss_on_ring(d), on_ring, "{keys:?} {d}");
                assert_eq!(dealt.contains(copy), !on_ring, "{keys:?} {d}");
                assert_eq!(modes.gives_boss(ring), on_ring, "{keys:?} {d}");
                assert!(modes.gives_boss(copy), "{keys:?} {d}");
            }
            assert!(!modes.boss_on_ring(Dungeon::BottomOfTheWell));
            assert!(!modes.boss_on_ring(KeyPlace::Fortress));
        }
        // Mixed at this seed shows both.
        let mixed = KeyModes::roll(DungeonKeys::Mixed, 7).with_bosses(BossKeys::Rings);
        let temples = |d: &Dungeon| d.boss_key() && *d != Dungeon::GanonsCastle;
        let on: Vec<bool> = (DUNGEONS.into_iter().filter(temples))
            .map(|d| mixed.boss_on_ring(d))
            .collect();
        assert!(on.contains(&true) && on.contains(&false), "{on:?}");
    }

    #[test]
    fn mixed_fortress_keys_roll_both_ways_across_seeds() {
        let rolled: std::collections::BTreeSet<_> = (0..64)
            .map(|seed| {
                KeyModes::fixed(DungeonKeys::Vanilla)
                    .with_fortress(FortressKeys::Mixed, 4, seed)
                    .mode(KeyPlace::Fortress)
            })
            .map(|m| m == KeyMode::Rings)
            .collect();
        assert_eq!(rolled.len(), 2);
    }

    #[test]
    fn a_mixed_seed_rolls_each_dungeon_and_rolls_it_the_same_every_time() {
        let rolls = KeyModes::roll(DungeonKeys::Mixed, 7);
        assert_eq!(rolls, KeyModes::roll(DungeonKeys::Mixed, 7));
        let rolls = |seed: u64| KeyModes::roll(DungeonKeys::Mixed, seed);
        // A seed mixes them: some dungeons take a ring, some their keys.
        let mixed = (0..64)
            .filter(|&seed| {
                let rings = rolls(seed).rings().len();
                rings > 0 && rings < DUNGEONS.len()
            })
            .count();
        assert!(mixed > 32, "only {mixed} of 64 seeds mix");
        // Each dungeon rolls both ways over the seeds, so it rolls its own.
        for d in DUNGEONS {
            let modes: Vec<KeyMode> = (0..64).map(|seed| rolls(seed).mode(d)).collect();
            assert!(
                modes.contains(&KeyMode::Rings) && modes.contains(&KeyMode::Singles),
                "{d} always rolls {modes:?}"
            );
        }
        // Every other setting gives all eight dungeons the same mode, and
        // names a ring for each dungeon whose mode is one.
        for keys in [
            DungeonKeys::Rings,
            DungeonKeys::Singles,
            DungeonKeys::Vanilla,
            DungeonKeys::Start,
        ] {
            let modes = KeyModes::roll(keys, 7);
            let want = match keys {
                DungeonKeys::Rings => KeyMode::Rings,
                _ => KeyMode::Singles,
            };
            assert!(DUNGEONS.iter().all(|&d| modes.mode(d) == want), "{keys:?}");
            let rings = match want {
                KeyMode::Rings => DUNGEONS.len(),
                KeyMode::Singles => 0,
            };
            assert_eq!(modes.rings().len(), rings, "{keys:?}");
        }
    }

    #[test]
    fn a_carried_part_takes_its_dungeon_over_the_roll_only_under_mixed() {
        let mut parts = [None; DUNGEONS.len()];
        parts[1] = Some(KeyMode::Rings);
        parts[2] = Some(KeyMode::Singles);
        for seed in 0..16 {
            let mixed = KeyModes::roll(DungeonKeys::Mixed, seed);
            let carried = mixed.with_parts(&parts);
            assert_eq!(
                [Dungeon::ForestTemple, Dungeon::FireTemple].map(|d| carried.mode(d)),
                [KeyMode::Rings, KeyMode::Singles]
            );
            // Every dungeon it doesn't carry keeps the seed's roll.
            assert!((DUNGEONS[3..].iter()).all(|&d| carried.mode(d) == mixed.mode(d)));
        }
        let singles = KeyModes::roll(DungeonKeys::Singles, 7).with_parts(&parts);
        assert_eq!(singles.mode(Dungeon::ForestTemple), KeyMode::Singles);
    }
}
