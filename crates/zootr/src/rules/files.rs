//! The rule files: which there are, what each may hold, and loading them
//! into a [`Book`], checked once.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use schemars::JsonSchema;
use serde::Deserialize;

use toml::Spanned;

use super::data::{self, Lines, Origin, debug_but_origin};
use super::rooms::tree::AREAS;
use super::{Book, CheckEntry, Ctx, Expr, halves, kinds, parse, rooms, vocab};
use crate::settings;
use crate::world::Era;

pub(crate) const ABILITIES: &str = "player/abilities.toml";

/// The hand rule files at the data root: the ability words alone. Every
/// other hand rule is in a place's files under `areas/` ([`halves`]).
pub(super) const HAND: &[&str] = &[ABILITIES];

/// Any rule file but `abilities.toml`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct RuleFile {
    #[serde(default)]
    #[schemars(with = "Vec<CheckRule>")]
    check: Vec<Spanned<CheckRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<ExitRule>")]
    exit: Vec<Spanned<ExitRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<SourceRule>")]
    source: Vec<Spanned<SourceRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<PlaceRule>")]
    alternative: Vec<Spanned<PlaceRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<PlaceRule>")]
    inside: Vec<Spanned<PlaceRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<KeeperRule>")]
    keeper: Vec<Spanned<KeeperRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<RawRegion>")]
    region: Vec<Spanned<RawRegion>>,
    #[serde(default)]
    #[schemars(with = "Vec<RideRule>")]
    ride: Vec<Spanned<RideRule>>,
}

/// What a shopkeeper there only by a flag needs, by the flag's GameData
/// hash, in his place's `flags.toml`: logic can't read the game's flag, so
/// his shelf's checks ask this instead. A keeper's flag with no rule fails
/// the world's build.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct KeeperRule {
    flag: String,
    needs: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CheckRule {
    hash: u64,
    /// Its name for players, written once (`check_names`).
    #[serde(default)]
    name: String,
    /// None in an entry that only names the check, or says why it's
    /// impossible or a gap, which leaves its rule to the room layer or
    /// another entry.
    needs: Option<String>,
    /// Where a check with no placement is, like a gift, or one whose
    /// placement isn't where Link gets it.
    place: Option<String>,
    era: Option<Era>,
    /// The region of its map it stands in, past the map's own.
    region: Option<String>,
    /// The setting that deals the check, so it may not be dealt.
    setting: Option<String>,
    /// Why a quest step gate the rule names no word for is always met
    /// by the time Link reaches it (`zootr logic quest-gates`).
    #[serde(rename = "quest-gate-ok")]
    quest_gate_ok: Option<String>,
    /// Why no age can ever get it, read by `impossible`.
    impossible: Option<String>,
    /// What logic lacks to reach it, read by `impossible`'s test.
    gap: Option<String>,
}

/// What an exit between two maps needs, in the `links.toml` of the place
/// it leads to. The game's exits are area sensors that need nothing, so
/// each rule is an NPC, a door or a hazard on the way, written from the
/// original game and on the playtest list. A rule covers the exit in every
/// era it exists in. One the game's data doesn't have, like a boss door,
/// says it's `added`. A `from` that names a folder above a place's leaves
/// (`kakariko-village/map-adult`) leaves every map below it.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExitRule {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub added: bool,
    pub needs: String,
    /// Why a quest step gate the rule names no word for is always met
    /// by the time Link reaches it (`zootr logic quest-gates`).
    #[serde(rename = "quest-gate-ok")]
    pub quest_gate_ok: Option<String>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(ExitRule {
    from,
    to,
    added,
    needs,
    quest_gate_ok,
    expr
});

/// A way between two maps that no exit in the game's data takes, like an
/// owl's flight: from a map, or a region of it, to one of another map's
/// arrival points.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RideRule {
    pub from: String,
    /// The region of `from`'s map it leaves from, past the map's own.
    pub region: Option<String>,
    /// The arrival point of `from`'s map whose floor it leaves from, for a
    /// map that's live: a bed beside the spot Link wakes on.
    #[serde(default)]
    pub leaves: Option<String>,
    pub to: String,
    /// The start position it lands on, spelled as a region's arrivals are.
    pub lands: String,
    pub needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(RideRule {
    from,
    region,
    leaves,
    to,
    lands,
    needs,
    expr
});

