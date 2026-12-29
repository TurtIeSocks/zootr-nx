//! The hook's bytes run in unicorn over `main` as the Mac's game runs it,
//! or as the dump has it where that conversion isn't (the dump runner),
//! with the patch written in: no game, no turn. The memory beyond `main`
//! is fake, so these check what the hook does with the game's registers
//! and its own code, not the game's structures. Spec: hook unicorn tests
//! (private notes). Run with `cargo test -p zootr-patch --features emu --lib --
//! patch::emu`.

use std::ops::Range;

use unicorn_engine::{Arch, Mode, Prot, RegisterARM64 as R, Unicorn};
use zootr_hook::layout::chest::{Holder, HolderName, HolderSlot};
use zootr_hook::layout::data::{GameData, Kind, Table};
use zootr_hook::layout::menu::Status;
use zootr_hook::layout::{At, Field, Pointers, actor as layout};

use super::conversion::pc_main;
use super::*;
use crate::game::dumped_main;
use crate::port::arm;
use crate::settings::Percent;

/// Where `main` is mapped.
const BASE: u64 = 0x1000_0000;
/// The stack, its top, and a page of zeros each argument points into.
const STACK: u64 = 0x2000_0000;
const STACK_SIZE: u64 = 0x1_0000;
const SCRATCH: u64 = 0x3000_0000;
/// The return address a run ends on, a page of `brk`s.
const SENTINEL: u64 = 0x4000_0000;
/// What a stubbed game function returns in `x0`, distinct at every width.
const MARK: u64 = 0x0123_4567_89ab_cdef;
/// The Switch's system tick frequency.
const TICKS_PER_SECOND: u64 = 19_200_000;
/// Instructions a run may take before it counts as a loop.
const BUDGET: usize = 1_000_000;

/// The argument registers: `x0` to `x8` (`x8` the indirect result) and
/// `d0` to `d7`. A callee reads the first few of each.
const INTS: [R; 9] = [
    R::X0,
    R::X1,
    R::X2,
    R::X3,
    R::X4,
    R::X5,
    R::X6,
    R::X7,
    R::X8,
];
const FLOATS: [R; 8] = [R::D0, R::D1, R::D2, R::D3, R::D4, R::D5, R::D6, R::D7];

/// A pointer in a fake: where it is, and what it leads to.
const fn points<T, U>(of: At<T>, field: Field<T, At<U>>, to: At<U>) -> (u64, u64) {
    (of.within(field).addr(), to.addr())
}

/// The words that make `actor` Link, as the hook tells him from the rest:
/// his components, his player object and its resource, named `Player`.
fn link(
    h: &Hook,
    actor: At<layout::Actor>,
    parts: At<layout::Components>,
    player: At<layout::Player>,
    resource: At<layout::Resource>,
) -> [(u64, u64); 7] {
    let movement = player.within(layout::Player::MOVEMENT);
    [
        (
            actor.within(layout::Actor::VTABLE).addr(),
            at(h.build.vtables.player),
        ),
        points(actor, layout::Actor::COMPONENTS, parts),
        points(parts, layout::Components::MOVEMENT, movement),
        points(movement, layout::Movement::ACTOR, actor),
        (
            player.within(layout::Player::VTABLE).addr(),
            at(h.build.vtables.movement),
        ),
        points(player, layout::Player::RESOURCE, resource),
        (
            resource.within(layout::Resource::NAME).addr(),
            u64::from_le_bytes(*b"Player\0\0"),
        ),
    ]
}

/// The words of a fake GameData at `gd`, `cell` holding its address, whose
/// one filled table is `kind`'s: `count` rows at `rows`, found by `map`.
fn gamedata<V>(
    h: &Hook,
    [cell, gd, map, rows]: [u64; 4],
    kind: &Kind<V>,
    count: usize,
) -> [(u64, u64); 6] {
    let tables = At::<GameData>::from(gd).within(GameData::TABLES);
    let table = tables.nth(kind.0.0);
    [
        (at(h.build.got.gamedata.at()), cell),
        (cell, gd),
        (table.within(Table::COUNT).addr(), count as u64),
        points(table, Table::ROWS, rows.into()),
        points(table, Table::MAP, map.into()),
        (table.within(Table::MAP_SIZE).addr(), count as u64),
    ]
}

/// Where the row `i` of a `kind`'s at `rows` keeps its value.
fn value_at<V>(rows: u64, kind: &Kind<V>, i: usize) -> u64 {
    let (_, stride, value) = kind.0;
    rows + (i * stride + value) as u64
}

