//! The settings mixes the night's rounds go through, one a round.

use anyhow::{Context, Result};

use zootr_ids::settings::{
    At, Beans, ChestSize, DungeonKeys, DungeonRewards, Enemies, FortressKeys, Frogs, MapsCompasses,
    OpenForest, Scrubs, Setting, Settings,
};
use zootr_ids::starting;
use zootr_ids::vocab::Item;

/// What every round's seed has: the test seed rules, and no enemies in
/// the harness's way.
pub const BASE: [At; 5] = [
    At::On(Setting::SkipCutscenes),
    Enemies::None.at(),
    OpenForest::Open.at(),
    At::On(Setting::OpenForestAdult),
    At::On(Setting::KakarikoGate),
];

/// What every round's seed starts with, by the test seed rules.
pub(in crate::sweep) const START: [Item; 5] = [
    Item::KokiriSword,
    Item::DekuShield,
    Item::Slingshot,
    Item::BombBag,
    Item::FairyOcarina,
];

/// The settings mixes, one a round in turn, so a failure names its mix.
pub const MIXES: [(&str, &[At]); 5] = [
    ("chests", &[]),
    (
        "songs and gifts",
        &[
            At::On(Setting::Songs),
            At::On(Setting::NpcGifts),
            DungeonRewards::Anywhere.at(),
        ],
    ),
    (
        "scrubs and shops",
        &[Scrubs::All.at(), At::On(Setting::Shopsanity)],
    ),
    (
        "everything",
        &[
            At::On(Setting::Songs),
            Frogs::All.at(),
            At::On(Setting::NpcGifts),
            DungeonRewards::Anywhere.at(),
            Scrubs::All.at(),
            At::On(Setting::Shopsanity),
            MapsCompasses::Anywhere.at(),
            At::On(Setting::Freestanding),
            At::On(Setting::GoldSkulltulas),
            At::On(Setting::BossHearts),
            At::On(Setting::Pots),
            At::On(Setting::Crates),
            At::On(Setting::Rocks),
            At::On(Setting::Grass),
            At::On(Setting::TallGrass),
            At::On(Setting::FieldGrass),
            At::On(Setting::Bushes),
            At::On(Setting::Trees),
            At::On(Setting::Hives),
            At::On(Setting::Cows),
            At::On(Setting::Signs),
            At::On(Setting::Merchants),
            Beans::Shuffled.at(),
            At::On(Setting::PlantBeans),
            DungeonKeys::Start.at(),
            FortressKeys::Start.at(),
        ],
    ),
    // Every chest that comes in sizes as a big one, so a spot too tight
    // for one shows before chest size matching contents grows it.
    ("big chests", &[ChestSize::Big.at()]),
];

/// The settings of mix `i`.
pub fn mix(i: usize) -> (&'static str, Settings) {
    let (name, extra) = MIXES[i % MIXES.len()];
    let mut settings = Settings::new();
    (BASE.iter().chain(extra)).for_each(|&at| settings.choose(at));
    let start = starting::Start::of(&START);
    settings.set(Setting::StartInventory, &start);
    (name, settings)
}

/// The place in [`MIXES`] of the mix whose name starts with `name`.
pub fn pinned(name: &str) -> Result<usize> {
    let names = || MIXES.iter().map(|(n, _)| *n);
    names().position(|n| n.starts_with(name)).with_context(|| {
        format!(
            "no mix named {name}: {}",
            names().collect::<Vec<_>>().join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mix_keeps_the_test_seed_rules() {
        for i in 0..MIXES.len() {
            let (_, s) = mix(i);
            let mut ruled = s.clone();
            BASE.iter().for_each(|&at| ruled.choose(at));
            assert_eq!(ruled, s, "mix {i}");
        }
        assert_eq!(mix(0).0, mix(MIXES.len()).0, "the mixes go round");
        assert_eq!(mix(3).1.get(Setting::Scrubs), Some(&Scrubs::All.into()));
        assert_eq!(pinned("everything").unwrap(), 3);
        assert!(pinned("nothing").is_err());
    }

    #[test]
    fn every_mix_entry_is_a_setting_the_cli_takes() {
        let entries = MIXES
            .iter()
            .flat_map(|(_, extra)| BASE.iter().chain(*extra));
        for entry in entries {
            let arg = match entry {
                At::On(id) => format!("{id}=true"),
                other => other.to_string(),
            };
            zootr_services::asked::setting(&arg).unwrap();
        }
    }
}
