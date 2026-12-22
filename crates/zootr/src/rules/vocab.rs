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
use crate::door_keys::{self, doors::COUNT};
use crate::joined::joined;
use crate::known::{Name, actor, field, flag, flow, item, map, scene};
use crate::steps;
use crate::typed::words;

/// `item:<word>`: an actor Link holds, or a pickup that stands for one.
pub const ITEMS: &[(&str, &Name)] =
    &joined::<_, { OTHERS.len() + COUNT }>(OTHERS, &door_keys::WORDS);

const OTHERS: &[(&str, &Name)] = &[
    ("bolero-of-fire", item::MELODY_FIRE_BOLERO),
    ("bomb-bag", item::BOMB_BAG_SMALL),
    ("bombchu-bag", crate::bombchu_bags::SMALL),
    ("bombchus", item::BOMBCHU),
    ("bombchus-large", item::BOMBCHU_BUNDLE_LARGE),
    ("bombchus-medium", item::BOMBCHU_BUNDLE_MEDIUM),
    ("bombchus-small", item::BOMBCHU_BUNDLE_SMALL),
    ("biggorons-sword", item::SWORD_BIGGORON),
    ("boomerang", item::BOOMERANG),
    ("bottle", item::BOTTLE),
    ("bottle-big-poe", item::BOTTLE_BIG_POE),
    ("bottle-blue-fire", actor::ITEM_BOTTLE_BLUE_FIRE),
    ("bottle-blue-potion", item::BOTTLE_BLUE_POTION),
    ("bottle-bug", item::BOTTLE_BUG),
    ("bottle-fairy", item::BOTTLE_FAIRY),
    ("bottle-fish", item::BOTTLE_FISH),
    ("bottle-green-potion", item::BOTTLE_GREEN_POTION),
    ("bottle-poe", item::BOTTLE_POE),
    ("bottle-red-potion", item::BOTTLE_RED_POTION),
    ("bow", item::RANGE_BOW),
    ("broken-sword", item::BROKEN_SWORD),
    ("claim-check", item::CLAIM_CHECK),
    ("cojiro", item::COJIRO_CUCCO),
    ("cucco", item::ALARM_CUCCO),
    ("deku-shield-chest", actor::T_BOX_SHIELD_DEKU),
    ("deku-shield-pickup", actor::OBJ_SHIELD_DEKU),
    ("dins-fire", item::DIN_FIRE),
    ("eponas-song", item::MELODY_EPONA_SONG),
    ("double-magic", item::FAIRY_BLESS_MP_DOUBLE),
    ("eye-drops", item::EYE_DROP),
    ("eyeball-frog", item::EYEBALL_FROG),
    ("fairy-ocarina", item::OCARINA_FAIRY),
    ("farores-wind", item::FARORE_WIND),
    ("fire-arrows", item::ARROW_FIRE),
    ("fire-medallion", item::MEDAL_FIRE),
    ("forest-medallion", item::MEDAL_FOREST),
    ("gerudo-card", item::TOKEN_GERUDO),
    ("gold-skulltula-token", item::TOKEN_GOLD),
    ("golden-gauntlets", item::GAUNTLET_GOLD),
    ("goron-bracelet", item::GAUNTLET_GORON),
    ("goron-ruby", item::STONE_FIRE),
    ("goron-tunic", actor::ARMOR_ADULT_GORON),
    ("goron-tunic-pickup", actor::OBJ_ARMOR_GORON),
    ("hookshot", item::HOOKSHOT),
    ("hover-boots", item::HOVER_BOOT),
    ("hylian-shield-chest", actor::T_BOX_SHIELD_HYLIAN),
    ("ice-arrows", item::ARROW_ICE),
    ("improved-spin", item::FAIRY_BLESS_MP),
    ("iron-boots", item::HEAVY_BOOT),
    ("kokiri-emerald", item::STONE_FOREST),
    ("kokiri-sword", item::SWORD_KOKIRI),
    ("kokiri-wallet", crate::starter_bags::WALLET),
    ("adults-wallet", item::WALLET_MEDIUM),
    ("giants-wallet", item::WALLET_LARGE),
    ("power-bracelet", crate::power_bracelet::BRACELET),
    ("bronze-scale", crate::bronze_scale::SCALE),
    ("rocs-feather", crate::rocs_feather::FEATHER),
    ("lens-of-truth", item::GLASS_TRUTH),
    ("skull-mask", item::MASK_SKULL),
    ("gohma-soul", crate::souls::GOHMA),
    ("king-dodongo-soul", crate::souls::KING_DODONGO),
    ("barinade-soul", crate::souls::BARINADE),
    ("phantom-ganon-soul", crate::souls::PHANTOM_GANON),
    ("volvagia-soul", crate::souls::VOLVAGIA),
    ("morpha-soul", crate::souls::MORPHA),
    ("bongo-bongo-soul", crate::souls::BONGO_BONGO),
    ("twinrova-soul", crate::souls::TWINROVA),
    ("ganon-soul", crate::souls::GANON),
    ("mask-of-truth", item::MASK_TRUTH),
    ("light-arrows", item::ARROW_LIGHT),
    ("light-medallion", item::MEDAL_LIGHT),
    ("longshot", item::LONGSHOT),
    ("magic-bean", item::MAGIC_BEAN),
    ("magic-meter", crate::magic::meter::METER),
    ("master-sword", actor::WEAPON_SWORD_MASTER),
    ("megaton-hammer", item::HAMMER),
    ("milk", item::BOTTLE_MILK),
    ("minuet-of-forest", item::MELODY_FOREST_MINUET),
    ("mirror-shield", item::SHIELD_MIRROR),
    ("nayrus-love", item::NAYRU_LOVE),
    ("nocturne-of-shadow", item::MELODY_SHADOW_NOCTURNE),
    ("nut-bag", item::NUT_BAG_SMALL),
    ("ocarina-of-time", item::OCARINA_TIME),
    ("odd-mushroom", item::ODD_MUSHROOM),
    ("odd-powder", item::ODD_POWDER),
    ("poachers-saw", item::POACHER_SAW),
    ("pocket-cucco", item::POCKET_CUCCO),
    ("pocket-egg", item::POCKET_EGG),
    ("prelude-of-light", item::MELODY_LIGHT_PRELUDE),
    ("prescription", item::PRESCRIPTION),
    ("requiem-of-spirit", item::MELODY_SPIRIT_REQUIEM),
    ("rutos-letter", item::BOTTLE_LETTER),
    ("sarias-song", item::MELODY_SARIA_SONG),
    ("scarecrows-song", item::MELODY_SCARECROW_SONG),
    ("serenade-of-water", item::MELODY_WATER_SERENADE),
    ("shadow-medallion", item::MEDAL_SHADOW),
    ("silver-gauntlets", item::GAUNTLET_SILVER),
    ("silver-scale", item::SCALE_SILVER),
    ("slingshot", item::RANGE_SLING_SHOT),
    ("song-of-storms", item::MELODY_STORM_SONG),
    ("song-of-time", item::MELODY_TIME_SONG),
    ("spirit-medallion", item::MEDAL_SPIRIT),
    ("stick-bag", item::STICK_BAG_SMALL),
    ("suns-song", item::MELODY_SUN_SONG),
    ("water-medallion", item::MEDAL_WATER),
    ("zeldas-letter", item::ZELDA_LETTER),
    ("zeldas-lullaby", item::MELODY_ZELDA_LULLABY),
    ("zora-sapphire", item::STONE_WATER),
    ("zora-tunic", actor::ARMOR_ADULT_ZORA),
    ("zora-tunic-pickup", actor::OBJ_ARMOR_ZORA),
];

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

fn find(table: &[(&str, &'static Name)], word: &str) -> Option<&'static Name> {
    table.iter().find(|(w, _)| *w == word).map(|(_, n)| *n)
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
        Some(("item", w)) => find(ITEMS, w).map(|n| n.get().to_owned()),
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
    let item = ITEMS.iter().find(|(_, n)| n.get() == base);
    match item
        .map(|(w, _)| format!("item:{w}"))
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

    type Rows = Vec<(&'static str, &'static Name)>;

    fn every_table() -> [(&'static str, Rows); 4] {
        let beats = Beat::ALL.iter().map(|b| (b.word(), b.name()));
        let events = Event::ALL.iter().map(|e| (e.word(), e.name()));
        let places = Place::ALL.iter().map(|p| (p.word(), p.name()));
        [
            ("item", ITEMS.to_vec()),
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
            .filter(|(kind, _)| *kind != "place")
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
                // export and the probes, so it stays without a rule.
                "place" => false,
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
