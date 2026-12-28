//! New game text in every language, built at generate time from the
//! player's dump: vanilla lines with one item's name swapped for another's.

use std::collections::HashMap;
use std::fmt::Display;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Msbt, Part, add_file, replace_file};
use ounce_romfs::{ModBuilder, Romfs, files_with_suffix};
use roead::sarc::Sarc;

use crate::copies::{POUCH_TEXT, TEXT_PARTS};
use crate::ice_traps::{Trick, Words};
use crate::known::{ItemName, pane};
use crate::names::AREAS;

/// Each language's text is one archive in `Mals`, stamped with its
/// build's version (`Product.110` in 1.1.1, `Product.100` in 1.0.0).
const ARCHIVES: (&str, &str) = ("Mals", ".sarc.zs");

mod count;
#[cfg(any(test, feature = "fixture"))]
pub mod fixture;
mod lines;

pub use count::Count;
pub use lines::Lines;
use lines::{language, name_labels};

/// The game's text color tag (group 0, kind 3), its param the color.
const COLOR_TAG: (u16, u16) = (0, 3);

/// A color the game's text shows, by its index in the color tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Orange = 0,
    Green = 3,
}

/// One line of a [`NewFile`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub text: String,
    /// The text's color, the game's default without one.
    pub color: Option<Color>,
}

impl Line {
    pub fn colored(self, color: Color) -> Self {
        Self {
            color: Some(color),
            ..self
        }
    }
}

impl From<(String, String)> for Line {
    fn from((label, text): (String, String)) -> Self {
        Self {
            label,
            text,
            color: None,
        }
    }
}

/// The message file of the menus' header and button guides.
pub const HEADER_TEXT: &str = "LayoutMsg/MenuOverlay_00";
/// What each button guide's label in it starts with.
pub const GUIDE: &str = "Guide_";

/// The line the hook finds a button guide's text pane by, for a message
/// file it writes guides from: its label, and the first guide's path.
pub fn guide_pane() -> (String, String) {
    let label = zootr_hook::ui::znx::GUIDE_PANE;
    let label = String::from_utf8_lossy(label.strip_suffix(b"\0").unwrap_or(label));
    let path = [pane::PA_GUIDE_00, pane::T_GUIDE_00].map(|n| n.get());
    (label.into_owned(), path.join("/"))
}

/// A message file of our own, started in every language as a copy of
/// one of the game's, with our lines set in it (the same in every
/// language).
pub struct NewFile {
    /// The new file, as `LayoutMsg/NAME`.
    pub file: String,
    /// The file it starts as.
    pub from: String,
    pub lines: Vec<Line>,
}

/// New lines for one message file, each a copy of the first of its
/// sources a language has. A label the language has already stays.
pub struct Copies<'a> {
    /// The message file, as `ActorMsg/PouchContent`.
    pub file: &'a str,
    pub new: Vec<CopyLine>,
}

impl Copies<'_> {
    /// Whether a line is made from the rest of the archive, which then has
    /// to hold every copy before this one.
    fn reads_archive(&self) -> bool {
        let reads = |l: &CopyLine| matches!(l.says, Says::Trick(_) | Says::Tagged(_));
        self.new.iter().any(reads)
    }
}

/// One new line: its label, its sources in order, and what it says.
pub struct CopyLine {
    pub label: String,
    pub sources: Vec<String>,
    pub says: Says,
}

