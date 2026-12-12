//! A check's rule in its rule file's own words, for people: each word
//! labelled and marked met or not. The Checks tab's detail strip reads it.

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use anyhow::Result;
use serde::Serialize;

use super::rooms::{BEAN, WATER, place_of};
use super::{Book, Ctx, Expr, Have, Need, flag_hash, vocab};
use crate::world::Era;
use ounce_formats::Romfs;

/// Words that only shorten the rule files. The app reads each as its rule,
/// so a card names the items: `smash` reads `Explosives or Megaton Hammer`.
const SHORTHAND: [&str; 6] = ["dive", "fetch", "projectile", "shield", "shoot", "smash"];

/// Item groups the panel's items name as one: each ability word, settled
/// at an age, reads as its name wherever all its items stand together.
/// Picked by hand: a group reads as one only where no item in it is worth
/// telling apart. A group down to one item at an age reads as that item.
const GROUPS: [(&str, &str); 6] = [
    ("bottle", "Bottle"),
    ("explosives", "Explosives"),
    ("bombchus", "Bombchus"),
    ("adult-sword", "Sword"),
    ("shield", "Shield"),
    ("fire", "Fire"),
];

/// How a word reads: by its label for the player, or as its rule file
/// writes it.
#[derive(Clone, Copy, PartialEq)]
enum Say {
    Label,
    Word,
}

/// One part of a rule as a player reads it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Term {
    /// Its words, labelled. A compiled rule's fallback names item ids.
    pub text: String,
    pub met: bool,
    /// The item actors it comes down to.
    pub items: Vec<String>,
    /// An ability word's own rule, in words.
    pub more: Option<String>,
}

/// Ability words' settled rules, each with how it reads ([`Words::forms`]).
type Forms = Vec<(Need, String)>;

/// The rule book and one seed's settings, with a name for each item.
pub struct Words {
    book: Book,
    ctx: Ctx,
    /// Each item actor a word or rule names, by its game name.
    labels: HashMap<String, String>,
    /// Each room flag by its hash: its name, and the rules of the entries
    /// that set it, joined by `or`.
    flags: HashMap<u32, (String, Expr)>,
    /// [`Self::forms`] by era and way of saying, each settled the first
    /// time it's asked: they hang on the book and the settings alone, and
    /// a seed asks for them once a check.
    forms: [[OnceLock<Forms>; 2]; 2],
}

impl Words {
    pub(crate) fn new(romfs: &Romfs, book: Book, ctx: Ctx) -> Result<Self> {
        let mut actors = BTreeSet::new();
        let words = (vocab::ITEMS.iter()).map(|(word, _)| Expr::Word(format!("item:{word}")));
        let abilities = (book.abilities.keys()).map(|word| Expr::Word(word.clone()));
        let checks = book.checks().map(|(_, c)| c.needs.clone());
        let needs: Vec<Need> = (words.chain(abilities).chain(checks))
            .filter_map(|e| book.need(&e, &ctx).ok())
            .collect();
        needs.iter().for_each(|n| n.items(&mut actors));
        // Events and boss defeats count as items too, but have no pack.
        actors.retain(|a| !a.starts_with("Beat_") && !a.starts_with("Event_"));
        // A count of an upgrade line reads as its level: 2 × Hookshot is
        // the Longshot.
        actors.extend(
            crate::progressive::LINES
                .iter()
                .flat_map(|l| l.iter().map(|(d, _)| d.get())),
        );
        let names = crate::names::Names::load(romfs, actors.iter().copied())?;
        // A key copy reads as its dungeon's small key in every key mode.
        let labels = (actors.iter())
            .map(|a| match names.item(a) {
                name if keys_of(a).is_some() || name == crate::names::pretty(a) => {
                    (a.to_string(), unnamed(a))
                }
                name => (a.to_string(), name),
            })
            .collect();
        let mut flags: HashMap<u32, (String, Expr)> = HashMap::new();
        let room_flags = book.rooms.iter().flat_map(|r| &r.file.flag);
        // A soil's bean reads as what planting it takes, like a room flag.
        let beans = (book.rooms.iter().flat_map(|r| &r.file.bean))
            .filter_map(|b| Some((flag_hash(&b.word())?, b.word(), &b.expr)));
        let all = (room_flags.map(|f| (f.hash, f.name.clone(), &f.expr))).chain(beans);
        for (hash, name, expr) in all {
            (flags.entry(hash))
                .and_modify(|(_, e)| *e = Expr::Any(vec![e.clone(), expr.clone()]))
                .or_insert_with(|| (name, expr.clone()));
        }
        Ok(Self {
            book,
            ctx,
            labels,
            flags,
            forms: Default::default(),
        })
    }

