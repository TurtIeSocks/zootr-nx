//! The words the rule files use for the game's own names. Each word maps
//! to a `known` const, so no rule file spells a name out: `item:kokiri-sword`
//! is an item, `beat:gohma` a boss defeat, `event:carpenters-freed` a story
//! event, and a place is its node's word.
//! A word the table lacks is an error naming the word.
//!
//! Words are lowercase and hyphenated, as a player would say them. A place
//! keeps its era suffix, so the graph has the nodes the game's data does.

use std::fmt;

use anyhow::{Result, bail};
use oot_api::{
    DoorOfTime, GetStoneOfFire, GetStoneOfForest, GetStoneOfWater, SageOfFire, SageOfForest,
    SageOfShadow, SageOfSpirit, SageOfWater, Step, SubEventGetScarecrow,
};

use super::Expr;
use super::item::{BEAT, EVENT, ITEM_PREFIXES, held};
use crate::door_keys;
use crate::known::{actor, field, flag, flow, item, map, scene};
use crate::magic::meter;
use crate::steps;
use crate::typed::words;
use crate::{bombchu_bags, bronze_scale, power_bracelet, rocs_feather, souls, starter_bags};

words! {
    /// Something Link can hold. A rule file asks for one by `item:<word>`
    /// ([`Item::held`], or a pickup that stands for it), and a new game
    /// starts with one by its word ([`Item::slot`]).
    Item {
        StickBag = "stick-bag": both item::STICK_BAG_SMALL;
        BigStickBag = "big-stick-bag": slot item::STICK_BAG_MEDIUM;
        BiggestStickBag = "biggest-stick-bag": slot item::STICK_BAG_LARGE;
        DekuSticks = "deku-sticks": slot item::DEKU_STICK;
        NutBag = "nut-bag": both item::NUT_BAG_SMALL;
        BigNutBag = "big-nut-bag": slot item::NUT_BAG_MEDIUM;
        BiggestNutBag = "biggest-nut-bag": slot item::NUT_BAG_LARGE;
        DekuNuts = "deku-nuts": slot item::DEKU_NUT;
        BombBag = "bomb-bag": both item::BOMB_BAG_SMALL;
        BigBombBag = "big-bomb-bag": slot item::BOMB_BAG_MEDIUM;
        BiggestBombBag = "biggest-bomb-bag": slot item::BOMB_BAG_LARGE;
        Bombs = "bombs": slot item::BOMB;
        Bow = "bow": held item::RANGE_BOW, slot actor::WEAPON_RANGE_BOW;
        Arrows = "arrows": slot item::ARROW_NORMAL;
        FireArrows = "fire-arrows": both item::ARROW_FIRE;
        DinsFire = "dins-fire": both item::DIN_FIRE;
        Slingshot = "slingshot": held item::RANGE_SLING_SHOT, slot actor::WEAPON_RANGE_SLING_SHOT;
        DekuSeeds = "deku-seeds": slot item::DEKU_SEED;
        FairyOcarina = "fairy-ocarina": both item::OCARINA_FAIRY;
        OcarinaOfTime = "ocarina-of-time": both item::OCARINA_TIME;
        BombchuBag = "bombchu-bag": both bombchu_bags::SMALL;
        BigBombchuBag = "big-bombchu-bag": slot bombchu_bags::MEDIUM;
        BiggestBombchuBag = "biggest-bombchu-bag": slot bombchu_bags::LARGE;
        Bombchus = "bombchus": both item::BOMBCHU;
        Hookshot = "hookshot": both item::HOOKSHOT;
        Longshot = "longshot": both item::LONGSHOT;
        IceArrows = "ice-arrows": both item::ARROW_ICE;
        FaroresWind = "farores-wind": both item::FARORE_WIND;
        Boomerang = "boomerang": both item::BOOMERANG;
        LensOfTruth = "lens-of-truth": held item::GLASS_TRUTH, slot actor::ARMOR_GLASS_TRUTH;
        MagicBeans = "magic-beans": slot item::MAGIC_BEAN;
        MegatonHammer = "megaton-hammer": both item::HAMMER;
        LightArrows = "light-arrows": both item::ARROW_LIGHT;
        NayrusLove = "nayrus-love": both item::NAYRU_LOVE;
        Bottle1 = "bottle-1": slot field::BOTTLE_A;
        Bottle2 = "bottle-2": slot field::BOTTLE_B;
        Bottle3 = "bottle-3": slot field::BOTTLE_C;
        Bottle4 = "bottle-4": slot field::BOTTLE_D;
        Bottle5 = "bottle-5": slot field::BOTTLE_E;
        BusinessScrubSeeds = "business-scrub-seeds": slot item::SCRUB_BUSINESS_SEED;
        WeirdEgg = "weird-egg": slot item::WEIRD_EGG;
        Cucco = "cucco": both item::ALARM_CUCCO;
        ZeldasLetter = "zeldas-letter": both item::ZELDA_LETTER;
        KeatonMask = "keaton-mask": slot actor::ARMOR_CHILD_MASK_KEATON;
        SkullMask = "skull-mask": held item::MASK_SKULL, slot actor::ARMOR_CHILD_MASK_SKULL;
        SpookyMask = "spooky-mask": slot actor::ARMOR_CHILD_MASK_SPOOKY;
        BunnyHood = "bunny-hood": slot actor::ARMOR_CHILD_MASK_BUNNY;
        GoronMask = "goron-mask": slot actor::ARMOR_CHILD_MASK_GORON;
        ZoraMask = "zora-mask": slot actor::ARMOR_CHILD_MASK_ZORA;
        GerudoMask = "gerudo-mask": slot actor::ARMOR_CHILD_MASK_GERUDO;
        MaskOfTruth = "mask-of-truth": held item::MASK_TRUTH, slot actor::ARMOR_CHILD_MASK_TRUTH;
        PocketEgg = "pocket-egg": both item::POCKET_EGG;
        PocketCucco = "pocket-cucco": both item::POCKET_CUCCO;
        Cojiro = "cojiro": both item::COJIRO_CUCCO;
        OddMushroom = "odd-mushroom": both item::ODD_MUSHROOM;
        OddPowder = "odd-powder": both item::ODD_POWDER;
        PoachersSaw = "poachers-saw": both item::POACHER_SAW;
        BrokenSword = "broken-sword": both item::BROKEN_SWORD;
        Prescription = "prescription": both item::PRESCRIPTION;
        EyeballFrog = "eyeball-frog": both item::EYEBALL_FROG;
        EyeDrops = "eye-drops": both item::EYE_DROP;
        ClaimCheck = "claim-check": both item::CLAIM_CHECK;
        KokiriSword = "kokiri-sword": held item::SWORD_KOKIRI, slot actor::WEAPON_SWORD_KOKIRI;
        MasterSword = "master-sword": both actor::WEAPON_SWORD_MASTER;
        GiantsKnife = "giants-knife": slot actor::WEAPON_SWORD_GIANT;
        BiggoronsSword = "biggorons-sword": held item::SWORD_BIGGORON, slot actor::WEAPON_SWORD_BIGGORON;
        DekuShield = "deku-shield": slot actor::WEAPON_SHIELD_DEKU;
        HylianShield = "hylian-shield": slot actor::WEAPON_SHIELD_HYLIAN;
        MirrorShield = "mirror-shield": held item::SHIELD_MIRROR, slot actor::WEAPON_SHIELD_MIRROR;
        KokiriTunic = "kokiri-tunic": slot actor::ARMOR_ADULT_NORMAL;
        GoronTunic = "goron-tunic": both actor::ARMOR_ADULT_GORON;
        ZoraTunic = "zora-tunic": both actor::ARMOR_ADULT_ZORA;
        IronBoots = "iron-boots": held item::HEAVY_BOOT, slot actor::ARMOR_ADULT_HEAVY_BOOT;
        HoverBoots = "hover-boots": held item::HOVER_BOOT, slot actor::ARMOR_ADULT_HOVER_BOOT;
        RocsFeather = "rocs-feather": both rocs_feather::FEATHER;
        PowerBracelet = "power-bracelet": both power_bracelet::BRACELET;
        GoronBracelet = "goron-bracelet": held item::GAUNTLET_GORON, slot actor::ARMOR_CHILD_GAUNTLET_GORON;
        SilverGauntlets = "silver-gauntlets": held item::GAUNTLET_SILVER, slot actor::ARMOR_ADULT_GAUNTLET_SILVER;
        GoldenGauntlets = "golden-gauntlets": held item::GAUNTLET_GOLD, slot actor::ARMOR_ADULT_GAUNTLET_GOLD;
        BronzeScale = "bronze-scale": both bronze_scale::SCALE;
        SilverScale = "silver-scale": both item::SCALE_SILVER;
        GoldenScale = "golden-scale": slot item::SCALE_GOLD;
        AdultsWallet = "adults-wallet": both item::WALLET_MEDIUM;
        GiantsWallet = "giants-wallet": both item::WALLET_LARGE;
        Quiver = "quiver": slot item::QUIVER_SMALL;
        BigQuiver = "big-quiver": slot item::QUIVER_MEDIUM;
        BiggestQuiver = "biggest-quiver": slot item::QUIVER_LARGE;
        BulletBag = "bullet-bag": slot item::BULLET_BAG_SMALL;
        BigBulletBag = "big-bullet-bag": slot item::BULLET_BAG_MEDIUM;
        BiggestBulletBag = "biggest-bullet-bag": slot item::BULLET_BAG_LARGE;
        HeartPieces = "heart-pieces": slot actor::OBJ_HEART_PIECE;
        MagicMeter = "magic-meter": both meter::METER;
        DoubleMagic = "double-magic": both item::FAIRY_BLESS_MP_DOUBLE;
        ImprovedSpin = "improved-spin": both item::FAIRY_BLESS_MP;
        DoubleDefense = "double-defense": slot item::FAIRY_BLESS_DEFENSE_DOUBLE;
        GerudoCard = "gerudo-card": both item::TOKEN_GERUDO;
        StoneOfAgony = "stone-of-agony": slot item::AGONY_STONE;
        GoldSkulltulaTokens = "gold-skulltula-tokens": slot item::TOKEN_GOLD;
        ZeldasLullaby = "zeldas-lullaby": both item::MELODY_ZELDA_LULLABY;
        EponasSong = "eponas-song": both item::MELODY_EPONA_SONG;
        SariasSong = "sarias-song": both item::MELODY_SARIA_SONG;
        SunsSong = "suns-song": both item::MELODY_SUN_SONG;
        SongOfTime = "song-of-time": both item::MELODY_TIME_SONG;
        SongOfStorms = "song-of-storms": both item::MELODY_STORM_SONG;
        ScarecrowsSong = "scarecrows-song": both item::MELODY_SCARECROW_SONG;
        MinuetOfForest = "minuet-of-forest": both item::MELODY_FOREST_MINUET;
        BoleroOfFire = "bolero-of-fire": both item::MELODY_FIRE_BOLERO;
        SerenadeOfWater = "serenade-of-water": both item::MELODY_WATER_SERENADE;
        RequiemOfSpirit = "requiem-of-spirit": both item::MELODY_SPIRIT_REQUIEM;
        NocturneOfShadow = "nocturne-of-shadow": both item::MELODY_SHADOW_NOCTURNE;
        PreludeOfLight = "prelude-of-light": both item::MELODY_LIGHT_PRELUDE;
        KokiriEmerald = "kokiri-emerald": both item::STONE_FOREST;
        GoronRuby = "goron-ruby": both item::STONE_FIRE;
        ZoraSapphire = "zora-sapphire": both item::STONE_WATER;
        ForestMedallion = "forest-medallion": both item::MEDAL_FOREST;
        FireMedallion = "fire-medallion": both item::MEDAL_FIRE;
        WaterMedallion = "water-medallion": both item::MEDAL_WATER;
        SpiritMedallion = "spirit-medallion": both item::MEDAL_SPIRIT;
        ShadowMedallion = "shadow-medallion": both item::MEDAL_SHADOW;
        LightMedallion = "light-medallion": both item::MEDAL_LIGHT;
        GohmaSoul = "gohma-soul": both souls::GOHMA;
        KingDodongoSoul = "king-dodongo-soul": both souls::KING_DODONGO;
        BarinadeSoul = "barinade-soul": both souls::BARINADE;
        PhantomGanonSoul = "phantom-ganon-soul": both souls::PHANTOM_GANON;
        VolvagiaSoul = "volvagia-soul": both souls::VOLVAGIA;
        MorphaSoul = "morpha-soul": both souls::MORPHA;
        BongoBongoSoul = "bongo-bongo-soul": both souls::BONGO_BONGO;
        TwinrovaSoul = "twinrova-soul": both souls::TWINROVA;
        GanonSoul = "ganon-soul": both souls::GANON;
        GuardHouseKey = "guard-house-key": both const { door_keys::key(Item::GuardHouseKey) };
        MarketBazaarKey = "market-bazaar-key": both const { door_keys::key(Item::MarketBazaarKey) };
        MarketPotionShopKey = "market-potion-shop-key": both const { door_keys::key(Item::MarketPotionShopKey) };
        MaskShopKey = "mask-shop-key": both const { door_keys::key(Item::MaskShopKey) };
        MarketShootingGalleryKey = "market-shooting-gallery-key": both const { door_keys::key(Item::MarketShootingGalleryKey) };
        BombchuBowlingKey = "bombchu-bowling-key": both const { door_keys::key(Item::BombchuBowlingKey) };
        TreasureChestGameKey = "treasure-chest-game-key": both const { door_keys::key(Item::TreasureChestGameKey) };
        BombchuShopKey = "bombchu-shop-key": both const { door_keys::key(Item::BombchuShopKey) };
        RichardsHouseKey = "richards-house-key": both const { door_keys::key(Item::RichardsHouseKey) };
        AlleyHouseKey = "alley-house-key": both const { door_keys::key(Item::AlleyHouseKey) };
        KakarikoBazaarKey = "kakariko-bazaar-key": both const { door_keys::key(Item::KakarikoBazaarKey) };
        KakarikoPotionShopKey = "kakariko-potion-shop-key": both const { door_keys::key(Item::KakarikoPotionShopKey) };
        BossHouseKey = "boss-house-key": both const { door_keys::key(Item::BossHouseKey) };
        GrannysPotionShopKey = "grannys-potion-shop-key": both const { door_keys::key(Item::GrannysPotionShopKey) };
        SkulltulaHouseKey = "skulltula-house-key": both const { door_keys::key(Item::SkulltulaHouseKey) };
        ImpasHouseKey = "impas-house-key": both const { door_keys::key(Item::ImpasHouseKey) };
        WindmillKey = "windmill-key": both const { door_keys::key(Item::WindmillKey) };
        KakarikoShootingGalleryKey = "kakariko-shooting-gallery-key": both const { door_keys::key(Item::KakarikoShootingGalleryKey) };
        DampesHutKey = "dampes-hut-key": both const { door_keys::key(Item::DampesHutKey) };
        TalonsHouseKey = "talons-house-key": both const { door_keys::key(Item::TalonsHouseKey) };
        StablesKey = "stables-key": both const { door_keys::key(Item::StablesKey) };
        HyliaLabKey = "hylia-lab-key": both const { door_keys::key(Item::HyliaLabKey) };
        FishingHoleKey = "fishing-hole-key": both const { door_keys::key(Item::FishingHoleKey) };
        BombchusLarge = "bombchus-large": held item::BOMBCHU_BUNDLE_LARGE;
        BombchusMedium = "bombchus-medium": held item::BOMBCHU_BUNDLE_MEDIUM;
        BombchusSmall = "bombchus-small": held item::BOMBCHU_BUNDLE_SMALL;
        Bottle = "bottle": held item::BOTTLE;
        BottleBigPoe = "bottle-big-poe": held item::BOTTLE_BIG_POE;
        BottleBlueFire = "bottle-blue-fire": held actor::ITEM_BOTTLE_BLUE_FIRE;
        BottleBluePotion = "bottle-blue-potion": held item::BOTTLE_BLUE_POTION;
        BottleBug = "bottle-bug": held item::BOTTLE_BUG;
        BottleFairy = "bottle-fairy": held item::BOTTLE_FAIRY;
        BottleFish = "bottle-fish": held item::BOTTLE_FISH;
        BottleGreenPotion = "bottle-green-potion": held item::BOTTLE_GREEN_POTION;
        BottlePoe = "bottle-poe": held item::BOTTLE_POE;
        BottleRedPotion = "bottle-red-potion": held item::BOTTLE_RED_POTION;
        DekuShieldChest = "deku-shield-chest": held actor::T_BOX_SHIELD_DEKU;
        DekuShieldPickup = "deku-shield-pickup": held actor::OBJ_SHIELD_DEKU;
        GoldSkulltulaToken = "gold-skulltula-token": held item::TOKEN_GOLD;
        GoronTunicPickup = "goron-tunic-pickup": held actor::OBJ_ARMOR_GORON;
        HylianShieldChest = "hylian-shield-chest": held actor::T_BOX_SHIELD_HYLIAN;
        KokiriWallet = "kokiri-wallet": held starter_bags::WALLET;
        MagicBean = "magic-bean": held item::MAGIC_BEAN;
        Milk = "milk": held item::BOTTLE_MILK;
        RutosLetter = "rutos-letter": held item::BOTTLE_LETTER;
        ZoraTunicPickup = "zora-tunic-pickup": held actor::OBJ_ARMOR_ZORA;
    }
}

