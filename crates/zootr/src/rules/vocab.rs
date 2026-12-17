//! The words the rule files use for the game's own names. Each word maps
//! to a `known` const, so no rule file spells a name out: `item:kokiri-sword`
//! is an item, `beat:gohma` a boss defeat, `event:carpenters-freed` a story
//! event, and a place is its node's word.
//! A word the table lacks is an error naming the word.
//!
//! Words are lowercase and hyphenated, as a player would say them. A place
//! keeps its era suffix, so the graph has the nodes the game's data does.

use anyhow::{Context, Result, bail};

use super::Expr;
use super::item::{BEAT, EVENT, ITEM_PREFIXES, held};
use crate::door_keys::{self, doors::COUNT};
use crate::joined::joined;
use crate::known::{Name, actor, field, flag, flow, item, map, scene};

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

/// `beat:<word>`: a boss defeat, held like an item. The const names the
/// boss, and the item is `BEAT` and that name.
pub const BEATS: &[(&str, &Name)] = &[
    ("barinade", field::BARINADE),
    ("bongo-bongo", field::BONGO_BONGO),
    ("gohma", field::GOHMA),
    ("king-dodongo", field::KING_DODONGO),
    ("morpha", field::MORPHA),
    ("phantom-ganon", field::PHANTOM_GANON),
    ("twinrova", field::TWINROVA),
    ("volvagia", field::VOLVAGIA),
];

/// `event:<word>`: a story event, held like an item. The const names the
/// event, and the item is `EVENT` and that name.
pub const EVENTS: &[(&str, &Name)] = &[
    ("carpenters-freed", flow::MEET_FOUR_CARPENTER_CLEAR_EVENT),
    ("field-note-07", flag::HAVE_READ_HRL_FIELD_NOTE07),
    ("field-note-11", flag::HAVE_READ_HRL_FIELD_NOTE11),
    ("jabu-opened", flag::JAB_JAB_OPENED_MOUTH),
    ("met-zelda", field::HYRULE_FIELD_DOOR_OF_TIME_SEND_OFF),
    ("moat-scene", scene::MELODY_GET_TIME),
    ("prelude-scene", flag::MARKET_ADULT_GET_LIGHT_PRELUDE),
    // The child plays the song for Pierre at Lake Hylia, which asks for it.
    (
        "recorded-scarecrows-song",
        flag::ASK_BONOORU_LISTENTOTHESONG,
    ),
];

/// What a word promises about a quest: once Link has the word, the quest
/// is at that step or past it. The quest gate audit reads it, and a test
/// checks each row against the flag map.
pub const IMPLIES: &[(&str, &Name, &str)] = &[
    ("event:met-zelda", flow::DOOR_OF_TIME, "Step02"),
    ("event:moat-scene", flow::DOOR_OF_TIME, "Step05"),
    ("beat:phantom-ganon", flow::SAGE_OF_FOREST, "Complete"),
    ("beat:volvagia", flow::SAGE_OF_FIRE, "Complete"),
    ("beat:morpha", flow::SAGE_OF_WATER, "Complete"),
    ("beat:bongo-bongo", flow::SAGE_OF_SHADOW, "Complete"),
    ("beat:twinrova", flow::SAGE_OF_SPIRIT, "Complete"),
];

/// How the save shows a `beat:` or `event:` word done. The tracker reads
/// it, so a check behind an event Link hasn't done yet isn't shown
/// available. The word is the boss or the event wherever it happens, so a
/// boss fought behind another dungeon's door reads the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// The quest at this step or past it.
    Step(&'static Name, &'static str),
    /// The word's own [`EVENTS`] name is a saved Bool, set once done.
    Bool,
    /// The word's own [`EVENTS`] name is a flow, done once it has played.
    Played,
}

/// The [`Done`] rows [`IMPLIES`] doesn't hold. Each Spiritual Stone's
/// quest reaches Complete in the scene after its boss's blue warp, not at
/// the kill, and Complete is what the Bombchu Bowling Alley, the Bombchu
/// Shop and the Door of Time read (#1391). They stay out of [`IMPLIES`],
/// which derive reads. The recording row is here rather than in [`IMPLIES`]:
/// the flag map finds no event node that promises the step for its name, so
/// the row can't be checked the way an `implies` row is.
const DONE: &[(&str, Done)] = &[
    (
        "beat:gohma",
        Done::Step(flow::GET_STONE_OF_FOREST, "Complete"),
    ),
    (
        "beat:king-dodongo",
        Done::Step(flow::GET_STONE_OF_FIRE, "Complete"),
    ),
    (
        "beat:barinade",
        Done::Step(flow::GET_STONE_OF_WATER, "Complete"),
    ),
    // What the valley reads since the seed points it at the clear event
    // (`carpenters::valley`).
    ("event:carpenters-freed", Done::Played),
    ("event:field-note-07", Done::Bool),
    ("event:field-note-11", Done::Bool),
    ("event:jabu-opened", Done::Bool),
    ("event:prelude-scene", Done::Bool),
    // The child played the song for Pierre: the quest is at that step or past
    // it, which is what the tracker reads before Bonooru's check is available.
    (
        "event:recorded-scarecrows-song",
        Done::Step(flow::SUB_EVENT_GET_SCARECROW, "MeetPierre"),
    ),
];

