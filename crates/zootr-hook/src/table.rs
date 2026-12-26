//! The table the seed writes into the game: its header, the progressive
//! lines, how a level is picked, the flags an item sets as it's found, the
//! menu slots Link cycles, and how many twinned holders ([`Spot`]) the seed
//! wrote. The hook only reads it: a cheat that writes it many
//! times a second would put back anything the hook wrote.

use crate::build::Offsets;
#[cfg(not(target_os = "none"))]
use crate::dream::DreamSpec;
use crate::look::Look;
#[cfg(not(target_os = "none"))]
use crate::look::LookSpec;
use crate::low::LOW;
use crate::slots::Slot;
#[cfg(not(target_os = "none"))]
use crate::slots::SlotSpec;
#[cfg(not(target_os = "none"))]
use crate::spots::Spot;
use crate::ui::MAX_SLOTS;

pub const MAGIC: &[u8; 4] = b"ZLTA";

/// The header's flag for a seed whose bombchus need no bomb bag.
pub const FREE_BOMBCHUS: u32 = 1;
/// The header's flag for a seed where Link picks what each shared menu
/// slot (trade, masks, and the Hookshot with Hookshot Select) shows.
pub const MENU_CYCLE: u32 = 4;
/// The header's flag for a seed with ice traps, which spring on Link's
/// update.
pub const ICE_TRAPS: u32 = 8;
/// The header's flag for a seed carrying the mailbox: the app's requests
/// and the dev switches, held on Link's update.
pub const DEV: u32 = 16;
/// The header's flag for a seed whose bombchus need a Bombchu Bag, which
/// sets their own expansion value.
pub const BOMBCHU_BAG: u32 = 32;
/// The header's flag for a seed where child Link wears the boots and
/// tunics: the equipment slots' child test lets their slots through
/// ([`crate::gear_through`]) and he wears the seed's armor for a tunic
/// ([`crate::child_armor`]).
pub const CHILD_GEAR: u32 = 64;
/// The header's flag for a seed where A on a songbook song plays it
/// (`ui::songs`).
pub const ONE_TAP_SONGS: u32 = 128;
/// The seed shuffles these bags, so a Baba's ammo needs its bag first.
pub const SHUFFLED_NUT_BAG: u32 = 256;
pub const SHUFFLED_STICK_BAG: u32 = 512;
/// The seed shuffles lifting: Link lifts nothing until he owns a level
/// of the strength line, the Power Bracelet first.
pub const SHUFFLED_LIFT: u32 = 1024;
/// The seed shuffles swimming: Link voids out of deep water until he owns
/// a level of the scale line, the Bronze Scale first.
pub const SHUFFLED_SWIM: u32 = 2048;
/// The seed shuffles jumping: the game's jump check says no until Link
/// owns Roc's Feather.
pub const SHUFFLED_JUMP: u32 = 4096;
/// The header's flag for a seed with Full Wallets: each wallet arrives
/// full.
pub const FULL_WALLETS: u32 = 8192;
/// The header's flag for a seed with the − menu's Randomizer tab.
pub const RANDOMIZER_TAB: u32 = 16384;
/// The header's flag for a seed with Return to Start: the System page's
/// Warp (N64), and the card that tells a new file about it.
pub const WARP: u32 = 32768;
/// The header's flag for a seed with One-Hit KO: any life Link loses is
/// all of it.
pub const ONE_HIT_KO: u32 = 65536;
/// The header's flags for a seed where a child lifts with the Silver
/// Gauntlets, and with the Golden.
pub const CHILD_SILVER: u32 = 131072;
pub const CHILD_GOLDEN: u32 = 262144;
pub const HEADER: usize = size_of::<Header>();

/// The table's start, little endian like the game.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Header {
    pub magic: [u8; 4],
    /// The seed's settings the hook acts on, like [`FREE_BOMBCHUS`].
    pub flags: u32,
    /// The size of the lines that follow.
    pub size: u32,
    /// The size of the credits after them.
    pub credits: u32,
    /// The size of the [`Slot`]s after them, 0 for none.
    pub slots: u32,
    /// How many [`Spot`]s the seed wrote to GameData.
    pub spots: u32,
    /// The size of the [`Look`] after the slots, 0 for none.
    pub look: u32,
    /// The size of the starts after the look ([`crate::starts`]).
    pub starts: u32,
    /// The size of the Dream World's checks after the starts
    /// ([`crate::dream`]).
    pub dream: u32,
    /// How close Link must walk to a pickup lying in the open for the
    /// known poll to mark it known, in millimetres.
    pub reach: u32,
    /// Link's speed in the Bunny Hood, in percent of his own: 100 or less
    /// leaves it as it is.
    pub bunny: u32,
}

const _: () = assert!(cfg!(target_endian = "little"));

