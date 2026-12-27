//! The rule files: which there are, what each may hold, and loading them
//! into a [`Book`], checked once. The files read into plain values in
//! `zootr-logic`; this resolves them into the book.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::path::Path;
use std::sync::{Arc, LazyLock, OnceLock};

use anyhow::{Context, Result, bail, ensure};

use toml::Spanned;

use super::data::{self, Lines, Origin};
use super::rooms::tree::AREAS;
use super::{
    Book, CheckEntry, Ctx, Expr, PartRule, friendly, halves, kinds, parse, rooms, tricks, whole,
};
use crate::entrances::warps::OWLS;
use crate::lang::{FLAG, SETTING, flag_hex, setting_id};
use crate::logic::regions::{copies_of, map_word};
use crate::settings::{self, TrickAt};
use crate::vocab;
use crate::world::Era;

pub use crate::rule_shapes::{
    Ability, ExitRule, PlaceRule, RegionRule, RideRule, RuleFile, SourceRule, always,
};

pub(crate) const ABILITIES: &str = "player/abilities.toml";

/// The hand rule files at the data root: the ability words alone. Every
/// other hand rule is in a place's files under `areas/` ([`halves`]).
pub(super) const HAND: &[&str] = &[ABILITIES];

/// Whose a rule of the book is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    /// One place's.
    Place,
    /// A check's, taken from its rooms' rules, which are each there too.
    Rooms,
    /// No one place's: an ability's, or a kind's.
    Any,
}

/// What a source gives as logic names it: a flag as its `#1a2b3c4d`, as a
/// room's `[[flag]]` gives it, else the game's id for the word.
fn source_word(word: &str) -> Result<String> {
    match word.strip_prefix(FLAG) {
        Some(hash) => {
            ensure!(
                hash.strip_prefix('#').and_then(flag_hex).is_some(),
                "`{word}` isn't a flag's `flag:#1a2b3c4d`"
            );
            Ok(hash.to_owned())
        }
        None => vocab::id(word),
    }
}

/// The settings the logic files read, a room's too, by id:
/// `setting:bombchus=free` reads `bombchus`. A place's trick is read by its
/// item's word there ([`tricks`]), which no file spells as a setting.
pub fn settings_read() -> &'static BTreeSet<String> {
    static READ: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        let mut read = settings_in(data::tree());
        read.extend(TrickAt::ALL.map(|at| at.word().to_owned()));
        read
    });
    &READ
}

/// The settings the files of `tree` name, their comments left out.
fn settings_in(tree: &[(&str, &str)]) -> BTreeSet<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '=');
    (tree.iter())
        .flat_map(|(_, text)| text.lines().map(code))
        .flat_map(|line| line.split(move |c: char| !word(c)))
        .filter_map(|w| w.strip_prefix(SETTING))
        .map(setting_id)
        .filter(|id| !id.is_empty())
        .map(String::from)
        .collect()
}

/// A TOML line without its comment, which a `#` outside a string opens.
fn code(line: &str) -> &str {
    let mut quote = None;
    for (at, c) in line.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' => return &line[..at],
            _ => {}
        }
    }
    line
}

/// The hand rule files in `tree`, in [`HAND`]'s order, each of which must
/// be there, then the derived ability words beside them when derive has
/// written them.
pub(super) fn hand<'a>(tree: &[(&'a str, &'a str)]) -> Result<Vec<(&'a str, &'a str)>> {
    let mut out: Vec<(&str, &str)> = (HAND.iter())
        .map(|&name| {
            (tree.iter().copied())
                .find(|(path, _)| *path == name)
                .with_context(|| format!("no logic/{name}"))
        })
        .collect::<Result<_>>()?;
    let derived = crate::damage::breaks::FILE;
    out.extend((tree.iter().copied()).filter(|(path, _)| *path == derived));
    Ok(out)
}

/// Every hand rule in `tree`: the files of [`HAND`], then the hand half
/// of each file of yours under `areas/` ([`halves`]), every line where it
/// is in its file.
#[cfg(test)]
pub(super) fn hand_files(tree: &[(&str, &str)]) -> Result<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = (hand(tree)?.into_iter())
        .map(|(p, t)| (p.to_owned(), t.to_owned()))
        .collect();
    let names = crate::check_names::of_tree(tree)?;
    out.extend(halves::split(tree, |hash| names.contains_key(&hash))?.hand);
    Ok(out)
}

impl Book {
    /// The book from the data built in.
    pub fn load() -> Result<Self> {
        Self::from_tree(data::tree())
    }

