//! A rule as the check panel says it: its rule file's own words, then what
//! logic asks past them.

use super::{Era, Expr, NEVER, Need, Say, Words, flag_hash};
use crate::rule_shapes::ALWAYS;
use crate::rules::rooms::WATER;

const AND: &str = " and ";
const OR: &str = " or ";

/// The prefix of a word for what beats an enemy.
const KILL: &str = "kill-";

/// A rule as text, and what joins its top level: a part joined by another
/// one is bracketed.
type Text = (String, Option<&'static str>);

impl Words {
    /// A path step's or a check's rule: its rule file's own words when it
    /// has them, then what else its need asks: a price, small keys, what
    /// breaks a rock. That part is read back from the need, each room flag
    /// as the rule that sets it. `copies` are its words, its need and the
    /// age at each age's copy: an age that never can is left out, and one
    /// that asks nothing where another asks something is named. What's
    /// always met drops out, and a soil's bean reads as planted, since
    /// holding one doesn't meet it. None when nothing's left.
    pub fn said(&self, copies: &[(Option<&Expr>, &Need, Era)]) -> Option<String> {
        let can: Vec<_> = (copies.iter().copied())
            .filter(|(_, need, era)| need.in_era(*era) != Need::Never)
            .collect();
        let can = if can.is_empty() { copies } else { &can };
        let rule = |copies: &[(Option<&Expr>, &Need, Era)]| {
            let needs: Vec<_> = copies.iter().map(|&(_, n, era)| (n, era)).collect();
            self.rule(copies.first()?.0, &needs)
        };
        if can.windows(2).all(|two| two[0].0 == two[1].0) {
            return rule(can).map(|(text, _)| text);
        }
        let each = can.iter().map(|copy| (rule(&[*copy]), copy.2)).collect();
        by_age(each).map(|(text, _)| text)
    }

    /// The rule `words`, then what each of `needs` asks past it.
    fn rule(&self, words: Option<&Expr>, needs: &[(&Need, Era)]) -> Option<Text> {
        let eras: Vec<Era> = needs.iter().map(|(_, era)| *era).collect();
        // Counted as open already, so each stays a word.
        let beans = self.book.beans();
        let mut soils: Vec<u32> = beans.filter_map(|b| flag_hash(&b.word())).collect();
        let own = (words.map(|w| self.open(w, &mut soils)))
            .and_then(|w| self.prune(&w, &eras))
            .and_then(|w| w.simplified());
        let own = own.map(|w| {
            let op = match w {
                Expr::Word(_) => None,
                Expr::All(_) => Some(AND),
                Expr::Any(_) => Some(OR),
            };
            (self.spelled(&w), op)
        });
        let past: Vec<(Need, Era)> = (needs.iter())
            .map(|&(need, era)| {
                let need = match words {
                    Some(w) => past(&self.need(w, era), need, era),
                    None => need.clone(),
                };
                (self.open_need(&need, era, &mut soils).in_era(era), era)
            })
            .filter(|(need, _)| *need != Need::Never)
            .collect();
        let (free, asks): (Vec<_>, Vec<_>) =
            past.into_iter().partition(|(n, _)| *n == Need::Always);
        // What an age asks goes where another's covers it.
        let settled: Vec<Vec<Need>> = asks.iter().map(|(n, _)| vec![n.clone()]).collect();
        let asks = (kept(&settled, &eras[..1]).into_iter()).map(|i| &asks[i]);
        let asks = asks.map(|(need, era)| (Some(self.bare(need, *era)), *era));
        let past = by_age(
            free.iter()
                .map(|(_, era)| (None, *era))
                .chain(asks)
                .collect(),
        );
        let parts: Vec<Text> = own.into_iter().chain(past).collect();
        (!parts.is_empty()).then(|| joined(parts, AND))
    }

    /// `need` read back at `era`, with no rule's words to go by. It never
    /// names an enemy: many ask for the same items, so the one named would
    /// rarely be the one there.
    fn bare(&self, need: &Need, era: Era) -> Text {
        let forms: Vec<(Need, String)> = (self.forms(era, Say::Word).iter())
            .filter(|(_, word)| !word.starts_with(KILL))
            .cloned()
            .collect();
        let (text, group) = self.read(need, &forms);
        let op = match need {
            Need::All(_) => AND,
            _ => OR,
        };
        (text, group.then_some(op))
    }

    /// `expr` as it reads at the place `node`: in a place with water levels,
    /// each `water:` word is met at its own level's copy and never at
    /// another's.
    pub fn at_water(&self, expr: &Expr, node: &str) -> Expr {
        let mut expr = expr.clone();
        if let Some((level, _)) = self.water(node) {
            for word in expr.words_mut() {
                if let Some(asked) = word.strip_prefix(WATER) {
                    *word = if asked == level { ALWAYS } else { NEVER }.to_owned();
                }
            }
        }
        expr
    }

    /// `expr` without what's always met at every one of `eras` (None when
    /// that's all of it), and without the `or` branches nothing could ever
    /// open at any of them. A water level stays.
    fn prune(&self, expr: &Expr, eras: &[Era]) -> Option<Expr> {
        let level = expr.words().any(|w| w.starts_with(WATER));
        if !level && eras.iter().all(|e| self.need(expr, *e) == Need::Always) {
            return None;
        }
        let group = |parts: Vec<Expr>, all: bool| match parts.len() {
            1 => parts.into_iter().next(),
            _ if all => Some(Expr::All(parts)),
            _ => Some(Expr::Any(parts)),
        };
        match expr {
            Expr::Word(_) => Some(expr.clone()),
            Expr::All(parts) => group(
                parts.iter().filter_map(|p| self.prune(p, eras)).collect(),
                true,
            ),
            Expr::Any(parts) => {
                let open: Vec<Expr> = (parts.iter())
                    .filter(|p| self.ever(p, eras))
                    .filter_map(|p| self.prune(p, eras))
                    .collect();
                let needs: Vec<Vec<Need>> = (open.iter())
                    .map(|p| eras.iter().map(|e| self.need(p, *e)).collect())
                    .collect();
                let open: Vec<Expr> = (kept(&needs, eras).into_iter())
                    .map(|i| open[i].clone())
                    .collect();
                match open.is_empty() {
                    true => Some(Expr::Word(NEVER.into())),
                    false => group(open, false),
                }
            }
        }
    }
}

/// What each age asks as one text, an age that asks nothing by its name
/// where another asks something. None when none asks anything.
fn by_age(each: Vec<(Option<Text>, Era)>) -> Option<Text> {
    (each.iter()).find(|(text, _)| text.is_some())?;
    let mut texts: Vec<Text> = Vec::new();
    for (text, era) in each {
        let text = text.unwrap_or_else(|| (era.to_string(), None));
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    Some(joined(texts, OR))
}

/// `parts` joined by `op`, a part joined by another one bracketed.
fn joined(mut parts: Vec<Text>, op: &'static str) -> Text {
    if parts.len() == 1 {
        return parts.remove(0);
    }
    let texts: Vec<String> = (parts.into_iter())
        .map(|(text, own)| match own.is_some_and(|own| own != op) {
            true => format!("({text})"),
            false => text,
        })
        .collect();
    (texts.join(op), Some(op))
}

/// What `need` asks past `own`, a need settled at `era`: each of its parts
/// that holding `own` doesn't already meet.
fn past(own: &Need, need: &Need, era: Era) -> Need {
    let parts = match need.in_era(era) {
        Need::All(parts) => parts,
        one => vec![one],
    };
    let more = |part: &Need| Need::All(vec![own.clone(), part.clone()]).in_era(era) != *own;
    Need::All(parts.into_iter().filter(more).collect()).in_era(era)
}

/// Which branches of an `or` stay, by index, given each branch's need at
/// each of `eras`: a branch goes when another one asks no more of Link at
/// every era. `longshot` goes beside `hookshot`, since the Longshot's line
/// holds the Hookshot. Of two that ask the same, the first stays.
fn kept(needs: &[Vec<Need>], eras: &[Era]) -> Vec<usize> {
    let implies = |i: usize, j: usize| {
        (eras.iter().enumerate()).all(|(k, &era)| {
            let both = Need::Any(vec![needs[j][k].clone(), needs[i][k].clone()]);
            both.in_era(era) == needs[j][k]
        })
    };
    let n = needs.len();
    (0..n)
        .filter(|&i| !(0..n).any(|j| j != i && implies(i, j) && (j < i || !implies(j, i))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ITEMS, items, words};
    use super::*;
    use crate::rules::files::ABILITIES;
    use crate::rules::parse;

    /// What the card of a rule `own` says when logic asks `asked` too.
    fn past(words: &Words, own: &str, asked: &[(&str, Era)]) -> Option<String> {
        let need = |rule: &str| {
            let expr = parse(rule).unwrap();
            (words.book.need(&expr, &words.ctx)).unwrap()
        };
        let asked: Vec<(Need, Era)> = (asked.iter())
            .map(|(more, era)| (Need::All(vec![need(more), need(own)]), *era))
            .collect();
        let own = parse(own).unwrap();
        let copies: Vec<_> = (asked.iter())
            .map(|(need, era)| (Some(&own), need, *era))
            .collect();
        words.said(&copies)
    }

    #[test]
    fn a_rule_s_words_come_before_what_else_logic_asks() {
        needs_names!();
        let w = words(&[(ABILITIES, ITEMS)]);
        let adult = |own: &str, more: &str| past(&w, own, &[(more, Era::Adult)]);
        assert_eq!(adult("always", "always"), None);
        assert_eq!(adult("always", "bow").as_deref(), Some("Bow"));
        assert_eq!(adult("jump", "always").as_deref(), Some("Roc's Feather"));
        assert_eq!(adult("jump", "jump").as_deref(), Some("Roc's Feather"));
        assert_eq!(
            adult("jump", "bow").as_deref(),
            Some("Roc's Feather and Bow")
        );
        let either = "(Roc's Feather or Hover Boots) and Bow";
        assert_eq!(adult("jump or hover-boots", "bow").as_deref(), Some(either));
        let all = "Bow and (Roc's Feather or Hover Boots)";
        assert_eq!(adult("bow", "jump or hover-boots").as_deref(), Some(all));
        let three = "Bow and Roc's Feather and Hover Boots";
        assert_eq!(adult("bow", "jump and hover-boots").as_deref(), Some(three));
    }

    #[test]
    fn what_each_age_asks_past_the_words_reads_once() {
        needs_names!();
        let w = words(&[(ABILITIES, ITEMS)]);
        let ages = |child: &str, adult: &str| {
            past(&w, "always", &[(child, Era::Child), (adult, Era::Adult)])
        };
        let jump = Some("Roc's Feather");
        assert_eq!(ages("jump", "jump").as_deref(), jump);
        let wide = Some("Roc's Feather or Hover Boots");
        assert_eq!(
            ages("jump", "jump or hover-boots").as_deref(),
            wide,
            "the wider"
        );
        assert_eq!(ages("jump", "bow").as_deref(), Some("Roc's Feather or Bow"));
        assert_eq!(ages("always", "bow").as_deref(), Some("child or Bow"));
        assert_eq!(
            ages("never", "bow").as_deref(),
            Some("Bow"),
            "a child never can"
        );
        // The boots are the adult's alone.
        let both = [("bow", Era::Child), ("bow", Era::Adult)];
        let boots = past(&w, "hover-boots", &both);
        assert_eq!(boots.as_deref(), Some("Hover Boots and Bow"));
    }

    #[test]
    fn a_rule_of_each_age_s_own_reads_as_both() {
        needs_names!();
        let w = words(&[(ABILITIES, ITEMS)]);
        let rule = |text: &str| {
            let expr = parse(text).unwrap();
            let need = w.book.need(&expr, &w.ctx).unwrap();
            (expr, need)
        };
        let said = |child: &str, adult: &str| {
            let (child, adult) = (rule(child), rule(adult));
            let copies = [(&child, Era::Child), (&adult, Era::Adult)];
            w.said(&copies.map(|((expr, need), era)| (Some(expr), need, era)))
        };
        let both = Some("Roc's Feather or (Bow and Hover Boots)");
        assert_eq!(said("jump", "bow and hover-boots").as_deref(), both);
        let free = Some("Roc's Feather or adult");
        assert_eq!(said("jump", "always").as_deref(), free);
        assert_eq!(said("jump", "never").as_deref(), Some("Roc's Feather"));
        assert_eq!(said("always", "always"), None);
    }

    #[test]
    fn a_need_with_no_words_never_names_an_enemy() {
        needs_names!();
        let kill = "kill-fake = { needs = \"jump or hover-boots\", root = true }";
        let w = words(&[(ABILITIES, &format!("{ITEMS}{kill}"))]);
        let adult = |own: &str, more: &str| past(&w, own, &[(more, Era::Adult)]);
        let items = "Roc's Feather or Hover Boots";
        assert_eq!(adult("always", "kill-fake").as_deref(), Some(items));
        assert_eq!(adult("kill-fake", "always").as_deref(), Some("kill-fake"));
    }

    #[test]
    fn an_or_drops_a_branch_another_one_asks_less_than() {
        let line = |count| Need::Items {
            actors: vec!["FakeHook".into(), "FakeLongHook".into()],
            count,
        };
        let eras = [Era::Adult];
        let needs = vec![vec![line(1)], vec![line(2)], vec![items(&["FakeBow"])]];
        assert_eq!(kept(&needs, &eras), [0, 2], "the second level goes");
        let twice = vec![vec![line(1)], vec![line(1)]];
        assert_eq!(kept(&twice, &eras), [0], "of two the same, the first stays");
        let eras = [Era::Child, Era::Adult];
        let only_adult = vec![
            vec![Need::Never, line(1)],
            vec![items(&["FakeBow"]), items(&["FakeBow"])],
        ];
        assert_eq!(kept(&only_adult, &eras), [0, 1], "neither covers the other");
    }

    /// The candles that open the Water Temple's spike pit are lit at the low
    /// water, whatever level the pit is entered at.
    #[test]
    fn a_flag_set_at_another_water_level_names_it() {
        needs_names!();
        let mut w = words(&[(ABILITIES, ITEMS)]);
        let rule = parse("water:low and (bow or jump)").unwrap();
        w.flags.insert(0x0d00_d00d, ("Fake Lit".into(), rule));
        let own = parse("flag:#0d00d00d").unwrap();
        let need = Need::Flag("#0d00d00d".into());
        let said = w.said(&[(Some(&own), &need, Era::Adult)]);
        let low = "the water at low and (Bow or Roc's Feather)";
        assert_eq!(said.as_deref(), Some(low));
        let items = w.items_at(&need, Era::Adult);
        assert_eq!(items.as_deref(), Some("Bow or Roc's Feather"));
    }
}
