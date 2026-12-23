//! Our code in the game: the hook from `zootr-hook` and its table, written
//! into `main` by a cheat file, an exefs patch, and an IPS for a Switch.
//! Each build of the game has its own [`Hook`]: its offsets, `main`'s
//! build ID, and the code `build.rs` compiled against them. The sites and
//! the table are built here; `files` writes them out and manages the files.

use anyhow::{Result, ensure};
pub use zootr_hook::OFFSETS;
use zootr_hook::dream::DreamSpec;
use zootr_hook::look::LookSpec;
use zootr_hook::{Build, Credit, DEV, MENU_CYCLE, Spot, V65536, V131072, encode};

use crate::game::Release;
use crate::gamedata::heap::BREAKABLES_MB;
use crate::menu_slots;

mod files;
mod rooms;
pub use files::{EXEFS, SeedTable, carries_table, exefs, install, remove, remove_cheat, split};
pub use rooms::needs;
use rooms::{Code, Linked};

/// How close Link must walk to a pickup lying in the open for the known
/// poll to mark it known, in millimetres: the pot reach, an established
/// value, settled by play. Table data, so tuning it regenerates the
/// seed's table alone and never rebuilds the patch.
const KNOWN_REACH_MM: u32 = 8000;
/// The Bunny Hood's speed that changes nothing, in percent.
pub const VANILLA_SPEED: u32 = 100;

/// The hook as `build.rs` built it for one build of the game.
pub struct Hook {
    pub release: Release,
    /// The offsets it was compiled against, which the patch is written for.
    pub build: Build,
    /// `main`'s build ID, as its NSO header's 32 byte field holds it. Its
    /// first 8 bytes name the cheat file and the rest, trailing zeros left
    /// out, the exefs patch's `@nsobid`, so a build these offsets weren't
    /// found in never loads either.
    pub id: [u8; 32],
    /// Where `main`'s build ID note holds [`Hook::note`], from the start of
    /// `main`: the live tools read it to tell which build is running.
    pub id_at: u32,
    /// Its code, packed into the rooms by `build.rs`.
    linked: Linked,
}

