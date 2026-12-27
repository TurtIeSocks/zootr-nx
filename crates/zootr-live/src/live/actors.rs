//! The live actors, walked from the game's actor table (offsets into
//! `main`, from its build's table), the Life an enemy has left, and hiding an actor's
//! model.

use anyhow::{Context, Result};
use serde::Serialize;
use zootr_game::known::actor;
use zootr_hook::layout::{At, Field, InRows, Plain, actor as layout};

use super::deadline::or_none;
use super::{Main, Memory, cstr, quad, sized};

/// How much of an actor the walk reads.
const BODY: usize = layout::Actor::PLACEMENT.end();
/// The bit of a model's hide mask no AI node has, so it's ours.
const OURS: u8 = 0x80;
/// How far into the components a Life's pointer may be.
const BLOCK_LEN: usize = 0x8000;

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
    /// The component. Write 0 to what's [left](Self::left_at) and the
    /// enemy falls as if beaten.
    pub at: u64,
    pub left: i32,
    pub most: i32,
}

impl Life {
    /// Where what's left is kept.
    pub fn left_at(&self) -> u64 {
        layout::Life::LEFT.span(self.at.into()).0
    }
}

/// Every live actor: those whose first word is the actor vtable.
pub fn actors(mem: &impl Memory, main: Main) -> Result<Vec<Actor>> {
    let table: At<layout::ActorTable> = mem.u64(main.at(main.build.bss.actors_table.at()))?.into();
    let capacity = mem.u64(main.at(main.build.bss.actors_capacity))? as usize;
    let size = layout::ActorSlot::SIZE;
    let len = capacity.checked_mul(size).context("actor table size")?;
    let slots = table.within(layout::ActorTable::SLOTS).addr();
    let slots = mem.read(slots, sized("actor table", len)?)?;
    let ptrs: Vec<_> = (slots.chunks(size).map(|s| layout::ActorSlot::ACTOR.read(s)))
        .filter(|p| !p.is_null())
        .collect();
    let bodies = each(mem, ptrs.iter().map(|p| (p.addr(), BODY)).collect())?;
    let bodies: Vec<_> = (ptrs.into_iter().zip(bodies))
        .filter_map(|(at, b)| Some((at, b?)))
        .filter(|(_, b)| layout::Actor::VTABLE.read(b) as u64 == main.at(main.build.vtables.player))
        .collect();
    // Each actor's name, placement hash and model pointer, in one round.
    let reads = (bodies.iter()).flat_map(|(_, b)| {
        [
            Some((layout::Actor::NAME.read(b).addr(), 64)),
            behind(layout::Actor::PLACEMENT.read(b), layout::Placement::HASH),
            behind(layout::Actor::COMPONENTS.read(b), layout::Components::MODEL),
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
            let ptr = |r: &Option<Vec<u8>>| r.as_ref().map(|v| quad(v, 0)).filter(|&p| p != 0);
            Some((
                at,
                b,
                cstr(name).into_owned(),
                // All ones marks a record no placement made.
                ptr(hash).filter(|&h| h != u64::MAX),
                ptr(model),
            ))
        })
        .collect();
    let masks = each_some(
        mem,
        (bodies.iter())
            .map(|(.., model)| model.map(|m| layout::Model::HIDDEN.span(m.into())))
            .collect(),
    )?;
    let actors = bodies
        .into_iter()
        .zip(masks)
        .map(|((at, b, name, hash, model), mask)| Actor {
            at: at.addr(),
            name,
            pos: layout::Actor::POSITION.read(&b),
            hash,
            model,
            hidden: mask.map_or(Hidden::Shown, |m| Hidden::of(m[0])),
        });
    Ok(actors.collect())
}

/// Whether an actor of this name is Link, at either age.
pub fn is_link(name: &str) -> bool {
    [actor::PLAYER_CHILD, actor::PLAYER_ADULT]
        .iter()
        .any(|link| name == link.get())
}

/// Where `field` is behind the pointer `of`, unless that's null.
fn behind<T, V: Plain>(of: At<T>, field: Field<T, V>) -> Option<(u64, usize)> {
    (!of.is_null()).then(|| field.span(of))
}

/// An actor's position and the rotation after it, row by row: twelve
/// floats from its position on. The camera's look is minus the third
/// column (`dev aim`).
pub fn pose(mem: &impl Memory, at: u64) -> Result<[f32; 12]> {
    mem.get(at.into(), layout::Actor::POSE)
}

/// An actor found by a walk, to read again without one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    at: At<layout::Actor>,
    /// Where its name is: another actor in its place has its own.
    name: At<layout::Text>,
}