/// Each `beat:` and `event:` word's [`Done`]: [`IMPLIES`]'s rows, then
/// [`DONE`]'s.
pub fn done() -> impl Iterator<Item = (&'static str, Done)> {
    let implied = IMPLIES
        .iter()
        .map(|&(w, quest, step)| (w, Done::Step(quest, step)));
    implied.chain(DONE.iter().copied())
}

/// The save value that says `word`, a `beat:` or `event:` word, is done
/// as `done` reads it: a quest's saved step, or a Bool.
pub fn done_key(word: &str, done: Done) -> Result<String> {
    let own = || {
        let bare = word.strip_prefix("event:").unwrap_or(word);
        find(EVENTS, bare).with_context(|| format!("{word} has no event name"))
    };
    Ok(match done {
        Done::Step(quest, _) => format!("{}{}", crate::steps::SAVED, quest.get()),
        Done::Bool => own()?.get().to_owned(),
        Done::Played => crate::cutscenes::played_flag(own()?.get()),
    })
}

/// The `beat:` or `event:` word an item id stands for: `beat:gohma` for
/// `BEAT` and Gohma's name.
pub fn word_of(id: &str) -> Option<String> {
    let tables = [("beat", BEAT, BEATS), ("event", EVENT, EVENTS)];
    tables.into_iter().find_map(|(kind, prefix, table)| {
        let name = id.strip_prefix(prefix)?;
        let (word, _) = table.iter().find(|(_, n)| n.get() == name)?;
        Some(format!("{kind}:{word}"))
    })
}

/// A place node. A word with no era is a dungeon or a boss room.
pub const PLACES: &[(&str, &Name)] = &[
    ("barinade-room", map::BARINADE_STAGE),
    ("bongo-bongo-room", map::BONGO_BONGO_STAGE),
    ("boss-rush-rest-room", map::BOSS_RUSH_INTERVAL_ROOM),
    ("bottom-of-the-well", map::BOTTOM_OF_THE_WELL),
    (
        "death-mountain-crater-adult",
        map::DEATH_MOUNTAIN_CRATER_ADULT,
    ),
    (
        "death-mountain-crater-child",
        map::DEATH_MOUNTAIN_CRATER_CHILD,
    ),
    (
        "death-mountain-trail-adult",
        map::DEATH_MOUNTAIN_TRAIL_ADULT,
    ),
    (
        "death-mountain-trail-child",
        map::DEATH_MOUNTAIN_TRAIL_CHILD,
    ),
    ("deku-tree", map::INSIDE_THE_DEKU_TREE),
    ("desert-colossus-adult", map::DESERT_COLOSSUS_ADULT),
    ("desert-colossus-child", map::DESERT_COLOSSUS_CHILD),
    ("dodongos-cavern", map::DODONGO_CAVERN),
    ("fire-temple", map::FIRE_TEMPLE),
    ("forest-temple", map::FOREST_TEMPLE),
    ("ganondorf-room", map::GANONDORF_STAGE),
    ("ganons-castle", map::GANON_CASTLE),
    ("gerudo-fortress-adult", map::GERUDO_FORTRESS_ADULT),
    ("gerudo-training-ground", map::GERUDO_TRAINING_GROUND),
    ("gerudo-valley-adult", map::GERUDO_VALLEY_ADULT),
    ("gerudo-valley-child", map::GERUDO_VALLEY_CHILD),
    ("gohma-room", map::GOHMA_STAGE),
    ("goron-city-adult", map::GORON_CITY_ADULT),
    ("goron-city-child", map::GORON_CITY_CHILD),
    ("graveyard-adult", map::GRAVEYARD_ADULT),
    ("graveyard-child", map::GRAVEYARD_CHILD),
    ("haunted-wasteland-adult", map::HOUNTED_WASTELAND_ADULT),
    ("haunted-wasteland-child", map::HOUNTED_WASTELAND_CHILD),
    ("hyrule-castle", map::HYRULE_CASTLE),
    ("hyrule-field-adult", map::HYRULE_FIELD_ADULT),
    ("hyrule-field-child", map::HYRULE_FIELD_CHILD),
    ("ice-cavern", map::ICE_CAVERN),
    ("inside-ganons-castle", map::INSIDE_GANON_CASTLE),
    ("jabu-jabu", map::INSIDE_JABU_JABU_BELLY),
    ("kakariko-village-adult", map::KAKARIKO_VILLAGE_ADULT),
    (
        "kakariko-village-adult-alternative",
        map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE,
    ),
    ("kakariko-village-child", map::KAKARIKO_VILLAGE_CHILD),
    ("king-dodongo-room", map::DODONGO_STAGE),
    ("kokiri-forest-adult", map::KOKIRI_FOREST_ADULT),
    ("kokiri-forest-child", map::KOKIRI_FOREST_CHILD),
    ("lost-woods-adult", map::LOST_WOOD_ADULT),
    ("lost-woods-child", map::LOST_WOOD_CHILD),
    ("market-adult", map::MARKET_ADULT),
    ("market-child", map::MARKET_CHILD),
    ("morpha-room", map::MORPHA_STAGE),
    ("phantom-ganon-room", map::PHANTOM_GANON_STAGE),
    (
        "sacred-forest-meadow-adult",
        map::SACRED_FOREST_MEADOW_ADULT,
    ),
    (
        "sacred-forest-meadow-child",
        map::SACRED_FOREST_MEADOW_CHILD,
    ),
    ("shadow-temple", map::SHADOW_TEMPLE),
    ("spirit-temple", map::SPIRIT_TEMPLE),
    ("twinrova-room", map::TWINROVA_STAGE),
    ("volvagia-room", map::VOLVAGIA_STAGE),
    ("water-temple", map::WATER_TEMPLE),
    ("zora-domain-adult", map::ZORA_DOMAIN_ADULT),
    (
        "zora-domain-adult-alternative",
        map::ZORA_DOMAIN_ADULT_ALTERNATIVE,
    ),
    ("zora-domain-child", map::ZORA_DOMAIN_CHILD),
    ("zora-fountain-adult", map::ZORA_FOUNTAIN_ADULT),
    ("zora-fountain-child", map::ZORA_FOUNTAIN_CHILD),
    ("zora-river-adult", map::ZORA_RIVER_ADULT),
    ("zora-river-child", map::ZORA_RIVER_CHILD),
];

