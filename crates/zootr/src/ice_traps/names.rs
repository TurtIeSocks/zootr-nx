//! A disguised trap's name: its disguise's, made to look almost right
//! from the words of the language's own text ("Hoot" for "Hook"). See
//! `docs/superpowers/specs/2026-12-02-ice-trap-names-design.md`.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;

use anyhow::{Context, Result};
use ounce_formats::{Msbt, Part, messages};
use roead::sarc::Sarc;

use crate::known::field;
use crate::rng::Rng;
use crate::settings::IceTrapNames;

/// Words a name never takes, though the text has them.
const BLOCKED: &[&str] = &[];
/// Vowels of every script a language writes words in: Latin with its
/// accents, and Cyrillic. A word has one script, so one set does for all.
const VOWELS: &str = "aeiouyàáâäãåæèéêëìíîïòóôöõøùúûüýÿœаеёиоуыэюя";
/// The credits' message files, left out of the word list: they name the
/// game's real staff.
const STAFF: &str = "StaffRollMsg/";
/// What a changed vowel becomes, per script.
const LATIN: [char; 5] = ['a', 'e', 'i', 'o', 'u'];
const CYRILLIC: [char; 5] = ['а', 'е', 'и', 'о', 'у'];
/// The shortest word a name changes or the list keeps.
const SHORTEST: usize = 3;
/// How often the text must use a word for the list to keep it.
const FEWEST: u32 = 2;
/// How many of each word's best candidates the roll picks from.
const BEST: usize = 3;

/// How one trap is named, and the roll it names itself with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trick {
    pub how: IceTrapNames,
    pub roll: u64,
}

/// One language's words: how often its text uses each, by its first
/// letter and by its consonants.
pub struct Words {
    count: HashMap<String, u32>,
    by_first: HashMap<char, Vec<String>>,
    by_consonants: HashMap<String, Vec<String>>,
}

impl Words {
    /// The words of `texts`, lower case: those of [`SHORTEST`] letters or
    /// more, with a vowel, used [`FEWEST`] times or more, and never a letter
    /// three times over, which leaves out drawls ("Hooo"). Capitalised
    /// words stay: German writes every noun so, and the game's own names
    /// (Armos, Leever) make good look-alikes.
    pub fn new<'a>(texts: impl IntoIterator<Item = &'a str>) -> Self {
        let mut count: HashMap<String, u32> = HashMap::new();
        for text in texts {
            for (_, word) in words(text) {
                *count.entry(word.to_lowercase()).or_default() += 1;
            }
        }
        count.retain(|w, n| {
            *n >= FEWEST && changeable(w) && !drawled(w) && !BLOCKED.contains(&w.as_str())
        });
        let (mut by_first, mut by_consonants) = (HashMap::new(), HashMap::new());
        for w in count.keys() {
            let first = w.chars().next().expect("a kept word has letters");
            by_first
                .entry(first)
                .or_insert_with(Vec::new)
                .push(w.clone());
            (by_consonants.entry(consonants(w)))
                .or_insert_with(Vec::new)
                .push(w.clone());
        }
        Self {
            count,
            by_first,
            by_consonants,
        }
    }

    /// The words of every message in one language's archive but the
    /// credits ([`STAFF`]).
    pub fn of(sarc: &Sarc) -> Result<Self> {
        let mut texts = vec![];
        let files = sarc
            .files()
            .filter(|f| !f.name().is_some_and(|n| n.starts_with(STAFF)));
        for f in files {
            texts.extend(messages(f.data())?.into_values());
        }
        Ok(Self::new(texts.iter().map(String::as_str)))
    }

    fn has(&self, word: &str) -> bool {
        self.count.contains_key(word)
    }

    /// The listed words that look most like `word` (lower case), best
    /// first: near ones (same first letter, a few letters different) and
    /// ones with the same consonants, never a form of `word` itself
    /// ([`form_of`]).
    fn like(&self, word: &str) -> Vec<&str> {
        let chars: Vec<char> = word.chars().collect();
        let near = (chars.len() / 3).max(1);
        let first = self.by_first.get(&chars[0]).into_iter().flatten();
        let first = first.filter(|c| c.chars().count().abs_diff(chars.len()) <= 1);
        let first = first.map(|c| (c, near));
        let same = (self
            .by_consonants
            .get(&consonants(word))
            .into_iter()
            .flatten())
        .map(|c| (c, 2));
        let mut found: Vec<(usize, &str)> = (first.chain(same))
            .filter(|(c, _)| !form_of(word, c))
            .filter_map(|(c, most)| {
                let d = distance(&chars, c);
                (d <= most).then_some((d, c.as_str()))
            })
            .collect();
        found.sort_by_key(|&(d, c)| (d, Reverse(self.count[c]), c));
        found.dedup_by_key(|&mut (_, c)| c);
        found.into_iter().take(BEST).map(|(_, c)| c).collect()
    }

    /// What `word` (as written) can become, cased like it: its look-alikes,
    /// or with none, a look-alike of one half when it's two listed words.
    fn options(&self, word: &str) -> Vec<String> {
        let low = word.to_lowercase();
        let whole = self.like(&low);
        if !whole.is_empty() {
            return whole.into_iter().map(|c| cased(word, c)).collect();
        }
        let chars: Vec<char> = low.chars().collect();
        for at in SHORTEST..=chars.len().saturating_sub(SHORTEST) {
            let (left, right): (String, String) =
                (chars[..at].iter().collect(), chars[at..].iter().collect());
            if !self.has(&left) || !self.has(&right) {
                continue;
            }
            let lefts = self.like(&left).into_iter().map(|l| format!("{l}{right}"));
            let rights = self.like(&right).into_iter().map(|r| format!("{left}{r}"));
            let options: Vec<String> = lefts.chain(rights).map(|o| cased(word, &o)).collect();
            if !options.is_empty() {
                return options;
            }
        }
        vec![]
    }
}