words! {
    /// `beat:<word>`: a boss defeat, held like an item. The name is the boss's.
    Beat {
        Barinade = "barinade": field::BARINADE;
        BongoBongo = "bongo-bongo": field::BONGO_BONGO;
        Gohma = "gohma": field::GOHMA;
        KingDodongo = "king-dodongo": field::KING_DODONGO;
        Morpha = "morpha": field::MORPHA;
        PhantomGanon = "phantom-ganon": field::PHANTOM_GANON;
        Twinrova = "twinrova": field::TWINROVA;
        Volvagia = "volvagia": field::VOLVAGIA;
    }
}

words! {
    /// `event:<word>`: a story event, held like an item. The name is the event's.
    Event {
        CarpentersFreed = "carpenters-freed": flow::MEET_FOUR_CARPENTER_CLEAR_EVENT;
        FieldNote07 = "field-note-07": flag::HAVE_READ_HRL_FIELD_NOTE07;
        FieldNote11 = "field-note-11": flag::HAVE_READ_HRL_FIELD_NOTE11;
        JabuOpened = "jabu-opened": flag::JAB_JAB_OPENED_MOUTH;
        MetZelda = "met-zelda": field::HYRULE_FIELD_DOOR_OF_TIME_SEND_OFF;
        MoatScene = "moat-scene": scene::MELODY_GET_TIME;
        PreludeScene = "prelude-scene": flag::MARKET_ADULT_GET_LIGHT_PRELUDE;
        // The child plays the song for Pierre at Lake Hylia, which asks for it.
        RecordedScarecrowsSong = "recorded-scarecrows-song": flag::ASK_BONOORU_LISTENTOTHESONG;
    }
}