    /// [`Self::load`]'s book, parsed once and shared.
    pub fn built_in() -> Result<&'static Arc<Self>> {
        static BOOK: OnceLock<Arc<Book>> = OnceLock::new();
        if let Some(book) = BOOK.get() {
            return Ok(book);
        }
        let read = Arc::new(Self::load()?);
        Ok(BOOK.get_or_init(|| read))
    }

    /// Lay the small keys of the dungeon at `node` at the checks `lying`,
    /// in a seed's own copy of the book: `keys`, a keys file's text, are
    /// that layout's rules, read as its derived file is and in its place.
    pub fn lay(&mut self, node: &str, keys: &str, lying: Vec<u64>) -> Result<()> {
        let place = (self.places.iter_mut()).find(|p| p.rooms.as_deref() == Some(node));
        let place = place.with_context(|| format!("{node}: no dungeon"))?;
        let path = format!("{}: a seed's layout", place.folder);
        place.keys = rooms::key_rules::rules(Some((&path, keys)), None)?;
        (place.keys.iter_mut()).for_each(|k| tricks::scope(&mut k.expr, &place.folder));
        place.lying = lying;
        Ok(())
    }

    /// The book from the data under `dir` as it is on disk now (a
    /// worktree's edits), not the one built in.
    pub fn load_from(dir: &Path) -> Result<Self> {
        Self::from_tree(&data::pairs(&data::read(dir)?))
    }

    /// The book from a data tree, each file by its path in it.
    pub fn from_tree(tree: &[(&str, &str)]) -> Result<Self> {
        whole::files(tree)?;
        let names = crate::check_names::of_tree(tree)?;
        let halves = halves::split(tree, |hash| names.contains_key(&hash))?;
        let mut rooms: Vec<(&str, &str)> = data::pairs(&halves.rooms);
        rooms.extend(
            (tree.iter().copied())
                .filter(|(path, _)| rooms::claims(path) && !path.starts_with(AREAS)),
        );
        let mut files = hand(tree)?;
        files.extend(data::pairs(&halves.hand));
        let book = Self::from_named(&files, &rooms, &names)?;
        whole::links(&book.rooms)?;
        whole::key_parts(&book)?;
        Ok(book)
    }

    #[cfg(test)]
    pub(crate) fn from_files(files: &[(&str, &str)]) -> Result<Self> {
        Self::from_parts(files, &[])
    }

    /// [`Self::from_named`] with the names built in.
    #[cfg(test)]
    pub(crate) fn from_parts(files: &[(&str, &str)], room_files: &[(&str, &str)]) -> Result<Self> {
        Self::from_named(files, room_files, crate::check_names::all())
    }

    /// The book from rule files and room files, and the checks' `names`. A
    /// live room file's check takes the place of a hand rule for it.
    fn from_named(
        files: &[(&str, &str)],
        room_files: &[(&str, &str)],
        names: &BTreeMap<u64, String>,
    ) -> Result<Self> {
        let mut book = Book {
            abilities: BTreeMap::new(),
            roots: BTreeSet::new(),
            checks: BTreeMap::new(),
            exits: Vec::new(),
            alternatives: Vec::new(),
            insides: Vec::new(),
            sources: Vec::new(),
            regions: Vec::new(),
            rides: Vec::new(),
            keepers: BTreeMap::new(),
            origins: super::Origins::default(),
            toggles: settings::rule_words(),
            rooms: Vec::new(),
            places: Vec::new(),
            kinds: Vec::new(),
        };
        // The places first: an exit may leave every map below a folder.
        (book.rooms, book.places) = rooms::load(room_files, names)?;
        for room in &mut book.rooms {
            let place = room.place()?.to_owned();
            (room.file.rules_mut()).for_each(|expr| tricks::scope(expr, &place));
        }
        for place in &mut book.places {
            (place.keys.iter_mut()).for_each(|k| tricks::scope(&mut k.expr, &place.folder));
        }
        book.kinds = kinds::load(room_files)?;
        for &(name, text) in files {
            book.add(name, text, names)
                .with_context(|| format!("logic/{name}"))?;
        }
        book.take_room_checks()?;
        book.validate()?;
        Ok(book)
    }

    /// Each live room's check in place of the hand rule for it. A check
    /// both of an area's age maps place takes each map's rule in that
    /// map's era.
    fn take_room_checks(&mut self) -> Result<()> {
        let mut copies: BTreeMap<u64, Vec<(&rooms::Room, &rooms::Check)>> = BTreeMap::new();
        for room in self.rooms.iter().filter(|r| r.live) {
            for c in &room.file.check {
                copies.entry(c.hash).or_default().push((room, c));
            }
        }
        let mut entries = vec![];
        for (hash, copies) in copies {
            let takes = takes(&copies)?;
            // Each room's rules, a rule its parts share once.
            let mut by_room: Vec<(&rooms::Room, Vec<Expr>)> = vec![];
            for (room, c) in &copies {
                let at = by_room.iter().position(|(r, _)| std::ptr::eq(*r, *room));
                let at = at.unwrap_or_else(|| {
                    by_room.push((room, vec![]));
                    by_room.len() - 1
                });
                if !by_room[at].1.contains(&c.expr) {
                    by_room[at].1.push(c.expr.clone());
                }
            }
            let any = |mut rules: Vec<Expr>| match rules.len() {
                1 => rules.remove(0),
                _ => Expr::Any(rules),
            };
            let mut by_room: Vec<_> = (by_room.into_iter()).map(|(r, e)| (r, any(e))).collect();
            let needs = match by_room.len() {
                1 => by_room.remove(0).1,
                _ => Expr::Any(
                    (by_room.into_iter())
                        .map(|(r, expr)| {
                            let eras = crate::world::eras_of(&r.node);
                            let era = eras.iter().map(|e| Expr::Word(e.to_string()));
                            Expr::All(vec![Expr::Any(era.collect()), expr])
                        })
                        .collect(),
                ),
            };
            let shared = copies.iter().all(|(_, c)| c.expr == copies[0].1.expr);
            let own = |(r, c): &(&rooms::Room, &rooms::Check)| PartRule {
                node: r.node.clone(),
                part: (r.file.room, rooms::part_of(c.part)),
                needs: c.expr.clone(),
            };
            let parts = match shared {
                true => vec![],
                false => copies.iter().map(own).collect(),
            };
            let check = copies[0].1;
            let entry = CheckEntry {
                name: check.name.clone(),
                needs,
                written: check.needs.clone(),
                parts,
                places: vec![],
                region: None,
                // A setting may leave it undealt, like a gold skulltula. Its
                // hash is a placement's: the fresh derive test keeps it so.
                optional: true,
                room: true,
                takes,
                quest_gate_ok: check.quest_gate_ok.clone(),
                origin: check.origin.clone(),
            };
            entries.push((hash, entry));
        }
        self.checks.extend(entries);
        Ok(())
    }

    /// The book with the dungeon or area in `folder` (its derive scope's,
    /// [`rooms::Room::folder`]) live, as if its `place.toml` said
    /// `derived = true`: what `logic sample` reads.
    pub fn with_live(mut self, folder: &str) -> Self {
        for room in self.rooms.iter_mut().filter(|r| r.folder == folder) {
            room.live = true;
        }
        self.take_room_checks()
            .expect("a book that loaded keeps its checks' kinds");
        self
    }

    /// The book with `expr` as the rule of each link, check, flag and
    /// rupee keyed `key` ([`rooms::Overruled::key`]) in room `room` at
    /// `leaf`: one entry laid over, for the held-out benchmark.
    pub fn with_rule(self, leaf: &str, room: u32, key: &str, expr: &Expr) -> Result<Self> {
        self.with_rules(&[(leaf, room, key, expr)])
    }

    /// [`Self::with_rule`] for each of `rules`, as leaf, room, key and rule:
    /// the benchmark's book of derive's own rules.
    pub fn with_rules(mut self, rules: &[(&str, u32, &str, &Expr)]) -> Result<Self> {
        for &(leaf, room, key, expr) in rules {
            let at = |r: &&mut rooms::Room| r.leaf == leaf && r.file.room == room;
            let mut laid = false;
            for r in self.rooms.iter_mut().filter(at) {
                laid |= set_rule(&mut r.file, key, expr);
            }
            ensure!(laid, "no rule `{key}` in room {room} at {leaf}");
        }
        self.take_room_checks()?;
        Ok(self)
    }

    /// Reads the file `name`, its checks called what `names` says.
    fn add(&mut self, name: &str, text: &str, names: &BTreeMap<u64, String>) -> Result<()> {
        let lines = Lines::new(name, text);
        let need = |needs: &str, origin: &Origin| -> Result<Expr> {
            let mut expr = parse(needs).with_context(|| origin.to_string())?;
            friendly::words(&mut expr).with_context(|| origin.to_string())?;
            if let Some(place) = rooms::place_folder(name) {
                tricks::scope(&mut expr, place);
            }
            Ok(expr)
        };
        if name == ABILITIES || name == crate::damage::breaks::FILE {
            let table: BTreeMap<String, Spanned<Ability>> = toml::from_str(text)?;
            for (word, spanned) in table {
                let (Ability { needs, root }, origin) = lines.take(spanned);
                ensure!(
                    !self.abilities.contains_key(&word),
                    "{origin}: `{word}` is already an ability word: a name is \
                     derived or written by hand, not both"
                );
                self.abilities.insert(word.clone(), need(&needs, &origin)?);
                // A derived word names what it gets past, so it's a root.
                if root || name == crate::damage::breaks::FILE {
                    self.roots.insert(word.clone());
                }
                self.origins.abilities.insert(word, origin);
            }
            return Ok(());
        }
        let file: RuleFile = toml::from_str(text)?;
        for spanned in file.check {
            let (rule, origin) = lines.take(spanned);
            let Some(written) = rule.needs else {
                ensure!(
                    !rule.name.is_empty() || rule.impossible.is_some() || rule.gap.is_some(),
                    "{origin}: check {} has no needs: a rule needs them, and a note names the check or says it's `impossible` or a `gap`",
                    rule.hash
                );
                continue;
            };
            let places = match (rule.place, rule.era) {
                (Some(place), Some(era)) => {
                    let age = Era::of(&era).with_context(|| {
                        format!(
                            "{origin}: check {}'s era `{era}` is neither child nor adult",
                            rule.hash
                        )
                    })?;
                    let node = vocab::node(&place).with_context(|| origin.to_string())?;
                    vec![(node, age)]
                }
                (Some(place), None) => {
                    let copies = copies_of(&place);
                    ensure!(
                        copies.len() > 1,
                        "{origin}: check {} at `{place}` needs an era, or a map's word without its age",
                        rule.hash
                    );
                    copies
                }
                (None, None) => vec![],
                (None, Some(_)) => bail!("{origin}: check {} has an era and no place", rule.hash),
            };
            if let Some(setting) = &rule.setting {
                let asked = |t: &String| t == setting || setting_id(t) == setting;
                ensure!(
                    self.toggles.iter().any(asked),
                    "{origin}: check {}'s setting `{setting}` isn't one there is",
                    rule.hash
                );
            }
            let name = names.get(&rule.hash).cloned();
            let mut needs = need(&written, &origin)?;
            super::defeat::scope(&mut needs, &rule.hash.to_string());
            let entry = CheckEntry {
                name: name.unwrap_or(rule.name),
                needs,
                written,
                parts: vec![],
                places,
                region: rule.region,
                optional: rule.setting.is_some(),
                room: false,
                takes: super::Takes::Measured,
                quest_gate_ok: rule.quest_gate_ok,
                origin,
            };
            let origin = entry.origin.clone();
            if let Some(other) = self.checks.insert(rule.hash, entry) {
                bail!(
                    "check {} has two rules, at {} and {origin}",
                    rule.hash,
                    other.origin
                );
            }
        }
        for spanned in file.exit {
            let (mut exit, origin) = lines.take(spanned);
            let node = |word: &str| vocab::node(word).with_context(|| origin.to_string());
            let froms = match exit.from.contains('/') {
                true => self
                    .maps_under(&exit.from)
                    .with_context(|| origin.to_string())?,
                false => vec![node(&exit.from)?],
            };
            exit.to = node(&exit.to)?;
            exit.expr = need(&exit.needs, &origin)?;
            exit.origin = origin;
            for from in froms {
                self.exits.push(ExitRule {
                    from,
                    ..exit.clone()
                });
            }
        }
        for spanned in file.ride {
            let (mut ride, origin) = lines.take(spanned);
            let node = |word: &str| vocab::node(word).with_context(|| origin.to_string());
            ride.from = node(&ride.from)?;
            ride.to = node(&ride.to)?;
            if let Some(owl) = &ride.owl {
                let known = OWLS.iter().any(|o| o.ride == owl);
                ensure!(known, "{origin}: no owl is called `{owl}`");
            }
            ride.expr = need(&ride.needs, &origin)?;
            ride.origin = origin;
            self.rides.push(ride);
        }
        for (rules, list, kind) in [
            (file.alternative, &mut self.alternatives, "alternative"),
            (file.inside, &mut self.insides, "inside"),
        ] {
            for spanned in rules {
                let (mut place, origin) = lines.take(spanned);
                place.place = vocab::node(&place.place).with_context(|| origin.to_string())?;
                place.expr = need(&place.needs, &origin)?;
                if let Some(other) = list.iter().find(|a| a.place == place.place) {
                    bail!(
                        "{} has two {kind} rules, at {} and {origin}",
                        place.place,
                        other.origin
                    );
                }
                place.origin = origin;
                list.push(place);
            }
        }
        for spanned in file.source {
            let (mut source, origin) = lines.take(spanned);
            source.place = vocab::node(&source.place).with_context(|| origin.to_string())?;
            source.flag = source.item.starts_with(FLAG);
            source.item = source_word(&source.item).with_context(|| origin.to_string())?;
            source.expr = need(&source.needs, &origin)?;
            source.origin = origin;
            self.sources.push(source);
        }
        for spanned in file.region {
            let (raw, origin) = lines.take(spanned);
            let mut link = Vec::new();
            for spanned in raw.link {
                let (mut l, origin) = lines.take(spanned);
                l.expr = need(&l.needs, &origin)?;
                l.origin = origin;
                link.push(l);
            }
            self.regions.push(RegionRule {
                name: raw.name,
                map: raw.map,
                arrivals: raw.arrivals,
                link,
                origin,
            });
        }
        for spanned in file.keeper {
            let (keeper, origin) = lines.take(spanned);
            let hash = (keeper.flag.strip_prefix('#'))
                .and_then(flag_hex)
                .with_context(|| format!("{origin}: keeper flag {} isn't a #hash", keeper.flag))?;
            let needs = need(&keeper.needs, &origin)?;
            if let Some(other) = self.origins.keepers.get(&hash) {
                bail!(
                    "keeper flag {} has two rules, at {other} and {origin}",
                    keeper.flag
                );
            }
            self.keepers.insert(hash, needs);
            self.origins.keepers.insert(hash, origin);
        }
        Ok(())
    }

    /// The maps of the leaves under `folder`, a place's folder and a path
    /// in it: `kakariko-village/map-adult` holds both adult maps.
    fn maps_under(&self, folder: &str) -> Result<Vec<String>> {
        let (place, dir) = folder.split_once('/').unwrap_or((folder, ""));
        let place = (self.places.iter())
            .find(|p| p.folder == place)
            .with_context(|| format!("no place `{place}`"))?;
        let maps: Vec<String> = (place.maps.iter())
            .filter(|(d, _)| d == dir || d.starts_with(&format!("{dir}/")))
            .map(|(_, node)| node.clone())
            .collect();
        ensure!(!maps.is_empty(), "`{folder}` holds no map");
        Ok(maps)
    }

    /// Hands `visit` every rule: whose it is, the rule, and what an error
    /// calls it.
    pub(super) fn each_rule<'a>(
        &'a self,
        visit: &mut dyn FnMut(Whose, &'a Expr, &dyn Display) -> Result<()>,
    ) -> Result<()> {
        let none = Origin::default();
        for (word, expr) in &self.abilities {
            let at = self.origins.abilities.get(word).unwrap_or(&none);
            visit(Whose::Any, expr, &format_args!("{at}: ability `{word}`"))?;
        }
        for (hash, c) in &self.checks {
            let whose = if c.room { Whose::Rooms } else { Whose::Place };
            visit(whose, &c.needs, &format_args!("{}: check {hash}", c.origin))?;
        }
        for k in &self.kinds {
            let what = format_args!("{}: kind {}", k.origin, k.name);
            visit(Whose::Any, &k.expr, &what)?;
        }
        for room in &self.rooms {
            let (n, node) = (room.file.room, &room.node);
            for (expr, what, at) in room.file.rules() {
                let what = format_args!("{at}: room {n} of {node}: {what}");
                visit(Whose::Place, expr, &what)?;
            }
        }
        for place in &self.places {
            let at = &place.folder;
            for k in &place.keys {
                let what = format_args!("{at}: the keys of part {}", k.part);
                visit(Whose::Place, &k.expr, &what)?;
            }
        }
        for e in &self.exits {
            let what = format_args!("{}: exit {} to {}", e.origin, e.from, e.to);
            visit(Whose::Place, &e.expr, &what)?;
        }
        for r in &self.rides {
            let what = format_args!("{}: ride {} to {}", r.origin, r.from, r.to);
            visit(Whose::Place, &r.expr, &what)?;
        }
        for a in &self.alternatives {
            let what = format_args!("{}: alternative to {}", a.origin, a.place);
            visit(Whose::Place, &a.expr, &what)?;
        }
        for i in &self.insides {
            let what = format_args!("{}: inside {}", i.origin, i.place);
            visit(Whose::Place, &i.expr, &what)?;
        }
        for s in &self.sources {
            let what = format_args!("{}: source {}", s.origin, s.name);
            visit(Whose::Place, &s.expr, &what)?;
        }
        for (hash, expr) in &self.keepers {
            let at = self.origins.keepers.get(hash).unwrap_or(&none);
            let what = format_args!("{at}: keeper flag #{hash:08x}");
            visit(Whose::Place, expr, &what)?;
        }
        for region in &self.regions {
            for l in &region.link {
                let what = format_args!("{}: region {} to {}", l.origin, region.name, l.to);
                visit(Whose::Place, &l.expr, &what)?;
            }
        }
        Ok(())
    }

    /// Resolves every rule once, so an unknown word or a loop fails at load.
    fn validate(&self) -> Result<()> {
        rooms::check_book_water(self)?;
        let ctx = Ctx::for_checks();
        self.each_rule(&mut |_, expr, what| {
            self.need(expr, &ctx).with_context(|| what.to_string())?;
            Ok(())
        })?;
        self.validate_regions()
    }

    /// Each region once, in a map, linking only within it, and each
    /// check's region one of its map's.
    fn validate_regions(&self) -> Result<()> {
        let mut names = BTreeSet::new();
        for region in &self.regions {
            ensure!(
                region.name != region.map || region.arrivals.is_empty(),
                "{}: {}'s own region lists arrivals, but it takes every one no other region does",
                region.origin,
                region.map
            );
            ensure!(
                names.insert(&region.name),
                "{}: two regions named {}",
                region.origin,
                region.name
            );
        }
        let map_of = |name: &str| {
            let region = self.regions.iter().find(|r| r.name == name);
            region.map(|r| r.map.as_str())
        };
        for region in &self.regions {
            for link in &region.link {
                let to = map_of(&link.to).unwrap_or(&link.to);
                ensure!(
                    to == region.map && link.to != region.name,
                    "{}: region {} links to {}, not another region of {}",
                    link.origin,
                    region.name,
                    link.to,
                    region.map
                );
            }
        }
        // A check with no place written stands where its placement does,
        // which only the world knows.
        let checks = (self.checks.iter()).map(|(hash, c)| {
            // Every copy of a map has the map's regions.
            let place = c.places.first().map(|(node, _)| node.as_str());
            (&c.region, place, &c.origin, format!("check {hash}"))
        });
        let sources = (self.sources.iter()).map(|s| {
            (
                &s.region,
                Some(s.place.as_str()),
                &s.origin,
                format!("source {}", s.name),
            )
        });
        for (region, place, origin, what) in checks.chain(sources) {
            let Some(region) = region else { continue };
            let map = map_of(region)
                .with_context(|| format!("{origin}: {what}'s region {region} has no [[region]]"))?;
            if let Some(here) = place.map(map_word) {
                ensure!(
                    here == map,
                    "{origin}: {what} stands in {here}, and its region {region} is one of {map}'s"
                );
            }
        }
        Ok(())
    }
}