/// A rule about one place: what makes the game load its `_Alternative`
/// copy (the game's own gate is a flag logic can't evaluate), or what a
/// dungeon needs inside.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceRule {
    pub place: String,
    pub needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(PlaceRule { place, needs, expr });

/// A part of an overworld map an obstacle cuts off from another of its
/// arrival points (total entrance shuffle spec, "Overworld regions"). The
/// rest of the map is its own region, named after the map: a `[[region]]`
/// with the map's name gives it links, and it lands every arrival no other
/// region claims.
pub struct RegionRule {
    pub name: String,
    /// The map's place word without its era, like `gerudo-valley`: the
    /// region is in each era's copy of it.
    pub map: String,
    /// The start positions that land here, spelled in kebab case like
    /// `gerudo-valley-from-gerudo-fortress`. An exit placed beside one
    /// leaves from here too: the data names each arrival after the exit
    /// beside it.
    pub arrivals: Vec<String>,
    pub link: Vec<RegionLink>,
    pub origin: Origin,
}

debug_but_origin!(RegionRule {
    name,
    map,
    arrivals,
    link
});

/// A `[[region]]` as written, its links spanned.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RawRegion {
    name: String,
    map: String,
    #[serde(default)]
    arrivals: Vec<String>,
    #[serde(default)]
    #[schemars(with = "Vec<RegionLink>")]
    link: Vec<Spanned<RegionLink>>,
}

/// A way from a region to another of its map's, or to the map's own.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegionLink {
    pub to: String,
    pub needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(RegionLink { to, needs, expr });

/// Where Link gets an item that isn't shuffled yet, so logic knows, in
/// its place's `flags.toml`. An entry goes the day its source joins the
/// pool. Rules follow the original game and are on the playtest list.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceRule {
    pub name: String,
    pub place: String,
    pub era: Era,
    /// The region of its map it stands in, past the map's own.
    pub region: Option<String>,
    /// An `item:`, `beat:` or `event:` word, or a `flag:#1a2b3c4d` a place
    /// with no room files sets (Lake Hylia's soil).
    pub item: String,
    /// Whether `item` is a flag, which the source sets.
    #[serde(skip)]
    pub flag: bool,
    needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(SourceRule {
    name,
    place,
    era,
    region,
    item,
    flag,
    needs,
    expr
});

/// What a source gives as logic names it: a flag as its `#1a2b3c4d`, as a
/// room's `[[flag]]` gives it, else the game's id for the word.
fn source_word(word: &str) -> Result<String> {
    match word.strip_prefix("flag:") {
        Some(hash) => {
            let hex = hash.strip_prefix('#').filter(|h| h.len() == 8);
            ensure!(
                hex.is_some_and(|h| u32::from_str_radix(h, 16).is_ok()),
                "`{word}` isn't a flag's `flag:#1a2b3c4d`"
            );
            Ok(hash.to_owned())
        }
        None => vocab::id(word),
    }
}

pub(super) fn always() -> Expr {
    Expr::Word(super::ALWAYS.into())
}

/// The settings the rule files read, by id: `setting:bombchus=free` reads
/// `bombchus`.
pub fn settings_read() -> BTreeSet<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '=');
    let files = hand_files(data::BUILT_IN).expect("every hand file is built in");
    (files.iter())
        .flat_map(|(_, text)| text.split(move |c: char| !word(c)))
        .filter_map(|w| w.strip_prefix("setting:"))
        .map(|w| w.split_once('=').map_or(w, |(id, _)| id))
        .filter(|id| !id.is_empty())
        .map(String::from)
        .collect()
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

/// Whether `hash` is a real check: one a checks file names.
fn real(hash: u64) -> bool {
    crate::check_names::of(hash).is_some()
}

