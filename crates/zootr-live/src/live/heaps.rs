//! The game's memory heaps: each one's size and how much of it is used.
//! A heap that runs out answers null, which most of the game never checks,
//! so a crash near null often starts here.

use anyhow::{Result, ensure};

use super::{Main, Memory};

/// Where the actor system keeps the heap every actor's own heap is cut from:
/// the way into the tree.
const ACTOR_HEAP: u64 = 0x28;
/// A heap's name, size and parent, the list its children hang on, and where
/// a child keeps its link in that list.
const NAME: usize = 0x20;
const SIZE: usize = 0x30;
const PARENT: usize = 0x38;
const CHILDREN: usize = 0x68;
const LINK: u64 = 0x10;
/// How much of a heap the walk reads.
const HEAD: usize = 0xe0;
const NAME_LEN: usize = 48;
/// Where the three kinds keep what the room is counted from. A frame heap's
/// free span is between two pointers; a list heap's free blocks hang on a
/// list, each block's size after its link; a general heap (the game's big
/// ones) counts its free bytes itself.
const INNER: usize = 0xb0;
const INNER_END: usize = 0xb8;
const GENERAL_FREE: u64 = 0x1ee8;
const BLOCK_SIZE: u64 = 0x18;
/// More children or free blocks than any list holds: a torn read.
const MOST: usize = 100_000;

/// The kinds of heap this knows how to count.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Frame,
    Listed,
    General,
}

impl Kind {
    /// The kind whose vtable is at `vtable` in `main`.
    fn of(main: Main, vtable: u64) -> Option<Self> {
        let v = &main.build.vtables;
        let kinds = [
            (v.heap_frame, Self::Frame),
            (v.heap_list, Self::Listed),
            (v.heap_unit, Self::Listed),
            (v.heap_general, Self::General),
        ];
        (kinds.into_iter()).find_map(|(at, kind)| (u64::from(at) == vtable).then_some(kind))
    }
}

/// One heap.
pub struct Heap {
    pub at: u64,
    pub depth: usize,
    pub name: String,
    pub size: u64,
    /// Bytes in use. None for a kind this doesn't know how to count.
    pub used: Option<u64>,
    /// Its vtable's place in `main`: its kind.
    pub kind: u64,
}

