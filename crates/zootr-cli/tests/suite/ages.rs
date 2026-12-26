//! What a seed gives each Link of the other's, with every item on for both
//! ages or Jabu-Jabu waiting for adult Link. How one archive is lent is
//! tested beside the code that does it.

use std::collections::{BTreeSet, HashMap};

use ounce_formats::fska::{frames, names};
use ounce_formats::{Byml, Fields};
use ounce_romfs::ActorPack;
use zootr_content::heights::archives;
use zootr_game::actors::{path_of, resolved};
use zootr_game::known::{ActorName, actor, field, item};
use zootr_game::paths::anim_file;

use crate::written::{self, Mod};

/// What an item's clips have in their names that the plain ones lack.
const WORDS: [&str; 7] = [
    "_Hook",
    "_Hammer",
    "_Bow",
    "_LSword",
    "_DekuStick",
    "_Boomerang",
    "_Sling",
];

/// Link plays the first clip of a name he finds, so a lent one never has the
/// name of his own. One of an item's moves him as his plain clip does: with
/// the other Link's motion his body drifts from where he stands, and the
/// camera trails him.
#[test]
fn every_lent_clip_leaves_each_link_his_own_and_moves_as_they_do() {
    let Some(ways) = written::ways() else { return };
    for (who, least) in [(actor::PLAYER_CHILD, 70), (actor::PLAYER_ADULT, 40)] {
        let own = archives(&ActorPack::load(&ways.romfs, who).unwrap()).unwrap();
        let played = archives(&ways.pack(who)).unwrap();
        assert_eq!(played[..own.len()], own);
        let read = |archive: &String| ways.read(&anim_file(archive));
        let own: Vec<Vec<u8>> = own.iter().map(read).collect();
        let clips: HashMap<String, &[u8]> = (own.iter())
            .flat_map(|data| names(data).into_iter().map(move |clip| (clip, &data[..])))
            .collect();
        let moves = |data: &[u8], clip: &str| -> Vec<_> {
            let frames = frames(data, clip, field::ROOT.get()).unwrap().unwrap();
            frames.into_iter().map(|b| b.translate).collect()
        };
        let mut moved = 0;
        for archive in &played[own.len()..] {
            let lent = read(archive);
            for clip in names(&lent) {
                assert!(!clips.contains_key(&clip), "{who}: {archive} {clip}");
                let plain = WORDS.iter().find_map(|word| {
                    let plain = clip.replacen(word, "", 1);
                    let data = clips.get(&plain).filter(|_| plain != clip)?;
                    Some((plain, *data))
                });
                let Some((plain, data)) = plain else { continue };
                let theirs = moves(data, &plain);
                if theirs.len() > 1 {
                    assert_eq!(moves(&lent, &clip), theirs, "{who}: {archive} {clip}");
                    moved += 1;
                }
            }
        }
        assert!(moved >= least, "{who}: {moved}");
    }
}

/// Adult Link throws Princess Ruto with the child's clip and lets go of her
/// at a frame of it. Without the clip he never did, and she fell behind him
/// (#1757).
#[test]
fn the_adult_carries_ruto_with_every_clip_the_child_does_once_jabu_waits_for_him() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let clips = |seed: &Mod, who: &ActorName| -> BTreeSet<String> {
        (archives(&seed.pack(who)).unwrap().iter())
            .flat_map(|archive| names(&seed.read(&anim_file(archive))))
            .filter(|clip| clip.contains("Ruto"))
            .collect()
    };
    let theirs = clips(off, actor::PLAYER_CHILD);
    assert!(!theirs.is_empty());
    assert_eq!(clips(every, actor::PLAYER_ADULT), theirs);
    assert!(clips(off, actor::PLAYER_ADULT).is_empty(), "as in the game");
}

/// The ice traps change child Link's pack too: what each writes stays.
#[test]
fn child_link_holds_the_adults_items_and_freezes_in_a_trap() {
    let Some(ways) = written::ways() else { return };
    let pack = ways.pack(actor::PLAYER_CHILD);
    let file = |at: &str| resolved(&pack, &path_of(&pack, at).unwrap()).unwrap();
    let holds = &file(field::ACTOR_HOLDER_REF)[field::ACTOR_HOLD_SETTINGS.get()];
    assert!(holds.as_map().unwrap().contains_key(item::HOOKSHOT.get()));
    let frozen = file(field::CONDITION_REF)
        .get(field::IS_ENABLE_FROZEN.get())
        .cloned();
    assert_eq!(frozen, Some(Byml::Bool(true)));
    let effects = file(field::E_LINK_REF);
    assert_eq!(
        effects.text(field::USER_NAME),
        Some(actor::PLAYER_ADULT.get())
    );
}