    pub(crate) fn book(&self) -> &Book {
        &self.book
    }

    /// The check's rule as its `and` parts, or None when the book has no
    /// rule for it. Each room flag reads as its own rule. Parts always met
    /// at every one of `eras` drop out, and `or` branches none opens.
    pub fn needs(&self, hash: u64, have: &Have, eras: &[Era]) -> Option<Vec<Term>> {
        let expr = self.open(&self.book.check(hash)?.needs, &mut vec![]);
        let parts = match self.prune(&expr, eras) {
            None => vec![],
            Some(Expr::All(parts)) => parts,
            Some(part) => vec![part],
        };
        Some(parts.iter().map(|p| self.term(p, have, eras)).collect())
    }

    /// What the check's rule lacks for `have` at any of `eras`: ability
    /// words and room flags opened into their rules, an `or` kept whole.
    /// None when the book has no rule.
    pub fn missing(&self, hash: u64, have: &Have, eras: &[Era]) -> Option<Vec<Term>> {
        let expr = self.open(&self.book.check(hash)?.needs, &mut vec![]);
        let mut out = Vec::new();
        self.lacking(&expr, have, eras, &mut out);
        Some(out)
    }

    fn lacking(&self, expr: &Expr, have: &Have, eras: &[Era], out: &mut Vec<Term>) {
        if self.met(expr, have, eras) {
            return;
        }
        match expr {
            Expr::All(parts) => parts.iter().for_each(|p| self.lacking(p, have, eras, out)),
            Expr::Word(word) if let Some(inner) = self.book.abilities.get(word) => {
                self.lacking(inner, have, eras, out)
            }
            Expr::Any(parts) => {
                let open: Vec<Expr> = (parts.iter())
                    .filter(|p| self.ever(p, eras))
                    .cloned()
                    .collect();
                match open.as_slice() {
                    [one] => self.lacking(one, have, eras, out),
                    _ => self.push(out, Expr::Any(open), have, eras),
                }
            }
            word => self.push(out, word.clone(), have, eras),
        }
    }

    fn push(&self, out: &mut Vec<Term>, expr: Expr, have: &Have, eras: &[Era]) {
        let term = self.term(&expr, have, eras);
        if !out.iter().any(|t| t.text == term.text) {
            out.push(term);
        }
    }

    fn term(&self, expr: &Expr, have: &Have, eras: &[Era]) -> Term {
        let needs: Vec<Need> = eras.iter().map(|e| self.need(expr, *e)).collect();
        let mut items = BTreeSet::new();
        needs.iter().for_each(|n| n.items(&mut items));
        let more = match expr {
            Expr::Word(word) => (self.book.abilities.get(word)).map(|inner| {
                self.prune(&self.open(inner, &mut vec![]), eras)
                    .map_or(String::new(), |e| self.text(&e))
            }),
            _ => None,
        };
        Term {
            text: self
                .prune(expr, eras)
                .map_or(String::new(), |e| self.text(&e)),
            met: self.met(expr, have, eras),
            items: items.into_iter().map(str::to_owned).collect(),
            more,
        }
    }

    /// Whether `have` meets `expr` at any of `eras`.
    fn met(&self, expr: &Expr, have: &Have, eras: &[Era]) -> bool {
        (eras.iter()).any(|e| self.need(expr, *e).met(have, *e))
    }

    /// Whether anything could ever meet `expr` at any of `eras`.
    fn ever(&self, expr: &Expr, eras: &[Era]) -> bool {
        (eras.iter()).any(|e| self.need(expr, *e).ever(*e))
    }

    /// The room flag a `flag:` word names, or the bean a `bean:` word does,
    /// by its hash, when a room file gives its rule.
    fn flag(&self, word: &str) -> Option<(u32, &(String, Expr))> {
        let flag =
            (word.strip_prefix("flag:")).or_else(|| word.starts_with(BEAN).then_some(word))?;
        let hash = flag_hash(flag)?;
        Some((hash, self.flags.get(&hash)?))
    }

    /// `expr` with each room flag it names opened into the rule that sets
    /// it, so a player reads the items. A flag inside its own rule stays a
    /// word, `open` holding the flags being opened.
    fn open(&self, expr: &Expr, open: &mut Vec<u32>) -> Expr {
        self.opened(expr, open, true)
    }

