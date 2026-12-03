//! Builds `zootr-hook` for the game's CPU and keeps only its code, which a
//! seed's cheat file writes into `main`, one file per room of dead code it
//! goes in (`cave.bin`, `far.bin` and on). Nobody picks a room: a first link
//! into one unbounded room lists the size of every function and constant,
//! `patch/pack.rs` packs them into the rooms, and a second link lays them
//! there. The code has to run where it lands, so the build fails on
//! anything that would need relocating. It builds once for each build of
//! the game, each against its own offsets, into a folder of its own.

use std::path::{Path, PathBuf};
use std::process::Command;

use zootr_hook::starts::STARTS_ROOM;
use zootr_hook::{Build, Room, V65536, V131072};

#[path = "src/patch/pack.rs"]
mod pack;

use pack::{Packed, Piece, Space};

const TARGET: &str = "aarch64-unknown-none";
/// Each build the hook is built for: its folder under `OUT_DIR`, the
/// `zootr_build` it's compiled with (none for 1.1.1, whose offsets the
/// hook takes by default), and its offsets.
const BUILDS: [(&str, Option<&str>, Build); 2] = [
    ("v131072", None, V131072),
    ("v65536", Some("v65536"), V65536),
];
/// The PIE boilerplate the linker always emits, none of it used by the
/// code, beside the rooms.
const BOILERPLATE: [&str; 5] = [".dynsym", ".gnu.hash", ".hash", ".dynstr", ".dynamic"];
const SHT_RELA: u32 = 4;
const SHT_REL: u32 = 9;
const SHF_ALLOC: u64 = 2;
/// The `b` instructions the patches branch to, one per hook, right before
/// the branch slots.
const ENTRIES: u64 = zootr_hook::SLOTS as u64 / 4;
/// The first link's script: everything in one room at the cave, for the
/// sizes alone.
const MEASURE: &str = "ENTRY(entries)
SECTIONS {
  .text __cave : {
    __hook_start = .;
    KEEP(*(.text.entry))
    *(.text .text.*)
    *(.rodata .rodata.*)
    __starts = .;
  }
  /DISCARD/ : { *(.comment) *(.eh_frame*) *(.note*) }
}
";

/// This crate's folder, read when the script runs. `env!` would bake in the
/// checkout that compiled the script, and a target folder shared between
/// checkouts (the dump runners' cache) reuses the script after that
/// checkout is gone.
fn manifest_dir() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .expect("cargo sets CARGO_MANIFEST_DIR for build scripts")
        .into()
}

fn out_dir() -> PathBuf {
    std::env::var_os("OUT_DIR")
        .expect("cargo sets OUT_DIR for build scripts")
        .into()
}

