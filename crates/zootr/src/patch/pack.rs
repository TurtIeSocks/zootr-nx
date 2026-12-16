//! Packs the hook into its rooms, for `build.rs`: reads each function's and
//! constant's input section from a first link's map, places them largest
//! first, and writes the linker script for the second link. `build.rs`
//! includes this file by path, and the crate's tests include it as
//! `patch::pack`, so it uses `std` alone.

use std::fmt::Write as _;

/// The entry table's section, pinned at the cave's start.
pub const ENTRY: &str = ".text.entry";
/// The piece that stands for Return to Start's fixed starts, which the
/// patch writes at `__starts`.
pub const STARTS: &str = "__starts";
/// What a room with data and no code starts with, a `ret`. The room's start
/// is a game function's, and a build that translates the game ahead of time
/// reads the first word there as code: a constant that looks like a branch
/// to nowhere fails it.
const RET: u32 = 0xd65f_03c0;

/// One input section of the hook, or the fixed starts' reservation.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub name: String,
    pub size: u32,
    pub align: u32,
}

impl Piece {
    /// Code goes before data in each room, so a room's code is one run.
    fn code(&self) -> bool {
        self.name == ".text" || self.name.starts_with(".text.")
    }
}

/// A room to pack into: its name, where it starts and its size.
#[derive(Clone, Copy, Debug)]
pub struct Space<'a> {
    pub name: &'a str,
    pub at: u32,
    pub size: u32,
}

/// One room's pieces, in the order the script lays them, and the bytes
/// they take with their padding.
#[derive(Debug, Default)]
pub struct Packed {
    pub pieces: Vec<Piece>,
    pub size: u32,
}

/// The input sections the map lists under the output section `out`,
/// merged by name, in the map's order.
pub fn pieces(map: &str, out: &str) -> Vec<Piece> {
    let mut lines = map.lines();
    let header = lines.next().unwrap_or_default();
    let column = |name: &str| header.find(name).expect("the map has its header");
    let (out_col, in_col) = (column("Out "), column("In "));
    let mut current = "";
    let mut pieces: Vec<Piece> = Vec::new();
    for line in lines {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [_, _, size, align, rest @ ..] = &fields[..] else {
            continue;
        };
        let Some(first) = rest.first() else {
            continue;
        };
        let col = line.rfind(first).expect("the field is in its line");
        if col == out_col {
            current = first;
            continue;
        }
        let Some((_, section)) = line.trim().rsplit_once(":(") else {
            continue;
        };
        if col != in_col || current != out {
            continue;
        }
        let name = section.trim_end_matches(')').to_owned();
        let (size, align) = (hex(size), hex(align));
        match pieces.iter_mut().find(|p| p.name == name) {
            Some(p) => {
                p.size += size;
                p.align = p.align.max(align);
            }
            None => pieces.push(Piece { name, size, align }),
        }
    }
    pieces
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap_or_else(|_| panic!("{s} isn't hex"))
}

/// The bytes `pieces` take from `at`, laid code first, a [`RET`] standing
/// in for it when there's none.
fn layout<'a>(at: u32, pieces: impl Iterator<Item = &'a Piece> + Clone) -> u32 {
    let (code, data): (Vec<_>, Vec<_>) = pieces.partition(|p| p.code());
    let ret = if code.is_empty() && !data.is_empty() {
        size_of_val(&RET) as u32
    } else {
        0
    };
    let end = (code.into_iter().chain(data)).fold(at + ret, |end, p| {
        end.next_multiple_of(p.align.max(1)) + p.size
    });
    end - at
}

