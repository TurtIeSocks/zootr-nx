//! How a seed deals its keys: each dungeon's small keys as a ring or one
//! at a time, the boss keys by their own setting, and the Gerudo
//! Fortress's keys after them.

use super::*;
use crate::settings::{KeyMode, NewGame};

/// Each dungeon's [`KeyMode`], as a seed deals its keys, and the Gerudo
/// Fortress's after them ([`FORTRESS_N`]). `mixed` rolls one per dungeon
/// from the seed; every other value gives all eight the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyModes {
    /// The setting's value, for what every dungeon shares
    setting: DungeonKeys,
    /// Where the temples' boss keys are
    bosses: BossKeys,
    /// Ganon's Castle's boss key comes from a goal (`ganons-boss-key`).
    ganon_goal: bool,
    modes: [KeyMode; DUNGEONS.len()],
    /// The Fortress's setting and mode, and how many cells start jailed:
    /// one key for each, and none past Gerudo Fortress Freed.
    fortress: FortressKeys,
    fortress_mode: KeyMode,
    jailed: u32,
}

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
            DungeonKeys::Mixed => match rng.below(2) {
                0 => KeyMode::Rings,
                _ => KeyMode::Singles,
            },
            DungeonKeys::Vanilla | DungeonKeys::Start | DungeonKeys::Singles => KeyMode::Singles,
        });
        Self {
            setting: keys,
            bosses: BossKeys::following(keys),
            ganon_goal: false,
            modes,
            fortress: FortressKeys::Vanilla,
            fortress_mode: KeyMode::Singles,
            jailed: FORTRESS.keys,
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

    /// Where dungeon `n`'s boss key is, `None` when a goal gives it.
    pub fn boss(&self, n: usize) -> Option<BossKeys> {
        boss_of(n, self.setting, self.bosses, self.ganon_goal)
    }

    /// These modes with the Fortress's keys dealt as `keys` says for
    /// `jailed` cells, a mixed roll off `seed` with a rotation of its own.
    pub fn with_fortress(self, keys: FortressKeys, jailed: usize, seed: u64) -> Self {
        let fortress_mode = match keys {
            FortressKeys::Rings => KeyMode::Rings,
            FortressKeys::Mixed => match Rng::new(seed.rotate_left(47)).below(2) {
                0 => KeyMode::Rings,
                _ => KeyMode::Singles,
            },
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
    pub fn fortress_dealt(&self) -> Vec<&'static str> {
        match self.fortress_copies() {
            true => vec![FORTRESS_COPY.as_str(); self.fortress_mode.count(self.jailed) as usize],
            false => Vec::new(),
        }
    }

    /// The setting every dungeon shares.
    pub fn setting(&self) -> DungeonKeys {
        self.setting
    }

    /// Dungeon `n` of [`DUNGEONS`], counting from 1, or the Fortress's
    /// ([`FORTRESS_N`]).
    pub fn mode(&self, n: usize) -> KeyMode {
        match n {
            FORTRESS_N => self.fortress_mode,
            n => self.modes[n - 1],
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
    pub fn dealt(&self) -> Vec<&'static str> {
        self.copies_of(self.copies(), BossKeys::Shuffled)
    }

    /// Every key copy Link starts with: each dungeon's small keys with
    /// keys from the start, and each boss key held from it.
    pub fn started(&self) -> Vec<&'static str> {
        self.copies_of(self.setting == DungeonKeys::Start, BossKeys::Start)
    }

    /// Every dungeon's small key copies with `smalls`, as its mode counts
    /// them, and the boss key copies that are where `bosses` says.
    fn copies_of(&self, smalls: bool, bosses: BossKeys) -> Vec<&'static str> {
        let n = 1..=DUNGEONS.len();
        let small = n.clone().filter(|_| smalls).flat_map(|n| {
            let count = self.mode(n).count(copies_of(n)) as usize;
            (0..count).map(move |_| RINGS[n - 1].as_str())
        });
        let boss = n.filter(|&n| has_boss(n) && self.boss(n) == Some(bosses));
        small.chain(boss.map(|n| BOSSES[n - 1].as_str())).collect()
    }

    /// Every dungeon dealing as `keys` says, for a test that names no seed.
    #[cfg(test)]
    pub(crate) fn fixed(keys: DungeonKeys) -> Self {
        Self::roll(keys, 0)
    }

    /// Each dungeon whose small keys come as a ring, by name: all eight
    /// with key rings, the rolled ones when mixed, none otherwise.
    pub fn rings(&self) -> Vec<&'static Name> {
        DUNGEONS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.mode(i + 1) == KeyMode::Rings)
            .map(|(_, d)| d.name)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_and_boss_keys_deal_and_start_by_their_own_settings() {
        needs_names!();
        let castle = dungeon_in(flag::INSIDE_GANON_CASTLE.get()).unwrap();
        let temples: Vec<&str> = (1..=DUNGEONS.len())
            .filter(|&n| has_boss(n) && n != castle)
            .map(|n| BOSSES[n - 1].as_str())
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
        assert!(smalls.contains(&BOSSES[castle - 1].as_str()));
        assert_eq!(smalls.len(), SINGLES.len() - 5);
        // From the start, each by its own.
        let held = modes(DungeonKeys::Vanilla, BossKeys::Start);
        assert_eq!(held.started(), temples);
        assert!(held.dealt().is_empty());
        let start = modes(DungeonKeys::Start, BossKeys::Shuffled);
        assert_eq!(start.dealt(), temples);
        assert_eq!(start.started().len(), 39 + 1);
    }

    #[test]
    fn mixed_fortress_keys_roll_both_ways_across_seeds() {
        let rolled: std::collections::BTreeSet<_> = (0..64)
            .map(|seed| {
                KeyModes::fixed(DungeonKeys::Vanilla)
                    .with_fortress(FortressKeys::Mixed, 4, seed)
                    .mode(FORTRESS_N)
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
        for n in 1..=DUNGEONS.len() {
            let modes: Vec<KeyMode> = (0..64).map(|seed| rolls(seed).mode(n)).collect();
            assert!(
                modes.contains(&KeyMode::Rings) && modes.contains(&KeyMode::Singles),
                "dungeon {n} always rolls {modes:?}"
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
            assert!(
                (1..=DUNGEONS.len()).all(|n| modes.mode(n) == want),
                "{keys:?}"
            );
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
                (carried.mode(2), carried.mode(3)),
                (KeyMode::Rings, KeyMode::Singles)
            );
            // Every dungeon it doesn't carry keeps the seed's roll.
            assert!((4..=DUNGEONS.len()).all(|n| carried.mode(n) == mixed.mode(n)));
        }
        let singles = KeyModes::roll(DungeonKeys::Singles, 7).with_parts(&parts);
        assert_eq!(singles.mode(2), KeyMode::Singles);
    }
}
