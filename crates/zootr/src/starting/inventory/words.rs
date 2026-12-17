//! The words `--start` and a saved start inventory name items by, one per
//! grid actor.

use anyhow::{Context, Result, bail};

use super::{ARSENAL, HEARTS, NONE, RUPEE_WORD, Start};
use crate::bombchu_bags;
use crate::door_keys::{self, doors::COUNT};
use crate::inventory::{self, Section};
use crate::joined::joined;
use crate::known::{Name, actor, field, item};
use crate::magic::meter;

/// Every grid actor's word, as a player would say it. Rule-file words
/// (`rules::vocab`) are spelled the same.
pub const WORDS: &[(&str, &Name)] =
    &joined::<_, { OTHERS.len() + COUNT }>(OTHERS, &door_keys::WORDS);

#[rustfmt::skip]
const OTHERS: &[(&str, &Name)] = &[
    ("stick-bag", item::STICK_BAG_SMALL), ("big-stick-bag", item::STICK_BAG_MEDIUM), ("biggest-stick-bag", item::STICK_BAG_LARGE),
    ("deku-sticks", item::DEKU_STICK),
    ("nut-bag", item::NUT_BAG_SMALL), ("big-nut-bag", item::NUT_BAG_MEDIUM), ("biggest-nut-bag", item::NUT_BAG_LARGE),
    ("deku-nuts", item::DEKU_NUT),
    ("bomb-bag", item::BOMB_BAG_SMALL), ("big-bomb-bag", item::BOMB_BAG_MEDIUM), ("biggest-bomb-bag", item::BOMB_BAG_LARGE),
    ("bombs", item::BOMB),
    ("bow", actor::WEAPON_RANGE_BOW), ("arrows", item::ARROW_NORMAL),
    ("fire-arrows", item::ARROW_FIRE), ("dins-fire", item::DIN_FIRE),
    ("slingshot", actor::WEAPON_RANGE_SLING_SHOT), ("deku-seeds", item::DEKU_SEED),
    ("fairy-ocarina", item::OCARINA_FAIRY), ("ocarina-of-time", item::OCARINA_TIME),
    ("bombchu-bag", bombchu_bags::SMALL), ("big-bombchu-bag", bombchu_bags::MEDIUM), ("biggest-bombchu-bag", bombchu_bags::LARGE),
    ("bombchus", item::BOMBCHU),
    ("hookshot", item::HOOKSHOT), ("longshot", item::LONGSHOT),
    ("ice-arrows", item::ARROW_ICE), ("farores-wind", item::FARORE_WIND),
    ("boomerang", item::BOOMERANG), ("lens-of-truth", actor::ARMOR_GLASS_TRUTH),
    ("magic-beans", item::MAGIC_BEAN), ("megaton-hammer", item::HAMMER),
    ("light-arrows", item::ARROW_LIGHT), ("nayrus-love", item::NAYRU_LOVE),
    ("bottle-1", field::BOTTLE_A), ("bottle-2", field::BOTTLE_B), ("bottle-3", field::BOTTLE_C), ("bottle-4", field::BOTTLE_D),
    ("bottle-5", field::BOTTLE_E), ("business-scrub-seeds", item::SCRUB_BUSINESS_SEED),
    ("weird-egg", item::WEIRD_EGG), ("cucco", item::ALARM_CUCCO), ("zeldas-letter", item::ZELDA_LETTER),
    ("keaton-mask", actor::ARMOR_CHILD_MASK_KEATON), ("skull-mask", actor::ARMOR_CHILD_MASK_SKULL),
    ("spooky-mask", actor::ARMOR_CHILD_MASK_SPOOKY), ("bunny-hood", actor::ARMOR_CHILD_MASK_BUNNY),
    ("goron-mask", actor::ARMOR_CHILD_MASK_GORON), ("zora-mask", actor::ARMOR_CHILD_MASK_ZORA),
    ("gerudo-mask", actor::ARMOR_CHILD_MASK_GERUDO), ("mask-of-truth", actor::ARMOR_CHILD_MASK_TRUTH),
    ("pocket-egg", item::POCKET_EGG), ("pocket-cucco", item::POCKET_CUCCO), ("cojiro", item::COJIRO_CUCCO),
    ("odd-mushroom", item::ODD_MUSHROOM), ("odd-powder", item::ODD_POWDER), ("poachers-saw", item::POACHER_SAW),
    ("broken-sword", item::BROKEN_SWORD), ("prescription", item::PRESCRIPTION), ("eyeball-frog", item::EYEBALL_FROG),
    ("eye-drops", item::EYE_DROP), ("claim-check", item::CLAIM_CHECK),
    ("kokiri-sword", actor::WEAPON_SWORD_KOKIRI), ("master-sword", actor::WEAPON_SWORD_MASTER),
    ("giants-knife", actor::WEAPON_SWORD_GIANT), ("biggorons-sword", actor::WEAPON_SWORD_BIGGORON),
    ("deku-shield", actor::WEAPON_SHIELD_DEKU), ("hylian-shield", actor::WEAPON_SHIELD_HYLIAN),
    ("mirror-shield", actor::WEAPON_SHIELD_MIRROR),
    ("kokiri-tunic", actor::ARMOR_ADULT_NORMAL), ("goron-tunic", actor::ARMOR_ADULT_GORON), ("zora-tunic", actor::ARMOR_ADULT_ZORA),
    ("iron-boots", actor::ARMOR_ADULT_HEAVY_BOOT), ("hover-boots", actor::ARMOR_ADULT_HOVER_BOOT),
    ("rocs-feather", crate::rocs_feather::FEATHER),
    ("power-bracelet", crate::power_bracelet::BRACELET), ("goron-bracelet", actor::ARMOR_CHILD_GAUNTLET_GORON), ("silver-gauntlets", actor::ARMOR_ADULT_GAUNTLET_SILVER),
    ("golden-gauntlets", actor::ARMOR_ADULT_GAUNTLET_GOLD),
    ("bronze-scale", crate::bronze_scale::SCALE), ("silver-scale", item::SCALE_SILVER), ("golden-scale", item::SCALE_GOLD),
    ("adults-wallet", item::WALLET_MEDIUM), ("giants-wallet", item::WALLET_LARGE),
    ("quiver", item::QUIVER_SMALL), ("big-quiver", item::QUIVER_MEDIUM), ("biggest-quiver", item::QUIVER_LARGE),
    ("bullet-bag", item::BULLET_BAG_SMALL), ("big-bullet-bag", item::BULLET_BAG_MEDIUM), ("biggest-bullet-bag", item::BULLET_BAG_LARGE),
    ("heart-pieces", actor::OBJ_HEART_PIECE),
    ("magic-meter", meter::METER), ("double-magic", item::FAIRY_BLESS_MP_DOUBLE),
    ("improved-spin", item::FAIRY_BLESS_MP), ("double-defense", item::FAIRY_BLESS_DEFENSE_DOUBLE),
    ("gerudo-card", item::TOKEN_GERUDO), ("stone-of-agony", item::AGONY_STONE),
    ("gold-skulltula-tokens", item::TOKEN_GOLD),
    ("zeldas-lullaby", item::MELODY_ZELDA_LULLABY), ("eponas-song", item::MELODY_EPONA_SONG),
    ("sarias-song", item::MELODY_SARIA_SONG), ("suns-song", item::MELODY_SUN_SONG),
    ("song-of-time", item::MELODY_TIME_SONG), ("song-of-storms", item::MELODY_STORM_SONG),
    ("scarecrows-song", item::MELODY_SCARECROW_SONG),
    ("minuet-of-forest", item::MELODY_FOREST_MINUET), ("bolero-of-fire", item::MELODY_FIRE_BOLERO),
    ("serenade-of-water", item::MELODY_WATER_SERENADE), ("requiem-of-spirit", item::MELODY_SPIRIT_REQUIEM),
    ("nocturne-of-shadow", item::MELODY_SHADOW_NOCTURNE), ("prelude-of-light", item::MELODY_LIGHT_PRELUDE),
    ("kokiri-emerald", item::STONE_FOREST), ("goron-ruby", item::STONE_FIRE), ("zora-sapphire", item::STONE_WATER),
    ("forest-medallion", item::MEDAL_FOREST), ("fire-medallion", item::MEDAL_FIRE), ("water-medallion", item::MEDAL_WATER),
    ("spirit-medallion", item::MEDAL_SPIRIT), ("shadow-medallion", item::MEDAL_SHADOW), ("light-medallion", item::MEDAL_LIGHT),
    ("gohma-soul", crate::souls::GOHMA), ("king-dodongo-soul", crate::souls::KING_DODONGO), ("barinade-soul", crate::souls::BARINADE),
    ("phantom-ganon-soul", crate::souls::PHANTOM_GANON), ("volvagia-soul", crate::souls::VOLVAGIA), ("morpha-soul", crate::souls::MORPHA),
    ("bongo-bongo-soul", crate::souls::BONGO_BONGO), ("twinrova-soul", crate::souls::TWINROVA), ("ganon-soul", crate::souls::GANON),
];

