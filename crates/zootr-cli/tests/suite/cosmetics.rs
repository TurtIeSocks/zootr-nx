//! The colors, music, seasons and lights of a whole mod, and whether the
//! dump's looks and sounds are as their lists have them. What each part of
//! one writes is tested beside it.

use std::collections::{BTreeSet, HashSet};

use ounce_formats::terrain;
use ounce_romfs::{ModBuilder, pack_file};
use zootr_content::{dog_coat, ghosts};
use zootr_cosmetics::audio::heard::Heard;
use zootr_cosmetics::colors::shown::Painted;
use zootr_cosmetics::colors::{self, Colors, PALETTES, Picked, dog_palette, files};
use zootr_cosmetics::lights;
use zootr_cosmetics::season::fixture::{LITTER, PINES, SNOW, laid, places};
use zootr_game::actors::{ACTOR_INFO, GAME_ACTOR_INFO, Tables, row};
use zootr_game::checks;
use zootr_game::game::dev_dump;
use zootr_game::known::{SKY_PACK, flow, map};
use zootr_game::paths::model_file;
use zootr_game::textures;
use zootr_ids::dogs::Dog;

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

#[test]
fn autumn_leaves_the_pines_and_the_sky_as_they_are() {
    let (Some(winter), Some(autumn)) = (written::comforts(), written::ways()) else {
        return;
    };
    let pines = PINES.iter().map(|name| textures::path(name));
    for kept in pines.chain([SKY_PACK.to_owned()]) {
        assert!(winter.wrote(&kept) && !autumn.wrote(&kept), "{kept}");
    }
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

#[test]
fn a_painted_dogs_soul_is_drawn_in_its_coat() {
    let Some(romfs) = dev_dump() else { return };
    let dir = scratch::dir("zootr-dog-souls");
    let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
    let mut tables = Tables::load(&romfs).unwrap();
    let souls = [Dog::Biscuit, Dog::Richard].map(|dog| *dog.soul().actor);
    (ghosts::OURS.write)(&romfs, &mut builder, &mut tables, &souls).unwrap();
    let game = model_file(flow::ANIMAL_DOG, flow::ANIMAL_DOG);
    let his = dog_coat::brown(&builder.read(&game).unwrap()).unwrap();
    builder.add(&Dog::Biscuit.model(), &his, &game).unwrap();
    let maps = |builder: &ModBuilder, dog: Dog| ghosts::maps(builder, dog.soul()).unwrap();
    let was = [Dog::Biscuit, Dog::Richard].map(|dog| maps(&builder, dog));
    // A coat as dark as its face is light, the other way round from his.
    let picked = Picked {
        hex: "#14143c".to_owned(),
        split: vec!["#faf0c8".to_owned()],
    };
    let colors = Colors::from([(dog_palette(Dog::Biscuit).id.to_owned(), picked)]);
    colors::write(&mut builder, &colors, &[]).unwrap();
    assert_ne!(maps(&builder, Dog::Biscuit), was[0]);
    assert_eq!(maps(&builder, Dog::Richard), was[1]);
}
