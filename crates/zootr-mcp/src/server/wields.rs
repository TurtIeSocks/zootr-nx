//! The acts with what Link holds: `item` and `ocarina`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use zootr_live::dev::ocarina::{self, Played, Song};
use zootr_live::gear::{self, Wielded};
use zootr_live::target::Target;

use super::{Server, Tool, argued, first, graced, told};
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
    /// The item, as `find` of kind item gives it, or a start's word. For
    /// example `slingshot`.
    pub name: String,
    /// What to aim it at and fire: a placement's hash, a point `x,y,z`, or
    /// a name Link's map places once. A weapon alone. For example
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
        description = "Put an item Link holds on, from the menu, unless ZR holds it already; it gives nothing he lacks. Says what ZR holds. With AT, aim the weapon there and fire, and say whether the evidence shows a hit (flags that moved, a hook's pull, the target gone, something near it moved, an event) and how far off the look was."
    )]
    async fn item(
        &self,
        Parameters(wielding): Parameters<Wielding>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, wielding: Wielding| {
            let at = wielding.at.as_deref().map(str::parse::<Target>);
            let at = argued("at", at.transpose())?;
            if let Err(refused) = gear::wieldable(&wielding.name, &known.items, at.is_some()) {
                let said = Said::refusal(&refused.into()).expect("an item's refusal is typed");
                return Err(said.into());
            }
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
            let (romfs, dump) = (reader.romfs(), reader.game());
            let wielded = gear::item(dev, gd, input, romfs, dump, &name, at.as_ref())?;
            Ok(wield_said(&wielded))
        };
        self.reaching(ITEM, wielding, &context, ready, verb).await
    }

    #[tool(
        description = "Take the ocarina out and play a song. Says whether the game heard it (the prompt closed by itself, or a flag it set), whether it is in Link's songbook, the map it took him to, and the flags and named values that moved."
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

/// `item`'s answer: with a target, done as a hit only on its evidence;
/// without, done as what ZR came to hold.
fn wield_said(wielded: &Wielded) -> Said {
    let (done, word) = match (wielded.hit, wielded.equipped) {
        (Some(true), _) => (true, "hit"),
        (Some(false), _) => (false, "no hit"),
        (None, true) => (true, "equipped"),
        (None, false) => (true, "already on"),
    };
    told(done, word, first(wielded), wielded)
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
    use zootr_live::dev::aim::{Aimed, Weapon};

    use super::*;
    use crate::fake_world::{Client, QUICK, call};
    use crate::server::played::{playing, reached, unread};

    /// Each act once on a game with no parts: both reach it.
    async fn acted(client: &Client) -> Vec<Value> {
        let mut said = vec![];
        for (tool, args) in [
            ("item", json!({ "name": "deku-shield" })),
            ("ocarina", json!({ "song": "zeldas-lullaby" })),
        ] {
            said.push(call(client, tool, args).await);
        }
        said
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
        let first = acted(&client).await;
        assert_eq!(first[0]["frame"], "f001", "no refusal took a frame");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn each_act_reaches_the_game_and_its_answer_gives_its_frame() {
        let (client, _world) = playing().await;
        let said = acted(&client).await;
        for (said, frame) in said.iter().zip(["f001", "f002"]) {
            reached(said);
            assert_eq!(said["frame"], frame, "{said}");
        }
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn an_item_link_lacks_is_refused_with_what_he_holds_and_saves_no_frame() {
        let (client, world) = playing().await;
        world.fakes.refusing(gear::Refused::Unheld {
            item: "deku-shield".into(),
            held: vec!["FakeSword".into()],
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

    #[tokio::test]
    async fn past_the_box_and_on_a_busy_screen_both_are_refused() {
        let (client, world) = playing().await;
        world.fakes.opening(true);
        let busy = call(&client, "ocarina", json!({ "song": "suns-song" })).await;
        assert_eq!(busy["open"], true, "{busy}");
        for said in acted(&client).await {
            assert_eq!(said["outcome"], "screen busy", "{said}");
        }
        world.pass(QUICK.minute * 20);
        for said in acted(&client).await {
            assert_eq!(said["outcome"], "box over", "{said}");
        }
        client.cancel().await.unwrap();
    }

    fn aimed(moved: Vec<String>) -> Aimed {
        Aimed {
            item: Weapon::Slingshot,
            target: [1.5, 2.0, 3.0],
            off: (0.5, 1.0),
            turns: 2,
            pitch: 3.0,
            flags: vec![],
            changed: vec!["#63696a32 1 -> 2".into()],
            pulled: 0.0,
            there: None,
            moved,
            event: false,
            fired: Some(1),
        }
    }

    fn wielded(aimed: Option<Aimed>, equipped: bool) -> Wielded {
        Wielded {
            item: "FakeSling".into(),
            equipped,
            zr: Some("FakeSling".into()),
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
            (missed.kind, missed.outcome.as_str()),
            (crate::Kind::GaveUp, "no hit")
        );
        let on = wield_said(&wielded(None, false));
        assert_eq!(
            (on.kind, on.outcome.as_str()),
            (crate::Kind::Done, "already on")
        );
        assert_eq!(wield_said(&wielded(None, true)).outcome, "equipped");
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