impl Beat {
    /// The item Link holds once he has beaten the boss.
    pub fn id(self) -> String {
        format!("{BEAT}{}", self.name())
    }
}

impl Event {
    /// The item Link holds once the event is done.
    pub fn id(self) -> String {
        format!("{EVENT}{}", self.name())
    }
}

/// What Link has done, a boss defeat or a story event. It shows as its
/// rule word, `beat:gohma`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deed {
    Beat(Beat),
    Event(Event),
}

impl Deed {
    /// The item Link holds once it's done.
    pub fn id(self) -> String {
        match self {
            Deed::Beat(beat) => beat.id(),
            Deed::Event(event) => event.id(),
        }
    }

    /// The deed item `id` stands for.
    pub fn from_id(id: &str) -> Option<Self> {
        let beat = || Beat::from_name(id.strip_prefix(BEAT)?).map(Deed::Beat);
        let event = || Event::from_name(id.strip_prefix(EVENT)?).map(Deed::Event);
        beat().or_else(event)
    }
}

impl fmt::Display for Deed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Deed::Beat(beat) => write!(f, "beat:{beat}"),
            Deed::Event(event) => write!(f, "event:{event}"),
        }
    }
}

/// What a deed promises about a quest: once Link has done it, the quest
/// is at that step or past it. The quest gate audit reads it, and a test
/// checks each row against the flag map.
pub const IMPLIES: &[(Deed, Step)] = &[
    (Deed::Event(Event::MetZelda), DoorOfTime::Step02),
    (Deed::Event(Event::MoatScene), DoorOfTime::Step05),
    (Deed::Beat(Beat::PhantomGanon), SageOfForest::Complete),
    (Deed::Beat(Beat::Volvagia), SageOfFire::Complete),
    (Deed::Beat(Beat::Morpha), SageOfWater::Complete),
    (Deed::Beat(Beat::BongoBongo), SageOfShadow::Complete),
    (Deed::Beat(Beat::Twinrova), SageOfSpirit::Complete),
];

