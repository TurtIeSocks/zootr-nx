//! The game's memory heaps: each one's size and how much of it is used.
//! A heap that runs out answers null, which most of the game never checks,
//! so a crash near null often starts here.

use anyhow::{Result, ensure};

use zootr_hook::layout::actor::Text;
use zootr_hook::layout::heap::{
    self, ActorSystem, FrameHeap, FreeBlock, GeneralHeap, GeneralInner, Link, ListHeap,
};
use zootr_hook::layout::{At, Field, Plain};

use super::{Main, Memory, cstr};

/// The bytes of a running game's heap.
type InGame = heap::Heap;
/// How much of a heap the walk reads: through the last field any kind of
/// heap has, a listed one's.
const HEAD: usize = ListHeap::LINK_AT.end();
const NAME_LEN: usize = 48;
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

/// Every heap from the root down, each parent before its children.
pub fn heaps(mem: &impl Memory, main: Main) -> Result<Vec<Heap>> {
    let system = At::from(mem.u64(mem.u64(main.at(main.build.got.actors.at()))?)?);
    let kind_of = |vtable: usize| (vtable as u64).wrapping_sub(main.base);
    // The way into the tree.
    let mut root = mem.get(system, ActorSystem::HEAP)?;
    // The top heap's own parent is the heap manager, which isn't a heap.
    for above in 0.. {
        ensure!(above < MOST, "a heap's parents never end");
        let up = mem.get(root, InGame::PARENT)?;
        if up.is_null() || Kind::of(main, kind_of(mem.get(up, InGame::VTABLE)?)).is_none() {
            break;
        }
        root = up;
    }
    let mut out = Vec::new();
    let mut todo = vec![(root, 0, mem.read(root.addr(), HEAD)?)];
    while let Some((at, depth, head)) = todo.pop() {
        let vtable = kind_of(InGame::VTABLE.read(&head));
        let kind = Kind::of(main, vtable);
        let size = InGame::BYTES.read(&head);
        ensure!(out.len() < MOST, "the heaps under one never end");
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
        let name = kind.map_or(At::<Text>::new(0), |_| InGame::NAME.read(&head));
        out.push((
            name,
            Heap {
                at: at.addr(),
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
    let named: Vec<_> = names.iter().filter(|n| !n.is_null()).collect();
    let named = mem.read_many(
        &named
            .iter()
            .map(|n| (n.addr(), NAME_LEN))
            .collect::<Vec<_>>(),
    )?;
    let mut named = named.into_iter();
    Ok(out
        .into_iter()
        .map(|(name, heap)| {
            let text = (!name.is_null()).then(|| named.next()).flatten();
            let text = text.unwrap_or_default();
            Heap {
                name: cstr(&text).into_owned(),
                ..heap
            }
        })
        .collect())
}

/// Each child of the heap at `at`, with its head. Walked from both ends of
/// their list at once: over a bridge a read costs a frame, and the actors'
/// heap has over a thousand.
fn children(mem: &impl Memory, at: At<InGame>, head: &[u8]) -> Result<Vec<(At<InGame>, Vec<u8>)>> {
    let end = at.within(InGame::CHILDREN);
    let link = |held: Field<_, Link>, head: &[u8]| {
        let ends = (held.then(Link::NEXT), held.then(Link::PREVIOUS));
        (ends.0.read(head), ends.1.read(head))
    };
    let (mut front, mut back) = link(InGame::CHILDREN, head);
    let mut out = Vec::new();
    while front != end && !front.is_null() {
        ensure!(out.len() < MOST, "a heap's children never end");
        let mut ends = vec![front.outer(InGame::LINK)];
        if back != front {
            ensure!(!back.is_null(), "a heap's children have no last one");
            ends.push(back.outer(InGame::LINK));
        }
        let heads = mem.read_many(&ends.iter().map(|at| (at.addr(), HEAD)).collect::<Vec<_>>())?;
        let (next, _) = link(InGame::LINK, &heads[0]);
        let before = heads.get(1).map(|h| link(InGame::LINK, h).1);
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
fn used(mem: &impl Memory, at: At<InGame>, head: &[u8], kind: Kind, size: u64) -> Result<u64> {
    let free = match kind {
        Kind::General => mem.get(GeneralHeap::INNER.read(head), GeneralInner::FREE)?,
        Kind::Frame => (FrameHeap::FREE_END.read(head)).saturating_sub(FrameHeap::FREE.read(head)),
        Kind::Listed => {
            let list = At::<ListHeap>::from(at.addr());
            let end = list.within(ListHeap::FREE);
            let link_at = ListHeap::LINK_AT.read(head) as u64;
            let first = ListHeap::FREE.then(Link::NEXT);
            let (mut free, mut link) = (0, first.read(head));
            let mut blocks = 0;
            while link != end && !link.is_null() {
                ensure!(blocks < MOST, "a heap's free list never ends");
                let block = At::from(link.addr().wrapping_sub(link_at));
                let ranges = [FreeBlock::BYTES.span(block), Link::NEXT.span(link)];
                let got = mem.read_many(&ranges)?;
                free += u64::from_bytes(&got[0]);
                link = At::from_bytes(&got[1]);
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
                    At::from(0x1000).within(InGame::CHILDREN).addr()
                } else {
                    At::from(place(n)).within(InGame::LINK).addr()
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
            let mut found: Vec<_> = children(&mem, At::from(0x1000), &head)
                .unwrap()
                .iter()
                .map(|c| c.0.addr())
                .collect();
            found.sort();
            assert_eq!(found, (1..=count).map(place).collect::<Vec<_>>());
        }
    }

    /// [`Bytes`] that gives up after a long walk, so one without an end
    /// fails the test.
    struct Tiring(Bytes, std::cell::Cell<usize>);

    impl Memory for Tiring {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            self.1.set(self.1.get() + 1);
            ensure!(self.1.get() < 8 * MOST, "the test gave up");
            self.0.read(at, len)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.0.write(at, data)
        }
    }

    #[test]
    fn a_heap_that_is_its_own_parent_ends_the_walk() {
        let main = Main::new(0x1000, zootr_game::game::Release::V111);
        let slot = main.at(main.build.got.actors.at()) as usize;
        let (system, root) = (0x100usize, 0x2000usize);
        let mut bytes = vec![0; slot + 0x1000];
        let mem = |at: usize, v: u64, bytes: &mut Vec<u8>| {
            bytes[at..at + 8].copy_from_slice(&v.to_le_bytes());
        };
        mem(slot, 0x80, &mut bytes);
        mem(0x80, system as u64, &mut bytes);
        let heap = ActorSystem::HEAP.span(At::from(system as u64)).0;
        mem(heap as usize, root as u64, &mut bytes);
        let parent = InGame::PARENT.span(At::from(root as u64)).0;
        mem(parent as usize, root as u64, &mut bytes);
        let vtable = InGame::VTABLE.span(At::from(root as u64)).0;
        let listed = main.base + u64::from(main.build.vtables.heap_list);
        mem(vtable as usize, listed, &mut bytes);
        let mem = Tiring(Bytes(bytes), Default::default());
        let err = heaps(&mem, main).err().unwrap();
        assert!(err.to_string().contains("never end"), "{err}");
    }

    #[test]
    fn a_child_list_with_no_last_child_is_a_torn_read() {
        let mut bytes = vec![0; 0x2000];
        let first = At::<InGame>::from(0x1100).within(InGame::LINK).addr();
        bytes[0x1000 + InGame::CHILDREN.at()..][..8].copy_from_slice(&first.to_le_bytes());
        let mem = Bytes(bytes);
        let head = mem.read(0x1000, HEAD).unwrap();
        assert!(children(&mem, At::from(0x1000), &head).is_err());
    }

    #[test]
    fn a_free_list_is_summed_block_by_block() {
        let mut bytes = vec![0; 0x2000];
        let at = At::<InGame>::from(0x1000);
        let list = At::<ListHeap>::from(at.addr());
        let end = list.within(ListHeap::FREE).addr();
        let mut put = |at: u64, v: u64| bytes[at as usize..][..8].copy_from_slice(&v.to_le_bytes());
        put(ListHeap::FREE.then(Link::NEXT).span(list).0, 0x1800);
        for (link, next, free) in [(0x1800, 0x1900, 0x30), (0x1900, end, 0x12)] {
            put(link, next);
            put(FreeBlock::BYTES.span(At::from(link)).0, free);
        }
        let mem = Bytes(bytes);
        let head = mem.read(0x1000, HEAD).unwrap();
        let in_use = used(&mem, at, &head, Kind::Listed, 0x100).unwrap();
        assert_eq!(in_use, 0x100 - 0x42);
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