/// Grid sections a new game can't start holding: too much of the game
/// reads the stones and medallions as quest progress.
pub const BARRED: [Section; 2] = [Section::Stones, Section::Medallions];

/// `--start`'s `WORD[=N]`: a word it takes, and how many, 1 unless said.
pub fn parse(arg: &str) -> Result<(String, i32)> {
    if arg == NONE {
        return Ok((NONE.into(), 0));
    }
    let (word, n) = match arg.split_once('=') {
        Some((w, n)) => (w, n.parse().with_context(|| format!("{n} isn't a count"))?),
        None => (arg, 1),
    };
    Start::default().add(word, n)?;
    Ok((word.to_owned(), n))
}

/// Every word `--start` takes, as its help lists them.
pub fn word_list() -> Vec<String> {
    let items = WORDS.iter().filter(|(_, a)| !barred(a)).map(|(w, _)| *w);
    let all = items
        .chain([HEARTS, RUPEE_WORD, NONE, ARSENAL])
        .map(str::to_owned);
    let lines = crate::progressive::NAMED.iter().map(|l| l.word());
    all.chain(lines).collect()
}

/// What to pass instead of `word`, a start's word for a count or a
/// whole start that no give grants.
pub fn ungiven(word: &str) -> Option<&'static str> {
    match word {
        HEARTS => Some("a heart count, not an item: write Link's life in `defaults`"),
        RUPEE_WORD => Some("a count, not an item: write the rupees in `defaults`"),
        NONE => Some("a start of nothing, not an item: leave it out"),
        ARSENAL => Some("a start's whole kit, not an item: give its items by name"),
        _ => None,
    }
}

