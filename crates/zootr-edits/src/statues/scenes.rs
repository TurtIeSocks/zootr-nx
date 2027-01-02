//! What a scene does without its people. Most start from a box on the
//! floor or a mark to play at, which stands only once every soul the scene
//! needs is found, so it plays the next time Link comes by. A few start from
//! a flow or on a flag, and those ask the soul there.

use anyhow::{Context, Result, bail, ensure};
use oot_api::Placement;
use ounce_formats::{Byml, EventKind, Flowchart, Link};

use super::{beans, talks, waits};
use crate::flags::played_flag;
use crate::flows::{self, GAME_DATA, IS_BOOL, Model, Rewrites};
use crate::gamedata::{self, GameData, Op, got_flag};
use crate::known::ours::name;
use crate::known::{
    ActorName, EntryName, FlagName, FlowName, ItemName, actor, entry, field, flag, flow, scene,
};
use crate::settings::NewGame;
use crate::shows;

/// A placement a scene starts from.
struct Start {
    placement: Placement,
    /// Who the scene needs.
    souls: &'static [&'static ItemName],
    own: Own,
}

/// The gate a [`Start`] has in vanilla, whose negation it keeps.
enum Own {
    None,
    /// It stands, or doesn't, while this is on: only with the souls too.
    And(&'static FlagName),
    /// It stands, or doesn't, while this is on: without the souls too.
    OrMissing(&'static FlagName),
}

const fn at(placement: Placement, souls: &'static [&'static ItemName]) -> Start {
    Start {
        placement,
        souls,
        own: Own::None,
    }
}

/// The ice over adult King Zora. His gift comes from the hit that melts it,
/// so a hit spent on his statue would lose it.
const fn king_zoras_ice(placement: Placement) -> Start {
    Start {
        placement,
        souls: &[name::SOUL_KING_ZORA],
        own: Own::OrMissing(flag::SAGE_OF_WATER_IS_COMPLETED_EXP),
    }
}

/// A Great Fairy's mark, there until something else is played at it.
const fn fairy(placement: Placement) -> Start {
    Start {
        placement,
        souls: &[name::SOUL_GREAT_FAIRIES],
        own: Own::OrMissing(flag::FAIRY_FOUNTAIN_OCARINA_EVENT_OFF),
    }
}

/// Where the Scarecrow's Song calls Pierre, until he's there.
const fn pierre(placement: Placement, there: &'static FlagName) -> Start {
    Start {
        placement,
        souls: &[name::SOUL_PIERRE],
        own: Own::OrMissing(there),
    }
}

/// A drawbridge, shut for Zelda's escape: it stays down until she can.
const fn bridge(placement: Placement) -> Start {
    Start {
        placement,
        souls: &[name::SOUL_ZELDA],
        own: Own::And(flag::IS_HYRULE_FIELD_BRIDGE_CLOSE),
    }
}

const STARTS: [Start; 112] = [
    at(
        Placement::KFMidoAndSariaBox,
        &[name::SOUL_MIDO, name::SOUL_SARIA],
    ),
    at(Placement::LWSariaOnBridgeBox, &[name::SOUL_SARIA]),
    at(Placement::SFMSariaBox, &[name::SOUL_SARIA]),
    at(Placement::GCDaruniaBox, &[name::SOUL_DARUNIA]),
    at(Placement::JabuRutoBox, &[name::SOUL_RUTO]),
    at(Placement::WaterTempleRutoBox, &[name::SOUL_RUTO]),
    at(Placement::SpiritTempleNabooruBox, &[name::SOUL_NABOORU]),
    king_zoras_ice(Placement::ZDFrozenKingZoraIce),
    king_zoras_ice(Placement::ZDThawedKingZoraIce),
    at(Placement::ZDFrozenKingZoraMeltBox, &[name::SOUL_KING_ZORA]),
    at(Placement::ZDThawedKingZoraMeltBox, &[name::SOUL_KING_ZORA]),
    at(Placement::ZDFrozenKingZoraTalkBox, &[name::SOUL_KING_ZORA]),
    at(Placement::ZDThawedKingZoraTalkBox, &[name::SOUL_KING_ZORA]),
    at(
        Placement::KakWindmillChildSongSpot,
        &[name::SOUL_WINDMILL_MAN],
    ),
    at(
        Placement::KakWindmillAdultSongSpot,
        &[name::SOUL_WINDMILL_MAN],
    ),
    at(
        Placement::KakWindmillBurnedSongSpot,
        &[name::SOUL_WINDMILL_MAN],
    ),
    at(Placement::HCImpaWall, &[name::SOUL_IMPA]),
    at(Placement::HCImpaTurnBackBox, &[name::SOUL_IMPA]),
    at(Placement::HCImpaStopsLinkBox1, &[name::SOUL_IMPA]),
    at(Placement::HCImpaStopsLinkBox2, &[name::SOUL_IMPA]),
    at(Placement::HCImpaLaterBox, &[name::SOUL_IMPA]),
    at(Placement::HCMeetZeldaBox, &[name::SOUL_ZELDA]),
    at(Placement::HFZeldasEscapeBox, &[name::SOUL_ZELDA]),
    at(Placement::MarketLightArrowsBox, &[name::SOUL_ZELDA]),
    bridge(Placement::HFDrawbridgeDown),
    bridge(Placement::HFDrawbridgeUp),
    bridge(Placement::MarketDrawbridgeDown),
    at(Placement::MarketSheikAtTempleBox, &[name::SOUL_SHEIK]),
    at(Placement::SFMSheikInForestBox, &[name::SOUL_SHEIK]),
    at(Placement::DMCSheikInCraterBox, &[name::SOUL_SHEIK]),
    at(Placement::ColossusSheikChildBox, &[name::SOUL_SHEIK]),
    at(Placement::ColossusSheikAdultBox, &[name::SOUL_SHEIK]),
    fairy(Placement::HCGreatFairyMark),
    fairy(Placement::OGCGreatFairyMark),
    fairy(Placement::DMTGreatFairyChildMark),
    fairy(Placement::DMTGreatFairyAdultMark),
    fairy(Placement::DMCGreatFairyChildMark),
    fairy(Placement::DMCGreatFairyAdultMark),
    fairy(Placement::ZFGreatFairyChildMark),
    fairy(Placement::ZFGreatFairyAdultMark),
    fairy(Placement::ColossusGreatFairyChildMark),
    fairy(Placement::ColossusGreatFairyAdultMark),
    at(
        Placement::GVCarpenterBossStopsLinkBox,
        &[name::SOUL_CARPENTER_BOSS],
    ),
    at(Placement::DMTBiggoronTalkSpot, &[name::SOUL_BIGGORON]),
    at(Placement::DMTBiggoronRocksBox1, &[name::SOUL_BIGGORON]),
    at(Placement::DMTBiggoronRocksBox2, &[name::SOUL_BIGGORON]),
    at(Placement::LHLabDiveChildBox, &[name::SOUL_LAKE_SCIENTIST]),
    at(Placement::LHLabDiveAdultBox, &[name::SOUL_LAKE_SCIENTIST]),
    at(
        Placement::LWSkullKidOnStumpSongSpot,
        &[name::SOUL_STUMP_SKULL_KID],
    ),
    at(
        Placement::LWMemoryGameSongSpot,
        &[name::SOUL_OCARINA_SKULL_KIDS],
    ),
    at(
        Placement::LWMemoryGameTalkSpot,
        &[name::SOUL_OCARINA_SKULL_KIDS],
    ),
    // The box that plays the target's prize: no prize scene with no scrub.
    // The target too: its hits are counted until he resets them, so three on
    // his statue would play the prize from wherever Link next comes in.
    at(
        Placement::LWTargetPracticeBox,
        &[name::SOUL_LOST_WOODS_TARGET],
    ),
    at(
        Placement::LWTargetPracticeTarget,
        &[name::SOUL_LOST_WOODS_TARGET],
    ),
    at(Placement::ZRFrogsSongSpot, &[name::SOUL_FROGS]),
    at(Placement::MarketDogLadyAtHome, &[name::SOUL_DOG_LADY]),
    at(
        Placement::GCLinkTheGoronWallScene,
        &[name::SOUL_LINK_THE_GORON],
    ),
    at(
        Placement::MarketBombchuShopBombBox,
        &[name::SOUL_BOMBCHU_SHOPKEEPER],
    ),
    at(
        Placement::MarketBombchuShopBlueFireBox,
        &[name::SOUL_BOMBCHU_SHOPKEEPER],
    ),
    at(
        Placement::MarketBombchuShopDinsFireBox,
        &[name::SOUL_BOMBCHU_SHOPKEEPER],
    ),
    pierre(
        Placement::DMCPierreSpot1,
        flag::APPEAR_SCARECROW_DEATH_MOUNTAIN_CRATER_01,
    ),
    pierre(
        Placement::DMCPierreSpot2,
        flag::APPEAR_SCARECROW_DEATH_MOUNTAIN_CRATER_02,
    ),
    pierre(
        Placement::DodongosCavernPierreSpot1,
        flag::APPEAR_SCARECROW_DODONGO_CAVERN_01,
    ),
    pierre(
        Placement::DodongosCavernPierreSpot2,
        flag::APPEAR_SCARECROW_DODONGO_CAVERN_01,
    ),
    pierre(
        Placement::FireTemplePierreSpot1,
        flag::APPEAR_SCARECROW_FIRE_TEMPLE_01,
    ),
    pierre(
        Placement::FireTemplePierreSpot2,
        flag::APPEAR_SCARECROW_FIRE_TEMPLE_01,
    ),
    pierre(
        Placement::ForestTemplePierreSpot,
        flag::APPEAR_SCARECROW_FOREST_TEMPLE_01,
    ),
    pierre(
        Placement::GFPierreSpot,
        flag::APPEAR_SCARECROW_GERUDO_FORTRESS_01,
    ),
    pierre(
        Placement::GerudoTrainingGroundPierreSpot1,
        flag::APPEAR_SCARECROW_GERUDO_TRAINING_GROUND_01,
    ),
    pierre(
        Placement::GerudoTrainingGroundPierreSpot2,
        flag::APPEAR_SCARECROW_GERUDO_TRAINING_GROUND_01,
    ),
    pierre(
        Placement::GerudoTrainingGroundPierreSpot3,
        flag::APPEAR_SCARECROW_GERUDO_TRAINING_GROUND_01,
    ),
    pierre(
        Placement::LHPierreSpot1,
        flag::APPEAR_SCARECROW_LAKE_HYLIA_01,
    ),
    pierre(
        Placement::LHPierreSpot2,
        flag::APPEAR_SCARECROW_LAKE_HYLIA_02,
    ),
    pierre(
        Placement::LHPierreSpot3,
        flag::APPEAR_SCARECROW_LAKE_HYLIA_03,
    ),
    pierre(
        Placement::SFMPierreSpot1,
        flag::APPEAR_SCARECROW_SACRED_FOREST_MEADOW_01,
    ),
    pierre(
        Placement::SFMPierreSpot2,
        flag::APPEAR_SCARECROW_SACRED_FOREST_MEADOW_01,
    ),
    pierre(
        Placement::ShadowTemplePierreSpot1,
        flag::APPEAR_SCARECROW_SHADOW_TEMPLE_01,
    ),
    pierre(
        Placement::SpiritTemplePierreSpot1,
        flag::APPEAR_SCARECROW_SPIRIT_TEMPLE_01,
    ),
    pierre(
        Placement::SpiritTemplePierreSpot2,
        flag::APPEAR_SCARECROW_SPIRIT_TEMPLE_01,
    ),
    pierre(
        Placement::SpiritTemplePierreSpot3,
        flag::APPEAR_SCARECROW_SPIRIT_TEMPLE_01,
    ),
    pierre(
        Placement::WaterTemplePierreSpot,
        flag::APPEAR_SCARECROW_WATER_TEMPLE_01,
    ),
    pierre(
        Placement::ZFPierreSpot,
        flag::APPEAR_SCARECROW_ZORA_FOUNTAIN_01,
    ),
    at(Placement::ShadowTemplePierreSpot2, &[name::SOUL_PIERRE]),
    at(Placement::ShadowTemplePierreSpot3, &[name::SOUL_PIERRE]),
    at(Placement::GFCell1LockBox, &[name::SOUL_ICHIRO]),
    at(Placement::GFCell1ComeBackBox, &[name::SOUL_ICHIRO]),
    at(Placement::GFCell1WalkAwayBox, &[name::SOUL_ICHIRO]),
    at(Placement::GFCell2LockBox, &[name::SOUL_JIRO]),
    at(Placement::GFCell2ComeBackBox, &[name::SOUL_JIRO]),
    at(Placement::GFCell2WalkAwayBox, &[name::SOUL_JIRO]),
    at(Placement::GFCell3LockBox, &[name::SOUL_SABOORO]),
    at(Placement::GFCell3ComeBackBox, &[name::SOUL_SABOORO]),
    at(Placement::GFCell3WalkAwayBox, &[name::SOUL_SABOORO]),
    at(Placement::GFCell4LockBox, &[name::SOUL_SHIRO]),
    at(Placement::GFCell4ComeBackBox, &[name::SOUL_SHIRO]),
    at(Placement::GFCell4WalkAwayBox, &[name::SOUL_SHIRO]),
    at(Placement::GFCell4CallingBox, &[name::SOUL_SHIRO]),
    at(Placement::HFKaeporaByLakeHyliaScene, &[name::SOUL_KAEPORA]),
    at(
        Placement::HFKaeporaByGerudoValleyScene,
        &[name::SOUL_KAEPORA],
    ),
    at(Placement::HFKaeporaByCastleScene, &[name::SOUL_KAEPORA]),
    at(Placement::HFKaeporaOfDreamScene, &[name::SOUL_KAEPORA]),
    at(Placement::MarketKaeporaScene, &[name::SOUL_KAEPORA]),
    at(Placement::ZRKaeporaScene, &[name::SOUL_KAEPORA]),
    at(Placement::ZRKaeporaAfterZeldaScene, &[name::SOUL_KAEPORA]),
    at(Placement::KFKokiriAtExitBox, &[name::SOUL_EXIT_GUARD]),
    at(
        Placement::KFKokiri11StopsLinkBox,
        &[name::SOUL_SHOP_ROOF_KOKIRI],
    ),
    at(
        Placement::KFKokiri11LooksBox,
        &[name::SOUL_SHOP_ROOF_KOKIRI],
    ),
    at(Placement::KFKokiri10RockBox, &[name::SOUL_SHIELD_FAN]),
    at(Placement::KFKokiri10RockShortBox, &[name::SOUL_SHIELD_FAN]),
    at(Placement::GCGoron4DekuStickBox, &[name::SOUL_GORONS]),
    at(Placement::GCGoron4StolenStickBox, &[name::SOUL_GORONS]),
    at(Placement::ZDZora7RutoBox, &[name::SOUL_ZORAS]),
    at(Placement::ZDZora7KingBox, &[name::SOUL_ZORAS]),
];

/// Each scene's start that waits in `new_game`, and the souls it waits for.
fn starts(new_game: &NewGame) -> impl Iterator<Item = (&'static Start, Vec<&'static ItemName>)> {
    STARTS.iter().filter_map(|s| {
        let souls = s.souls.iter().copied().filter(|soul| waits(new_game, soul));
        let souls: Vec<_> = souls.collect();
        (!souls.is_empty()).then_some((s, souls))
    })
}

/// The flag `start` stands on, if one the game has says it all.
fn plain(start: &Start, souls: &[&ItemName]) -> Option<String> {
    match (&start.own, souls) {
        (Own::None, [soul]) => Some(got_flag(soul)),
        _ => None,
    }
}

fn gate(start: &Start) -> String {
    format!("Rando_SoulScene_{}", start.placement.hash())
}

/// The placement fields that hold each scene back.
pub fn fields(new_game: &NewGame) -> Vec<String> {
    starts(new_game)
        .map(|(s, souls)| {
            let on = plain(s, &souls).unwrap_or_else(|| gate(s));
            let hash = s.placement.hash();
            format!("{hash}.Presence.{}={on}", field::FLAG_NAME)
        })
        .collect()
}

/// The BoolExps those that take more than one flag stand on.
pub fn exps(new_game: &NewGame, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    let more = starts(new_game).filter(|(s, souls)| plain(s, souls).is_none());
    more.map(|(s, souls)| {
        let found = shows::all(souls.iter().map(|soul| shows::owned(soul.get())));
        let program = match s.own {
            Own::None => found,
            Own::And(flag) => shows::and(vec![Op::read(gd, flag)?], found),
            Own::OrMissing(flag) => shows::or(vec![Op::read(gd, flag)?], shows::not(found)),
        };
        Ok((gate(s), program))
    })
    .collect()
}

/// Sheik's Nocturne scene in Kakariko, which the village's arrival starts
/// on this flag.
pub fn game_data(root: &mut Byml, new_game: &NewGame) -> Result<()> {
    if !waits(new_game, name::SOUL_SHEIK) {
        return Ok(());
    }
    let mut also = shows::owned(name::SOUL_SHEIK.get());
    also.push(Op::And);
    gamedata::extend(
        root,
        flag::SAGE_OF_SHADOW_BURNING_EVENT_SHOULD_PLAYED,
        &also,
    )
}

/// A door shut at some hours, where its keeper speaks through it.
struct Door {
    flow: &'static FlowName,
    /// Where the door's refusal starts.
    entry: &'static EntryName,
    keeper: &'static ActorName,
    soul: &'static ItemName,
    /// How many lines he has there.
    lines: usize,
}

const fn door(keeper: &'static ActorName, soul: &'static ItemName) -> Door {
    Door {
        flow: keeper.flow(),
        entry: entry::CHECK_RESTRICTED_DOOR,
        keeper,
        soul,
        lines: 3,
    }
}

const DOORS: [Door; 7] = [
    Door {
        flow: flow::MINI_GAME_HIT_TARGET,
        ..door(
            actor::NPC_HYLIA_019_SHOP_CHILD,
            name::SOUL_SHOOTING_GALLERY_MAN,
        )
    },
    Door {
        flow: flow::MINI_GAME_SEQUENTIAL_CHOICE_TREASURE,
        ..door(actor::NPC_HYLIA_022_SHOP_CHILD, name::SOUL_CHEST_GAME_MAN)
    },
    door(
        actor::NPC_HYLIA_021_SHOP_CHILD,
        name::SOUL_BOMBCHU_SHOPKEEPER,
    ),
    // The fourth is for his bottle lesson, once it has begun.
    Door {
        lines: 4,
        ..door(
            actor::NPC_HYLIA_020_SHOP_CHILD,
            name::SOUL_POTION_SHOPKEEPER,
        )
    },
    Door {
        entry: entry::CHECK_RESTRICTED_DOOR_ADULT,
        ..door(
            actor::NPC_HYLIA_020_SHOP_ADULT,
            name::SOUL_POTION_SHOPKEEPER,
        )
    },
    door(
        actor::NPC_HYLIA_018_SHOP_CHILD,
        name::SOUL_BAZAAR_SHOPKEEPER,
    ),
    door(
        actor::NPC_HYLIA_018_SHOP_ADULT,
        name::SOUL_BAZAAR_SHOPKEEPER,
    ),
];

/// Someone with a part in a scene of others', which goes on without them.
struct Other {
    flow: &'static FlowName,
    person: &'static ActorName,
    soul: &'static ItemName,
    parts: usize,
}

const fn other(
    flow: &'static FlowName,
    person: &'static ActorName,
    soul: &'static ItemName,
    parts: usize,
) -> Other {
    Other {
        flow,
        person,
        soul,
        parts,
    }
}

const OTHERS: [Other; 11] = [
    // The pupil in the domain has the diving Zora join in.
    other(
        actor::NPC_ZORA_002.flow(),
        actor::NPC_ZORA_001,
        name::SOUL_DIVING_ZORA,
        3,
    ),
    // Epona's Song to the fortress's cow brings the archery's Gerudo.
    other(
        actor::ANIMAL_COW.flow(),
        actor::NPC_GERUDO_008,
        name::SOUL_ARCHERY_GERUDO,
        1,
    ),
    // The windmill man's storm wakes them.
    other(
        actor::NPC_HYLIA_009_CHILD.flow(),
        actor::NPC_HYLIA_010_CHILD,
        name::SOUL_IMPAS_HOUSEMATE,
        2,
    ),
    other(
        actor::NPC_HYLIA_009_CHILD.flow(),
        actor::NPC_HYLIA_051_CHILD,
        name::SOUL_KAKARIKO_GREETER,
        2,
    ),
    // They run from the fire as Link comes to Kakariko.
    other(
        scene::SY_BANC_CHANGE_ARRIVE,
        actor::NPC_HYLIA_007_ADULT,
        name::SOUL_BEARDED_GUY,
        2,
    ),
    other(
        scene::SY_BANC_CHANGE_ARRIVE,
        actor::NPC_HYLIA_010_ADULT,
        name::SOUL_IMPAS_HOUSEMATE,
        2,
    ),
    other(
        actor::NPC_HYLIA_046_BOTTLE_SHOP_CHILD.flow(),
        actor::NPC_HYLIA_051_ADULT,
        name::SOUL_KAKARIKO_GREETER,
        2,
    ),
    other(
        flow::MINI_GAME_DIVING,
        actor::NPC_ZORA_006,
        name::SOUL_ZORAS,
        3,
    ),
    // She teaches the shield just bought.
    other(
        actor::NPC_KOKIRI_001_SHOP_CHILD.flow(),
        actor::NPC_KOKIRI_010_CHILD,
        name::SOUL_SHIELD_FAN,
        3,
    ),
    other(
        actor::NPC_KOKIRI_001_SHOP_ADULT.flow(),
        actor::NPC_KOKIRI_011_ADULT,
        name::SOUL_SHOP_ROOF_KOKIRI,
        1,
    ),
    // He calls out as a thief comes, at whichever cell.
    other(
        flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER,
        actor::NPC_HYLIA_016_ADULT,
        name::SOUL_SHIRO,
        21,
    ),
];

/// The flows that ask a soul before their scene, or before the part of it
/// a person has.
pub fn flows(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if waits(new_game, name::SOUL_ZELDA) {
        rewrites.edit(scene::SY_OCARINA, light_arrows)?;
    }
    if waits(new_game, name::SOUL_DARUNIA) {
        rewrites.edit(flow::GET_STONE_OF_FIRE, |f| {
            let (door, he) = (
                entry::GORON_CITY_PLAY_ZELDAS_LULLABY,
                actor::NPC_GORON_DARUNIA_CHILD,
            );
            let parts = without(f, f.start(door)?, he, name::SOUL_DARUNIA)?;
            ensure!(parts == 2, "Darunia has {parts} parts in his door's song");
            Ok(())
        })?;
    }
    // Malon's race puts Ingo back in his place.
    if waits(new_game, name::SOUL_INGO) {
        rewrites.edit(flow::MINI_GAME_HORSE_RACE, |f| {
            alone(f, actor::NPC_HYLIA_INGO_001_ADULT, name::SOUL_INGO)
        })?;
    }
    // A song beside Pierre has Bonooru listen in.
    if waits(new_game, name::SOUL_BONOORU) {
        rewrites.edit(actor::NPC_PIERRE.flow(), |f| {
            alone(f, actor::NPC_BONOORU, name::SOUL_BONOORU)
        })?;
    }
    for door in &DOORS {
        if waits(new_game, door.soul) {
            rewrites.edit(door.flow, |f| {
                let from = f.start(door.entry)?;
                let lines = silent(f, Some(from), door.keeper, door.soul)?;
                ensure!(lines == door.lines, "{} has {lines} lines", door.keeper);
                Ok(())
            })?;
        }
    }
    // The Kokiri Shop's adult flow asks nothing of the save.
    let asking = flows::timeline(rewrites.romfs(), flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER)?;
    let asks = Model::first(&asking, IS_BOOL)?;
    for other in OTHERS.iter().filter(|o| waits(new_game, o.soul)) {
        rewrites.edit(other.flow, |f| {
            let parts = silent_by(f, &asks, None, other.person, other.soul)?;
            ensure!(parts == other.parts, "{} has {parts} parts", other.person);
            Ok(())
        })?;
    }
    talks::flows(rewrites, new_game, &asks)?;
    // Her talk is quiet without her soul, but not what she's shown.
    if waits(new_game, name::SOUL_ANJU) {
        rewrites.edit(actor::NPC_HYLIA_049_ADULT.flow(), shown_to_anju)?;
    }
    beans::flows(rewrites, new_game)
}

/// A song at the Temple of Time starts Zelda's Light Arrows scene until
/// it's played: only once her soul is found.
fn light_arrows(f: &mut Flowchart) -> Result<()> {
    let played = played_flag(scene::TIME_TEMPLE_0090.get());
    let asks = flows::running_on(f, IS_BOOL, GAME_DATA, &played);
    let [ask] = asks[..] else {
        anyhow::bail!("{} questions on the Light Arrows scene", asks.len());
    };
    let EventKind::Switch { cases, .. } = &f.events[ask as usize].kind else {
        anyhow::bail!("the question isn't one");
    };
    let at = cases
        .iter()
        .position(|&(answer, _)| answer == EventKind::NO);
    let at = at.context("nothing plays the scene")?;
    let play = cases[at].1;
    let end = flows::ending(f).context("no quiet end")?;
    ask_soul(f, name::SOUL_ZELDA, [Link::Branch(ask, at)], play, end)
}

/// Have `links` ask whether `soul` is found, and go to `found` or `missing`.
pub(super) fn ask_soul(
    f: &mut Flowchart,
    soul: &ItemName,
    links: impl IntoIterator<Item = Link>,
    found: u16,
    missing: u16,
) -> Result<()> {
    let asks = Model::first(f, IS_BOOL)?;
    ask_by(f, &asks, soul, links, found, missing)
}

/// [`ask_soul`] by a question of another flow, for one that has none.
pub(super) fn ask_by(
    f: &mut Flowchart,
    asks: &Model,
    soul: &ItemName,
    links: impl IntoIterator<Item = Link>,
    found: u16,
    missing: u16,
) -> Result<()> {
    let owned = flows::string(&got_flag(soul));
    let ask = asks.ask(f, [(GAME_DATA, owned)], found, missing)?;
    f.link_all(links, Some(ask))
}

/// What each item shown to adult Anju starts: she'd trade for it. Until her
/// soul is found, Link only puts it away.
fn shown_to_anju(f: &mut Flowchart) -> Result<()> {
    let close = f.matching(|e| {
        matches!(e, EventKind::SubFlow { next: None, entry_point, .. }
            if entry_point == entry::SHOW_ITEM_CLOSE.get())
    });
    let close = *close.first().context("nothing puts the item away")?;
    for shown in [
        flow::NPC_HYLIA_049_ADULT_SHOW_POCKET_CUCCO.entry(),
        flow::SHOW_COJIRO_NPC_HYLIA_049_ADULT.entry(),
        flow::SHOW_SAW_NPC_HYLIA_049_ADULT.entry(),
        entry::SHOW_POCKET_EGG_NPC_HYLIA_049_ADULT,
    ] {
        let start = f.start(shown)?;
        ask_soul(f, name::SOUL_ANJU, f.links_to(start), start, close)?;
    }
    Ok(())
}

/// Have the one thing `person` does in all of `f` wait for `soul`.
fn alone(f: &mut Flowchart, person: &ActorName, soul: &ItemName) -> Result<()> {
    let parts = silent(f, None, person, soul)?;
    ensure!(parts == 1, "{person} does {parts} things, not one");
    Ok(())
}

/// Have each thing `person` does, from event `from` on or in all of `f`,
/// wait for `soul`. Returns how many.
fn silent(
    f: &mut Flowchart,
    from: Option<u16>,
    person: &ActorName,
    soul: &ItemName,
) -> Result<usize> {
    let asks = Model::first(f, IS_BOOL)?;
    silent_by(f, &asks, from, person, soul)
}

/// [`silent`] by a question of another flow, for one that has none.
fn silent_by(
    f: &mut Flowchart,
    asks: &Model,
    from: Option<u16>,
    person: &ActorName,
    soul: &ItemName,
) -> Result<usize> {
    let all: Vec<u16> = match from {
        Some(from) => flows::reachable_from(f, Some(from)).into_iter().collect(),
        None => (0..f.events.len() as u16).collect(),
    };
    let theirs: Vec<u16> = all.into_iter().filter(|&at| does(f, at, person)).collect();
    for &at in &theirs {
        let past = f.next(at).or_else(|| flows::ending_or_new(f));
        let ask = f.events.len();
        ask_by(f, asks, soul, f.links_to(at), at, past.unwrap_or(at))?;
        // An answer with no case of its own ends the branch, as in the
        // Kokiri Shop's own question.
        if past.is_none() {
            let EventKind::Switch { cases, .. } = &mut f.events[ask].kind else {
                bail!("{} pushed no question", f.name);
            };
            cases.retain(|c| c.0 == EventKind::YES);
        }
    }
    Ok(theirs.len())
}

/// Whether event `at` is something `person` does, or a call to a flow of
/// theirs.
pub(super) fn does(f: &Flowchart, at: u16, person: &ActorName) -> bool {
    match &f.events[at as usize].kind {
        EventKind::Action { actor, .. } => f.actor_of(*actor).name == person.get(),
        EventKind::SubFlow { flowchart, .. } => flowchart == person.get(),
        _ => false,
    }
}

/// Have each branch after `from` that starts with something `person` does
/// skip all they do in a row until `soul` is found. Returns how many.
fn without(f: &mut Flowchart, from: u16, person: &ActorName, soul: &ItemName) -> Result<usize> {
    let theirs = |f: &Flowchart, at: u16| does(f, at, person);
    let mut parts = Vec::new();
    for at in flows::reachable_from(f, Some(from)) {
        if let EventKind::Fork { branches, .. } = &f.events[at as usize].kind {
            let own = branches.iter().enumerate().filter(|&(_, &b)| theirs(f, b));
            parts.extend(own.map(|(n, &b)| (Link::Branch(at, n), b)));
        }
    }
    let end = flows::ending(f).context("no quiet end")?;
    for (link, part) in &parts {
        let mut past = Some(*part);
        while let Some(at) = past.filter(|&at| theirs(f, at)) {
            past = f.next(at);
        }
        ask_soul(f, soul, [*link], *part, past.unwrap_or(end))?;
    }
    Ok(parts.len())
}

/// Each start by its placement, and the gate it says the game gave it.
#[cfg(test)]
pub(super) fn owns() -> std::collections::HashMap<u64, Option<&'static FlagName>> {
    let own = |s: &Start| match s.own {
        Own::None => None,
        Own::And(flag) | Own::OrMissing(flag) => Some(flag),
    };
    STARTS
        .iter()
        .map(|s| (s.placement.hash(), own(s)))
        .collect()
}