/// How the save shows a [`Deed`] done. The tracker reads it, so a check
/// behind an event Link hasn't done yet isn't shown available. A deed is
/// the boss or the event wherever it happens, so a boss fought behind
/// another dungeon's door reads the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// The quest at this step or past it.
    Step(Step),
    /// The [`Event`]'s own name is a saved Bool, set once done.
    Bool,
    /// The [`Event`]'s own name is a flow, done once it has played.
    Played,
}

/// The [`Done`] rows [`IMPLIES`] doesn't hold. Each Spiritual Stone's
/// quest reaches Complete in the scene after its boss's blue warp, not at
/// the kill, and Complete is what the Bombchu Bowling Alley, the Bombchu
/// Shop and the Door of Time read (#1391). They stay out of [`IMPLIES`],
/// which derive reads. The recording row is here rather than in [`IMPLIES`]:
/// the flag map finds no event node that promises the step for its name, so
/// the row can't be checked the way an `implies` row is.
const DONE: &[(Deed, Done)] = &[
    (
        Deed::Beat(Beat::Gohma),
        Done::Step(GetStoneOfForest::Complete),
    ),
    (
        Deed::Beat(Beat::KingDodongo),
        Done::Step(GetStoneOfFire::Complete),
    ),
    (
        Deed::Beat(Beat::Barinade),
        Done::Step(GetStoneOfWater::Complete),
    ),
    // What the valley reads since the seed points it at the clear event
    // (`carpenters::valley`).
    (Deed::Event(Event::CarpentersFreed), Done::Played),
    (Deed::Event(Event::FieldNote07), Done::Bool),
    (Deed::Event(Event::FieldNote11), Done::Bool),
    (Deed::Event(Event::JabuOpened), Done::Bool),
    (Deed::Event(Event::PreludeScene), Done::Bool),
    // The child played the song for Pierre: the quest is at that step or past
    // it, which is what the tracker reads before Bonooru's check is available.
    (
        Deed::Event(Event::RecordedScarecrowsSong),
        Done::Step(SubEventGetScarecrow::MeetPierre),
    ),
];