/// The words of a fake holder with one slot, whose name hashes to `name`.
fn one_slot(
    h: &Hook,
    (holder, names): (At<Holder>, At<HolderName>),
    (slots, slot): (At<Pointers<HolderSlot>>, At<HolderSlot>),
    name: u64,
) -> [(u64, u64); 8] {
    [
        points(holder, Holder::OWNER, holder.addr().into()),
        points(holder, Holder::NAMES, names),
        (holder.within(Holder::COUNT).addr(), 1),
        (names.within(HolderName::HASH).addr(), name),
        (names.within(HolderName::COUNT).addr(), 1),
        points(names, HolderName::SLOTS, slots),
        points(slots, Pointers::FIRST, slot),
        (
            slot.within(HolderSlot::VTABLE).addr(),
            at(h.build.vtables.slot),
        ),
    ]
}

/// What a call must leave as it found: `x18` the platform's, `x19` to
/// `x29`, `d8` to `d15` and `sp`.
const KEPT: [R; 21] = [
    R::X18,
    R::X19,
    R::X20,
    R::X21,
    R::X22,
    R::X23,
    R::X24,
    R::X25,
    R::X26,
    R::X27,
    R::X28,
    R::X29,
    R::D8,
    R::D9,
    R::D10,
    R::D11,
    R::D12,
    R::D13,
    R::D14,
    R::D15,
    R::SP,
];

/// How many integer and float arguments a game function reads, and the
/// bits of `x0` its result fills (0 for none).
#[derive(Clone, Copy)]
struct Reads(usize, usize, u32);

/// What each original a call site calls reads, from Ghidra's decompiler
/// (2026-11-23), or what the hook forwards where that is more: build
/// `b`'s functions.
fn reads(b: &Build, callee: u32) -> Reads {
    let (f, i) = (&b.funcs, &b.imports);
    match callee {
        // The event request's string setter: (request, key, value).
        c if c == f.setter.at() => Reads(3, 0, 0),
        // The drop reader: Ghidra sees two and no result, the hook
        // forwards four and a word.
        c if c == f.reader => Reads(4, 0, 64),
        // The child test: (link) -> a bool, which it cuts to bit 0 itself.
        c if c == f.childhood.at() => Reads(1, 0, 1),
        // The speed setter: (state, dir) and the speed in s0.
        c if c == f.run_setter.at() => Reads(2, 1, 0),
        // The pouch count: (manager, name, two flags) -> an int.
        c if c == f.count.at() => Reads(4, 0, 32),
        // The effect placer: (handle, &direction, &position) and the scale
        // in s0. The shelf doesn't read its result.
        c if c == f.place_effect.at() => Reads(3, 1, 0),
        // The ZR setter: (manager, age, kind, reason, flag), no result
        // read.
        c if c == f.zr_set.at() => Reads(5, 0, 0),
        // The catch's size read and a liftable's grade: (component) -> an
        // int.
        c if c == f.fish_size.at() || c == f.lift_target.at() => Reads(1, 0, 32),
        // A struct's Bool member: (manager, &answer, struct, hash), and
        // the hook forwards a word.
        c if c == f.member_bool.at() => Reads(4, 0, 64),
        // nn::hid::GetNpadStates' stubs: (states, count, id) -> an int.
        c if [i.npad_full, i.npad_handheld, i.npad_dual].contains(&c) => Reads(3, 0, 32),
        _ => panic!("what does {callee:#x} read?"),
    }
}

/// The machine, the hook it runs, and the dump's own word at each address
/// the patch changes.
struct Machine {
    uc: Unicorn<'static, Run>,
    h: &'static Hook,
    original: Vec<u8>,
}

/// Where the last run stopped outside the hook, if it did.
#[derive(Default)]
struct Run {
    start: u64,
    until: u64,
    left: Option<u64>,
}

fn at(offset: u32) -> u64 {
    BASE + u64::from(offset)
}