/// What a copied line says.
pub enum Says {
    /// Its source, as it is.
    Source,
    /// Its source, naming a place.
    Named(Named),
    /// These words, in every language that has a source.
    Text(String),
    /// Words and GameData tags, each tag copied from a vanilla line that
    /// reads it. A language without one of the tags goes without the line.
    /// It replaces a label that already has a line: a line the game reads
    /// by a fixed label (a banner type's) can only be taken over.
    Tagged(&'static [Piece]),
    /// Its source, a disguised ice trap's name, as the trap says it in
    /// that language (`ice_traps::Trick`).
    Trick(Trick),
    /// Its source with each run of words `(old, new)` reworded, in
    /// English: another language reads its source, as it has no words of
    /// ours. Its tags (the voice, colors, pauses) stay. It replaces its
    /// label, which is its source.
    Reworded(&'static [(&'static str, &'static str)]),
    /// Its source as it is, replacing its label.
    Over,
    /// Its source with another number, replacing its label.
    Counted(Count),
}

/// A run of a [`Says::Tagged`] line.
#[derive(Clone, Copy)]
pub enum Piece {
    Words(&'static str),
    Tag(Tagged),
}

/// A GameData tag: one of `kind` reading `name`, as some line of `file`
/// (as `LayoutMsg/NAME`) holds it.
#[derive(Clone, Copy)]
pub struct Tagged {
    pub file: &'static str,
    pub name: &'static crate::known::FlagName,
    pub kind: u16,
}

/// Tags that read GameData are group 2.
const GAMEDATA: u16 = 2;

impl Copies<'static> {
    /// New lines for the file of the items' names and get lines.
    pub fn of_items(new: impl IntoIterator<Item = CopyLine>) -> Self {
        Self {
            file: POUCH_TEXT,
            new: new.into_iter().collect(),
        }
    }
}

impl CopyLine {
    /// What `item`'s get shows, a line for each of [`TEXT_PARTS`], each in
    /// the place of `like`'s.
    pub fn get_text(
        item: impl Display,
        like: impl Display,
        says: [Says; TEXT_PARTS.len()],
    ) -> impl Iterator<Item = Self> {
        (TEXT_PARTS.iter().zip(says)).map(move |(part, says)| Self {
            label: format!("{item}{part}"),
            sources: vec![format!("{like}{part}")],
            says,
        })
    }

    /// A line copied as it is.
    pub fn plain(label: String, sources: Vec<String>) -> Self {
        Self {
            label,
            sources,
            says: Says::Source,
        }
    }
}

/// A copy naming a place: English reads `english`, its `{}` the place's
/// English name, and `{the} ` or `{a} ` its article, which a possessive
/// name ("Ganondorf's Castle") goes without. Every other language reads the source line, with the
/// place's own name in brackets after it when `bracketed`. A language
/// without the place's name keeps the source line.
pub struct Named {
    /// The place's label in `LocationMsg/Location`.
    pub place: &'static str,
    pub english: &'static str,
    pub bracketed: bool,
}

/// Every language's archive, by romfs path.
pub fn archives(romfs: &Romfs) -> Result<Vec<String>> {
    let found = files_with_suffix(&romfs.root().join(ARCHIVES.0), ARCHIVES.1)?;
    let mut rels = found
        .iter()
        .map(|p| romfs.rel(p))
        .collect::<Result<Vec<_>>>()?;
    rels.sort();
    Ok(rels)
}

/// What runs over each language's archive once every other line is in.
pub struct Last<'a> {
    /// The items it names, whose labels it's handed.
    pub names: Vec<ItemName>,
    /// The archive (its bytes, then its path) with its lines in.
    pub write: Box<Pass<'a>>,
}

type Pass<'a> = dyn Fn(Vec<u8>, &str, &HashMap<ItemName, String>) -> Result<Vec<u8>> + 'a;

/// Write `files`, then `copies`, `lines` and `last` into every
/// language's archive. Copies that follow one another into one message
/// file read and write it once.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    files: &[NewFile],
    lines: &[Lines],
    copies: &[Copies],
    last: Option<Last>,
) -> Result<()> {
    let lines: Vec<&Lines> = lines.iter().filter(|l| !l.new.is_empty()).collect();
    let copies: Vec<&Copies> = copies.iter().filter(|c| !c.new.is_empty()).collect();
    if files.is_empty() && lines.is_empty() && copies.is_empty() && last.is_none() {
        return Ok(());
    }
    let items = lines.iter().flat_map(|l| l.items());
    let named = last.iter().flat_map(|l| l.names.iter().copied());
    let labels = name_labels(romfs, items.chain(named))?;
    for rel in archives(romfs)? {
        let mut data = romfs.read(&rel)?;
        for f in files {
            data = added(&data, &rel, f)?;
        }
        // Copies first: a line names its item from the item text, which
        // holds a key copy's name only once its copy is in.
        for run in copies.chunk_by(|a, b| a.file == b.file && !b.reads_archive()) {
            data = copied_all(&data, &rel, run)?;
        }
        for l in &lines {
            data = language(&data, &rel, l, &labels)?.0;
        }
        if let Some(last) = &last {
            data = (last.write)(data, &rel, &labels)?;
        }
        builder.write(&rel, &data)?;
    }
    Ok(())
}