    /// [`Words::open`], opening the shorthand words too when `shorthand`.
    fn opened(&self, expr: &Expr, open: &mut Vec<u32>, shorthand: bool) -> Expr {
        match expr {
            Expr::Word(w) if shorthand && SHORTHAND.contains(&w.as_str()) => {
                self.opened(&self.book.abilities[w], open, shorthand)
            }
            Expr::Word(w) => match self.flag(w) {
                Some((hash, (_, rule))) if !open.contains(&hash) => {
                    open.push(hash);
                    let rule = self.opened(rule, open, shorthand);
                    open.pop();
                    rule
                }
                _ => expr.clone(),
            },
            Expr::All(parts) => Expr::All(self.open_all(parts, open, true, shorthand)),
            Expr::Any(parts) => Expr::Any(self.open_all(parts, open, false, shorthand)),
        }
    }

    /// `parts` opened, a group that opens into its own kind merged in.
    fn open_all(
        &self,
        parts: &[Expr],
        open: &mut Vec<u32>,
        all: bool,
        shorthand: bool,
    ) -> Vec<Expr> {
        let mut out = vec![];
        for p in parts {
            match (self.opened(p, open, shorthand), all) {
                (Expr::All(inner), true) | (Expr::Any(inner), false) => out.extend(inner),
                (one, _) => out.push(one),
            }
        }
        out
    }

    /// [`Words::open`] for a compiled need settled at `era`.
    fn open_need(&self, need: &Need, era: Era, open: &mut Vec<u32>) -> Need {
        match need {
            Need::Flag(f) => match self.flag(&format!("flag:{f}")) {
                Some((hash, (_, rule))) if !open.contains(&hash) => {
                    open.push(hash);
                    let rule = self.open_need(&self.need(rule, era), era, open);
                    open.pop();
                    rule
                }
                _ => need.clone(),
            },
            Need::All(parts) => {
                Need::All(parts.iter().map(|p| self.open_need(p, era, open)).collect())
            }
            Need::Any(parts) => {
                Need::Any(parts.iter().map(|p| self.open_need(p, era, open)).collect())
            }
            other => other.clone(),
        }
    }

    /// Compiled `needs`, each at its era, read back in words: wherever a
    /// part is an ability word's rule, the word stands in its place, so
    /// `Bomb Bag|…|Bombchus (20)` reads `Explosives`. Eras joined with `or`,
    /// one that can never pass dropped. Returns the text and every item it
    /// comes down to.
    pub fn texts(&self, needs: &[(&Need, Era)]) -> (String, Vec<String>) {
        let mut items = BTreeSet::new();
        let mut texts: Vec<(String, bool)> = Vec::new();
        let settled: Vec<(Need, Era)> = (needs.iter())
            .map(|(n, era)| (self.open_need(n, *era, &mut vec![]).in_era(*era), *era))
            .filter(|(n, _)| *n != Need::Never)
            .collect();
        for (need, era) in &settled {
            need.items(&mut items);
            let text = self.read(need, self.forms(*era, Say::Label), Say::Label);
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
        let text = match texts.len() {
            0 if !needs.is_empty() => "never".to_owned(),
            1 => texts.remove(0).0,
            _ => join(texts, " or ").0,
        };
        (text, items.into_iter().map(str::to_owned).collect())
    }

    /// Each ability word's rule settled at `era` and its label, the
    /// widest first so a word folds before the words inside it. A word
    /// naming another that settles the same gives way to it: a child's
    /// `smash` is just `explosives`. A shorthand word is never a form, but
    /// still takes a word that only names it: `kill-tricky-door` reads as
    /// `smash`'s items.
    fn forms(&self, era: Era, say: Say) -> &[(Need, String)] {
        self.forms[era as usize][say as usize].get_or_init(|| self.settle_forms(era, say))
    }

    /// [`Self::forms`], worked out.
    fn settle_forms(&self, era: Era, say: Say) -> Forms {
        let settled: Vec<(&String, Need)> = (self.book.abilities.keys())
            .map(|w| (w, self.need(&Expr::Word(w.clone()), era)))
            .filter(|(_, n)| match n {
                Need::All(_) | Need::Any(_) => true,
                Need::Items { actors, .. } => actors.len() > 1,
                _ => false,
            })
            .collect();
        let inner = |w: &String, n: &Need| {
            (direct(&self.book.abilities[w]).into_iter())
                .any(|d| settled.iter().any(|(o, m)| *o == d && m == n))
        };
        let mut forms: Vec<(Need, String)> = (settled.iter())
            .filter(|(w, n)| !SHORTHAND.contains(&w.as_str()) && !inner(w, n))
            .map(|(w, n)| (n.clone(), self.say(w, say)))
            .collect();
        forms.sort_by_key(|(n, _)| std::cmp::Reverse(width(n)));
        forms
    }

    /// `need` as text, each part matching a form read as its word, and
    /// whether it's a group a bigger one brackets.
    fn read(&self, need: &Need, forms: &[(Need, String)], say: Say) -> (String, bool) {
        if let Some((_, label)) = forms.iter().find(|(f, _)| f == need) {
            return (label.clone(), false);
        }
        let (mut rest, all) = match need {
            Need::All(parts) => (parts.clone(), true),
            Need::Any(parts) => (parts.clone(), false),
            Need::Items { count: 1, .. } => (vec![need.clone()], false),
            Need::Items { .. } => return self.items_named(need, say),
            Need::Flag(f) => return (self.label(&format!("flag:{f}")), false),
            leaf => return (leaf.to_string(), false),
        };
        let words: Vec<(String, bool)> = (forms.iter())
            .filter(|(form, _)| take(&mut rest, form, all))
            .map(|(_, label)| (label.clone(), false))
            .collect();
        if words.is_empty() && rest.len() == 1 && rest[0] == *need {
            return self.items_named(need, say);
        }
        let parts = words
            .into_iter()
            .chain(rest.iter().map(|p| self.read(p, forms, say)));
        join(parts.collect(), if all { " and " } else { " or " })
    }

    /// The water level the part's copy `node` stands at, and its place's
    /// levels, in a place with water levels.
    pub fn water<'n>(&'n self, node: &'n str) -> Option<(&'n str, &'n [String])> {
        let map = node.split_once('#').map_or(node, |(m, _)| m);
        let water = place_of(&self.book.places, map)?.water.as_ref()?;
        let level = node.split_once(crate::logic::LEVEL);
        Some((
            level.map_or(water.start.as_str(), |(_, l)| l),
            &water.levels,
        ))
    }