/// Each build's hook, in [`Release`]'s order.
static HOOKS: [Hook; 2] = [
    Hook {
        release: Release::V100,
        build: V65536,
        id: [
            0x33, 0xfa, 0x6c, 0x2c, 0x23, 0x84, 0x82, 0x82, 0xa7, 0x7e, 0x8b, 0x88, 0xa0, 0xa9,
            0x3f, 0x48, 0x87, 0xc5, 0x59, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        id_at: 0x47e_8240,
        linked: include!(concat!(env!("OUT_DIR"), "/v65536/rooms.rs")),
    },
    Hook {
        release: Release::V111,
        build: V131072,
        id: [
            0xe0, 0xf3, 0xcc, 0xfa, 0xf5, 0x00, 0x65, 0xae, 0x4e, 0xa0, 0x1e, 0xb5, 0xae, 0xb1,
            0x3b, 0x1a, 0x45, 0xda, 0x33, 0x48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        id_at: 0x484_c06c,
        linked: include!(concat!(env!("OUT_DIR"), "/v131072/rooms.rs")),
    },
];

/// Bytes to write at an offset into `main`.
#[derive(Debug, PartialEq)]
pub struct Patch {
    pub at: u32,
    pub bytes: Vec<u8>,
}

/// `bl to`, or `b to` without `link`, placed at `from`.
fn branch(from: u32, to: u32, link: bool) -> [u8; 4] {
    let delta = i64::from(to) - i64::from(from);
    assert!(
        delta % 4 == 0 && (-(1 << 27)..1 << 27).contains(&delta),
        "branch out of range"
    );
    let op = if link { 0x9400_0000 } else { 0x1400_0000 };
    (op | ((delta >> 2) as u32 & 0x03ff_ffff)).to_le_bytes()
}

/// `bytes` at `at`, padded to a word, or an error past `end` naming
/// `release`'s `what`.
fn fit(at: u32, mut bytes: Vec<u8>, end: u32, release: Release, what: &str) -> Result<Patch> {
    // Writes go a word at a time.
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    let free = (end - at) as usize;
    ensure!(
        bytes.len() <= free,
        "the {} {what} needs {} bytes, {free} are free",
        release.name(),
        bytes.len()
    );
    Ok(Patch { at, bytes })
}

/// The table's writes: its body, then its magic, so a table caught
/// halfway never parses. The table is whole words.
fn table_writes(Patch { at, mut bytes }: Patch) -> [Patch; 2] {
    let body = bytes.split_off(4);
    [
        Patch {
            at: at + 4,
            bytes: body,
        },
        Patch { at, bytes },
    ]
}

impl Hook {
    /// The hook built for `release`.
    pub fn of(release: Release) -> &'static Self {
        match release {
            Release::V100 => &HOOKS[0],
            Release::V111 => &HOOKS[1],
        }
    }

    /// Every build's hook.
    pub fn all() -> &'static [Self] {
        &HOOKS
    }

    /// The build ID as `main`'s note holds it: [`Hook::id`] without the
    /// header's zero padding.
    pub fn note(&self) -> &[u8] {
        &self.id[..20]
    }

    /// The calls and hooked functions, each branching to its hook entry.
    fn sites(&self) -> impl Iterator<Item = Patch> + use<> {
        let b = &self.build;
        let cave = b.regions.cave;
        let wrapped = wraps(b, self.release)
            .into_iter()
            .flat_map(|w| w.calls.iter().map(move |c| (c.at, w.entry, c.link)));
        let bodies = (bodies(b, self.release).into_iter()).map(|body| (body.at, body.entry, true));
        let calls = calls(b)
            .into_iter()
            .chain(npad_calls(b))
            .chain(gear::sites(b));
        let calls = calls.map(|(at, entry)| (at, entry, true));
        let hood = hood_calls(b).map(|(at, entry)| (at, entry, true));
        let hooks = (hooks(b).into_iter())
            .chain(leaves(b).map(|l| (l.function, l.entry)))
            .chain(znx::sites(b))
            .map(|(at, entry)| (at, entry, false));
        calls
            .chain(hooks)
            .chain(wrapped)
            .chain(bodies)
            .chain(hood)
            .map(move |(at, entry, link)| Patch {
                at,
                bytes: branch(at, cave + entry, link).to_vec(),
            })
            .chain(guides(b))
            .chain([Patch {
                at: b.sizes.breakables,
                bytes: breakables(BREAKABLES_MB).to_le_bytes().to_vec(),
            }])
    }

    /// What the patch writes at `at`, if it's one of the calls and hooked
    /// functions' sites: a hooked function's `pacibsp`, a body hook's
    /// point, a call.
    pub fn site(&self, at: u32) -> Option<Vec<u8>> {
        self.sites().find(|p| p.at == at).map(|p| p.bytes)
    }

    /// The skips, the hook, its far code and every call site: the same for
    /// every seed, since each hook entry checks its own setting in the
    /// table. A game that builds the exefs patch in rebuilds only when this
    /// changes.
    pub fn code_patches(&self) -> Result<Vec<Patch>> {
        Ok(self.code()?.into_iter().chain(self.sites()).collect())
    }

    /// `patches` without the − menu's Randomizer tab: its sites left out,
    /// so the game's own − branch builds its three tabs. The one way the
    /// code patch differs, by the player's app setting, for a game whose
    /// other mods hook the same − menu (the tab toggle spec).
    pub fn without_tab(&self, patches: Vec<Patch>) -> Vec<Patch> {
        let tab = znx::sites(&self.build).map(|(at, _)| at);
        (patches.into_iter())
            .filter(|p| !tab.contains(&p.at))
            .collect()
    }

    /// [`Hook::patches`] for a seed with the progressive lines, `flags`,
    /// `spots` and every shared slot, and nothing else.
    pub(crate) fn plain(&self, flags: u32, spots: &[Spot]) -> Result<Vec<Patch>> {
        self.patches(
            &crate::progressive::LINES,
            &[],
            flags,
            &[],
            spots,
            None,
            &[],
            &[],
            &menu_slots::Cycled::every(),
            VANILLA_SPEED,
        )
    }

    /// The skips, the hook, its table for `lines`, the
    /// [`zootr_hook::KEYED`] lines `keyed`, `flags` (with [`DEV`] always, so
    /// the mailbox answers in every seed), `credits`, `spots`, the ice
    /// traps' `look`, Return to Start's `starts`, the Dream World's checks
    /// `dream` and the shared slots `cycled` (with [`MENU_CYCLE`]), then the
    /// calls and function hooks that reach it, every one in every seed.
    #[allow(clippy::too_many_arguments)]
    pub fn patches<A: AsRef<str>>(
        &self,
        lines: &[&[(A, A)]],
        keyed: &[Vec<(String, String)>],
        flags: u32,
        credits: &[(&str, Credit)],
        spots: &[Spot],
        look: Option<&LookSpec>,
        starts: &[u8],
        dream: &[DreamSpec],
        cycled: &menu_slots::Cycled,
        bunny: u32,
    ) -> Result<Vec<Patch>> {
        let owned: Vec<Vec<(&str, &str)>> = (lines.iter())
            .map(|l| l.iter().map(|(a, b)| (a.as_ref(), b.as_ref())).collect())
            .collect();
        let lines: Vec<&[(&str, &str)]> = owned.iter().map(Vec::as_slice).collect();
        let keyed: Vec<Vec<(&str, &str)>> = (keyed.iter())
            .map(|l| l.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect())
            .collect();
        let keyed: Vec<&[(&str, &str)]> = keyed.iter().map(Vec::as_slice).collect();
        let flags = flags | DEV;
        let actors = match flags & MENU_CYCLE {
            0 => Vec::new(),
            _ => cycled.actors(),
        };
        let slots = cycled.specs(&actors);
        let table = encode(
            flags,
            &lines,
            &keyed,
            credits,
            &slots,
            spots,
            look,
            starts,
            dream,
            KNOWN_REACH_MM,
            bunny,
        );
        let r = &self.build.regions;
        let table = fit(r.table, table, r.table_end, self.release, "table")?;
        Ok((self.code()?.into_iter())
            .chain(table_writes(table))
            .chain(self.sites())
            .collect())
    }
}