/// Which room each piece goes in: the entry table first in the first
/// room, then the rest largest first (ties by name), each in the first
/// room it fits. A piece aligned past its room's start never goes there,
/// so no room needs moving. Fails with the bytes left over and the
/// largest piece among them.
pub fn pack(pieces: &[Piece], rooms: &[Space]) -> Result<Vec<Packed>, String> {
    let mut packed: Vec<Packed> = rooms.iter().map(|_| Packed::default()).collect();
    let mut rest: Vec<&Piece> = pieces.iter().filter(|p| p.name != ENTRY).collect();
    rest.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    let entry = pieces.iter().filter(|p| p.name == ENTRY);
    let mut left = Vec::new();
    for p in entry.chain(rest) {
        let fits = |(room, packed): &(&Space, &mut Packed)| {
            let size = layout(room.at, packed.pieces.iter().chain([p]));
            room.at.is_multiple_of(p.align.max(1)) && size <= room.size
        };
        let only = if p.name == ENTRY { 1 } else { rooms.len() };
        match rooms.iter().zip(&mut packed).take(only).find(fits) {
            Some((room, packed)) => {
                packed.pieces.push(p.clone());
                packed.size = layout(room.at, packed.pieces.iter());
            }
            None => left.push(p),
        }
    }
    let Some(largest) = left.first() else {
        for packed in &mut packed {
            let (code, data): (Vec<_>, Vec<_>) = packed.pieces.drain(..).partition(Piece::code);
            packed.pieces = [code, data].concat();
        }
        return Ok(packed);
    };
    let short: u32 = left.iter().map(|p| p.size).sum();
    Err(format!(
        "the hook is {short} bytes over its rooms: {} pieces left, the largest {} ({} bytes)",
        left.len(),
        largest.name,
        largest.size
    ))
}