impl Trick {
    /// A trap named as its disguise is, as one with nothing to hide (the
    /// room's, whose name is the trap's own) or a test's.
    pub const PLAIN: Self = Self {
        how: IceTrapNames::Identical,
        roll: 0,
    };

    /// `name`, one language's disguise name line, as this trap says it
    /// there. `language` keys its roll, so each language rolls its own.
    pub fn rename(&self, name: Vec<Part>, words: &Words, language: &str) -> Vec<Part> {
        // An archive's path keys it by its language's code alone (`USen`),
        // so another build's text rolls the same.
        let file = language.rsplit('/').next().unwrap_or(language);
        let code = file.split('.').next().unwrap_or(file);
        let mut rng = Rng::new(self.roll ^ u64::from(crate::build::fnv1a(code.as_bytes())));
        let edits = match self.how {
            IceTrapNames::Identical => return name,
            IceTrapNames::Revealed => return vec![Part::Text(super::NAME.into())],
            IceTrapNames::Misspelled => vowel(&name, &mut rng),
            IceTrapNames::Similar => (similar(&name, words, &mut rng))
                .or_else(|| spoonerism(&name))
                .or_else(|| vowel(&name, &mut rng)),
        };
        match edits {
            Some(edits) => edited(name, edits),
            None => name,
        }
    }
}

/// Every item's name line in one language's archive, by label: what a
/// trap can pass for.
pub(crate) fn item_names(sarc: &Sarc) -> Result<Vec<(String, Vec<Part>)>> {
    let path = format!("{}/PouchContent.msbt", field::ACTOR_MSG);
    let msbt = Msbt::parse(sarc.get_data(&path).with_context(|| format!("no {path}"))?)?;
    let mut names = vec![];
    for label in msbt.labels()?.into_iter().filter(|l| l.ends_with("_Name")) {
        names.extend(msbt.get(label)?.map(|n| (label.to_owned(), n)));
    }
    names.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(names)
}

/// A word of a name line: its part, its bytes there, and its text.
#[derive(Clone)]
struct Word<'a> {
    part: usize,
    at: Range<usize>,
    text: &'a str,
}

/// New text for some words' bytes, by part.
type Edits = Vec<(usize, Range<usize>, String)>;

/// The words of `name`'s text runs.
fn name_words(name: &[Part]) -> Vec<Word<'_>> {
    let texts = name.iter().enumerate().filter_map(|(i, p)| match p {
        Part::Text(t) => Some((i, t)),
        Part::Tag(_) => None,
    });
    texts
        .flat_map(|(part, t)| words(t).map(move |(at, text)| Word { part, at, text }))
        .collect()
}

