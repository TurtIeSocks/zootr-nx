//! A layout as a tree of objects, read and written back whole.
//!
//! The game turns a layout's pointers (u64 file offsets) into addresses
//! by walking every object by its type, so the file has no list of its
//! pointers: [`super::schema::schema`] says where each type keeps them. Objects follow
//! one another depth first, an object then what its pointer fields
//! reach in field order, in the `Default` section. Names and animation
//! keys are in the `StringPool` section after it. A dictionary is its
//! values block, its names block, its hashes (CityHash64 of each name)
//! and 32 zero bytes, then its values' objects.
//!
//! An object reached twice would be relocated twice, so the tree never
//! shares one: an edit copies a subtree whole ([`Tree::copy`]). Strings
//! in the pool have no pointers and are shared.
//!
//! [`Tree::build`] writes a shipped layout back byte for byte.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Context, Result, bail, ensure};

use super::schema::Field::{A, D, K, P, PD};
use super::schema::schema;
use crate::cityhash::city_hash64;
use crate::reader::Reader;

/// Where the root object starts: the `Default` section's start.
pub const ROOT: usize = 0xf8;
/// An animation target key's length in the pool.
const KEY_LEN: usize = 6;

/// What a pointer field holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Null,
    /// A pool entry, by index.
    Pool(usize),
    /// An object, by index.
    Obj(usize),
}

/// One name in a dictionary: its pool entry, its value and its stored
/// hash (`None`: computed from the name when written).
#[derive(Clone, Debug)]
pub struct Named {
    pub name: usize,
    pub obj: usize,
    pub hash: Option<u64>,
}

/// An object in the tree.
#[derive(Clone, Debug)]
pub enum Obj {
    /// Bytes of a type, with what its pointer fields hold by offset.
    Node {
        t: &'static str,
        buf: Vec<u8>,
        align: usize,
        ptr: BTreeMap<usize, Slot>,
    },
    /// An array of pointers. `null`: the array's own pointer is 0.
    Arr { items: Vec<Slot>, null: bool },
    /// A dictionary of objects.
    Dict { items: Vec<Named> },
    /// A dictionary of inline values, `stride` bytes each, with names
    /// and stored hashes.
    PDict {
        stride: usize,
        items: Vec<(usize, Vec<u8>, u64)>,
    },
}

/// A layout's objects and string pool.
#[derive(Clone, Debug)]
pub struct Tree {
    /// The file before the root: its header and section table.
    header: Vec<u8>,
    pub objs: Vec<Obj>,
    pub root: usize,
    /// The pool's entries, each its exact bytes (a name with its NUL, a
    /// key's 6 bytes), with the unnamed bytes after each.
    pub pool: Vec<Vec<u8>>,
    tails: Vec<Vec<u8>>,
}

/// The state of a read.
struct Parse<'a> {
    r: Reader<'a>,
    len: usize,
    pool_start: usize,
    objs: Vec<Obj>,
    /// Each object's offset in the file (a dictionary's: its values).
    src: Vec<Option<usize>>,
    /// Which object starts where: a second claim is an error, but for
    /// arrays (an empty one points at whatever follows).
    seen: HashMap<usize, usize>,
    /// Objects sized by where the next one starts.
    leaves: Vec<usize>,
    /// Pool offsets named, with whether each is a key.
    pool_refs: BTreeSet<(usize, bool)>,
}