fn find(table: &[(&str, &'static Name)], word: &str) -> Option<&'static Name> {
    table.iter().find(|(w, _)| *w == word).map(|(_, n)| *n)
}

/// The game's name for a place word, as the world graph spells its node.
pub fn node(word: &str) -> Result<String> {
    match find(PLACES, word) {
        Some(name) => Ok(name.get().to_owned()),
        None => bail!("unknown place `{word}`"),
    }
}

/// The place word for a node, if the table has one.
pub fn place_word(node: &str) -> Option<&'static str> {
    PLACES.iter().find(|(_, n)| **n == *node).map(|(w, _)| *w)
}

/// What an `item:`, `beat:` or `event:` word stands for, any `*n` count
/// kept. The item behind a beat is `BEAT` and the boss's name, and behind
/// an event `EVENT` and the event's.
pub fn id(word: &str) -> Result<String> {
    let (base, count) = counted(word);
    let id = match base.split_once(':') {
        Some(("item", w)) => find(ITEMS, w).map(|n| n.get().to_owned()),
        Some(("beat", w)) => find(BEATS, w).map(|n| format!("{BEAT}{}", n.get())),
        Some(("event", w)) => find(EVENTS, w).map(|n| format!("{EVENT}{}", n.get())),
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
        .or_else(|| word_of(base))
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

    type Table = &'static [(&'static str, &'static Name)];

    fn every_table() -> [(&'static str, Table); 4] {
        [
            ("item", ITEMS),
            ("beat", BEATS),
            ("event", EVENTS),
            ("place", PLACES),
        ]
    }

    #[test]
    fn every_entry_resolves_against_the_dump() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let missing: Vec<_> = every_table()
            .into_iter()
            .flat_map(|(kind, table)| table.iter().map(move |(w, n)| (kind, *w, *n)))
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
                assert!(words.insert(*word), "{kind} word `{word}` twice");
                assert!(
                    consts.insert(name.0),
                    "{kind} word `{word}` repeats a const"
                );
            }
        }
    }

    #[test]
    fn every_beat_and_event_says_how_the_save_shows_it_done() {
        let words: BTreeSet<String> = (BEATS.iter().map(|(w, _)| format!("beat:{w}")))
            .chain(EVENTS.iter().map(|(w, _)| format!("event:{w}")))
            .collect();
        let rows: Vec<&str> = done().map(|(w, _)| w).collect();
        let listed: BTreeSet<String> = rows.iter().map(|w| (*w).to_owned()).collect();
        assert_eq!(rows.len(), listed.len(), "a word twice");
        assert_eq!(listed, words);
        for w in &words {
            assert_eq!(word_of(&id(w).unwrap()).as_deref(), Some(w.as_str()));
        }
    }

    #[test]
    fn every_word_spells_back_from_its_id() {
        let words = (every_table().into_iter())
            .filter(|(kind, _)| *kind != "place")
            .flat_map(|(kind, table)| table.iter().map(move |(w, _)| format!("{kind}:{w}")));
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
        for (word, done) in done() {
            let key = done_key(word, done).unwrap();
            let hash = ounce_formats::murmur3(key.as_bytes());
            match done {
                Done::Step(_, step) => {
                    let steps = gd.enum_values(&key).unwrap_or_default();
                    assert!(
                        steps.iter().any(|s| s == step),
                        "{word}: {key} has no {step}"
                    );
                }
                Done::Bool | Done::Played => {
                    assert_eq!(gd.kind(hash), Some("Bool"), "{word}: {key}");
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
            .flat_map(|(kind, table)| table.iter().map(move |(w, _)| (kind, *w)))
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
        for (word, _) in PLACES {
            assert_eq!(place_word(&node(word).unwrap()), Some(*word));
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
