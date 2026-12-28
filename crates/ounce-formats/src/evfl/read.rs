//! Reading a flow from its file's bytes, and moving a link in them.

use anyhow::{Context, Result, bail, ensure};

use super::{
    ACTOR_LEN, Actor, ENTRY_MAIN, ENTRY_POINT_LEN, EVENT_LEN, EntryPoint, Event, EventKind,
    Flowchart, Link, MAGIC, NONE, Params, VAR_LEN, VERSION, Value, ev,
};
use crate::reader::Reader;

/// How deep containers may nest, so a container that holds itself fails
/// to parse instead of overflowing the stack.
const MAX_DEPTH: usize = 32;

impl Reader<'_> {
    fn index(&self, at: usize) -> Result<Option<u16>> {
        Ok(Some(self.u16(at)?).filter(|&i| i != NONE))
    }

    fn string(&self, at: usize) -> Result<String> {
        let len = self.u16(at)? as usize;
        Ok(std::str::from_utf8(self.bytes(at + 2, len)?)?.to_owned())
    }
    /// The string a pointer at `at` points to.
    pub(super) fn string_at(&self, at: usize) -> Result<String> {
        self.string(self.ptr(at)?)
    }
    fn words<T>(&self, at: usize, n: usize, f: impl Fn(u32) -> T) -> Result<Vec<T>> {
        (0..n).map(|i| Ok(f(self.u32(at + i * 4)?))).collect()
    }
    fn u16s(&self, at: usize, n: usize) -> Result<Vec<u16>> {
        (0..n).map(|i| self.u16(at + i * 2)).collect()
    }

    /// Names in a `DIC ` radix tree, in item order. Entry 0 is the root.
    fn dict(&self, at: usize) -> Result<Vec<String>> {
        ensure!(self.bytes(at, 4)? == b"DIC ", "no DIC at {at:#x}");
        let n = self.u32(at + 4)? as usize;
        (1..=n)
            .map(|i| self.string_at(at + 8 + i * 16 + 8))
            .collect()
    }

    fn params(&self, at: usize) -> Result<Params> {
        if at == 0 {
            return Ok(Vec::new());
        }
        match self.value(at, 0)? {
            Value::Container(p) => Ok(p),
            v => bail!("params at {at:#x} are a {v:?}, not a container"),
        }
    }

    fn value(&self, at: usize, depth: usize) -> Result<Value> {
        ensure!(depth < MAX_DEPTH, "containers nest too deep at {at:#x}");
        let kind = self.u8(at)?;
        let n = self.u16(at + 2)? as usize;
        let data = at + 0x10;
        Ok(match kind {
            0 => Value::Argument(self.string_at(data)?),
            1 => {
                let names = self.dict(self.ptr(at + 8)?)?;
                ensure!(
                    names.len() == n,
                    "container at {at:#x}: {n} items, {} names",
                    names.len()
                );
                let items = (0..n)
                    .map(|i| self.value(self.ptr(data + i * 8)?, depth + 1))
                    .collect::<Result<Vec<_>>>()?;
                Value::Container(names.into_iter().zip(items).collect())
            }
            2 | 7 => Value::Int(self.words(data, n, |w| w as i32)?),
            // True is stored as 0x80000001.
            3 | 8 => Value::Bool(self.words(data, n, |w| w & 1 == 1)?),
            4 | 9 => Value::Float(self.words(data, n, f32::from_bits)?),
            5 | 10 => Value::String(
                (0..n)
                    .map(|i| self.string_at(data + i * 8))
                    .collect::<Result<_>>()?,
            ),
            12 => Value::ActorId {
                name: self.string_at(data)?,
                secondary: self.string_at(data + 8)?,
            },
            k => bail!("unsupported value type {k} at {at:#x}"),
        })
    }

    fn actor(&self, at: usize) -> Result<Actor> {
        let names = |list: usize, n: usize| -> Result<Vec<String>> {
            (0..n).map(|i| self.string_at(list + i * 8)).collect()
        };
        Ok(Actor {
            name: self.string_at(at)?,
            secondary_name: self.string_at(at + 8)?,
            argument: self.string_at(at + 0x10)?,
            argument_entry: self.index(at + 0x34)?,
            actions: names(self.ptr(at + 0x18)?, self.u16(at + 0x30)? as usize)?,
            queries: names(self.ptr(at + 0x20)?, self.u16(at + 0x32)? as usize)?,
            params: self.params(self.ptr(at + 0x28)?)?,
        })
    }

    fn entry_point(&self, at: usize, name: String) -> Result<EntryPoint> {
        let vars = match self.ptr(at + 8)? {
            0 => Vec::new(),
            dic => {
                let list = self.ptr(at + 0x10)?;
                (0..)
                    .zip(self.dict(dic)?)
                    .map(|(i, n)| Ok((n, self.bytes(list + i * VAR_LEN, VAR_LEN)?.try_into()?)))
                    .collect::<Result<_>>()?
            }
        };
        Ok(EntryPoint {
            name,
            main: self.index(at + ENTRY_MAIN)?,
            vars,
        })
    }

    /// The `STR ` pool: a count that leaves out the empty string heading it.
    fn pool(&self, at: usize) -> Result<Vec<String>> {
        ensure!(self.bytes(at, 4)? == b"STR ", "no string pool at {at:#x}");
        let mut next = at + 0x14;
        (0..=self.u32(at + 0x10)?)
            .map(|_| {
                let s = self.string(next)?;
                next = (next + 3 + s.len()).next_multiple_of(2);
                Ok(s)
            })
            .collect()
    }

    /// A switch's `(value, event)` pairs.
    fn cases(&self, event: usize) -> Result<Vec<(u32, u16)>> {
        let (n, list) = (
            self.u16(event + ev::COUNT)? as usize,
            self.ptr(event + ev::CASES)?,
        );
        (0..n)
            .map(|i| Ok((self.u32(list + i * 8)?, self.u16(list + i * 8 + 4)?)))
            .collect()
    }

    fn event(&self, at: usize) -> Result<Event> {
        let params = || self.params(self.ptr(at + ev::PARAMS)?);
        let kind = match self.u8(at + ev::KIND)? {
            ev::ACTION => EventKind::Action {
                next: self.index(at + ev::NEXT)?,
                actor: self.u16(at + ev::ACTOR)?,
                action: self.u16(at + ev::CALL)?,
                params: params()?,
            },
            ev::SWITCH => EventKind::Switch {
                actor: self.u16(at + ev::ACTOR)?,
                query: self.u16(at + ev::CALL)?,
                params: params()?,
                cases: self.cases(at)?,
            },
            ev::FORK => EventKind::Fork {
                join: self.u16(at + ev::JOIN)?,
                branches: self.u16s(
                    self.ptr(at + ev::BRANCHES)?,
                    self.u16(at + ev::COUNT)? as usize,
                )?,
            },
            ev::JOIN_KIND => EventKind::Join {
                next: self.index(at + ev::NEXT)?,
            },
            ev::SUB_FLOW => EventKind::SubFlow {
                next: self.index(at + ev::NEXT)?,
                params: params()?,
                flowchart: self.string_at(at + ev::SUB_FLOWCHART)?,
                entry_point: self.string_at(at + ev::SUB_ENTRY)?,
            },
            ev::SUB_FLOW_SWITCH => EventKind::SubFlowSwitch {
                params: params()?,
                cases: self.cases(at)?,
                flowchart: self.string_at(at + ev::SWITCH_FLOWCHART)?,
                entry_point: self.string_at(at + ev::SWITCH_ENTRY)?,
            },
            ev::RETURN => EventKind::Return {
                code: self.u32(at + ev::CODE)?,
            },
            k => bail!("unknown event type {k} at {at:#x}"),
        };
        Ok(Event {
            name: self.string_at(at)?,
            kind,
        })
    }
}