impl Parse<'_> {
    fn push(&mut self, obj: Obj, src: Option<usize>) -> usize {
        self.objs.push(obj);
        self.src.push(src);
        self.objs.len() - 1
    }

    fn claim(&mut self, off: usize, id: usize) -> Result<()> {
        let is_arr = |o: &Obj| matches!(o, Obj::Arr { .. });
        if let Some(&old) = self.seen.get(&off) {
            ensure!(
                is_arr(&self.objs[old]) || is_arr(&self.objs[id]),
                "object at {off:#x} reached twice"
            );
        } else {
            self.seen.insert(off, id);
        }
        Ok(())
    }

    fn node(&mut self, t: &'static str, off: usize) -> Result<usize> {
        let (size, align, fields) = schema(t)?;
        // A leaf's alignment is read from where it sits.
        ensure!(
            t == "leaf" || off.is_multiple_of(align),
            "{t} at {off:#x} misaligned"
        );
        let buf = match size {
            Some(n) => self.r.bytes(off, n)?.to_vec(),
            None => Vec::new(),
        };
        let id = self.push(
            Obj::Node {
                t,
                buf,
                align,
                ptr: BTreeMap::new(),
            },
            Some(off),
        );
        self.claim(off, id)?;
        if size.is_none() {
            self.leaves.push(id);
        }
        for &f in fields {
            let (slot, held) = match f {
                P(s, t) => (s, self.target(self.r.ptr(off + s)?, t)?),
                K(s) => (s, self.pool(self.r.ptr(off + s)?, true)?),
                A(s, t) => (s, self.arr(off + s, t)?),
                D(s, t) => (s, self.dict(off + s, t)?),
                PD(s) => (s, self.pdict(off + s)?),
            };
            if let Obj::Node { ptr, .. } = &mut self.objs[id] {
                ptr.insert(slot, held);
            }
        }
        Ok(id)
    }

    fn target(&mut self, v: usize, t: &'static str) -> Result<Slot> {
        if v == 0 {
            return Ok(Slot::Null);
        }
        if (self.pool_start..self.len).contains(&v) {
            return self.pool(v, false);
        }
        Ok(Slot::Obj(self.node(t, v)?))
    }

    /// A pool offset, resolved to its entry once the pool is cut.
    fn pool(&mut self, v: usize, key: bool) -> Result<Slot> {
        if v == 0 {
            return Ok(Slot::Null);
        }
        ensure!(
            (self.pool_start..self.len).contains(&v),
            "a name at {v:#x} outside the pool"
        );
        self.pool_refs.insert((v, key));
        Ok(Slot::Pool(v))
    }

    fn arr(&mut self, at: usize, t: &'static str) -> Result<Slot> {
        let (v, n) = (self.r.ptr(at)?, self.r.u32(at + 8)? as usize);
        if v == 0 {
            ensure!(n == 0, "a null array of {n} at {at:#x}");
            return Ok(Slot::Obj(self.push(
                Obj::Arr {
                    items: vec![],
                    null: true,
                },
                None,
            )));
        }
        ensure!(self.r.u32(at + 12)? == 8, "an array stride other than 8");
        let id = self.push(
            Obj::Arr {
                items: vec![],
                null: false,
            },
            Some(v),
        );
        self.claim(v, id)?;
        let items = (0..n)
            .map(|i| self.target(self.r.ptr(v + 8 * i)?, t))
            .collect::<Result<Vec<_>>>()?;
        self.objs[id] = Obj::Arr { items, null: false };
        Ok(Slot::Obj(id))
    }

    /// A dictionary's header: names, values, hashes, count, stride.
    fn header(&self, at: usize) -> Result<(usize, usize, usize, usize, usize)> {
        let r = &self.r;
        Ok((
            r.ptr(at)?,
            r.ptr(at + 8)?,
            r.ptr(at + 16)?,
            r.u32(at + 24)? as usize,
            r.u32(at + 28)? as usize,
        ))
    }

    fn dict(&mut self, at: usize, t: &'static str) -> Result<Slot> {
        let (names, values, hashes, n, stride) = self.header(at)?;
        ensure!(
            stride == 8 && names != 0 && values != 0 && hashes != 0,
            "a bad dictionary at {at:#x}"
        );
        let mut items = Vec::new();
        for i in 0..n {
            let Slot::Pool(name) = self.pool(self.r.ptr(names + 8 * i)?, false)? else {
                bail!("an unnamed dictionary entry at {at:#x}");
            };
            let hash = Some(self.r.u64(hashes + 8 * i)?);
            let obj = self.node(t, self.r.ptr(values + 8 * i)?)?;
            items.push(Named { name, obj, hash });
        }
        Ok(Slot::Obj(self.push(Obj::Dict { items }, Some(values))))
    }

    fn pdict(&mut self, at: usize) -> Result<Slot> {
        let (names, values, hashes, n, stride) = self.header(at)?;
        let mut items = Vec::new();
        for i in 0..n {
            let Slot::Pool(name) = self.pool(self.r.ptr(names + 8 * i)?, false)? else {
                bail!("an unnamed dictionary entry at {at:#x}");
            };
            let value = self.r.bytes(values + stride * i, stride)?.to_vec();
            items.push((name, value, self.r.u64(hashes + 8 * i)?));
        }
        Ok(Slot::Obj(
            self.push(Obj::PDict { stride, items }, Some(values)),
        ))
    }

    /// What `id` reaches directly, in field order.
    fn children(&self, id: usize) -> Vec<usize> {
        match &self.objs[id] {
            Obj::Node { ptr, .. } => ptr
                .values()
                .filter_map(|s| match s {
                    Slot::Obj(c) => Some(*c),
                    _ => None,
                })
                .collect(),
            Obj::Arr { items, .. } => items
                .iter()
                .filter_map(|s| match s {
                    Slot::Obj(c) => Some(*c),
                    _ => None,
                })
                .collect(),
            Obj::Dict { items } => items.iter().map(|n| n.obj).collect(),
            Obj::PDict { .. } => vec![],
        }
    }

    /// Size each leaf (and each typed object of no fixed size) by where
    /// the next object starts, so the padding after it comes along.
    fn size_leaves(&mut self) -> Result<()> {
        let starts: Vec<usize> = self
            .src
            .iter()
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        for id in std::mem::take(&mut self.leaves) {
            let src = self.src[id].unwrap();
            let next = starts.partition_point(|&s| s <= src);
            let mut end = starts.get(next).copied().unwrap_or(self.pool_start);
            let Obj::Node { t, .. } = &self.objs[id] else {
                unreachable!()
            };
            let t = *t;
            if t != "leaf" {
                let first_child = self.children(id).iter().filter_map(|&c| self.src[c]).min();
                if let Some(c) = first_child {
                    end = end.min(c);
                }
                let (_, _, fields) = schema(t)?;
                let need = fields
                    .iter()
                    .map(|f| match *f {
                        A(s, _) | D(s, _) => s + 16,
                        P(s, _) | K(s) | PD(s) => s + 8,
                    })
                    .max()
                    .unwrap_or(0);
                ensure!(end >= src + need, "{t} at {src:#x} is too short");
            }
            let len = (end.checked_sub(src))
                .with_context(|| format!("{t} at {src:#x} past the objects"))?;
            let bytes = self.r.bytes(src, len)?.to_vec();
            if let Obj::Node { buf, align, .. } = &mut self.objs[id] {
                *buf = bytes;
                *align = (1 << src.trailing_zeros()).min(8);
            }
        }
        Ok(())
    }
}