#[cfg(test)]
mod conversion;
#[cfg(all(test, feature = "emu"))]
mod emu;
mod gear;
mod hooked;
#[cfg(test)]
mod pack;
mod sites;
use sites::*;
mod guide;
mod znx;
use guide::guides;

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::progressive;
    use crate::settings::Sizes;
    use zootr_hook::{FREE_BOMBCHUS, HEADER, Header, ICE_TRAPS, MAGIC, Table, fnv};

    use super::*;

    /// The GNU build ID note's header: name size 4, ID size 20, type 3,
    /// "GNU". The linker puts the ID the NSO header names after it.
    const NOTE: [u8; 16] = [4, 0, 0, 0, 20, 0, 0, 0, 3, 0, 0, 0, b'G', b'N', b'U', 0];

    #[test]
    fn each_release_names_its_build_id_and_carries_it() {
        for release in [crate::game::Release::V100, crate::game::Release::V111] {
            let id = &Hook::of(release).id[..20];
            let Some((nso, image)) = crate::game::dumped_main(release) else {
                return;
            };
            assert_eq!(nso.build_id[..20], *id, "{}", release.name());
            assert!(nso.build_id[20..].iter().all(|&b| b == 0));
            let note = image.windows(16).position(|w| w == NOTE).unwrap() + 16;
            assert_eq!(image[note..note + 20], *id, "{}", release.name());
        }
    }

    /// Every flag that adds a site.
    pub(super) const ALL: u32 = MENU_CYCLE;
    /// A holder that stands until picked, which adds the take's site.
    pub(super) const SPOT: Spot = Spot {
        flag: 1,
        name: 2,
        at: [3, 4, 5],
        placed: 6,
        twin: 7,
        held: 8,
        far: 9,
        follows: false,
        known: 10,
        map: 0,
    };
    /// The 1.1.1 hook, which most tests check: the 1.0.0 one is the same
    /// code against other offsets.
    pub(super) fn v111() -> &'static Hook {
        Hook::of(Release::V111)
    }

    #[test]
    fn the_hooks_seed_hash_is_the_deku_seeds_name() {
        if crate::game::no_names() {
            return;
        }
        let name = crate::known::actor::SHOOTABLE_DEKU_SEED.get();
        assert_eq!(ounce_formats::murmur3(name), zootr_hook::DEKU_SEED);
    }

    #[test]
    fn each_release_has_its_own_hook() {
        for h in Hook::all() {
            assert_eq!(Hook::of(h.release).release, h.release);
        }
        let [a, b] = [Release::V100, Release::V111].map(Hook::of);
        assert_ne!(a.id, b.id);
        assert_ne!(a.build.regions.cave, b.build.regions.cave);
        assert_eq!(b.build.regions.cave, OFFSETS.regions.cave);
    }

    /// Every Dream World chest dealt, each with its Gold Rupee.
    fn every_dream_chest() -> Vec<DreamSpec<'static>> {
        (crate::dream::CHESTS.iter())
            .map(|chest| DreamSpec {
                placement: chest.hash(),
                flag: u32::MAX,
                vanilla: crate::known::actor::T_BOX_RUPEE_GOLD.get(),
            })
            .collect()
    }

    /// The most keyed lines a seed with packs of `sizes` can write: one for
    /// each ammo a chest can hold, the supplies', and the longest the spinning
    /// pot can have. A chest holds what a pool deals, or its own item when it
    /// stays out of the shuffle. Their names come from the dump: without one
    /// there are none.
    fn fullest_lines(sizes: Sizes) -> Vec<Vec<(String, String)>> {
        let Some(romfs) = crate::game::dev_dump() else {
            return Vec::new();
        };
        let lines = crate::progressive::Lines {
            packs: sizes,
            ..crate::progressive::Lines::widest(false)
        };
        let new_game = crate::start_edits::new_game(&crate::ledger::every_shuffle()).unwrap();
        let own: BTreeSet<_> = (crate::roster::dealt(&romfs, &new_game).unwrap().into_iter())
            .filter(|c| crate::checks::is_chest(&c.holder))
            .flat_map(|c| [Some(c.item), c.substitute])
            .flatten()
            .collect();
        let forms = || crate::ammo::NEEDS.iter().map(|(a, _)| a.get());
        let packed = |a| crate::packs::given(sizes, a).map_or(a, |pack| pack.get());
        let dealt: BTreeSet<_> = forms().map(packed).collect();
        let held = forms().filter(|&a| own.contains(a) || dealt.contains(a));
        let ammo = held.map(|a| crate::ammo::line(a, lines).unwrap());
        let size =
            |l: &Vec<(String, String)>| -> usize { l.iter().map(|(a, b)| a.len() + b.len()).sum() };
        // Dealt any item shown a step at a time.
        let steps = (crate::progressive::LINES.iter()).map(|l| l[0].0.get());
        let pot = steps.chain(dealt.iter().copied()).filter_map(|i| {
            let dealt = crate::checks::Drop::from(i.to_owned());
            let drops = [(crate::goron_pot::HASH.hash(), dealt)].into();
            crate::goron_pot::line(&drops, lines)
        });
        let pot = pot.max_by_key(size);
        ammo.chain(crate::low::line(lines)).chain(pot).collect()
    }

    #[test]
    fn the_fullest_table_fits() {
        use crate::copies::as_credits;
        use crate::settings::{DungeonKeys, SilverRupees};
        let sizes = <Sizes as clap::ValueEnum>::value_variants();
        let fullest: Vec<_> = sizes.iter().map(|&s| (s, fullest_lines(s))).collect();
        // An Archipelago seed's ice traps: a look sized by its shells.
        let ice_trap_look = LookSpec {
            sizes: zootr_hook::look::Sizes {
                masks: [0; 2],
                values: [0; 2],
                value_at: 0,
                count: crate::ice_traps::SHELLS as u32,
            },
            records: vec![0; crate::ice_traps::SHELLS],
        };
        // The starts with the longest names a spawn can roll.
        let spawns = match crate::game::dev_dump() {
            Some(romfs) => {
                let table = crate::entrances::Table::read(&romfs).unwrap();
                let book = crate::rules::Book::load().unwrap();
                let pool = crate::entrances::SpawnPool::read(&romfs, &table, &book).unwrap();
                pool.longest()
            }
            None => crate::entrances::Spawns::default(),
        };
        let starts = crate::return_start::seed_bytes(&spawns, &[0; 8]);
        for h in Hook::all() {
            for (keys, silver) in [
                DungeonKeys::Vanilla,
                DungeonKeys::Rings,
                DungeonKeys::Singles,
            ]
            .into_iter()
            .flat_map(|k| [SilverRupees::Shuffled, SilverRupees::Pouches].map(|s| (k, s)))
            {
                // Every credit a seed can write: keys, maps and compasses
                // moved, and silver rupees and Triforce pieces as items.
                let mut credits = crate::key_tints::credits(
                    true.into(),
                    &crate::keys::KeyModes::fixed(keys),
                    true,
                );
                credits.extend(as_credits(crate::map_copies::sets()));
                credits.extend(as_credits(crate::silver::items::sets(silver)));
                let hunt = crate::settings::Hunt::new(1, 1).unwrap();
                credits.extend(as_credits(crate::hunt::piece::sets(Some(hunt))));
                let credits: Vec<_> = credits.iter().map(|(n, c)| (n.as_str(), *c)).collect();
                for (packs, keyed) in &fullest {
                    let p = h.patches(
                        &progressive::LINES,
                        keyed,
                        ALL,
                        &credits,
                        &[SPOT],
                        Some(&ice_trap_look),
                        &starts,
                        &every_dream_chest(),
                        &menu_slots::Cycled::every(),
                        150,
                    );
                    assert!(
                        p.is_ok(),
                        "{} {keys:?} {silver:?} {packs:?}: {}",
                        h.release.name(),
                        p.unwrap_err()
                    );
                }
            }
        }
    }

    /// Where the table's two writes start in `patches`: after the skips and
    /// the hook's rooms.
    pub(super) const TABLE_AT: usize = skips(&OFFSETS).len() + OFFSETS.regions.rooms().len();
    /// Where the sites start in `patches`, after the table.
    pub(super) const SITES_AT: usize = TABLE_AT + 2;

    /// `h`'s `patches` without its table's two writes.
    fn without_table(h: &Hook, p: Vec<Patch>) -> Vec<Patch> {
        let r = &h.build.regions;
        p.into_iter()
            .filter(|p| !(r.table..r.table_end).contains(&p.at))
            .collect()
    }

    #[test]
    fn every_seed_writes_the_same_code_whatever_its_settings() {
        for h in Hook::all() {
            let code = h.code_patches().unwrap();
            for (flags, spots) in [(0, &[][..]), (ALL | ICE_TRAPS | FREE_BOMBCHUS, &[SPOT])] {
                let p = h.plain(flags, spots);
                assert_eq!(without_table(h, p.unwrap()), code, "{flags}");
            }
        }
    }

    #[test]
    fn every_seed_s_table_answers_the_mailbox() {
        for h in Hook::all() {
            let table = h.build.regions.table;
            let p = h.plain(0, &[]).unwrap();
            let magic = p.iter().find(|p| p.at == table).unwrap();
            let body = p.iter().find(|p| p.at == table + 4).unwrap();
            let header = Header::read(&[&magic.bytes[..], &body.bytes].concat());
            assert_ne!(header.flags & DEV, 0);
        }
    }

    #[test]
    fn the_code_and_table_go_in_their_places_and_read_back() {
        for h in Hook::all() {
            let r = &h.build.regions;
            let p = h.plain(0, &[]).unwrap();
            let rooms = &p[TABLE_AT - r.rooms().len()..TABLE_AT];
            for ((room, code), p) in h.linked().zip(rooms) {
                let len = code.bytes.len().next_multiple_of(4);
                assert_eq!((p.at, p.bytes.len()), (room.at, len), "{}", room.name);
            }
            let [body, magic, ..] = &p[TABLE_AT..] else {
                panic!("patches")
            };
            assert_eq!((magic.at, &magic.bytes[..]), (r.table, &MAGIC[..]));
            assert_eq!(magic.at % 8, 0, "the header is read in place");
            assert_eq!(body.at, r.table + 4);
            let bytes = [&magic.bytes[..], &body.bytes].concat();
            let header = Header::read(&bytes);
            let lines = &bytes[HEADER..][..header.size as usize];
            let table = Table::parse(&header, lines).unwrap();
            for line in progressive::LINES {
                let (_, read, _) = table.find(line[1].0.as_bytes()).unwrap();
                let read: Vec<_> = read.collect();
                let names: Vec<_> = read.iter().map(|l| (l.drop, l.pouch)).collect();
                let want: Vec<_> = line
                    .iter()
                    .map(|(d, p)| (d.as_bytes(), p.as_bytes()))
                    .collect();
                assert_eq!(names, want);
            }
        }
    }

    #[test]
    fn calls_and_hooks_branch_to_the_hook() {
        for h in Hook::all() {
            let b = &h.build;
            let p = h.plain(ALL, &[SPOT]);
            let p = p.unwrap();
            assert_eq!(p[SITES_AT..], h.sites().collect::<Vec<_>>());
            let at = |i: usize| u32::from_le_bytes(p[SITES_AT + i].bytes[..].try_into().unwrap());
            assert_eq!(at(0) >> 26, 0b100101, "a call stays a bl");
            assert_eq!(
                at(calls(b).len() + npad_calls(b).len() + gear::sites(b).len()) >> 26,
                0b000101,
                "a hook is a b"
            );
            let site = |at: u32| p.iter().find(|p| p.at == at).unwrap().bytes.clone();
            for (at, entry) in hood_calls(b) {
                assert_eq!(
                    site(at),
                    branch(at, b.regions.cave + entry, true),
                    "{at:#x}"
                );
            }
            for w in wraps(b, h.release) {
                for c in w.calls {
                    let entry = b.regions.cave + w.entry;
                    assert_eq!(site(c.at), branch(c.at, entry, c.link), "{:#x}", c.at);
                }
            }
            for body in bodies(b, h.release) {
                let entry = b.regions.cave + body.entry;
                assert_eq!(
                    site(body.at),
                    branch(body.at, entry, true),
                    "{:#x}",
                    body.at
                );
            }
            for l in leaves(b) {
                let entry = b.regions.cave + l.entry;
                assert_eq!(site(l.function), branch(l.function, entry, false));
            }
        }
        assert_eq!(branch(0x100, 0x104, true), 0x9400_0001u32.to_le_bytes());
        assert_eq!(branch(0x104, 0x100, true), 0x97ff_ffffu32.to_le_bytes());
        assert_eq!(branch(0x100, 0x108, false), 0x1400_0002u32.to_le_bytes());
        assert!(std::panic::catch_unwind(|| branch(0, 1 << 27, true)).is_err());
    }

    #[test]
    fn a_table_too_big_for_the_space_is_refused() {
        let names: Vec<_> = (10..30).map(|i| i.to_string().repeat(100)).collect();
        let big: Vec<_> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
        for h in Hook::all() {
            assert!(
                h.patches(
                    &[&big],
                    &[],
                    0,
                    &[],
                    &[],
                    None,
                    &[],
                    &[],
                    &Default::default(),
                    VANILLA_SPEED,
                )
                .is_err()
            );
        }
    }

    /// FNV-1a over 64 bits, enough to tell two patches apart.
    fn fingerprint(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    /// One hash for each thing `h`'s patch writes, for a fixed seed (every
    /// setting that adds a site, a spot, credits and the progressive
    /// lines). From `code` on they carry game names, which only the dump
    /// gives, so without it they hash stand-ins.
    fn pins(h: &Hook) -> Vec<(&'static str, u64)> {
        let credits = [
            ("Key_01", Credit::Bool(0x1234_5678)),
            ("Key_02", Credit::Int(0xdead_beef, -3)),
            ("Key_03", Credit::Add(0xfeed_face, 1)),
        ];
        let all = ALL | ICE_TRAPS | FREE_BOMBCHUS;
        let seed = (h.patches(
            &progressive::LINES,
            &[],
            all,
            &credits,
            &[SPOT],
            None,
            &[],
            &[],
            &menu_slots::Cycled::every(),
            150,
        ))
        .unwrap();
        let flat = |p: &[Patch]| -> Vec<u8> {
            (p.iter())
                .flat_map(|p| {
                    p.at.to_le_bytes()
                        .into_iter()
                        .chain(p.bytes.iter().copied())
                })
                .collect()
        };
        let sites: Vec<_> = h.sites().collect();
        let rooms = (h.linked.rooms.iter()).map(|c| (c.room, fingerprint(c.bytes)));
        rooms
            .chain([
                ("sites", fingerprint(&flat(&sites))),
                ("code", fingerprint(&flat(&h.code_patches().unwrap()))),
                ("patches", fingerprint(&flat(&seed))),
                ("pchtxt", fingerprint(h.pchtxt(&seed).as_bytes())),
                ("ips", fingerprint(&files::ips(&seed))),
                ("cheat", fingerprint(files::cheat(&seed).as_bytes())),
            ])
            .collect()
    }

    /// Prints every build's pins, a `pin RELEASE NAME HASH` line each, and
    /// checks nothing: CI's Patch check compares the lines across the OSes
    /// and with main's, and a PR that changes them carries the `patch`
    /// label.
    #[test]
    fn each_patch_prints_its_pins() {
        for h in Hook::all() {
            for (name, hash) in pins(h) {
                println!("pin {} {name} {hash:016x}", h.release.name());
            }
        }
    }

    #[test]
    fn each_build_names_where_its_id_lies() {
        for h in Hook::all() {
            let Some((_, main)) = crate::game::dumped_main(h.release) else {
                return;
            };
            let at = h.id_at as usize;
            assert_eq!(&main[at..at + 20], h.note(), "{}", h.release.name());
        }
    }

    #[test]
    fn every_word_the_patch_writes_over_holds_what_we_expect() {
        for h in Hook::all() {
            let pc = conversion::pc_main(h.release);
            let dumped = crate::game::dumped_main(h.release).map(|(_, m)| m.as_slice());
            for main in [pc.as_deref(), dumped].into_iter().flatten() {
                words_hold_what_we_expect(main, h);
                if h.release == Release::V111 {
                    the_1_1_1_rooms_hold_what_we_expect(main);
                }
            }
        }
    }

    /// The checks on a build's `main` with its hook `h`: each site holds
    /// the word the patch expects to replace, each call goes where the
    /// table says, and the rooms are free and big enough.
    fn words_hold_what_we_expect(main: &[u8], h: &Hook) {
        let b = &h.build;
        let word = |at: u32| u32::from_le_bytes(main[at as usize..][..4].try_into().unwrap());
        let imm = |from: u32, to: u32, shift: u32| ((to - from) / 4) << shift;
        let (gate, (catch, _)) = (gate(b), catch(b));
        assert_eq!(
            word(gate.0),
            0x3400_0008 | imm(gate.0, gate.1, 5),
            "cbz w8, gate_to"
        );
        let (fonts, fonts_to) = fonts(b);
        for at in [fonts, fonts_to] {
            assert_eq!(word(at) & 0x9f00_001f, 0x9000_0001, "{at:#x}: adrp x1");
        }
        let orig = b.branches.catch_orig;
        assert_eq!(
            word(catch),
            0x3640_0009 | imm(catch, orig, 5),
            "tbz w9, #8, catch_orig"
        );
        assert_eq!(
            word(b.sizes.breakables),
            breakables(GAME_BREAKABLES_MB),
            "movk x9, #0x90, lsl #48"
        );
        gear::words_hold_what_we_expect(main, b);
        znx::words_hold_what_we_expect(main, b);
        let f = &b.funcs;
        let callees = [
            f.setter.at(),
            f.setter.at(),
            f.childhood.at(),
            f.count.at(),
            f.place_effect.at(),
            f.fish_size.at(),
            f.zr_set.at(),
            f.zr_set.at(),
            f.lift_target.at(),
            f.lift_target.at(),
            f.member_bool.at(),
        ];
        assert_eq!(calls(b).len(), callees.len());
        let hood = hood_calls(b).map(|(at, _)| (at, f.run_setter.at()));
        let called = (calls(b).into_iter().zip(callees)).map(|((at, _), to)| (at, to));
        for (at, to) in called.chain(hood) {
            assert_eq!(word(at).to_le_bytes(), branch(at, to, true), "{at:#x}");
        }
        for ((at, _), stub) in npad_calls(b).into_iter().zip(npad_stubs(b)) {
            assert_eq!(word(at).to_le_bytes(), branch(at, stub, true), "{at:#x}");
        }
        for (at, _) in hooks(b) {
            assert_eq!(word(at), 0xd503_237f, "{at:#x} isn't a pacibsp");
        }
        let text = &main[..b.regions.text_end as usize];
        for w in wraps(b, h.release) {
            assert_eq!(
                w.calls,
                branches_to(text, w.function),
                "{:#x}'s calls",
                w.function
            );
        }
        for body in bodies(b, h.release) {
            assert_eq!(word(body.at), body.word, "{:#x}", body.at);
        }
        for l in leaves(b) {
            assert_eq!(word(l.function), l.word, "{:#x}", l.function);
        }
        for guide in guides(b) {
            assert_eq!(word(guide.at), 0, "{:#x}: an unused guide (Back)", guide.at);
        }
        for (room, bytes) in h.rooms().unwrap() {
            assert!(room.size() as usize >= bytes.len(), "{}", room.name);
        }
        let r = &b.regions;
        let table = &main[r.table as usize..r.table_end as usize];
        assert!(table.iter().all(|&b| b == 0), "the table's room");
    }

    /// Every direct `b` and `bl` in `text` to `to`, in order.
    fn branches_to(text: &[u8], to: u32) -> Vec<Call> {
        let words = text
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&w| u32::from_le_bytes(w));
        (words.zip((0u32..).step_by(4)))
            .filter(|&(word, _)| word >> 26 & 0x1f == 0x05)
            .filter(|&(word, at)| at.wrapping_add_signed(((word << 6) as i32) >> 4) == to)
            .map(|(word, at)| Call {
                at,
                link: word >> 31 == 1,
            })
            .collect()
    }

    /// The 1.1.1 checks no other build shares: the recorder and the far
    /// function as 1.1.1 has them, untouched by the Mac's game, and every
    /// patch starting at a place checked above.
    fn the_1_1_1_rooms_hold_what_we_expect(main: &[u8]) {
        let (h, r) = (v111(), &v111().build.regions);
        let b = &h.build;
        let room = |at: u32, end: u32| &main[at as usize..end as usize];
        let want = [
            0xc734_cad6,
            0x7aea_f248,
            0x8965_61e0,
            0x3200_cb1a,
            0x51c5_fac7,
            0xd2d7_2205,
            0x912c_5ecc,
            0x2d7b_c8b0,
            0xcb70_6ff3,
            0x5ad8_4dac,
            0x8bb8_6bdc,
            0xcaab_1b77,
            0xbedd_c87a,
            0x349b_5cc6,
            0xfdfb_5bae,
            0x5b13_558e,
            0xe2f0_6f38,
            0xf17a_3eb0,
            0x1b58_386f,
            0xc0b0_5996,
        ];
        let got = r
            .rooms()
            .map(|each| (each.name, fnv(room(each.at, each.end))));
        let want: Vec<_> = (r.rooms().iter().map(|each| each.name)).zip(want).collect();
        assert_eq!(
            got.to_vec(),
            want,
            "each room's words, as the dump has them"
        );
        let sites = (skips(b).into_iter())
            .chain(calls(b))
            .chain(npad_calls(b))
            .chain(gear::sites(b))
            .chain(znx::sites(b))
            .chain(hooks(b));
        let wrapped = wraps(b, h.release)
            .into_iter()
            .flat_map(|w| w.calls.iter().map(|c| c.at));
        let checked: Vec<u32> = (sites.map(|(at, _)| at))
            .chain(wrapped)
            .chain(bodies(b, h.release).map(|body| body.at))
            .chain(leaves(b).map(|l| l.function))
            .chain(hood_calls(b).map(|(at, _)| at))
            .chain(guides(b).map(|g| g.at))
            .chain(r.rooms().map(|r| r.at))
            .chain([r.table, r.table + 4, b.sizes.breakables])
            .collect();
        for p in h.plain(0, &[]).unwrap() {
            assert!(
                checked.contains(&p.at),
                "nothing checks what {:#x} holds",
                p.at
            );
        }
    }
}
