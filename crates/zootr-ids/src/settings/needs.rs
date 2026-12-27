//! What a setting waits on: the toggles and picks it does nothing without.

use serde::Serialize;
use serde_json::Value;

use super::{Pick, Setting, SettingDef, Settings, words::is_on};
use crate::starting;
use crate::vocab::Item;

/// What [`Requires`] asks of: a setting, or the game being a randomizer,
/// whatever makes it one ([`super::randomized`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Subject {
    Setting(Setting),
    Randomizer,
}

impl Subject {
    /// The setting's id, or what stands for one.
    pub fn word(self) -> &'static str {
        match self {
            Self::Setting(id) => id.word(),
            Self::Randomizer => "randomizer",
        }
    }
}

impl Serialize for Subject {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.word())
    }
}

/// What a setting needs of another to do anything: toggle `id` on; with
/// `not`, choice `id` at any pick but that one; with `is`, at that one;
/// with `holds`, the starting inventory `id` holding that item.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Requires {
    #[cfg_attr(feature = "specta", specta(type = String))]
    pub id: Subject,
    pub not: Option<&'static str>,
    pub is: Option<&'static str>,
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub holds: Option<Item>,
}

impl Requires {
    /// Toggle `id` on.
    pub const fn on(id: Setting) -> Self {
        Self::of(Subject::Setting(id))
    }

    const fn of(id: Subject) -> Self {
        Self {
            id,
            not: None,
            is: None,
            holds: None,
        }
    }

    /// A choice at any pick but `pick`.
    pub fn not(pick: impl Into<Pick>) -> Self {
        let Pick(id, pick) = pick.into();
        Self {
            not: Some(pick),
            ..Self::on(id)
        }
    }

    /// A choice at `pick`.
    pub fn is(pick: impl Into<Pick>) -> Self {
        let Pick(id, pick) = pick.into();
        Self {
            is: Some(pick),
            ..Self::on(id)
        }
    }

    /// The starting inventory holding `item`.
    pub const fn holds(item: Item) -> Self {
        Self {
            holds: Some(item),
            ..Self::on(Setting::StartInventory)
        }
    }

    /// The value `id` must hold, when it's one: a toggle on, or a choice
    /// at the pick `is` names.
    pub fn value(self) -> Option<(Setting, Value)> {
        let Subject::Setting(id) = self.id else {
            return None;
        };
        match (self.not, self.is, self.holds) {
            (None, None, None) => Some((id, true.into())),
            (None, Some(pick), None) => Some((id, pick.into())),
            _ => None,
        }
    }
}

/// `def`, doing nothing unless toggle `id` is on.
pub(super) fn requires(id: Setting, def: SettingDef) -> SettingDef {
    any_of(&[Requires::on(id)], def)
}

/// `def`, doing nothing while a choice is at `pick`.
pub(super) fn unless(pick: impl Into<Pick>, def: SettingDef) -> SettingDef {
    any_of(&[Requires::not(pick)], def)
}

/// `def`, doing nothing while a choice is at `pick`, whatever else it needs.
pub(super) fn and_unless(pick: impl Into<Pick>, def: SettingDef) -> SettingDef {
    SettingDef {
        also: vec![Requires::not(pick)],
        ..def
    }
}

/// `def`, doing nothing unless toggle `id` is on, whatever else it needs.
pub(super) fn and_requires(id: Setting, def: SettingDef) -> SettingDef {
    SettingDef {
        also: vec![Requires::on(id)],
        ..def
    }
}

/// `def`, doing nothing outside a randomizer, whatever else it needs.
pub(super) fn in_randomizer(def: SettingDef) -> SettingDef {
    SettingDef {
        also: vec![Requires::of(Subject::Randomizer)],
        ..def
    }
}

/// `def`, doing nothing unless one of `needs` is met.
pub(super) fn any_of(needs: &[Requires], def: SettingDef) -> SettingDef {
    SettingDef {
        requires: needs.to_vec(),
        ..def
    }
}

/// Whether `def` does nothing yet, none of what it requires being so, or
/// none of its [`SettingDef::also`]: the app greys it out by the same rule
/// (`unmet`, `app/src/lib/settings.ts`). A setting that itself waits meets
/// nothing, so a price waits on its mode and on the seller that mode needs.
pub(super) fn waits(schema: &[SettingDef], settings: &Settings, def: &SettingDef) -> bool {
    short(schema, settings, &def.also) || short(schema, settings, &def.requires)
}

