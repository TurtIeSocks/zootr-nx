//! What a new save's key settings deal: Ganon's Boss Key goal and each
//! dungeon's small keys.

use super::*;

impl NewGame {
    /// The goal that gives Ganon's Boss Key, Random rolled off the seed.
    pub fn key_goal(&self) -> Option<crate::goals::Goal> {
        (self.ganons_boss_key.goal_text(&self.key_custom, self.seed)).map(|t| goal(&t))
    }

    /// How each dungeon's small keys come, `keys` read with the mixed roll
    /// done off `seed`. A pure function of the two, so a seed always deals
    /// the same keys and a door reroll can't shift them.
    pub fn key_modes(&self) -> crate::keys::KeyModes {
        let jailed = crate::carpenters::jailed_count(self.gerudo_fortress);
        crate::keys::KeyModes::roll(self.keys, self.seed)
            .with_parts(&self.key_parts)
            .with_bosses(self.boss_keys)
            .with_ganon_goal(self.ganons_boss_key.preset().is_some())
            .with_fortress(self.fortress_keys, jailed, self.seed)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::with_defaults_of;
    use super::*;

    #[test]
    fn keys_start_fills_the_counters_before_any_edit() {
        let settings = Settings::from([(KEYS.into(), "start".into())]);
        let game = NewGame::from_settings(&settings, &["A=1".into()]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Start);
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Start, BossKeys::Vanilla, 0, false),
                &["A=1"]
            )
        );
        let settings = Settings::from([(BOSS_KEYS.into(), "start".into())]);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(game.boss_keys, BossKeys::Start);
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Vanilla, BossKeys::Start, 0, false),
                &[]
            )
        );
        let settings = Settings::from([(FORTRESS_KEYS.into(), "start".into())]);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert!(game.keys == DungeonKeys::Vanilla && game.fortress_keys == FortressKeys::Start);
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Vanilla, BossKeys::Vanilla, 4, false),
                &[]
            )
        );
        let game = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Vanilla);
        assert!(!game.defaults.iter().any(|d| d.contains("DungeonInfo")));
        let rings = Settings::from([(KEYS.into(), "rings".into())]);
        let settings = crate::settings::favorites::randomizer_and(rings);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Rings);
        assert!(!game.defaults.iter().any(|d| d.contains("DungeonInfo")));
        let singles = Settings::from([(KEYS.into(), "singles".into())]);
        let game = NewGame::from_settings(&singles, &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Singles);
        // A mixed seed deals copies too, so its key chests are checks.
        let mixed = Settings::from([(KEYS.into(), "mixed".into())]);
        let game = NewGame::from_settings(&mixed, &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Mixed);
        assert!(game.keys.copies() && game.keys.moved());
        let def = schema().into_iter().find(|d| d.id == KEYS).unwrap();
        let Kind::Choice {
            default, options, ..
        } = def.kind
        else {
            panic!()
        };
        assert_eq!(default, "vanilla");
        let ids: Vec<_> = options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["vanilla", "start", "rings", "singles", "mixed"]);
    }

    #[test]
    fn fortress_keys_go_with_every_gerudo_fortress() {
        let fortress = |keys: &str, carpenters: &str| {
            let settings = Settings::from([
                (FORTRESS_KEYS.into(), keys.into()),
                (GERUDO_FORTRESS.into(), carpenters.into()),
            ]);
            NewGame::from_settings(&settings, &[])
        };
        for keys in ["vanilla", "start", "singles"] {
            for carpenters in ["normal", "fast", "freed"] {
                assert!(fortress(keys, carpenters).is_ok(), "{keys} {carpenters}");
            }
        }
    }

    #[test]
    fn fortress_keysanity_deals_copies_and_starts_with_no_keys() {
        let settings = Settings::from([(FORTRESS_KEYS.into(), "singles".into())]);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(game.fortress_keys, FortressKeys::Singles);
        assert!(game.fortress_keys.moved() && game.fortress_keys.copies());
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Vanilla, BossKeys::Vanilla, 0, false),
                &[]
            )
        );
    }
}