/// What a give's word names, by any name `find` of kind item lists.
pub enum Given<'a> {
    /// A progressive line, by its id or word.
    Line(&'static crate::progressive::Line),
    /// A start's word: the pouch actor it stands for.
    Pouch(&'static Name),
    /// A word that is no item.
    Instead(NotAnItem<'a>),
    /// Any other name, an actor's as it is.
    Actor(&'a str),
}

/// A give word that is no item, and what to pass instead ([`ungiven`]):
/// the one wording of that refusal.
pub struct NotAnItem<'a> {
    pub word: &'a str,
    pub instead: &'static str,
}

impl std::fmt::Display for NotAnItem<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} is {}", self.word, self.instead)
    }
}

/// What `word` names as a give.
pub fn given(word: &str) -> Given<'_> {
    let line = crate::progressive::by_id(word).or_else(|| crate::progressive::by_word(word));
    if let Some(line) = line {
        return Given::Line(line);
    }
    if let Some(instead) = ungiven(word) {
        return Given::Instead(NotAnItem { word, instead });
    }
    match WORDS.iter().find(|(w, _)| *w == word) {
        Some((_, actor)) => Given::Pouch(actor),
        None => Given::Actor(word),
    }
}

/// A new game's give for each of `words`: the pouch actors the seed takes,
/// a line's id levelled by its repeats. Fails on a word that is no item.
pub fn seed_gives(words: &[String]) -> Result<Vec<String>> {
    let actors = (words.iter())
        .map(|word| match given(word) {
            Given::Line(line) => Ok(line.id()),
            Given::Pouch(actor) => Ok(actor.get().to_owned()),
            Given::Instead(miss) => bail!("{miss}"),
            Given::Actor(actor) => Ok(actor.to_owned()),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(crate::progressive::leveled(&actors))
}

/// [`word_list`] as one line.
pub fn words() -> String {
    word_list().join(", ")
}

/// Whether grid actor `a` is a stone or medallion, which no new game
/// starts with.
pub(super) fn barred(a: &Name) -> bool {
    inventory::section(a).is_some_and(|s| BARRED.contains(&s))
}

/// The grid actor `word` names, none for a heart or rupee count. Fails on
/// a word `--start` doesn't take.
pub(super) fn actor_of(word: &str) -> Result<Option<&'static Name>> {
    if word == HEARTS || word == RUPEE_WORD {
        return Ok(None);
    }
    let found = WORDS.iter().find(|(w, _)| *w == word);
    match found {
        Some((_, a)) if !barred(a) => Ok(Some(*a)),
        _ => {
            let all = words();
            let near = crate::nearest::offer(word, all.split(", "));
            bail!("a new game can't start with {word}. `--start` takes {all}{near}")
        }
    }
}

pub(super) fn word_of(actor: &Name) -> Result<&'static str> {
    let w = WORDS.iter().find(|(_, a)| *a == actor);
    w.map(|(w, _)| *w)
        .with_context(|| format!("{actor} has no word"))
}

#[cfg(test)]
mod tests {
    use super::super::ALWAYS;
    use super::*;

    #[test]
    fn every_grid_actor_has_one_word_and_every_word_one_actor() {
        for h in inventory::held() {
            let n = WORDS.iter().filter(|(_, a)| *a == h.actor).count();
            let want = if ALWAYS.contains(&h.actor) { 0 } else { 1 };
            assert_eq!(n, want, "{:?}", h.actor);
        }
        let grid: Vec<_> = inventory::held().into_iter().map(|h| h.actor).collect();
        for (w, a) in WORDS {
            assert!(grid.contains(a), "{w}");
            assert_eq!(WORDS.iter().filter(|(o, _)| o == w).count(), 1, "{w}");
        }
    }
}
