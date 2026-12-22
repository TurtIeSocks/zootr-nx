//! What a setting waits on: the toggles and picks it does nothing without.

use serde::Serialize;
use serde_json::Value;

use super::{Setting, SettingDef, Settings, words::is_on};
use crate::rules::vocab::Item;
use crate::starting;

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

    /// Choice `id` at any pick but `pick`.
    pub const fn not(id: Setting, pick: &'static str) -> Self {
        Self {
            not: Some(pick),
            ..Self::on(id)
        }
    }

    /// Choice `id` at `pick`.
    pub const fn is(id: Setting, pick: &'static str) -> Self {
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

/// `def`, doing nothing while choice `id` is at `pick`.
pub(super) fn unless(id: Setting, pick: &'static str, def: SettingDef) -> SettingDef {
    any_of(&[Requires::not(id, pick)], def)
}

/// `def`, doing nothing while choice `id` is at `pick`, whatever else it
/// needs.
pub(super) fn and_unless(id: Setting, pick: &'static str, def: SettingDef) -> SettingDef {
    SettingDef {
        also: vec![Requires::not(id, pick)],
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
        let Some(needed) = schema.iter().find(|d| d.id == id) else {
            return true;
        };
        if waits(schema, settings, needed) {
            return false;
        }
        let default = needed.kind.default_value();
        let pick = settings.get(id).unwrap_or(&default).as_str();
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
    use crate::prices::{Part, Seller};
    use crate::settings::Setting;

    /// A pick of a reward for Link's Pocket plays as Off while each boss
    /// keeps its own: no word, and no randomizer by itself.
    #[test]
    fn a_pick_that_waits_plays_as_its_setting_s_base() {
        let words = |rewards: &str, pocket: &str| {
            let settings = Settings::from([
                (Setting::DungeonRewards, rewards.into()),
                (Setting::LinksPocket, pocket.into()),
            ]);
            (toggles_on(&settings), randomized(&settings))
        };
        for (pick, word) in [
            ("stone-or-medallion", POCKET_REWARD),
            ("stone", POCKET_STONE),
            ("medallion", POCKET_MEDALLION),
        ] {
            let (on, moved) = words("vanilla", pick);
            assert!(
                on.contains("links-pocket=off") && !on.contains(word),
                "{pick}"
            );
            assert!(!moved, "{pick}");
            for rewards in ["bosses", "anywhere"] {
                assert!(words(rewards, pick).0.contains(word), "{rewards} {pick}");
            }
        }
        let (on, moved) = words("vanilla", "anything");
        assert!(on.contains(POCKET_ANYTHING) && moved);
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
        let freed = choice_id(GerudoFortress::Freed);
        let vanilla = choice_id(Beans::Vanilla);
        let off = choice_id(DungeonEntrances::Off);
        assert_eq!(choice_id(Scrubs::Off), SCRUBS_OFF_PICK);
        for (pick, word) in [(Frogs::HeartPieces, FROGS_HEARTS), (Frogs::All, FROGS_ALL)] {
            assert_eq!(value_word(Setting::Frogs, &choice_id(pick)), word);
        }
        let no_traps = choice_id(IceTraps::Off);
        // The enemy odds and each kind wait on enemies that shuffle.
        let drawn = Requires::not(Setting::Enemies, ENEMIES_VANILLA_PICK);
        let enemies: Vec<_> = (std::iter::once(Setting::EnemyOdds))
            .chain(crate::enemies::shuffle::FAMILIES.iter().map(|f| f.id))
            .collect();
        let (packs, needs): (Vec<_>, Vec<_>) =
            (needs.into_iter()).partition(|(id, _)| PACKS.contains(id));
        assert_eq!(
            packs,
            PACKS.map(|p| (p, Requires::is(Setting::PackSizes, CUSTOM_PICK)))
        );
        let (needs, tail) = needs.split_at(needs.len() - enemies.len());
        assert!(
            tail.iter()
                .zip(&enemies)
                .all(|((id, r), want)| id == want && *r == drawn)
        );
        let shuffled = [
            Requires::not(Setting::ShuffleDungeonEntrances, DUNGEON_ENTRANCES_OFF_PICK),
            Requires::on(Setting::ShuffleOverworldEntrances),
            Requires::not(Setting::ShuffleBossEntrances, BOSS_ENTRANCES_OFF_PICK),
            Requires::on(Setting::ShuffleInteriorEntrances),
            Requires::on(Setting::ShuffleGrottoEntrances),
        ];
        assert_eq!(
            needs,
            [
                (
                    Setting::TriforcePieces,
                    Requires::is(Setting::WinCondition, HUNT_PICK)
                ),
                (
                    Setting::TriforcePiecesNeeded,
                    Requires::is(Setting::WinCondition, HUNT_PICK)
                ),
                (
                    Setting::BridgeGoal,
                    Requires::is(Setting::RainbowBridge, CUSTOM_PICK)
                ),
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
                (
                    Setting::IceTrapNames,
                    Requires::not(Setting::IceTraps, ICE_TRAPS_OFF_PICK)
                ),
                (Setting::HundredTokenReward, Requires::on(Setting::NpcGifts)),
                (Setting::ShopSlots, Requires::on(Setting::Shopsanity)),
                (Setting::EarlyGranny, Requires::on(Setting::Merchants)),
                (
                    Setting::PlantBeans,
                    Requires::not(Setting::Beans, BEANS_VANILLA_PICK)
                ),
                (Setting::PlantBeans, Requires::holds(Item::MagicBeans)),
                (
                    Setting::GanonsBossKeyGoal,
                    Requires::is(Setting::GanonsBossKey, CUSTOM_PICK)
                ),
                (
                    Setting::FortressKeys,
                    Requires::not(Setting::GerudoFortress, FORTRESS_FREED_PICK)
                ),
                (Setting::BossRushChests, Requires::on(Setting::Chests)),
                (
                    Setting::HintDistribution,
                    Requires::not(Setting::Hints, HINTS_OFF_PICK)
                ),
                (
                    Setting::HintClarity,
                    Requires::not(Setting::Hints, HINTS_OFF_PICK)
                ),
                (
                    Setting::BarrenHints,
                    Requires::not(Setting::HintDistribution, THE_WAY_PICK)
                ),
                (Setting::EntranceHints, shuffled[0]),
                (Setting::EntranceHints, shuffled[1]),
                (
                    Setting::AltarHint,
                    Requires::is(Setting::DoorOfTime, DOOR_CLOSED_PICK)
                ),
                (Setting::MaskShopHint, Requires::on(Setting::NpcGifts)),
                (Setting::StoneBirdHint, Requires::on(Setting::Songs)),
            ]
        );
        assert_eq!(choice_id(Bridge::Custom), CUSTOM_PICK);
        assert_eq!(choice_id(WinCondition::TriforceHunt), HUNT_PICK);
        assert_eq!(choice_id(GanonsBossKey::Custom), CUSTOM_PICK);
        assert_eq!(choice_id(Enemies::Vanilla), ENEMIES_VANILLA_PICK);
        assert_eq!(choice_id(HintDistribution::TheWay), THE_WAY_PICK);
        assert_eq!(choice_id(BossEntrances::Off), BOSS_ENTRANCES_OFF_PICK);
        assert_eq!(choice_id(DoorOfTime::Closed), DOOR_CLOSED_PICK);
        assert_eq!(
            (
                freed.as_str(),
                vanilla.as_str(),
                off.as_str(),
                no_traps.as_str()
            ),
            (
                FORTRESS_FREED_PICK,
                BEANS_VANILLA_PICK,
                DUNGEON_ENTRANCES_OFF_PICK,
                ICE_TRAPS_OFF_PICK
            )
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
        let scrubs = Requires::not(Setting::Scrubs, SCRUBS_OFF_PICK);
        assert_eq!(needs(mode(Seller::Scrub)), [scrubs]);
        assert_eq!(
            needs(mode(Seller::Merchant)),
            [
                Requires::on(Setting::Merchants),
                Requires::not(Setting::Beans, BEANS_VANILLA_PICK)
            ]
        );
        assert!(needs(mode(Seller::Fairy)).is_empty());
        let fixed = Seller::Shop.id(Part::Fixed);
        assert_eq!(needs(fixed), [Requires::is(mode(Seller::Shop), "fixed")]);
        let low = Seller::Scrub.id(Part::Low);
        assert_eq!(needs(low), [Requires::is(mode(Seller::Scrub), "range")]);
        let giant = Seller::Merchant.id(Part::WeightGiant);
        assert_eq!(
            needs(giant),
            [Requires::is(mode(Seller::Merchant), "by-wallet")]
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