impl Flowchart {
    /// `None` for a file that only holds a timeline (cutscene tracks).
    pub fn parse(data: &[u8]) -> Result<Option<Self>> {
        let r = Reader(data);
        let Some(t) = tables(&r)? else {
            return Ok(None);
        };
        let actors = r.ptr(t.fc + 0x28)?;

        let flow = Flowchart {
            name: r.string_at(t.fc + 0x20)?,
            actors: (0..r.u16(t.fc + 0x10)? as usize)
                .map(|i| r.actor(actors + i * ACTOR_LEN))
                .collect::<Result<_>>()?,
            events: (0..t.event_count)
                .map(|i| r.event(t.events + i * EVENT_LEN))
                .collect::<Result<_>>()?,
            entry_points: r
                .dict(r.ptr(t.fc + 0x38)?)?
                .into_iter()
                .enumerate()
                .map(|(i, name)| r.entry_point(t.entry_points + i * ENTRY_POINT_LEN, name))
                .collect::<Result<_>>()?,
            pool: r.pool(t.fc + r.u32(t.fc + 4)? as usize)?,
        };
        ensure!(
            flow.entry_points.len() == t.entry_point_count,
            "entry point count disagrees with its dictionary"
        );
        flow.check()?;
        Ok(Some(flow))
    }

