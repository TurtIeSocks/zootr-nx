//! What a setting waits on: the toggles and picks it does nothing without.

use serde::Serialize;
use serde_json::Value;

use super::{SettingDef, Settings, words::is_on};
use crate::rules::vocab::Item;
use crate::starting;

/// What stands for a setting's id in [`Requires`] when what it needs is a
/// randomizer, whatever makes the game one ([`super::randomized`]).
pub(super) const RANDOMIZER: &str = "randomizer";

/// What a setting needs of another to do anything: toggle `id` on; with
/// `not`, choice `id` at any pick but that one; with `is`, at that one;
/// with `holds`, the starting inventory `id` holding that item.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Requires {
    pub id: &'static str,
    pub not: Option<&'static str>,
    pub is: Option<&'static str>,
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub holds: Option<Item>,
}

impl Requires {
    /// Toggle `id` on.
    pub const fn on(id: &'static str) -> Self {
        Self {
            id,
            not: None,
            is: None,
            holds: None,
        }
    }

    /// Choice `id` at any pick but `pick`.
    pub const fn not(id: &'static str, pick: &'static str) -> Self {
        Self {
            not: Some(pick),
            ..Self::on(id)
        }
    }

    /// Choice `id` at `pick`.
    pub const fn is(id: &'static str, pick: &'static str) -> Self {
        Self {
            is: Some(pick),
            ..Self::on(id)
        }
    }

    /// The starting inventory holding `item`.
    pub const fn holds(item: Item) -> Self {
        Self {
            holds: Some(item),
            ..Self::on(starting::SETTING)
        }
    }

    /// The value `id` must hold, when it's one: a toggle on, or a choice
    /// at the pick `is` names.
    pub fn value(self) -> Option<(&'static str, Value)> {
        match (self.not, self.is, self.holds) {
            (None, None, None) => Some((self.id, true.into())),
            (None, Some(pick), None) => Some((self.id, pick.into())),
            _ => None,
        }
    }
}

/// `def`, doing nothing unless toggle `id` is on.
pub(super) fn requires(id: &'static str, def: SettingDef) -> SettingDef {
    any_of(&[Requires::on(id)], def)
}

/// `def`, doing nothing while choice `id` is at `pick`.
pub(super) fn unless(id: &'static str, pick: &'static str, def: SettingDef) -> SettingDef {
    any_of(&[Requires::not(id, pick)], def)
}

/// `def`, doing nothing while choice `id` is at `pick`, whatever else it
/// needs.
pub(super) fn and_unless(id: &'static str, pick: &'static str, def: SettingDef) -> SettingDef {
    SettingDef {
        also: vec![Requires::not(id, pick)],
        ..def
    }
}