    /// A place as the check panel names it: a dungeon room by its own
    /// name (`Scrub Before Slingshot`), with the water's level in a place
    /// with water levels (`Map Room (the water at low)`), a hand region by
    /// its area's and its own (`Goron City, Lower Ledge`), anything else
    /// by its area's.
    pub fn place(&self, node: &str) -> String {
        let (map, part) = node
            .split_once('#')
            .map_or((node, None), |(m, p)| (m, Some(p)));
        let number = part.and_then(|p| p.get(..2)?.parse::<u32>().ok());
        let room = number.and_then(|n| {
            (self.book.rooms.iter())
                .find(|r| r.node == map && r.file.room == n && !r.file.name.is_empty())
        });
        if let Some(room) = room {
            return match self.water(node) {
                Some((level, _)) => format!("{} ({})", room.file.name, water_word(level)),
                None => room.file.name.clone(),
            };
        }
        let area = self.area(node);
        match crate::logic::regions::split(node) {
            Some((_, region)) => format!("{area}, {}", title(region)),
            None => area,
        }
    }

    /// The area a place stands in, by its `areas/<area>` folder's name:
    /// `Dodongo's Cavern` for any of its rooms. A place no map lists reads
    /// by the ledger's id for it, its folder and an age:
    /// `hyrule-field-adult`.
    pub fn area(&self, node: &str) -> String {
        let map = node.split_once('#').map_or(node, |(m, _)| m);
        self.area_of(node)
            .unwrap_or_else(|| crate::ledger::place_name(map))
    }

    /// [`Words::area`], None for a place no area holds: a boss's room,
    /// which stands wherever its door is.
    pub fn area_of(&self, node: &str) -> Option<String> {
        let map = node.split_once('#').map_or(node, |(m, _)| m);
        if let Some(place) = super::rooms::place_of(&self.book.places, map) {
            return Some(place.name.clone());
        }
        let id = crate::ledger::place_name(map);
        let folder = id.trim_end_matches("-adult").trim_end_matches("-child");
        (self.book.places.iter())
            .find(|p| p.folder == folder)
            .map(|p| p.name.clone())
    }

    /// Names each event and boss defeat by its word and where this seed's
    /// world has it happen: `Beat King Dodongo (Dodongo's Cavern)`. `at`
    /// gives each one's item id and the areas it happens in.
    pub fn place_events(&mut self, at: impl IntoIterator<Item = (String, Vec<String>)>) {
        for (item, areas) in at {
            let Some(word) = vocab::word_of(&item) else {
                continue;
            };
            let label = format!("{} ({})", self.label(&word), areas.join(" or "));
            self.labels.insert(item, label);
        }
    }