/// Every hand rule in `tree`: the files of [`HAND`], then the hand half
/// of each file of yours under `areas/` ([`halves`]), every line where it
/// is in its file.
pub(super) fn hand_files(tree: &[(&str, &str)]) -> Result<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = (hand(tree)?.into_iter())
        .map(|(p, t)| (p.to_owned(), t.to_owned()))
        .collect();
    out.extend(halves::split(tree, real)?.hand);
    Ok(out)
}

impl Book {
    /// The book from the data built in.
    pub fn load() -> Result<Self> {
        Self::from_tree(data::BUILT_IN)
    }

    /// The book from the data under `dir` as it is on disk now (a
    /// worktree's edits), not the one built in.
    pub fn load_from(dir: &Path) -> Result<Self> {
        Self::from_tree(&data::pairs(&data::read(dir)?))
    }

    /// The book from a data tree, each file by its path in it.
    pub fn from_tree(tree: &[(&str, &str)]) -> Result<Self> {
        crate::check_names::check(tree)?;
        let halves = halves::split(tree, real)?;
        let mut rooms: Vec<(&str, &str)> = data::pairs(&halves.rooms);
        rooms.extend(
            (tree.iter().copied())
                .filter(|(path, _)| rooms::claims(path) && !path.starts_with(AREAS)),
        );
        let mut files = hand(tree)?;
        files.extend(data::pairs(&halves.hand));
        Self::from_parts(&files, &rooms)
    }

    #[cfg(test)]
    pub(crate) fn from_files(files: &[(&str, &str)]) -> Result<Self> {
        Self::from_parts(files, &[])
    }

    /// The book from rule files and room files. A live room file's check
    /// takes the place of a hand rule for it.
    pub(super) fn from_parts(files: &[(&str, &str)], room_files: &[(&str, &str)]) -> Result<Self> {
        let mut book = Book {
            abilities: BTreeMap::new(),
            checks: BTreeMap::new(),
            exits: Vec::new(),
            alternatives: Vec::new(),
            insides: Vec::new(),
            sources: Vec::new(),
            regions: Vec::new(),
            rides: Vec::new(),
            keepers: BTreeMap::new(),
            origins: super::Origins::default(),
            toggles: settings::toggles(),
            rooms: Vec::new(),
            places: Vec::new(),
            kinds: Vec::new(),
        };
        // The places first: an exit may leave every map below a folder.
        (book.rooms, book.places) = rooms::load(room_files)?;
        book.kinds = kinds::load(room_files)?;
        for &(name, text) in files {
            book.add(name, text)
                .with_context(|| format!("logic/{name}"))?;
        }
        book.take_room_checks();
        book.validate()?;
        Ok(book)
    }

    /// Each live room's check in place of the hand rule for it. A check
    /// both of an area's age maps place takes each map's rule in that
    /// map's era.
    fn take_room_checks(&mut self) {
        let mut copies: BTreeMap<u64, Vec<(&rooms::Room, &rooms::Check)>> = BTreeMap::new();
        for room in self.rooms.iter().filter(|r| r.live) {
            // Each part of a map a check is taken from holds one rule.
            for c in &room.file.check {
                let these = copies.entry(c.hash).or_default();
                if !these.iter().any(|(r, _)| std::ptr::eq(*r, room)) {
                    these.push((room, c));
                }
            }
        }
        let mut entries = vec![];
        for (hash, copies) in copies {
            let needs = match &copies[..] {
                [(_, c)] => c.expr.clone(),
                many => Expr::Any(
                    (many.iter())
                        .map(|(r, c)| {
                            let eras = crate::world::node_of(&r.node).1;
                            let era = eras.iter().map(|e| Expr::Word(e.to_string()));
                            Expr::All(vec![Expr::Any(era.collect()), c.expr.clone()])
                        })
                        .collect(),
                ),
            };
            let check = copies[0].1;
            let entry = CheckEntry {
                name: check.name.clone(),
                needs,
                place: None,
                region: None,
                // A setting may leave it undealt, like a gold skulltula. Its
                // hash is a placement's: the fresh derive test keeps it so.
                optional: true,
                room: true,
                quest_gate_ok: check.quest_gate_ok.clone(),
                origin: check.origin.clone(),
            };
            entries.push((hash, entry));
        }
        self.checks.extend(entries);
    }

