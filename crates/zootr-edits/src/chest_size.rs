//! What size each chest takes. Matches contents makes a chest big when it
//! holds an item the seed needs, the boss key chest when it holds a boss
//! key or a key ring with one, and small otherwise. Keys and tokens stay small whatever logic
//! says: a seed holds many of each, and big chests for all of them would
//! hide the hint. With Chest Looks on, a Spiritual Stone, a medallion or a
//! boss's soul takes the boss key chest at every setting: its own look is
//! made of it.

use crate::beans;
use crate::checks::{self, Size};
use crate::copies::undropped;
use crate::foreign::{Foreign, Owner};
use crate::gifts::is_dungeon_reward;
use crate::keys::{self, KeyModes};
use crate::known::{ItemName, item};
use crate::settings::{ChestSize, NewGame, Setting};
use crate::souls;

/// The size a chest of `size` dropping `drop` takes in `new_game`'s seed.
pub fn resized(new_game: &NewGame, foreign: &[Foreign], size: Size, drop: &ItemName) -> Size {
    if new_game.on.has(Setting::ChestLooks) && is_ornate(foreign, drop) {
        return Size::Boss;
    }
    match new_game.chest_size {
        ChestSize::Vanilla => size,
        ChestSize::Small => checks::shrunk(size, drop),
        ChestSize::Matches => of(new_game, foreign, drop),
        ChestSize::Big => match size {
            Size::Small => Size::Big,
            other => other,
        },
    }
}

/// Whether `drop` is a Spiritual Stone, a medallion, a boss's soul or a
/// trap passing for one.
fn is_ornate(foreign: &[Foreign], drop: &ItemName) -> bool {
    let ornate = |item| is_dungeon_reward(item) || souls::is_soul(item);
    matches!(standing(foreign, drop), Standing::Own(item) if ornate(item))
}

/// Whose item a chest holds, as its looks and size tell.
pub(crate) enum Standing<'a> {
    Own(&'a ItemName),
    /// Another player's, and whether Archipelago classes it progression.
    Theirs {
        progression: bool,
    },
}

/// Whose `item` is, one a chest drops. A trap stands as what it passes
/// for, and an item dropped under another name as the one dealt, which is
/// what `major` holds.
pub(crate) fn standing<'a>(foreign: &'a [Foreign], item: &'a ItemName) -> Standing<'a> {
    let Some(copy) = foreign.iter().find(|f| f.actor == item) else {
        return Standing::Own(beans::dealt(undropped(item)));
    };
    match copy.owner {
        Owner::Trap { .. } => standing(foreign, &copy.shows),
        Owner::Player { progression, .. } => Standing::Theirs { progression },
    }
}

/// The size a chest holding `item` takes when its size matches it. A trap
/// takes the size of what it passes for, and another player's item is big
/// when Archipelago classes it progression.
pub fn of(new_game: &NewGame, foreign: &[Foreign], item: &ItemName) -> Size {
    let item = match standing(foreign, item) {
        Standing::Own(item) => item,
        Standing::Theirs { progression } => return big_if(progression),
    };
    if KeyModes::of(new_game).gives_boss(item) {
        Size::Boss
    } else if keys::is_small(item) || item == item::TOKEN_GOLD {
        Size::Small
    } else {
        big_if(new_game.major.contains(item))
    }
}