/// Each [`Deed`]'s [`Done`]: [`IMPLIES`]'s rows, then [`DONE`]'s.
pub fn done() -> impl Iterator<Item = (Deed, Done)> {
    let implied = IMPLIES.iter().map(|&(deed, step)| (deed, Done::Step(step)));
    implied.chain(DONE.iter().copied())
}

/// The save value that says `deed` is done as `done` reads it: a quest's
/// saved step, or a Bool.
pub fn done_key(deed: Deed, done: Done) -> Result<String> {
    let own = || match deed {
        Deed::Event(event) => Ok(event.name()),
        Deed::Beat(_) => bail!("{deed} has no event name"),
    };
    Ok(match done {
        Done::Step(step) => steps::saved(steps::quest(step)),
        Done::Bool => own()?.get().to_owned(),
        Done::Played => crate::cutscenes::played_flag(own()?.get()),
    })
}

words! {
    /// A place node. A word with no era is a dungeon or a boss room.
    Place {
        BarinadeRoom = "barinade-room": map::BARINADE_STAGE;
        BongoBongoRoom = "bongo-bongo-room": map::BONGO_BONGO_STAGE;
        BossRushRestRoom = "boss-rush-rest-room": map::BOSS_RUSH_INTERVAL_ROOM;
        BottomOfTheWell = "bottom-of-the-well": map::BOTTOM_OF_THE_WELL;
        DeathMountainCraterAdult = "death-mountain-crater-adult": map::DEATH_MOUNTAIN_CRATER_ADULT;
        DeathMountainCraterChild = "death-mountain-crater-child": map::DEATH_MOUNTAIN_CRATER_CHILD;
        DeathMountainTrailAdult = "death-mountain-trail-adult": map::DEATH_MOUNTAIN_TRAIL_ADULT;
        DeathMountainTrailChild = "death-mountain-trail-child": map::DEATH_MOUNTAIN_TRAIL_CHILD;
        DekuTree = "deku-tree": map::INSIDE_THE_DEKU_TREE;
        DesertColossusAdult = "desert-colossus-adult": map::DESERT_COLOSSUS_ADULT;
        DesertColossusChild = "desert-colossus-child": map::DESERT_COLOSSUS_CHILD;
        DodongosCavern = "dodongos-cavern": map::DODONGO_CAVERN;
        FireTemple = "fire-temple": map::FIRE_TEMPLE;
        ForestTemple = "forest-temple": map::FOREST_TEMPLE;
        GanondorfRoom = "ganondorf-room": map::GANONDORF_STAGE;
        GanonsCastle = "ganons-castle": map::GANON_CASTLE;
        GerudoFortressAdult = "gerudo-fortress-adult": map::GERUDO_FORTRESS_ADULT;
        GerudoTrainingGround = "gerudo-training-ground": map::GERUDO_TRAINING_GROUND;
        GerudoValleyAdult = "gerudo-valley-adult": map::GERUDO_VALLEY_ADULT;
        GerudoValleyChild = "gerudo-valley-child": map::GERUDO_VALLEY_CHILD;
        GohmaRoom = "gohma-room": map::GOHMA_STAGE;
        GoronCityAdult = "goron-city-adult": map::GORON_CITY_ADULT;
        GoronCityChild = "goron-city-child": map::GORON_CITY_CHILD;
        GraveyardAdult = "graveyard-adult": map::GRAVEYARD_ADULT;
        GraveyardChild = "graveyard-child": map::GRAVEYARD_CHILD;
        HauntedWastelandAdult = "haunted-wasteland-adult": map::HOUNTED_WASTELAND_ADULT;
        HauntedWastelandChild = "haunted-wasteland-child": map::HOUNTED_WASTELAND_CHILD;
        HyruleCastle = "hyrule-castle": map::HYRULE_CASTLE;
        HyruleFieldAdult = "hyrule-field-adult": map::HYRULE_FIELD_ADULT;
        HyruleFieldChild = "hyrule-field-child": map::HYRULE_FIELD_CHILD;
        IceCavern = "ice-cavern": map::ICE_CAVERN;
        InsideGanonsCastle = "inside-ganons-castle": map::INSIDE_GANON_CASTLE;
        JabuJabu = "jabu-jabu": map::INSIDE_JABU_JABU_BELLY;
        KakarikoVillageAdult = "kakariko-village-adult": map::KAKARIKO_VILLAGE_ADULT;
        KakarikoVillageAdultAlternative = "kakariko-village-adult-alternative": map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE;
        KakarikoVillageChild = "kakariko-village-child": map::KAKARIKO_VILLAGE_CHILD;
        KingDodongoRoom = "king-dodongo-room": map::DODONGO_STAGE;
        KokiriForestAdult = "kokiri-forest-adult": map::KOKIRI_FOREST_ADULT;
        KokiriForestChild = "kokiri-forest-child": map::KOKIRI_FOREST_CHILD;
        LostWoodsAdult = "lost-woods-adult": map::LOST_WOOD_ADULT;
        LostWoodsChild = "lost-woods-child": map::LOST_WOOD_CHILD;
        MarketAdult = "market-adult": map::MARKET_ADULT;
        MarketChild = "market-child": map::MARKET_CHILD;
        MorphaRoom = "morpha-room": map::MORPHA_STAGE;
        PhantomGanonRoom = "phantom-ganon-room": map::PHANTOM_GANON_STAGE;
        SacredForestMeadowAdult = "sacred-forest-meadow-adult": map::SACRED_FOREST_MEADOW_ADULT;
        SacredForestMeadowChild = "sacred-forest-meadow-child": map::SACRED_FOREST_MEADOW_CHILD;
        ShadowTemple = "shadow-temple": map::SHADOW_TEMPLE;
        SpiritTemple = "spirit-temple": map::SPIRIT_TEMPLE;
        TwinrovaRoom = "twinrova-room": map::TWINROVA_STAGE;
        VolvagiaRoom = "volvagia-room": map::VOLVAGIA_STAGE;
        WaterTemple = "water-temple": map::WATER_TEMPLE;
        ZoraDomainAdult = "zora-domain-adult": map::ZORA_DOMAIN_ADULT;
        ZoraDomainAdultAlternative = "zora-domain-adult-alternative": map::ZORA_DOMAIN_ADULT_ALTERNATIVE;
        ZoraDomainChild = "zora-domain-child": map::ZORA_DOMAIN_CHILD;
        ZoraFountainAdult = "zora-fountain-adult": map::ZORA_FOUNTAIN_ADULT;
        ZoraFountainChild = "zora-fountain-child": map::ZORA_FOUNTAIN_CHILD;
        ZoraRiverAdult = "zora-river-adult": map::ZORA_RIVER_ADULT;
        ZoraRiverChild = "zora-river-child": map::ZORA_RIVER_CHILD;
    }
}