fn main() {
    room_files();
    let hook = manifest_dir().join("../zootr-hook");
    let src = hook.join("src/lib.rs");
    // A directory is watched through everything under it, and the hook has
    // more than one file.
    for p in [hook.join("src"), manifest_dir().join("src/patch/pack.rs")] {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    for (name, cfg, build) in BUILDS {
        hook_for(name, cfg, &build, &src);
    }
}

/// Builds the hook against `build`'s offsets into `OUT_DIR/name`: links it
/// once to measure, packs it, links it into its rooms, and writes each
/// room's bytes and `rooms.rs`, which lists them for `patch/mod.rs`.
fn hook_for(name: &str, cfg: Option<&str>, build: &Build, src: &Path) {
    let out = out_dir().join(name);
    std::fs::create_dir_all(&out).unwrap();
    let rooms = build.regions.rooms();
    let measure = out.join("measure.ld");
    std::fs::write(&measure, MEASURE).unwrap();
    link(cfg, build, src, &measure, &out.join("measure"));
    let map = std::fs::read_to_string(out.join("measure.map")).unwrap();
    let mut pieces = pack::pieces(&map, ".text");
    pieces.push(Piece {
        name: pack::STARTS.into(),
        size: STARTS_ROOM,
        align: 4,
    });
    let spaces = rooms.map(|r| Space {
        name: r.name,
        at: r.at,
        size: r.size(),
    });
    let packed = pack::pack(&pieces, &spaces).unwrap_or_else(|e| panic!("{name}: {e}"));
    let script = out.join("rooms.ld");
    std::fs::write(&script, pack::script(&spaces, &packed)).unwrap();
    let elf = out.join("hook");
    link(cfg, build, src, &script, &elf);
    let data = std::fs::read(elf.with_extension("elf")).unwrap();
    let linked = code(&data, &rooms, &packed);
    let mut list = String::from("Linked {\n    rooms: &[\n");
    for (room, (bytes, code)) in rooms.iter().zip(&linked.rooms) {
        let file = out.join(format!("{}.bin", room.name));
        std::fs::write(&file, bytes).unwrap();
        list += &format!(
            "        Code {{ room: {:?}, bytes: include_bytes!({:?}), code: {code} }},\n",
            room.name,
            file.to_str().unwrap()
        );
    }
    list += &format!("    ],\n    starts: {:#x},\n}}\n", linked.starts);
    std::fs::write(out.join("rooms.rs"), list).unwrap();
    report(name, &rooms, &packed);
}

/// Links the hook with `script` into `to.elf`, with its map in `to.map`.
fn link(cfg: Option<&str>, build: &Build, src: &Path, script: &Path, to: &Path) {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let status = Command::new(rustc)
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "bin",
            "--crate-name",
            "zootr_hook",
        ])
        .args(["--target", TARGET, "-C", "opt-level=z", "-C", "panic=abort"])
        // One unit, linked with `core` as one module, so code can be inlined
        // and merged across all of it: about 2.5 KB less.
        .args(["-C", "codegen-units=1", "-C", "lto=fat"])
        .args(["-C", "relocation-model=pic", "-C", "link-arg=-pie"])
        // Apple's ABI reserves x18 and macOS may clear it, so the game
        // could lose a value the hook keeps there. The flag is nightly
        // only, so this one call is let through on the pinned stable.
        // Prebuilt `core` wasn't built with it, hence the mismatch allow.
        .env("RUSTC_BOOTSTRAP", "1")
        .args([
            "-Z",
            "fixed-x18",
            "-C",
            "unsafe-allow-abi-mismatch=fixed-x18",
        ])
        // A build that translates the game's code ahead of time follows
        // direct branches only, so a `match` mustn't become a jump table.
        // It also translates each function on its own, keeping only what
        // the calling convention keeps, so no shared tail may be outlined
        // into a function that hands back flags or takes stray registers.
        .args(["-C", "jump-tables=no"])
        .args(["-C", "llvm-args=-enable-machine-outliner=never"])
        .args(cfg.map(|c| format!("--cfg=zootr_build=\"{c}\"")))
        .arg(format!(
            "-Clink-arg=--defsym=__cave={:#x}",
            build.regions.cave
        ))
        .arg(format!("-Clink-arg=-T{}", script.display()))
        .arg(format!(
            "-Clink-arg=-Map={}",
            to.with_extension("map").display()
        ))
        .arg("-o")
        .arg(to.with_extension("elf"))
        .arg(src)
        .status()
        .expect("running rustc for the hook");
    assert!(
        status.success(),
        "the hook didn't build. Is the {TARGET} target installed?"
    );
}

/// Each room's bytes and how many of them are code, and where the fixed
/// starts go.
struct Linked<'a> {
    rooms: Vec<(&'a [u8], u64)>,
    starts: u64,
}