/// The language of the archive at `rel`, as `USen`: its region, then the
/// language's two letters.
pub(crate) fn language_of(rel: &str) -> &str {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    file.split('.').next().unwrap_or(file)
}

/// Whether the archive at `rel` is one of the English ones.
pub fn is_english(rel: &str) -> bool {
    language_of(rel).ends_with("en")
}

/// The archive at `rel` with `file` added: a copy of its `from`, with
/// its lines.
pub(crate) fn added(data: &[u8], rel: &str, file: &NewFile) -> Result<Vec<u8>> {
    let sarc = Sarc::new(data).with_context(|| format!("reading {rel}"))?;
    let from = format!("{}.msbt", file.from);
    let base = sarc
        .get_data(&from)
        .with_context(|| format!("{rel} has no {from}"))?;
    let mut msbt = Msbt::parse(base)?;
    for line in &file.lines {
        let color = line.color.map(|c| {
            let (group, kind) = COLOR_TAG;
            msbt.tag_with(group, kind, &(c as u16).to_le_bytes())
        });
        let parts: Vec<_> = (color.into_iter())
            .chain([Part::Text(line.text.clone())])
            .collect();
        msbt.set(&line.label, &parts)?;
    }
    add_file(data, &format!("{}.msbt", file.file), &msbt.to_binary(), 1)
}

/// The archive at `rel` with `copies` added where it has a source.
pub fn copied(data: &[u8], rel: &str, copies: &Copies) -> Result<Vec<u8>> {
    copied_all(data, rel, &[copies])
}

/// [`copied`] for each of `copies`, all into one message file.
fn copied_all(data: &[u8], rel: &str, copies: &[&Copies]) -> Result<Vec<u8>> {
    let sarc = Sarc::new(data).with_context(|| format!("reading {rel}"))?;
    let path = format!("{}.msbt", copies[0].file);
    let file = sarc.get_data(&path);
    let mut msbt = Msbt::parse(file.with_context(|| format!("{rel} has no {path}"))?)?;
    let areas = sarc.get_data(AREAS);
    let places = Msbt::parse(areas.with_context(|| format!("{rel} has no {AREAS}"))?)?;
    // The language's words, read once its first trap's name needs them.
    let mut words = None;
    for line in copies.iter().flat_map(|c| &c.new) {
        let replaces = matches!(
            line.says,
            Says::Tagged(_) | Says::Reworded(_) | Says::Over | Says::Counted(_)
        );
        if !replaces && msbt.get(&line.label)?.is_some() {
            continue;
        }
        let mut text = None;
        for source in &line.sources {
            text = msbt.get(source)?;
            if text.is_some() {
                break;
            }
        }
        let Some(text) = text else {
            // Left there, the line these replace would keep its old words.
            let takes = matches!(line.says, Says::Over | Says::Counted(_));
            ensure!(
                !takes || msbt.get(&line.label)?.is_none(),
                "{rel} has {} and none of its sources",
                line.label
            );
            continue;
        };
        let text = match &line.says {
            Says::Source | Says::Over => text,
            Says::Counted(count) => count.apply(text, rel)?,
            Says::Trick(trick) => {
                let words = match &mut words {
                    Some(words) => words,
                    None => words.insert(Words::of(&sarc)?),
                };
                trick.rename(text, words, rel)
            }
            Says::Named(named) => naming(text, named, rel, &places)?,
            Says::Text(words) => vec![Part::Text(words.clone())],
            Says::Tagged(pieces) => match tagged(&sarc, pieces)? {
                Some(parts) => parts,
                None => continue,
            },
            Says::Reworded(runs) => match is_english(rel) {
                true => reworded(text, runs).with_context(|| format!("{rel} {path}"))?,
                false => continue,
            },
        };
        msbt.set(&line.label, &text)?;
    }
    replace_file(data, &path, &msbt.to_binary())
}

