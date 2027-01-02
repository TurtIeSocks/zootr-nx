//! The names we made up for items of our own. No dump holds them, so a name
//! is looked up here before any the game has. A new item's name is a row
//! below, and the module that makes the item takes it from here.

use super::{ItemName, Name, hash};

/// A const for each name, and all of them as [`OURS`].
macro_rules! ours {
    ($($id:ident = $name:literal,)*) => {
        $(pub const $id: &str = $name;)*

        const OURS: &[&str] = &[$($id),*];

        /// Each of them as an [`ItemName`], as the game's own are.
        pub mod name {
            use super::super::{ItemName, Name, hash};

            $(pub const $id: &ItemName = &ItemName(Name(hash(super::$id)));)*
        }
    };
}

ours! {
    MAGIC_BEANS = "Item_Rando_MagicBeans",
    BOMBCHU_BAG_SMALL = "Item_Rando_BombchuBag_Small",
    BOMBCHU_BAG_MEDIUM = "Item_Rando_BombchuBag_Medium",
    BOMBCHU_BAG_LARGE = "Item_Rando_BombchuBag_Large",
    MAGIC_METER = "Item_Rando_MagicMeter",
    KOKIRI_WALLET = "Item_Rando_KokiriWallet",
    POWER_BRACELET = "Item_Rando_PowerBracelet",
    BRONZE_SCALE = "Item_Rando_BronzeScale",
    KOKIRIS_FEATHER = "Item_Rando_KokirisFeather",
    ROCS_FEATHER = "Item_Rando_RocsFeather",
    TRIFORCE_PIECE = "Item_Rando_TriforcePiece",
    DOG_FOUND = "Item_Rando_DogFound",
    SOUL_GOHMA = "Item_Rando_SoulGohma",
    SOUL_KING_DODONGO = "Item_Rando_SoulKingDodongo",
    SOUL_BARINADE = "Item_Rando_SoulBarinade",
    SOUL_PHANTOM_GANON = "Item_Rando_SoulPhantomGanon",
    SOUL_VOLVAGIA = "Item_Rando_SoulVolvagia",
    SOUL_MORPHA = "Item_Rando_SoulMorpha",
    SOUL_BONGO_BONGO = "Item_Rando_SoulBongoBongo",
    SOUL_TWINROVA = "Item_Rando_SoulTwinrova",
    SOUL_GANON = "Item_Rando_SoulGanon",
    SOUL_SARIA = "Item_Rando_SoulSaria",
    SOUL_DARUNIA = "Item_Rando_SoulDarunia",
    SOUL_RUTO = "Item_Rando_SoulRuto",
    SOUL_NABOORU = "Item_Rando_SoulNabooru",
    SOUL_ZELDA = "Item_Rando_SoulZelda",
    SOUL_SHEIK = "Item_Rando_SoulSheik",
    SOUL_IMPA = "Item_Rando_SoulImpa",
    SOUL_GREAT_FAIRIES = "Item_Rando_SoulGreatFairies",
    SOUL_MIDO = "Item_Rando_SoulMido",
    SOUL_KING_ZORA = "Item_Rando_SoulKingZora",
    SOUL_TALON = "Item_Rando_SoulTalon",
    SOUL_MALON = "Item_Rando_SoulMalon",
    SOUL_WINDMILL_MAN = "Item_Rando_SoulWindmillMan",
    SOUL_MASK_SALESMAN = "Item_Rando_SoulMaskSalesman",
    SOUL_POE_COLLECTOR = "Item_Rando_SoulPoeCollector",
    SOUL_GROG = "Item_Rando_SoulGrog",
    SOUL_FADO = "Item_Rando_SoulFado",
    SOUL_CARPENTER_BOSS = "Item_Rando_SoulCarpenterBoss",
    SOUL_BIGGORON = "Item_Rando_SoulBiggoron",
    SOUL_LAKE_SCIENTIST = "Item_Rando_SoulLakeScientist",
    SOUL_ROLLING_GORON = "Item_Rando_SoulRollingGoron",
    SOUL_STUMP_SKULL_KID = "Item_Rando_SoulStumpSkullKid",
    SOUL_OCARINA_SKULL_KIDS = "Item_Rando_SoulOcarinaSkullKids",
    SOUL_FROGS = "Item_Rando_SoulFrogs",
    SOUL_ANJU = "Item_Rando_SoulAnju",
    SOUL_INGO = "Item_Rando_SoulIngo",
    SOUL_MAN_ON_THE_ROOF = "Item_Rando_SoulManOnTheRoof",
    SOUL_DOG_LADY = "Item_Rando_SoulDogLady",
    SOUL_SKULLTULA_FAMILY = "Item_Rando_SoulSkulltulaFamily",
    SOUL_RUNNING_MAN = "Item_Rando_SoulRunningMan",
    SOUL_LINK_THE_GORON = "Item_Rando_SoulLinkTheGoron",
    SOUL_PIERRE = "Item_Rando_SoulPierre",
    SOUL_BONOORU = "Item_Rando_SoulBonooru",
    SOUL_SHOOTING_GALLERY_MAN = "Item_Rando_SoulShootingGalleryMan",
    SOUL_BOWLING_LADY = "Item_Rando_SoulBowlingLady",
    SOUL_CHEST_GAME_MAN = "Item_Rando_SoulChestGameMan",
    SOUL_DIVING_ZORA = "Item_Rando_SoulDivingZora",
    SOUL_DAMPE = "Item_Rando_SoulDampe",
    SOUL_ARCHERY_GERUDO = "Item_Rando_SoulArcheryGerudo",
    SOUL_FISHING_MAN = "Item_Rando_SoulFishingMan",
    SOUL_LOST_WOODS_TARGET = "Item_Rando_SoulLostWoodsTarget",
    SOUL_KOKIRI_SHOPKEEPER = "Item_Rando_SoulKokiriShopkeeper",
    SOUL_POTION_SHOPKEEPER = "Item_Rando_SoulPotionShopkeeper",
    SOUL_BAZAAR_SHOPKEEPER = "Item_Rando_SoulBazaarShopkeeper",
    SOUL_GORON_SHOPKEEPER = "Item_Rando_SoulGoronShopkeeper",
    SOUL_ZORA_SHOPKEEPER = "Item_Rando_SoulZoraShopkeeper",
    SOUL_BOMBCHU_SHOPKEEPER = "Item_Rando_SoulBombchuShopkeeper",
    SOUL_BEAN_SELLER = "Item_Rando_SoulBeanSeller",
    SOUL_CARPET_SELLER = "Item_Rando_SoulCarpetSeller",
    SOUL_MEDIGORON = "Item_Rando_SoulMedigoron",
    SOUL_GRANNY = "Item_Rando_SoulGranny",
    SOUL_BEGGAR = "Item_Rando_SoulBeggar",
    SOUL_BUSINESS_SCRUBS = "Item_Rando_SoulBusinessScrubs",
    SOUL_HYLIAN_GUARDS = "Item_Rando_SoulHylianGuards",
    SOUL_WEEDING_KOKIRI = "Item_Rando_SoulWeedingKokiri",
    SOUL_SWORD_TEACHER = "Item_Rando_SoulSwordTeacher",
    SOUL_EXIT_GUARD = "Item_Rando_SoulExitGuard",
    SOUL_ROCK_CIRCLE_KOKIRI = "Item_Rando_SoulRockCircleKokiri",
    SOUL_RUPEE_SINGER = "Item_Rando_SoulRupeeSinger",
    SOUL_SHIELD_FAN = "Item_Rando_SoulShieldFan",
    SOUL_SHOP_ROOF_KOKIRI = "Item_Rando_SoulShopRoofKokiri",
    SOUL_FAIRY_FAN = "Item_Rando_SoulFairyFan",
    SOUL_TRAINING_GROUND_KOKIRI = "Item_Rando_SoulTrainingGroundKokiri",
    SOUL_GERUDO = "Item_Rando_SoulGerudo",
    SOUL_DRAINPIPE_MANS_FRIEND = "Item_Rando_SoulDrainpipeMansFriend",
    SOUL_DRAINPIPE_MAN = "Item_Rando_SoulDrainpipeMan",
    SOUL_CASTLE_GAZER = "Item_Rando_SoulCastleGazer",
    SOUL_OLD_STORYTELLER = "Item_Rando_SoulOldStoryteller",
    SOUL_SHOUTING_MAN = "Item_Rando_SoulShoutingMan",
    SOUL_BEARDED_GUY = "Item_Rando_SoulBeardedGuy",
    SOUL_TOWN_GUIDE = "Item_Rando_SoulTownGuide",
    SOUL_WINDOW_SHOPPER = "Item_Rando_SoulWindowShopper",
    SOUL_BIG_SPENDER = "Item_Rando_SoulBigSpender",
    SOUL_CAREFUL_SHOPPER = "Item_Rando_SoulCarefulShopper",
    SOUL_SALE_SEEKER = "Item_Rando_SoulSaleSeeker",
    SOUL_FINE_GOODS_SELLER = "Item_Rando_SoulFineGoodsSeller",
    SOUL_CHEAP_GOODS_SELLER = "Item_Rando_SoulCheapGoodsSeller",
    SOUL_DELIVERY_MAN = "Item_Rando_SoulDeliveryMan",
    SOUL_RESTOCKING_RUNNER = "Item_Rando_SoulRestockingRunner",
    SOUL_OVERFED_MAN = "Item_Rando_SoulOverfedMan",
    SOUL_DAMSEL_SEEKER = "Item_Rando_SoulDamselSeeker",
    SOUL_RETIRED_SOLDIER = "Item_Rando_SoulRetiredSoldier",
    SOUL_MASK_LOVER = "Item_Rando_SoulMaskLover",
    SOUL_DOG_LOVER = "Item_Rando_SoulDogLover",
    SOUL_TOWN_GOSSIP = "Item_Rando_SoulTownGossip",
    SOUL_HURRIED_HYLIAN = "Item_Rando_SoulHurriedHylian",
    SOUL_SALE_GRABBER = "Item_Rando_SoulSaleGrabber",
    SOUL_STANDOFFISH_HYLIAN = "Item_Rando_SoulStandoffishHylian",
    SOUL_HAGGLER = "Item_Rando_SoulHaggler",
    SOUL_UNDECIDED_SHOPPER = "Item_Rando_SoulUndecidedShopper",
    SOUL_PICKY_SHOPPER = "Item_Rando_SoulPickyShopper",
    SOUL_OVERWHELMED_SHOPPER = "Item_Rando_SoulOverwhelmedShopper",
    SOUL_TEMPLE_GUIDE = "Item_Rando_SoulTempleGuide",
    SOUL_ITCHY_DANCER = "Item_Rando_SoulItchyDancer",
    SOUL_BUG_AND_FISH_SELLER = "Item_Rando_SoulBugAndFishSeller",
    SOUL_CUCCO_GIRL = "Item_Rando_SoulCuccoGirl",
    SOUL_MILK_LOVER = "Item_Rando_SoulMilkLover",
    SOUL_IMPAS_HOUSEMATE = "Item_Rando_SoulImpasHousemate",
    SOUL_KAKARIKO_GREETER = "Item_Rando_SoulKakarikoGreeter",
    SOUL_GRAVEYARD_BOY = "Item_Rando_SoulGraveyardBoy",
    SOUL_GORONS = "Item_Rando_SoulGorons",
    SOUL_ZORAS = "Item_Rando_SoulZoras",
    SOUL_ICHIRO = "Item_Rando_SoulIchiro",
    SOUL_JIRO = "Item_Rando_SoulJiro",
    SOUL_SABOORO = "Item_Rando_SoulSabooro",
    SOUL_SHIRO = "Item_Rando_SoulShiro",
    SOUL_KAEPORA = "Item_Rando_SoulKaepora",
    SOUL_KNOW_IT_ALL_BROTHERS = "Item_Rando_SoulKnowItAllBrothers",
    SOUL_HONEY_AND_DARLING = "Item_Rando_SoulHoneyAndDarling",
    SOUL_KEESE = "Item_Rando_SoulKeese",
    SOUL_GUAY = "Item_Rando_SoulGuay",
    SOUL_SKULLTULA = "Item_Rando_SoulSkulltula",
    SOUL_SKULLWALLTULA = "Item_Rando_SoulSkullwalltula",
    SOUL_GOLD_SKULLTULA = "Item_Rando_SoulGoldSkulltula",
    SOUL_TEKTITE = "Item_Rando_SoulTektite",
    SOUL_DEKU_BABA = "Item_Rando_SoulDekuBaba",
    SOUL_DEKU_SCRUB = "Item_Rando_SoulDekuScrub",
    SOUL_LEEVER = "Item_Rando_SoulLeever",
    SOUL_OCTOROK = "Item_Rando_SoulOctorok",
    SOUL_SHABOM = "Item_Rando_SoulShabom",
    SOUL_BUBBLE = "Item_Rando_SoulBubble",
    SOUL_STALCHILD = "Item_Rando_SoulStalchild",
    SOUL_POE = "Item_Rando_SoulPoe",
    SOUL_SPIKE = "Item_Rando_SoulSpike",
    SOUL_SHELL_BLADE = "Item_Rando_SoulShellBlade",
    SOUL_STINGER = "Item_Rando_SoulStinger",
    SOUL_BIRI = "Item_Rando_SoulBiri",
    SOUL_BARI = "Item_Rando_SoulBari",
    SOUL_TAILPASARAN = "Item_Rando_SoulTailpasaran",
    SOUL_BABY_DODONGO = "Item_Rando_SoulBabyDodongo",
    SOUL_PARASITIC_TENTACLE = "Item_Rando_SoulParasiticTentacle",
    SOUL_GOHMA_EGG = "Item_Rando_SoulGohmaEgg",
    SOUL_STALFOS = "Item_Rando_SoulStalfos",
    SOUL_WOLFOS = "Item_Rando_SoulWolfos",
    SOUL_LIZALFOS = "Item_Rando_SoulLizalfos",
    SOUL_DINOLFOS = "Item_Rando_SoulDinolfos",
    SOUL_REDEAD = "Item_Rando_SoulRedead",
    SOUL_GIBDO = "Item_Rando_SoulGibdo",
    SOUL_LIKE_LIKE = "Item_Rando_SoulLikeLike",
    SOUL_IRON_KNUCKLE = "Item_Rando_SoulIronKnuckle",
    SOUL_FREEZARD = "Item_Rando_SoulFreezard",
    SOUL_TORCH_SLUG = "Item_Rando_SoulTorchSlug",
    SOUL_DODONGO = "Item_Rando_SoulDodongo",
    SOUL_PEAHAT = "Item_Rando_SoulPeahat",
    SOUL_MOBLIN = "Item_Rando_SoulMoblin",
    SOUL_WALLMASTER = "Item_Rando_SoulWallmaster",
    SOUL_FLOORMASTER = "Item_Rando_SoulFloormaster",
    SOUL_ARMOS = "Item_Rando_SoulArmos",
    SOUL_ANUBIS = "Item_Rando_SoulAnubis",
    SOUL_BEAMOS = "Item_Rando_SoulBeamos",
    SOUL_DARK_LINK = "Item_Rando_SoulDarkLink",
    SOUL_BIG_OCTO = "Item_Rando_SoulBigOcto",
    SOUL_FLARE_DANCER = "Item_Rando_SoulFlareDancer",
    SOUL_DEAD_HAND = "Item_Rando_SoulDeadHand",
    SOUL_POE_SISTERS = "Item_Rando_SoulPoeSisters",
    SOUL_GERUDO_THIEF = "Item_Rando_SoulGerudoThief",
    SOUL_BISCUIT = "Item_Rando_SoulBiscuit",
    SOUL_MOCHI = "Item_Rando_SoulMochi",
    SOUL_PRETZEL = "Item_Rando_SoulPretzel",
    SOUL_MAPLE = "Item_Rando_SoulMaple",
    SOUL_PUDDING = "Item_Rando_SoulPudding",
    SOUL_CROISSANT = "Item_Rando_SoulCroissant",
    SOUL_BEANS = "Item_Rando_SoulBeans",
    SOUL_PICKLE = "Item_Rando_SoulPickle",
    SOUL_DUMPLING = "Item_Rando_SoulDumpling",
    SOUL_NOODLE = "Item_Rando_SoulNoodle",
    SOUL_WAFFLES = "Item_Rando_SoulWaffles",
    SOUL_RICHARD = "Item_Rando_SoulRichard",
    KEY_GUARD_HOUSE = "Item_Rando_KeyGuardHouse",
    KEY_MARKET_BAZAAR = "Item_Rando_KeyMarketBazaar",
    KEY_MARKET_POTION_SHOP = "Item_Rando_KeyMarketPotionShop",
    KEY_MASK_SHOP = "Item_Rando_KeyMaskShop",
    KEY_MARKET_SHOOTING = "Item_Rando_KeyMarketShooting",
    KEY_BOWLING = "Item_Rando_KeyBowling",
    KEY_TREASURE_GAME = "Item_Rando_KeyTreasureGame",
    KEY_BOMBCHU_SHOP = "Item_Rando_KeyBombchuShop",
    KEY_RICHARDS_HOUSE = "Item_Rando_KeyRichardsHouse",
    KEY_ALLEY_HOUSE = "Item_Rando_KeyAlleyHouse",
    KEY_KAKARIKO_BAZAAR = "Item_Rando_KeyKakarikoBazaar",
    KEY_KAKARIKO_POTION_SHOP = "Item_Rando_KeyKakarikoPotionShop",
    KEY_BOSS_HOUSE = "Item_Rando_KeyBossHouse",
    KEY_GRANNYS_SHOP = "Item_Rando_KeyGrannysShop",
    KEY_SKULLTULA_HOUSE = "Item_Rando_KeySkulltulaHouse",
    KEY_IMPAS_HOUSE = "Item_Rando_KeyImpasHouse",
    KEY_WINDMILL = "Item_Rando_KeyWindmill",
    KEY_KAKARIKO_SHOOTING = "Item_Rando_KeyKakarikoShooting",
    KEY_DAMPES_HUT = "Item_Rando_KeyDampesHut",
    KEY_TALONS_HOUSE = "Item_Rando_KeyTalonsHouse",
    KEY_STABLES = "Item_Rando_KeyStables",
    KEY_HYLIA_LAB = "Item_Rando_KeyHyliaLab",
    KEY_FISHING_HOLE = "Item_Rando_KeyFishingHole",
    KEY_LINKS_HOUSE = "Item_Rando_KeyLinksHouse",
    KEY_MIDOS_HOUSE = "Item_Rando_KeyMidosHouse",
    KEY_KOKIRI_SHOP = "Item_Rando_KeyKokiriShop",
    KEY_SARIAS_HOUSE = "Item_Rando_KeySariasHouse",
    KEY_KNOW_IT_ALL_HOUSE = "Item_Rando_KeyKnowItAllHouse",
    KEY_TWINS_HOUSE = "Item_Rando_KeyTwinsHouse",
}

/// [`OURS`] by [`hash`], hashed as the crate compiles: every lookup asks
/// them first, and hashing them all each time cost more than the table
/// lookup after it.
const HASHES: [u64; OURS.len()] = {
    let mut hashes = [0; OURS.len()];
    let mut i = 0;
    while i < OURS.len() {
        hashes[i] = hash(OURS[i]);
        i += 1;
    }
    hashes
};

/// The name of ours hashed `hash`.
pub(super) fn hashed(hash: u64) -> Option<&'static str> {
    let at = HASHES.iter().position(|h| *h == hash)?;
    Some(OURS[at])
}

/// Whether `item` is one of our own, which no dump holds: its pack, rows and
/// save entries are written with the seed.
pub fn is_ours(item: &ItemName) -> bool {
    HASHES.contains(&item.0.0)
}

/// Every item of our own.
pub fn ours() -> impl Iterator<Item = ItemName> {
    HASHES.iter().map(|h| ItemName(Name(*h)))
}
