//! The rule files: which there are, what each may hold, and loading them
//! into a [`Book`], checked once.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

use toml::Spanned;

use super::data::{self, Lines, Origin, debug_but_origin};
use super::{Book, CheckEntry, Ctx, Expr, kinds, parse, rooms, vocab};
use crate::settings;
use crate::world::Era;

pub(super) const ABILITIES: &str = "abilities.toml";

/// The hand rule files, by path under the data root, in the order they
/// load.
pub(super) const HAND: &[&str] = &[
    ABILITIES,
    "exits.toml",
    "gifts.toml",
    "bottom-of-the-well.toml",
    "deku-tree.toml",
    "kokiri-forest.toml",
    "hyrule-field.toml",
    "lost-woods.toml",
    "gerudo-valley.toml",
    "death-mountain-crater.toml",
    "haunted-wasteland.toml",
    "death-mountain-trail.toml",
    "zora-domain.toml",
    "zora-river.toml",
    "gerudo-fortress.toml",
    "desert-colossus.toml",
    "vanilla.toml",
    "shops.toml",
    "bosses.toml",
    "cows.toml",
    "fish.toml",
    "beans.toml",
    "goron-city.toml",
    "graveyard.toml",
    "water-temple.toml",
    "spirit-temple.toml",
    "ganons-castle.toml",
    "grottos.toml",
    "forest-temple.toml",
    "shadow-temple.toml",
    "fire-temple.toml",
    "ice-cavern.toml",
    "gerudo-training-ground.toml",
    "jabu-jabu.toml",
    "dodongos-cavern.toml",
];

/// Any rule file but `abilities.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    #[serde(default)]
    check: Vec<Spanned<CheckRule>>,
    #[serde(default)]
    exit: Vec<Spanned<ExitRule>>,
    #[serde(default)]
    source: Vec<Spanned<SourceRule>>,
    #[serde(default)]
    alternative: Vec<Spanned<PlaceRule>>,
    #[serde(default)]
    inside: Vec<Spanned<PlaceRule>>,
    #[serde(default)]
    keeper: Vec<Spanned<KeeperRule>>,
    #[serde(default)]
    region: Vec<Spanned<RawRegion>>,
    #[serde(default)]
    ride: Vec<Spanned<RideRule>>,
}

/// What a shopkeeper there only by a flag needs: logic can't read the
/// game's flag, so his shelf's checks ask this instead.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeeperRule {
    flag: String,
    needs: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckRule {
    hash: u64,
    /// A draft name for `probe names`, until its region's names file
    /// (`check_names`) replaces it.
    #[serde(default)]
    name: String,
    needs: String,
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
}

/// What an exit between two maps needs. One the game's data doesn't have,
/// like a boss door, says it's `added`.
#[derive(Deserialize)]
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RideRule {
    pub from: String,
    /// The region of `from`'s map it leaves from, past the map's own.
    pub region: Option<String>,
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
    to,
    lands,
    needs,
    expr
});

/// A rule about one place: what makes the game load its `_Alternative`
/// copy (the game's own gate is a flag logic can't evaluate), or what a
/// dungeon needs inside.
#[derive(Deserialize)]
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRegion {
    name: String,
    map: String,
    #[serde(default)]
    arrivals: Vec<String>,
    #[serde(default)]
    link: Vec<Spanned<RegionLink>>,
}

/// A way from a region to another of its map's, or to the map's own.
#[derive(Deserialize)]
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

/// Where Link gets an item that isn't shuffled yet.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRule {
    pub name: String,
    pub place: String,
    pub era: Era,
    /// The region of its map it stands in, past the map's own.
    pub region: Option<String>,
    pub item: String,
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
    needs,
    expr
});

pub(super) fn always() -> Expr {
    Expr::Word(super::ALWAYS.into())
}

/// The settings the rule files read, by id: `setting:bombchus=free` reads
/// `bombchus`.
pub fn settings_read() -> BTreeSet<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '=');
    (hand(data::BUILT_IN).expect("every hand file is built in"))
        .into_iter()
        .flat_map(|(_, text)| text.split(move |c: char| !word(c)))
        .filter_map(|w| w.strip_prefix("setting:"))
        .map(|w| w.split_once('=').map_or(w, |(id, _)| id))
        .filter(|id| !id.is_empty())
        .map(String::from)
        .collect()
}

