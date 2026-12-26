//! The items Pro lets logic do without, place by place
//! ([`crate::settings::tricks`]). A rule writes the bare word, `lens`, and
//! at load it takes the place its file is in, `lens:shadow-temple`, which
//! that place's toggle meets. A rule in no place, or one whose need is
//! another place's, writes the scope out.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};

use super::{Book, Ctx, Expr, Need};
use crate::settings::{TrickAt, TrickItem, TrickScope, def};

/// How many rules each toggle covers, in the logic data folder.
pub const FILE: &str = "tricks.tsv";

/// `word` without its place, when it's one of the items': any other is its
/// own.
pub(super) fn bare(word: &str) -> &str {
    match word.split_once(':') {
        Some((item, _)) if TrickItem::from_word(item).is_some() => item,
        _ => word,
    }
}

/// `rule`, as text, with each of the items' words bare: how a rule shows
/// to someone who isn't editing it.
pub fn unscoped(rule: &str) -> String {
    let ends = |c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',');
    (rule.split_inclusive(ends))
        .map(|part| {
            let word = part.trim_end_matches(ends);
            format!("{}{}", bare(word), &part[word.len()..])
        })
        .collect()
}

/// The toggle for `item`'s word in `place`, if there's one.
fn toggle(item: &str, place: &str) -> Option<TrickAt> {
    TrickItem::from_word(item)?.at(TrickScope::from_word(place)?)
}

/// `item`'s word in `place`.
pub(crate) fn scoped(item: &str, place: &str) -> String {
    format!("{item}:{place}")
}

/// `expr` with each of the items' bare words scoped to `place`.
pub(super) fn scope(expr: &mut Expr, place: &str) {
    for word in expr.words_mut() {
        if TrickItem::from_word(word).is_some() {
            *word = scoped(word, place);
        }
    }
}

/// [`scope`] for a word no file wrote: one with no toggle in `place` stays
/// bare.
pub(crate) fn scope_known(expr: &mut Expr, place: &str) {
    for word in expr.words_mut() {
        if toggle(word, place).is_some() {
            *word = scoped(word, place);
        }
    }
}

impl Book {
    /// What `item`'s word in `place` needs: nothing with that place's
    /// toggle on, else what the bare word does. Fails where the place has
    /// no toggle.
    pub(super) fn spared<'a>(
        &'a self,
        item: &TrickItem,
        place: &str,
        ctx: &Ctx,
        path: &mut Vec<&'a str>,
    ) -> Result<Need> {
        let word = item.word;
        let at = toggle(word, place).with_context(|| {
            let toggle = def(item.everywhere).label;
            format!("`{word}` is asked in {place}, which has no {toggle} toggle")
        })?;
        let bare = self.open_word(word, ctx, path)?;
        Ok(match ctx.setting(at.setting()) {
            Need::Never => bare,
            Need::Always => Need::Always,
            open => Need::Any(vec![open, bare]),
        })
    }

    /// Every rule, a room's check counted once.
    fn rules(&self) -> impl Iterator<Item = &Expr> {
        let checks = self.checks.values().filter(|c| !c.room);
        (self.abilities.values())
            .chain(checks.map(|c| &c.needs))
            .chain(self.kinds.iter().map(|k| &k.expr))
            .chain((self.rooms.iter()).flat_map(|r| r.file.rules().map(|(expr, ..)| expr)))
            .chain((self.places.iter()).flat_map(|p| p.keys.iter().map(|k| &k.expr)))
            .chain(self.exits.iter().map(|e| &e.expr))
            .chain(self.rides.iter().map(|r| &r.expr))
            .chain(self.alternatives.iter().map(|a| &a.expr))
            .chain(self.insides.iter().map(|i| &i.expr))
            .chain(self.sources.iter().map(|s| &s.expr))
            .chain((self.regions.iter()).flat_map(|r| r.link.iter().map(|l| &l.expr)))
            .chain(self.keepers.values())
    }
}

