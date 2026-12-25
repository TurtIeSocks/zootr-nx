//! The colors, music, seasons and lights of a whole mod, and whether the
//! dump's looks and sounds are as their lists have them. What each part of
//! one writes is tested beside it.

use std::collections::{BTreeSet, HashSet};

use ounce_formats::terrain;
use ounce_romfs::pack_file;
use roead::sarc::Sarc;
use zootr_cosmetics::audio::heard::Heard;
use zootr_cosmetics::colors::shown::Painted;
use zootr_cosmetics::colors::{self, PALETTES, files};
use zootr_cosmetics::lights;
use zootr_cosmetics::season::fixture::{LITTER, PINES, SNOW, laid, places};
use zootr_game::actors::{ACTOR_INFO, GAME_ACTOR_INFO, row};
use zootr_game::checks;
use zootr_game::game::dev_dump;
use zootr_game::known::{SKY_PACK, map};
use zootr_game::textures;

use crate::written::{self, Shared};

/// A seed's own edits come before the colors, and none may undo one.
#[test]
fn every_pick_shows_and_an_icon_is_as_vivid_as_its_model() {
    let Some(made) = written::comforts() else {
        return;
    };
    let mut painted = Painted::new(|rel| made.wrote(rel).then(|| made.read(rel)));
    painted.all_show(PALETTES).unwrap();
    painted.icons_match(&made.romfs, PALETTES).unwrap();
}

/// Palettes of one item share its views, so each is drawn once.
#[test]
fn every_view_of_the_model_tab_draws_with_albedos_the_game_has() {
    let Some(romfs) = dev_dump() else { return };
    let mut seen = HashSet::new();
    for palette in PALETTES {
        for (v, view) in files::views(palette.id).iter().enumerate() {
            if !seen.insert((view.models(), view.worn)) {
                continue;
            }
            let id = palette.id;
            let drawn = colors::model::mesh(&romfs, id, v);
            let (_, albedos) = drawn.unwrap_or_else(|e| panic!("{id} {v}: {e:#}"));
            assert!(!albedos.is_empty(), "{id} {v} has no albedo");
            for name in albedos {
                assert!(romfs.has(&textures::path(&name)), "{id} {v}: no {name}");
            }
        }
    }
}

fn heard() -> Option<&'static Heard> {
    static HEARD: Shared<Heard> = Shared::new();
    HEARD.get(|| Some(Heard::read(&dev_dump()?)))
}

#[test]
fn every_track_plays_the_song_listed() {
    let Some(heard) = heard() else { return };
    heard.tracks_match();
    heard.voice_packs_match();
}

#[test]
fn a_custom_songs_level_and_head_are_as_the_games_own() {
    let Some(heard) = heard() else { return };
    heard.loudness_matches();
    heard.heads_match();
}

/// Dungeons, Death Mountain, the desert and the adult's frozen fountain keep
/// their ground: no tile of theirs is written.
#[test]
fn a_season_lies_on_the_listed_ground_alone() {
    let (Some(snowed), Some(littered)) = (written::comforts(), written::ways()) else {
        return;
    };
    let listed: BTreeSet<_> = places().into_iter().collect();
    assert!(!listed.contains(map::ZORA_FOUNTAIN_ADULT.get()));
    for (made, over) in [(snowed, SNOW), (littered, LITTER)] {
        let mut lies = BTreeSet::new();
        for tile in made.paths().filter(|p| p.starts_with("TerrainArc/")) {
            lies.insert(tile.split('/').nth(1).unwrap().to_owned());
            let game = made.romfs.read(tile).unwrap();
            let want = terrain::relayer(&game, |l| laid(l, over)).unwrap();
            assert_eq!(want, Some(made.read(tile)), "{tile}");
        }
        assert_eq!(lies, listed);
    }
}

/// The weathers a player picks are files of our own beside the game's skies.
#[test]
fn autumn_leaves_the_pines_and_the_games_skies_as_they_are() {
    let (Some(winter), Some(autumn)) = (written::comforts(), written::ways()) else {
        return;
    };
    for pine in PINES.iter().map(|name| textures::path(name)) {
        assert!(winter.wrote(&pine) && !autumn.wrote(&pine), "{pine}");
    }
    let keeps = |made: &written::Mod| {
        let [game, ours] = [made.romfs.read(SKY_PACK).unwrap(), made.read(SKY_PACK)];
        let [game, ours] = [&game, &ours].map(|pack| Sarc::new(&pack[..]).unwrap());
        game.files()
            .all(|f| ours.get_data(f.name().unwrap()) == Some(f.data()))
    };
    assert!(!keeps(winter) && keeps(autumn));
}

/// On the maps as the seed and the season left them.
#[test]
fn every_town_is_lit() {
    let mods = [written::every(), written::comforts()];
    for made in mods.into_iter().flatten() {
        let tables = [ACTOR_INFO, GAME_ACTOR_INFO].map(|table| made.byml(table));
        let rigs = lights::fixture::rigs(&made.romfs, |list| made.read(list));
        assert!(rigs.len() <= lights::fixture::ROOM, "{} rigs", rigs.len());
        for (lights, banc, casts) in lights::fixture::towns() {
            let doc = made.byml(&banc);
            let actors = checks::actors(&doc.root).unwrap();
            let hung = actors
                .iter()
                .filter(|a| checks::str_field(a, checks::GYAML) == Some(&lights));
            assert_eq!(hung.count(), 1, "{lights} in {banc}");
            let hashes: HashSet<_> = actors.iter().map(checks::hash_of).collect();
            assert_eq!(hashes.len(), actors.len(), "{banc} has a hash twice");
            assert!(made.wrote(&pack_file(&lights)), "{lights}");
            for table in &tables {
                row(table, &lights).unwrap();
            }
            let actor = format!("/{lights}.");
            assert_eq!(rigs.iter().any(|r| r.contains(&actor)), casts, "{banc}");
        }
    }
}