/// One word that has look-alikes changed to one, both picked by `rng`.
fn similar(name: &[Part], words: &Words, rng: &mut Rng) -> Option<Edits> {
    let mut changeable: Vec<(Word, Vec<String>)> = name_words(name)
        .into_iter()
        .filter(|w| changeable(w.text))
        .map(|w| {
            let options = words.options(w.text);
            (w, options)
        })
        .filter(|(_, o)| !o.is_empty())
        .collect();
    if changeable.is_empty() {
        return None;
    }
    let (word, mut options) = changeable.swap_remove(rng.below(changeable.len() as u64) as usize);
    let new = options.swap_remove(rng.below(options.len() as u64) as usize);
    Some(vec![(word.part, word.at, new)])
}

/// The first sounds of the first and last words swapped, when both start
/// with a consonant and the two differ.
fn spoonerism(name: &[Part]) -> Option<Edits> {
    let words: Vec<Word> = (name_words(name).into_iter())
        .filter(|w| changeable(w.text))
        .collect();
    let (first, last) = (words.first()?, words.last()?);
    let split = |w: &str| {
        let low = w.to_lowercase();
        let at = low.find(is_vowel).unwrap_or(0);
        (low[..at].to_owned(), low[at..].to_owned())
    };
    let ((a, a_rest), (b, b_rest)) = (split(first.text), split(last.text));
    if words.len() < 2 || a.is_empty() || b.is_empty() || a == b {
        return None;
    }
    Some(vec![
        (
            first.part,
            first.at.clone(),
            cased(first.text, &format!("{b}{a_rest}")),
        ),
        (
            last.part,
            last.at.clone(),
            cased(last.text, &format!("{a}{b_rest}")),
        ),
    ])
}

/// One vowel picked by `rng` changed to another of its script, or none
/// when the name has no vowel (a language without them).
fn vowel(name: &[Part], rng: &mut Rng) -> Option<Edits> {
    let spots: Vec<(Word, usize, char)> = name_words(name)
        .into_iter()
        .flat_map(|w| {
            let vowels: Vec<(usize, char)> = (w.text.char_indices())
                .filter(|&(_, c)| is_vowel(c))
                .collect();
            vowels.into_iter().map(move |(i, c)| (w.clone(), i, c))
        })
        .collect();
    if spots.is_empty() {
        return None;
    }
    let (word, i, old) = &spots[rng.below(spots.len() as u64) as usize];
    let low = old.to_lowercase().next().unwrap_or(*old);
    let script = if CYRILLIC.contains(&low) || ('а'..='я').contains(&low) || low == 'ё' {
        CYRILLIC
    } else {
        LATIN
    };
    let others: Vec<char> = script.into_iter().filter(|&c| c != low).collect();
    let new = others[rng.below(others.len() as u64) as usize];
    let new = match old.is_uppercase() {
        true => new.to_uppercase().next().unwrap_or(new),
        false => new,
    };
    let mut text = word.text.to_owned();
    text.replace_range(*i..*i + old.len_utf8(), &new.to_string());
    Some(vec![(word.part, word.at.clone(), text)])
}

/// `name` with `edits` made, each in its part.
fn edited(mut name: Vec<Part>, mut edits: Edits) -> Vec<Part> {
    // Last first, so each edit's bytes are still where they were.
    edits.sort_by_key(|(part, at, _)| Reverse((*part, at.start)));
    for (part, at, new) in edits {
        if let Part::Text(t) = &mut name[part] {
            t.replace_range(at, &new);
        }
    }
    name
}

/// Each run of letters in `text`, with its bytes.
fn words(text: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut start = None;
    let ends = text.char_indices().map(Some).chain([None]);
    ends.filter_map(move |c| match (c, start) {
        (Some((i, c)), None) if c.is_alphabetic() => {
            start = Some(i);
            None
        }
        (Some((_, c)), Some(_)) if c.is_alphabetic() => None,
        (end, Some(s)) => {
            start = None;
            let e = end.map_or(text.len(), |(i, _)| i);
            Some((s..e, &text[s..e]))
        }
        _ => None,
    })
}

fn is_vowel(c: char) -> bool {
    c.to_lowercase().all(|c| VOWELS.contains(c))
}