    /// A path step's or a check's rule as the check panel says it: in its
    /// rule file's own words when it has them (`words`), else `need` read
    /// back, each room flag read as the rule that sets it and the parts
    /// always met at every one of `eras` dropped. None when nothing's left.
    pub fn said(&self, words: Option<&Expr>, need: &Need, eras: &[Era]) -> Option<String> {
        if let Some(expr) = words {
            let expr = self.opened(expr, &mut vec![], false);
            return (self.prune(&expr, eras))
                .and_then(|e| e.simplified())
                .map(|e| self.spelled(&e));
        }
        let mut texts: Vec<(String, bool)> = Vec::new();
        for &era in eras {
            let need = self.open_need(need, era, &mut vec![]).in_era(era);
            if matches!(need, Need::Always | Need::Never) {
                continue;
            }
            let text = self.read(&need, self.forms(era, Say::Word), Say::Word);
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
        (!texts.is_empty()).then(|| join(texts, " or ").0)
    }

    /// `need` at `era` as the items that meet it, by their game names: an
    /// `and` reads `+`. None when nothing could ever meet it there.
    pub fn items_at(&self, need: &Need, era: Era) -> Option<String> {
        let need = absorbed(self.open_need(need, era, &mut vec![]).in_era(era));
        let mut groups: Vec<(Need, &str)> = (GROUPS.iter())
            .map(|(w, name)| (absorbed(self.need(&Expr::Word((*w).into()), era)), *name))
            // A group of one item at this age reads as that item.
            .filter(|(n, _)| width(n) > 1)
            .collect();
        groups.sort_by_key(|(n, _)| std::cmp::Reverse(width(n)));
        (need != Need::Never).then(|| self.listed(&need, &groups).0)
    }

    /// The item actors `need` comes down to at `era`, each room flag
    /// opened into the rule that sets it.
    pub fn actors(&self, need: &Need, era: Era) -> Vec<String> {
        let need = self.open_need(need, era, &mut vec![]).in_era(era);
        let mut items = BTreeSet::new();
        need.items(&mut items);
        items.into_iter().map(str::to_owned).collect()
    }

    /// [`Words::items_at`]'s text, and the operator joining its top
    /// level, if any: a part joined by another one is bracketed.
    /// `groups` that stand whole in a part read as their names.
    fn listed(&self, need: &Need, groups: &[(Need, &str)]) -> (String, Option<&'static str>) {
        if let Some((_, name)) = groups.iter().find(|(g, _)| g == need) {
            return ((*name).to_owned(), None);
        }
        let group = |parts: &[Need], op: &'static str| {
            let mut rest = parts.to_vec();
            let names: Vec<String> = (groups.iter())
                .filter(|(g, _)| take(&mut rest, g, op == " + "))
                .map(|(_, name)| (*name).to_owned())
                .collect();
            let texts: Vec<String> = (names.into_iter())
                .chain(rest.iter().map(|n| match self.listed(n, groups) {
                    (t, Some(o)) if o != op => format!("({t})"),
                    (t, _) => t,
                }))
                .collect();
            let op = (texts.len() > 1).then_some(op);
            (texts.join(op.unwrap_or("")), op)
        };
        match need {
            Need::Always => ("nothing".to_owned(), None),
            // A bare `or` of single items: a group may stand in it.
            Need::Items { actors, count: 1 } if actors.len() > 1 => {
                let rest = vec![need.clone()];
                if groups
                    .iter()
                    .any(|(g, _)| take(&mut rest.clone(), g, false))
                {
                    return group(&rest, " or ");
                }
                match self.items_named(need, Say::Label) {
                    (text, true) => (text, Some(" or ")),
                    (text, false) => (text, None),
                }
            }
            Need::Items { .. } => match self.items_named(need, Say::Label) {
                (text, true) => (text, Some(" or ")),
                (text, false) => (text, None),
            },
            Need::Flag(f) => (self.label(&format!("flag:{f}")), None),
            Need::All(v) => group(v, " + "),
            Need::Any(v) => group(v, " or "),
            other => (self.label(&other.to_string()), None),
        }
    }