    /// The book with the dungeon or area in `folder` (its derive scope's,
    /// [`rooms::Room::folder`]) live, as if its `place.toml` said
    /// `derived = true`: what `logic sample` reads.
    pub fn with_live(mut self, folder: &str) -> Self {
        for room in self.rooms.iter_mut().filter(|r| r.folder == folder) {
            room.live = true;
        }
        self.take_room_checks();
        self
    }

    /// The book with `expr` as the rule of each link, check and flag keyed
    /// `key` ([`rooms::Overruled::key`]) in room `room` at `leaf`: one
    /// entry laid over, for the held-out benchmark.
    pub fn with_rule(mut self, leaf: &str, room: u32, key: &str, expr: &Expr) -> Result<Self> {
        use rooms::Entry;
        let mut laid = false;
        let at = |r: &&mut rooms::Room| r.leaf == leaf && r.file.room == room;
        for r in self.rooms.iter_mut().filter(at) {
            let file = &mut r.file;
            let links = (file.link.iter_mut()).filter(|e| e.key() == key);
            let checks = (file.check.iter_mut()).filter(|e| e.key() == key);
            let flags = (file.flag.iter_mut()).filter(|e| e.key() == key);
            let rules = (links.map(|e| &mut e.expr))
                .chain(checks.map(|e| &mut e.expr))
                .chain(flags.map(|e| &mut e.expr));
            for rule in rules {
                rule.clone_from(expr);
                laid = true;
            }
        }
        ensure!(laid, "no rule `{key}` in room {room} at {leaf}");
        self.take_room_checks();
        Ok(self)
    }

