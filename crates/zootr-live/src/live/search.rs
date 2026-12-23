//! A search of the running game's memory for bytes, a chunk at a time.

use anyhow::{Context, Result};

use super::{Memory, is_final};

/// How far a search reads at once, so a big region never stalls the game.
const CHUNK: usize = 1 << 20;

/// The protection bits [`super::Game::regions`] gives.
pub const READ: i32 = 1;
pub const WRITE: i32 = 2;

/// A mapped region: its start, its size and its protection.
pub type Region = (u64, usize, i32);

/// What to look for, and where.
pub struct Search {
    pub needle: Vec<u8>,
    /// Only where the game can write.
    pub writable: bool,
    pub from: u64,
    /// The first address past the search.
    pub to: u64,
    /// Stop after this many.
    pub limit: usize,
}

/// Where the needle is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub at: u64,
    pub region: Region,
}

impl Search {
    /// The regions to look in. A bridge can't list any (`listed` is its
    /// refusal): the range given is taken as one readable region, and the
    /// chunks of it that don't read are skipped.
    pub fn regions(&self, listed: Result<Vec<Region>>) -> Result<Vec<Region>> {
        match listed {
            Ok(regions) => Ok(regions),
            Err(_) if self.to != u64::MAX => {
                Ok(vec![(self.from, span(self.from, self.to)?, READ | WRITE)])
            }
            Err(e) => Err(e.context("give --from and --to to scan without regions")),
        }
    }

    /// Looks through `regions`, handing each hit to `hit` as it's found.
    /// How many there were. Fails when none of it could be read.
    pub fn run(
        &self,
        mem: &impl Memory,
        regions: &[Region],
        mut hit: impl FnMut(Hit),
    ) -> Result<usize> {
        let wanted = if self.writable { READ | WRITE } else { READ };
        let (mut hits, mut read, mut failed) = (0, false, None);
        for &region in regions {
            let (start, size, prot) = region;
            if prot & wanted != wanted {
                continue;
            }
            let end = (start + size as u64).min(self.to);
            let mut at = start.max(self.from);
            while at < end && hits < self.limit {
                let len = CHUNK.min((end - at) as usize);
                // Overlap chunks so a match across a seam is still seen.
                let len = (len + self.needle.len() - 1).min((end - at) as usize);
                match mem.read(at, len) {
                    Ok(data) => {
                        read = true;
                        let found = memchr::memmem::find_iter(&data, &self.needle);
                        for i in found.take(self.limit - hits) {
                            let at = at + i as u64;
                            hit(Hit { at, region });
                            hits += 1;
                        }
                    }
                    Err(e) if is_final(&e) => return Err(e),
                    Err(e) => failed = Some(e),
                }
                at += CHUNK as u64;
            }
        }
        match failed {
            Some(e) if !read => Err(e.context("none of it could be read")),
            _ => Ok(hits),
        }
    }
}

/// The bytes from `from` up to `to`, refused when `to` comes first.
fn span(from: u64, to: u64) -> Result<usize> {
    let size = (to.checked_sub(from))
        .with_context(|| format!("--to {to:#x} is below --from {from:#x}"))?;
    Ok(usize::try_from(size)?)
}

#[cfg(test)]
mod tests {
    use anyhow::anyhow;

    use super::super::tests::Fake;
    use super::*;

    const BASE: u64 = 0x1000;

    fn search(limit: usize) -> Search {
        Search {
            needle: b"rupee".to_vec(),
            writable: false,
            from: 0,
            to: u64::MAX,
            limit,
        }
    }

    /// Where `search` finds its needle in `mem`, from [`BASE`].
    fn found(search: &Search, mem: &Fake, prot: i32) -> Vec<u64> {
        let mut at = Vec::new();
        let size = 2 * CHUNK;
        let hits = (search.run(mem, &[(BASE, size, prot)], |h| at.push(h.at - BASE))).unwrap();
        assert_eq!(hits, at.len());
        at
    }

    #[test]
    fn a_match_across_two_chunks_is_found_once() {
        let mem = Fake::new(vec![(BASE, vec![0; 2 * CHUNK])]);
        let seam = CHUNK as u64 - 2;
        for at in [0x10, seam, CHUNK as u64 + 0x10] {
            mem.write(BASE + at, b"rupee").unwrap();
        }
        let all = [0x10, seam, CHUNK as u64 + 0x10];
        assert_eq!(found(&search(9), &mem, READ), all);
        assert_eq!(
            found(&search(2), &mem, READ),
            all[..2],
            "no more than asked"
        );
        let writable = Search {
            writable: true,
            ..search(9)
        };
        assert!(found(&writable, &mem, READ).is_empty());
        assert_eq!(found(&writable, &mem, READ | WRITE), all);
    }

    #[test]
    fn a_search_that_reads_nothing_fails_and_one_that_reads_some_goes_on() {
        let gone = Fake::new(vec![]);
        let regions = [(BASE, 64, READ), (BASE + 0x1000, 64, READ)];
        assert!(search(9).run(&gone, &regions, |_| {}).is_err());
        let half = Fake::new(vec![(BASE + 0x1000, vec![0; 64])]);
        assert_eq!(search(9).run(&half, &regions, |_| {}).unwrap(), 0);
    }

    #[test]
    fn a_game_that_lists_no_regions_is_searched_in_the_range_given() {
        let refused = || Err(anyhow!("no regions"));
        assert!(search(9).regions(refused()).is_err(), "no end to stop at");
        let ranged = |from, to| Search {
            from,
            to,
            ..search(9)
        };
        let one = ranged(0x10, 0x30).regions(refused()).unwrap();
        assert_eq!(one, [(0x10, 0x20, READ | WRITE)]);
        assert!(ranged(0x30, 0x10).regions(refused()).is_err());
    }
}