/// `def`, doing nothing outside a randomizer, whatever else it needs.
pub(super) fn in_randomizer(def: SettingDef) -> SettingDef {
    SettingDef {
        also: vec![Requires::on(RANDOMIZER)],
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
        if r.id == RANDOMIZER {
            return super::randomized_in(schema, settings);
        }
        let Some(needed) = schema.iter().find(|d| d.id == r.id) else {
            return true;
        };
        if waits(schema, settings, needed) {
            return false;
        }
        let default = needed.kind.default_value();
        let pick = settings.get(r.id).unwrap_or(&default).as_str();
        match (r.holds, r.not, r.is) {
            (Some(item), ..) => {
                starting::Start::from_settings(settings).is_ok_and(|s| s.holds(item))
            }
            (_, Some(not), _) => pick != Some(not),
            (.., Some(is)) => pick == Some(is),
            _ => is_on(schema, settings, r.id),
        }
    };
    !needs.is_empty() && !needs.iter().any(met)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::prices::{Part, Seller};

    /// A pick of a reward for Link's Pocket plays as Off while each boss
    /// keeps its own: no word, and no randomizer by itself.
    #[test]
    fn a_pick_that_waits_plays_as_its_setting_s_base() {
        let words = |rewards: &str, pocket: &str| {
            let settings = Settings::from([
                (DUNGEON_REWARDS.into(), rewards.into()),
                (LINKS_POCKET.into(), pocket.into()),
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
        let def = |id: &str| schema.iter().find(|d| d.id == id).unwrap();
        let needs: Vec<_> = (schema.iter())
            .flat_map(|d| d.requires.iter().map(|r| (d.id.as_str(), *r)))
            .collect();
        // The price blocks have their own test.
        let priced = |id: &str| {
            Seller::ALL
                .iter()
                .any(|s| Part::ALL.iter().any(|p| s.id(*p) == id))
        };
        let (blocks, needs): (Vec<_>, Vec<_>) = needs.into_iter().partition(|(id, _)| priced(id));
        assert!(!blocks.is_empty());
        let freed = choice_id(GerudoFortress::Freed);
        let vanilla = choice_id(Beans::Vanilla);
        let off = choice_id(DungeonEntrances::Off);
        assert_eq!(choice_id(Scrubs::Off), SCRUBS_OFF_PICK);
        for (pick, word) in [(Frogs::HeartPieces, FROGS_HEARTS), (Frogs::All, FROGS_ALL)] {
            assert_eq!(value_word(FROGS, &choice_id(pick)), word);
        }
        let no_traps = choice_id(IceTraps::Off);
        // The enemy odds and each kind wait on enemies that shuffle.
        let drawn = Requires::not(ENEMIES, ENEMIES_VANILLA_PICK);
        let enemies: Vec<_> = (std::iter::once(ENEMY_ODDS.to_owned()))
            .chain(crate::enemies::shuffle::FAMILIES.iter().map(|f| f.toggle()))
            .collect();
        let (packs, needs): (Vec<_>, Vec<_>) =
            (needs.into_iter()).partition(|(id, _)| PACKS.contains(id));
        assert_eq!(
            packs,
            PACKS.map(|p| (p, Requires::is(PACK_SIZES, CUSTOM_PICK)))
        );
        let (needs, tail) = needs.split_at(needs.len() - enemies.len());
        assert!(
            tail.iter()
                .zip(&enemies)
                .all(|((id, r), want)| id == want && *r == drawn)
        );
        let shuffled = [
            Requires::not(DUNGEON_ENTRANCES, DUNGEON_ENTRANCES_OFF_PICK),
            Requires::on(OVERWORLD_ENTRANCES),
            Requires::not(BOSS_ENTRANCES, BOSS_ENTRANCES_OFF_PICK),
            Requires::on(INTERIOR_ENTRANCES),
            Requires::on(GROTTO_ENTRANCES),
        ];
        assert_eq!(
            needs,
            [
                (TRIFORCE_PIECES, Requires::is(WIN_CONDITION, HUNT_PICK)),
                (
                    TRIFORCE_PIECES_NEEDED,
                    Requires::is(WIN_CONDITION, HUNT_PICK)
                ),
                (BRIDGE_GOAL, Requires::is(BRIDGE, CUSTOM_PICK)),
                (MIXED_ENTRANCES, shuffled[0]),
                (MIXED_ENTRANCES, shuffled[1]),
                (MIXED_ENTRANCES, shuffled[2]),
                (MIXED_ENTRANCES, shuffled[3]),
                (MIXED_ENTRANCES, shuffled[4]),
                (DECOUPLED_ENTRANCES, shuffled[0]),
                (DECOUPLED_ENTRANCES, shuffled[1]),
                (DECOUPLED_ENTRANCES, shuffled[2]),
                (DECOUPLED_ENTRANCES, shuffled[3]),
                (DECOUPLED_ENTRANCES, shuffled[4]),
                (ICE_TRAP_NAMES, Requires::not(ICE_TRAPS, ICE_TRAPS_OFF_PICK)),
                (HUNDRED_TOKENS, Requires::on(NPC_GIFTS)),
                (SHOP_SLOTS, Requires::on(SHOPS)),
                (EARLY_GRANNY, Requires::on(MERCHANTS)),
                (PLANT_BEANS, Requires::not(BEANS, BEANS_VANILLA_PICK)),
                (PLANT_BEANS, Requires::holds(Item::MagicBeans)),
                (
                    GANONS_BOSS_KEY_GOAL,
                    Requires::is(GANONS_BOSS_KEY, CUSTOM_PICK)
                ),
                (
                    FORTRESS_KEYS,
                    Requires::not(GERUDO_FORTRESS, FORTRESS_FREED_PICK)
                ),
                (BOSS_RUSH_CHESTS, Requires::on(CHESTS)),
                (HINT_DISTRIBUTION, Requires::not(HINTS, HINTS_OFF_PICK)),
                (HINT_CLARITY, Requires::not(HINTS, HINTS_OFF_PICK)),
                (BARREN_HINTS, Requires::not(HINT_DISTRIBUTION, THE_WAY_PICK)),
                (ENTRANCE_HINTS, shuffled[0]),
                (ENTRANCE_HINTS, shuffled[1]),
                (ALTAR, Requires::is(DOOR_OF_TIME, DOOR_CLOSED_PICK)),
                (MASK_SHOP, Requires::on(NPC_GIFTS)),
                (STONE_BIRD, Requires::on(SONGS)),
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
            match (r.not.or(r.is), r.holds, &def(r.id).kind) {
                (None, None, Kind::Toggle { .. }) => {}
                (Some(pick), None, Kind::Choice { options, .. }) => {
                    assert!(
                        options.iter().any(|o| o.id == pick),
                        "{} has no {pick}",
                        r.id
                    )
                }
                (None, Some(item), Kind::Inventory { .. }) => {
                    assert!(starting::startable(item.word()).is_ok(), "{item}")
                }
                _ => panic!("{} doesn't fit what needs it", r.id),
            }
        }
    }

    /// A price block's mode needs its seller, each number its mode, and
    /// Affordable a mode that rolls.
    #[test]
    fn a_price_block_shows_each_row_for_its_mode() {
        let schema = schema();
        let needs = |id: &str| schema.iter().find(|d| d.id == id).unwrap().requires.clone();
        let mode = |seller: Seller| seller.id(Part::Mode);
        let scrubs = Requires::not(SCRUBS, SCRUBS_OFF_PICK);
        assert_eq!(needs(mode(Seller::Scrub)), [scrubs]);
        assert_eq!(
            needs(mode(Seller::Merchant)),
            [
                Requires::on(MERCHANTS),
                Requires::not(BEANS, BEANS_VANILLA_PICK)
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
