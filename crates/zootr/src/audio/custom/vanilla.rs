//! The N64 game's own songs as donors: each vanilla sequence that is
//! music, rendered from the player's ROM, in the pool of its role there.
//! See `superpowers/specs/2026-12-20-n64-sequence-packs-design.md`, 4d.

use std::collections::BTreeMap;

use anyhow::Result;

use super::{LONGEST_LOOP, N64, Pool, Song, checked, made, sequence_heard};

/// Where the N64 game's songs sit beside the folder's, as `{FOLDER}/title`:
/// their key in the folder's list, which can give them other pools.
pub const FOLDER: &str = "N64";

/// A song's role in the N64 game, which gives its default pool.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    /// A place's music.
    World,
    /// A fight's.
    Battle,
    /// A get, a riddle solved, an entrance.
    Fanfare,
    /// A cutscene's, a minigame's or the credits': looping ones play as a
    /// place's.
    Event,
}

use Role::*;

/// The N64 game's songs: sequence, title and role. Hyrule Field is its
/// logic sequence, which starts the field's parts itself (2 to 23 make
/// one song). Left out: the sound effects and ambience, the field's
/// parts, Link's ocarina playing (a song can't take the Ocarina pool), and
/// the file select, which plays the Great Fairy's sequence.
const SONGS: &[(u8, &str, Role)] = &[
    (2, "Hyrule Field", World),
    (24, "Dodongo's Cavern", World),
    (25, "Kakariko Village (Adult)", World),
    (26, "Battle", Battle),
    (27, "Boss Battle", Battle),
    (28, "Inside the Deku Tree", World),
    (29, "Market", World),
    (30, "Title Theme", World),
    (31, "House", World),
    (32, "Game Over", Fanfare),
    (33, "Boss Clear", Fanfare),
    (34, "Item Get", Fanfare),
    (35, "Enter Ganondorf", Fanfare),
    (36, "Heart Container Get", Fanfare),
    (38, "Inside Jabu-Jabu's Belly", World),
    (39, "Kakariko Village (Child)", World),
    (40, "Great Fairy's Fountain", Event),
    (41, "Zelda's Theme", Event),
    (42, "Fire Temple", World),
    (43, "Treasure Chest", Fanfare),
    (44, "Forest Temple", World),
    (45, "Hyrule Castle Courtyard", World),
    (46, "Ganondorf's Theme", World),
    (47, "Lon Lon Ranch", World),
    (48, "Goron City", World),
    (49, "Hyrule Field Morning", Fanfare),
    (50, "Spiritual Stone Get", Fanfare),
    (56, "Mini-Boss Battle", Battle),
    (57, "Small Item Get", Fanfare),
    (58, "Temple of Time", World),
    (59, "Escape from Lon Lon Ranch", Fanfare),
    (60, "Kokiri Forest", World),
    (61, "Fairy Ocarina Get", Fanfare),
    (62, "Lost Woods", World),
    (63, "Spirit Temple", World),
    (64, "Horse Race", Event),
    (65, "Horse Race Goal", Fanfare),
    (66, "Ingo's Theme", World),
    (67, "Medallion Get", Fanfare),
    (74, "Fairy Flying", Event),
    (75, "Deku Tree", Event),
    (76, "Windmill Hut", World),
    (77, "Legend of Hyrule", Event),
    (78, "Shooting Gallery", Event),
    (79, "Sheik's Theme", Event),
    (80, "Zora's Domain", World),
    (81, "Enter Zelda", Fanfare),
    (82, "Goodbye to Zelda", Event),
    (83, "Master Sword", Fanfare),
    (84, "Ganon Intro", Event),
    (85, "Shop", World),
    (86, "Chamber of the Sages", Event),
    (88, "Ice Cavern", World),
    (89, "Door of Time", Event),
    (90, "Kaepora Gaebora's Theme", Event),
    (91, "Shadow Temple", World),
    (92, "Water Temple", World),
    (93, "Ganon's Castle Bridge", Event),
    (94, "Seal of Six Sages", Fanfare),
    (95, "Gerudo Valley", World),
    (96, "Potion Shop", World),
    (97, "Kotake and Koume's Theme", Event),
    (98, "Escape from Ganon's Castle", Event),
    (99, "Ganon's Castle Underground", World),
    (100, "Ganondorf Battle", Battle),
    (101, "Ganon Battle", Battle),
    (102, "Ocarina of Time", Event),
    (103, "End Credits I", Event),
    (104, "End Credits II", Event),
    (105, "End Credits III", Event),
    (106, "End Credits IV", Event),
    (107, "Fire Boss Battle", Battle),
    (108, "Mini-Game", Event),
];