impl Tree {
    /// Read a layout.
    pub fn parse(data: &[u8]) -> Result<Tree> {
        let r = Reader(data);
        ensure!(r.bytes(0, 4)? == b"BFFH", "not a UI layout");
        ensure!(
            r.u32(8)? as usize == data.len(),
            "a layout's size doesn't match its header"
        );
        ensure!(r.ptr(0x20)? == ROOT, "a layout's root isn't at {ROOT:#x}");
        let mut sections = HashMap::new();
        let table = r.ptr(0x10)?;
        for i in 0..r.u32(0x18)? as usize {
            let at = table + i * 0x28;
            ensure!(r.bytes(at, 4)? == b"BFSI", "a bad section entry");
            let name = r.bytes(at + 24, 16)?;
            let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(16)];
            let span = (r.u32(at + 4)? as usize, r.u32(at + 8)? as usize);
            sections.insert(name.to_vec(), span);
        }
        let (data_start, data_size) = *sections
            .get(&b"Default"[..])
            .context("no Default section")?;
        let (pool_start, pool_size) = *sections
            .get(&b"StringPool"[..])
            .context("no StringPool section")?;
        ensure!(
            data_start == ROOT && data_start + data_size == pool_start,
            "unexpected sections"
        );
        ensure!(
            pool_start + pool_size == data.len(),
            "the pool doesn't end the file"
        );
        let mut p = Parse {
            r,
            len: data.len(),
            pool_start,
            objs: vec![],
            src: vec![],
            seen: HashMap::new(),
            leaves: vec![],
            pool_refs: BTreeSet::new(),
        };
        let root = p.node("Root", ROOT)?;
        p.size_leaves()?;
        // Cut the pool at every offset named; dedupe by bytes.
        let offs: Vec<usize> = p
            .pool_refs
            .iter()
            .map(|(o, _)| *o)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let keys: BTreeSet<usize> = p
            .pool_refs
            .iter()
            .filter(|(_, k)| *k)
            .map(|(o, _)| *o)
            .collect();
        let mut pool: Vec<Vec<u8>> = vec![];
        let mut tails: Vec<Vec<u8>> = vec![];
        let mut by_bytes: HashMap<Vec<u8>, usize> = HashMap::new();
        let mut by_off: HashMap<usize, usize> = HashMap::new();
        for (i, &o) in offs.iter().enumerate() {
            let end = offs.get(i + 1).copied().unwrap_or(data.len());
            let raw = &data[o..end];
            let entry = if keys.contains(&o) {
                ensure!(raw.len() >= KEY_LEN, "a short key at {o:#x}");
                &raw[..KEY_LEN]
            } else {
                let nul = raw
                    .iter()
                    .position(|&b| b == 0)
                    .context("an unterminated name")?;
                &raw[..=nul]
            };
            let tail = raw[entry.len()..].to_vec();
            let idx = *by_bytes.entry(entry.to_vec()).or_insert_with(|| {
                pool.push(entry.to_vec());
                tails.push(vec![]);
                pool.len() - 1
            });
            // The last copy's tail, as the pool is written once per entry.
            tails[idx] = tail;
            by_off.insert(o, idx);
        }
        let resolve = |s: &mut Slot| {
            if let Slot::Pool(o) = s {
                *o = by_off[o];
            }
        };
        for obj in &mut p.objs {
            match obj {
                Obj::Node { ptr, .. } => ptr.values_mut().for_each(resolve),
                Obj::Arr { items, .. } => items.iter_mut().for_each(resolve),
                Obj::Dict { items } => items.iter_mut().for_each(|n| n.name = by_off[&n.name]),
                Obj::PDict { items, .. } => items.iter_mut().for_each(|i| i.0 = by_off[&i.0]),
            }
        }
        Ok(Tree {
            header: data[..ROOT].to_vec(),
            objs: p.objs,
            root,
            pool,
            tails,
        })
    }

    /// Write the layout.
    pub fn build(&self) -> Vec<u8> {
        let mut w = Writer {
            tree: self,
            out: self.header.clone(),
            fix: vec![],
            pos: HashMap::new(),
            order: vec![],
            named: vec![false; self.pool.len()],
        };
        w.node(self.root);
        let data_end = w.out.len();
        let mut blob = vec![];
        let mut placed = vec![None; self.pool.len()];
        for &i in &w.order {
            placed[i] = Some(data_end + blob.len());
            blob.extend_from_slice(&self.pool[i]);
            blob.extend_from_slice(&self.tails[i]);
        }
        let Writer {
            mut out, fix, pos, ..
        } = w;
        out.extend_from_slice(&blob);
        for (at, to) in fix {
            let target = match to {
                To::Obj(id) => pos[&id],
                To::Pool(i) => placed[i].unwrap(),
                To::At(o) => o,
            };
            put(&mut out, at, &(target as u64).to_le_bytes());
        }
        let len = out.len() as u32;
        put(&mut out, 8, &len.to_le_bytes());
        let table = u64::from_le_bytes(out[0x10..0x18].try_into().unwrap()) as usize;
        let count = u32::from_le_bytes(out[0x18..0x1c].try_into().unwrap()) as usize;
        for i in 0..count {
            let e = table + i * 0x28;
            let span = match &out[e + 24..e + 40] {
                n if n.starts_with(b"Default\0") => Some((ROOT, data_end - ROOT, 8)),
                n if n.starts_with(b"StringPool\0") => Some((data_end, out.len() - data_end, 1)),
                _ => None,
            };
            if let Some((start, size, align)) = span {
                put(&mut out, e + 4, &(start as u32).to_le_bytes());
                put(&mut out, e + 8, &(size as u32).to_le_bytes());
                put(&mut out, e + 12, &(align as u32).to_le_bytes());
                put(&mut out, e + 16, &(start as u64).to_le_bytes());
            }
        }
        out
    }

    /// A pool entry's text, without its NUL.
    pub fn text(&self, i: usize) -> &str {
        let s = &self.pool[i];
        std::str::from_utf8(s.strip_suffix(&[0]).unwrap_or(s)).unwrap_or("")
    }

    /// The pool entry for `name`, added if new.
    pub fn intern(&mut self, name: &str) -> usize {
        let mut bytes = name.as_bytes().to_vec();
        bytes.push(0);
        self.intern_bytes(bytes)
    }

    /// The pool entry holding exactly `bytes` (a name with its NUL, or an
    /// animation key), added if new.
    pub fn intern_bytes(&mut self, bytes: Vec<u8>) -> usize {
        if let Some(i) = self.pool.iter().position(|p| *p == bytes) {
            return i;
        }
        self.pool.push(bytes);
        self.tails.push(vec![]);
        self.pool.len() - 1
    }

    /// The root's dictionary at `slot` (`0x20` panes, `0xc0` parts, ...).
    pub fn dict(&self, slot: usize) -> Result<&Vec<Named>> {
        let Obj::Node { ptr, .. } = &self.objs[self.root] else {
            bail!("the root isn't an object")
        };
        match ptr.get(&slot).map(|s| (s, &self.objs)) {
            Some((Slot::Obj(id), objs)) => match &objs[*id] {
                Obj::Dict { items } => Ok(items),
                _ => bail!("root {slot:#x} isn't a dictionary"),
            },
            _ => bail!("root {slot:#x} is empty"),
        }
    }

    /// [`Self::dict`], to change.
    pub fn dict_mut(&mut self, slot: usize) -> Result<&mut Vec<Named>> {
        let Obj::Node { ptr, .. } = &self.objs[self.root] else {
            bail!("the root isn't an object")
        };
        let Some(&Slot::Obj(id)) = ptr.get(&slot) else {
            bail!("root {slot:#x} is empty")
        };
        match &mut self.objs[id] {
            Obj::Dict { items } => Ok(items),
            _ => bail!("root {slot:#x} isn't a dictionary"),
        }
    }

    /// An object's bytes.
    pub fn buf(&self, id: usize) -> Result<&Vec<u8>> {
        match &self.objs[id] {
            Obj::Node { buf, .. } => Ok(buf),
            _ => bail!("object {id} has no bytes"),
        }
    }

    /// [`Self::buf`], to change.
    pub fn buf_mut(&mut self, id: usize) -> Result<&mut Vec<u8>> {
        match &mut self.objs[id] {
            Obj::Node { buf, .. } => Ok(buf),
            _ => bail!("object {id} has no bytes"),
        }
    }

    /// What object `id`'s pointer field at `slot` holds.
    pub fn slot(&self, id: usize, slot: usize) -> Slot {
        match &self.objs[id] {
            Obj::Node { ptr, .. } => ptr.get(&slot).copied().unwrap_or(Slot::Null),
            _ => Slot::Null,
        }
    }

    /// Point object `id`'s pointer field at `slot` at `held`.
    pub fn set_slot(&mut self, id: usize, slot: usize, held: Slot) -> Result<()> {
        match &mut self.objs[id] {
            Obj::Node { ptr, .. } if ptr.contains_key(&slot) => {
                ptr.insert(slot, held);
                Ok(())
            }
            _ => bail!("object {id} has no pointer at {slot:#x}"),
        }
    }

    /// The items of array `id`.
    pub fn items(&self, id: usize) -> &[Slot] {
        match &self.objs[id] {
            Obj::Arr { items, .. } => items,
            _ => &[],
        }
    }

    /// The items of array `id`, to change. A null array is one no longer,
    /// so what's added gets written.
    pub fn items_mut(&mut self, id: usize) -> Result<&mut Vec<Slot>> {
        match &mut self.objs[id] {
            Obj::Arr { items, null } => {
                *null = false;
                Ok(items)
            }
            _ => bail!("object {id} is no array"),
        }
    }

    /// A copy of object `id` and everything it reaches, as new objects:
    /// pool entries are shared, objects never are.
    pub fn copy(&mut self, id: usize) -> usize {
        let copy_slot = |tree: &mut Tree, s: Slot| match s {
            Slot::Obj(c) => Slot::Obj(tree.copy(c)),
            other => other,
        };
        let obj = match self.objs[id].clone() {
            Obj::Node { t, buf, align, ptr } => {
                let ptr = ptr
                    .into_iter()
                    .map(|(k, s)| (k, copy_slot(self, s)))
                    .collect();
                Obj::Node { t, buf, align, ptr }
            }
            Obj::Arr { items, null } => {
                let items = items.into_iter().map(|s| copy_slot(self, s)).collect();
                Obj::Arr { items, null }
            }
            Obj::Dict { items } => {
                let items = items
                    .into_iter()
                    .map(|n| Named {
                        obj: self.copy(n.obj),
                        ..n
                    })
                    .collect();
                Obj::Dict { items }
            }
            pdict @ Obj::PDict { .. } => pdict,
        };
        self.objs.push(obj);
        self.objs.len() - 1
    }
}