/// `line` with each of `runs`, `(old, new)`, in place of the one run of
/// words that is `old`.
fn reworded(mut line: Vec<Part>, runs: &[(&str, &str)]) -> Result<Vec<Part>> {
    for (old, new) in runs {
        let mut found = (line.iter_mut()).filter(|p| matches!(p, Part::Text(t) if t == old));
        let (Some(run), None) = (found.next(), found.next()) else {
            bail!("no one run of words is {old:?}");
        };
        *run = Part::Text((*new).into());
    }
    Ok(line)
}

/// `pieces` as one language's parts, its tags copied from that language's
/// lines, or `None` when a tag isn't found.
fn tagged(sarc: &Sarc, pieces: &[Piece]) -> Result<Option<Vec<Part>>> {
    let mut parts = Vec::with_capacity(pieces.len());
    for piece in pieces {
        parts.push(match piece {
            Piece::Words(w) => Part::Text((*w).to_owned()),
            Piece::Tag(t) => match find_tag(sarc, t)? {
                Some(tag) => tag,
                None => return Ok(None),
            },
        });
    }
    Ok(Some(parts))
}

/// The first tag in `tag`'s file that is it, as stored.
fn find_tag(sarc: &Sarc, tag: &Tagged) -> Result<Option<Part>> {
    let Some(data) = sarc.get_data(&format!("{}.msbt", tag.file)) else {
        return Ok(None);
    };
    let msbt = Msbt::parse(data)?;
    for label in msbt.labels()? {
        for part in msbt.get(label)?.unwrap_or_default() {
            if let Part::Tag(raw) = &part
                && reads(raw, tag)
            {
                return Ok(Some(part));
            }
        }
    }
    Ok(None)
}

/// Whether the stored tag `raw` is `tag`: its marker (two bytes in a wide
/// file, whose second is 0), group and kind, then the name in its
/// parameters, in either width.
pub(crate) fn reads(raw: &[u8], tag: &Tagged) -> bool {
    let at = if raw.get(1) == Some(&0) { 2 } else { 1 };
    let word = |i: usize| raw.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let name = tag.name.get();
    let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let holds = |n: &[u8]| raw.windows(n.len()).any(|w| w == n);
    word(at) == Some(GAMEDATA)
        && word(at + 2) == Some(tag.kind)
        && (holds(name.as_bytes()) || holds(&wide))
}

