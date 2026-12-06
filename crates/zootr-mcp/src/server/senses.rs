//! The senses that read the game through the library: `around`, `read`
//! and `find`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use zootr::gamedata::GameData;
use zootr_live::nav::shove;
use zootr_live::{around, dev, find};

use super::{Server, Tool, argued, told};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::Said;
use crate::slot::Reached;

pub(super) const AROUND: Tool = played!(around, Role::Sense, None);
pub(super) const READ: Tool = played!(read, Role::Sense, None);
pub(super) const FIND: Tool = played!(find, Role::Sense, None);

/// `around`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Surveying {
    /// How far to look, in m, measured flat: above zero.
    pub radius: f32,
}

/// `read`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Reading {
    /// GameData names (`find` of kind flag gives them), or a placement's
    /// hash, which reads whether its check is taken.
    pub names: Vec<String>,
}

/// `find`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Finding {
    /// Part of a name, or a near miss of one.
    pub text: String,
    pub kind: find::Kind,
}

#[tool_router(router = senses, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "What is around Link within RADIUS m: the ground by clock hour from his facing (12 ahead, 3 to his right), walls, drops and steps, then each thing in reach nearest first with its name, placement hash, distance, height and hour, `placed` or `live` where a loaded actor stands now."
    )]
    async fn around(
        &self,
        Parameters(surveying): Parameters<Surveying>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready =
            |_: &Runner, surveying: Surveying| argued("radius", shove::positive(surveying.radius));
        let verb = |game: Reached, _: &Runner, radius| {
            let (romfs, dump) = (game.reader.romfs(), game.reader.game());
            let surveyed = around::surveyed(game.dev, romfs, dump, radius)?;
            Ok(told(true, "surveyed", &surveyed))
        };
        self.reaching(AROUND, surveying, &context, ready, verb)
            .await
    }

    #[tool(
        description = "Each value the game holds now, by its GameData name: its kind, what it takes, its default and what it holds. A placement's hash reads whether its check is taken. Every name is checked before any is read."
    )]
    async fn read(
        &self,
        Parameters(reading): Parameters<Reading>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, reading: Reading| match reading.names.is_empty() {
            true => Err(Said::refused("nothing to read", "give at least one name").into()),
            false => Ok(reading.names),
        };
        self.reaching(READ, reading, &context, ready, values).await
    }

    #[tool(
        description = "The exact names the other tools take, from part of one, best first: kind item (what a start gives), place (the map spots warp takes, MAP/SPOT), thing (the placements of Link's map, with their hashes and distances) or flag (the GameData names read takes)."
    )]
    async fn find(
        &self,
        Parameters(finding): Parameters<Finding>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, finding: Finding| {
            argued("text", find::asked(&finding.text)).map(|()| finding)
        };
        let verb = |game: Reached, _: &Runner, Finding { text, kind }| {
            let romfs = game.reader.romfs();
            let here = match kind {
                find::Kind::Thing => find::Here::read(game.dev, romfs).ok(),
                _ => None,
            };
            Ok(found(&find::find(romfs, &text, kind, here.as_ref())?))
        };
        self.reaching(FIND, finding, &context, ready, verb).await
    }
}

/// `find`'s answer: done with the names found, else given up.
fn found(found: &find::Found) -> Said {
    match found.hits.is_empty() {
        true => told(false, "nothing found", found),
        false => told(true, "found", found),
    }
}