    /// An `Items` need by its actors' names, or their words as the rule
    /// files write them, and whether it's a group: `2 × Small Key`.
    fn items_named(&self, need: &Need, say: Say) -> (String, bool) {
        let Need::Items { actors, count } = need else {
            return (need.to_string(), false);
        };
        // One name for each upgrade line: its first level named.
        let mut lines = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for a in actors {
            if let Some(line) = crate::progressive::named(a.as_str()) {
                if lines.contains(&line.label) {
                    continue;
                }
                lines.push(line.label);
            }
            let word = (say == Say::Word)
                .then(|| vocab::ITEMS.iter().find(|(_, n)| n.get() == a.as_str()))
                .flatten()
                .map(|(w, _)| (*w).to_owned());
            let name = word.unwrap_or_else(|| self.label(a));
            if !names.contains(&name) {
                names.push(name);
            }
        }
        // A count of one line is its level: the rule lists the seed's
        // line in order, so 2 × Hookshot reads Longshot.
        if lines.len() == 1
            && names.len() == 1
            && *count > 1
            && let Some(level) = actors.get(*count as usize - 1)
        {
            return (self.label(level), false);
        }
        let one = names.len() == 1;
        let names = names.join(" or ");
        match (count, one) {
            (1, _) => (names, !one),
            (n, true) => (format!("{n} × {names}"), false),
            (n, false) => (format!("{n} × ({names})"), false),
        }
    }

    /// `expr` in its rule file's own words, brackets where a group nests.
    fn spelled(&self, expr: &Expr) -> String {
        let join = |parts: &[Expr], op: &str| {
            (parts.iter())
                .map(|p| match p {
                    Expr::Word(w) => self.say(w, Say::Word),
                    _ => format!("({})", self.spelled(p)),
                })
                .collect::<Vec<_>>()
                .join(op)
        };
        match expr {
            Expr::Word(w) => self.say(w, Say::Word),
            Expr::All(parts) => join(parts, " and "),
            Expr::Any(parts) => join(parts, " or "),
        }
    }

    /// A word for the player ([`Words::label`]), or as the rule files
    /// write it, an item's without its `item:` and a room flag by name.
    fn say(&self, word: &str, say: Say) -> String {
        match say {
            Say::Label => self.label(word),
            Say::Word if word.starts_with("flag:") => self.label(word),
            // An actor a rule names by its id reads by its name.
            Say::Word => match word.strip_prefix("item:").unwrap_or(word) {
                bare if bare.contains('_') => self.label(word),
                bare => bare.to_owned(),
            },
        }
    }

    /// `expr` resolved and settled at `era`. A word the book can't resolve
    /// reads as never.
    fn need(&self, expr: &Expr, era: Era) -> Need {
        (self.book.need(expr, &self.ctx))
            .unwrap_or(Need::Never)
            .in_era(era)
    }

    /// `expr` without what's always met at every one of `eras` (None when
    /// that's all of it), and without the `or` branches nothing could ever
    /// open at any of them.
    fn prune(&self, expr: &Expr, eras: &[Era]) -> Option<Expr> {
        if eras.iter().all(|e| self.need(expr, *e) == Need::Always) {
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
                    true => Some(Expr::Word("never".into())),
                    false => group(open, false),
                }
            }
        }
    }

    /// `expr` with each word labelled, brackets where a group nests.
    fn text(&self, expr: &Expr) -> String {
        let join = |parts: &[Expr], op: &str| {
            (parts.iter())
                .map(|p| match p {
                    Expr::Word(w) => self.label(w),
                    _ => format!("({})", self.text(p)),
                })
                .collect::<Vec<_>>()
                .join(op)
        };
        match expr {
            Expr::Word(w) => self.label(w),
            Expr::All(parts) => join(parts, " and "),
            Expr::Any(parts) => join(parts, " or "),
        }
    }

    /// A word as a player says it: an item by its game name, an ability
    /// by its item's when its rule names one item, a room flag by its
    /// name, anything else title-cased.
    fn label(&self, word: &str) -> String {
        if let Some(label) = self.labels.get(word) {
            return label.clone();
        }
        if let Some((_, (name, _))) = self.flag(word) {
            return name.clone();
        }
        if let Some(inner) = self.book.abilities.get(word)
            && let [one] = (direct(inner).into_iter())
                .filter_map(|w| self.labels.get(w))
                .collect::<Vec<_>>()
                .as_slice()
        {
            return (*one).clone();
        }
        if let Some(said) = keys_word(word) {
            return said;
        }
        if let Some(level) = word.strip_prefix(WATER) {
            return water_word(level);
        }
        let bare = ["item:", "event:", "flag:", "setting:"]
            .iter()
            .find_map(|p| word.strip_prefix(p))
            .unwrap_or(word);
        match bare.contains('_') {
            true => unnamed(bare),
            false => title(&bare.replace([':', '='], " ")),
        }
    }
}