/// The hand rule files in `tree`, in [`HAND`]'s order. Each must be
/// there.
pub(super) fn hand<'a>(tree: &[(&'a str, &'a str)]) -> Result<Vec<(&'a str, &'a str)>> {
    (HAND.iter())
        .map(|&name| {
            (tree.iter().copied())
                .find(|(path, _)| *path == name)
                .with_context(|| format!("no logic/{name}"))
        })
        .collect()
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
    pub(super) fn from_tree(tree: &[(&str, &str)]) -> Result<Self> {
        let rooms: Vec<(&str, &str)> = (tree.iter().copied())
            .filter(|(path, _)| rooms::claims(path))
            .collect();
        Self::from_parts(&hand(tree)?, &rooms)
    }

    pub(crate) fn from_files(files: &[(&str, &str)]) -> Result<Self> {
        Self::from_parts(files, &[])
    }

    /// The book from rule files and room files. A live room file's check
    /// takes the place of a hand rule for it, which is kept for the audit.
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
            hand: BTreeMap::new(),
        };
        for &(name, text) in files {
            book.add(name, text)
                .with_context(|| format!("logic/{name}"))?;
        }
        (book.rooms, book.places) = rooms::load(room_files)?;
        book.kinds = kinds::load(room_files)?;
        book.take_room_checks();
        book.validate()?;
        Ok(book)
    }

    /// Each live room's check in place of the hand rule for it, which is
    /// kept for the audit. A check both of an area's age maps place takes
    /// each map's rule in that map's era.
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
        for (hash, entry) in entries {
            if let Some(hand) = self.checks.insert(hash, entry) {
                self.hand.entry(hash).or_insert(hand);
            }
        }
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

    fn add(&mut self, name: &str, text: &str) -> Result<()> {
        let lines = Lines::new(name, text);
        let need = |needs: &str, origin: &Origin| -> Result<Expr> {
            let mut expr = parse(needs).with_context(|| origin.to_string())?;
            vocab::words(&mut expr).with_context(|| origin.to_string())?;
            Ok(expr)
        };
        if name == ABILITIES {
            let table: BTreeMap<String, Spanned<String>> = toml::from_str(text)?;
            for (word, spanned) in table {
                let (needs, origin) = lines.take(spanned);
                self.abilities.insert(word.clone(), need(&needs, &origin)?);
                self.origins.abilities.insert(word, origin);
            }
            return Ok(());
        }
        let file: RuleFile = toml::from_str(text)?;
        for spanned in file.check {
            let (rule, origin) = lines.take(spanned);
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
            let entry = CheckEntry {
                name: rule.name,
                needs: need(&rule.needs, &origin)?,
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
            exit.from = node(&exit.from)?;
            exit.to = node(&exit.to)?;
            exit.expr = need(&exit.needs, &origin)?;
            exit.origin = origin;
            self.exits.push(exit);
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
            source.item = vocab::id(&source.item).with_context(|| origin.to_string())?;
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
    fn files_fail_loudly() {
        let abilities = (ABILITIES, "a = \"b\"\nb = \"a\"");
        assert!(Book::from_files(&[abilities]).is_err());
        let unknown = (ABILITIES, "a = \"item:hookshot or strength\"");
        assert!(Book::from_files(&[unknown]).is_err());
        let written = (ABILITIES, "a = \"Item_A\"");
        assert!(Book::from_files(&[written]).is_err());
        let twice = "[[check]]\nhash = 1\nname = \"x\"\nneeds = \"child\"\n";
        let ok = (ABILITIES, "");
        let err = Book::from_files(&[ok, ("A.toml", twice), ("B.toml", twice)]).err();
        let err = format!("{:#}", err.unwrap());
        assert!(err.contains("at A.toml:1 and B.toml:1"), "{err}");
        assert!(Book::from_files(&[ok, ("A.toml", "[[check]]\nhash = 1\n")]).is_err());
        assert!(Book::from_files(&[ok, ("A.toml", twice)]).is_ok());
        let inside = "[[inside]]\nplace = \"deku-tree\"\nneeds = \"child\"\n";
        assert!(Book::from_files(&[ok, ("A.toml", inside)]).is_ok());
        assert!(Book::from_files(&[ok, ("A.toml", inside), ("B.toml", inside)]).is_err());
    }

    #[test]
    fn an_unknown_word_names_itself_and_its_file() {
        let ok = (ABILITIES, "");
        let bad_item = (ABILITIES, "a = \"item:no-such\"");
        let bad_place = "[[exit]]\nfrom = \"nowhere\"\nto = \"deku-tree\"\nneeds = \"child\"\n";
        let bad_source = "[[source]]\nname = \"x\"\nplace = \"deku-tree\"\nera = \"child\"\nitem = \"beat:no-such\"\nneeds = \"always\"\n";
        let cases = [
            (vec![bad_item], "item:no-such", "logic/abilities.toml"),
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
