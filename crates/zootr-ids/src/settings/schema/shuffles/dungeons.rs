//! The Dungeons section: what bosses and dungeons give, and where keys land.

use crate::settings::{
    self, BossKeys, DungeonKeys, DungeonRewards, FortressKeys, GerudoFortress, KeyRings,
    MapsCompasses, Place, Requires, Role, Setting, SettingDef, SilverRupees, place, schema,
};

use super::SHUFFLES_GROUP;

pub(crate) const DUNGEONS_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "Dungeons",
    "What bosses and dungeons give, and where keys can land",
);

/// What dungeons give, in the order the panel shows them.
pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        schema::base(
            settings::choice(
                Setting::DungeonRewards,
                DUNGEONS_PLACE,
                "Dungeon Rewards",
                "Where the three Spiritual Stones and six medallions are. With Vanilla each boss gives its own, in the scene after the fight, and Rauru gives Light. With Bosses the nine are shuffled among the eight bosses and Rauru. With Anywhere each turns up at any check, and the bosses and Rauru can give any item",
                DungeonRewards::label,
            ),
            DungeonRewards::Vanilla,
        )
        .all_at(DungeonRewards::Anywhere),
        settings::choice(
            Setting::MapsCompasses,
            DUNGEONS_PLACE,
            "Maps and Compasses",
            "Each dungeon's map and compass, as copies that mark their own dungeon wherever Link finds them. Keys stay where they are. With Vanilla each stays in the chest that held it. With Start with them Link holds all 20 from the start, and the 20 chests that held them become checks, each adding the Starting Item Filler to the pool. With Own Dungeon each copy turns up at a check in its own dungeon. With Any Dungeon each copy turns up at a check in any dungeon. With Overworld each copy turns up at a check outside every dungeon. With Anywhere each copy turns up at any check. With any shuffled pick the 20 copies join the pool and their chests become checks",
            MapsCompasses::label,
        )
        .all_at(MapsCompasses::Anywhere),
        settings::toggle(
            Setting::BossHearts,
            DUNGEONS_PLACE,
            "Boss Heart Containers",
            "The heart container each of the eight bosses leaves behind is a check",
        ),
        schema::picks_need(
            settings::choice(
                Setting::Keys,
                DUNGEONS_PLACE,
                "Small Keys",
                "Where each dungeon's small keys are. With Vanilla each stays in the chest that held it. With Start with them Link holds every dungeon's from the start. With Own Dungeon, which waits on Chests, each turns up at a check inside its own dungeon, and every check there stays in reach whatever order Link spends the keys in. A dungeon's checks are the ones only its entrance reaches, so the two chests on the Colossus's hands are the Spirit Temple's. With Anywhere each turns up at any check, its own dungeon's included. With any pick but Vanilla the chests that held them become checks, with Start with them each adding the Key Filler to the pool. The two keys lying in the open stay where they are. Ganon's Castle's boss key goes with the small keys, its chest included, unless a Ganon's Boss Key goal gives it",
                DungeonKeys::label,
            ),
            &[Requires::on(Setting::Chests)],
            |pick: DungeonKeys| pick == DungeonKeys::OwnDungeon,
        )
        .all_at(DungeonKeys::Anywhere),
        key_rings_def(),
        settings::any_of(
            &[KeyRings::Off, KeyRings::Random].map(Requires::is),
            settings::toggle(
                Setting::SpareSmallKeys,
                DUNGEONS_PLACE,
                "Spare Small Keys",
                "The Water Temple and the Spirit Temple each hold one small key more than they have locked doors, where their keys come one at a time. A key of theirs can then turn up at any check inside, the ones behind every locked door included, and Link ends each with a key over. Each spare takes a junk item's place",
            ),
        ),
        boss_keys_def(),
        settings::unless(
            GerudoFortress::Freed,
            settings::choice(
                Setting::FortressKeys,
                DUNGEONS_PLACE,
                "Fortress Keys",
                "One Gerudo Fortress key for each cell left jailed: four with Normal, one with Fast, none with Freed. With Start, Link holds them from the start, so every cell opens whatever the thieves drop. With Key rings, one ring opens every jailed cell. With Keysanity, each key comes on its own. With Rings or Keysanity, the seed rolls which. The ring or keys turn up at a random check, anywhere. Except with Vanilla, the keys the thieves carry become checks",
                FortressKeys::label,
            ),
        )
        .all_at(FortressKeys::Singles),
        schema::base(
            settings::choice(
                Setting::SilverRupees,
                DUNGEONS_PLACE,
                "Silver Rupees",
                "With Shuffled, each of the 85 silver rupees is an item in the pool, and the spot where one lay holds whatever the seed puts there. A puzzle's door opens once Link holds all 5 of its rupees, wherever he found them. With Pouches, each puzzle's 5 rupees come together in one pouch. With Shuffled or Pouches, each puzzle rolls its own from the seed: its 5 rupees come one at a time, or in one pouch",
                SilverRupees::label,
            ),
            SilverRupees::Vanilla,
        )
        .all_at(SilverRupees::Shuffled),
    ]
}

/// Key Rings, which does nothing until small keys are shuffled: its other
/// picks play as Off.
fn key_rings_def() -> SettingDef {
    let shuffled = [DungeonKeys::OwnDungeon, DungeonKeys::Anywhere].map(Requires::is);
    let def = schema::base(
        settings::choice(
            Setting::KeyRings,
            DUNGEONS_PLACE,
            "Key Rings",
            "With On, each dungeon's small keys come as one ring that opens all its small-key doors, and one of the chests that held them brings it. With Off, each small key comes on its own. With Random, each dungeon rolls its own from the seed: its small keys come as one ring, or one at a time. Rings land where Small Keys says, which has to be Own Dungeon or Anywhere",
            KeyRings::label,
        ),
        KeyRings::Off,
    );
    let picks = |pick: KeyRings| pick != KeyRings::Off;
    settings::any_of(&shuffled, schema::picks_need(def, &shuffled, picks)).all_at(KeyRings::Off)
}

/// Boss Keys, whose pick of the key rings waits until small keys come as
/// rings, in every dungeon or in some, and whose own dungeon waits on
/// chests to land in.
fn boss_keys_def() -> SettingDef {
    let def = schema::base(
        settings::choice(
            Setting::BossKeys,
            DUNGEONS_PLACE,
            "Boss Keys",
            "The boss keys of the Forest, Fire, Water, Shadow and Spirit Temples. With Vanilla each stays in the chest that held it. With Start with them Link holds them from the start. With Own Dungeon, which waits on Chests, each turns up at a check inside its own dungeon. With Anywhere each turns up at any check, its own dungeon's included. With On Keyrings, which waits on Key Rings at On or Random, a dungeon's key ring holds its boss key too. With Key Rings at Random, a boss key might not be on a key ring: a dungeon whose small keys come one at a time has no ring, so its boss key lands on its own where Small Keys says. With any pick but Vanilla the five chests that held them become checks, with Start with them each adding the Key Filler to the pool. Ganon's Castle's boss key has a row of its own, Ganon's Boss Key",
            BossKeys::label,
        ),
        BossKeys::Vanilla,
    );
    let rings = [KeyRings::On, KeyRings::Random].map(Requires::is);
    let def = schema::picks_need(def, &rings, |pick: BossKeys| pick == BossKeys::Rings);
    let chests = [Requires::on(Setting::Chests)];
    schema::picks_need(def, &chests, |pick: BossKeys| pick == BossKeys::OwnDungeon)
        .all_at(BossKeys::Anywhere)
}