impl Machine {
    /// `h`'s build of `main` as the Mac game runs it, else as the dump
    /// has it, with its code patches and no table. `None` with neither, as
    /// on a hosted runner.
    fn new(h: &'static Hook) -> Option<Self> {
        let dumped = || dumped_main(h.release).map(|(_, main)| main.clone());
        let original = pc_main(h.release).or_else(dumped)?;
        let r = &h.build.regions;
        let mut uc =
            Unicorn::new_with_data(Arch::ARM64, Mode::LITTLE_ENDIAN, Run::default()).unwrap();
        let size = (original.len() as u64)
            .max(u64::from(r.list_end))
            .next_multiple_of(0x1000);
        uc.mem_map(BASE, size, Prot::ALL).unwrap();
        uc.mem_write(BASE, &original).unwrap();
        for p in h.code_patches().unwrap() {
            uc.mem_write(at(p.at), &p.bytes).unwrap();
        }
        uc.mem_map(STACK, STACK_SIZE, Prot::READ | Prot::WRITE)
            .unwrap();
        uc.mem_map(SCRATCH, 0x1_0000, Prot::READ | Prot::WRITE)
            .unwrap();
        uc.mem_map(SENTINEL, 0x1000, Prot::ALL).unwrap();
        uc.mem_write(SENTINEL, &[0x00, 0x00, 0x20, 0xd4].repeat(0x400))
            .unwrap();
        // Every instruction outside the hook's pieces is the game's: the
        // first one past the start stops the run, unless it's where the run
        // ends.
        let ours: Vec<Range<u32>> = r.rooms().iter().map(|r| r.at..r.end).collect();
        // The system tick's stubs answer as a clock would: a 30 fps frame
        // later each read, at the Switch's frequency.
        let (tick, frequency) = (at(h.build.imports.tick), at(h.build.imports.tick_frequency));
        let mut ticks = 0;
        uc.add_code_hook(BASE, at(r.text_end), move |uc, pc, _| {
            if pc == tick || pc == frequency {
                ticks += TICKS_PER_SECOND / 30;
                let value = if pc == tick { ticks } else { TICKS_PER_SECOND };
                let lr = uc.reg_read(R::X30).unwrap();
                uc.reg_write(R::X0, value).unwrap();
                uc.reg_write(R::PC, lr).unwrap();
                return;
            }
            let ours = ours.iter().any(|r| r.contains(&((pc - BASE) as u32)));
            let run = uc.get_data_mut();
            if !ours && pc != run.start && pc != run.until && run.left.is_none() {
                run.left = Some(pc);
                uc.emu_stop().unwrap();
            }
        })
        .unwrap();
        Some(Self { uc, h, original })
    }

    /// Writes a seed's table holding `spec` in the table's room, the known
    /// reach and the Bunny Hood's speed the ones a seed has by default.
    fn table(&mut self, spec: TableSpec) {
        let bytes = encode(&TableSpec {
            reach: KNOWN_REACH_MM,
            bunny: Percent::VANILLA.0.unsigned_abs(),
            ..spec
        });
        let room = at(self.h.build.regions.table);
        self.uc.mem_write(room, &bytes).unwrap();
    }

    /// Writes each `(address, value)` of `words`.
    fn write_words(&mut self, words: impl IntoIterator<Item = (u64, u64)>) {
        for (address, value) in words {
            self.uc.mem_write(address, &value.to_le_bytes()).unwrap();
        }
    }

    fn read64(&self, address: u64) -> u64 {
        let mut bytes = [0; 8];
        self.uc.mem_read(address, &mut bytes).unwrap();
        u64::from_le_bytes(bytes)
    }

    /// The NUL-ended text at `address`.
    fn text(&self, address: u64) -> String {
        let byte = |at| {
            let mut byte = [0];
            self.uc.mem_read(at, &mut byte).unwrap();
            byte[0]
        };
        let text = (address..).map(byte).take_while(|&b| b != 0).collect();
        String::from_utf8(text).unwrap()
    }

    /// The dump's `bl` target at a call site.
    fn callee(&self, site: u32) -> u32 {
        let word = u32::from_le_bytes(self.original[site as usize..][..4].try_into().unwrap());
        assert!(arm::is_bl(word), "{site:#x} isn't a bl");
        arm::target(word, site).unwrap()
    }

    /// Distinct values in every argument and kept register, and `x30`
    /// the sentinel. Returns what each was set to.
    fn set_registers(&mut self) -> Vec<(R, u64)> {
        let ints = INTS
            .iter()
            .enumerate()
            .map(|(i, &r)| (r, SCRATCH + 0x100 * i as u64));
        // 1.5f and up in the low half, which an f32 argument reads.
        let floats = FLOATS
            .iter()
            .enumerate()
            .map(|(i, &r)| (r, 0x7777_0000_3fc0_0000 + i as u64));
        let kept = KEPT
            .iter()
            .enumerate()
            .map(|(i, &r)| (r, 0x1800 + i as u64));
        let mut set: Vec<(R, u64)> = ints.chain(floats).chain(kept).collect();
        // sp mid-stack, 16 aligned.
        set.last_mut().unwrap().1 = STACK + STACK_SIZE / 2;
        for &(r, v) in &set {
            self.uc.reg_write(r, v).unwrap();
        }
        self.uc.reg_write(R::X30, SENTINEL).unwrap();
        set
    }

    /// Each of `regs` that differs from what `set` gave it, with its value.
    /// A float argument is an f32, its register's low half: writing one
    /// clears the rest.
    fn changed(&self, set: &[(R, u64)], regs: &[R]) -> Vec<String> {
        let width = |r: R| {
            if FLOATS.contains(&r) {
                0xffff_ffff
            } else {
                u64::MAX
            }
        };
        (set.iter().filter(|(r, _)| regs.contains(r)))
            .filter_map(|&(r, was)| {
                let (was, now) = (was & width(r), self.uc.reg_read(r).unwrap() & width(r));
                (now != was).then(|| format!("{r:?} {was:#x} -> {now:#x}"))
            })
            .collect()
    }