/// Whether `needs` asks for something and none of it is so.
pub(super) fn short(schema: &[SettingDef], settings: &Settings, needs: &[Requires]) -> bool {
    let met = |r: &Requires| {
        let Subject::Setting(id) = r.id else {
            return super::randomized_in(schema, settings);
        };
        let needed = super::def(id);
        if waits(schema, settings, needed) {
            return false;
        }
        let value = needed.value(settings);
        let pick = value.as_str();
        match (r.holds, r.not, r.is) {
            (Some(item), ..) => {
                starting::Start::from_settings(settings).is_ok_and(|s| s.holds(item))
            }
            (_, Some(not), _) => pick != Some(not),
            (.., Some(is)) => pick == Some(is),
            _ => is_on(schema, settings, id),
        }
    };
    !needs.is_empty() && !needs.iter().any(met)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::prices::{Mode, Part, Seller};
    use crate::settings::Setting;

    /// A pick of a reward for Link's Pocket plays as Off while each boss
    /// keeps its own: no word, and no randomizer by itself.
    #[test]
    fn a_pick_that_waits_plays_as_its_setting_s_base() {
        let words = |rewards: DungeonRewards, pocket: LinksPocket| {
            let settings = Settings::from([
                (Setting::DungeonRewards, rewards.into()),
                (Setting::LinksPocket, pocket.into()),
            ]);
            (words_on(&settings), randomized(&settings))
        };
        for pick in [
            LinksPocket::StoneOrMedallion,
            LinksPocket::Stone,
            LinksPocket::Medallion,
        ] {
            let (on, moved) = words(DungeonRewards::Vanilla, pick);
            assert!(on.has(LinksPocket::Off) && !on.has(pick), "{pick:?}");
            assert!(!moved, "{pick:?}");
            for rewards in [DungeonRewards::Bosses, DungeonRewards::Anywhere] {
                assert!(words(rewards, pick).0.has(pick), "{rewards:?} {pick:?}");
            }
        }
        let (on, moved) = words(DungeonRewards::Vanilla, LinksPocket::Anything);
        assert!(on.has(LinksPocket::Anything) && moved);
    }

    /// Boss keys go on the key rings only where small keys come as rings, in
    /// every dungeon or in some. Until then the pick plays as Vanilla.
    #[test]
    fn boss_keys_wait_for_key_rings_to_go_on_them() {
        for &keys in DungeonKeys::ALL {
            let settings = Settings::from([
                (Setting::Keys, keys.into()),
                (Setting::BossKeys, BossKeys::Rings.into()),
            ]);
            let plays = match keys {
                DungeonKeys::Rings | DungeonKeys::Mixed => BossKeys::Rings,
                _ => BossKeys::Vanilla,
            };
            assert!(words_on(&settings).has(plays), "{keys:?}");
            let new_game = NewGame::from_settings(&settings).unwrap();
            assert_eq!(new_game.boss_keys, plays, "{keys:?}");
        }
        let schema = schema();
        let def = schema.iter().find(|d| d.id == Setting::BossKeys).unwrap();
        let Kind::Choice { options, .. } = &def.kind else {
            panic!("Boss Keys is a choice")
        };
        for o in options {
            assert_eq!(o.requires.is_empty(), o.id != BossKeys::Rings.word());
        }
    }

    /// Keys land in their own dungeon only where they're dealt as copies
    /// and the chests they'd land in are checks. A toggle that waits keeps
    /// its word, so the seed reads the row through [`NewGame`], by what
    /// the schema says it waits on.
    #[test]
    fn keys_in_their_own_dungeon_wait_for_copies_and_for_chests() {
        let schema = schema();
        let plays = |row: Setting, pick: (Setting, Value), chests: bool| {
            let settings =
                Settings::from([(row, true.into()), pick, (Setting::Chests, chests.into())]);
            let def = schema.iter().find(|d| d.id == row).unwrap();
            let new_game = NewGame::from_settings(&settings).unwrap();
            let read = match row {
                Setting::KeysOwnDungeon => new_game.keys_inside(),
                _ => new_game.boss_keys_inside(),
            };
            assert_eq!(read, !waits(schema, &settings, def), "{row} {settings:?}");
            read
        };
        for chests in [false, true] {
            for &keys in DungeonKeys::ALL {
                let on = plays(
                    Setting::KeysOwnDungeon,
                    (Setting::Keys, keys.into()),
                    chests,
                );
                assert_eq!(on, chests && keys.copies(), "{keys:?}");
            }
            for &keys in BossKeys::ALL {
                let pick = (Setting::BossKeys, keys.into());
                let on = plays(Setting::BossKeysOwnDungeon, pick, chests);
                assert_eq!(on, chests && keys == BossKeys::Shuffled, "{keys:?}");
            }
        }
        let off = NewGame::default();
        assert!(!off.keys_inside() && !off.boss_keys_inside());
    }

    /// A spare key comes only where small keys can come one at a time,
    /// as the schema says the row waits.
    #[test]
    fn spare_keys_wait_for_keys_one_at_a_time() {
        let schema = schema();
        let def = schema.iter().find(|d| d.id == Setting::SpareSmallKeys);
        for &keys in DungeonKeys::ALL {
            let on = (Setting::SpareSmallKeys, true.into());
            let settings = Settings::from([on, (Setting::Keys, keys.into())]);
            let read = NewGame::from_settings(&settings).unwrap().spare_keys();
            assert_eq!(read, !waits(schema, &settings, def.unwrap()), "{keys:?}");
            let singles = matches!(keys, DungeonKeys::Singles | DungeonKeys::Mixed);
            assert_eq!(read, singles, "{keys:?}");
        }
        assert!(!NewGame::default().spare_keys());
    }

    #[test]
    fn a_setting_that_needs_another_names_a_toggle_or_a_pick() {
        let schema = schema();
        let def = |id: Setting| schema.iter().find(|d| d.id == id).unwrap();
        let needs: Vec<_> = (schema.iter())
            .flat_map(|d| d.requires.iter().map(|r| (d.id, *r)))
            .collect();
        // The price blocks have their own test.
        let priced = |id: &Setting| matches!(id, Setting::Price(_));
        let (blocks, needs): (Vec<_>, Vec<_>) = needs.into_iter().partition(|(id, _)| priced(id));
        assert!(!blocks.is_empty());
        // The enemy odds and each kind wait on enemies that shuffle.
        let drawn = Requires::not(Enemies::Vanilla);
        let enemies: Vec<_> = (std::iter::once(Setting::EnemyOdds))
            .chain(ENEMY_KINDS.map(|(id, _)| id))
            .collect();
        let (packs, needs): (Vec<_>, Vec<_>) =
            (needs.into_iter()).partition(|(id, _)| PACKS.contains(id));
        let custom = Requires::is(Pick(Setting::PackSizes, Sizes::Custom.word()));
        assert_eq!(packs, PACKS.map(|p| (p, custom)));
        // Each drops row's own rows wait for its Custom.
        let drops = [
            (Setting::DropSizes, DROP_AMMO.map(|(id, _)| id).to_vec()),
            (Setting::BreakableDrops, BREAKABLE_WEIGHTS.to_vec()),
            (Setting::EnemyDrops, ENEMY_WEIGHTS.to_vec()),
        ];
        let drops: Vec<_> = (drops.into_iter())
            .flat_map(|(on, ids)| {
                (ids.into_iter()).map(move |id| (id, Requires::is(Pick(on, "custom"))))
            })
            .collect();
        let (custom, needs): (Vec<_>, Vec<_>) = needs.into_iter().partition(|n| drops.contains(n));
        assert_eq!(custom, drops);
        let (needs, tail) = needs.split_at(needs.len() - enemies.len());
        assert!(
            tail.iter()
                .zip(&enemies)
                .all(|((id, r), want)| id == want && *r == drawn)
        );
        let shuffled = [
            Requires::not(DungeonEntrances::Off),
            Requires::on(Setting::ShuffleOverworldEntrances),
            Requires::not(BossEntrances::Off),
            Requires::on(Setting::ShuffleInteriorEntrances),
            Requires::on(Setting::ShuffleGrottoEntrances),
        ];
        assert_eq!(
            needs,
            [
                (
                    Setting::TriforcePieces,
                    Requires::is(WinCondition::TriforceHunt)
                ),
                (
                    Setting::TriforcePiecesNeeded,
                    Requires::is(WinCondition::TriforceHunt)
                ),
                (Setting::BridgeGoal, Requires::is(Bridge::Custom)),
                (Setting::MixedEntrancePools, shuffled[0]),
                (Setting::MixedEntrancePools, shuffled[1]),
                (Setting::MixedEntrancePools, shuffled[2]),
                (Setting::MixedEntrancePools, shuffled[3]),
                (Setting::MixedEntrancePools, shuffled[4]),
                (Setting::DecoupledEntrances, shuffled[0]),
                (Setting::DecoupledEntrances, shuffled[1]),
                (Setting::DecoupledEntrances, shuffled[2]),
                (Setting::DecoupledEntrances, shuffled[3]),
                (Setting::DecoupledEntrances, shuffled[4]),
                (Setting::IceTrapNames, Requires::not(IceTraps::Off)),
                (Setting::HundredTokenReward, Requires::on(Setting::NpcGifts)),
                (Setting::ShopSlots, Requires::on(Setting::Shopsanity)),
                (Setting::EarlyGranny, Requires::on(Setting::Merchants)),
                (Setting::PlantBeans, Requires::not(Beans::Vanilla)),
                (Setting::PlantBeans, Requires::holds(Item::MagicBeans)),
                (Setting::KeysOwnDungeon, Requires::is(DungeonKeys::Rings)),
                (Setting::KeysOwnDungeon, Requires::is(DungeonKeys::Singles)),
                (Setting::KeysOwnDungeon, Requires::is(DungeonKeys::Mixed)),
                (Setting::SpareSmallKeys, Requires::is(DungeonKeys::Singles)),
                (Setting::SpareSmallKeys, Requires::is(DungeonKeys::Mixed)),
                (
                    Setting::BossKeysOwnDungeon,
                    Requires::is(BossKeys::Shuffled)
                ),
                (
                    Setting::GanonsBossKeyGoal,
                    Requires::is(GanonsBossKey::Custom)
                ),
                (Setting::FortressKeys, Requires::not(GerudoFortress::Freed)),
                (Setting::BossRushChests, Requires::on(Setting::Chests)),
                (Setting::DreamBreakables, Requires::on(Setting::Pots)),
                (Setting::DreamBreakables, Requires::on(Setting::Crates)),
                (Setting::DreamBreakables, Requires::on(Setting::Grass)),
                (Setting::HintDistribution, Requires::not(StoneHints::Off)),
                (Setting::HintClarity, Requires::not(StoneHints::Off)),
                (
                    Setting::BarrenHints,
                    Requires::not(HintDistribution::TheWay)
                ),
                (Setting::EntranceHints, shuffled[0]),
                (Setting::EntranceHints, shuffled[1]),
                (Setting::AltarHint, Requires::is(DoorOfTime::Closed)),
                (Setting::MaskShopHint, Requires::on(Setting::NpcGifts)),
                (Setting::StoneBirdHint, Requires::on(Setting::Songs)),
            ]
        );
        for (_, r) in needs.iter().chain(tail).chain(&blocks) {
            let Subject::Setting(id) = r.id else {
                panic!("{r:?} waits on no setting");
            };
            match (r.not.or(r.is), r.holds, &def(id).kind) {
                (None, None, Kind::Toggle { .. }) => {}
                (Some(pick), None, Kind::Choice { options, .. }) => {
                    assert!(options.iter().any(|o| o.id == pick), "{id} has no {pick}")
                }
                (None, Some(item), Kind::Inventory { .. }) => {
                    assert!(starting::startable(item.word()).is_ok(), "{item}")
                }
                _ => panic!("{id} doesn't fit what needs it"),
            }
        }
    }

    /// A price block's mode needs its seller, each number its mode, and
    /// Affordable a mode that rolls.
    #[test]
    fn a_price_block_shows_each_row_for_its_mode() {
        let schema = schema();
        let needs = |id: Setting| schema.iter().find(|d| d.id == id).unwrap().requires.clone();
        let mode = |seller: Seller| seller.id(Part::Mode);
        let scrubs = Requires::not(Scrubs::Off);
        assert_eq!(needs(mode(Seller::Scrub)), [scrubs]);
        assert_eq!(
            needs(mode(Seller::Merchant)),
            [
                Requires::on(Setting::Merchants),
                Requires::not(Beans::Vanilla)
            ]
        );
        assert!(needs(mode(Seller::Fairy)).is_empty());
        let fixed = Seller::Shop.id(Part::Fixed);
        assert_eq!(
            needs(fixed),
            [Requires::is(Pick(mode(Seller::Shop), Mode::Fixed.word()))]
        );
        let low = Seller::Scrub.id(Part::Low);
        assert_eq!(
            needs(low),
            [Requires::is(Pick(mode(Seller::Scrub), Mode::Range.word()))]
        );
        let giant = Seller::Merchant.id(Part::WeightGiant);
        assert_eq!(
            needs(giant),
            [Requires::is(Pick(
                mode(Seller::Merchant),
                Mode::ByWallet.word()
            ))]
        );
        let affordable: Vec<_> = (needs(Seller::Shop.id(Part::Affordable)).iter())
            .map(|r| r.is.unwrap())
            .collect();
        assert_eq!(
            affordable,
            ["cheap-balanced", "balanced", "range", "by-wallet"]
        );
    }
}
