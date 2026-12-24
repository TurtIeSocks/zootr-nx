//! The acts with what Link holds: `item` and `ocarina`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use zootr_game::checks::xyz;
use zootr_live::dev::aim::Aimed;
use zootr_live::dev::ocarina::{self, Played, Song};
use zootr_live::gear::{self, Wielded};
use zootr_live::target::Target;

use super::{Server, Tool, first, graced, targeted, told, typed};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::Said;
use crate::slot::Reached;
use crate::world::Known;

pub(super) const ITEM: Tool = played!(item, Role::Act, graced(gear::BUDGET));
pub(super) const OCARINA: Tool = played!(ocarina, Role::Act, graced(ocarina::BUDGET));

/// `item`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Wielding {
    /// The item, as `find` of kind item gives it, a start's word, or its
    /// plain name in any case. `kokiri-boots` takes off the boots Link
    /// wears. For example `slingshot` or `Iron Boots`.
    pub name: String,
    /// What to aim it at and fire: a placement's hash, a point `x,y,z`, or
    /// a name Link's map places once. A weapon alone, or Din's Fire, cast
    /// facing it. For example
    /// `-40,118,20`.
    pub at: Option<String>,
}

/// `ocarina`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Playing {
    /// The song to play. For example `zeldas-lullaby`.
    pub song: Song,
}

#[tool_router(router = wields, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Put an item Link holds on, from the menu, unless ZR holds it already; it gives nothing he lacks. Says what ZR holds. Boots toggle in the game: naming the pair Link wears changes nothing, `kokiri-boots` takes them off, and the answer says which pair he wears after. With AT, aim the weapon there and fire (at a thing's live spot when it's loaded; Din's Fire faces it and casts), and say whether the evidence shows a hit (flags that moved, a hook's pull, the target gone, something near it moved, an event; a hook's only by its pull, the target gone or something near it moved), whether a hook fired (its tip seen in flight) and pulled Link, and how far off the look was."
    )]
    async fn item(
        &self,
        Parameters(wielding): Parameters<Wielding>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, wielding: Wielding| {
            let at = wielding.at.as_deref().map(|at| targeted("at", at));
            let at = at.transpose()?;
            gear::wieldable(&wielding.name, &known.items, at.is_some()).map_err(typed)?;
            Ok((wielding.name, at))
        };
        let verb = |game: Reached, _: &Runner, (name, at): (String, Option<Target>)| {
            let Reached {
                dev,
                reader,
                gd,
                input,
                ..
            } = game;
            let (romfs, dump) = reader.files();
            let wielded = gear::item(dev, gd, input, romfs, dump, &name, at.as_ref())?;
            Ok(wield_said(&wielded))
        };
        self.reaching(ITEM, wielding, &context, ready, verb).await
    }

    #[tool(
        description = "Take the ocarina out and play a song. The Scarecrow's Song plays the melody the save recorded, and fails saying so when it recorded none. Says whether the game heard it (the prompt closed by itself, or a flag it set), whether it is in Link's songbook, the map it took him to, and the flags and named values that moved."
    )]
    async fn ocarina(
        &self,
        Parameters(playing): Parameters<Playing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, playing: Playing| Ok(playing.song);
        let verb = |game: Reached, _: &Runner, song| {
            let played = ocarina::play(game.dev, game.gd, game.input, song)?;
            Ok(played_said(&played))
        };
        self.reaching(OCARINA, playing, &context, ready, verb).await
    }
}

/// `item`'s answer: with a target, done as a hit only on its evidence,
/// its line the shot's; without, done as what ZR came to hold.
fn wield_said(wielded: &Wielded) -> Said {
    let reloaded = (wielded.aimed.as_ref()).is_some_and(|aimed| aimed.reload.is_some());
    let (done, word) = match (wielded.hit, wielded.equipped) {
        _ if reloaded => (false, "can't tell"),
        (Some(true), _) => (true, "hit"),
        (Some(false), _) => (false, "no hit"),
        (None, true) => (true, "equipped"),
        (None, false) => (true, "already on"),
    };
    let why = wielded.aimed.as_ref().map_or_else(|| first(wielded), shot);
    told(done, word, why, wielded)
}

