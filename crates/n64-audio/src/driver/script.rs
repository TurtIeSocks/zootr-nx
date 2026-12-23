//! A script's place and stack, its reads, and the control flow every
//! script kind shares: calls, loops, jumps, branches on its value, delays.

use anyhow::{Context, Result, bail, ensure};

/// The control flow opcodes run from here to the last.
pub const FLOW_FIRST: u8 = 0xF2;
const RBLTZ: u8 = 0xF2;
const RBEQZ: u8 = 0xF3;
const RJUMP: u8 = 0xF4;
const BGEZ: u8 = 0xF5;
const BREAK: u8 = 0xF6;
const LOOPEND: u8 = 0xF7;
const LOOP: u8 = 0xF8;
const BLTZ: u8 = 0xF9;
const BEQZ: u8 = 0xFA;
const JUMP: u8 = 0xFB;
const CALL: u8 = 0xFC;
const DELAY: u8 = 0xFD;
const DELAY1: u8 = 0xFE;
const END: u8 = 0xFF;

/// What a flow opcode asks of its script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Read on.
    Next,
    /// Wait this many ticks.
    Wait(u16),
    /// The script is over.
    End,
}

/// A script's state: where it reads, its call and loop stack, and the
/// value its branches test.
#[derive(Clone, Debug, Default)]
pub struct Script {
    pub pc: usize,
    stack: [usize; 4],
    loops: [u8; 4],
    pub depth: u8,
    pub value: i8,
}

impl Script {
    pub fn at(pc: usize) -> Script {
        Script {
            pc,
            ..Script::default()
        }
    }

    pub fn u8(&mut self, data: &[u8]) -> Result<u8> {
        let b = *data
            .get(self.pc)
            .with_context(|| format!("a script read past its data at {:#x}", self.pc))?;
        self.pc += 1;
        Ok(b)
    }

    pub fn s16(&mut self, data: &[u8]) -> Result<i16> {
        let hi = self.u8(data)?;
        Ok(i16::from_be_bytes([hi, self.u8(data)?]))
    }

    /// One byte, or two when the first's top bit is set (its low seven
    /// the high byte).
    pub fn compressed(&mut self, data: &[u8]) -> Result<u16> {
        let first = u16::from(self.u8(data)?);
        if first & 0x80 == 0 {
            return Ok(first);
        }
        Ok(((first << 8) & 0x7F00) | u16::from(self.u8(data)?))
    }

    /// Pushes the place to come back to.
    pub fn push(&mut self, back: usize) -> Result<()> {
        let depth = usize::from(self.depth);
        if depth >= self.stack.len() {
            bail!("a script nested past four calls at {:#x}", self.pc);
        }
        self.stack[depth] = back;
        self.depth += 1;
        Ok(())
    }

    /// A flow opcode's argument: one byte or two, by the opcode's shape.
    pub fn flow_arg(&mut self, data: &[u8], shape: u8) -> Result<u16> {
        if shape & 3 != 1 {
            return Ok(0);
        }
        if shape & 0x80 == 0 {
            Ok(u16::from(self.u8(data)?))
        } else {
            Ok(self.s16(data)? as u16)
        }
    }

    /// Runs flow opcode `cmd` with its argument.
    pub fn flow(&mut self, data: &[u8], cmd: u8, arg: u16) -> Result<Flow> {
        let top = |s: &Script| usize::from(s.depth).checked_sub(1);
        match cmd {
            END => {
                let Some(d) = top(self) else {
                    return Ok(Flow::End);
                };
                self.depth -= 1;
                self.pc = self.stack[d];
            }
            DELAY => return Ok(Flow::Wait(self.compressed(data)?)),
            DELAY1 => return Ok(Flow::Wait(1)),
            CALL => {
                self.push(self.pc)?;
                self.pc = usize::from(arg);
            }
            LOOP => {
                let depth = usize::from(self.depth);
                if depth >= self.loops.len() {
                    bail!("a script nested past four loops at {:#x}", self.pc);
                }
                self.loops[depth] = arg as u8;
                self.push(self.pc)?;
            }
            LOOPEND => {
                let d = top(self).context("a loop's end outside a loop")?;
                self.loops[d] = self.loops[d].wrapping_sub(1);
                if self.loops[d] != 0 {
                    self.pc = self.stack[d];
                } else {
                    self.depth -= 1;
                }
            }
            BREAK => {
                top(self).context("a break outside a loop")?;
                self.depth -= 1;
            }
            BGEZ | BLTZ | BEQZ | JUMP => {
                let skip = (cmd == BEQZ && self.value != 0)
                    || (cmd == BLTZ && self.value >= 0)
                    || (cmd == BGEZ && self.value < 0);
                if !skip {
                    self.pc = usize::from(arg);
                }
            }
            RBLTZ | RBEQZ | RJUMP => {
                let skip = (cmd == RBEQZ && self.value != 0) || (cmd == RBLTZ && self.value >= 0);
                if !skip {
                    self.pc = self.pc.wrapping_add_signed(isize::from(arg as u8 as i8));
                }
            }
            _ => bail!("{cmd:#04x} isn't a flow opcode"),
        }
        Ok(Flow::Next)
    }
}