/// An actor the game's text doesn't name, like a song: by its rule word
/// (`Serenade of Water`), else its id made readable.
fn unnamed(actor: &str) -> String {
    if let Some(dungeon) = keys_of(actor) {
        return format!("{dungeon} Small Key");
    }
    match vocab::ITEMS.iter().find(|(_, n)| n.get() == actor) {
        Some((word, _)) => title(word),
        None => crate::names::pretty(actor),
    }
}

/// A `water:<level>` word as a player says it: `the water at low`.
pub fn water_word(level: &str) -> String {
    format!("the water at {level}")
}

/// A `keys:<dungeon>:<n>` word as a player says it: `2 Gerudo Training
/// Ground Small Keys`.
fn keys_word(word: &str) -> Option<String> {
    let (n, count) = crate::keys::word(word.strip_prefix("keys:")?).ok()?;
    let dungeon = keys_of(&crate::key_tints::ring(n))?;
    Some(format!("{count} {dungeon} Small Keys"))
}

/// The dungeon whose small key or key ring copy `actor` is, by name.
fn keys_of(actor: &str) -> Option<&'static str> {
    let n = (1..=crate::keys::DUNGEONS.len())
        .find(|&n| actor == crate::key_tints::ring(n) || actor == crate::key_tints::chest_key(n))?;
    let flag = crate::keys::dungeon(n).name;
    let (_, name, _) = crate::inventory::DUNGEONS
        .iter()
        .find(|(f, ..)| *f == flag)?;
    Some(name)
}

/// Takes `form`'s parts out of `parts`, an `and` group's when `all`,
/// else an `or` group's, where they're all there. An `or` group's single
/// items are one `Items` part, which gives up just the form's actors.
/// Whether it took them.
///
/// Also used for [`Words::items_at`]'s groups.
fn take(parts: &mut Vec<Need>, form: &Need, all: bool) -> bool {
    let wanted: &[Need] = match (form, all) {
        (Need::All(v), true) | (Need::Any(v), false) => v,
        (Need::Items { count: 1, .. }, false) => std::slice::from_ref(form),
        _ => return false,
    };
    let singles = |n: &Need| match n {
        Need::Items { actors, count: 1 } if !all => Some(actors.clone()),
        _ => None,
    };
    let pool = parts.iter().find_map(singles).unwrap_or_default();
    let mut gone: Vec<String> = Vec::new();
    for w in wanted {
        match singles(w) {
            Some(a) if a.iter().all(|x| pool.contains(x)) => gone.extend(a),
            _ if parts.contains(w) => {}
            _ => return false,
        }
    }
    parts.retain(|p| singles(p).is_some() || !wanted.contains(p));
    for p in parts.iter_mut() {
        if let Need::Items { actors, count: 1 } = p
            && !all
        {
            actors.retain(|x| !gone.contains(x));
        }
    }
    parts.retain(|p| !matches!(p, Need::Items { actors, .. } if actors.is_empty()));
    true
}

/// How many words and items a need names, to fold the widest first.
/// `need` with each `or` part another part already covers dropped:
/// `Bow or (Bow and Fire Arrows)` is just `Bow`.
fn absorbed(need: Need) -> Need {
    match need {
        Need::All(v) => Need::All(v.into_iter().map(absorbed).collect()),
        Need::Any(v) => {
            let v: Vec<Need> = v.into_iter().map(absorbed).collect();
            // An item alone can sit among an `or`'s other single items.
            let covers = |o: &Need, q: &Need| match (o, q) {
                (
                    Need::Items {
                        actors: a,
                        count: 1,
                    },
                    Need::Items {
                        actors: b,
                        count: 1,
                    },
                ) => b.iter().all(|x| a.contains(x)),
                _ => o == q,
            };
            let covered = |p: &Need| match p {
                Need::All(parts) => {
                    (parts.iter()).any(|q| v.iter().any(|o| o != p && covers(o, q)))
                }
                _ => false,
            };
            Need::Any(v.iter().filter(|p| !covered(p)).cloned().collect())
        }
        other => other,
    }
}

fn width(need: &Need) -> usize {
    match need {
        Need::Items { actors, .. } => actors.len(),
        Need::All(v) | Need::Any(v) => v.iter().map(width).sum(),
        _ => 1,
    }
}

/// Parts joined by `op`, a group among several bracketed.
fn join(parts: Vec<(String, bool)>, op: &str) -> (String, bool) {
    match parts.len() {
        1 => parts.into_iter().next().unwrap_or_default(),
        _ => {
            let text = (parts.iter())
                .map(|(t, group)| if *group { format!("({t})") } else { t.clone() })
                .collect::<Vec<_>>()
                .join(op);
            (text, true)
        }
    }
}