/// The linker script for the second link: one output section per room,
/// in address order, naming its pieces. `__code_end_ROOM` marks where each
/// room's code ends.
pub fn script(rooms: &[Space], packed: &[Packed]) -> String {
    let mut order: Vec<_> = rooms.iter().zip(packed).collect();
    order.sort_by_key(|(room, _)| room.at);
    let mut out = String::from("ENTRY(entries)\nSECTIONS {\n");
    for (room, packed) in order {
        writeln!(out, "  .{} {:#x} : {{", room.name, room.at).unwrap();
        if packed.pieces.iter().any(|p| p.name == ENTRY) {
            out += "    __hook_start = .;\n";
        }
        if packed.pieces.first().is_some_and(|p| !p.code()) {
            writeln!(out, "    LONG({RET:#x});").unwrap();
        }
        let mut code = true;
        for p in &packed.pieces {
            if code && !p.code() {
                writeln!(out, "    __code_end_{} = .;", room.name).unwrap();
                code = false;
            }
            out += &match p.name.as_str() {
                ENTRY => format!("    KEEP(*({ENTRY}))\n"),
                STARTS => format!(
                    "    . = ALIGN({}); {STARTS} = .; . += {:#x};\n",
                    p.align, p.size
                ),
                name => {
                    assert!(
                        !name.contains(['*', '?', '[', ']', '"', ' ', '(', ')']),
                        "a section name the script can't hold: {name}"
                    );
                    format!("    *({name})\n")
                }
            };
        }
        if code {
            writeln!(out, "    __code_end_{} = .;", room.name).unwrap();
        }
        out += "  }\n";
    }
    out + "  /DISCARD/ : { *(.comment) *(.eh_frame*) *(.note*) }\n}\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(name: &str, size: u32, align: u32) -> Piece {
        Piece {
            name: name.into(),
            size,
            align,
        }
    }

    fn names(p: &Packed) -> Vec<&str> {
        p.pieces.iter().map(|p| p.name.as_str()).collect()
    }

    const ROOMS: [Space; 2] = [
        Space {
            name: "cave",
            at: 0x1000,
            size: 0x100,
        },
        Space {
            name: "far",
            at: 0x2004,
            size: 0x40,
        },
    ];

    #[test]
    fn the_entry_goes_first_then_the_largest_where_they_fit() {
        let pieces = [
            piece(".text.small", 0x10, 4),
            piece(".text.big", 0xc0, 4),
            piece(ENTRY, 0x20, 4),
            piece(".text.mid", 0x30, 4),
        ];
        let packed = pack(&pieces, &ROOMS).unwrap();
        assert_eq!(names(&packed[0]), [ENTRY, ".text.big", ".text.small"]);
        assert_eq!(names(&packed[1]), [".text.mid"]);
        assert_eq!((packed[0].size, packed[1].size), (0xf0, 0x30));
    }

    #[test]
    fn ties_go_by_name_and_code_comes_before_data() {
        let pieces = [
            piece(".rodata.b", 0x10, 4),
            piece(".text.b", 0x10, 4),
            piece(".text.a", 0x10, 4),
        ];
        let packed = pack(&pieces, &ROOMS).unwrap();
        assert_eq!(names(&packed[0]), [".text.a", ".text.b", ".rodata.b"]);
    }

    #[test]
    fn a_room_of_data_alone_starts_with_a_return() {
        let pieces = [piece(".text.a", 0x100, 4), piece(".rodata.x", 0x8, 4)];
        let packed = pack(&pieces, &ROOMS).unwrap();
        assert_eq!(names(&packed[1]), [".rodata.x"]);
        assert_eq!(packed[1].size, 0xc, "the return counts");
        let far = "  .far 0x2004 : {
    LONG(0xd65f03c0);
    __code_end_far = .;
    *(.rodata.x)
";
        let text = script(&ROOMS, &packed);
        assert!(text.contains(far), "{text}");
        assert_eq!(text.matches("LONG").count(), 1, "{text}");
    }

    #[test]
    fn padding_counts_and_an_alignment_past_the_room_keeps_out() {
        // After 0xfc of code the cave has 4 bytes, too few once the 8
        // aligned constant is padded, and far's start isn't 8 aligned.
        let pieces = [piece(".text.a", 0xfc, 4), piece(".rodata.cst8", 8, 8)];
        let err = pack(&pieces, &ROOMS).unwrap_err();
        assert!(err.contains("the largest .rodata.cst8"), "{err}");
        assert_eq!(pack(&pieces[..1], &ROOMS).unwrap()[0].size, 0xfc);
    }

    #[test]
    fn too_much_fails_naming_the_largest_left() {
        let pieces = [piece(ENTRY, 0x20, 4), piece(".text.huge", 0x200, 4)];
        let err = pack(&pieces, &ROOMS).unwrap_err();
        assert!(err.contains("512 bytes over"), "{err}");
        assert!(err.contains(".text.huge (512 bytes)"), "{err}");
    }

    #[test]
    fn the_map_gives_each_section_of_its_output_once() {
        // Lines, not a `\` string, which would drop the columns' indent.
        let map = [
            "             VMA              LMA     Size Align Out     In      Symbol",
            "               0                0       18     8 .dynsym",
            "               0                0       18     8         <internal>:(.dynsym)",
            "         17ec000          17ec000      150     8 .text",
            "         17ec000          17ec000        0     1         __hook_start = .",
            "         17ec000          17ec000      120     4         /x/hook.o:(.text.entry)",
            "         17ec000          17ec000      120     4                 entries",
            "         17ec120          17ec120       28     4         /x/cb.rlib(cb.o):(.text.memcmp)",
            "         17ec148          17ec148        8     8         <internal>:(.rodata.cst8)",
        ]
        .join("\n");
        assert_eq!(
            pieces(&map, ".text"),
            [
                piece(ENTRY, 0x120, 4),
                piece(".text.memcmp", 0x28, 4),
                piece(".rodata.cst8", 8, 8),
            ]
        );
    }

    #[test]
    fn the_script_lays_each_room_in_address_order() {
        let pieces = [
            piece(ENTRY, 0x20, 4),
            piece(".rodata.x", 0x8, 4),
            piece(STARTS, 0x10, 4),
            piece(".text.far", 0x30, 4),
        ];
        let rooms = [
            Space {
                name: "cave",
                at: 0x3000,
                size: 0x40,
            },
            Space {
                name: "far",
                at: 0x2000,
                size: 0x40,
            },
        ];
        let text = script(&rooms, &pack(&pieces, &rooms).unwrap());
        let far = text.find(".far 0x2000").unwrap();
        let cave = text.find(".cave 0x3000").unwrap();
        assert!(far < cave, "{text}");
        assert!(text.contains("    __hook_start = .;\n    KEEP(*(.text.entry))\n"));
        // Code, then the data largest first: the starts, then the constant.
        let data = "    __code_end_cave = .;
    . = ALIGN(4); __starts = .; . += 0x10;
    *(.rodata.x)
";
        assert!(text.contains(data), "{text}");
    }
}