    /// Runs from `start` until `until`, failing on game code before it, a
    /// fault, or a run past the budget.
    fn run(&mut self, start: u64, until: u64, what: &str) {
        *self.uc.get_data_mut() = Run {
            start,
            until,
            left: None,
        };
        let ran = self.uc.emu_start(start, until, 0, BUDGET);
        let pc = self.uc.reg_read(R::PC).unwrap();
        if let Some(left) = self.uc.get_data().left {
            panic!("{what}: ran the game's code at {:#x}", left - BASE);
        }
        ran.unwrap_or_else(|e| panic!("{what}: {e:?} at {pc:#x}"));
        assert_eq!(pc, until, "{what}: stopped at {pc:#x} (budget?)");
    }

    /// Run through the hook until it returns or calls the game.
    fn next_call(&mut self, start: u64) -> Option<u32> {
        *self.uc.get_data_mut() = Run {
            start,
            until: SENTINEL,
            left: None,
        };
        self.uc.emu_start(start, SENTINEL, 0, BUDGET).unwrap();
        let left = self.uc.get_data().left;
        assert_eq!(self.uc.reg_read(R::PC).unwrap(), left.unwrap_or(SENTINEL));
        left.map(|pc| (pc - BASE) as u32)
    }

    /// Runs from `start` to the hook's question for the seed's first soul,
    /// and answers that it shuffles none. Returns where the hook goes on.
    fn no_soul(&mut self, start: u64, what: &str) -> u64 {
        let asked = self.next_call(start);
        assert_eq!(asked, Some(self.h.build.funcs.get_u64.at()), "{what}");
        self.uc.reg_write(R::X0, 0).unwrap();
        self.uc.reg_read(R::X30).unwrap()
    }

    /// The game's function at `pc` returns `MARK` at once.
    fn stub_return(&mut self) {
        let lr = self.uc.reg_read(R::X30).unwrap();
        self.uc.reg_write(R::X0, MARK).unwrap();
        self.uc.reg_write(R::PC, lr).unwrap();
    }

    /// Runs `start` with the registers set, into `original` (checking
    /// the arguments it reads arrive as given), stubs it, and runs on to
    /// `end` (checking the original's result and every kept register).
    fn passes_through(&mut self, start: u32, original: u32, end: u64, reads: Reads, what: &str) {
        let set = self.set_registers();
        self.run(at(start), at(original), what);
        let args = [&INTS[..reads.0], &FLOATS[..reads.1]].concat();
        assert_eq!(
            self.changed(&set, &args),
            [""; 0],
            "{what}: the arguments the original reads"
        );
        let lr = self.uc.reg_read(R::X30).unwrap();
        self.stub_return();
        self.run(lr, end, what);
        let mask = u64::MAX.checked_shr(64 - reads.2).unwrap_or(0);
        let result = self.uc.reg_read(R::X0).unwrap() & mask;
        assert_eq!(result, MARK & mask, "{what}: the original's result");
        assert_eq!(
            self.changed(&set, &KEPT),
            [""; 0],
            "{what}: the registers a call keeps"
        );
    }
}

/// A machine for each build whose `main` is here.
fn machines() -> impl Iterator<Item = Machine> {
    Hook::all().iter().filter_map(Machine::new)
}

/// With the dump here, the tests below can't pass by running nothing.
#[test]
fn each_build_in_the_dump_has_a_machine() {
    if dumped_main(Release::V111).is_some() {
        assert_eq!(machines().count(), Hook::all().len());
    }
}

#[test]
fn without_a_table_each_call_site_calls_its_original_and_nothing_else() {
    for mut m in machines() {
        let b = &m.h.build;
        let sites = calls(b)
            .into_iter()
            .chain(npad_calls(b))
            .chain(hood_calls(b));
        for (site, _) in sites {
            let original = m.callee(site);
            let what = format!("{} call at {site:#x}", m.h.release.name());
            m.passes_through(site, original, at(site + 4), reads(b, original), &what);
        }
    }
}

/// At 100% the Bunny Hood changes nothing: each speed call reaches the
/// setter with its own speed, whatever Link wears.
#[test]
fn at_vanilla_speed_each_hood_call_passes_its_speed_through() {
    for mut m in machines() {
        let b = &m.h.build;
        m.table(TableSpec::default());
        for (site, _) in hood_calls(b) {
            let original = m.callee(site);
            let what = format!("{} hood call at {site:#x}", m.h.release.name());
            m.passes_through(site, original, at(site + 4), reads(b, original), &what);
        }
    }
}