/// Whether a name may change `word`: long enough, with a vowel.
fn changeable(word: &str) -> bool {
    word.chars().count() >= SHORTEST && word.chars().any(is_vowel)
}

/// Whether `other` is a form of `word`: one starts with the other (key,
/// keys), or the two differ only in a last vowel, as a noun's cases do
/// (Russian маска, маске).
fn form_of(word: &str, other: &str) -> bool {
    let ending = |w: &str| {
        let mut chars = w.chars();
        let last = chars.next_back().filter(|&c| is_vowel(c));
        last.map(|_| chars.as_str().to_owned())
    };
    other.starts_with(word)
        || word.starts_with(other)
        || ending(word).is_some_and(|stem| ending(other) == Some(stem))
}

/// Whether `word` holds a letter three times over.
fn drawled(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars.windows(3).any(|w| w[0] == w[1] && w[1] == w[2])
}

/// `word` without its vowels.
fn consonants(word: &str) -> String {
    word.chars().filter(|&c| !is_vowel(c)).collect()
}

/// `new` (lower case) cased as `like` is: all capitals, a capital first,
/// or as it is.
fn cased(like: &str, new: &str) -> String {
    let mut letters = like.chars().filter(|c| c.is_alphabetic());
    let first_upper = letters.next().is_some_and(char::is_uppercase);
    if first_upper && like.chars().count() > 1 && letters.all(char::is_uppercase) {
        return new.to_uppercase();
    }
    let mut chars = new.chars();
    match (first_upper, chars.next()) {
        (true, Some(c)) => c.to_uppercase().chain(chars).collect(),
        _ => new.to_owned(),
    }
}