    fn add(&mut self, name: &str, text: &str) -> Result<()> {
        let lines = Lines::new(name, text);
        let need = |needs: &str, origin: &Origin| -> Result<Expr> {
            let mut expr = parse(needs).with_context(|| origin.to_string())?;
            vocab::words(&mut expr).with_context(|| origin.to_string())?;
            Ok(expr)
        };
        if name == ABILITIES || name == crate::damage::breaks::FILE {
            let table: BTreeMap<String, Spanned<String>> = toml::from_str(text)?;
            for (word, spanned) in table {
                let (needs, origin) = lines.take(spanned);
                ensure!(
                    !self.abilities.contains_key(&word),
                    "{origin}: `{word}` is already an ability word: a name is \
                     derived or written by hand, not both"
                );
                self.abilities.insert(word.clone(), need(&needs, &origin)?);
                self.origins.abilities.insert(word, origin);
            }
            return Ok(());
        }
        let file: RuleFile = toml::from_str(text)?;
        for spanned in file.check {
            let (rule, origin) = lines.take(spanned);
            let Some(needs) = rule.needs else {
                ensure!(
                    !rule.name.is_empty() || rule.impossible.is_some() || rule.gap.is_some(),
                    "{origin}: check {} has no needs: a rule needs them, and a note names the check or says it's `impossible` or a `gap`",
                    rule.hash
                );
                continue;
            };
            let place = match (rule.place, rule.era) {
                (Some(place), Some(era)) => Some((
                    vocab::node(&place).with_context(|| origin.to_string())?,
                    era,
                )),
                (None, None) => None,
                _ => bail!(
                    "{origin}: check {} needs both a place and an era, or neither",
                    rule.hash
                ),
            };
            let name = crate::check_names::of(rule.hash).map(String::from);
            let mut needs = need(&needs, &origin)?;
            super::defeat::scope(&mut needs, &rule.hash.to_string());
            let entry = CheckEntry {
                name: name.unwrap_or(rule.name),
                needs,
                place,
                region: rule.region,
                optional: rule.setting.is_some(),
                room: false,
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
            source.flag = source.item.starts_with("flag:");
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
                .and_then(|h| u32::from_str_radix(h, 16).ok())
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

    /// Resolves every rule once, so an unknown word or a loop fails at load.
    fn validate(&self) -> Result<()> {
        let ctx = Ctx::for_checks();
        let none = Origin::default();
        for (word, expr) in &self.abilities {
            let origin = self.origins.abilities.get(word).unwrap_or(&none);
            self.need(expr, &ctx)
                .with_context(|| format!("{origin}: ability `{word}`"))?;
        }
        for (hash, entry) in &self.checks {
            self.need(&entry.needs, &ctx)
                .with_context(|| format!("{}: check {hash}", entry.origin))?;
        }
        for kind in &self.kinds {
            self.need(&kind.expr, &ctx)
                .with_context(|| format!("{}: kind {}", kind.origin, kind.name))?;
        }
        for room in &self.rooms {
            let flags = (room.file.flag.iter()).map(|f| (&f.expr, f.name.as_str(), &f.origin));
            let links = (room.file.link.iter()).map(|l| (&l.expr, "a link", &l.origin));
            let checks = (room.file.check.iter()).map(|c| (&c.expr, c.name.as_str(), &c.origin));
            for (expr, what, origin) in flags.chain(links).chain(checks) {
                self.need(expr, &ctx).with_context(|| {
                    format!("{origin}: room {} of {}: {what}", room.file.room, room.node)
                })?;
            }
        }
        for exit in &self.exits {
            self.need(&exit.expr, &ctx)
                .with_context(|| format!("{}: exit {} to {}", exit.origin, exit.from, exit.to))?;
        }
        for ride in &self.rides {
            self.need(&ride.expr, &ctx)
                .with_context(|| format!("{}: ride {} to {}", ride.origin, ride.from, ride.to))?;
        }
        for alt in &self.alternatives {
            self.need(&alt.expr, &ctx)
                .with_context(|| format!("{}: alternative to {}", alt.origin, alt.place))?;
        }
        for inside in &self.insides {
            self.need(&inside.expr, &ctx)
                .with_context(|| format!("{}: inside {}", inside.origin, inside.place))?;
        }
        for source in &self.sources {
            self.need(&source.expr, &ctx)
                .with_context(|| format!("{}: source {}", source.origin, source.name))?;
        }
        for (hash, expr) in &self.keepers {
            let origin = self.origins.keepers.get(hash).unwrap_or(&none);
            self.need(expr, &ctx)
                .with_context(|| format!("{origin}: keeper flag #{hash:08x}"))?;
        }
        self.validate_regions(&ctx)
    }

    /// Each region once, in a map, linking only within it, and each
    /// check's region one of its map's.
    fn validate_regions(&self, ctx: &Ctx) -> Result<()> {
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
                self.need(&link.expr, ctx).with_context(|| {
                    format!("{}: region {} to {}", link.origin, region.name, link.to)
                })?;
            }
        }
        for (hash, entry) in &self.checks {
            if let Some(region) = &entry.region {
                ensure!(
                    map_of(region).is_some(),
                    "{}: check {hash}'s region {region} has no [[region]]",
                    entry.origin
                );
            }
        }
        for source in &self.sources {
            if let Some(region) = &source.region {
                ensure!(
                    map_of(region).is_some(),
                    "{}: source {}'s region {region} has no [[region]]",
                    source.origin,
                    source.name
                );
            }
        }
        Ok(())
    }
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
        let book = Book::load().unwrap();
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
        let words = settings::toggles();
        let known = |id: &String| {
            words
                .iter()
                .any(|w| w == id || w.starts_with(&format!("{id}=")))
        };
        assert!(read.iter().all(known), "{read:?}");
    }

    /// Each entry's origin is the line its table starts on, in the file
    /// it came from.
    #[test]
    fn every_entry_knows_where_it_is_written() {
        needs_names!();
        let book = Book::load().unwrap();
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