/// Each room's linked bytes, after checking the hook needs nothing outside
/// its rooms and each room was linked at its place, as big as `packed`
/// planned: a linker veneer or erratum fix would grow one past its plan.
fn code<'a>(d: &'a [u8], rooms: &[Room], packed: &[Packed]) -> Linked<'a> {
    let u16_at = |at: usize| u16::from_le_bytes(d[at..at + 2].try_into().unwrap()) as usize;
    let u32_at = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    let u64_at = |at: usize| u64::from_le_bytes(d[at..at + 8].try_into().unwrap());
    let (shoff, size, count) = (u64_at(0x28) as usize, u16_at(0x3a), u16_at(0x3c));
    let header = |i: usize| shoff + i * size;
    let names = u64_at(header(u16_at(0x3e)) + 0x18) as usize;
    let name = |h: usize| {
        let at = names + u32_at(h) as usize;
        let end = at + d[at..].iter().position(|&b| b == 0).unwrap();
        std::str::from_utf8(&d[at..end]).unwrap()
    };
    let mut sections = Vec::new();
    let mut symtab = None;
    for h in (0..count).map(header) {
        let (kind, flags) = (u32_at(h + 4), u64_at(h + 8));
        let (n, addr, off, len) = (
            name(h),
            u64_at(h + 0x10),
            u64_at(h + 0x18) as usize,
            u64_at(h + 0x20) as usize,
        );
        assert!(
            kind != SHT_RELA && kind != SHT_REL,
            "the hook needs relocating ({n})"
        );
        let room = n
            .strip_prefix('.')
            .filter(|r| rooms.iter().any(|room| room.name == *r));
        assert!(
            flags & SHF_ALLOC == 0 || room.is_some() || BOILERPLATE.contains(&n),
            "the hook has {n}"
        );
        if let Some(room) = room {
            sections.push((room, addr, off, len));
        }
        if n == ".symtab" {
            symtab = Some((h, off, len));
        }
    }
    let (h, sym_off, sym_len) = symtab.expect("the hook has no symbols");
    let strings = u64_at(header(u32_at(h + 0x28) as usize) + 0x18) as usize;
    let symbol = |name: &str| {
        let s = (sym_off..sym_off + sym_len).step_by(24).find(|&s| {
            let at = strings + u32_at(s) as usize;
            d[at..].starts_with(name.as_bytes()) && d[at + name.len()] == 0
        });
        u64_at(s.unwrap_or_else(|| panic!("the hook has no {name}")) + 8)
    };
    let outlined = (sym_off..sym_off + sym_len).step_by(24).any(|s| {
        let at = strings + u32_at(s) as usize;
        d[at..].starts_with(b"OUTLINED_FUNCTION")
    });
    assert!(!outlined, "the hook has an outlined function");
    let linked: Vec<_> = (rooms.iter().zip(packed))
        .map(|(room, packed)| {
            let found = sections.iter().find(|s| s.0 == room.name);
            let (addr, off, len) = found.map_or((u64::from(room.at), 0, 0), |s| (s.1, s.2, s.3));
            assert_eq!(
                addr,
                u64::from(room.at),
                "{} isn't linked at its room",
                room.name
            );
            assert_eq!(
                len as u32, packed.size,
                "{} linked at {len} bytes, not the {} packed: the linker added code",
                room.name, packed.size
            );
            let code = if len == 0 {
                0
            } else {
                symbol(&format!("__code_end_{}", room.name)) - addr
            };
            (&d[off..off + len], code)
        })
        .collect();
    let (cave, (entry, end)) = (rooms[0].at, (symbol("entries"), symbol("entries_end")));
    assert_eq!(
        entry,
        u64::from(cave),
        "the entries aren't the first thing in the hook"
    );
    let text = linked[0].0;
    let branches = text.chunks(4).take_while(|w| w[3] & 0xfc == 0x14).count();
    assert!(
        end - entry == ENTRIES * 4 && branches as u64 >= ENTRIES,
        "the hook doesn't start with {ENTRIES} entry branches"
    );
    Linked {
        rooms: linked,
        starts: symbol("__starts"),
    }
}

/// Says how full each room is, as a build warning only with
/// `ZOOTR_ROOMS` set, so a normal build stays quiet.
fn report(name: &str, rooms: &[Room], packed: &[Packed]) {
    println!("cargo:rerun-if-env-changed=ZOOTR_ROOMS");
    if std::env::var_os("ZOOTR_ROOMS").is_none() {
        return;
    }
    for (room, packed) in rooms.iter().zip(packed) {
        println!(
            "cargo:warning={name} {}: {} of {} bytes, {} pieces",
            room.name,
            packed.size,
            room.size(),
            packed.pieces.len()
        );
    }
}

/// Lists every room file under `logic/baseline` and `logic/confirmed` with
/// its text, for `rules::rooms`. Derive writes them, so no hand-kept list.
fn room_files() {
    let logic = manifest_dir().join("logic");
    let mut files = Vec::new();
    for tier in ["baseline", "confirmed"] {
        let dir = logic.join(tier);
        println!("cargo:rerun-if-changed={}", dir.display());
        collect(&dir, &mut files);
    }
    files.sort();
    let mut out = String::from("&[\n");
    for f in &files {
        let rel = f
            .strip_prefix(&logic)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        out += &format!("    ({rel:?}, include_str!({:?})),\n", f.to_str().unwrap());
    }
    out += "]\n";
    let dest = out_dir().join("room_files.rs");
    std::fs::write(dest, out).unwrap();
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
            .path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|e| e == "toml") {
            files.push(path);
        }
    }
}
