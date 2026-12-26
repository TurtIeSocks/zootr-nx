//! The options that change no row of the export, so it builds no seed for
//! them: the world rolls what some pick, and only the app reads the rest.

use super::options::offered;
use crate::prices::{Part, Seller};
use crate::settings::{FILLERS, Kind, PACKS, Setting, def};

/// The entrance settings that only pick what the world rolls: the pools
/// it rolls the doors in (the door table holds every door's ways either
/// way), and whether it rolls the starts (the spawn table holds them all)
/// and where the warp songs and owls land (the warp table does).
const WORLD_ROLLS: [Setting; 8] = [
    Setting::ShuffleOverworldEntrances,
    Setting::ShuffleInteriorEntrances,
    Setting::ShuffleGrottoEntrances,
    Setting::MixedEntrancePools,
    Setting::DecoupledEntrances,
    Setting::ShuffleSpawns,
    Setting::ShuffleWarpSongs,
    Setting::ShuffleOwlDrops,
];

/// The settings only the app reads, as it makes the seed: how hard the
/// fights are, what drops, and what ammo Link can't use gives. Neither a
/// rule nor the pool reads one, and the suite holds each to that. Ruto in
/// Jabu-Jabu's two children ([`super::options::turns_on`]) answer the
/// rules for it, and no rule asks for the flags it sets itself.
const APP_READS: [Setting; 23] = [
    Setting::RutoInJabu,
    Setting::OneHitKo,
    Setting::DamageMultiplier,
    Setting::EnemyHealth,
    Setting::EnemySpeed,
    Setting::DropSizes,
    Setting::DropBombs,
    Setting::DropBombchus,
    Setting::DropArrows,
    Setting::DropNuts,
    Setting::DropSticks,
    Setting::BreakableDrops,
    Setting::BreakableDropHearts,
    Setting::BreakableDropMagic,
    Setting::BreakableDropAmmo,
    Setting::BreakableDropRupees,
    Setting::EnemyDrops,
    Setting::EnemyDropHearts,
    Setting::EnemyDropMagic,
    Setting::EnemyDropAmmo,
    Setting::EnemyDropRupees,
    Setting::UnusableAmmo,
    Setting::StandInRupee,
];

/// What the gossip stones say. The world picks the items and the barren
/// areas once every slot's items are placed, and the app words them and
/// adds the doors.
const STONES: [Setting; 4] = [
    Setting::HintDistribution,
    Setting::HintClarity,
    Setting::BarrenHints,
    Setting::EntranceHints,
];

/// What the pool's rows turn into: the world deals the rows as every
/// option but these leaves them, then sizes the packs, fills each source's
/// slots with its pick and trades rupees for ammo itself, as the app's deal
/// does. What a Custom pack gives, only the app reads. A hunt's two numbers
/// are counts the rows and the win name, which the world looks up.
fn world_deals(id: Setting) -> bool {
    let counts = [
        Setting::PackSizes,
        Setting::RupeesForAmmo,
        Setting::TriforcePieces,
        Setting::TriforcePiecesNeeded,
    ];
    counts.contains(&id) || PACKS.contains(&id) || FILLERS.contains(&id)
}

/// Whether setting `id` changes no row of the export, so it builds no seed
/// for it: a price block's, which each player's world rolls its prices
/// from (a priced check's wallet is a word naming its price's tier), one of
/// [`WORLD_ROLLS`], one of [`STONES`], one the world deals by, or one only
/// the app reads.
pub fn changes_no_row(id: Setting) -> bool {
    let listed = [&WORLD_ROLLS[..], &APP_READS, &STONES].concat();
    listed.contains(&id) || world_deals(id) || price_settings().any(|s| s == id)
}

/// Each setting that neither a rule nor the pool reads, off its default: a
/// toggle turned over, a choice at its last offered pick, a number at its
/// far end.
pub fn app_reads_off() -> impl Iterator<Item = (Setting, serde_json::Value)> {
    APP_READS.iter().chain(&STONES).filter_map(|&id| {
        let kind = &def(id).kind;
        let first = kind.default_value();
        let values: Vec<serde_json::Value> = match kind {
            Kind::Toggle { default } => vec![(!default).into()],
            Kind::Choice { .. } => offered(id, kind).map(|o| o.id.clone().into()).collect(),
            Kind::Number { min, max, .. } => vec![(*min).into(), (*max).into()],
            Kind::Inventory { .. } | Kind::Goal { .. } => vec![],
        };
        Some((id, values.into_iter().rfind(|v| *v != first)?))
    })
}

/// Every price block's settings, which only the world's draw reads.
pub fn price_settings() -> impl Iterator<Item = Setting> {
    (Seller::ALL.iter()).flat_map(|s| Part::ALL.iter().map(|p| s.id(*p)))
}