/// The actors at `all`, to read again.
pub fn held<const N: usize>(mem: &impl Memory, all: [u64; N]) -> Result<[Held; N]> {
    let names = mem.read_many(&all.map(|at| layout::Actor::NAME.span(at.into())))?;
    let mut names = names.into_iter();
    Ok(all.map(|at| Held {
        at: at.into(),
        name: At::new(names.next().map_or(0, |b| quad(&b, 0)) as usize),
    }))
}

/// Each of `all`'s [`pose`], in one request: `None` once any is gone.
pub fn poses<const N: usize>(
    mem: &impl Memory,
    main: Main,
    all: [Held; N],
) -> Result<Option<[[f32; 12]; N]>> {
    let ranges = all.map(|a| (a.at.addr(), BODY));
    let Some(bodies) = or_none(mem.read_many(&ranges))? else {
        return Ok(None);
    };
    let there = |(a, b): (&Held, &Vec<u8>)| {
        layout::Actor::VTABLE.read(b) as u64 == main.at(main.build.vtables.player)
            && layout::Actor::NAME.read(b) == a.name
    };
    if bodies.len() != N || !all.iter().zip(&bodies).all(there) {
        return Ok(None);
    }
    Ok(Some(std::array::from_fn(|i| {
        layout::Actor::POSE.read(&bodies[i])
    })))
}

/// Hide `actor`'s model, or show it again: our bit in its hide mask, so a
/// hide of the game's own stays as it is.
pub fn hide(mem: &impl Memory, actor: &Actor, on: bool) -> Result<()> {
    let model = (actor.model).with_context(|| format!("{} has no model to hide", actor.name))?;
    let model: At<layout::Model> = model.into();
    let mask = mem.get(model, layout::Model::HIDDEN)?;
    let now = if on { mask | OURS } else { mask & !OURS };
    if now == mask {
        return Ok(());
    }
    mem.set(model, layout::Model::HIDDEN, now)?;
    if (mask == 0) != (now == 0) {
        let dirty = mem.get(model, layout::Model::DIRTY)?;
        mem.set(model, layout::Model::DIRTY, dirty | 1)?;
    }
    Ok(())
}