/// The game's name for a place word a file spells, as the world graph
/// names its node. Code writes `Place::MarketChild.name()`.
pub fn node(word: &str) -> Result<String> {
    match Place::from_word(word) {
        Some(place) => Ok(place.name().get().to_owned()),
        None => bail!("unknown place `{word}`"),
    }
}

/// The place word for `node`, or `node` itself when it has none.
pub fn place_word(node: &str) -> &str {
    match Place::from_name(node) {
        Some(place) => place.word(),
        None => node,
    }
}

/// What an `item:`, `beat:` or `event:` word a file spells stands for, any
/// `*n` count kept. Code writes `Beat::Gohma.id()`.
pub fn id(word: &str) -> Result<String> {
    let (base, count) = counted(word);
    let id = match base.split_once(':') {
        Some(("item", w)) => Item::from_word(w)
            .and_then(Item::held)
            .map(|n| n.get().to_owned()),
        Some(("beat", w)) => Beat::from_word(w).map(Beat::id),
        Some(("event", w)) => Event::from_word(w).map(Event::id),
        _ => None,
    };
    match id {
        Some(id) => Ok(format!("{id}{count}")),
        None => bail!("unknown word `{word}`"),
    }
}

/// The word a rule file writes for `id`, [`id`] backwards:
/// `item:silver-scale*2` for the Silver Scale's id counted twice. Any
/// other word is its own.
pub fn spelled(id: &str) -> String {
    let (base, count) = counted(id);
    match Item::from_held(base)
        .map(|item| format!("item:{item}"))
        .or_else(|| Deed::from_id(base).map(|d| d.to_string()))
    {
        Some(word) => format!("{word}{count}"),
        None => id.to_owned(),
    }
}