/// What the header's magic says is at `TABLE`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found {
    /// Zero: no table written yet, so every hook leaves the game as it is.
    Nothing,
    Table,
    /// Anything else: a broken install.
    Broken,
}

impl Header {
    /// What the magic says is here.
    pub fn found(&self) -> Found {
        match self.magic {
            [0, 0, 0, 0] => Found::Nothing,
            m if m == *MAGIC => Found::Table,
            _ => Found::Broken,
        }
    }

    /// The size of everything after the header.
    pub fn body(&self) -> usize {
        (self.size + self.credits + self.slots + self.look + self.starts + self.dream) as usize
    }

    /// A copy of the header at the start of `bytes`.
    pub fn read(bytes: &[u8]) -> Self {
        assert!(bytes.len() >= HEADER);
        // SAFETY: the header is plain u32s and bytes, all of it in `bytes`.
        unsafe { bytes.as_ptr().cast::<Self>().read_unaligned() }
    }
}

/// The table at `TABLE`. Each line is a level count, `KEYED` or not,
/// then each level lowest first: the actor it drops, then the pouch name
/// it's owned as, each a length byte and the name with a NUL. A pouch
/// name the same as the drop is `SAME` alone, and so is a drop the same
/// as the level's below.
///
/// The credits follow: each the name's [`fnv`], then the [`Credit`] its
/// find sets. A chest's flow credits a dungeon item by its exact name, so a
/// copy of one is credited here. A hash, not the name, keeps a seed with
/// every copy inside the table's room.
pub struct Table<'a> {
    pub offsets: &'static Offsets,
    pub flags: u32,
    lines: &'a [u8],
    credits: &'a [u8],
    /// The slots Link cycles, in the order the seed wrote them.
    pub slots: [Option<Slot<'a>>; MAX_SLOTS],
    /// How many [`Spot`]s the seed wrote to GameData.
    pub spots: u32,
    pub look: Option<Look<'a>>,
    /// Return to Start's places, see [`crate::starts`].
    pub starts: &'a [u8],
    /// The Dream World's checks, see [`crate::dream`].
    pub dream: &'a [u8],
    /// How close Link must walk to a pickup lying in the open for the
    /// known poll to mark it known, in millimetres.
    pub reach: u32,
    /// Link's speed in the Bunny Hood, see [`Header::bunny`].
    pub bunny: u32,
}

impl<'a> Table<'a> {
    /// The table `header` starts, `body` being what follows it.
    pub fn parse(header: &'a Header, body: &'a [u8]) -> Option<Self> {
        let (lines, rest) = body.split_at_checked(header.size as usize)?;
        let (credits, rest) = rest.split_at_checked(header.credits as usize)?;
        let (slots, rest) = rest.split_at_checked(header.slots as usize)?;
        let (look, rest) = rest.split_at_checked(header.look as usize)?;
        let (starts, rest) = rest.split_at_checked(header.starts as usize)?;
        let dream = rest.get(..header.dream as usize)?;
        (header.magic == *MAGIC).then_some(Self {
            offsets: &crate::RUNTIME,
            flags: header.flags,
            lines,
            credits,
            slots: Slot::parse_all(slots),
            spots: header.spots,
            look: Look::parse(look),
            starts,
            dream,
            reach: header.reach,
            bunny: header.bunny,
        })
    }

    /// What finding `name` sets.
    pub fn credit(&self, name: &[u8]) -> Option<Credit> {
        if self.flags & ICE_TRAPS != 0 && name.starts_with(crate::traps::ITEM.as_bytes()) {
            return Some(Credit::Freeze);
        }
        let hash = fnv(name).to_le_bytes();
        let (entries, _) = self.credits.as_chunks::<CREDIT_SIZE>();
        let entry = entries.iter().find(|e| e[..4] == hash)?;
        Credit::read(entry[4..].first_chunk()?)
    }

    /// Each line: its number, whether it's [`KEYED`], and its levels.
    pub(crate) fn lines(&self) -> impl Iterator<Item = (u16, bool, Levels<'a>)> {
        let mut rest = self.lines;
        (0..).map_while(move |i| {
            let (&n, after) = rest.split_first()?;
            let line = Levels {
                rest: after,
                left: n & !KEYED,
                below: &[],
            };
            rest = line.clone().skip_all().unwrap_or_default();
            Some((i, n & KEYED != 0, line))
        })
    }

    /// The level that drops or is owned as `name`, with its line's number
    /// and levels. A keyed line answers only to its bottom level's drop.
    pub fn find(&self, name: &[u8]) -> Option<(u16, Levels<'a>, Level<'a>)> {
        self.lines().find_map(|(i, keyed, line)| {
            let mut levels = line.clone();
            let level = match keyed {
                true => levels.next().filter(|l| l.drop == key(name)),
                false => levels.find(|l| l.drop == name || l.pouch == name),
            }?;
            Some((i, line, level))
        })
    }
}

