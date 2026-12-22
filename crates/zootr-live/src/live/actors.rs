//! The live actors, walked from the game's actor table (offsets into
//! `main`, from its build's table), the Life an enemy has left, and hiding an actor's
//! model.

use anyhow::{Context, Result};
use serde::Serialize;

use super::{Main, Memory, is_final, quad, sized};

/// Where the header's slots start, and how far apart they are. A slot
/// holds its actor's pointer first.
const SLOTS: u64 = 0x40;
const SLOT: usize = 0x60;
/// Where an actor keeps its name pointer, its component block, its
/// position and its placement's record.
const NAME: usize = 0x260;
const BLOCK: usize = 0x270;
const POS: usize = 0x31c;
const PLACEMENT: usize = 0x3d8;
/// How much of an actor the walk reads.
const BODY: usize = PLACEMENT + 8;
/// Where the placement record keeps its hash, and the block its model.
const HASH: u64 = 0x88;
const MODEL: u64 = 0x260;
/// A model's hide mask: any bit set hides it. Bit 7 is no AI node's, so
/// it's ours. The dirty bit tells the game the mask crossed zero.
const MASK: u64 = 0xe4;
const OURS: u8 = 0x80;
const DIRTY: u64 = 0x120;
/// How far into the block a Life's pointer may be.
const BLOCK_LEN: usize = 0x8000;
/// Where a Life keeps its actor, its Life entry (MaxLife's `0x10` on), what's
/// left and its most.
const OWNER: u64 = 0x8;
const ENTRY: u64 = 0x10;
const LEFT: u64 = 0x18;
const MOST: u64 = 0x28;

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub at: u64,
    pub name: String,
    pub pos: [f32; 3],
    /// Its placement's hash. None for an actor no placement made (an
    /// effect, Navi).
    pub hash: Option<u64>,
    /// Its model component, if it has one.
    pub model: Option<u64>,
    pub hidden: Hidden,
}

/// Whether an actor's model is hidden, and by whom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Hidden {
    #[default]
    Shown,
    /// By [`hide`].
    Ours,
    /// By the game itself (an actor waiting on a scene).
    Game,
}