/// [`FILE`]'s text: each toggle with how many of `book`'s rules carry its
/// scope and what it says it covers, so a rule that joins or leaves one
/// shows in a PR's diff beside the text it may change.
pub fn text(book: &Book) -> String {
    let mut asked: BTreeMap<&str, usize> = BTreeMap::new();
    for rule in book.rules() {
        let words: BTreeSet<&str> = rule.words().collect();
        for word in words {
            *asked.entry(word).or_default() += 1;
        }
    }
    let mut out = String::from("toggle\trules\tcovers\n");
    for at in TrickAt::ALL {
        let word = scoped(at.item().word, at.scope().word());
        let rules = asked.get(word.as_str()).copied().unwrap_or_default();
        out += &format!("{}\t{rules}\t{}\n", at.word(), at.about());
    }
    out
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::files::ABILITIES;
    use super::super::tests::ctx;
    use super::*;
    use crate::engine::Have;
    use crate::settings::{At, Setting, tricks::ITEMS};
    use crate::world::Era;

    const ERAS: [Era; 2] = [Era::Child, Era::Adult];

    fn with(on: impl IntoIterator<Item = Setting>) -> Ctx {
        let on: Vec<At> = on.into_iter().map(At::On).collect();
        ctx(true, &on)
    }

    /// Each scoped word of `book`'s rules, as its item's word and place.
    fn asked(book: &Book) -> BTreeSet<(&str, &str)> {
        (book.rules().flat_map(Expr::words))
            .filter(|w| bare(w) != *w)
            .filter_map(|w| w.split_once(':'))
            .collect()
    }

    /// The abilities a made-up book needs: `item`'s own word.
    fn abilities(item: &TrickItem) -> String {
        format!("{} = \"setting:{}\"\n", item.word, item.everywhere)
    }

    /// An `[[inside]]` rule that asks `word`, in the file of `folder`.
    fn inside(folder: &str, word: &str) -> (String, String) {
        let text = format!("[[inside]]\nplace = \"deku-tree\"\nneeds = \"adult and {word}\"\n");
        (format!("areas/{folder}/links.toml"), text)
    }

    #[test]
    fn each_place_that_asks_an_item_has_its_toggle_and_no_toggle_is_idle() {
        needs_names!();
        let asked = asked(Book::built_in().unwrap());
        let toggles = (TrickAt::ALL.iter())
            .map(|at| (at.item().word, at.scope().word()))
            .collect();
        assert_eq!(asked, toggles);
    }

    /// A bare word follows an item's own toggle alone, so only an ability's
    /// rule and a kind's, which sit in no place, may keep one.
    #[test]
    fn every_rule_of_a_place_says_its_place() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let bare = |e: &&Expr| e.words().any(|w| TrickItem::from_word(w).is_some());
        let placeless = (book.abilities.values()).chain(book.kinds.iter().map(|k| &k.expr));
        assert_eq!(
            book.rules().filter(bare).count(),
            placeless.filter(bare).count()
        );
    }

    /// With every toggle off, and with an item's own on, each rule needs
    /// what it does with no place to its words.
    #[test]
    fn a_place_changes_nothing_until_its_toggle_is_on() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let own = ITEMS.iter().map(|item| with([item.everywhere]));
        for ctx in std::iter::once(with([])).chain(own) {
            for rule in book.rules() {
                let mut plain = rule.clone();
                for word in plain.words_mut() {
                    *word = bare(word).to_owned();
                }
                assert_eq!(
                    book.need(rule, &ctx).unwrap(),
                    book.need(&plain, &ctx).unwrap(),
                    "{rule}"
                );
            }
        }
    }

    /// One place's toggle meets its item there, for either age and with
    /// nothing held, and leaves every other place as it was.
    #[test]
    fn a_places_toggle_spares_its_item_there_alone() {
        needs_names!();
        let book = Book::built_in().unwrap();
        for on in TrickAt::ALL {
            let ctx = with([on.setting()]);
            for at in TrickAt::ALL {
                let word = at.item().word;
                let need = book.resolve(scoped(word, at.scope().word()), &ctx).unwrap();
                let free = ERAS.map(|era| need.met(&Have::default(), era));
                assert_eq!(free, [at == on; 2], "{at:?} with {on:?}");
                if at != on {
                    assert_eq!(need, book.resolve(word, &ctx).unwrap());
                }
            }
        }
    }

    /// Left open, as the Archipelago export has a setting, a place's toggle
    /// and its item's own each meet the word.
    #[test]
    fn an_open_toggle_is_named_beside_its_items_own() {
        needs_names!();
        let book = Book::built_in().unwrap();
        for at in TrickAt::ALL {
            let mut ctx = with([]);
            let both = [at.setting(), at.item().everywhere];
            both.into_iter().for_each(|s| ctx.open.insert(s));
            let word = scoped(at.item().word, at.scope().word());
            let need = format!("{:?}", book.resolve(word, &ctx).unwrap());
            for on in both {
                let asks = format!("{:?}", Need::Setting(on.word().to_owned()));
                assert!(need.contains(&asks), "{at:?}: {need}");
            }
        }
    }

    #[test]
    fn a_word_takes_its_files_place_and_a_written_one_keeps_its_own() {
        for item in ITEMS {
            for at in item.places() {
                let place = at.scope().word();
                let written = scoped(item.word, place);
                let abilities = abilities(item);
                let asks = |(path, text): (String, String)| {
                    let files = [(ABILITIES, abilities.as_str()), (&path, &text)];
                    let book = Book::from_files(&files).unwrap();
                    book.insides[0].expr.to_string()
                };
                let want = format!("adult and {written}");
                assert_eq!(asks(inside(place, item.word)), want);
                assert_eq!(asks(inside(Area::DekuTree.word(), &written)), want);
            }
        }
    }

    #[test]
    fn a_word_with_no_toggle_in_its_place_is_refused() {
        for item in ITEMS {
            let abilities = abilities(item);
            let refused = |(path, text): (String, String)| {
                let files = [(ABILITIES, abilities.as_str()), (&path, &text)];
                format!("{:#}", Book::from_files(&files).err().unwrap())
            };
            let deku = Area::DekuTree.word();
            let says = |place: &str| {
                format!(
                    "`{}` is asked in {place}, which has no {} toggle",
                    item.word,
                    def(item.everywhere).label
                )
            };
            let bare = refused(inside(deku, item.word));
            assert!(bare.contains(&says(deku)), "{bare}");
            for place in [deku, "fake-place"] {
                let place_has = Area::ShadowTemple.word();
                let written = refused(inside(place_has, &scoped(item.word, place)));
                assert!(written.contains(&says(place)), "{written}");
            }
        }
    }

    /// An item's own rule may not ask its word in a place, which opens the
    /// same rule again.
    #[test]
    fn an_item_whose_rule_asks_it_in_a_place_uses_itself() {
        for at in TrickAt::ALL {
            let word = at.item().word;
            let asks = scoped(word, at.scope().word());
            for abilities in [
                format!("{word} = \"child or {asks}\"\n"),
                format!("{word} = \"child or fake-sight\"\nfake-sight = \"{asks}\"\n"),
            ] {
                let err = Book::from_files(&[(ABILITIES, &abilities)]).err().unwrap();
                let err = format!("{err:#}");
                assert!(err.contains(&format!("`{word}` uses itself")), "{err}");
                assert!(err.contains(ABILITIES), "{err}");
            }
        }
    }

    #[test]
    fn a_rule_shows_its_words_with_no_place_and_the_rest_as_typed() {
        for at in TrickAt::ALL {
            let word = at.item().word;
            let rule = |word: &str| format!("2 of ({word}, bow, {word})  and flag:#0d00d00d");
            let written = rule(&scoped(word, at.scope().word()));
            assert_eq!(unscoped(&written), rule(word));
            assert_eq!(unscoped(&rule(word)), rule(word));
        }
        assert_eq!(unscoped("water:low or keys:a:2"), "water:low or keys:a:2");
    }

    /// The label a player reads is the name the app gives the place.
    #[test]
    fn a_toggles_label_ends_with_its_places_name() {
        needs_names!();
        let book = Book::built_in().unwrap();
        for at in TrickAt::ALL {
            let TrickScope::Area(area) = at.scope() else {
                continue;
            };
            let place = book.places.iter().find(|p| p.folder == area.word());
            let end = format!(": {}", place.unwrap().name);
            assert!(def(at.setting()).label.ends_with(&end), "{at:?}: {end}");
        }
    }

    /// A tool read from an actor's pack may stand where no toggle covers
    /// it, and there it stays as it was.
    #[test]
    fn a_word_no_file_wrote_stays_bare_with_no_toggle() {
        for item in ITEMS {
            let asks = |place: &str| {
                let mut expr = Expr::Word(item.word.to_owned());
                scope_known(&mut expr, place);
                expr.to_string()
            };
            assert_eq!(asks(Area::DekuTree.word()), item.word);
            for at in item.places() {
                let place = at.scope().word();
                assert_eq!(asks(place), scoped(item.word, place));
            }
        }
    }
}