/// How the kind's need joins a check's rule, from its `copies` in live
/// rooms: one way for all, or the load fails.
fn takes(copies: &[(&rooms::Room, &rooms::Check)]) -> Result<super::Takes> {
    use super::Takes;
    let of = |(r, c): &(&rooms::Room, &rooms::Check)| match (r.drawn, c.own()) {
        (false, _) => Takes::Measured,
        (true, true) => Takes::Own,
        (true, false) => Takes::Kind,
    };
    let first = of(&copies[0]);
    if let Some(other) = copies.iter().find(|c| of(c) != first) {
        bail!(
            "{}: check {} takes its kind's need in one copy and not another ({}): \
             write its rule in both, or in neither",
            other.1.origin,
            other.1.hash,
            copies[0].1.origin
        );
    }
    Ok(first)
}

/// Sets `expr` as the rule of each link, check, flag and rupee in `file`
/// keyed `key`: whether there was one.
fn set_rule(file: &mut rooms::RoomFile, key: &str, expr: &Expr) -> bool {
    use rooms::Entry;
    let links = (file.link.iter_mut()).filter(|e| e.key() == key);
    let checks = (file.check.iter_mut()).filter(|e| e.key() == key);
    let flags = (file.flag.iter_mut()).filter(|e| e.key() == key);
    let rupees = (file.rupee.iter_mut()).filter(|e| e.key() == key);
    let rules = (links.map(|e| &mut e.expr))
        .chain(checks.map(|e| &mut e.expr))
        .chain(flags.map(|e| &mut e.expr))
        .chain(rupees.map(|e| &mut e.expr));
    let mut set = false;
    for rule in rules {
        rule.clone_from(expr);
        set = true;
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_gives_a_flag_by_its_hash() {
        assert_eq!(source_word("flag:#1294bb19").unwrap(), "#1294bb19");
        assert!(source_word("flag:#12").is_err());
        assert!(source_word("flag:FakeSoil").is_err());
    }

    #[test]
    fn files_fail_loudly() {
        let abilities = (ABILITIES, "a = \"b\"\nb = \"a\"");
        assert!(Book::from_files(&[abilities]).is_err());
        let unknown = (ABILITIES, "a = \"item:hookshot or strength\"");
        assert!(Book::from_files(&[unknown]).is_err());
        let written = (ABILITIES, "a = \"Item_A\"");
        assert!(Book::from_files(&[written]).is_err());
        let hand = (ABILITIES, "a = \"child\"");
        let derived = (crate::damage::breaks::FILE, "b = \"adult\"");
        assert!(Book::from_files(&[hand, derived]).is_ok());
        let both = (crate::damage::breaks::FILE, "a = \"adult\"");
        let err = format!("{:#}", Book::from_files(&[hand, both]).err().unwrap());
        assert!(err.contains("`a` is already an ability word"), "{err}");
        let twice = "[[check]]\nhash = 1\nname = \"x\"\nneeds = \"child\"\n";
        let ok = (ABILITIES, "");
        let err = Book::from_files(&[ok, ("A.toml", twice), ("B.toml", twice)]).err();
        let err = format!("{:#}", err.unwrap());
        assert!(err.contains("at A.toml:1 and B.toml:1"), "{err}");
        assert!(Book::from_files(&[ok, ("A.toml", "[[check]]\nhash = 1\n")]).is_err());
        // An entry with no need only marks the check, and is no rule.
        let marked = "[[check]]\nhash = 1\nimpossible = \"x\"\n";
        let book = Book::from_files(&[ok, ("A.toml", marked)]).unwrap();
        assert!(book.check(1).is_none());
        let named = "[[check]]\nhash = 1\nname = \"KF Fake Chest\"\n";
        let book = Book::from_files(&[ok, ("A.toml", named)]).unwrap();
        assert!(book.check(1).is_none());
        let both = Book::from_files(&[ok, ("A.toml", marked), ("B.toml", twice)]).unwrap();
        assert_eq!(both.check(1).unwrap().origin.path, "B.toml");
        assert!(Book::from_files(&[ok, ("A.toml", twice)]).is_ok());
        let inside = "[[inside]]\nplace = \"deku-tree\"\nneeds = \"child\"\n";
        assert!(Book::from_files(&[ok, ("A.toml", inside)]).is_ok());
        assert!(Book::from_files(&[ok, ("A.toml", inside), ("B.toml", inside)]).is_err());
    }

    #[test]
    fn an_exit_from_a_folder_leaves_every_map_below_it() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let mut froms: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        for e in &book.exits {
            froms
                .entry(format!("{} {}", e.origin, e.to))
                .or_default()
                .insert(&e.from);
        }
        assert!(
            froms.values().any(|f| f.len() == 2),
            "no exit written for a folder"
        );
        let bad =
            "[[exit]]\nfrom = \"fake-hill/map-adult\"\nto = \"deku-tree\"\nneeds = \"child\"\n";
        let err = Book::from_files(&[(ABILITIES, ""), ("a.toml", bad)])
            .err()
            .unwrap();
        assert!(
            format!("{err:#}").contains("no place `fake-hill`"),
            "{err:#}"
        );
    }

    /// A misspelt owl would keep its ride where the game lands it, with
    /// Shuffle Owl Drops on.
    #[test]
    fn a_ride_names_an_owl_there_is() {
        let ride = |owl: &str| {
            let text = format!(
                "[[ride]]\nfrom = \"deku-tree\"\nto = \"deku-tree\"\nlands = \"fake\"\nowl = \"{owl}\"\nneeds = \"always\"\n"
            );
            Book::from_files(&[(ABILITIES, ""), ("a.toml", &text)]).err()
        };
        assert!(ride("summit").is_none());
        let err = format!("{:#}", ride("sumit").unwrap());
        assert!(err.contains("`sumit`"), "{err}");
    }

    /// A check whose setting is misspelt would count as one a seed may
    /// leave undealt, whatever the settings say.
    #[test]
    fn a_checks_setting_is_one_there_is() {
        let check = |setting: &str| {
            let rule = format!(
                "[[check]]\nhash = 1\nname = \"x\"\nneeds = \"child\"\nsetting = \"{setting}\"\n"
            );
            Book::from_files(&[(ABILITIES, ""), ("a.toml", &rule)])
        };
        for there in ["cows", "fishsanity", "beans=shuffled"] {
            assert!(check(there).is_ok(), "{there}");
        }
        for gone in ["cow", "beans=shufled"] {
            let err = format!("{:#}", check(gone).err().unwrap());
            assert!(err.contains(gone) && err.contains("a.toml"), "{err}");
        }
    }

    #[test]
    fn a_region_is_one_of_the_map_its_check_stands_in() {
        let region = "[[region]]\nname = \"far-side\"\nmap = \"gerudo-valley\"\n";
        let at = |place: &str| {
            let check = format!(
                "[[check]]\nhash = 1\nname = \"x\"\nplace = \"{place}\"\nera = \"child\"\n\
                 region = \"far-side\"\nneeds = \"always\"\n"
            );
            Book::from_files(&[(ABILITIES, ""), ("a.toml", region), ("b.toml", &check)])
        };
        assert!(at("gerudo-valley-child").is_ok());
        let err = format!("{:#}", at("kokiri-forest-child").err().unwrap());
        assert!(err.contains("far-side"), "{err}");
        let source = |place: &str| {
            let source = format!(
                "[[source]]\nname = \"x\"\nplace = \"{place}\"\nera = \"child\"\n\
                 region = \"far-side\"\nitem = \"beat:morpha\"\nneeds = \"always\"\n"
            );
            Book::from_files(&[(ABILITIES, ""), ("a.toml", region), ("b.toml", &source)])
        };
        assert!(source("gerudo-valley-child").is_ok());
        assert!(source("kokiri-forest-child").is_err());
    }

    /// Kakariko's child map, its adult one and the burning one, each at its
    /// age. A map with one copy still says its age.
    #[test]
    fn a_place_without_its_age_is_every_copy_of_the_map() {
        needs_names!();
        let at = |place: &str| {
            let check = format!(
                "[[check]]\nhash = 1\nname = \"x\"\nplace = \"{place}\"\nneeds = \"always\"\n"
            );
            Book::from_files(&[(ABILITIES, ""), ("a.toml", &check)])
        };
        let book = at("kakariko-village").unwrap();
        let mut places = book.check(1).unwrap().places.clone();
        places.sort();
        let mut want = [
            ("kakariko-village-child", Era::Child),
            ("kakariko-village-adult", Era::Adult),
            ("kakariko-village-adult-alternative", Era::Adult),
        ]
        .map(|(word, era)| (vocab::node(word).unwrap(), era));
        want.sort();
        assert_eq!(places, want);
        for one in ["deku-tree", "kakariko-village-child", "no-such"] {
            assert!(at(one).is_err(), "{one}");
        }
    }

    #[test]
    fn an_unknown_word_names_itself_and_its_file() {
        let ok = (ABILITIES, "");
        let bad_item = (ABILITIES, "a = \"item:no-such\"");
        let bad_place = "[[exit]]\nfrom = \"nowhere\"\nto = \"deku-tree\"\nneeds = \"child\"\n";
        let bad_source = "[[source]]\nname = \"x\"\nplace = \"deku-tree\"\nera = \"child\"\nitem = \"beat:no-such\"\nneeds = \"always\"\n";
        let cases = [
            (
                vec![bad_item],
                "item:no-such",
                "logic/player/abilities.toml",
            ),
            (vec![ok, ("a.toml", bad_place)], "nowhere", "logic/a.toml"),
            (
                vec![ok, ("b.toml", bad_source)],
                "beat:no-such",
                "logic/b.toml",
            ),
        ];
        for (files, word, file) in cases {
            let err = Book::from_files(&files).err().unwrap();
            let err = format!("{err:#}");
            assert!(err.contains(word) && err.contains(file), "{err}");
        }
    }

    #[test]
    fn the_settings_rules_read_are_settings() {
        let read = settings_read();
        assert!(read.contains("open-forest") && read.contains("kakariko-gate"));
        assert!(read.contains("bombchus"), "a choice is read by its id");
        assert!(
            read.contains("dungeon-shortcuts"),
            "a room file reads it, no rule file does"
        );
        assert!((TrickAt::ALL.iter()).all(|at| read.contains(at.word())));
        let words = settings::rule_words();
        let known = |id: &String| {
            words
                .iter()
                .any(|w| w == id || w.starts_with(&format!("{id}=")))
        };
        assert!(read.iter().all(known), "{read:?}");
    }

    /// A comment may name a setting no rule reads, and a flag's `#` opens
    /// no comment.
    #[test]
    fn a_comment_reads_no_setting() {
        let tree = [(
            "a.toml",
            "# setting:fake-head\n\
             needs = \"flag:#0000000a or setting:fake-a\" # or setting:fake-tail\n\
             needs = 'setting:fake-b=on'\n",
        )];
        let read: Vec<String> = settings_in(&tree).into_iter().collect();
        assert_eq!(read, ["fake-a", "fake-b"]);
    }

    /// Each entry's origin is the line its table starts on, in the file
    /// it came from.
    #[test]
    fn every_entry_knows_where_it_is_written() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let line = |o: &Origin| -> &str {
            let text = data::built_in(&o.path);
            let at = usize::try_from(o.line).unwrap();
            text.lines().nth(at - 1).unwrap_or_default().trim()
        };
        let mut tables: Vec<(&Origin, &str)> = vec![];
        tables.extend(book.checks.values().map(|c| (&c.origin, "[[check]]")));
        tables.extend(book.exits.iter().map(|e| (&e.origin, "[[exit]]")));
        tables.extend(book.rides.iter().map(|e| (&e.origin, "[[ride]]")));
        tables.extend(book.insides.iter().map(|e| (&e.origin, "[[inside]]")));
        tables.extend(
            book.alternatives
                .iter()
                .map(|e| (&e.origin, "[[alternative]]")),
        );
        tables.extend(book.sources.iter().map(|e| (&e.origin, "[[source]]")));
        tables.extend(book.regions.iter().map(|e| (&e.origin, "[[region]]")));
        let links = book.regions.iter().flat_map(|r| &r.link);
        tables.extend(links.map(|e| (&e.origin, "[[region.link]]")));
        tables.extend(book.kinds.iter().map(|e| (&e.origin, "[[kind]]")));
        tables.extend(book.origins.keepers.values().map(|o| (o, "[[keeper]]")));
        for room in &book.rooms {
            let (f, s) = (&room.file, &room.spots);
            tables.extend(f.link.iter().map(|e| (&e.origin, "[[link]]")));
            tables.extend(f.check.iter().map(|e| (&e.origin, "[[check]]")));
            tables.extend(f.flag.iter().map(|e| (&e.origin, "[[flag]]")));
            tables.extend(f.bean.iter().map(|e| (&e.origin, "[[bean]]")));
            tables.extend(f.rupee.iter().map(|e| (&e.origin, "[[rupee]]")));
            tables.extend(f.level.iter().map(|e| (&e.origin, "[[level]]")));
            tables.extend(f.exit.iter().map(|e| (&e.origin, "[[exit]]")));
            tables.extend(f.arrival.iter().map(|e| (&e.origin, "[[arrival]]")));
            tables.extend(f.part.iter().map(|e| (&e.origin, "[[part]]")));
            tables.extend(f.knowledge.iter().map(|e| (&e.origin, "[[knowledge]]")));
            tables.extend(f.pushable.iter().map(|e| (&e.origin, "[[pushable]]")));
            tables.extend(s.link.iter().map(|e| (&e.origin, "[[link]]")));
            tables.extend(s.flag.iter().map(|e| (&e.origin, "[[flag]]")));
            tables.extend(s.floor.iter().map(|e| (&e.origin, "[[floor]]")));
            tables.extend(s.part.iter().map(|e| (&e.origin, "[[part]]")));
            tables.extend(s.wall.iter().map(|e| (&e.origin, "[[wall]]")));
        }
        assert!(tables.len() > 5000, "{}", tables.len());
        for (origin, table) in tables {
            assert_eq!(line(origin), table, "{origin}");
        }
        for (word, origin) in &book.origins.abilities {
            assert!(line(origin).starts_with(&format!("{word} = ")), "{origin}");
        }
        // A live room's check stands for the hand rule, from its room file.
        let room = book.checks.values().find(|c| c.room).unwrap();
        assert!(rooms::claims(&room.origin.path), "{}", room.origin);
    }
}