impl Hidden {
    /// How a line says it: nothing when shown.
    pub fn words(self) -> Option<&'static str> {
        match self {
            Hidden::Shown => None,
            Hidden::Ours => Some("hidden"),
            Hidden::Game => Some("hidden by the game"),
        }
    }

    fn of(mask: u8) -> Self {
        match mask {
            0 => Self::Shown,
            m if m & OURS != 0 => Self::Ours,
            _ => Self::Game,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Life {
    /// The component. What's left is the i32 at `at + 0x18`: write 0 there
    /// and the enemy falls as if beaten.
    pub at: u64,
    pub left: i32,
    pub most: i32,
}

impl Life {
    /// Where what's left is kept.
    pub fn left_at(&self) -> u64 {
        self.at + LEFT
    }
}

/// Every live actor: those whose first word is the actor vtable.
pub fn actors(mem: &impl Memory, main: Main) -> Result<Vec<Actor>> {
    let header = mem.u64(main.at(main.build.bss.actors_table))?;
    let capacity = mem.u64(main.at(main.build.bss.actors_capacity))? as usize;
    let len = capacity.checked_mul(SLOT).context("actor table size")?;
    let slots = mem.read(header + SLOTS, sized("actor table", len)?)?;
    let ptrs: Vec<u64> = (slots.chunks(SLOT).map(|s| quad(s, 0)))
        .filter(|&p| p != 0)
        .collect();
    let bodies = each(mem, ptrs.iter().map(|&p| (p, BODY)).collect())?;
    let bodies: Vec<_> = (ptrs.into_iter().zip(bodies))
        .filter_map(|(at, b)| Some((at, b?)))
        .filter(|(_, b)| quad(b, 0) == main.at(main.build.vtables.player))
        .collect();
    // Each actor's name, placement hash and model pointer, in one round.
    let behind = |p: u64, o: u64, len| (p != 0).then_some((p + o, len));
    let reads = (bodies.iter()).flat_map(|(_, b)| {
        [
            Some((quad(b, NAME), 64)),
            behind(quad(b, PLACEMENT), HASH, 8),
            behind(quad(b, BLOCK), MODEL, 8),
        ]
    });
    let got = each_some(mem, reads.collect())?;
    let mut got = got.chunks(3);
    let bodies: Vec<_> = (bodies.into_iter())
        .filter_map(|(at, b)| {
            let [name, hash, model] = got.next()? else {
                return None;
            };
            let name = name.as_ref()?;
            let name = name.split(|&c| c == 0).next().unwrap_or_default();
            let ptr = |r: &Option<Vec<u8>>| r.as_ref().map(|v| quad(v, 0)).filter(|&p| p != 0);
            Some((
                at,
                b,
                String::from_utf8_lossy(name).into_owned(),
                // All ones marks a record no placement made.
                ptr(hash).filter(|&h| h != u64::MAX),
                ptr(model),
            ))
        })
        .collect();
    let masks = each_some(
        mem,
        (bodies.iter())
            .map(|(.., model)| model.map(|m| (m + MASK, 1)))
            .collect(),
    )?;
    let actors = bodies
        .into_iter()
        .zip(masks)
        .map(|((at, b, name, hash, model), mask)| {
            let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
            Actor {
                at,
                name,
                pos: [f(POS), f(POS + 4), f(POS + 8)],
                hash,
                model,
                hidden: mask.map_or(Hidden::Shown, |m| Hidden::of(m[0])),
            }
        });
    Ok(actors.collect())
}

/// An actor's position and the rotation after it, row by row: twelve
/// floats from its position on. The camera's look is minus the third
/// column (`dev aim`).
pub fn pose(mem: &impl Memory, at: u64) -> Result<[f32; 12]> {
    let raw = mem.read(at + POS as u64, 48)?;
    Ok(core::array::from_fn(|i| {
        f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap())
    }))
}

/// Hide `actor`'s model, or show it again: our bit in its hide mask, so a
/// hide of the game's own stays as it is.
pub fn hide(mem: &impl Memory, actor: &Actor, on: bool) -> Result<()> {
    let model = (actor.model).with_context(|| format!("{} has no model to hide", actor.name))?;
    let mask = mem.read(model + MASK, 1)?[0];
    let now = if on { mask | OURS } else { mask & !OURS };
    if now == mask {
        return Ok(());
    }
    mem.write(model + MASK, &[now])?;
    if (mask == 0) != (now == 0) {
        let dirty = mem.read(model + DIRTY, 1)?[0];
        mem.write(model + DIRTY, &[dirty | 1])?;
    }
    Ok(())
}

impl Actor {
    /// The actor's Life, if it has one: the pointer in its component block
    /// that follows the actor's own and leads to a Life of the actor's.
    pub fn life(&self, mem: &impl Memory, main: Main) -> Result<Option<Life>> {
        let block = mem.u64(self.at + BLOCK as u64)?;
        let Some(raw) = or_none(mem.read(block, BLOCK_LEN))? else {
            return Ok(None);
        };
        let words: Vec<u64> = raw
            .as_chunks::<8>()
            .0
            .iter()
            .map(|w| u64::from_le_bytes(*w))
            .collect();
        let picks: Vec<u64> = (words.windows(2))
            .filter(|w| w[0] == self.at && w[1] != 0)
            .map(|w| w[1])
            .collect();
        let heads = each(mem, picks.iter().map(|&p| (p, MOST as usize + 4)).collect())?;
        // Some kinds (ReDeads, Gibdos) have a Life of their own kind, with
        // its own vtable: any component of the actor's whose Life and
        // MaxLife entries share a vtable is one, a plain Life first.
        let lives = picks.into_iter().zip(heads).filter_map(|(at, head)| {
            let head = head?;
            let q = |o: u64| quad(&head, o as usize);
            let entry = q(ENTRY);
            let ours = q(OWNER) == self.at && entry != 0 && entry == q(ENTRY + 0x10);
            let i =
                |o: u64| i32::from_le_bytes(head[o as usize..o as usize + 4].try_into().unwrap());
            let life = Life {
                at,
                left: i(LEFT),
                most: i(MOST),
            };
            ours.then_some((q(0) != main.at(main.build.vtables.life), life))
        });
        Ok(lives
            .min_by_key(|&(other_kind, _)| other_kind)
            .map(|(_, life)| life))
    }
}

/// What `read` got, or `None` when it failed, unless the failure is
/// [`final`](super::is_final).
fn or_none<T>(read: Result<T>) -> Result<Option<T>> {
    match read {
        Ok(got) => Ok(Some(got)),
        Err(e) if is_final(&e) => Err(e),
        Err(_) => Ok(None),
    }
}

/// Each range's bytes, or `None` for one that can't be read: in one
/// request when all can.
fn each(mem: &impl Memory, ranges: Vec<(u64, usize)>) -> Result<Vec<Option<Vec<u8>>>> {
    match or_none(mem.read_many(&ranges))? {
        Some(all) => Ok(all.into_iter().map(Some).collect()),
        None => (ranges.iter())
            .map(|&(at, len)| or_none(mem.read(at, len)))
            .collect(),
    }
}

/// [`each`] over the ranges there are, `None` where there's none.
fn each_some(mem: &impl Memory, ranges: Vec<Option<(u64, usize)>>) -> Result<Vec<Option<Vec<u8>>>> {
    let mut got = each(mem, ranges.iter().flatten().copied().collect())?.into_iter();
    Ok((ranges.iter())
        .map(|r| r.and_then(|_| got.next().flatten()))
        .collect())
}

#[cfg(test)]
mod tests {
    use oot_api::placement;

    use super::*;
    use crate::game::Release;
    use crate::live::tests::Fake;
    use crate::live::{OutOfTime, PATIENCE, Unanswered, is_final};

    fn put(b: &mut [u8], at: u64, v: &[u8]) {
        b[at as usize..at as usize + v.len()].copy_from_slice(v);
    }

    /// Where the fakes load `main`, built as `release`.
    fn image(release: Release) -> Main {
        Main::new(0x1000_0000, release)
    }

    fn v111() -> Main {
        image(Release::V111)
    }

    /// Where the slot count sits, the table's header pointer right after.
    fn capacity(main: Main) -> u64 {
        main.at(main.build.bss.actors_capacity)
    }

    /// A game holding an enemy, a rock and a freed slot, the enemy's Life
    /// and the enemy's model.
    fn fake(main: Main) -> (Fake, u64, u64) {
        let (header, heap) = (0x2000_0000_u64, 0x3000_0000_u64);
        let (thief, rock, gone) = (heap, heap + 0x1000, heap + 0x2000);
        let (block, life, decoy) = (heap + 0x3000, heap + 0xb000, heap + 0xb100);
        let mut statics = vec![0; 0x10];
        put(&mut statics, 0, &3_u64.to_le_bytes());
        put(&mut statics, 8, &header.to_le_bytes());
        let mut table = vec![0; SLOTS as usize + 3 * SLOT];
        for (k, a) in [thief, gone, rock].into_iter().enumerate() {
            put(&mut table, SLOTS + (k * SLOT) as u64, &a.to_le_bytes());
        }
        let mut h = vec![0; 0xc000];
        let names = [(thief, "Enemy_Fake"), (rock, "Obj_FakeRock")];
        for (k, (a, name)) in names.into_iter().enumerate() {
            let at = a - heap;
            put(
                &mut h,
                at,
                &main.at(main.build.vtables.player).to_le_bytes(),
            );
            let name_at = heap + 0x800 + k as u64 * 0x40;
            put(&mut h, at + NAME as u64, &name_at.to_le_bytes());
            put(&mut h, name_at - heap, name.as_bytes());
            put(&mut h, at + POS as u64, &1.5_f32.to_le_bytes());
            let own = if a == thief { block } else { 0 };
            put(&mut h, at + BLOCK as u64, &own.to_le_bytes());
        }
        // A freed slot keeps its pointer but not its vtable.
        put(&mut h, gone - heap, &7_u64.to_le_bytes());
        // The block names a decoy (another actor's Life) and a component of
        // the thief's that isn't a Life before the real one.
        let other = heap + 0xb180;
        put(&mut h, other - heap, &(main.base + 0x50).to_le_bytes());
        put(&mut h, other - heap + OWNER, &thief.to_le_bytes());
        put(
            &mut h,
            other - heap + ENTRY,
            &(main.base + 0x60).to_le_bytes(),
        );
        put(
            &mut h,
            other - heap + ENTRY + 0x10,
            &(main.base + 0x70).to_le_bytes(),
        );
        for (o, p) in [(0x10, decoy), (0x20, other), (0x40, life)] {
            put(&mut h, block - heap + o, &thief.to_le_bytes());
            put(&mut h, block - heap + o + 8, &p.to_le_bytes());
        }
        for (p, owner) in [(life, thief), (decoy, rock)] {
            put(
                &mut h,
                p - heap,
                &main.at(main.build.vtables.life).to_le_bytes(),
            );
            put(&mut h, p - heap + OWNER, &owner.to_le_bytes());
            for entry in [ENTRY, ENTRY + 0x10] {
                put(&mut h, p - heap + entry, &(main.base + 0x40).to_le_bytes());
            }
            put(&mut h, p - heap + LEFT, &18_i32.to_le_bytes());
            put(&mut h, p - heap + MOST, &18_i32.to_le_bytes());
        }
        // The enemy came from a placement and has a model. The rock has
        // neither: its record holds no placement's hash, as a system
        // actor's or a held item's does.
        let (record, unplaced, model) = (heap + 0xb200, heap + 0xb300, heap + 0xb400);
        for (a, r, hash) in [(thief, record, HASHED), (rock, unplaced, u64::MAX)] {
            put(&mut h, a - heap + PLACEMENT as u64, &r.to_le_bytes());
            put(&mut h, r - heap + HASH, &hash.to_le_bytes());
        }
        put(&mut h, block - heap + MODEL, &model.to_le_bytes());
        let mem = Fake::new(vec![(capacity(main), statics), (header, table), (heap, h)]);
        (mem, life, model)
    }

    const HASHED: u64 = placement!(16850179431221442802).hash;

    fn byte(mem: &Fake, at: u64) -> u8 {
        mem.read(at, 1).unwrap()[0]
    }

    #[test]
    fn walks_the_table_and_finds_an_enemys_life() {
        for release in [Release::V100, Release::V111] {
            walks_the_table_on(image(release));
        }
    }

    fn walks_the_table_on(main: Main) {
        let (mem, life, model) = fake(main);
        let found = actors(&mem, main).unwrap();
        let named: Vec<_> = found.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(named, ["Enemy_Fake", "Obj_FakeRock"]);
        assert_eq!(found[0].pos[0], 1.5);
        let got = found[0].life(&mem, main).unwrap().unwrap();
        assert_eq!((got.at, got.left, got.most), (life, 18, 18));
        assert_eq!(got.left_at(), life + LEFT);
        assert_eq!(found[1].life(&mem, main).unwrap(), None);
        assert_eq!((found[0].hash, found[0].model), (Some(HASHED), Some(model)));
        assert_eq!((found[1].hash, found[1].model), (None, None));
        assert_eq!(found[0].hidden, Hidden::Shown);
        assert!(hide(&mem, &found[1], true).is_err());
    }

    #[test]
    fn a_life_of_its_own_kind_is_found_by_its_entries() {
        // A ReDead's or a Gibdo's Life is a kind of its own, with its own
        // vtable, but the same owner and Life and MaxLife entries.
        let (mem, life, _) = fake(v111());
        mem.write(life, &(v111().base + 0x30).to_le_bytes())
            .unwrap();
        let thief = actors(&mem, v111()).unwrap().remove(0);
        let got = thief.life(&mem, v111()).unwrap().unwrap();
        assert_eq!((got.at, got.left, got.most), (life, 18, 18));
    }

    #[test]
    fn a_garbage_slot_count_is_an_error() {
        let (mem, _, _) = fake(v111());
        mem.write(capacity(v111()), &u64::MAX.to_le_bytes())
            .unwrap();
        assert!(actors(&mem, v111()).is_err());
        mem.write(capacity(v111()), &(1u64 << 40).to_le_bytes())
            .unwrap();
        assert!(actors(&mem, v111()).is_err());
    }

    #[test]
    fn a_hide_is_our_bit_and_marks_the_mask_dirty_as_it_crosses_zero() {
        let (mem, _, model) = fake(v111());
        let thief = actors(&mem, v111()).unwrap().remove(0);
        let hidden = || actors(&mem, v111()).unwrap()[0].hidden;
        hide(&mem, &thief, true).unwrap();
        assert_eq!(
            (byte(&mem, model + MASK), byte(&mem, model + DIRTY)),
            (OURS, 1)
        );
        assert_eq!(hidden(), Hidden::Ours);
        // The game hides it too: showing it leaves the game's bit, and the
        // mask never crossed zero, so nothing is marked.
        mem.write(model + MASK, &[OURS | 4]).unwrap();
        mem.write(model + DIRTY, &[0]).unwrap();
        hide(&mem, &thief, false).unwrap();
        assert_eq!(
            (byte(&mem, model + MASK), byte(&mem, model + DIRTY)),
            (4, 0)
        );
        assert_eq!(hidden(), Hidden::Game);
        mem.write(model + MASK, &[0]).unwrap();
        hide(&mem, &thief, false).unwrap();
        assert_eq!(byte(&mem, model + DIRTY), 0);
    }

    /// Memory out of time for every `read_many` and for a read at one of
    /// its addresses, the rest read from the fake.
    struct Late(Fake, Vec<u64>);

    impl Memory for Late {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            if self.1.contains(&at) {
                return Err(OutOfTime.into());
            }
            self.0.read(at, len)
        }

        fn read_many(&self, _: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
            Err(OutOfTime.into())
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.0.write(at, data)
        }
    }

    #[test]
    fn out_of_time_is_no_reason_to_read_one_by_one() {
        let (mem, _, _) = fake(v111());
        let err = actors(&Late(mem, vec![]), v111()).unwrap_err();
        assert!(err.is::<OutOfTime>(), "{err:#}");
    }

    #[test]
    fn out_of_time_is_not_an_actor_without_a_life() {
        let (mem, _, _) = fake(v111());
        let thief = actors(&mem, v111()).unwrap().remove(0);
        let block = mem.u64(thief.at + BLOCK as u64).unwrap();
        let err = thief.life(&Late(mem, vec![block]), v111()).unwrap_err();
        assert!(err.is::<OutOfTime>(), "{err:#}");
    }

    /// A table of eight actors, one with a bad pointer so their bodies are
    /// read one by one, whose game stops answering at the third. Counts
    /// the reads it never answered.
    struct Stops(Fake, std::cell::Cell<usize>, std::cell::Cell<usize>);

    impl Memory for Stops {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            if len != BODY {
                return self.0.read(at, len);
            }
            self.1.set(self.1.get() + 1);
            if self.1.get() < 3 {
                return Ok(vec![0; BODY]);
            }
            self.2.set(self.2.get() + 1);
            let cmd = "mem_read".into();
            Err(Unanswered {
                cmd,
                within: PATIENCE,
            }
            .into())
        }

        fn read_many(&self, _: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
            anyhow::bail!("a bad pointer")
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.0.write(at, data)
        }
    }

    #[test]
    fn a_game_that_stops_answering_ends_the_walk() {
        let header = 0x2000_0000_u64;
        let statics = [8, header].map(u64::to_le_bytes).concat();
        let mut table = vec![0; SLOTS as usize + 8 * SLOT];
        for k in 0..8 {
            let at = 0x3000_0000 + k as u64 * 0x1000;
            put(&mut table, SLOTS + (k * SLOT) as u64, &at.to_le_bytes());
        }
        let blocks = vec![(capacity(v111()), statics), (header, table)];
        let mem = Stops(Fake::new(blocks), Default::default(), Default::default());
        let err = actors(&mem, v111()).unwrap_err();
        assert!(is_final(&err), "{err:#}");
        assert_eq!(mem.2.get(), 1);
    }

    #[test]
    fn an_actor_that_cant_be_read_is_skipped() {
        let (mem, _, _) = fake(v111());
        // The freed slot's pointer now leads nowhere.
        let header = mem.u64(v111().at(v111().build.bss.actors_table)).unwrap();
        mem.write(header + SLOTS + SLOT as u64, &0xdead_0000_u64.to_le_bytes())
            .unwrap();
        let found = actors(&mem, v111()).unwrap();
        let named: Vec<_> = found.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(named, ["Enemy_Fake", "Obj_FakeRock"]);
    }
}