impl Actor {
    /// The actor's Life, if it has one: the pointer in its component block
    /// that follows the actor's own and leads to a Life of the actor's.
    pub fn life(&self, mem: &impl Memory, main: Main) -> Result<Option<Life>> {
        let block = mem.get(self.at.into(), layout::Actor::COMPONENTS)?;
        let Some(raw) = or_none(mem.read(block.addr(), BLOCK_LEN))? else {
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
        let heads = each(
            mem,
            picks
                .iter()
                .map(|&p| (p, layout::Life::MOST.end()))
                .collect(),
        )?;
        // Some kinds (ReDeads, Gibdos) have a Life of their own kind, with
        // its own vtable: any component of the actor's whose Life and
        // MaxLife entries share a vtable is one, a plain Life first.
        let lives = picks.into_iter().zip(heads).filter_map(|(at, head)| {
            let head = head?;
            let entry = layout::Life::ENTRY.read(&head);
            let ours = layout::Life::OWNER.read(&head).addr() == self.at
                && entry != 0
                && entry == layout::Life::MOST_ENTRY.read(&head);
            let life = Life {
                at,
                left: layout::Life::LEFT.read(&head),
                most: layout::Life::MOST.read(&head),
            };
            let vtable = layout::Life::VTABLE.read(&head) as u64;
            ours.then_some((vtable != main.at(main.build.vtables.life), life))
        });
        Ok(lives
            .min_by_key(|&(other_kind, _)| other_kind)
            .map(|(_, life)| life))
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
    use oot_api::Placement;

    use super::*;
    use crate::live::tests::Fake;
    use crate::live::{OutOfTime, PATIENCE, Unanswered, is_final};
    use zootr_game::game::Release;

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

    /// The fakes' actor table, and slot `n` of it.
    const TABLE: At<layout::ActorTable> = At::new(0x2000_0000);
    fn slot(n: usize) -> At<layout::ActorSlot> {
        TABLE.within(layout::ActorTable::SLOTS).nth(n)
    }

    /// A game whose table holds `actors`, over `heap`'s bytes from
    /// [`HEAP`] on.
    fn table(main: Main, actors: &[At<layout::Actor>], heap: usize) -> Fake {
        let statics = [actors.len() as u64, TABLE.addr()].map(u64::to_le_bytes);
        let end = slot(actors.len()).0 - TABLE.0;
        let mem = Fake::new(vec![
            (capacity(main), statics.concat()),
            (TABLE.addr(), vec![0; end]),
            (HEAP as u64, vec![0; heap]),
        ]);
        for (n, &a) in actors.iter().enumerate() {
            mem.set(slot(n), layout::ActorSlot::ACTOR, a).unwrap();
        }
        mem
    }

    const HEAP: usize = 0x3000_0000;

    /// A game holding an enemy, a rock and a freed slot, the enemy's Life
    /// and the enemy's model.
    fn fake(main: Main) -> (Fake, u64, At<layout::Model>) {
        use layout::{Actor, Components, Life, Placement};
        let at = |off| HEAP + off;
        let [thief, gone, rock] = [0, 0x2000, 0x1000].map(|o| At::<Actor>::new(at(o)));
        let parts: At<Components> = At::new(at(0x3000));
        let [life, decoy, other] = [0xb000, 0xb100, 0xb180].map(|o| At::<Life>::new(at(o)));
        let mem = table(main, &[thief, gone, rock], 0xc000);
        let code = |v| main.at(v) as usize;
        for (k, (a, name)) in [(thief, "Enemy_Fake"), (rock, "Obj_FakeRock")]
            .into_iter()
            .enumerate()
        {
            let text = At::new(at(0x800 + k * 0x40));
            (mem.set(a, Actor::VTABLE, code(main.build.vtables.player))).unwrap();
            mem.set(a, Actor::NAME, text).unwrap();
            mem.write(text.addr(), name.as_bytes()).unwrap();
            mem.set(a, Actor::POSITION, [1.5, 0.0, 0.0]).unwrap();
        }
        mem.set(thief, Actor::COMPONENTS, parts).unwrap();
        // A freed slot keeps its pointer but not its vtable.
        mem.set(gone, Actor::VTABLE, 7).unwrap();
        // The parts name a decoy (another actor's Life) and a component of
        // the thief's that isn't a Life before the real one.
        for (o, p) in [(0x10, decoy), (0x20, other), (0x40, life)] {
            let pair = [thief.addr(), p.addr()].map(u64::to_le_bytes).concat();
            mem.write(parts.addr() + o, &pair).unwrap();
        }
        let base = main.base as usize;
        mem.set(other, Life::VTABLE, base + 0x50).unwrap();
        mem.set(other, Life::OWNER, thief).unwrap();
        mem.set(other, Life::ENTRY, base + 0x60).unwrap();
        mem.set(other, Life::MOST_ENTRY, base + 0x70).unwrap();
        for (p, owner) in [(life, thief), (decoy, rock)] {
            (mem.set(p, Life::VTABLE, code(main.build.vtables.life))).unwrap();
            mem.set(p, Life::OWNER, owner).unwrap();
            for entry in [Life::ENTRY, Life::MOST_ENTRY] {
                mem.set(p, entry, base + 0x40).unwrap();
            }
            for health in [Life::LEFT, Life::MOST] {
                mem.set(p, health, 18).unwrap();
            }
        }
        // The enemy came from a placement and has a model. The rock has
        // neither: its record holds no placement's hash, as a system
        // actor's or a held item's does.
        for (a, record, hash) in [(thief, 0xb200, HASHED), (rock, 0xb300, u64::MAX)] {
            let record = At::new(at(record));
            mem.set(a, Actor::PLACEMENT, record).unwrap();
            mem.set(record, Placement::HASH, hash).unwrap();
        }
        let model = At::new(at(0xb400));
        mem.set(parts, Components::MODEL, model).unwrap();
        (mem, life.addr(), model)
    }

    const HASHED: u64 = Placement::KFLinksHouseBed.hash();

    /// The model's hide mask and dirty bit.
    fn marks(mem: &Fake, model: At<layout::Model>) -> (u8, u8) {
        let get = |field| mem.get(model, field).unwrap();
        (get(layout::Model::HIDDEN), get(layout::Model::DIRTY))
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
        assert_eq!(got.left_at(), life + 0x18);
        assert_eq!(found[1].life(&mem, main).unwrap(), None);
        assert_eq!(
            (found[0].hash, found[0].model),
            (Some(HASHED), Some(model.addr()))
        );
        assert_eq!((found[1].hash, found[1].model), (None, None));
        assert_eq!(found[0].hidden, Hidden::Shown);
        assert!(hide(&mem, &found[1], true).is_err());
    }

    /// Counts the requests made of the fake.
    struct Counts(Fake, std::cell::Cell<usize>);

    impl Memory for Counts {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            self.1.set(self.1.get() + 1);
            self.0.read(at, len)
        }

        fn read_many(&self, ranges: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
            self.1.set(self.1.get() + 1);
            self.0.read_many(ranges)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.0.write(at, data)
        }
    }

    #[test]
    fn the_walk_makes_six_requests_however_many_actors() {
        // The table, how many slots, the slots, then a round each for the
        // actors, what's behind them and their models' masks.
        let mem = Counts(fake(v111()).0, Default::default());
        assert_eq!(actors(&mem, v111()).unwrap().len(), 2);
        assert_eq!(mem.1.get(), 6);
    }

    #[test]
    fn a_held_actor_is_read_in_one_request_until_its_gone() {
        let main = v111();
        let (mem, ..) = fake(main);
        let [thief, _, rock] = [0, 0x2000, 0x1000].map(|o| (HEAP + o) as u64);
        let both = held(&mem, [thief, rock]).unwrap();
        mem.set(rock.into(), layout::Actor::POSITION, [4.0, 5.0, 6.0])
            .unwrap();
        let read = || poses(&mem, main, both).unwrap();
        let [first, second] = read().unwrap();
        assert_eq!(first[..3], [1.5, 0.0, 0.0]);
        assert_eq!(second[..3], [4.0, 5.0, 6.0]);
        // Another actor in its place, then none.
        let name = mem.get(rock.into(), layout::Actor::NAME).unwrap();
        mem.set(rock.into(), layout::Actor::NAME, At::new(HEAP))
            .unwrap();
        assert_eq!(read(), None);
        mem.set(rock.into(), layout::Actor::NAME, name).unwrap();
        assert!(read().is_some());
        mem.set(rock.into(), layout::Actor::VTABLE, 7).unwrap();
        assert_eq!(read(), None);
        // Its memory gone too.
        let far = Held {
            at: At::new(0x10),
            ..both[0]
        };
        assert_eq!(poses(&mem, main, [far]).unwrap(), None);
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
        assert_eq!(marks(&mem, model), (OURS, 1));
        assert_eq!(hidden(), Hidden::Ours);
        // The game hides it too: showing it leaves the game's bit, and the
        // mask never crossed zero, so nothing is marked.
        mem.set(model, layout::Model::HIDDEN, OURS | 4).unwrap();
        mem.set(model, layout::Model::DIRTY, 0).unwrap();
        hide(&mem, &thief, false).unwrap();
        assert_eq!(marks(&mem, model), (4, 0));
        assert_eq!(hidden(), Hidden::Game);
        mem.set(model, layout::Model::HIDDEN, 0).unwrap();
        hide(&mem, &thief, false).unwrap();
        assert_eq!(marks(&mem, model), (0, 0));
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
        let block = mem.get(thief.at.into(), layout::Actor::COMPONENTS).unwrap();
        let err = thief
            .life(&Late(mem, vec![block.addr()]), v111())
            .unwrap_err();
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
        let actors_at: Vec<_> = (0..8).map(|k| At::new(HEAP + k * 0x1000)).collect();
        let game = table(v111(), &actors_at, 0);
        let mem = Stops(game, Default::default(), Default::default());
        let err = actors(&mem, v111()).unwrap_err();
        assert!(is_final(&err), "{err:#}");
        assert_eq!(mem.2.get(), 1);
    }

    #[test]
    fn an_actor_that_cant_be_read_is_skipped() {
        let (mem, _, _) = fake(v111());
        // The freed slot's pointer now leads nowhere.
        let nowhere = At::new(0xdead_0000);
        (mem.set(slot(1), layout::ActorSlot::ACTOR, nowhere)).unwrap();
        let found = actors(&mem, v111()).unwrap();
        let named: Vec<_> = found.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(named, ["Enemy_Fake", "Obj_FakeRock"]);
    }
}