    /// Event `e`'s calls and targets must land on a real actor and event.
    fn check_event(&self, e: u16) -> Result<()> {
        let call = |actor: u16, n: u16, list: fn(&Actor) -> &Vec<String>, what: &str| {
            let a = self
                .actors
                .get(actor as usize)
                .context("actor index out of range")?;
            ensure!(
                (n as usize) < list(a).len(),
                "{what} index {n} out of range for {}",
                a.name
            );
            anyhow::Ok(())
        };
        let kind = &self.events[e as usize].kind;
        match *kind {
            EventKind::Action { actor, action, .. } => {
                call(actor, action, |a| &a.actions, "action")?
            }
            EventKind::Switch { actor, query, .. } => call(actor, query, |a| &a.queries, "query")?,
            _ => {}
        }
        kind.targets(e)
            .try_for_each(|(_, to)| self.check_target(to))
    }

    /// Every index the events hold must land on a real event or actor.
    fn check(&self) -> Result<()> {
        for (i, e) in (0u16..).zip(&self.events) {
            self.check_event(i)
                .with_context(|| format!("event {i} ({})", e.name))?;
        }
        for ep in &self.entry_points {
            ep.main
                .map_or(Ok(()), |to| self.check_target(to))
                .with_context(|| format!("entry point {}", ep.name))?;
        }
        Ok(())
    }
}

struct Tables {
    fc: usize,
    events: usize,
    event_count: usize,
    entry_points: usize,
    entry_point_count: usize,
}

/// Where the flowchart's tables start; `None` for a timeline.
fn tables(r: &Reader) -> Result<Option<Tables>> {
    ensure!(r.bytes(0, 8)? == MAGIC, "not a BFEVFL");
    ensure!(
        r.bytes(8, 4)? == VERSION,
        "BFEVFL version {:?}",
        r.bytes(8, 4)?
    );
    match r.u16(0x20)? {
        0 => return Ok(None),
        1 => {}
        n => bail!("expected one flowchart, found {n}"),
    }
    let fc = r.ptr(r.ptr(0x28)?)?;
    ensure!(r.bytes(fc, 4)? == b"EVFL", "no EVFL at {fc:#x}");
    Ok(Some(Tables {
        fc,
        events: r.ptr(fc + 0x30)?,
        event_count: r.u16(fc + 0x16)? as usize,
        entry_points: r.ptr(fc + 0x40)?,
        entry_point_count: r.u16(fc + 0x18)? as usize,
    }))
}