/// Levenshtein distance between `a` and `b`, by characters.
fn distance(a: &[char], b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut next = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let swap = row[j] + usize::from(ca != cb);
            next.push(swap.min(row[j + 1] + 1).min(next[j] + 1));
        }
        row = next;
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// A made-up text: each word twice, so the list keeps it, but `fakery`
    /// and `bittle`, used once, and the drawl `fooo`.
    fn fake_words() -> Words {
        let text = "flake flake fake fakes fakery shout shout hoot hoot shoot \
                    hook hook shot shot sheet sheet zork zork Fakeman Fakeman \
                    bottle bottle battle battle bittle fooo fooo";
        Words::new([text])
    }

    fn rename(how: IceTrapNames, name: &str, roll: u64) -> String {
        let trick = Trick { how, roll };
        let parts = trick.rename(vec![Part::Text(name.into())], &fake_words(), "USen");
        match &parts[..] {
            [Part::Text(t)] => t.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_list_keeps_used_words_capitalised_or_not() {
        let words = fake_words();
        assert!(words.has("flake") && words.has("battle"));
        assert!(words.has("fakeman"), "a capitalised word stays");
        assert!(!words.has("fakery"), "used once");
        assert!(!words.has("fooo"), "a drawl");
    }

    #[test]
    fn look_alikes_are_near_never_a_form_of_the_word_best_first() {
        let words = fake_words();
        assert_eq!(words.like("bottle"), ["battle"]);
        assert!(!words.like("fake").contains(&"fakes"), "a form of it");
        assert!(form_of("маска", "маске") && !form_of("bag", "bad"));
        assert_eq!(words.like("shot"), ["shout", "sheet"]);
    }

    #[test]
    fn a_compound_changes_one_half() {
        let words = fake_words();
        let options = words.options("Hookshot");
        assert!(options.contains(&"Hootshot".to_owned()), "{options:?}");
        assert!(options.contains(&"Hookshout".to_owned()), "{options:?}");
    }

    #[test]
    fn similar_changes_one_word_and_keeps_its_case() {
        let renamed = rename(IceTrapNames::Similar, "Fake Bottle", 1);
        assert!(
            ["Flake Bottle", "Fake Battle"].contains(&renamed.as_str()),
            "{renamed}"
        );
        let shouted = rename(IceTrapNames::Similar, "BOTTLE", 1);
        assert_eq!(shouted, "BATTLE");
    }

    #[test]
    fn without_look_alikes_the_first_sounds_swap_then_a_vowel_changes() {
        assert_eq!(
            rename(IceTrapNames::Similar, "Megaton Rammer", 1),
            "Regaton Mammer"
        );
        let one = rename(IceTrapNames::Similar, "Qwop", 1);
        assert_ne!(one, "Qwop");
        assert_eq!(consonants(&one), "Qwp");
    }

    #[test]
    fn a_name_without_vowels_stays() {
        for how in [IceTrapNames::Similar, IceTrapNames::Misspelled] {
            assert_eq!(rename(how, "フック", 1), "フック");
        }
    }

    #[test]
    fn each_setting_names_its_own_way() {
        assert_eq!(
            rename(IceTrapNames::Identical, "Fake Bottle", 1),
            "Fake Bottle"
        );
        assert_eq!(
            rename(IceTrapNames::Revealed, "Fake Bottle", 1),
            super::super::NAME
        );
        let misspelled = rename(IceTrapNames::Misspelled, "Fake Bottle", 1);
        assert_ne!(misspelled, "Fake Bottle");
        assert_eq!(consonants(&misspelled), consonants("Fake Bottle"));
    }

    #[test]
    fn a_roll_names_the_same_every_time_and_rolls_differ() {
        let same = (0..2).map(|_| rename(IceTrapNames::Similar, "Fake Bottle", 7));
        assert_eq!(same.collect::<HashSet<_>>().len(), 1);
        let all: HashSet<String> = (0..20)
            .map(|r| rename(IceTrapNames::Similar, "Fake Bottle", r))
            .collect();
        assert!(all.len() > 1, "{all:?}");
    }

    #[test]
    fn a_tag_stays_where_it_is() {
        let trick = Trick {
            how: IceTrapNames::Similar,
            roll: 1,
        };
        let name = vec![Part::Tag(vec![1, 2]), Part::Text("Bottle".into())];
        let parts = trick.rename(name, &fake_words(), "USen");
        assert_eq!(parts, [Part::Tag(vec![1, 2]), Part::Text("Battle".into())]);
    }

    #[test]
    fn every_english_item_name_with_a_vowel_changes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = romfs.read(crate::names::TEXT).unwrap();
        let sarc = Sarc::new(&data).unwrap();
        let started = std::time::Instant::now();
        let words = Words::of(&sarc).unwrap();
        let trick = Trick {
            how: IceTrapNames::Similar,
            roll: 1,
        };
        let names = item_names(&sarc).unwrap();
        for (label, name) in &names {
            let text = |p: &[Part]| {
                p.iter()
                    .filter_map(|p| match p {
                        Part::Text(t) => Some(t.clone()),
                        Part::Tag(_) => None,
                    })
                    .collect::<String>()
            };
            if !text(name).chars().any(is_vowel) {
                continue;
            }
            let renamed = trick.rename(name.clone(), &words, crate::names::TEXT);
            assert_ne!(text(&renamed), text(name), "{label}");
        }
        eprintln!("{} names in {:?}", names.len(), started.elapsed());
    }

    #[test]
    fn the_list_leaves_out_words_only_the_credits_use() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = romfs.read(crate::names::TEXT).unwrap();
        let sarc = Sarc::new(&data).unwrap();
        let mut staff = HashSet::new();
        let mut rest = HashSet::new();
        for f in sarc.files() {
            let into = match f.name().unwrap().starts_with(STAFF) {
                true => &mut staff,
                false => &mut rest,
            };
            for text in messages(f.data()).unwrap().into_values() {
                into.extend(words(&text).map(|(_, w)| w.to_lowercase()));
            }
        }
        let only: Vec<&String> = staff.difference(&rest).collect();
        assert!(!only.is_empty(), "the credits name someone");
        let words = Words::of(&sarc).unwrap();
        assert!(only.iter().all(|w| !words.has(w)));
    }

    #[test]
    fn a_cyrillic_vowel_changes_to_a_cyrillic_one() {
        let trick = Trick {
            how: IceTrapNames::Misspelled,
            roll: 3,
        };
        let parts = trick.rename(vec![Part::Text("Крюк".into())], &fake_words(), "EUru");
        let [Part::Text(t)] = &parts[..] else {
            panic!()
        };
        assert_ne!(t, "Крюк");
        assert!(t.chars().all(|c| !c.is_ascii()), "{t}");
    }
}