/// What a shot was fired at and came to, and how far off the look was. A
/// hook's says whether its tip flew and whether it pulled Link. A spell's
/// has no look: Link faced the target and cast it. After a map load nothing
/// says what came of it.
fn shot(aimed: &Aimed) -> String {
    let target = xyz(aimed.target);
    if aimed.item.cast() {
        let word = match (&aimed.reload, aimed.hit()) {
            (Some(why), _) => format!("can't tell: {why}"),
            (None, true) => "hit".into(),
            (None, false) => "no sign of a hit".into(),
        };
        return format!("cast {:?} facing {target}: {word}", aimed.item);
    }
    let fired = match (aimed.item.hook(), aimed.fired) {
        (true, Some(0)) => "never fired".into(),
        (true, Some(_)) => "fired".into(),
        (true, None) => "aimed".into(),
        (false, Some(n)) => format!("fired {n}"),
        (false, None) => "fired".into(),
    };
    let word = match (aimed.item.hook(), aimed.hit()) {
        _ if aimed.reload.is_some() => "can't tell".into(),
        (true, _) if aimed.pulled >= 1.0 => format!("pulled Link {:.1} m", aimed.pulled),
        (true, false) => "Link not pulled".into(),
        (_, true) => "hit".into(),
        (false, false) => "no sign of a hit".into(),
    };
    let (pitch, yaw) = aimed.off;
    let why = (aimed.why()).map_or_else(String::new, |why| format!(": {why}"));
    format!(
        "{fired} {:?} at {target}: {word}, the look {pitch:.1} deg off in pitch \
         and {yaw:.1} in yaw{why}",
        aimed.item
    )
}

