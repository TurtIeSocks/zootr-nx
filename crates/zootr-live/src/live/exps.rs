//! A BoolExp in the running game: its program, and what it works out now.
//! The game keeps no value for one, and a seed can change its program, so
//! it's read from the game and never from the dump.

use anyhow::{Context, Result, bail, ensure};

use zootr_game::gamedata::op;
use zootr_hook::layout::data::{Exp, GameData as Manager, Op, Table};
use zootr_hook::layout::{At, InRows};

use super::{Memory, bools, inline, manager, sized, word};

/// One op of a BoolExp's program: its kind, operand hash and value.
pub type ExpOp = (u8, u32, u32);

/// BoolExp `hash`'s program as the game holds it: its record's address and
/// each op.
pub fn exp_ops(mem: &impl Memory, global: u64, hash: u32) -> Result<Option<(u64, Vec<ExpOp>)>> {
    let exps = At::<Manager>::from(manager(mem, global)?).within(Manager::EXPS);
    let head = mem.read(exps.addr(), Table::SIZE)?;
    let (count, cap) = (
        Table::COUNT.read(&head),
        Table::MAP_SIZE.read(&head) as usize,
    );
    let map = mem.read(Table::MAP.read(&head).addr(), sized("BoolExp", cap * 8)?)?;
    let i = (map.as_chunks::<8>().0.iter())
        .find(|p| word(&p[..], 0) == hash && word(&p[..], 4) < count)
        .map(|p| word(&p[..], 4) as usize);
    let Some(i) = i else { return Ok(None) };
    let at = At::<Exp>::from(Table::ROWS.read(&head).addr()).nth(i);
    let record = mem.read(at.addr(), Exp::SIZE)?;
    let ops = mem.read(
        Exp::OPS.read(&record).addr(),
        sized("BoolExp", Exp::COUNT.read(&record) as usize * Op::SIZE)?,
    )?;
    let ops = (ops.as_chunks::<{ Op::SIZE }>().0.iter())
        .map(|o| (Op::KIND.read(o), Op::HASH.read(o), Op::VALUE.read(o)))
        .collect();
    Ok(Some((at.addr(), ops)))
}

/// How deep one BoolExp may read another.
const DEEP: usize = 8;

/// Whether each of `hashes` is true now: a Bool by its value, a BoolExp
/// worked out. Any other hash reads false.
pub fn flags(mem: &impl Memory, global: u64, hashes: &[u32]) -> Result<Vec<bool>> {
    flags_in(mem, global, hashes, DEEP)
}

fn flags_in(mem: &impl Memory, global: u64, hashes: &[u32], deep: usize) -> Result<Vec<bool>> {
    let set = bools(mem, global, hashes)?;
    (hashes.iter().zip(set))
        .map(|(&hash, set)| match inline(mem, global, hash)? {
            Some(_) => Ok(set),
            None => match exp_ops(mem, global, hash)? {
                Some((_, ops)) => {
                    works_out(mem, global, &ops, deep).with_context(|| format!("{hash:#010x}"))
                }
                None => Ok(false),
            },
        })
        .collect()
}

/// What `ops` work out now. An op no water's flag was seen to use is
/// refused, not guessed at.
fn works_out(mem: &impl Memory, global: u64, ops: &[ExpOp], deep: usize) -> Result<bool> {
    ensure!(deep > 0, "BoolExps read each other in a circle");
    let mut stack: Vec<bool> = Vec::new();
    // The Enum a constant comes next for.
    let mut compared = None;
    for &(kind, hash, _) in ops {
        let mut pop = || stack.pop().context("nothing left to work on");
        let on = match i64::from(kind) {
            op::BOOL | op::BOOL_EXP => flags_in(mem, global, &[hash], deep - 1)?[0],
            op::ENUM_EQUAL => {
                let (_, at, _) = inline(mem, global, hash)?
                    .with_context(|| format!("the game holds no Enum {hash:#010x}"))?;
                compared = Some(mem.u32(at)?);
                continue;
            }
            op::ENUM_CONSTANT => compared.take().context("a constant alone")? == hash,
            op::NOT => !pop()?,
            op::AND => pop()? & pop()?,
            op::OR => pop()? | pop()?,
            other => bail!("op {other} isn't worked out here"),
        };
        stack.push(on);
    }
    match stack[..] {
        [on] => Ok(on),
        _ => bail!("left {} values", stack.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Fake, entry, game, hash};
    use super::*;

    /// The kinds, as an [`Op`] keeps them.
    fn ops(ops: &[(i64, u32)]) -> Vec<ExpOp> {
        ops.iter().map(|&(k, h)| (k as u8, h, 0)).collect()
    }

    /// A game with a Bool that's on, one that's off, and an Enum at 0xbeef.
    fn held() -> Fake {
        let on = |b: u8| entry(0, &[(0x16, &[b])]);
        let step = entry(6, &[(0x1c, &0xbeefu32.to_le_bytes())]);
        game(&[(0, vec![on(1), on(0)]), (6, vec![step])], &[])
    }

    fn worked(program: &[(i64, u32)]) -> Result<bool> {
        works_out(&held(), 0x1000, &ops(program), DEEP)
    }

    #[test]
    fn a_program_works_out_by_what_the_game_holds() {
        let (on, off, step) = ((op::BOOL, hash(0, 0)), (op::BOOL, hash(0, 1)), hash(6, 0));
        let is = |value| [(op::ENUM_EQUAL, step), (op::ENUM_CONSTANT, value)];
        assert!(worked(&[on]).unwrap() && !worked(&[off]).unwrap());
        assert!(worked(&is(0xbeef)).unwrap() && !worked(&is(0xdead)).unwrap());
        assert!(worked(&[off, on, (op::OR, 0)]).unwrap());
        assert!(!worked(&[off, on, (op::AND, 0)]).unwrap());
        // A setting that opens a place for good: a flag or its opposite.
        assert!(worked(&[off, off, (op::NOT, 0), (op::OR, 0)]).unwrap());
    }

    #[test]
    fn a_program_it_cant_work_out_says_so() {
        for bad in [
            &[(op::NOT, 0)][..],
            &[(op::ENUM_GREATER, hash(6, 0))],
            &[(op::BOOL, hash(0, 0)), (op::BOOL, hash(0, 1))],
            &[],
        ] {
            assert!(worked(bad).is_err(), "{bad:?}");
        }
    }
}