/// Point `link` at event `to`, in the file's own bytes. `None` ends the flow
/// there, which only an entry point or a `next` can do.
pub fn relink(data: &mut [u8], link: Link, to: Option<u16>) -> Result<()> {
    let r = Reader(data);
    let t = tables(&r)?.context("a timeline has no events")?;
    let event = |e: u16| -> Result<usize> {
        ensure!((e as usize) < t.event_count, "no event {e}");
        Ok(t.events + e as usize * EVENT_LEN)
    };
    if let Some(to) = to {
        event(to)?;
    }
    let at = match link {
        Link::Entry(i) => {
            ensure!(i < t.entry_point_count, "no entry point {i}");
            t.entry_points + i * ENTRY_POINT_LEN + ENTRY_MAIN
        }
        Link::Next(e) => {
            let e_at = event(e)?;
            ensure!(
                matches!(
                    r.u8(e_at + ev::KIND)?,
                    ev::ACTION | ev::JOIN_KIND | ev::SUB_FLOW
                ),
                "event {e} has no next"
            );
            e_at + ev::NEXT
        }
        Link::Branch(e, n) => {
            let e_at = event(e)?;
            ensure!(to.is_some(), "event {e} can't end the flow from a branch");
            ensure!(
                n < r.u16(e_at + ev::COUNT)? as usize,
                "event {e} has no branch {n}"
            );
            match r.u8(e_at + ev::KIND)? {
                ev::SWITCH | ev::SUB_FLOW_SWITCH => r.ptr(e_at + ev::CASES)? + n * 8 + 4,
                ev::FORK => r.ptr(e_at + ev::BRANCHES)? + n * 2,
                k => bail!("event {e} is type {k}, which has no branches"),
            }
        }
        Link::Join(e) => bail!("event {e} runs it as a fork's join"),
    };
    r.bytes(at, 2)?;
    data[at..at + 2].copy_from_slice(&to.unwrap_or(NONE).to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{reparse, sample};
    use super::*;

    #[test]
    fn written_flows_read_back_and_write_the_same_bytes() {
        let flow = sample();
        let bytes = flow.to_bytes();
        let back = reparse(&flow);
        assert_eq!(back.to_bytes(), bytes);
        assert_eq!(back.name, flow.name);
        assert_eq!(back.actors, flow.actors);
        assert_eq!(back.events, flow.events);
        assert_eq!(back.entry_points, flow.entry_points);
    }

    #[test]
    fn relink_edits_the_bytes_as_link_edits_the_flow() {
        let (mut flow, mut bytes) = (sample(), sample().to_bytes());
        for (link, to) in [
            (Link::Entry(1), Some(0)),
            (Link::Next(4), None),
            (Link::Branch(1, 1), Some(3)),
            (Link::Branch(2, 0), Some(6)),
        ] {
            flow.link(link, to).unwrap();
            relink(&mut bytes, link, to).unwrap();
        }
        let back = Flowchart::parse(&bytes).unwrap().unwrap();
        assert_eq!(back.events, flow.events);
        assert_eq!(back.entry_points, flow.entry_points);
    }

    #[test]
    fn relink_refuses_what_link_refuses() {
        let bytes = sample().to_bytes();
        for (link, to) in [
            (Link::Entry(2), Some(0)),
            (Link::Entry(0), Some(7)),
            (Link::Next(7), None),
            (Link::Next(1), Some(0)),
            (Link::Branch(1, 2), Some(0)),
            (Link::Branch(1, 0), None),
            (Link::Branch(9, 0), Some(0)),
            (Link::Join(2), Some(0)),
        ] {
            let mut edited = bytes.clone();
            assert!(relink(&mut edited, link, to).is_err(), "{link:?} {to:?}");
            assert_eq!(edited, bytes);
        }
    }

    #[test]
    fn a_container_that_holds_itself_fails_to_parse() {
        let mut bytes = sample().to_bytes();
        let r = Reader(&bytes);
        let t = tables(&r).unwrap().unwrap();
        // Event 0's params are a container; aim its first item back at it.
        let params = r.ptr(t.events + ev::PARAMS).unwrap();
        bytes[params + 0x10..params + 0x18].copy_from_slice(&(params as u64).to_le_bytes());
        assert!(Flowchart::parse(&bytes).is_err());
    }
}