/// Each N64 song by its path, or why it's left out, rendered with `n64`'s
/// ROM. `pools` names any whose pools the folder's list changed. Without
/// a ROM, the reason comes once.
pub(super) fn songs(
    n64: &N64,
    pools: &BTreeMap<String, Vec<Pool>>,
) -> Result<Vec<(String, Result<Song>)>> {
    let rom = n64.get()?;
    Ok((SONGS.iter())
        .map(|&(seq, title, role)| {
            let path = format!("{FOLDER}/{title}");
            let song = (|| {
                let set = pools.get(&path).map(|p| checked(p)).transpose()?;
                let heard = sequence_heard(rom.clone(), rom.song(usize::from(seq))?, LONGEST_LOOP)?;
                let looping = heard.loop_start.is_some();
                let pools = set.unwrap_or_else(|| vec![default(role, looping)]);
                let song = made(heard, &path, format!("{FOLDER}: {title}"), pools)?;
                Ok(Song { n64: true, ..song })
            })();
            (path, song)
        })
        .collect())
}

/// The pool a song of `role` joins: an event's moves to the places'
/// when it loops, as the Event pool's songs play once.
fn default(role: Role, looping: bool) -> Pool {
    match role {
        World => Pool::Area,
        Battle => Pool::Battle,
        Fanfare => Pool::Fanfare,
        Event if looping => Pool::Area,
        Event => Pool::Event,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::custom::{PREFIX, found, songs as all_songs};
    use crate::audio::n64::tests::{dump_rom, dump_rom_path};

    /// Every N64 song plays from the dump's ROM, each in the pool of its
    /// role, a looping event's moved to the places'.
    #[test]
    fn every_n64_song_reads_in_the_pool_of_its_role() {
        let Some(rom) = dump_rom() else {
            return;
        };
        let read = songs(&N64::from(rom), &BTreeMap::new()).unwrap();
        assert_eq!(read.len(), SONGS.len());
        for ((path, song), &(_, title, role)) in read.iter().zip(SONGS) {
            let song = (song.as_ref()).unwrap_or_else(|e| panic!("{path}: {e:#}"));
            assert_eq!(song.title, format!("N64: {title}"));
            assert!(song.n64, "{title} is marked as the N64 game's");
            let looping = song.loop_start.is_some();
            assert_eq!(song.pools, [default(role, looping)], "{title}");
        }
        let pools = |title: &str| {
            let path = format!("{FOLDER}/{title}");
            let (_, song) = read.iter().find(|(p, _)| *p == path).unwrap();
            let song = song.as_ref().unwrap();
            (song.pools.clone(), song.loop_start.is_some())
        };
        assert_eq!(pools("Kokiri Forest"), (vec![Pool::Area], true));
        assert_eq!(pools("Item Get"), (vec![Pool::Fanfare], false));
        assert_eq!(pools("Boss Battle").0, [Pool::Battle]);
    }

    /// The folder's list gives an N64 song other pools, and a seed rebuilt
    /// from the songs it dealt finds an N64 one with the switch off.
    #[test]
    fn a_listed_pool_wins_and_a_named_n64_song_is_found_without_the_switch() {
        let Some(rom) = dump_rom_path() else {
            return;
        };
        let dir = scratch::dir("zootr-n64-donors");
        std::fs::create_dir_all(&*dir).unwrap();
        std::fs::write(
            dir.join("songs.toml"),
            "\"N64/Kokiri Forest\" = [\"battle\"]\n",
        )
        .unwrap();
        let found = found(Some(&*dir), Some(&rom), true).unwrap();
        let kokiri = (found.songs.iter())
            .find(|s| s.path == "N64/Kokiri Forest")
            .unwrap();
        assert_eq!(kokiri.pools, [Pool::Battle]);
        let named = [kokiri.donor().to_owned(), format!("{PREFIX}00000000")];
        let off = all_songs(Some(&*dir), Some(&rom), false, &[]).unwrap();
        assert!(off.is_empty(), "the switch off, nothing names an N64 song");
        let rebuilt = all_songs(Some(&*dir), Some(&rom), false, &named).unwrap();
        assert!(rebuilt.iter().any(|s| s.donor() == kokiri.donor()));
    }
}
