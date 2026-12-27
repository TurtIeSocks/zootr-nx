//! A check's rule in words, for people: the check panel's and the Spoiler
//! Log's. An ability word that's a root (`root = true`) reads as itself,
//! one that names an item as the item, any other as its rule.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

use anyhow::Result;
use oot_api::Ability;

use super::rooms::{BEAN, RUPEE, WATER};
use super::{Book, Ctx, Expr, NEVER, Need, defeat, flag_hash, item, tricks};
use crate::dungeon::Dungeon;
use crate::known::ItemName;
use crate::lang::{FLAG, SETTING};
use crate::rule_shapes::ALWAYS;
use crate::vocab::{Deed, Item};
use crate::world::Era;
use ounce_romfs::Romfs;

mod places;
mod said;

pub use places::water_word;

/// Item groups the panel's items name as one: each ability word, settled
/// at an age, reads as its name wherever all its items stand together.
/// Picked by hand: a group reads as one only where no item in it is worth
/// telling apart. A group down to one item at an age reads as that item.
const GROUPS: [(Ability, &str); 6] = [
    (Ability::Bottle, "Bottle"),
    (Ability::Explosives, "Explosives"),
    (Ability::Bombchus, "Bombchus"),
    (Ability::AdultSword, "Sword"),
    (Ability::Shield, "Shield"),
    (Ability::Fire, "Fire"),
];

/// How a word reads: by its label for the player, or as its rule file
/// writes it.
#[derive(Clone, Copy, PartialEq)]
enum Say {
    Label,
    Word,
}

/// Ability words' settled rules, each with how it reads ([`Words::forms`]).
type Forms = Vec<(Need, String)>;