/// A word without its `*n` count, and that count as written.
fn counted(word: &str) -> (&str, String) {
    match word.split_once('*') {
        Some((base, n)) => (base, format!("*{n}")),
        None => (word, String::new()),
    }
}

/// Swaps each friendly word in `expr` for the game's name, and refuses a
/// name written out in a rule file.
pub fn words(expr: &mut Expr) -> Result<()> {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter_mut().try_for_each(words),
        Expr::Word(word) => {
            let friendly = ["item:", "beat:", "event:"]
                .iter()
                .any(|k| word.starts_with(k));
            let written_out = ITEM_PREFIXES.iter().any(|p| word.starts_with(p)) || held(word);
            if written_out {
                bail!("`{word}` names the game: use an `item:`, `beat:` or `event:` word");
            }
            if friendly {
                *word = id(word)?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::known::Name;

    type Rows = Vec<(&'static str, &'static Name)>;

    fn every_table() -> [(&'static str, Rows); 5] {
        fn words(items: impl Iterator<Item = (Item, &'static Name)>) -> Rows {
            items.map(|(item, name)| (item.word(), name)).collect()
        }
        let beats = Beat::ALL.iter().map(|b| (b.word(), b.name()));
        let events = Event::ALL.iter().map(|e| (e.word(), e.name()));
        let places = Place::ALL.iter().map(|p| (p.word(), p.name()));
        [
            ("item", words(Item::all_held())),
            ("slot", words(Item::all_slots())),
            ("beat", beats.collect()),
            ("event", events.collect()),
            ("place", places.collect()),
        ]
    }

    #[test]
    fn every_entry_resolves_against_the_dump() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let missing: Vec<_> = every_table()
            .into_iter()
            .flat_map(|(kind, table)| table.into_iter().map(move |(w, n)| (kind, w, n)))
            .filter(|(_, _, n)| n.get().starts_with('#'))
            .map(|(kind, word, _)| format!("{kind}:{word}"))
            .collect();
        assert!(missing.is_empty(), "not in the dump: {missing:?}");
    }

    #[test]
    fn no_two_words_share_a_const() {
        for (kind, table) in every_table() {
            let mut words = BTreeSet::new();
            let mut consts = BTreeSet::new();
            for (word, name) in table {
                assert!(words.insert(word), "{kind} word `{word}` twice");
                assert!(
                    consts.insert(name.0),
                    "{kind} word `{word}` repeats a const"
                );
            }
        }
        let items: BTreeSet<&str> = Item::ALL.iter().map(|i| i.word()).collect();
        assert_eq!(items.len(), Item::ALL.len(), "one word on two rows");
    }

    #[test]
    fn every_beat_and_event_says_how_the_save_shows_it_done() {
        let deeds: BTreeSet<Deed> = (Beat::ALL.iter().copied().map(Deed::Beat))
            .chain(Event::ALL.iter().copied().map(Deed::Event))
            .collect();
        let rows: Vec<Deed> = done().map(|(deed, _)| deed).collect();
        let listed: BTreeSet<Deed> = rows.iter().copied().collect();
        assert_eq!(rows.len(), listed.len(), "a deed twice");
        assert_eq!(listed, deeds);
        for deed in deeds {
            assert_eq!(id(&deed.to_string()).unwrap(), deed.id());
            assert_eq!(Deed::from_id(&deed.id()), Some(deed));
        }
    }

    #[test]
    fn every_word_spells_back_from_its_id() {
        let words = (every_table().into_iter())
            .filter(|(kind, _)| !["place", "slot"].contains(kind))
            .flat_map(|(kind, table)| table.into_iter().map(move |(w, _)| format!("{kind}:{w}")));
        for w in words.chain(["item:silver-scale*2".to_owned()]) {
            assert_eq!(spelled(&id(&w).unwrap()), w);
        }
        assert_eq!(spelled("hookshot"), "hookshot");
    }

    /// Each [`done`] row's save value is in the game's data: a saved Bool,
    /// or a quest's saved step holding the row's step.
    #[test]
    fn every_done_row_reads_a_save_value_the_game_has() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        for (deed, done) in done() {
            let key = done_key(deed, done).unwrap();
            let hash = ounce_formats::murmur3(key.as_bytes());
            match done {
                Done::Step(step) => {
                    let (step, steps) = (step.name(), gd.enum_values(&key).unwrap_or_default());
                    assert!(
                        steps.iter().any(|s| s == step),
                        "{deed}: {key} has no {step}"
                    );
                }
                Done::Bool | Done::Played => {
                    assert_eq!(gd.kind(hash), Some("Bool"), "{deed}: {key}");
                }
            }
        }
    }

    /// The words rule files use, comments left out.
    fn used() -> BTreeSet<String> {
        let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-:*".contains(c);
        let files = crate::rules::files::hand_files(crate::rules::data::BUILT_IN).unwrap();
        (files.iter())
            .flat_map(|(_, text)| text.lines())
            .map(|line| line.split('#').next().unwrap_or_default())
            .flat_map(|line| line.split(|c: char| !word(c)))
            .map(|w| w.split('*').next().unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn every_word_is_used_by_a_rule_file() {
        let used = used();
        let unused: Vec<_> = every_table()
            .into_iter()
            .flat_map(|(kind, table)| table.into_iter().map(move |(w, _)| (kind, w)))
            .filter(|&(kind, word)| match kind {
                // A place word also names its node for the ledger, the AP
                // export and the probes, so it stays without a rule. A slot
                // is what a new game starts with, which no rule asks for.
                "place" | "slot" => false,
                // Prices ask their wallet in code (`Ctx::wallet`); the word
                // names it in an item set, as `logic sample` takes one.
                "item" if word.ends_with("-wallet") => false,
                _ => !used.contains(&format!("{kind}:{word}")),
            })
            .collect();
        assert!(unused.is_empty(), "no rule file uses {unused:?}");
    }

    #[test]
    fn a_place_word_and_its_node_round_trip() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        for &place in Place::ALL {
            assert_eq!(Place::from_name(&node(place.word()).unwrap()), Some(place));
        }
    }

    #[test]
    fn friendly_words_become_names_and_unknown_ones_fail() {
        assert_eq!(id("item:hookshot").unwrap(), item::HOOKSHOT.get());
        assert_eq!(
            id("item:silver-scale*2").unwrap(),
            format!("{}*2", item::SCALE_SILVER.get())
        );
        assert_eq!(id("beat:gohma").unwrap(), format!("{BEAT}{}", field::GOHMA));
        for bad in ["item:no-such", "beat:", "hookshot"] {
            assert!(id(bad).is_err(), "{bad}");
        }
        assert!(node("no-such-place").is_err());
        let mut written = Expr::Word("Item_A".into());
        assert!(words(&mut written).is_err());
        let mut friendly = Expr::Any(vec![Expr::Word("item:no-such".into())]);
        assert!(format!("{:#}", words(&mut friendly).unwrap_err()).contains("item:no-such"));
    }
}
