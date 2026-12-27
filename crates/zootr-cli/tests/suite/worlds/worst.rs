use std::collections::HashMap;

use oot_api::Check;
use zootr_game::known::item;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{DoorOfTime, DungeonKeys, NewGame, Words};
use zootr_logic::keys;
use zootr_logic::logic::Source;
use zootr_logic::rules::Ctx;

use super::*;

/// The Training Ground's maze right side opens from the lava room's
/// west ledge with no key (the maintainer's play, 2026-12-08), or off
/// the maze lobby on every key: in the worst order, Link spends the
/// rest down the left side before its two doors (the key calculator).
/// The maze path asks 4 either way.
#[test]
fn maze_right_opens_by_the_west_door_or_every_key() {
    if no_names() {
        return;
    }
    // The Door of Time open, so adult Link goes without the Song of Time.
    let new_game = NewGame {
        keys: DungeonKeys::Anywhere,
        on: Words::of([DoorOfTime::Open]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    let ring = keys::ring(Dungeon::TrainingGround);
    let song = item::MELODY_TIME_SONG.get();
    // The Maze Right Central, Side and Key Chests, then the Maze Path
    // First Chest.
    let chests = [
        Check::GerudoTrainingGroundMazeRightCentralChest,
        Check::GerudoTrainingGroundMazeRightSideChest,
        Check::GerudoTrainingGroundMazeRightKeyChest,
        Check::GerudoTrainingGroundMazePathFirstChest,
    ]
    .map(|p| p.hash());
    let got = |keys: u32, song_of_time: bool| {
        let mut all = all_of(&new_game, &checks);
        all.items.insert(ring.to_string(), keys);
        if !song_of_time {
            all.items.remove(song);
        }
        let sources = |s: &Source| s.item != ring && (song_of_time || s.item != song);
        let at = [world.start];
        let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
        let seen = world.seen(&play.have);
        chests.map(|hash| {
            (world.locations.iter())
                .filter(|l| l.hash == hash && seen[l.place])
                .any(|l| l.need.met(&play.have, Era::Adult))
        })
    };
    assert_eq!(got(0, true), [true, true, true, false]);
    assert_eq!(got(9, false), [true; 4]);
    assert_eq!(got(8, false), [false, false, false, true]);
    assert_eq!(got(3, false), [false; 4]);
}
