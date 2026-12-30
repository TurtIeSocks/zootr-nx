//! Checks Link gets from one spot, without walking nearer.

use oot_api::Check;
use zootr_game::warp::LIFT;

/// Biggoron sits over the edge: a landing beside him falls off the mountain.
const BEFORE_BIGGORON: [f32; 3] = [9.5, 208.0, -134.0];

/// The Water Trial's doorway its Freezards wait on.
const FREEZARDS: [f32; 3] = [44.5, 99.5, -21.0];

/// The stone in the Scarecrow Room's lava. The mesh takes the lava round it
/// for floor.
const IN_THE_LAVA: [f32; 3] = [33.0, 191.5, 7.5];

/// Where Link stands for each, on its floor. All found on the other machine,
/// 2026-12-30.
const STANDS: [(Check, [f32; 3]); 18] = [
    // The middle of what starts his lesson is by the Spirit Temple's door,
    // and a warp there goes in.
    (Check::ColossusSheikAtColossus, [-156.0, 95.4, 10.3]),
    // It lifts only from head on, and a warp beside it lands inside.
    (
        Check::GanonsCastleShadowTrialGoldRock,
        [42.8, 103.9, -105.6],
    ),
    // His carpet floats off the pier, over sand that swallows Link.
    (Check::WastelandBombchuSalesman, [37.9, 90.5, 59.5]),
    (Check::DMTBiggoron, BEFORE_BIGGORON),
    (Check::DMTTradeBrokenSword, BEFORE_BIGGORON),
    (Check::DMTTradeEyedrops, BEFORE_BIGGORON),
    // By the tablet, with the water low. It hangs 18 m over that.
    (Check::WaterTemple3FGSCentralPillar, [-7.0, 107.5, -7.5]),
    // Its floor is an illusion up to 3 m in front.
    (
        Check::ShadowTempleB2EarlySilverRupeeRoomSign,
        [97.1, 86.3, -36.7],
    ),
    // Coming from its other sides, he breaks the pot beside it too.
    (Check::KakNearPotionShopAdultPot1, [-43.3, 106.4, 13.5]),
    // A metre in front is inside its base.
    (Check::SpiritTemple1FLobbySign1, [3.7, 100.8, -11.7]),
    // They come out only once Link is in the room's west doorway.
    (Check::GanonsCastleWaterTrialFreezard1, FREEZARDS),
    (Check::GanonsCastleWaterTrialFreezard2, FREEZARDS),
    // Only this side is open for a roll.
    (Check::HFNearMarketCrate, [-49.7, 146.4, 13.5]),
    (Check::FireTemple5FScarecrowRoomRedBubble1, IN_THE_LAVA),
    (Check::FireTemple5FScarecrowRoomRedBubble2, IN_THE_LAVA),
    (Check::FireTemple5FScarecrowRoomRedBubble3, IN_THE_LAVA),
    (Check::FireTemple5FScarecrowRoomRedBubble4, IN_THE_LAVA),
    // It hangs over the Beamos and another rupee, and he'd land on both.
    (
        Check::GanonsCastleSpiritTrialArmosRoomSilverRupee4,
        [-25.8, 103.9, 15.6],
    ),
];

/// Where Link lands to use the check with this hash, when only that will do.
pub(in crate::sweep) fn at(hash: u64) -> Option<[f32; 3]> {
    (STANDS.iter())
        .find(|(check, _)| check.hash() == hash)
        .map(|&(_, [x, y, z])| [x, y + LIFT, z])
}

/// Checks whose drop or pickup is up where only the Longshot fetches it.
const HOOKED: [Check; 2] = [
    Check::WaterTemple3FGSCentralPillar,
    Check::GanonsCastleSpiritTrialArmosRoomSilverRupee4,
];

/// Whether the Longshot fetches what the check with this hash gives.
pub(in crate::sweep) fn hooked(hash: u64) -> bool {
    HOOKED.iter().any(|check| check.hash() == hash)
}

/// Where Link warps first on his way to a check: a warp sweeps him along a
/// straight line, and what it crosses takes him (other machine,
/// 2026-12-30).
const DETOURS: [(Check, [f32; 3]); 2] = [
    // Back out of the Deku Tree's door.
    (Check::DekuTreeB2QueenGohmaHeart, [0.2, 102.0, 10.0]),
    // The Lost Woods' wrong way out, to the Kokiri Forest.
    (Check::LWAboveTheaterChildButterfly, [24.0, 100.6, -24.0]),
];

/// Where Link warps before he goes to the check with this hash, if anywhere.
pub(in crate::sweep) fn by_way_of(hash: u64) -> Option<[f32; 3]> {
    (DETOURS.iter())
        .find(|(check, _)| check.hash() == hash)
        .map(|&(_, at)| at)
}