/// A level's pouch name the same as its drop, or its drop the same as the
/// level's below: a length no name has.
const SAME: u8 = 0;

/// A line count's bit for a line that acts only on its bottom level's drop,
/// a name nothing but its own holders carry. A grant reaches it by the
/// pouch names above that. A prize chest's ammo is one: a Red Rupee copy,
/// then the ammo once Link owns what fires it.
pub const KEYED: u8 = 0x80;

/// The start of a pouch name that's a BoolExp of the seed's, by that name:
/// whether Link owns anything that fires some ammo. Short, for the table's
/// room.
pub const IF: &str = "If";

/// The start of the Red Rupee copy a holder of ammo drops until Link can
/// fire it. Its number follows, after as many zeros as make the copy as
/// long as the ammo. The table names a copy by the number alone.
pub const AMMO_COPY: &str = "Item_Rando_Ammo";

/// What the table calls the bottom of a keyed line that drops `name`.
fn key(name: &[u8]) -> &[u8] {
    let Some(mut number) = name.strip_prefix(AMMO_COPY.as_bytes()) else {
        return name;
    };
    while let [b'0', rest @ ..] = number {
        number = rest;
    }
    number
}

/// What the Goron City spinning pot holds in a seed that deals it another
/// item: its stand-in, or the first of one per step, whose names all start
/// with this. The bottom drop of the pot's keyed line.
pub const GORON_POT: &str = "Obj_Rando_Pot";

/// What finding an item sets in GameData, by name hash. In the table: a
/// kind byte, the hash, then the value, little endian. A value is two
/// bytes, room enough for the counts credits set: the 1.0.0 table had
/// none to spare once the boss souls were credited.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Credit {
    /// A Bool, set true.
    Bool(u32),
    /// An Int and its saved copy, set to the value.
    Int(u32, i16),
    /// An Int and its saved copy, the value added: a single small key
    /// counts one more for its own dungeon, wherever Link is.
    Add(u32, i16),
    /// An ice trap: Link freezes once he's free to.
    Freeze,
    /// A key ring with its dungeon's boss key: the small key counter set as
    /// [`Self::Int`] does, and the flag [`crate::small_keys::boss`] pairs
    /// with it set true.
    Ring(u32, i16),
}

/// A credit in the table: its name's hash, then the [`Credit`].
const CREDIT_SIZE: usize = 4 + Credit::SIZE;

impl Credit {
    const SIZE: usize = 7;

    fn read(&[kind, h0, h1, h2, h3, v0, v1]: &[u8; Self::SIZE]) -> Option<Self> {
        let hash = u32::from_le_bytes([h0, h1, h2, h3]);
        match kind {
            0 => Some(Self::Bool(hash)),
            1 => Some(Self::Int(hash, i16::from_le_bytes([v0, v1]))),
            2 => Some(Self::Add(hash, i16::from_le_bytes([v0, v1]))),
            3 => Some(Self::Freeze),
            4 => Some(Self::Ring(hash, i16::from_le_bytes([v0, v1]))),
            _ => None,
        }
    }

    #[cfg(not(target_os = "none"))]
    fn bytes(self) -> [u8; Self::SIZE] {
        let (kind, hash, value) = match self {
            Self::Bool(hash) => (0, hash, 0),
            Self::Int(hash, value) => (1, hash, value),
            Self::Add(hash, value) => (2, hash, value),
            Self::Freeze => (3, 0, 0),
            Self::Ring(hash, value) => (4, hash, value),
        };
        let mut out = [kind; Self::SIZE];
        out[1..5].copy_from_slice(&hash.to_le_bytes());
        out[5..].copy_from_slice(&value.to_le_bytes());
        out
    }
}

/// FNV-1a, the hook's name hash.
pub const fn fnv(name: &[u8]) -> u32 {
    let (mut h, mut i) = (0x811c_9dc5_u32, 0);
    while i < name.len() {
        h = (h ^ name[i] as u32).wrapping_mul(0x0100_0193);
        i += 1;
    }
    h
}

/// A line's levels, lowest first.
#[derive(Clone)]
pub struct Levels<'a> {
    rest: &'a [u8],
    left: u8,
    /// What the level below drops.
    below: &'a [u8],
}

impl<'a> Levels<'a> {
    /// What follows the line, or `None` if it runs past the table.
    fn skip_all(mut self) -> Option<&'a [u8]> {
        while self.left > 0 {
            self.next()?;
        }
        Some(self.rest)
    }
}

/// One level. Both names are followed by a NUL in the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level<'a> {
    pub drop: &'a [u8],
    pub pouch: &'a [u8],
}