#[test]
fn without_a_table_each_hooked_function_runs_its_own_body_and_nothing_else() {
    for mut m in machines() {
        let b = m.h.build;
        let wrapped = wraps(&b, m.h.release).map(|w| (w.function, w.entry));
        // A leaf hook that waits for its function's answer runs it all too.
        let answered = (leaves(&b).into_iter())
            .filter(|l| l.function != b.funcs.reader)
            .map(|l| (l.function, l.entry));
        for (hooked, _) in hooks(&b).into_iter().chain(answered.clone()).chain(wrapped) {
            let (start, on) = m.h.run_bounds(hooked).unwrap();
            // The body is the whole function: every argument register. The
            // lift grade getter returns an int, which its hook passes on.
            let result = if hooked == b.entries.lift_grade {
                32
            } else {
                64
            };
            // A leaf's first word, its slot's to run, loads x8.
            let ints = INTS.len() - usize::from(answered.clone().any(|l| l.0 == hooked));
            let all = Reads(ints, FLOATS.len(), result);
            m.passes_through(
                start,
                on,
                SENTINEL,
                all,
                &format!("{} hook at {hooked:#x}", m.h.release.name()),
            );
        }
    }
}

/// Register `n` of an instruction, an `x` register or `sp`, of those a
/// body or leaf hook's word may name.
fn x(n: u32) -> R {
    match n {
        0..=8 => INTS[n as usize],
        19..=29 => KEPT[n as usize - 18],
        31 => R::SP,
        _ => panic!("x{n}"),
    }
}

#[test]
fn without_a_table_each_body_or_leaf_hook_runs_its_word_and_nothing_else() {
    for mut m in machines() {
        let b = m.h.build;
        // Where each runs from, its word, and whether a `bl` took its place.
        let bodies = (bodies(&b, m.h.release).into_iter()).map(|body| (body.at, body.word, true));
        let leaves = (leaves(&b).into_iter())
            .filter(|l| l.function == b.funcs.reader)
            .map(|l| (l.function, l.word, false));
        for (from, w, link) in bodies.chain(leaves) {
            let what = format!("{} hook at {from:#x}", m.h.release.name());
            let mut set = m.set_registers();
            let lr = m.uc.reg_read(R::X30).unwrap();
            // Its word is `ldr xt, [xn, #imm]` or `stp xt, xt2, [xn, #imm]`.
            let (t, n) = (w & 0x1f, (w >> 5) & 0x1f);
            let (load, off) = match w & 0xffc0_0000 {
                0xf940_0000 => (true, u64::from((w >> 10) & 0xfff) * 8),
                0xa900_0000 => (false, u64::from((w >> 15) & 0x7f) * 8),
                _ => panic!("{what}: {w:#x}"),
            };
            if n != 31 {
                let base = SCRATCH + 0x8000 - off;
                m.uc.reg_write(x(n), base).unwrap();
                set.iter_mut().find(|(r, _)| *r == x(n)).unwrap().1 = base;
            }
            let base = m.uc.reg_read(x(n)).unwrap();
            let value = |r: R| set.iter().find(|&&(s, _)| s == r).unwrap().1;
            if load {
                // The word it loads is the one `xt` holds, so a load leaves
                // every register as it was.
                m.uc.mem_write(base + off, &value(x(t)).to_le_bytes())
                    .unwrap();
            }
            m.run(at(from), at(from + 4), &what);
            if !load {
                let mut stored = [0; 16];
                m.uc.mem_read(base + off, &mut stored).unwrap();
                let t2 = (w >> 10) & 0x1f;
                let want = [value(x(t)).to_le_bytes(), value(x(t2)).to_le_bytes()].concat();
                assert_eq!(stored[..], want, "{what}: the pair it stores");
            }
            let all = [&INTS[..], &FLOATS[..], &KEPT[..]].concat();
            assert_eq!(m.changed(&set, &all), [""; 0], "{what}");
            // A body hook's `bl` set x30, and a leaf hook keeps its caller's.
            let lr = if link { at(from + 4) } else { lr };
            assert_eq!(m.uc.reg_read(R::X30).unwrap(), lr, "{what}");
        }
    }
}

