//! `zootr logic show`: a place in words, as Markdown (hand-owned places
//! spec, A6). Each room or area with its zones, its links out, its
//! switches, its exits and its checks, then the entries of the place's
//! own files, then the counts.

mod own;

use std::collections::HashMap;
use std::fmt::Write;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use zootr_game::checks::ItemCheck;
use zootr_ids::settings::NewGame;
use zootr_logic::logic::added;
use zootr_logic::rules::rooms::{Key, MAIN, Room};
use zootr_logic::rules::switches::Switches;
use zootr_logic::rules::{Book, Ctx};
use zootr_seed::bare::{self, every_check};

/// What `show` counts.
#[derive(Default)]
struct Count {
    rooms: usize,
    zones: usize,
    links: usize,
    switches: usize,
    exits: usize,
    checks: usize,
    /// The place's own, which no room draws.
    own: usize,
    kinds: usize,
    unreviewed: usize,
}

/// The place `folder` in Markdown, or its rooms numbered `room` alone.
/// `tree` is the data `book` was read from.
pub fn show(
    romfs: &Romfs,
    tree: &[(&str, &str)],
    book: &Book,
    folder: &str,
    room: Option<u32>,
) -> Result<String> {
    let place = (book.places.iter())
        .find(|p| p.folder == folder)
        .with_context(|| format!("no place {folder}"))?;
    let items: HashMap<u64, ItemCheck> = (every_check(romfs)?.into_iter())
        .map(|c| (c.hash, c))
        .collect();
    let ctx = Ctx::unrolled(&NewGame::from_settings(&bare::settings())?);
    let said = Said {
        tree,
        book,
        ctx: &ctx,
        items: &items,
        switches: Switches::of(book, Some(place)),
    };
    let mut out = format!("# {}\n", place.name);
    let mut count = Count::default();
    for r in (book.rooms.iter())
        .filter(|r| place.holds(&r.node) && room.is_none_or(|n| r.file.room == n))
    {
        said.room(&mut out, &mut count, r, &place.path())?;
    }
    if room.is_none() {
        said.own(&mut out, &mut count, place)?;
    }
    let c = &count;
    writeln!(
        out,
        "\n## Counts\n\n| Rooms | Zones | Links | Switches | Exits | Checks | Own checks | Kind's need | Unreviewed |\n\
         |---|---|---|---|---|---|---|---|---|\n\
         | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
        c.rooms, c.zones, c.links, c.switches, c.exits, c.checks, c.own, c.kinds, c.unreviewed
    )?;
    Ok(out)
}

/// What a room's entries are read with.
struct Said<'a> {
    tree: &'a [(&'a str, &'a str)],
    book: &'a Book,
    ctx: &'a Ctx,
    items: &'a HashMap<u64, ItemCheck>,
    switches: Switches,
}