fn big_if(major: bool) -> Size {
    match major {
        true => Size::Big,
        false => Size::Small,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::chest_drop;
    use crate::dungeon::Dungeon;
    use crate::foreign::Foreign;
    use crate::known::ours::name;
    use crate::living;
    use crate::settings::{BossKeys, DungeonKeys, KeyRings, Words};

    fn copy(actor: &str, shows: &ItemName, owner: Owner) -> Foreign {
        Foreign {
            actor: ItemName::of(actor),
            shows: *shows,
            model: None,
            owner,
        }
    }

    fn player(progression: bool) -> Owner {
        Owner::Player {
            item: "Fake Item".into(),
            player: "FakePlayer".into(),
            progression,
        }
    }

    fn seed() -> (NewGame, Vec<Foreign>) {
        let needed = [item::HOOKSHOT, item::TOKEN_GOLD, keys::SMALL, keys::BOSS];
        let trap = Owner::Trap {
            label: "Fake".into(),
            trick: crate::ice_traps::Trick::PLAIN,
        };
        let new_game = NewGame {
            chest_size: ChestSize::Matches,
            major: needed.map(|i| *i).into(),
            ..NewGame::default()
        };
        let foreign = vec![
            copy("FakeTrap_Hook", item::HOOKSHOT, trap.clone()),
            copy("FakeTrap_Rupee", item::T_BOX_RUPEE_RED, trap),
            copy("FakeCopy_Prog", item::HOOKSHOT, player(true)),
            copy("FakeCopy_Fill", item::HOOKSHOT, player(false)),
        ];
        (new_game, foreign)
    }

    #[test]
    fn each_class_takes_its_size() {
        needs_names!();
        let (seed, foreign) = seed();
        let size = |i: &str| of(&seed, &foreign, &ItemName::of(i));
        assert_eq!(size(item::HOOKSHOT), Size::Big, "needed");
        assert_eq!(size(item::T_BOX_RUPEE_RED), Size::Small, "not needed");
        assert_eq!(
            size(item::TOKEN_GOLD),
            Size::Small,
            "a token, though needed"
        );
        assert_eq!(size(keys::SMALL), Size::Small, "a small key, though needed");
        assert_eq!(
            size(&keys::ring(Dungeon::ForestTemple)),
            Size::Small,
            "a key ring"
        );
        assert_eq!(size(&keys::fortress()), Size::Small, "a Fortress key copy");
        assert_eq!(size(keys::BOSS), Size::Boss);
        assert_eq!(
            size(&keys::boss_copy(Dungeon::ForestTemple)),
            Size::Boss,
            "a boss key copy"
        );
    }

    /// A chest drops some items under another name (`chest_drop`, the
    /// bean's pack), which `major` doesn't hold.
    #[test]
    fn an_item_dropped_under_another_name_is_still_needed() {
        needs_names!();
        let renamed = [
            item::STONE_FOREST,
            item::MEDAL_LIGHT,
            item::WEAPON_SWORD_MASTER,
            item::MAGIC_BEAN,
        ];
        let seed = NewGame {
            major: renamed.map(|i| *i).into(),
            ..NewGame::default()
        };
        for item in renamed {
            let drop = chest_drop(beans::given(item));
            assert_ne!(drop, *item, "it takes another name");
            assert_eq!(of(&seed, &[], &drop), Size::Big, "{drop}");
            let unneeded = of(&NewGame::default(), &[], &drop);
            assert_eq!(unneeded, Size::Small, "{drop}");
        }
    }

    #[test]
    fn a_ring_with_a_boss_key_takes_the_boss_key_s_size() {
        needs_names!();
        let new_game = NewGame {
            keys: DungeonKeys::Anywhere,
            key_rings: KeyRings::On,
            boss_keys: BossKeys::Rings,
            ..NewGame::default()
        };
        let size = |d| of(&new_game, &[], &keys::ring(d));
        assert_eq!(size(Dungeon::ForestTemple), Size::Boss);
        // One has no boss key, the other's isn't on its ring.
        assert_eq!(size(Dungeon::BottomOfTheWell), Size::Small);
        assert_eq!(size(Dungeon::GanonsCastle), Size::Small);
    }

    #[test]
    fn a_trap_takes_its_disguise_s_size_and_ap_items_their_class_s() {
        needs_names!();
        let (seed, foreign) = seed();
        assert_eq!(
            of(&seed, &foreign, &ItemName::of("FakeTrap_Hook")),
            Size::Big
        );
        assert_eq!(
            of(&seed, &foreign, &ItemName::of("FakeTrap_Rupee")),
            Size::Small
        );
        assert_eq!(
            of(&seed, &foreign, &ItemName::of("FakeCopy_Prog")),
            Size::Big
        );
        assert_eq!(
            of(&seed, &foreign, &ItemName::of("FakeCopy_Fill")),
            Size::Small
        );
    }

    #[test]
    fn a_reward_or_a_boss_s_soul_takes_the_boss_key_chest_at_every_size_with_looks_on() {
        needs_names!();
        let trap = Owner::Trap {
            label: "Fake".into(),
            trick: crate::ice_traps::Trick::PLAIN,
        };
        let foreign = [copy("FakeTrap_Medal", item::MEDAL_LIGHT, trap)];
        let trap = ItemName::of("FakeTrap_Medal");
        for chest_size in [
            ChestSize::Vanilla,
            ChestSize::Small,
            ChestSize::Matches,
            ChestSize::Big,
        ] {
            let off = NewGame {
                chest_size,
                ..NewGame::default()
            };
            let on = NewGame {
                on: Words::of([Setting::ChestLooks]),
                ..off.clone()
            };
            for drop in [chest_drop(item::STONE_WATER), trap, *name::SOUL_GOHMA] {
                let size = |new_game| resized(new_game, &foreign, Size::Small, &drop);
                assert_eq!(size(&on), Size::Boss, "{drop}");
                assert_ne!(size(&off), Size::Boss, "{drop}");
            }
            for drop in [item::T_BOX_RUPEE_RED, living::SOULS[0].actor] {
                let size = |new_game| resized(new_game, &foreign, Size::Small, drop);
                assert_eq!(size(&on), size(&off), "{drop}");
            }
        }
    }

    #[test]
    fn only_matches_contents_reads_the_drop() {
        needs_names!();
        let (mut seed, foreign) = seed();
        let hookshot = item::HOOKSHOT;
        assert_eq!(resized(&seed, &foreign, Size::Small, hookshot), Size::Big);
        seed.chest_size = ChestSize::Small;
        assert_eq!(resized(&seed, &foreign, Size::Big, hookshot), Size::Small);
        assert_eq!(resized(&seed, &foreign, Size::Boss, hookshot), Size::Boss);
        seed.chest_size = ChestSize::Big;
        assert_eq!(resized(&seed, &foreign, Size::Small, hookshot), Size::Big);
        assert_eq!(resized(&seed, &foreign, Size::Boss, hookshot), Size::Boss);
        seed.chest_size = ChestSize::Vanilla;
        assert_eq!(resized(&seed, &foreign, Size::Small, hookshot), Size::Small);
    }
}