impl Level<'_> {
    /// Whether it's the bottom of a line of ammo, which the table names by
    /// its number alone ([`AMMO_COPY`]).
    fn is_copy(&self) -> bool {
        self.drop.first().is_some_and(u8::is_ascii_digit)
    }
}

impl<'a> Levels<'a> {
    /// The next name, or `same` where the table says [`SAME`].
    fn name(&mut self, same: &'a [u8]) -> Option<&'a [u8]> {
        match self.rest.split_first()? {
            (&SAME, after) => {
                self.rest = after;
                Some(same)
            }
            _ => take_name(&mut self.rest),
        }
    }
}

/// The name at the start of `rest`, a length byte, the name and a NUL,
/// moving `rest` past it.
pub(crate) fn take_name<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (&len, after) = rest.split_first()?;
    let name = after.get(..len as usize)?;
    *rest = after.get(len as usize + 1..)?;
    Some(name)
}

impl<'a> Iterator for Levels<'a> {
    type Item = Level<'a>;

    fn next(&mut self) -> Option<Level<'a>> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let drop = self.name(self.below)?;
        self.below = drop;
        let pouch = self.name(drop)?;
        Some(Level { drop, pouch })
    }
}

/// What to drop: the level after the highest one Link owns, or the top once
/// he owns it. `owns` gets a pouch name.
pub fn pick<'a>(levels: Levels<'a>, owns: impl Fn(&[u8]) -> bool) -> Option<&'a [u8]> {
    let level = pick_level(levels, owns)?;
    (!level.is_copy()).then_some(level.drop)
}

/// [`pick`]'s level. A supply Link is low on ([`crate::low`]) is given
/// itself, never the level after it.
fn pick_level<'a>(levels: Levels<'a>, owns: impl Fn(&[u8]) -> bool) -> Option<Level<'a>> {
    let (mut give, mut after) = (None, true);
    for l in levels {
        let has = owns(l.pouch);
        let supply = l.pouch.starts_with(LOW.as_bytes());
        if after || has {
            give = Some(l);
        }
        after = has && !supply;
    }
    give
}

/// What a holder of `levels` gives: its level, or for the bottom of a line
/// of ammo the supply Link is lowest on, the stand-in rupee with none low. `None`
/// for that bottom in a seed without supplies: it stays what it is.
pub fn give<'a>(
    table: &Table<'a>,
    levels: Levels<'a>,
    owns: &impl Fn(&[u8]) -> bool,
) -> Option<&'a [u8]> {
    let level = pick_level(levels, owns)?;
    if !level.is_copy() {
        return Some(level.drop);
    }
    let (_, supplies, _) = table.find(LOW.as_bytes())?;
    pick(supplies, |p| p == LOW.as_bytes() || owns(p))
}

/// Each line `added` is a level of and what its chests give once it's
/// owned, as the line's number and the drop name. A keyed line counts it
/// only as a pouch name above its bottom.
pub fn after_grant<'a>(
    table: &Table<'a>,
    added: &[u8],
    owns: &impl Fn(&[u8]) -> bool,
) -> impl Iterator<Item = (u16, &'a [u8])> {
    table.lines().filter_map(move |(i, keyed, line)| {
        let mut levels = line.clone().skip(keyed.into());
        let level = levels.find(|l| match keyed {
            true => l.pouch == added,
            false => l.drop == added || l.pouch == added,
        })?;
        let owns = |p: &[u8]| p == level.pouch || owns(p);
        Some((i, give(table, line, &owns)?))
    })
}

/// A name as the table writes one: its length, its bytes and a 0.
#[cfg(not(target_os = "none"))]
pub(crate) fn push_name(out: &mut Vec<u8>, name: &str) {
    out.push(u8::try_from(name.len()).expect("a name is under 256 bytes"));
    out.extend(name.bytes().chain([0]));
}

/// What a seed's table holds, for [`encode`]. The default is an empty one.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Default)]
pub struct TableSpec<'a> {
    pub flags: u32,
    /// The lines, each lowest level first as (drop, pouch name).
    pub lines: &'a [&'a [(&'a str, &'a str)]],
    /// The `KEYED` lines, the same way.
    pub keyed: &'a [&'a [(&'a str, &'a str)]],
    /// What each item sets as it's found, by name.
    pub credits: &'a [(&'a str, Credit)],
    /// The slots Link cycles.
    pub slots: &'a [SlotSpec<'a>],
    /// The holders the seed writes to GameData: the table has only how many.
    pub spots: &'a [Spot],
    pub look: Option<&'a LookSpec>,
    /// Return to Start's starts ([`crate::starts::bytes`]).
    pub starts: &'a [u8],
    /// The Dream World's checks.
    pub dream: &'a [DreamSpec<'a>],
    /// How close Link comes to a pickup to know it, in millimetres.
    pub reach: u32,
    /// Link's speed in the Bunny Hood, in percent.
    pub bunny: u32,
}