impl Said<'_> {
    /// One room's section.
    fn room(&self, out: &mut String, count: &mut Count, r: &Room, root: &str) -> Result<()> {
        let f = &r.file;
        let leaf = r.leaf.strip_prefix(root).unwrap_or(&r.leaf);
        let leaf = leaf.trim_start_matches('/');
        writeln!(out, "\n## {} (room {}, `{leaf}`)\n", f.name, f.room)?;
        count.rooms += 1;
        let names = f.part_names();
        let zone = |k: Key| match names.get(&k) {
            Some(n) => format!("{k}: {n}"),
            None if k == MAIN => format!("{k}: the room itself"),
            None => k.to_string(),
        };
        let mark = |guess: bool, count: &mut Count| {
            count.unreviewed += usize::from(guess);
            if guess { "unreviewed" } else { "" }
        };

        let zones: Vec<String> = std::iter::once(MAIN)
            .chain(f.part.iter().map(|p| p.key))
            .map(&zone)
            .collect();
        count.zones += zones.len();
        writeln!(out, "Zones: {}", zones.join(", "))?;

        if !f.link.is_empty() {
            writeln!(
                out,
                "\n| Links from | To | Way | Needs | |\n|---|---|---|---|---|"
            )?;
        }
        for l in &f.link {
            count.links += 1;
            let to = match (l.to == f.room, l.to_part) {
                (true, k) => k.to_string(),
                (false, MAIN) => format!("room {}", l.to),
                (false, k) => format!("room {}{k}", l.to),
            };
            let mut notes = vec![];
            if l.off {
                notes.push("off");
            }
            notes.push(mark(l.guess, count));
            writeln!(
                out,
                "| {} | {to} | {} | {} | {} |",
                l.from,
                l.via.word(),
                self.switches.show(&l.needs),
                tidy(&notes)
            )?;
        }

        if !f.flag.is_empty() {
            writeln!(out, "\n| Switch | Zone | Needs | |\n|---|---|---|---|")?;
        }
        for fl in &f.flag {
            count.switches += 1;
            let word = self.switches.show(&format!("flag:#{:08x}", fl.hash));
            let at = zone(fl.part.unwrap_or(MAIN));
            let note = mark(fl.guess, count);
            let needs = self.switches.show(&fl.needs);
            writeln!(out, "| `{word}` | {at} | {needs} | {note} |")?;
        }

        let exits =
            (f.exit.iter().map(|s| ("exit", s))).chain(f.arrival.iter().map(|s| ("arrival", s)));
        let mut first = true;
        for (what, s) in exits {
            if std::mem::take(&mut first) {
                writeln!(out, "\n| Exit | Zone | |\n|---|---|---|")?;
            }
            count.exits += 1;
            writeln!(
                out,
                "| {} | {} | {what} |",
                s.name,
                zone(s.part.unwrap_or(MAIN))
            )?;
        }

        if !f.check.is_empty() {
            writeln!(out, "\n| Check | Zone | Needs | |\n|---|---|---|---|")?;
        }
        for c in &f.check {
            count.checks += 1;
            count.kinds += usize::from(c.needs.is_empty());
            let needs = self.needs(c.hash, &c.needs)?;
            let at = zone(c.part.unwrap_or(MAIN));
            let note = mark(c.guess, count);
            let name = self.name(c.hash, &c.name);
            writeln!(out, "| {name} | {at} | {needs} | {note} |")?;
        }
        Ok(())
    }

    /// What the check `hash` needs: its own rule `needs`, empty for none,
    /// and its kind's.
    fn needs(&self, hash: u64, needs: &str) -> Result<String> {
        let kind = match self.items.get(&hash) {
            Some(item) => added::kind(self.book, self.ctx, item, self.book.check(hash))?,
            None => None,
        };
        let kind = kind.and_then(|a| a.word);
        Ok(match (needs.is_empty(), kind) {
            (true, None) => "nothing (kind's)".to_owned(),
            (true, Some(k)) => format!("{k} (kind's)"),
            (false, None) => self.switches.show(needs),
            (false, Some(k)) => format!("{}, and {k} (kind's)", self.switches.show(needs)),
        })
    }

    /// The check `hash` as its file names it, `name`. One left unnamed
    /// reads by its book name, else its hash.
    fn name(&self, hash: u64, name: &str) -> String {
        [name, self.book.check(hash).map_or("", |e| &e.name)]
            .into_iter()
            .find(|n| !n.is_empty())
            .map_or_else(|| format!("`#{hash:x}`"), str::to_owned)
    }
}

/// `notes` that say something, joined.
fn tidy(notes: &[&str]) -> String {
    (notes.iter())
        .filter(|n| !n.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use oot_api::{Area, Check};
    use zootr_logic::rules::data::tree;
    use zootr_logic::rules::{rooms::place_folder, tricks};

    use super::*;

    /// A rule shows as its file writes it, a place it says for one of the
    /// items' words too.
    #[test]
    fn a_rule_shows_as_written() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let place = Area::HyruleField.word();
        let page = show(&romfs, tree(), book, place, None).unwrap();
        let rooms = book
            .rooms
            .iter()
            .filter(|r| place_folder(&r.leaf) == Some(place));
        let written: Vec<&str> = rooms
            .flat_map(|r| r.file.check.iter().map(|c| c.needs.as_str()))
            .filter(|needs| tricks::unscoped(needs) != *needs)
            .collect();
        assert!(!written.is_empty());
        assert!(written.iter().all(|needs| page.contains(needs)));
    }

    /// A place's page ends with the entries no room holds, each with its
    /// need, and counts its own checks. One room's page leaves them out.
    #[test]
    fn a_places_page_lists_its_own_entries() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let page = |room| show(&romfs, tree(), book, Area::IceCavern.word(), room).unwrap();
        let whole = page(None);
        let (_, own) = whole.split_once("\n## The place's own entries\n").unwrap();
        let sheik = Check::IceCavernSheikInIceCavern.name();
        for row in [
            format!("| {sheik} | ice-cavern, adult |"),
            "| Serenade of Water | ice-cavern, adult |".to_owned(),
            "| ice-cavern | adult |".to_owned(),
            "| Block Puzzle | silver:ice-cavern-block-puzzle |".to_owned(),
        ] {
            assert!(own.contains(&row), "no {row} in {own}");
        }
        // The check's need is printed, whatever the place's rules ask.
        let row = own.lines().find(|l| l.contains(&*sheik)).unwrap();
        assert!(!row.split('|').nth(3).unwrap().trim().is_empty(), "{row}");
        assert!(!own.contains(Check::IceCavernCompassChest.name()));
        assert!(own.contains("| Checks | Own checks |"));
        assert!(!page(Some(6)).contains("own entries"));
    }
}