/// The rule book and one seed's settings, with a name for each item.
pub struct Words {
    book: Arc<Book>,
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
    pub fn new(romfs: &Romfs, book: Arc<Book>, ctx: Ctx) -> Result<Self> {
        // A `defeat` word reads as what beats the enemies this seed drew.
        let ctx = ctx.with_defeats(romfs)?.unwrap_or(ctx);
        let mut actors = BTreeSet::new();
        let words = Item::all_held().map(|(item, _)| Expr::Word(format!("item:{item}")));
        let abilities = (book.abilities.keys()).map(|word| Expr::Word(word.clone()));
        let checks = book.checks().map(|(_, c)| c.needs.clone());
        let needs: Vec<Need> = (words.chain(abilities).chain(checks))
            .filter_map(|e| book.need(&e, &ctx).ok())
            .collect();
        needs.iter().for_each(|n| n.items(&mut actors));
        // Events and boss defeats count as items too, but have no pack.
        actors.retain(|a| Deed::from_id(a).is_none());
        // A count of an upgrade line reads as its level: 2 × Hookshot is
        // the Longshot.
        actors.extend(
            crate::progressive::LINES
                .iter()
                .flat_map(|l| l.iter().map(|(d, _)| d.get())),
        );
        let items: Vec<ItemName> = actors.into_iter().map(ItemName::of).collect();
        let names = crate::names::Names::load(romfs, &items)?;
        // A key copy reads as its dungeon's small key in every key mode.
        let modes = crate::keys::KeyModes::unrolled();
        let labels = (items.iter())
            .map(|i| {
                let name = match crate::keys::copies::name_of(&names, i, &modes) {
                    name if keys_of(i).is_some() || name == crate::names::pretty(i) => unnamed(i),
                    name => name,
                };
                (i.to_string(), name)
            })
            .collect();
        let mut flags: HashMap<u32, (String, Expr)> = HashMap::new();
        let room_flags = book.rooms.iter().flat_map(|r| &r.file.flag);
        // A soil's bean reads as what planting it takes, like a room flag,
        // and a silver rupee as what taking it does.
        let bean = names.item(crate::known::item::MAGIC_BEAN);
        let beans = book.beans().filter_map(|b| {
            let said = format!("{bean} planted ({})", b.place());
            Some((flag_hash(&b.word())?, said, &b.expr))
        });
        let rupees = book.live_rupees().filter_map(|r| {
            let said = "Silver Rupee".to_owned();
            Some((flag_hash(&r.word())?, said, &r.expr))
        });
        let room_flags = room_flags.map(|f| (f.hash, f.name.clone(), &f.expr));
        let all = room_flags.chain(beans).chain(rupees);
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

    pub fn book(&self) -> &Book {
        &self.book
    }

    /// Whether anything could ever meet `expr` at any of `eras`.
    fn ever(&self, expr: &Expr, eras: &[Era]) -> bool {
        (eras.iter()).any(|e| self.need(expr, *e).ever(*e))
    }

    /// The room flag a `flag:` word names, or the bean or silver rupee a
    /// `bean:` or `rupee:` word does, by its hash, when a room file gives
    /// its rule.
    fn flag(&self, word: &str) -> Option<(u32, &(String, Expr))> {
        let own = word.starts_with(BEAN) || word.starts_with(RUPEE);
        let flag = (word.strip_prefix(FLAG)).or_else(|| own.then_some(word))?;
        let hash = flag_hash(flag)?;
        Some((hash, self.flags.get(&hash)?))
    }

    /// The rule a word reads as in its place: an ability's that's neither a
    /// root nor names an item itself, where its reading ends.
    fn opens(&self, word: &str) -> Option<&Expr> {
        let word = tricks::bare(word);
        let rule = self.book.abilities.get(word)?;
        (!self.book.roots.contains(word) && !rule.words().any(item::names)).then_some(rule)
    }

    /// The rule a `defeat` word stands for on this seed.
    fn beats(&self, word: &str) -> Option<Expr> {
        self.book.beats(defeat::scope_of(word)?, &self.ctx).ok()?
    }

    /// `expr` with each word that [`Words::opens`] opened, and each room
    /// flag it names opened into the rule that sets it, so a player reads
    /// the items. A flag inside its own rule stays a word, `open` holding
    /// the flags being opened.
    fn open(&self, expr: &Expr, open: &mut Vec<u32>) -> Expr {
        match expr {
            Expr::Word(w) if let Some(rule) = self.opens(w) => self.open(rule, open),
            Expr::Word(w) if let Some(rule) = self.beats(w) => self.open(&rule, open),
            Expr::Word(w) => match self.flag(w) {
                Some((hash, (_, rule))) if !open.contains(&hash) => {
                    open.push(hash);
                    let rule = self.open(rule, open);
                    open.pop();
                    rule
                }
                _ => expr.clone(),
            },
            Expr::All(parts) => Expr::All(self.open_all(parts, open, true)),
            Expr::Any(parts) => Expr::Any(self.open_all(parts, open, false)),
        }
    }

    /// `parts` opened, a group that opens into its own kind merged in.
    fn open_all(&self, parts: &[Expr], open: &mut Vec<u32>, all: bool) -> Vec<Expr> {
        let mut out = vec![];
        for p in parts {
            match (self.open(p, open), all) {
                (Expr::All(inner), true) | (Expr::Any(inner), false) => out.extend(inner),
                (one, _) => out.push(one),
            }
        }
        out
    }

    /// [`Words::open`] for a compiled need settled at `era`.
    fn open_need(&self, need: &Need, era: Era, open: &mut Vec<u32>) -> Need {
        match need {
            Need::Flag(f) => match self.flag(&format!("{FLAG}{f}")) {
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
        self.texts_naming(needs, &[])
    }

    /// [`Self::texts`] for the check `hash`: where two words settle to the
    /// same rule (`kill-gold-skulltula` and `kill-baby-dodongo`), the one
    /// its own rule names is the one read.
    pub fn texts_for(&self, hash: u64, needs: &[(&Need, Era)]) -> (String, Vec<String>) {
        let named = (self.book.check(hash)).map_or(vec![], |c| c.needs.words().collect());
        self.texts_naming(needs, &named)
    }

    fn texts_naming(&self, needs: &[(&Need, Era)], named: &[&str]) -> (String, Vec<String>) {
        let mut items = BTreeSet::new();
        let mut texts: Vec<(String, bool)> = Vec::new();
        let settled: Vec<(Need, Era)> = (needs.iter())
            .map(|(n, era)| (self.open_need(n, *era, &mut vec![]).in_era(*era), *era))
            .filter(|(n, _)| *n != Need::Never)
            .collect();
        for (need, era) in &settled {
            need.items(&mut items);
            let forms = self.forms(*era, Say::Label);
            let text = match named.is_empty() {
                true => self.read(need, forms),
                false => self.read(need, &self.preferring(forms, named)),
            };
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
    /// `smash` is just `explosives`. A word that opens is never a form, but
    /// still takes a word that only names it: `kill-tricky-door` reads as
    /// `smash`'s items.
    fn forms(&self, era: Era, say: Say) -> &[(Need, String)] {
        self.forms[era as usize][say as usize].get_or_init(|| self.settle_forms(era, say))
    }

    /// `forms` with each of `named`'s labels ahead of any other form that
    /// settles the same, so it's the one read.
    fn preferring(&self, forms: &[(Need, String)], named: &[&str]) -> Forms {
        let labels: Vec<String> = named.iter().map(|w| self.say(w, Say::Label)).collect();
        let mut forms = forms.to_vec();
        for i in 0..forms.len() {
            if !labels.contains(&forms[i].1) {
                continue;
            }
            if let Some(j) =
                (0..i).find(|&j| forms[j].0 == forms[i].0 && !labels.contains(&forms[j].1))
            {
                forms.swap(i, j);
            }
        }
        forms
    }

    /// [`Self::forms`], worked out.
    fn settle_forms(&self, era: Era, say: Say) -> Forms {
        // Opened as the needs they're matched against are.
        let open = |need: &Need| self.open_need(need, era, &mut vec![]).in_era(era);
        let settled: Vec<(&String, Need)> = (self.book.abilities.keys())
            .map(|w| (w, open(&self.need(&Expr::Word(w.clone()), era))))
            .filter(|(_, n)| match n {
                Need::All(_) | Need::Any(_) => true,
                Need::Items { actors, .. } => actors.len() > 1,
                _ => false,
            })
            .collect();
        let inner = |w: &String, n: &Need| {
            (direct(&self.book.abilities[w]).into_iter())
                .any(|d| (settled.iter()).any(|(o, m)| *o == tricks::bare(d) && m == n))
        };
        let mut forms: Vec<(Need, String)> = (settled.iter())
            .filter(|(w, n)| self.opens(w).is_none() && !inner(w, n))
            .map(|(w, n)| (n.clone(), self.say(w, say)))
            .collect();
        forms.sort_by_key(|(n, _)| std::cmp::Reverse(width(n)));
        forms
    }

    /// `need` as text, each part matching a form read as its word, and
    /// whether it's a group a bigger one brackets.
    fn read(&self, need: &Need, forms: &[(Need, String)]) -> (String, bool) {
        if let Some((_, label)) = forms.iter().find(|(f, _)| f == need) {
            return (label.clone(), false);
        }
        let (mut rest, all) = match need {
            Need::All(parts) => (parts.clone(), true),
            Need::Any(parts) => (parts.clone(), false),
            Need::Items { count: 1, .. } => (vec![need.clone()], false),
            Need::Items { .. } => return self.items_named(need),
            Need::Flag(f) => return (self.label(&format!("{FLAG}{f}")), false),
            leaf => return (leaf.to_string(), false),
        };
        let words: Vec<(String, bool)> = (forms.iter())
            .filter(|(form, _)| take(&mut rest, form, all))
            .map(|(_, label)| (label.clone(), false))
            .collect();
        if words.is_empty() && rest.len() == 1 && rest[0] == *need {
            return self.items_named(need);
        }
        let parts = words
            .into_iter()
            .chain(rest.iter().map(|p| self.read(p, forms)));
        join(parts.collect(), if all { " and " } else { " or " })
    }

    /// `need` at `era` as the items that meet it, by their game names: an
    /// `and` reads `+`. None when nothing could ever meet it there.
    pub fn items_at(&self, need: &Need, era: Era) -> Option<String> {
        let need = absorbed(self.open_need(need, era, &mut vec![]).in_era(era));
        let mut groups: Vec<(Need, &str)> = (GROUPS.iter())
            .map(|(w, name)| (absorbed(self.need(&Expr::Word(w.to_string()), era)), *name))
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
            Need::Items { actors, count } => {
                // A bare `or` of single items: a group may stand in it.
                if *count == 1 && actors.len() > 1 {
                    let rest = vec![need.clone()];
                    if (groups.iter()).any(|(g, _)| take(&mut rest.clone(), g, false)) {
                        return group(&rest, " or ");
                    }
                }
                match self.items_named(need) {
                    (text, true) => (text, Some(" or ")),
                    (text, false) => (text, None),
                }
            }
            Need::Flag(f) => (self.label(&format!("{FLAG}{f}")), None),
            Need::All(v) => group(v, " + "),
            Need::Any(v) => group(v, " or "),
            other => (self.label(&other.to_string()), None),
        }
    }

    /// An `Items` need by its actors' names, and whether it's a group:
    /// `2 × Small Key`.
    fn items_named(&self, need: &Need) -> (String, bool) {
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
            let name = self.label(a);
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

    /// `expr` as the check panel says it, brackets where a group nests.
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
    /// write it: there an item, a word that reads as one, a room flag and a
    /// soil's bean still read by name. An item's word reads the same in
    /// every place ([`tricks`]).
    fn say(&self, word: &str, say: Say) -> String {
        let word = tricks::bare(word);
        let root = self.book.roots.contains(word);
        let named = (self.book.abilities.contains_key(word) && !root)
            || item::names(word)
            || [FLAG, BEAN, WATER].iter().any(|p| word.starts_with(p));
        match say {
            Say::Word if !named => word.to_owned(),
            _ => self.label(word),
        }
    }

    /// `expr` resolved and settled at `era`. A word the book can't resolve
    /// reads as never. A water level asks nothing: a flag's rule names the
    /// one it's set at, and Link brings the water there.
    fn need(&self, expr: &Expr, era: Era) -> Need {
        let mut expr = expr.clone();
        for word in expr.words_mut().filter(|w| w.starts_with(WATER)) {
            *word = ALWAYS.to_owned();
        }
        (self.book.need(&expr, &self.ctx))
            .unwrap_or(Need::Never)
            .in_era(era)
    }

    /// A word as a player says it: an item by its game name, an ability
    /// that's no root by its item's when its rule names one item, a room
    /// flag by its name, anything else title-cased.
    fn label(&self, word: &str) -> String {
        if let Some(label) = self.labels.get(word) {
            return label.clone();
        }
        // A counted item, as a need words it: its level, or `2 × Name`.
        let counted = word.rsplit_once('*');
        if counted.is_some_and(|(_, n)| n.parse::<u32>().is_ok())
            && let Ok(need @ Need::Items { .. }) =
                (self.book).need(&Expr::Word(word.to_owned()), &self.ctx)
        {
            return self.items_named(&need).0;
        }
        if let Some((_, (name, _))) = self.flag(word) {
            return name.clone();
        }
        if !self.book.roots.contains(word)
            && let Some(inner) = self.book.abilities.get(word)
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
        let bare = ["item:", "event:", FLAG, SETTING]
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
    match Item::from_held(actor) {
        Some(item) => title(item.word()),
        None => crate::names::pretty(actor),
    }
}

/// A `keys:<dungeon>:<n>` word as a player says it: `2 Gerudo Training
/// Ground Small Keys`.
fn keys_word(word: &str) -> Option<String> {
    let (dungeon, count) = crate::keys::word(word.strip_prefix("keys:")?).ok()?;
    Some(format!("{count} {} Small Keys", dungeon.label()))
}

/// The dungeon whose small key or key ring copy `actor` is, by name.
fn keys_of(actor: &str) -> Option<&'static str> {
    let here = |d: &Dungeon| actor == crate::keys::ring(*d) || actor == crate::keys::chest_key(*d);
    crate::keys::DUNGEONS
        .iter()
        .find(|d| here(d))
        .map(|d| d.label())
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

/// How many words and items a need names, to fold the widest first.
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

#[cfg(test)]
pub(super) mod tests {
    use super::super::files::ABILITIES;
    use super::super::tests::ctx;
    use super::*;
    use crate::settings::{At, TrickAt};

    pub fn items(actors: &[&str]) -> Need {
        let actors = actors.iter().map(|a| (*a).to_owned()).collect();
        Need::Items { actors, count: 1 }
    }

    /// The words of `files`, each an ability file's path and text, with
    /// three items named.
    pub fn words(files: &[(&str, &str)]) -> Words {
        let named = [
            (Item::RocsFeather, "Roc's Feather"),
            (Item::HoverBoots, "Hover Boots"),
            (Item::Bow, "Bow"),
            (Item::Hookshot, "Hookshot"),
            (Item::Longshot, "Longshot"),
        ];
        let id = |item: Item| item.held().unwrap().get().to_owned();
        let labels = named.map(|(item, name)| (id(item), name.to_owned()));
        Words {
            book: Arc::new(Book::from_files(files).unwrap()),
            ctx: Ctx::for_checks(),
            labels: labels.into(),
            flags: HashMap::new(),
            forms: Default::default(),
        }
    }

    /// `rule` as the Needs line and the Spoiler Log read it.
    fn reads(words: &Words, rule: &str) -> (String, String) {
        let expr = super::super::parse(rule).unwrap();
        let need = words.book.need(&expr, &words.ctx).unwrap();
        let said = words.said(&[(Some(&expr), &need, Era::Adult)]).unwrap();
        (said, words.texts(&[(&need, Era::Adult)]).0)
    }

    fn both(needs: &str, spoiler: &str) -> (String, String) {
        (needs.to_owned(), spoiler.to_owned())
    }

    pub const ITEMS: &str = "jump = \"item:rocs-feather\"
hover-boots = \"adult and item:hover-boots\"
bow = \"adult and item:bow\"
";

    #[test]
    fn a_root_reads_as_its_word() {
        needs_names!();
        let root = "hover-jump = { needs = \"jump or hover-boots\", root = true }\n\
                    far = { needs = \"item:bow or hover-jump\", root = true }";
        let w = words(&[(ABILITIES, &format!("{ITEMS}{root}"))]);
        assert_eq!(reads(&w, "hover-jump"), both("hover-jump", "Hover Jump"));
        let far = reads(&w, "far");
        assert_eq!(far, both("far", "Far"), "never as the one item it names");
    }

    #[test]
    fn a_word_naming_an_item_reads_as_the_item() {
        needs_names!();
        let w = words(&[(ABILITIES, ITEMS)]);
        let boots = reads(&w, "hover-boots");
        assert_eq!(boots, both("Hover Boots", "Hover Boots"));
    }

    /// A counted item reads as its level in an upgrade line and as a count
    /// of any other, never as the actor's id with `*2` on it.
    #[test]
    fn a_counted_item_reads_as_its_level_or_its_count() {
        needs_names!();
        let w = words(&[(ABILITIES, ITEMS)]);
        // As a rule file's word loads: by the game's name, its count kept.
        let said = |rule: &str| {
            let mut expr = super::super::parse(rule).unwrap();
            super::super::friendly::words(&mut expr).unwrap();
            let need = w.book.need(&expr, &w.ctx).unwrap();
            w.said(&[(Some(&expr), &need, Era::Adult)]).unwrap()
        };
        assert_eq!(said("item:hookshot*2"), "Longshot");
        assert_eq!(said("item:hover-boots*2"), "2 × Hover Boots");
    }

    #[test]
    fn any_other_word_opens_until_a_root_or_an_item() {
        needs_names!();
        let open = "hover-jump = \"jump or hover-boots\"\nfar = \"hover-jump\"";
        let w = words(&[(ABILITIES, &format!("{ITEMS}{open}"))]);
        let items = "Roc's Feather or Hover Boots";
        assert_eq!(reads(&w, "hover-jump"), both(items, items));
        assert_eq!(reads(&w, "far"), both(items, items), "through two words");
        let (said, _) = reads(&w, "bow and far");
        assert_eq!(said, format!("Bow and ({items})"));
    }

    /// `kill-tricky-door` is only `smash`: no card asks to kill a Tricky
    /// Door where a boulder stands.
    #[test]
    fn a_root_that_only_names_a_word_that_opens_never_stands_for_its_items() {
        needs_names!();
        let open = "hover-jump = \"jump or hover-boots\"";
        let derived = "kill-fake-door = \"hover-jump\"";
        let abilities = format!("{ITEMS}{open}");
        let w = words(&[
            (ABILITIES, &abilities),
            (crate::damage::breaks::FILE, derived),
        ]);
        let (_, card) = reads(&w, "jump or hover-boots");
        assert_eq!(card, "Roc's Feather or Hover Boots");
    }

    /// Two words that settle the same read as the one a check's own rule
    /// names: the castle garden's Gold Skulltula asks to kill a Gold
    /// Skulltula, never a Baby Dodongo.
    #[test]
    fn a_check_reads_the_word_its_rule_names() {
        needs_names!();
        let same = "kill-fake-a = { needs = \"jump or hover-boots\", root = true }\n\
                    kill-fake-b = { needs = \"jump or hover-boots\", root = true }";
        let check = "[[check]]\nhash = 7\nname = \"x\"\nneeds = \"kill-fake-b\"\n";
        let w = words(&[(ABILITIES, &format!("{ITEMS}{same}")), ("A.toml", check)]);
        let expr = super::super::parse("kill-fake-b").unwrap();
        let need = w.book.need(&expr, &w.ctx).unwrap();
        let (any, _) = w.texts(&[(&need, Era::Adult)]);
        assert_eq!(any, "Kill Fake A", "with no check, the first word");
        let (own, _) = w.texts_for(7, &[(&need, Era::Adult)]);
        assert_eq!(own, "Kill Fake B");
    }

    /// An item's word that says its place reads as the bare one, whatever
    /// its rule is, and is gone where that place's trick is on.
    #[test]
    fn a_word_scoped_to_a_place_reads_as_its_bare_word() {
        needs_names!();
        for at in TrickAt::ALL {
            let word = at.item().word;
            let scoped = format!("{word}:{}", at.scope());
            for rule in [
                "\"adult and item:bow\"",
                "\"jump or hover-boots\"",
                "{ needs = \"jump or hover-boots\", root = true }",
            ] {
                let mut w = words(&[(ABILITIES, &format!("{ITEMS}{word} = {rule}"))]);
                assert_eq!(reads(&w, &scoped), reads(&w, word), "{rule}");
                assert_eq!(w.say(&scoped, Say::Label), w.say(word, Say::Label));
                // One that opens loses its place: no real one does.
                if w.opens(word).is_some() {
                    continue;
                }
                w.ctx = ctx(true, &[At::On(at.setting())]);
                let expr = super::super::parse(&scoped).unwrap();
                let need = w.book.need(&expr, &w.ctx).unwrap();
                assert_eq!(w.said(&[(Some(&expr), &need, Era::Child)]), None);
            }
        }
    }

    #[test]
    fn a_check_that_names_a_scoped_word_reads_the_bare_one() {
        needs_names!();
        for at in TrickAt::ALL {
            let word = at.item().word;
            let same = format!(
                "a-fake = {{ needs = \"jump or hover-boots\", root = true }}\n\
                 {word} = {{ needs = \"jump or hover-boots\", root = true }}"
            );
            let scoped = format!("{word}:{}", at.scope());
            let check = format!("[[check]]\nhash = 7\nname = \"x\"\nneeds = \"{scoped}\"\n");
            let w = words(&[(ABILITIES, &format!("{ITEMS}{same}")), ("A.toml", &check)]);
            let need = w.book.resolve(&*scoped, &w.ctx).unwrap();
            let (own, _) = w.texts_for(7, &[(&need, Era::Adult)]);
            assert_eq!(own, w.say(word, Say::Label));
        }
    }

    /// The real words: every check that asks one of the items in a place
    /// names the item.
    #[test]
    fn a_places_check_reads_the_item_and_never_the_place() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        needs_names!();
        let book = Book::built_in().unwrap();
        let words = Words::new(&romfs, book.clone(), Ctx::for_checks()).unwrap();
        for item in crate::settings::tricks::ITEMS {
            assert!(words.opens(item.word).is_none(), "{} opens", item.word);
            let label = words.say(item.word, Say::Label);
            let mut asked = 0;
            for (_, c) in book.checks() {
                if !c
                    .needs
                    .words()
                    .any(|w| w != item.word && tricks::bare(w) == item.word)
                {
                    continue;
                }
                let need = book.need(&c.needs, &words.ctx).unwrap();
                let Some(said) = words.said(&[(Some(&c.needs), &need, Era::Adult)]) else {
                    continue;
                };
                assert!(!said.contains(&format!("{}:", item.word)), "{said}");
                asked += usize::from(said.contains(&label));
            }
            assert!(asked > 0, "no check says {label}");
        }
    }

    /// A `defeat` reads as beating the kind there, never as a placement.
    #[test]
    fn a_defeat_word_reads_as_the_enemy_s_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        needs_names!();
        let dump = crate::holders::enemies::Dump::of(&romfs).unwrap();
        let dinolfos = crate::known::actor::ENEMY_DINOLFOS;
        let (&foe, _) = (dump.placed.iter())
            .find(|(_, p)| p.kind == ***dinolfos)
            .unwrap();
        let book = Book::built_in().unwrap();
        let words = Words::new(&romfs, book.clone(), Ctx::for_checks()).unwrap();
        let named = reads(&words, "kill-dinolfos and soul-dinolfos");
        assert_eq!(reads(&words, &format!("defeat:{foe}")), named);
    }

    #[test]
    fn a_derived_word_is_a_root() {
        needs_names!();
        let derived = "break-fake = \"jump or hover-boots\"";
        let w = words(&[(ABILITIES, ITEMS), (crate::damage::breaks::FILE, derived)]);
        assert_eq!(reads(&w, "break-fake"), both("break-fake", "Break Fake"));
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

    /// With vanilla rupees a silver door reads as what taking its rupees
    /// asks, never by their placements.
    #[test]
    fn a_vanilla_silver_rupee_never_reads_as_its_placement() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        needs_names!();
        let book = Book::built_in().unwrap();
        let slug = "ice-cavern-block-puzzle";
        let rupees = book.rupees_of(slug);
        let words = Words::new(&romfs, book.clone(), Ctx::for_checks()).unwrap();
        let need = words.book.resolve(format!("silver:{slug}"), &words.ctx);
        let need = need.unwrap();
        let (text, _) = words.texts(&[(&need, Era::Adult)]);
        let items = words.items_at(&need, Era::Adult).unwrap();
        for word in rupees {
            let at = word.trim_start_matches(RUPEE);
            assert!(
                !text.contains(at) && !items.contains(at),
                "{text} | {items}"
            );
        }
        // A word that holds silver doors still reads as itself.
        let all = words.book.resolve("trials-cleared", &words.ctx).unwrap();
        assert_eq!(words.texts(&[(&all, Era::Adult)]).0, "Trials Cleared");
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
    fn a_word_title_cases_with_small_words_kept_small() {
        assert_eq!(title("lens-of-truth"), "Lens of Truth");
        assert_eq!(title("beat gohma"), "Beat Gohma");
        assert_eq!(title("the-fake-hill"), "The Fake Hill");
    }
}