fn quad(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// Every heap from the root down, each parent before its children.
pub fn heaps(mem: &impl Memory, main: Main) -> Result<Vec<Heap>> {
    let system = mem.u64(mem.u64(main.at(main.build.got.actors))?)?;
    let mut root = mem.u64(system + ACTOR_HEAP)?;
    // The top heap's own parent is the heap manager, which isn't a heap.
    loop {
        let up = mem.u64(root + PARENT as u64)?;
        if up == 0 || Kind::of(main, mem.u64(up)?.wrapping_sub(main.base)).is_none() {
            break;
        }
        root = up;
    }
    let mut out = Vec::new();
    let mut todo = vec![(root, 0, mem.read(root, HEAD)?)];
    while let Some((at, depth, head)) = todo.pop() {
        let vtable = quad(&head, 0).wrapping_sub(main.base);
        let kind = Kind::of(main, vtable);
        let size = quad(&head, SIZE);
        // A small heap of another kind has no children, nor a place for them.
        if kind.is_some() {
            for (at, child) in children(mem, at, &head)? {
                todo.push((at, depth + 1, child));
            }
        }
        let used = match kind {
            Some(kind) => Some(used(mem, at, &head, kind, size)?),
            None => None,
        };
        let name = kind.map_or(0, |_| quad(&head, NAME));
        out.push((
            name,
            Heap {
                at,
                depth,
                name: String::new(),
                size,
                used,
                kind: vtable,
            },
        ));
    }
    // Some heaps have no name, and one of another kind keeps something else
    // there.
    let names: Vec<_> = out.iter().map(|(name, _)| *name).collect();
    let named: Vec<_> = names.iter().filter(|&&n| n != 0).collect();
    let named = mem.read_many(&named.iter().map(|&&n| (n, NAME_LEN)).collect::<Vec<_>>())?;
    let mut named = named.into_iter();
    Ok(out
        .into_iter()
        .map(|(name, heap)| {
            let text = (name != 0).then(|| named.next()).flatten();
            let text = text.unwrap_or_default();
            let text = text.split(|&c| c == 0).next().unwrap_or_default();
            Heap {
                name: String::from_utf8_lossy(text).into_owned(),
                ..heap
            }
        })
        .collect())
}

/// Each child of the heap at `at`, with its head. Walked from both ends of
/// their list at once: over a bridge a read costs a frame, and the actors'
/// heap has over a thousand.
fn children(mem: &impl Memory, at: u64, head: &[u8]) -> Result<Vec<(u64, Vec<u8>)>> {
    let end = at + CHILDREN as u64;
    let (mut front, mut back) = (quad(head, CHILDREN), quad(head, CHILDREN + 8));
    let mut out = Vec::new();
    while front != end && front != 0 {
        ensure!(out.len() < MOST, "a heap's children never end");
        let mut ends = vec![front - LINK];
        if back != front {
            ends.push(back - LINK);
        }
        let heads = mem.read_many(&ends.iter().map(|&at| (at, HEAD)).collect::<Vec<_>>())?;
        let next = quad(&heads[0], LINK as usize);
        let before = heads.get(1).map(|h| quad(h, LINK as usize + 8));
        let met = before.is_none() || next == back;
        out.extend(ends.into_iter().zip(heads));
        if met {
            break;
        }
        (front, back) = (next, before.unwrap_or(end));
    }
    Ok(out)
}

/// What a heap has in use, by its kind.
fn used(mem: &impl Memory, at: u64, head: &[u8], kind: Kind, size: u64) -> Result<u64> {
    let free = match kind {
        Kind::General => mem.u64(quad(head, INNER) + GENERAL_FREE)?,
        Kind::Frame => quad(head, INNER_END).saturating_sub(quad(head, INNER)),
        Kind::Listed => {
            let end = at + INNER as u64;
            // The link's place in its block.
            let link_at = i32::from_le_bytes(head[0xc4..0xc8].try_into().unwrap());
            let (mut free, mut link) = (0, quad(head, INNER));
            let mut blocks = 0;
            while link != end && link != 0 {
                ensure!(blocks < MOST, "a heap's free list never ends");
                free += mem.u64(link.wrapping_sub(link_at as u64) + BLOCK_SIZE)?;
                link = mem.u64(link)?;
                blocks += 1;
            }
            free
        }
    };
    Ok(size.saturating_sub(free))
}

/// Heaps of one name under one parent, as one line.
pub struct Row {
    pub name: String,
    depth: usize,
    count: usize,
    size: u64,
    used: Option<u64>,
    least: Option<u64>,
    kind: u64,
}

/// `heaps` with the ones of a name under one parent summed. A heap with
/// children of its own keeps a line of its own.
pub fn rows(heaps: Vec<Heap>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for (n, h) in heaps.iter().enumerate() {
        let room = h.used.map(|u| h.size.saturating_sub(u));
        let leaf = heaps.get(n + 1).is_none_or(|next| next.depth <= h.depth);
        let same = (rows.iter_mut().rev())
            .take_while(|r| r.depth >= h.depth)
            .find(|r| leaf && r.depth == h.depth && r.name == h.name && r.kind == h.kind);
        if let Some(r) = same {
            r.count += 1;
            r.size += h.size;
            r.used = r.used.zip(h.used).map(|(a, b)| a + b);
            r.least = r.least.zip(room).map(|(a, b)| a.min(b));
        } else {
            rows.push(Row {
                name: h.name.clone(),
                depth: h.depth,
                count: 1,
                size: h.size,
                used: h.used,
                least: room,
                kind: h.kind,
            });
        }
    }
    rows
}

impl std::fmt::Display for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let kb = |n: Option<u64>| n.map_or("?".into(), |n| format!("{:.1}", n as f64 / 1024.0));
        let free = self.used.map(|u| self.size.saturating_sub(u));
        write!(
            f,
            "{:>9} {:>9} {:>9}  ",
            kb(Some(self.size)),
            kb(self.used),
            kb(free)
        )?;
        write!(f, "{:indent$}{}", "", self.name, indent = self.depth * 2)?;
        if self.count > 1 {
            write!(
                f,
                " x{}, the fullest has {} left",
                self.count,
                kb(self.least)
            )?;
        }
        if self.used.is_none() {
            write!(f, " (kind main+{:#x})", self.kind)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heap(depth: usize, name: &str, size: u64, used: u64) -> Heap {
        Heap {
            at: 0,
            depth,
            name: name.into(),
            size,
            used: Some(used),
            kind: 1,
        }
    }

    /// Memory at address 0.
    struct Bytes(Vec<u8>);

    impl Memory for Bytes {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            Ok(self.0[at as usize..][..len].to_vec())
        }

        fn write(&self, _: u64, _: &[u8]) -> Result<()> {
            unreachable!("only reads")
        }
    }

    #[test]
    fn every_child_is_found_once() {
        for count in 0..6u64 {
            // The parent at 0x1000, each child after it.
            let place = |n: u64| 0x1000 + n * 0x100;
            let link = |n: u64| {
                if n == 0 || n > count {
                    0x1000 + CHILDREN as u64
                } else {
                    place(n) + LINK
                }
            };
            let mut bytes = vec![0; 0x2000];
            let mut put =
                |at: u64, v: u64| bytes[at as usize..][..8].copy_from_slice(&v.to_le_bytes());
            for n in 0..=count {
                put(link(n), link(n + 1));
                put(link(n) + 8, if n == 0 { link(count) } else { link(n - 1) });
            }
            let mem = Bytes(bytes);
            let head = mem.read(0x1000, HEAD).unwrap();
            let mut found: Vec<_> = children(&mem, 0x1000, &head)
                .unwrap()
                .iter()
                .map(|c| c.0)
                .collect();
            found.sort();
            assert_eq!(found, (1..=count).map(place).collect::<Vec<_>>());
        }
    }

    #[test]
    fn heaps_of_a_name_share_a_line_with_the_fullest_ones_room() {
        let rows = rows(vec![
            heap(0, "Root", 9000, 100),
            heap(1, "Pot", 1024, 512),
            heap(1, "Tree", 2048, 1024),
            heap(1, "Pot", 1024, 1000),
        ]);
        let lines: Vec<_> = rows.iter().map(|r| r.to_string()).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(
            lines[1],
            "      2.0       1.5       0.5    Pot x2, the fullest has 0.0 left"
        );
    }

    #[test]
    fn a_heap_with_children_keeps_its_own_line() {
        let rows = rows(vec![
            heap(0, "Root", 9000, 100),
            heap(1, "Pool", 1024, 0),
            heap(1, "Pool", 1024, 0),
            heap(2, "Part", 10, 0),
        ]);
        assert_eq!(rows.len(), 4);
    }
}