/// `ocarina`'s answer: done once the game heard the song.
fn played_said(played: &Played) -> Said {
    let word = match played.registered {
        true => "registered",
        false => "not registered",
    };
    told(played.registered, word, first(played), played)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use zootr_live::dev::aim::{Aimed, Miss, Weapon};

    use super::*;
    use crate::fake_world::call;
    use crate::server::played::{gated, playing, unread};

    /// Each act once, as a game with no parts takes it.
    fn acts() -> Vec<(&'static str, Value)> {
        vec![
            ("item", json!({ "name": "deku-shield" })),
            ("ocarina", json!({ "song": "zeldas-lullaby" })),
        ]
    }

    #[tokio::test]
    async fn a_bad_argument_is_refused_before_the_game_is_read_and_saves_no_frame() {
        let (client, world) = playing().await;
        for (tool, args, outcome) in [
            ("item", json!({ "name": "FakeNothing" }), "unnamed"),
            ("item", json!({ "name": "FakeSling" }), "off menu"),
            (
                "item",
                json!({ "name": "deku-shield", "at": " " }),
                "bad at",
            ),
            (
                "item",
                json!({ "name": "deku-shield", "at": "1,2,3" }),
                "unaimed",
            ),
        ] {
            let said = unread(&client, &world, tool, args, outcome).await;
            assert!(!said["why"].as_str().unwrap().contains("zootr"), "{said}");
        }
        let unnamed = json!({ "name": "FakeSlingshot" });
        let said = unread(&client, &world, "item", unnamed, "unnamed").await;
        assert_eq!(said["evidence"]["closest"], json!(["FakeSling"]), "{said}");
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("`find` of kind item")
        );
        let (tool, args) = acts().remove(0);
        let first = call(&client, tool, args).await;
        assert_eq!(first["frame"], "f001", "no refusal took a frame: {first}");
        client.cancel().await.unwrap();
    }

    /// A run's `iron boots` and `kokiri-boots` came back unnamed.
    #[tokio::test]
    async fn the_boots_by_a_players_words_reach_the_game() {
        let (client, _world) = playing().await;
        for name in ["iron boots", "Iron Boots", "kokiri-boots", "Kokiri Boots"] {
            let said = call(&client, "item", json!({ "name": name })).await;
            assert_ne!(said["kind"], "refused", "{name}: {said}");
        }
        client.cancel().await.unwrap();
    }

    /// A Deku Tree run's `item` refused Din's Fire with a target: a cast
    /// takes the target as where to face, and casts.
    #[tokio::test]
    async fn dins_fire_at_a_target_is_cast_not_refused() {
        let (client, _world) = playing().await;
        for name in ["Din's Fire", "dins-fire"] {
            let args = json!({ "name": name, "at": "1,2,3" });
            let said = call(&client, "item", args).await;
            assert_ne!(said["kind"], "refused", "{name}: {said}");
        }
        client.cancel().await.unwrap();
    }

    /// A run found no Scarecrow's Song on the ocarina tool.
    #[tokio::test]
    async fn the_scarecrows_song_reaches_the_game() {
        let (client, _world) = playing().await;
        let args = json!({ "song": "scarecrows-song" });
        let said = call(&client, "ocarina", args).await;
        assert_ne!(said["kind"], "refused", "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn each_act_reaches_the_game_unless_the_box_is_over_or_the_screen_busy() {
        gated(&acts()).await;
    }

    #[tokio::test]
    async fn an_item_link_lacks_is_refused_with_what_he_holds_and_saves_no_frame() {
        let (client, world) = playing().await;
        world.fakes.refusing(gear::Refused::Unheld {
            item: "deku-shield".into(),
            held: vec!["FakeSword".into()],
            above: None,
        });
        let said = call(&client, "item", json!({ "name": "deku-shield" })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("unheld")),
            "{said}"
        );
        assert_eq!(said["evidence"]["held"], json!(["FakeSword"]));
        assert!(said.get("frame").is_none(), "{said}");
        client.cancel().await.unwrap();
    }

    fn aimed(moved: Vec<String>) -> Aimed {
        Aimed {
            item: Weapon::Slingshot,
            target: [1.5, 2.0, 3.0],
            off: (0.5, 1.0),
            turns: 2,
            pitch: 3.0,
            reticle: None,
            flags: vec![],
            changed: vec!["#63696a32 1 -> 2".into()],
            pulled: 0.0,
            there: None,
            reload: None,
            moved,
            event: false,
            fired: Some(1),
            miss: None,
        }
    }

    fn wielded(aimed: Option<Aimed>, equipped: bool) -> Wielded {
        Wielded {
            item: "FakeSling".into(),
            equipped,
            zr: Some("FakeSling".into()),
            boots: None,
            hit: aimed.as_ref().map(Aimed::hit),
            aimed,
        }
    }

    #[test]
    fn item_with_a_target_says_what_the_shot_came_to_and_without_what_zr_holds() {
        let hit = wield_said(&wielded(Some(aimed(vec!["FakeShutter".into()])), false));
        let hit = hit.result().structured_content.unwrap();
        assert_eq!(
            (&hit["kind"], &hit["outcome"]),
            (&json!("done"), &json!("hit"))
        );
        assert_eq!(
            hit["evidence"]["aimed"]["target"],
            json!([1.5, 2.0, 3.0]),
            "a point stays numbers: {hit}"
        );
        assert_eq!(hit["evidence"]["aimed"]["changed"], json!([]));
        assert_eq!(hit["evidence"]["aimed"]["unnamed"], 1);
        assert!(!hit["why"].as_str().unwrap().contains('\n'), "{hit}");
        let missed = wield_said(&wielded(Some(aimed(vec![])), true));
        assert_eq!(
            (missed.kind, missed.outcome.as_str(), missed.why.as_str()),
            (
                crate::Kind::GaveUp,
                "no hit",
                "fired 1 Slingshot at 1.5,2.0,3.0: no sign of a hit, the look 0.5 deg off in \
                 pitch and 1.0 in yaw"
            )
        );
        let on = wield_said(&wielded(None, false));
        assert_eq!(
            (on.kind, on.outcome.as_str()),
            (crate::Kind::Done, "already on")
        );
        assert_eq!(wield_said(&wielded(None, true)).outcome, "equipped");
    }

    /// A run's Hookshot read as a hit four times on a guard's flag that
    /// flipped as it fired, while Link was never pulled.
    #[test]
    fn a_hook_hits_only_when_it_pulls_link_not_on_a_flag_that_moved() {
        let hook = |pulled| Aimed {
            item: Weapon::Hookshot,
            flags: vec!["#c8180777 false -> true".into()],
            pulled,
            fired: None,
            ..aimed(vec![])
        };
        let missed = wield_said(&wielded(Some(hook(0.0)), false));
        assert_eq!(
            (missed.kind, missed.outcome.as_str(), missed.why.as_str()),
            (
                crate::Kind::GaveUp,
                "no hit",
                "aimed Hookshot at 1.5,2.0,3.0: Link not pulled, the look 0.5 deg off in pitch \
                 and 1.0 in yaw"
            )
        );
        let pulled = wield_said(&wielded(Some(hook(6.2)), false));
        assert_eq!(
            (pulled.kind, pulled.outcome.as_str(), pulled.why.as_str()),
            (
                crate::Kind::Done,
                "hit",
                "aimed Hookshot at 1.5,2.0,3.0: pulled Link 6.2 m, the look 0.5 deg off in \
                 pitch and 1.0 in yaw"
            )
        );
    }

    /// A hook's tip seen in flight is a shot fired, and none a shot that
    /// never left: a run's hook read `fired: null` either way.
    #[test]
    fn a_hook_says_whether_it_fired_and_whether_it_pulled() {
        let hook = |fired, pulled| Aimed {
            item: Weapon::Hookshot,
            pulled,
            fired,
            ..aimed(vec![])
        };
        let why = |aimed| wield_said(&wielded(Some(aimed), false)).why;
        assert_eq!(
            why(hook(Some(0), 0.0)),
            "never fired Hookshot at 1.5,2.0,3.0: Link not pulled, the look 0.5 deg off in \
             pitch and 1.0 in yaw"
        );
        assert_eq!(
            why(hook(Some(1), 0.0)),
            "fired Hookshot at 1.5,2.0,3.0: Link not pulled, the look 0.5 deg off in pitch \
             and 1.0 in yaw"
        );
        assert!(
            why(hook(Some(1), 6.2)).starts_with("fired Hookshot at 1.5,2.0,3.0: pulled Link 6.2 m")
        );
    }

    /// A miss read "no hit" alone, whether the target was too far, behind a
    /// wall or no target (the access option plays, 2026-12). The reticle
    /// can't say which: it read as none on three misses with its cross on
    /// screen (Mac, 2026-12-23).
    #[test]
    fn a_hook_that_met_nothing_says_why() {
        let why = |miss| {
            let hook = Aimed {
                item: Weapon::Hookshot,
                reticle: Some("None".into()),
                miss,
                ..aimed(vec![])
            };
            let why = wield_said(&wielded(Some(hook), false)).why;
            let (_, tail) = why.split_once("in yaw").unwrap();
            tail.to_owned()
        };
        let far = Some(Miss::TooFar {
            away: 14.2,
            reach: 10.5,
        });
        assert_eq!(
            why(far),
            ": too far: 14.2 m from Link's hand, the hook reaches 10.5"
        );
        assert_eq!(why(Some(Miss::NoTarget)), ": it's nothing a hook catches");
        assert_eq!(
            why(Some(Miss::Unseen)),
            ": the target is in reach, and the map shows nothing in the way"
        );
        assert_eq!(why(None), "");
    }

    #[test]
    fn a_shot_that_ends_in_a_map_load_says_it_cant_tell() {
        let said = |item| {
            let left = Some("Link went to FakeHill".into());
            let aimed = Aimed {
                item,
                reload: left,
                ..aimed(vec![])
            };
            let said = wield_said(&wielded(Some(aimed), false));
            assert_eq!(said.outcome, "can't tell");
            assert!(!said.why.contains("no sign") && !said.why.contains("not pulled"));
            assert!(said.why.contains("can't tell"), "{}", said.why);
            assert!(
                said.why.ends_with(": Link went to FakeHill"),
                "{}",
                said.why
            );
        };
        for item in [Weapon::DinsFire, Weapon::Hookshot, Weapon::Slingshot] {
            said(item);
        }
    }

    #[test]
    fn a_cast_says_it_was_cast_with_no_look_to_be_off() {
        let cast = Aimed {
            item: Weapon::DinsFire,
            fired: None,
            changed: vec![],
            ..aimed(vec![])
        };
        let said = wield_said(&wielded(Some(cast), false));
        assert_eq!(
            (said.kind, said.outcome.as_str(), said.why.as_str()),
            (
                crate::Kind::GaveUp,
                "no hit",
                "cast DinsFire facing 1.5,2.0,3.0: no sign of a hit"
            )
        );
    }

    #[test]
    fn ocarina_is_done_once_the_game_heard_the_song() {
        let played = |registered| Played {
            song: Song::SariasSong,
            notes: vec!["FakeNote"],
            in_songbook: true,
            registered,
            map: Some("FakeHill_Child".into()),
            flags: vec!["FakeFlag_Done false -> true".into()],
            changed: vec![],
        };
        let heard = played_said(&played(true));
        assert_eq!(
            (heard.kind, heard.outcome.as_str()),
            (crate::Kind::Done, "registered")
        );
        assert_eq!(heard.evidence.unwrap()["song"], "sarias-song");
        let unheard = played_said(&played(false));
        assert_eq!(
            (unheard.kind, unheard.outcome.as_str()),
            (crate::Kind::GaveUp, "not registered")
        );
    }
}