/// `read`'s verb: every name checked by the installed seed's GameData,
/// then each read, a placement's hash as its check.
fn values(game: Reached, _: &Runner, names: Vec<String>) -> anyhow::Result<Said> {
    let romfs = game.reader.romfs();
    let gd = GameData::installed(romfs)?;
    let unknown: Vec<String> = (names.iter())
        .filter(|name| name.parse::<u64>().is_err())
        .filter_map(|name| gd.info(name).err())
        .map(|e| format!("{e:#}"))
        .collect();
    if !unknown.is_empty() {
        return Ok(Said::refused("unknown name", unknown.join("; ")));
    }
    let (mut lines, mut read) = (vec![], vec![]);
    for name in &names {
        let (line, value) = match name.parse::<u64>() {
            Ok(hash) => {
                let checked = game.dev.checked(romfs, hash)?.to_string();
                (checked.clone(), json!({ "name": name, "checked": checked }))
            }
            Err(_) => {
                let value = dev::value(&gd, name, Some(game.dev.game()))?;
                let line = value.to_string().replace('\n', ", ");
                (line, json!({ "name": name, "value": value }))
            }
        };
        lines.push(format!("{name}: {line}"));
        read.push(value);
    }
    Ok(Said {
        evidence: Some(json!(read)),
        ..Said::done("read", lines.join("; "))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use zootr_live::around::{Source, Surveyed, Thing, Things};
    use zootr_live::find::{Found, Hit, Kind};
    use zootr_live::live::actors::Hidden;

    use super::*;
    use crate::fake_world::{QUICK, call};
    use crate::server::played::{playing, reached, unread};

    /// A placement hash past what a client reads as a number exactly.
    const HASH: u64 = 0xfa4e_0000_0000_0001;

    #[tokio::test]
    async fn a_bad_argument_is_refused_before_the_game_is_read() {
        let (client, world) = playing().await;
        for (tool, args, outcome) in [
            ("around", json!({ "radius": 0.0 }), "bad radius"),
            ("around", json!({ "radius": -3.0 }), "bad radius"),
            ("read", json!({ "names": [] }), "nothing to read"),
            ("find", json!({ "text": " ", "kind": "item" }), "bad text"),
        ] {
            unread(&client, &world, tool, args, outcome).await;
        }
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn past_the_box_and_on_a_busy_screen_the_senses_reach_the_game_and_save_no_frame() {
        let (client, world) = playing().await;
        world.fakes.opening(true);
        call(&client, "dismiss", json!({})).await;
        world.fakes.opening(true);
        world.fakes.sticking();
        let stuck = call(&client, "dismiss", json!({})).await;
        assert_eq!(stuck["open"], true, "{stuck}");
        world.pass(QUICK.minute * 20);
        for (tool, args) in [
            ("around", json!({ "radius": 8.0 })),
            ("read", json!({ "names": ["FakeFlag_Done"] })),
            ("find", json!({ "text": "fake", "kind": "thing" })),
        ] {
            let said = call(&client, tool, args).await;
            reached(&said);
            assert!(said.get("frame").is_none(), "{said}");
        }
        client.cancel().await.unwrap();
    }

    #[test]
    fn around_says_each_hash_as_text() {
        let thing = Thing {
            name: "FakeChest".into(),
            hash: Some(HASH),
            distance: 2.0,
            height: 0.5,
            hour: 12,
            from: Source::Placed,
            hidden: Hidden::Shown,
        };
        let surveyed = Surveyed {
            map: "FakeHill_Child".into(),
            link: [1.0, 2.0, 3.0],
            yaw: 0.0,
            on_mesh: true,
            ground: vec![],
            things: Things {
                things: vec![thing],
                left: 0,
                carried: 0,
            },
        };
        let said = told(true, "surveyed", &surveyed).result();
        let said = said.structured_content.unwrap();
        assert_eq!(
            said["evidence"]["things"][0]["hash"],
            HASH.to_string(),
            "{said}"
        );
        assert!(!said["why"].as_str().unwrap().contains('\n'), "{said}");
    }

    #[test]
    fn find_says_each_hash_as_text_and_gives_up_on_no_name() {
        let made = |hits: Vec<Hit>| Found {
            text: "fake".into(),
            kind: Kind::Thing,
            searched: None,
            hits,
            left: 0,
        };
        let hit = Hit {
            name: "FakeChest".into(),
            kind: Kind::Thing,
            hash: Some(HASH),
            distance: Some(2.0),
        };
        let said = found(&made(vec![hit])).result();
        let said = said.structured_content.unwrap();
        assert_eq!(
            said["evidence"]["hits"][0]["hash"],
            HASH.to_string(),
            "{said}"
        );
        assert_eq!(said["outcome"], "found", "{said}");
        let none: Value = json!(found(&made(vec![])));
        assert_eq!(
            (&none["kind"], &none["outcome"]),
            (&json!("gave up"), &json!("nothing found"))
        );
    }
}