/// The table `spec` says.
#[cfg(not(target_os = "none"))]
pub fn encode(spec: &TableSpec) -> Vec<u8> {
    let &TableSpec {
        flags,
        lines,
        keyed,
        credits,
        slots,
        spots,
        look,
        starts,
        dream,
        reach,
        bunny,
    } = spec;
    let mut body = Vec::new();
    let marked = lines
        .iter()
        .map(|l| (l, 0))
        .chain(keyed.iter().map(|l| (l, KEYED)));
    for (line, mark) in marked {
        let n = u8::try_from(line.len()).ok().filter(|&n| n & KEYED == 0);
        body.push(n.expect("a line has under 128 levels") | mark);
        let mut below = "";
        for &(drop, pouch) in line.iter() {
            for (name, same) in [(drop, below), (pouch, drop)] {
                assert!(!name.is_empty(), "a name isn't empty");
                match name == same {
                    true => body.push(SAME),
                    false => push_name(&mut body, name),
                }
            }
            below = drop;
        }
    }
    let size = body.len();
    for (name, credit) in credits {
        body.extend(fnv(name.as_bytes()).to_le_bytes());
        body.extend(credit.bytes());
    }
    let credits = body.len() - size;
    assert!(
        slots.len() <= MAX_SLOTS,
        "the hook cycles {MAX_SLOTS} slots"
    );
    for slot in slots {
        body.extend(slot.bytes());
    }
    let slot = body.len() - size - credits;
    body.extend(look.map(LookSpec::bytes).unwrap_or_default());
    let look = body.len() - size - credits - slot;
    body.extend(starts);
    let starts = body.len() - size - credits - slot - look;
    body.extend(crate::dream::bytes(dream));
    let dream = body.len() - size - credits - slot - look - starts;
    let words = [size, credits, slot, spots.len(), look, starts, dream]
        .map(|n| u32::try_from(n).expect("table under 4 GB"));
    let mut out = MAGIC.to_vec();
    for v in [flags].into_iter().chain(words).chain([reach, bunny]) {
        out.extend(v.to_le_bytes());
    }
    out.extend(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::slots::tests::{HOOKS, MASKS, SLOT};
    use crate::spots::tests::SPOTS;

    const BAGS: &[(&str, &str)] = &[("Bag_S", "Bag_S"), ("Bag_M", "Bag_M"), ("Bag_L", "Bag_L")];
    const HOOK: &[(&str, &str)] = &[("Hook", "Hook"), ("Long", "Long")];
    /// The known reach the seed writes, in millimetres.
    const REACH: u32 = 8000;
    /// The Bunny Hood's speed the seed writes, in percent.
    const BUNNY: u32 = 130;
    /// Owned under another name.
    const GLOVES: &[(&str, &str)] = &[("Glove_S", "Arm_S"), ("Glove_G", "Arm_G")];
    /// Keyed: a rupee only its holders drop, then seeds once Link owns any
    /// bag.
    const SEEDS: &[(&str, &str)] = &[
        ("Rupee_FakeCopy", "Rupee_FakeCopy"),
        ("Seed", "Bag_S"),
        ("Seed", "Bag_M"),
        ("Seed", "Bag_L"),
    ];
    /// Keyed: a rupee, or the supply Link is low on, until he owns the bow.
    const ARROWS: &[(&str, &str)] = &[("10", "10"), ("Arrow", "If0")];
    /// The supplies.
    const SUPPLIES: &[(&str, &str)] = &[
        (LOW, LOW),
        ("Rupee", LOW),
        ("Chu", "Lo0"),
        ("Bomb", "Lo1"),
        ("Heart", "Lo2"),
    ];
    const CREDITS: &[(&str, Credit)] = &[
        ("Key_01", Credit::Bool(0x1234_5678)),
        ("Key_02", Credit::Int(0xdead_beef, -3)),
        ("Key_03", Credit::Int(0x0bad_f00d, 9)),
        ("Key_04", Credit::Add(0xfeed_face, 1)),
        ("FakeTrap", Credit::Freeze),
        ("Key_05", Credit::Ring(0x0ddb_a115, 5)),
    ];

    fn with_table<T>(f: impl FnOnce(Table) -> T) -> T {
        let bytes = encode(&TableSpec {
            lines: &[HOOK, BAGS, GLOVES],
            keyed: &[SEEDS, ARROWS, SUPPLIES],
            credits: CREDITS,
            slots: &[SLOT, MASKS, HOOKS],
            spots: SPOTS,
            look: Some(&look()),
            starts: &crate::starts::bytes(STARTS, &[]),
            dream: DREAM,
            reach: REACH,
            bunny: BUNNY,
            ..Default::default()
        });
        let header = Header::read(&bytes);
        assert_eq!(header.body(), bytes.len() - HEADER);
        assert_eq!(header.spots as usize, SPOTS.len());
        assert_eq!(header.reach, REACH);
        assert_eq!(header.bunny, BUNNY);
        f(Table::parse(&header, &bytes[HEADER..]).unwrap())
    }

    const STARTS: &[crate::starts::StartSpec] = &[crate::starts::StartSpec {
        from: crate::starts::Place::Child,
        to: Some(crate::starts::Arrival {
            map: "FakeForest_Child",
            spot: "FakeBed",
            boot: "FakeWarp_Arrive",
            ask: "FakeAsk",
            warp: true,
        }),
    }];

    const DREAM: &[DreamSpec] = &[DreamSpec {
        placement: 42,
        flag: 0x1234_5678,
        vanilla: "FakeGold",
    }];

    #[test]
    fn the_dream_checks_come_last_and_whole() {
        with_table(|t| {
            let found = crate::dream::find(t.dream, 42);
            assert_eq!(found, Some((0x1234_5678, &b"FakeGold"[..])));
        });
    }

    #[test]
    fn the_starts_come_whole() {
        with_table(|t| {
            let (_, to) =
                crate::starts::find(&[], t.starts, b"FakeField_Child", None, true).unwrap();
            assert_eq!(
                (to.map, to.spot),
                (&b"FakeForest_Child"[..], &b"FakeBed"[..])
            );
            assert!(t.look.is_some(), "the look before them is whole too");
        })
    }

    fn give(owned: &[&str], name: &str) -> Option<String> {
        with_table(|t| {
            let (_, line, _) = t.find(name.as_bytes())?;
            let owns = |l: &[u8]| owned.iter().any(|o| o.as_bytes() == l);
            super::give(&t, line, &owns).map(|l| String::from_utf8(l.to_vec()).unwrap())
        })
    }

    #[test]
    fn ammo_link_cant_fire_gives_the_supply_hes_low_on() {
        let copy = format!("{AMMO_COPY}00010");
        let arrows = |owned: &[&str]| give(owned, &copy).unwrap();
        assert_eq!(arrows(&[]), "Rupee");
        assert_eq!(arrows(&["Lo0"]), "Chu");
        assert_eq!(arrows(&["Lo1"]), "Bomb");
        assert_eq!(arrows(&["Lo2"]), "Heart");
        assert_eq!(arrows(&["Lo1", "If0"]), "Arrow");
        // Another number is another line, and no supply reaches a line that
        // isn't ammo's.
        assert_eq!(give(&[], &format!("{AMMO_COPY}001")), None);
        let seeds = give(&["Lo1"], "Rupee_FakeCopy");
        assert_eq!(seeds.as_deref(), Some("Rupee_FakeCopy"));
    }

    #[test]
    fn ammos_copy_stays_as_it_is_without_supplies() {
        let bytes = encode(&TableSpec {
            keyed: &[ARROWS],
            ..Default::default()
        });
        let header = Header::read(&bytes);
        let t = Table::parse(&header, &bytes[HEADER..]).unwrap();
        let copy = format!("{AMMO_COPY}10");
        let (_, line, _) = t.find(copy.as_bytes()).unwrap();
        assert_eq!(super::give(&t, line.clone(), &|_| false), None);
        assert_eq!(pick(line.clone(), |_| false), None);
        assert_eq!(super::give(&t, line, &|p| p == b"If0"), Some(&b"Arrow"[..]));
    }

    #[test]
    fn a_supplys_own_holder_is_no_level_of_the_supplies() {
        assert_eq!(give(&["Lo0"], "Bomb"), None);
    }

    #[test]
    fn the_table_round_trips() {
        with_table(|t| {
            assert_eq!(t.reach, REACH);
            let (_, gloves, _) = t.find(b"Glove_G").unwrap();
            let gloves: Vec<_> = gloves.collect();
            let level = |drop, pouch| Level { drop, pouch };
            assert_eq!(
                gloves,
                [
                    level(&b"Glove_S"[..], &b"Arm_S"[..]),
                    level(b"Glove_G", b"Arm_G")
                ]
            );
            assert!(t.find(b"Bag").is_none());
            assert_eq!(t.find(b"Arm_S").unwrap().2, gloves[0]);
        });
    }

    #[test]
    fn a_pouch_name_the_same_as_its_drop_is_written_once() {
        let size = |line| {
            encode(&TableSpec {
                lines: &[line],
                reach: REACH,
                bunny: BUNNY,
                ..Default::default()
            })
            .len()
        };
        // Two levels each: the gloves' write both names (a length byte,
        // the name, a NUL), the hook's its name and a [`SAME`] byte.
        let named = |n: &str| n.len() + 2;
        let gloves = 2 * (named("Glove_S") + named("Arm_S"));
        let hook = 2 * (named("Hook") + 1);
        assert_eq!(size(GLOVES) - size(HOOK), gloves - hook);
        with_table(|t| {
            let (_, levels, _) = t.find(b"Long").unwrap();
            let pouches: Vec<_> = levels.map(|l| l.pouch).collect();
            assert_eq!(pouches, [&b"Hook"[..], b"Long"]);
        });
    }

    /// So the hook, which tells levels apart by where their drop's name is,
    /// doesn't remake a holder that already shows the next one's.
    #[test]
    fn levels_that_drop_the_same_share_its_name() {
        with_table(|t| {
            let (_, levels, _) = t.find(b"Rupee_FakeCopy").unwrap();
            let levels: Vec<_> = levels.map(|l| (l.drop, l.pouch)).collect();
            let want = SEEDS.iter().map(|(d, p)| (d.as_bytes(), p.as_bytes()));
            assert_eq!(levels, want.collect::<Vec<_>>());
            assert_eq!(levels[1].0.as_ptr(), levels[3].0.as_ptr());
        });
    }

    #[test]
    fn levels_come_in_order_whatever_the_chest_names() {
        for &(chest, _) in BAGS {
            assert_eq!(give(&[], chest).unwrap(), "Bag_S");
            assert_eq!(give(&["Bag_S"], chest).unwrap(), "Bag_M");
            assert_eq!(give(&["Bag_S", "Bag_M"], chest).unwrap(), "Bag_L");
            assert_eq!(give(&["Bag_S", "Bag_M", "Bag_L"], chest).unwrap(), "Bag_L");
        }
    }

    #[test]
    fn a_pick_asks_after_each_level_once() {
        with_table(|t| {
            let (_, line, _) = t.find(b"Bag_S").unwrap();
            let asked = core::cell::Cell::new(0);
            let owns = |l: &[u8]| {
                asked.set(asked.get() + 1);
                l == b"Bag_S"
            };
            assert_eq!(pick(line, owns), Some(&b"Bag_M"[..]));
            assert_eq!(asked.get(), BAGS.len());
        });
    }

    #[test]
    fn the_highest_owned_level_decides_even_with_a_gap() {
        assert_eq!(give(&["Bag_M"], "Bag_S").unwrap(), "Bag_L");
        assert_eq!(give(&["Bag_S", "Bag_L"], "Bag_S").unwrap(), "Bag_L");
        assert_eq!(give(&["Hook"], "Hook").unwrap(), "Long");
    }

    #[test]
    fn ownership_goes_by_pouch_name() {
        assert_eq!(give(&["Glove_S"], "Glove_S").unwrap(), "Glove_S");
        assert_eq!(give(&["Arm_S"], "Glove_S").unwrap(), "Glove_G");
    }

    #[test]
    fn names_outside_every_line_are_left_alone() {
        assert_eq!(give(&[], "Fake_Arrow_Fire"), None);
    }

    fn granted(owned: &[&str], added: &str) -> Option<(u16, String)> {
        with_table(|t| {
            let owns = |l: &[u8]| owned.iter().any(|o| o.as_bytes() == l);
            let (line, next) = after_grant(&t, added.as_bytes(), &owns).next()?;
            Some((line, String::from_utf8(next.to_vec()).unwrap()))
        })
    }

    #[test]
    fn a_grant_counts_the_added_level_as_owned() {
        assert_eq!(granted(&[], "Bag_S").unwrap(), (1, "Bag_M".into()));
        assert_eq!(granted(&["Bag_S"], "Bag_M").unwrap(), (1, "Bag_L".into()));
        assert_eq!(granted(&[], "Long").unwrap(), (0, "Long".into()));
        assert_eq!(granted(&[], "Arrow"), None);
    }

    #[test]
    fn a_grant_matches_the_drop_or_the_pouch_name() {
        assert_eq!(granted(&[], "Glove_S").unwrap(), (2, "Glove_G".into()));
        assert_eq!(granted(&[], "Arm_S").unwrap(), (2, "Glove_G".into()));
    }

    #[test]
    fn a_keyed_line_answers_only_to_its_bottom_drop() {
        assert_eq!(give(&[], "Rupee_FakeCopy").unwrap(), "Rupee_FakeCopy");
        assert_eq!(give(&["Bag_M"], "Rupee_FakeCopy").unwrap(), "Seed");
        // The bags' own line, never the keyed one.
        assert_eq!(give(&[], "Bag_S").unwrap(), "Bag_S");
        assert_eq!(give(&["Bag_S"], "Seed"), None);
    }

    #[test]
    fn a_grant_reaches_every_line_it_owns_a_level_of() {
        let all = |owned: &[&str], added: &str| {
            with_table(|t| {
                let owns = |l: &[u8]| owned.iter().any(|o| o.as_bytes() == l);
                (after_grant(&t, added.as_bytes(), &owns))
                    .map(|(line, next)| (line, String::from_utf8(next.to_vec()).unwrap()))
                    .collect::<Vec<_>>()
            })
        };
        let seeds = (3, "Seed".to_owned());
        assert_eq!(all(&[], "Bag_S"), [(1, "Bag_M".into()), seeds.clone()]);
        assert_eq!(all(&["Bag_S"], "Bag_L"), [(1, "Bag_L".into()), seeds]);
        // Its own copy and its ammo don't reach it.
        assert_eq!(all(&[], "Rupee_FakeCopy"), []);
        assert_eq!(all(&[], "Seed"), []);
    }

    #[test]
    fn a_wrong_magic_is_no_table() {
        let mut bytes = encode(&TableSpec {
            lines: &[HOOK],
            reach: REACH,
            bunny: BUNNY,
            ..Default::default()
        });
        bytes[0] = b'X';
        assert!(Table::parse(&Header::read(&bytes), &bytes[HEADER..]).is_none());
    }

    #[test]
    fn a_credit_reads_back_with_its_kind_and_value() {
        with_table(|t| {
            for &(name, credit) in CREDITS {
                assert_eq!(t.credit(name.as_bytes()), Some(credit));
            }
            assert_eq!(t.credit(b"Key_0"), None);
            assert_eq!(t.credit(b"Hook"), None);
        });
    }

    #[test]
    fn every_trap_freezes_without_an_entry_while_ice_traps_is_on() {
        let trap = format!("{}042", crate::traps::ITEM);
        let credit = |flags| {
            let bytes = encode(&TableSpec {
                flags,
                lines: &[HOOK],
                credits: CREDITS,
                reach: REACH,
                bunny: BUNNY,
                ..Default::default()
            });
            let header = Header::read(&bytes);
            let t = Table::parse(&header, &bytes[HEADER..]).unwrap();
            (t.credit(trap.as_bytes()), t.credit(b"Key_01"))
        };
        let key = Some(Credit::Bool(0x1234_5678));
        assert_eq!(credit(ICE_TRAPS), (Some(Credit::Freeze), key));
        assert_eq!(credit(0), (None, key));
    }

    #[test]
    fn credits_stay_out_of_the_lines() {
        with_table(|t| assert!(t.find(b"Key_01").is_none()));
    }

    #[test]
    fn a_zero_magic_is_nothing_ours_a_table_and_any_other_broken() {
        let mut bytes = encode(&TableSpec {
            lines: &[HOOK],
            reach: REACH,
            bunny: BUNNY,
            ..Default::default()
        });
        assert_eq!(Header::read(&bytes).found(), Found::Table);
        bytes[..4].copy_from_slice(&[0; 4]);
        assert_eq!(Header::read(&bytes).found(), Found::Nothing);
        bytes[0] = b'X';
        assert_eq!(Header::read(&bytes).found(), Found::Broken);
    }

    #[test]
    fn a_table_cut_short_is_no_table() {
        let bytes = encode(&TableSpec {
            lines: &[HOOK],
            credits: CREDITS,
            slots: &[SLOT],
            spots: SPOTS,
            reach: REACH,
            bunny: BUNNY,
            ..Default::default()
        });
        let header = Header::read(&bytes);
        let cut = &bytes[HEADER..bytes.len() - 1];
        assert!(Table::parse(&header, cut).is_none());
    }

    fn look() -> LookSpec {
        let sizes = crate::look::ShellSizes {
            masks: [1 << 12 | 3, 1 << 13 | 3],
            values: [0x0100_0040, 0x6b],
            value_at: 16,
            count: 2,
        };
        LookSpec {
            sizes,
            records: vec![0x10, 0x30],
        }
    }

    #[test]
    fn the_look_reads_back_after_the_slot() {
        with_table(|t| {
            let read = t.look.unwrap();
            assert_eq!(read.sizes, look().sizes);
            assert_eq!(read.records().collect::<Vec<_>>(), [0x10, 0x30]);
            let cells = t.slots.iter().flatten().map(|s| s.cell);
            assert_eq!(cells.collect::<Vec<_>>(), [22, 12, 7]);
        });
    }

    #[test]
    fn a_table_without_a_slot_has_none() {
        let bytes = encode(&TableSpec {
            lines: &[HOOK],
            credits: CREDITS,
            reach: REACH,
            bunny: BUNNY,
            ..Default::default()
        });
        let header = Header::read(&bytes);
        assert!(
            Table::parse(&header, &bytes[HEADER..])
                .unwrap()
                .slots
                .iter()
                .all(Option::is_none)
        );
    }
}