#[test]
fn baba_drops_wait_for_only_their_own_shuffled_bag() {
    use crate::known::actor;
    use zootr_hook::layout::data::STRING64;
    use zootr_hook::{SHUFFLED_NUT_BAG as NUTS, SHUFFLED_STICK_BAG as STICKS};

    for mut m in machines() {
        let name = SCRATCH + 0x1000;
        let actor = SCRATCH + 0x2000;
        let gd = SCRATCH + 0x3000;
        let map = SCRATCH + 0x4000;
        let entries = SCRATCH + 0x5000;
        let cell = SCRATCH + 0x6000;
        let selector = m.h.build.entries.select_drops;
        let (entry, on) = m.h.run_bounds(selector).unwrap();
        let sticks = u64::from(zootr_hook::saved::STICK_BAG.id());
        m.write_words(gamedata(m.h, [cell, gd, map, entries], &STRING64, 2));
        m.write_words([
            (map, zootr_hook::saved::NUT_BAG.id().into()),
            (map + 8, (1 << 32) | sticks),
            points(actor.into(), layout::Actor::NAME, name.into()),
        ]);
        for (source, setting) in [
            (actor::ENEMY_DEKUBABA, NUTS),
            (actor::ENEMY_DEKUBABA_WITHERED, NUTS),
            (actor::ENEMY_DEKUBABA_DEKU_STICK_DROP, STICKS),
            (actor::ENEMY_DEKUBABA_WITHERED_DEKU_STICK_DROP, STICKS),
            (actor::ENEMY_FLYING_POT, 0),
        ] {
            let text = format!("{source}\0");
            m.uc.mem_write(name, text.as_bytes()).unwrap();
            for flags in [0, NUTS, STICKS, NUTS | STICKS] {
                m.table(TableSpec {
                    flags,
                    ..Default::default()
                });
                for owned in [0, NUTS, STICKS, NUTS | STICKS] {
                    for (i, bag) in [NUTS, STICKS].into_iter().enumerate() {
                        let address = value_at(entries, &STRING64, i);
                        m.uc.mem_write(address, &[if owned & bag == 0 { 0 } else { b'I' }])
                            .unwrap();
                    }
                    let set = m.set_registers();
                    let request = m.uc.reg_read(R::X2).unwrap();
                    let asker = layout::DropRequest::SOURCE;
                    let (asker, by) = points(request.into(), asker, actor.into());
                    m.uc.mem_write(asker, &by.to_le_bytes()).unwrap();
                    let skip = flags & setting != 0 && owned & setting == 0;
                    let what = format!(
                        "{} {source}, flags {flags:#x}, bags {owned:#x}",
                        m.h.release.name()
                    );
                    m.run(at(entry), if skip { SENTINEL } else { at(on) }, &what);
                    assert!(m.changed(&set, &KEPT).is_empty(), "{what}");
                    if !skip {
                        assert!(m.changed(&set, &INTS).is_empty(), "{what}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_pickup_window_and_the_shelf_show_a_key_copy_s_dungeon_counter() {
    use zootr_hook::Credit;
    use zootr_hook::layout::data::INT;

    const RING: &str = "Item_FakeKeyRing";
    const KEY: &str = "Item_FakeSmallKey";
    const BOTH: &str = "Item_FakeRingAndBossKey";
    for mut m in machines() {
        let b = m.h.build;
        let (cell, gd, map, entries, got) = (
            SCRATCH + 0x1000,
            SCRATCH + 0x2000,
            SCRATCH + 0x3000,
            SCRATCH + 0x4000,
            SCRATCH + 0x5000,
        );
        // The Forest Temple's key counter, holding 5.
        let counter = zootr_hook::saved::FOREST_TEMPLE_KEYS.id();
        m.write_words(gamedata(m.h, [cell, gd, map, entries], &INT, 1));
        m.write_words([
            (map, counter.into()),
            (value_at(entries, &INT, 0), 5),
            (got, got + 0x10),
        ]);
        // A ring sets its dungeon's counter, a single key adds one to it.
        let credits = [
            (RING, Credit::Int(counter, 8)),
            (KEY, Credit::Add(counter, 1)),
            (BOTH, Credit::Ring(counter, 8)),
        ];
        m.table(TableSpec {
            credits: &credits,
            ..Default::default()
        });
        let sites = [
            b.calls.pickup_count,
            b.calls.shelf_count1,
            b.calls.shelf_count2,
            b.calls.shelf_open1,
            b.calls.shelf_open2,
            b.calls.shelf_boxless,
            b.calls.shelf_recount,
        ];
        // Each name, the item the game says it gives where it's asked, and
        // the count shown. A shelf's goods have a name of their own.
        let names = [
            (RING, None, Some(5)),
            (KEY, None, Some(5)),
            (BOTH, None, Some(5)),
            ("Item_FakeGoods", Some(KEY), Some(5)),
            ("Item_FakeOther", Some("Item_FakeOther"), None),
        ];
        for (site, (name, item, shows)) in sites.into_iter().flat_map(|s| names.map(|n| (s, n))) {
            let what = format!("{} {name}'s count at {site:#x}", m.h.release.name());
            m.uc.mem_write(got + 0x10, &[name.as_bytes(), &[0]].concat())
                .unwrap();
            let set = m.set_registers();
            m.uc.reg_write(R::X1, got).unwrap();
            let mut from = at(site);
            if let Some(item) = item {
                from = m.no_soul(from, &what);
                assert_eq!(m.next_call(from), Some(b.funcs.item_of.at()), "{what}");
                assert_eq!(m.uc.reg_read(R::X1).unwrap(), got, "{what}: who it asks of");
                let text = m.read64(m.uc.reg_read(R::X0).unwrap());
                m.uc.mem_write(text, &[item.as_bytes(), &[0]].concat())
                    .unwrap();
                from = m.uc.reg_read(R::X30).unwrap();
            }
            match shows {
                // A key copy: its dungeon's counter, no pouch count run.
                Some(keys) => {
                    m.run(from, at(site + 4), &what);
                    assert_eq!(m.uc.reg_read(R::X0).unwrap() as u32, keys, "{what}");
                    assert_eq!(m.changed(&set, &KEPT), [""; 0], "{what}");
                }
                // Any other name: the game's own pouch count, asked as the
                // site asks it.
                None => {
                    let from = m.no_soul(from, &what);
                    m.run(from, at(m.callee(site)), &what);
                    assert_eq!(m.uc.reg_read(R::X1).unwrap(), got, "{what}: the name");
                    let rest = [R::X0, R::X2, R::X3];
                    assert_eq!(m.changed(&set, &rest), [""; 0], "{what}");
                }
            }
        }
    }
}

#[test]
fn the_shelf_shows_a_total_only_for_an_item_with_a_bag() {
    for mut m in machines() {
        let [(first, _), (second, _), (third, _)] = shelf_total(&m.h.build);
        let to = m.h.build.branches.shelf_total_to;
        let (row, name) = (SCRATCH + 0x1000, SCRATCH + 0x2000);
        m.write_words([(row + 0xa0, name)]);
        for (bag, goes) in [("b", to), ("", third + 4)] {
            m.uc.mem_write(name, &[bag.as_bytes(), &[0]].concat())
                .unwrap();
            m.set_registers();
            m.uc.reg_write(R::X0, row).unwrap();
            let what = format!("{} shelf total, bag {bag:?}", m.h.release.name());
            for (from, until) in [(first, second), (second, third), (third, goes)] {
                m.run(at(from), at(until), &what);
            }
        }
    }
}

#[test]
fn the_pickup_window_opens_for_a_deal_it_refused_only_on_a_row_with_a_bag() {
    for mut m in machines() {
        let words = popup_deals(&m.h.build).map(|(word, _)| word);
        let opens = m.h.build.branches.popup_deals_to;
        let (row, name) = (SCRATCH + 0x1000, SCRATCH + 0x2000);
        m.write_words([(row + 0xa0, name)]);
        for deal in 0..=22 {
            for bag in ["", "b"] {
                m.uc.mem_write(name, &[bag.as_bytes(), &[0]].concat())
                    .unwrap();
                m.set_registers();
                m.uc.reg_write(R::X20, row).unwrap();
                m.uc.reg_write(R::X8, deal).unwrap();
                // The word it leaves by, and where to. Refused, it's past
                // the load the check compares, with a 0 in its place.
                let (last, goes) = match ([2, 3, 9, 22].contains(&deal), bag) {
                    (false, _) => (3, opens),
                    (true, "") => (6, opens + 4),
                    (true, _) => (7, opens),
                };
                let what = format!("{} deal {deal}, bag {bag:?}", m.h.release.name());
                for step in words[..=last].windows(2) {
                    // Words it has run before run on past the stop.
                    m.uc.ctl_flush_tb().unwrap();
                    m.run(at(step[0]), at(step[1]), &what);
                }
                m.run(at(words[last]), at(goes), &what);
                if goes != opens {
                    assert_eq!(m.uc.reg_read(R::X8).unwrap(), 0, "{what}");
                }
            }
        }
    }
}

#[test]
fn the_shop_cursor_moves_onto_its_entry_and_nothing_else() {
    use zootr_hook::{Cursor, saved::CURSORS};

    let entry = Cursor {
        at: [-364, 11_196, -2_601],
        by: [120, -85, 40],
    };
    for mut m in machines() {
        let b = m.h.build;
        let (cell, gd, pos) = (SCRATCH + 0x1000, SCRATCH + 0x2000, SCRATCH + 0x3000);
        m.write_words([(at(b.got.gamedata.at()), cell), (cell, gd)]);
        m.table(TableSpec::default());
        let site = b.calls.shop_select;
        let what = format!("{} shop cursor", m.h.release.name());
        // On the entry's slot, it moves; on goods 0.6 m off, it stays.
        for (placed, lands) in [
            ([-3.64, 111.96, -26.01], Some([-3.52, 111.875, -25.97])),
            ([-3.04, 111.96, -26.01], None),
        ] {
            let bytes: Vec<u8> = placed.iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
            m.uc.mem_write(pos, &bytes).unwrap();
            let set = m.set_registers();
            m.uc.reg_write(R::X2, pos).unwrap();
            // The entry's two words, and no entry after it.
            let mut called = m.next_call(at(site));
            while called == Some(b.funcs.get_u64.at()) {
                let (out, hash) = (m.uc.reg_read(R::X1).unwrap(), m.uc.reg_read(R::X2).unwrap());
                let word = match (hash as u32).wrapping_sub(CURSORS.id()) {
                    w @ (0 | 1) => Some(entry.words()[w as usize]),
                    _ => None,
                };
                if let Some(w) = word {
                    m.uc.mem_write(out, &w.to_le_bytes()).unwrap();
                }
                let lr = m.uc.reg_read(R::X30).unwrap();
                m.uc.reg_write(R::X0, word.is_some().into()).unwrap();
                called = m.next_call(lr);
            }
            assert_eq!(called, Some(b.funcs.place_effect.at()), "{what}");
            let kept = [R::X0, R::X1, R::D0];
            assert_eq!(
                m.changed(&set, &kept),
                [""; 0],
                "{what}: the handle, direction and scale"
            );
            let given = m.uc.reg_read(R::X2).unwrap();
            match lands {
                None => assert_eq!(given, pos, "{what}: the game's own position"),
                Some(want) => {
                    let mut got = [0u8; 12];
                    m.uc.mem_read(given, &mut got).unwrap();
                    let got: Vec<f32> = (got.chunks(4))
                        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
                        .collect();
                    let near = got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-3);
                    assert!(near, "{what}: placed at {got:?}, not {want:?}");
                    let mut still = [0u8; 12];
                    m.uc.mem_read(pos, &mut still).unwrap();
                    assert_eq!(still.to_vec(), bytes, "{what}: the node's own copy");
                }
            }
        }
    }
}

#[test]
fn without_a_table_the_boots_icon_reads_the_games_child_byte() {
    for mut m in machines() {
        let site = m.h.build.calls.gear_hud;
        let what = format!("{} boots icon", m.h.release.name());
        for child in [0u8, 1] {
            let set = m.set_registers();
            let status = m.uc.reg_read(R::X8).unwrap();
            let status = At::<Status>::from(status).within(Status::CHILD);
            m.uc.mem_write(status.addr(), &[child]).unwrap();
            m.run(at(site), at(site + 4), &what);
            assert_eq!(m.uc.reg_read(R::X8).unwrap(), u64::from(child), "{what}");
            assert_eq!(
                m.changed(&set, &KEPT),
                [""; 0],
                "{what}: the registers a call keeps"
            );
        }
    }
}

// A build that lifts the game's code ahead of time takes a `bl` for a
// call, which keeps x19 to x28: an answer the pause menu's hook left in
// w25 never reached its test, so an adult's tunics stayed off.
#[test]
fn without_a_table_the_pause_menu_greys_a_childs_tunics_in_w1_alone() {
    let grey = |child: u64, category: u64| child != 0 && category == 4;
    let gift = |category: u64| category.wrapping_sub(9) & 0xffff_ffff <= 1;
    for mut m in machines() {
        let site = m.h.build.calls.gear_menu;
        let name = m.h.release.name();
        for (child, category) in [(0, 4), (1, 4), (0, 9), (1, 10), (0, 2), (1, 2)] {
            let what = format!("{name} pause menu, child {child}, category {category}");
            let mut set = m.set_registers();
            for (r, v) in &mut set {
                match r {
                    R::X25 => *v = child,
                    R::X1 => *v = category,
                    _ => continue,
                }
                m.uc.reg_write(*r, *v).unwrap();
            }
            m.run(at(site), at(site + 4), &what);
            let w1 = m.uc.reg_read(R::X1).unwrap() & 0xffff_ffff;
            assert_eq!(w1 == 4, grey(child, category), "{what}: greyed {w1}");
            assert_eq!(gift(w1), gift(category), "{what}: past the grey test {w1}");
            let mut others: Vec<R> = INTS.into_iter().filter(|&r| r != R::X1).collect();
            others.extend(KEPT);
            assert_eq!(m.changed(&set, &others), [""; 0], "{what}");
        }
    }
}

mod arrows;
mod counts;
mod fairy;
mod feather;
mod goron_pot;
mod gray;
mod low;
mod minimap;
mod progressive_pickups;
mod swap;
mod weapon_bags;

// #636: a child's first item was the Hammer, on ZR for good.
#[test]
fn with_a_table_the_first_zr_pick_asks_for_a_usable_item() {
    for mut m in machines() {
        let b = m.h.build;
        m.table(TableSpec::default());
        for site in [b.calls.zr_first1, b.calls.zr_first2] {
            let what = format!("{} first ZR pick at {site:#x}", m.h.release.name());
            let set = m.set_registers();
            assert_eq!(m.next_call(at(site)), Some(b.funcs.zr_set.at()), "{what}");
            let kept = [R::X0, R::X1, R::X3, R::X4];
            assert_eq!(m.changed(&set, &kept), [""; 0], "{what}");
            let kind = m.uc.reg_read(R::X2).unwrap() as u32;
            assert_eq!(kind, u32::MAX, "{what}: kind -1");
        }
    }
}