/// `line` naming `named`'s place, in the language of the archive at `rel`,
/// whose place names are `places`.
fn naming(line: Vec<Part>, named: &Named, rel: &str, places: &Msbt) -> Result<Vec<Part>> {
    let Some(place) = places.get(named.place)? else {
        return Ok(line);
    };
    let words: String = place
        .iter()
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.as_str()),
            Part::Tag(_) => None,
        })
        .collect();
    if words.trim().is_empty() {
        return Ok(line);
    }
    if is_english(rel) {
        let article = |a: &str| match words.contains("'s") {
            true => String::new(),
            false => format!("{a} "),
        };
        let english = (named.english)
            .replace("{the} ", &article("the"))
            .replace("{a} ", &article("a"))
            .replace("{}", &words);
        return Ok(vec![Part::Text(english)]);
    }
    if !named.bracketed {
        return Ok(line);
    }
    // Chinese and Japanese write full-width brackets, with no space.
    let wide = ["zh", "ja"].iter().any(|l| language_of(rel).ends_with(l));
    let (open, close) = if wide { ("（", "）") } else { (" (", ")") };
    let mut out = line;
    out.push(Part::Text(open.into()));
    out.extend(place);
    out.push(Part::Text(close.into()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use crate::known::{field, item};

    use super::*;
    use crate::game::dev_dump;

    /// A line that takes an old one's place, with nothing to take it from,
    /// would keep the old words: it's refused.
    #[test]
    fn an_archives_language_is_read_from_its_name() {
        let rel = "Mals/EUde.Product.110.sarc.zs";
        assert_eq!(language_of(rel), "EUde");
        assert!(!is_english(rel));
        assert!(is_english("Mals/USen.Product.110.sarc.zs"));
    }

    #[test]
    fn a_line_with_no_source_to_replace_it_is_refused() {
        let Some(romfs) = dev_dump() else { return };
        let rel = &archives(&romfs).unwrap()[0];
        let data = romfs.read(rel).unwrap();
        let label = format!("{}_{}", item::OBJ_HEART, field::GET_CAPTION);
        let count = Count {
            from: 3,
            to: 6,
            declined: &[],
        };
        for says in [Says::Over, Says::Counted(count)] {
            let line = CopyLine {
                label: label.clone(),
                sources: vec!["Fake_Source".into()],
                says,
            };
            let written = copied(&data, rel, &Copies::of_items([line]));
            let error = format!("{:#}", written.unwrap_err());
            assert!(error.contains(&label), "{error}");
        }
    }

    #[test]
    fn a_copy_takes_the_first_source_there_and_keeps_a_line_already_there() {
        let Some(romfs) = dev_dump() else { return };
        let rels = archives(&romfs).unwrap();
        let rel = rels.iter().find(|r| r.contains("USen")).unwrap();
        let data = romfs.read(rel).unwrap();
        let sources =
            |stem: &str, kinds: &[&str]| kinds.iter().map(|k| format!("{stem}_{k}")).collect();
        let copies = Copies {
            file: &format!("{}/PouchContent", field::ACTOR_MSG),
            new: vec![
                CopyLine::plain(
                    format!("{}_ShopCaption", item::MELODY_FIRE_BOLERO),
                    sources(item::MELODY_FIRE_BOLERO, &["Caption", field::GET_CAPTION]),
                ),
                CopyLine::plain(
                    field::OBJ_HEART_SHOP_CAPTION.to_string(),
                    sources(item::OBJ_HEART, &[field::GET_CAPTION]),
                ),
            ],
        };
        let written = copied(&data, rel, &copies).unwrap();
        let read = |d: &[u8]| {
            let sarc = Sarc::new(d).unwrap();
            Msbt::parse(
                sarc.get_data(&format!("{}/PouchContent.msbt", field::ACTOR_MSG))
                    .unwrap(),
            )
            .unwrap()
        };
        let (old, new) = (read(&data), read(&written));
        let line = |m: &Msbt, label: &str| m.get(label).unwrap().unwrap();
        // A song has no menu caption: the next source stands in.
        assert_eq!(
            line(&new, &format!("{}_ShopCaption", item::MELODY_FIRE_BOLERO)),
            line(&old, &format!("{}_GetCaption", item::MELODY_FIRE_BOLERO))
        );
        assert_eq!(
            line(&new, field::OBJ_HEART_SHOP_CAPTION),
            line(&old, field::OBJ_HEART_SHOP_CAPTION)
        );
    }
}