/// Where a pointer written during [`Tree::build`] points.
enum To {
    Obj(usize),
    Pool(usize),
    At(usize),
}

struct Writer<'a> {
    tree: &'a Tree,
    out: Vec<u8>,
    /// Pointers to fill once everything is placed.
    fix: Vec<(usize, To)>,
    pos: HashMap<usize, usize>,
    /// Pool entries in the order they're first named.
    order: Vec<usize>,
    /// Which of them are in `order`.
    named: Vec<bool>,
}

fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

impl Writer<'_> {
    fn align(&mut self, a: usize) {
        while !self.out.len().is_multiple_of(a) {
            self.out.push(0);
        }
    }

    fn name(&mut self, i: usize) {
        if !self.named[i] {
            self.named[i] = true;
            self.order.push(i);
        }
    }

    fn node(&mut self, id: usize) {
        let Obj::Node {
            buf, align, ptr, ..
        } = &self.tree.objs[id]
        else {
            unreachable!("a node")
        };
        self.align(*align);
        let base = self.out.len();
        self.pos.insert(id, base);
        self.out.extend_from_slice(buf);
        for (&slot, &held) in ptr {
            self.slot(base + slot, held);
        }
    }

    fn slot(&mut self, at: usize, held: Slot) {
        let id = match held {
            Slot::Null => return,
            Slot::Pool(i) => {
                self.name(i);
                self.fix.push((at, To::Pool(i)));
                return;
            }
            Slot::Obj(id) => id,
        };
        match &self.tree.objs[id] {
            Obj::Node { .. } => {
                self.fix.push((at, To::Obj(id)));
                self.node(id);
            }
            Obj::Arr { null: true, .. } => {}
            Obj::Arr { items, .. } => {
                self.align(8);
                let base = self.out.len();
                self.pos.insert(id, base);
                self.fix.push((at, To::Obj(id)));
                put(&mut self.out, at + 8, &(items.len() as u32).to_le_bytes());
                put(&mut self.out, at + 12, &8u32.to_le_bytes());
                self.out.resize(base + 8 * items.len(), 0);
                for (i, &item) in items.iter().enumerate() {
                    self.slot(base + 8 * i, item);
                }
            }
            Obj::Dict { items } => {
                let n = items.len();
                self.align(8);
                let values = self.out.len();
                let names = values + 8 * n;
                let hashes = names + 8 * n;
                self.out.resize(hashes, 0);
                for item in items {
                    let hash = item
                        .hash
                        .unwrap_or_else(|| city_hash64(self.tree.text(item.name).as_bytes()));
                    self.out.extend_from_slice(&hash.to_le_bytes());
                }
                self.out.extend_from_slice(&[0; 32]);
                self.dict_header(at, names, values, hashes, n, 8);
                for (i, item) in items.iter().enumerate() {
                    self.name(item.name);
                    self.fix.push((names + 8 * i, To::Pool(item.name)));
                    self.fix.push((values + 8 * i, To::Obj(item.obj)));
                    self.node(item.obj);
                }
            }
            Obj::PDict { stride, items } => {
                let n = items.len();
                self.align(8);
                let values = self.out.len();
                for (_, value, _) in items {
                    self.out.extend_from_slice(value);
                }
                self.align(8);
                let names = self.out.len();
                self.out.resize(names + 8 * n, 0);
                let hashes = self.out.len();
                for (_, _, hash) in items {
                    self.out.extend_from_slice(&hash.to_le_bytes());
                }
                self.out.extend_from_slice(&[0; 32]);
                self.dict_header(at, names, values, hashes, n, *stride);
                for (i, (name, _, _)) in items.iter().enumerate() {
                    self.name(*name);
                    self.fix.push((names + 8 * i, To::Pool(*name)));
                }
            }
        }
    }

    fn dict_header(
        &mut self,
        at: usize,
        names: usize,
        values: usize,
        hashes: usize,
        n: usize,
        stride: usize,
    ) {
        self.fix.push((at, To::At(names)));
        self.fix.push((at + 8, To::At(values)));
        self.fix.push((at + 16, To::At(hashes)));
        put(&mut self.out, at + 24, &(n as u32).to_le_bytes());
        put(&mut self.out, at + 28, &(stride as u32).to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout of just a root, its dictionaries empty, with an empty
    /// pool.
    fn bare() -> Vec<u8> {
        let end = ROOT + 0x228;
        let mut b = vec![0; end];
        b[..4].copy_from_slice(b"BFFH");
        put(&mut b, 8, &(end as u32).to_le_bytes());
        put(&mut b, 0x10, &0x30u64.to_le_bytes());
        put(&mut b, 0x18, &2u32.to_le_bytes());
        put(&mut b, 0x20, &(ROOT as u64).to_le_bytes());
        let sections = [("Default", ROOT, 0x228), ("StringPool", end, 0)];
        for (i, (name, start, size)) in sections.into_iter().enumerate() {
            let at = 0x30 + i * 0x28;
            put(&mut b, at, b"BFSI");
            put(&mut b, at + 4, &(start as u32).to_le_bytes());
            put(&mut b, at + 8, &(size as u32).to_le_bytes());
            put(&mut b, at + 24, name.as_bytes());
        }
        for &field in schema("Root").unwrap().2 {
            if let D(slot, _) = field {
                let at = ROOT + slot;
                for i in 0..3 {
                    put(&mut b, at + 8 * i, &(ROOT as u64).to_le_bytes());
                }
                put(&mut b, at + 28, &8u32.to_le_bytes());
            }
        }
        b
    }

    #[test]
    fn a_built_layout_reads_back_the_same() {
        let mut tree = Tree::parse(&bare()).unwrap();
        // Two dictionaries naming one pool entry, written once.
        let name = tree.intern("Fake");
        for (slot, t, size) in [(0xa0, "Align", 8), (0xe0, "Capture", 0x10)] {
            tree.objs.push(Obj::Node {
                t,
                buf: vec![1; size],
                align: 8,
                ptr: BTreeMap::new(),
            });
            let obj = tree.objs.len() - 1;
            let named = Named {
                name,
                obj,
                hash: None,
            };
            tree.dict_mut(slot).unwrap().push(named);
        }
        let built = tree.build();
        assert_eq!(built.windows(5).filter(|w| w == b"Fake\0").count(), 1);
        assert_eq!(Tree::parse(&built).unwrap().build(), built);
    }

    #[test]
    fn a_count_past_the_file_is_refused() {
        let mut layout = bare();
        put(&mut layout, ROOT + 0xa0 + 24, &u32::MAX.to_le_bytes());
        assert!(Tree::parse(&layout).is_err());
    }

    #[test]
    fn an_item_added_to_a_null_list_is_written() {
        // The root's list of user entries, a null one in a bare layout.
        let list = |tree: &Tree| match tree.slot(0, 0x120) {
            Slot::Obj(id) => id,
            other => panic!("{other:?} is no list"),
        };
        let mut tree = Tree::parse(&bare()).unwrap();
        tree.objs.push(Obj::Node {
            t: "UserEntry",
            buf: vec![0; 0x10],
            align: 8,
            ptr: BTreeMap::new(),
        });
        let added = Slot::Obj(tree.objs.len() - 1);
        let id = list(&tree);
        tree.items_mut(id).unwrap().push(added);
        let back = Tree::parse(&tree.build()).unwrap();
        assert_eq!(back.items(list(&back)).len(), 1);
    }

    #[test]
    fn a_leaf_past_the_end_is_refused() {
        let mut layout = bare();
        assert!(Tree::parse(&layout).is_ok());
        put(&mut layout, ROOT + 0x18, &0x1_0000u64.to_le_bytes());
        assert!(Tree::parse(&layout).is_err());
    }
}