/// Whether `cmd` is a jump back to before where it was read: the loop of
/// a song, for the first player's script.
pub fn jumps_back(cmd: u8, from: usize, to: usize) -> bool {
    cmd == JUMP && to < from
}

/// The byte at `at`, or an error past the data.
pub fn at_u8(data: &[u8], at: usize) -> Result<u8> {
    data.get(at)
        .copied()
        .with_context(|| format!("a sequence read past its data at {at:#x}"))
}

/// The two bytes of a sequence's data at `at`.
pub fn at_u16(data: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_be_bytes([at_u8(data, at)?, at_u8(data, at + 1)?]))
}

/// The two bytes at `at`, or 0 past the data's end: a filter's tap, an
/// envelope's point.
pub fn half_or_0(data: &[u8], at: usize) -> i16 {
    data.get(at..at + 2)
        .map_or(0, |b| i16::from_be_bytes([b[0], b[1]]))
}

/// Writes `bytes` over a sequence's data, as a script may.
pub fn write_at(data: &mut [u8], at: usize, bytes: &[u8]) -> Result<()> {
    data.get_mut(at..at + bytes.len())
        .context("a sequence write past its data")?
        .copy_from_slice(bytes);
    Ok(())
}

/// `n` as one of the eight ports a player or a channel is steered by.
pub fn port(n: usize) -> Result<usize> {
    ensure!(n < 8, "port {n} past the eight");
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compressed_number_takes_a_second_byte_on_its_top_bit() {
        let mut s = Script::default();
        assert_eq!(s.compressed(&[0x7F]).unwrap(), 0x7F);
        let mut s = Script::default();
        assert_eq!(s.compressed(&[0x81, 0x02]).unwrap(), 0x102);
        assert_eq!(s.pc, 2);
    }

    #[test]
    fn calls_loops_and_branches_move_the_script() {
        let data = [0u8; 0x40];
        let mut s = Script::at(0x10);
        assert_eq!(s.flow(&data, CALL, 0x30).unwrap(), Flow::Next);
        assert_eq!((s.pc, s.depth), (0x30, 1));
        assert_eq!(s.flow(&data, END, 0).unwrap(), Flow::Next);
        assert_eq!((s.pc, s.depth), (0x10, 0));
        assert_eq!(s.flow(&data, END, 0).unwrap(), Flow::End);

        s.flow(&data, LOOP, 2).unwrap();
        s.pc = 0x20;
        s.flow(&data, LOOPEND, 0).unwrap();
        assert_eq!((s.pc, s.depth), (0x10, 1));
        s.flow(&data, LOOPEND, 0).unwrap();
        assert_eq!(s.depth, 0, "the second pass ends the loop");

        s.value = 1;
        s.flow(&data, BEQZ, 0x3F).unwrap();
        assert_eq!(s.pc, 0x10, "a value not zero doesn't branch");
        s.flow(&data, RJUMP, 0xFE).unwrap();
        assert_eq!(s.pc, 0x0E, "a relative jump counts back");
    }

    #[test]
    fn data_is_read_and_written_only_where_there_is_some() {
        let mut data = [1, 2, 3];
        assert_eq!(at_u16(&data, 1).unwrap(), 0x203);
        assert!(at_u16(&data, 2).is_err());
        assert_eq!((half_or_0(&data, 0), half_or_0(&data, 2)), (0x102, 0));
        write_at(&mut data, 1, &[8, 9]).unwrap();
        assert!(write_at(&mut data, 2, &[8, 9]).is_err());
        assert_eq!(data, [1, 8, 9]);
    }
}