/// The words `expr` names itself, not inside a nested group.
fn direct(expr: &Expr) -> Vec<&String> {
    match expr {
        Expr::Word(w) => vec![w],
        Expr::All(v) | Expr::Any(v) => (v.iter())
            .filter_map(|e| match e {
                Expr::Word(w) => Some(w),
                _ => None,
            })
            .collect(),
    }
}

/// `deku-tree beat` reads `Deku Tree Beat`; small words stay small.
fn title(words: &str) -> String {
    (words
        .split(['-', ' '])
        .filter(|w| !w.is_empty())
        .enumerate())
    .map(|(i, w)| match w {
        "of" | "the" | "and" | "to" | "in" | "on" if i > 0 => w.to_owned(),
        _ => {
            let mut c = w.chars();
            c.next()
                .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        }
    })
    .collect::<Vec<_>>()
    .join(" ")
}

/// Which branches of an `or` stay, by index, given each branch's need at
/// each of `eras`: a branch goes when another one asks no more of Link at
/// every era. `longshot` goes beside `hookshot`, since the Longshot's line
/// holds the Hookshot. Of two that ask the same, the first stays.
fn kept(needs: &[Vec<Need>], eras: &[Era]) -> Vec<usize> {
    let implies = |i: usize, j: usize| {
        (eras.iter().enumerate()).all(|(k, &era)| {
            let both = Need::Any(vec![needs[i][k].clone(), needs[j][k].clone()]);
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
    use super::*;

    fn items(actors: &[&str]) -> Need {
        let actors = actors.iter().map(|a| (*a).to_owned()).collect();
        Need::Items { actors, count: 1 }
    }

    #[test]
    fn a_keys_word_reads_as_its_count_of_its_dungeon_s_small_keys() {
        // Place words resolve through the dump's names.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let said = keys_word("keys:gerudo-training-ground:2");
        assert_eq!(said.as_deref(), Some("2 Gerudo Training Ground Small Keys"));
        assert_eq!(keys_word("keys:fake-temple:1"), None);
        assert_eq!(keys_word("item:hookshot"), None);
    }

    /// `kill-tricky-door` is only `smash`, which reads as its items: the
    /// word naming it gives way too, so no card asks to kill a Tricky
    /// Door where a boulder or the hiding hole's cover stands.
    #[test]
    fn a_word_that_only_names_a_shorthand_reads_as_its_items() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let every = crate::impossible::every_kind();
        let extras = Default::default();
        let (world, words) =
            crate::generate::known_world(&romfs, 1, &every, &extras, &[], &Default::default())
                .unwrap();
        let reads: Vec<String> = (world.locations.iter())
            .map(|l| words.texts(&[(&l.need, world.places[l.place].1)]).0)
            .filter(|t| t.contains("Tricky Door"))
            .collect();
        assert!(reads.is_empty(), "{reads:?}");
    }

    #[test]
    fn an_or_group_gives_up_a_words_items_and_keeps_the_rest() {
        let form = Need::Any(vec![items(&["FakeBomb", "FakeChu"])]);
        let mut parts = vec![items(&["FakeBomb", "FakeChu", "FakeHammer"])];
        assert!(take(&mut parts, &form, false));
        assert_eq!(parts, vec![items(&["FakeHammer"])]);
        let mut short = vec![items(&["FakeBomb"])];
        assert!(!take(&mut short, &form, false), "every item of the word");
    }

    #[test]
    fn an_and_group_gives_up_a_words_parts_only_when_all_are_there() {
        let (lens, magic) = (items(&["FakeLens"]), items(&["FakeMagic"]));
        let form = Need::All(vec![lens.clone(), magic.clone()]);
        let mut parts = vec![magic.clone(), items(&["FakeHammer"]), lens.clone()];
        assert!(take(&mut parts, &form, true));
        assert_eq!(parts, vec![items(&["FakeHammer"])]);
        assert!(!take(&mut vec![lens], &form, true));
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

    #[test]
    fn a_water_word_reads_as_the_water_at_its_level() {
        assert_eq!(water_word("low"), "the water at low");
    }

    #[test]
    fn a_word_title_cases_with_small_words_kept_small() {
        assert_eq!(title("lens-of-truth"), "Lens of Truth");
        assert_eq!(title("beat gohma"), "Beat Gohma");
        assert_eq!(title("the-fake-hill"), "The Fake Hill");
    }
}
