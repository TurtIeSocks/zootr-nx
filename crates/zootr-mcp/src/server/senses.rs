//! The senses that read the game through `zootr-live`: `around`, `read`
//! and `find`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use zootr_game::gamedata::GameData;
use zootr_live::dev::checked::Checked;
use zootr_live::nav::shove;
use zootr_live::{around, dev, find};

use super::{Server, Tool, argued, told};
use crate::boxes::Role;
use crate::frame::Play;
use crate::run::Runner;
use crate::said::Said;
use crate::slot::Reached;
use crate::world::Known;

/// The events `play` takes, as the run keeps them.
type Events = std::sync::Arc<std::collections::BTreeSet<String>>;

pub(super) const AROUND: Tool = played!(around, Role::Sense, None);
pub(super) const READ: Tool = played!(read, Role::Sense, None);
pub(super) const FIND: Tool = played!(find, Role::Sense, None);

/// `around`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Surveying {
    /// How far to look around Link, in m, measured flat: above zero. For
    /// example `12`.
    pub radius: f32,
}

/// `read`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Reading {
    /// What to read: GameData names, as `find` of kind flag gives them, or
    /// placement hashes, each read as whether its check is taken. For
    /// example `["12345678901234567890"]`.
    pub names: Vec<String>,
}

/// `find`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Finding {
    /// Part of a name, or a near miss of one. For example `chest`.
    pub text: String,
    /// Which names to look through. For example `thing`.
    pub kind: find::Kind,
}

#[tool_router(router = senses, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "What is around Link within RADIUS m: the ground by clock hour from his facing (12 ahead, 3 to his right), walls, drops and steps, then each thing in reach nearest first with its name, placement hash, distance, height and hour, `placed` or `live` where a loaded actor stands now, and `taken` where its check is marked (a taken pickup's actor can stay; a broken pot is marked once what it dropped is taken). A drop lying loose is live with no hash: `use` takes it by its name. Live things load only near Link: warp beside a spot before reading what stands there."
    )]
    async fn around(
        &self,
        Parameters(surveying): Parameters<Surveying>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, surveying: Surveying| {
            argued("radius", shove::positive(surveying.radius))
        };
        let verb = |game: Reached, _: &Runner, radius| {
            let (romfs, dump) = game.reader.files();
            let mut surveyed = around::surveyed(game.dev, romfs, dump, radius)?;
            // A pickup's actor can stay once it is taken: its check says.
            let things = &mut surveyed.things;
            let taken = game.dev.taken(romfs, game.gd, &things.hashes());
            let unread = taken.map(|taken| things.mark(&taken)).err();
            let line = surveyed_line(&surveyed, radius);
            Ok(unmarked(told(true, "surveyed", line, &surveyed), unread))
        };
        self.reaching(AROUND, surveying, &context, ready, verb)
            .await
    }

    #[tool(
        description = "Each value the game holds now, by its GameData name: its kind, what it takes, its default and what it holds. A placement's hash reads whether its check is taken: true, false, or no `checked` where the check has no flag. Every name is checked before the game is read."
    )]
    async fn read(
        &self,
        Parameters(reading): Parameters<Reading>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, reading: Reading| asked(&known.gd, reading.names);
        self.reaching(READ, reading, &context, ready, values).await
    }

    #[tool(
        description = "The exact names the other tools take, from part of one: kind item (what a start gives), place (the map spots warp takes, MAP/SPOT), thing (the placements of Link's map, with their hashes and distances; a placement's hash finds that one placement; `taken` where its check is marked), flag (the GameData names read and warp's hold take) or event (the events play starts). Best first: the exact name, then names holding the text (shortest first), then near misses; things within each of those nearest Link first. At most 20, and how many more."
    )]
    async fn find(
        &self,
        Parameters(finding): Parameters<Finding>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, finding: Finding| {
            argued("text", find::asked(&finding.text))?;
            Ok((finding, known.events.clone()))
        };
        let verb = |game: &mut dyn Play, _: &Runner, (finding, events): (Finding, Events)| {
            let Finding { text, kind } = finding;
            if kind == find::Kind::Event {
                return Ok(found(&find::events(&text, &events)?));
            }
            let game = game.reached()?;
            let romfs = game.reader.romfs();
            // A game is up: where Link is is read, or the find gives up.
            let here = match kind {
                find::Kind::Thing => Some(find::LinksMap::read(game.dev, romfs)?),
                _ => None,
            };
            let mut hits = find::find(romfs, &text, kind, here.as_ref())?;
            let taken = game.dev.taken(romfs, game.gd, &hits.hashes());
            let unread = taken.map(|taken| hits.mark(&taken)).err();
            Ok(unmarked(found(&hits), unread))
        };
        self.played(FIND, finding, &context, ready, verb).await
    }
}

/// `said` with why which of its things are taken couldn't be read, so none
/// is marked.
fn unmarked(said: Said, unread: Option<anyhow::Error>) -> Said {
    match unread {
        None => said,
        Some(e) => Said {
            why: format!("{}; which are taken wasn't read: {e:#}", said.why),
            ..said
        },
    }
}

/// `around`'s line: how much it saw, and where.
fn surveyed_line(surveyed: &around::Surveyed, radius: f32) -> String {
    let things = &surveyed.things;
    let more = match things.left {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!(
        "{} things{more} and {} ground lines within {radius} m of Link in {}",
        things.things.len(),
        surveyed.ground.len(),
        surveyed.map
    )
}

/// `find`'s answer: done with the names found, else given up.
fn found(found: &find::Found) -> Said {
    let find::Found {
        text,
        kind,
        searched,
        hits,
        left,
    } = found;
    let place = searched.as_ref().map_or(String::new(), |s| format!(" {s}"));
    match hits.is_empty() {
        true => {
            let why = format!("no {kind} is named like {text}{place}");
            told(false, "nothing found", why, found)
        }
        false => {
            let more = match left {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            let why = format!("{} {kind} names like {text}{more}{place}", hits.len());
            told(true, "found", why, found)
        }
    }
}

/// One thing `read` reads: a placement's check by its hash, or a value by
/// its GameData name.
#[derive(Debug, PartialEq)]
enum Asked {
    Check(u64),
    Value(String),
}

/// What `read` reads of `names`, each a hash or a name `gd` has: refused
/// whole if any name isn't, before the game is reached.
fn asked(gd: &GameData, names: Vec<String>) -> Result<Vec<Asked>, Box<Said>> {
    if names.is_empty() {
        return Err(Said::refused("nothing to read", "give at least one name").into());
    }
    let asked: Vec<Asked> = (names.into_iter())
        .map(|name| match name.parse() {
            Ok(hash) => Asked::Check(hash),
            Err(_) => Asked::Value(name),
        })
        .collect();
    let unknown: Vec<String> = (asked.iter())
        .filter_map(|asked| match asked {
            Asked::Value(name) => gd.info(name).err().map(|e| format!("{e:#}")),
            Asked::Check(_) => None,
        })
        .collect();
    match unknown.is_empty() {
        true => Ok(asked),
        false => {
            let said = Said {
                evidence: Some(json!({ "unknown": unknown })),
                ..Said::refused("unknown name", unknown.join("; "))
            };
            Err(said.into())
        }
    }
}

/// One thing `read` read.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Read {
    /// A placement's check: `checked` whether it is taken, absent where it
    /// has no flag, which `flag` says.
    Check {
        name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        checked: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        flag: Option<String>,
    },
    Value {
        name: String,
        value: dev::Value,
    },
}

/// `read`'s verb: the hashes' checks read together, by the run's GameData,
/// then each name's value.
fn values(game: Reached, _: &Runner, asked: Vec<Asked>) -> anyhow::Result<Said> {
    let Reached {
        dev, reader, gd, ..
    } = game;
    let checks = |hashes: &[u64]| dev.checks(reader.romfs(), gd, hashes);
    let value = |name: &str| dev::value(gd, name, Some(dev.game()));
    read_out(asked, checks, value)
}

/// `read`'s answer to `asked`: `checks` reads every hash's check at once,
/// `value` each name's value. Any read that fails fails the answer.
fn read_out(
    asked: Vec<Asked>,
    checks: impl FnOnce(&[u64]) -> anyhow::Result<Vec<Checked>>,
    mut value: impl FnMut(&str) -> anyhow::Result<dev::Value>,
) -> anyhow::Result<Said> {
    let hashes: Vec<u64> = (asked.iter())
        .filter_map(|asked| match asked {
            Asked::Check(hash) => Some(*hash),
            Asked::Value(_) => None,
        })
        .collect();
    let mut checked = match hashes.is_empty() {
        true => vec![],
        false => checks(&hashes)?,
    }
    .into_iter();
    let mut read = vec![];
    for asked in asked {
        read.push(match asked {
            Asked::Check(hash) => {
                let check = checked.next().expect("a check for each hash");
                let (checked, flag) = match check {
                    Checked::Is(set) => (Some(set), None),
                    none => (None, Some(none.to_string())),
                };
                let name = hash.to_string();
                Read::Check {
                    name,
                    checked,
                    flag,
                }
            }
            Asked::Value(name) => Read::Value {
                value: value(&name)?,
                name,
            },
        });
    }
    let names: Vec<&str> = (read.iter())
        .map(|read| match read {
            Read::Check { name, .. } | Read::Value { name, .. } => name.as_str(),
        })
        .collect();
    let why = format!("{} read: {}", read.len(), names.join(", "));
    Ok(Said {
        evidence: Some(json!(read)),
        ..Said::done("read", why)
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
    use crate::server::played::{HASH, playing, reached, unread};

    #[test]
    fn a_failed_read_of_what_is_taken_is_said() {
        let said = Said::done("surveyed", "3 things");
        assert_eq!(unmarked(said.clone(), None).why, "3 things");
        let why = unmarked(said, Some(anyhow::anyhow!("FakeHistory is torn"))).why;
        assert!(why.starts_with("3 things; "), "{why}");
        assert!(why.contains("FakeHistory is torn"), "{why}");
    }

    #[tokio::test]
    async fn a_bad_argument_is_refused_before_the_game_is_read() {
        let (client, world) = playing().await;
        for (tool, args, outcome) in [
            ("around", json!({ "radius": 0.0 }), "bad radius"),
            ("around", json!({ "radius": -3.0 }), "bad radius"),
            ("read", json!({ "names": [] }), "nothing to read"),
            (
                "read",
                json!({ "names": ["FakeFlag_Done", "FakeFlag_Gone", "7"] }),
                "unknown name",
            ),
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
        let reaches = || {
            world
                .fakes
                .reaches
                .load(std::sync::atomic::Ordering::SeqCst)
        };
        let before = reaches();
        let events = call(&client, "find", json!({ "text": "flow", "kind": "event" })).await;
        assert_eq!(
            (&events["kind"], &events["evidence"]["hits"][0]["name"]),
            (&json!("done"), &json!("FakeFlow")),
            "the run's own list, past the box: {events}"
        );
        assert_eq!(reaches(), before, "no part of the game was asked for");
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
            taken: true,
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
        let why = surveyed_line(&surveyed, 8.0);
        let said = told(true, "surveyed", why, &surveyed).result();
        let said = said.structured_content.unwrap();
        assert_eq!(
            said["evidence"]["things"][0]["hash"],
            HASH.to_string(),
            "{said}"
        );
        assert_eq!(said["evidence"]["things"][0]["taken"], true);
        assert_eq!(
            said["why"],
            "1 things and 0 ground lines within 8 m of Link in FakeHill_Child"
        );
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
            taken: false,
            absent: false,
        };
        let said = found(&made(vec![hit])).result();
        let said = said.structured_content.unwrap();
        assert_eq!(
            said["evidence"]["hits"][0]["hash"],
            HASH.to_string(),
            "{said}"
        );
        assert_eq!(said["outcome"], "found", "{said}");
        assert_eq!(said["why"], "1 thing names like fake", "{said}");
        let none: Value = json!(found(&made(vec![])));
        assert_eq!(
            (&none["kind"], &none["outcome"]),
            (&json!("gave up"), &json!("nothing found"))
        );
    }

    #[test]
    fn read_checks_every_name_first_then_reads_the_hashes_together() {
        let gd = GameData::default().with_bool("FakeFlag_Done");
        let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        let refused = asked(&gd, names(&["FakeFlag_Done", "FakeFlag_Gone"])).unwrap_err();
        assert_eq!(refused.outcome, "unknown name", "{refused}");
        let unknown = &refused.evidence.unwrap()["unknown"];
        let unknown = unknown.as_array().unwrap();
        assert_eq!(unknown.len(), 1, "only the name it lacks: {unknown:?}");
        let lacked = unknown[0].as_str().unwrap();
        assert!(
            lacked.ends_with(" no entry named or hashed FakeFlag_Gone. Nearest: FakeFlag_Done"),
            "{lacked}"
        );
        let asked = asked(&gd, names(&["7", "FakeFlag_Done", "8", "9"])).unwrap();
        assert_eq!(asked[1], Asked::Value("FakeFlag_Done".into()));
        let checks = |hashes: &[u64]| {
            assert_eq!(hashes, [7, 8, 9], "read together, once");
            Ok(vec![Checked::Is(true), Checked::Is(false), Checked::NoFlag])
        };
        let value = |name: &str| {
            Ok(dev::Value {
                info: gd.info(name)?,
                game: true,
                live: Some("false".into()),
                expr: None,
            })
        };
        let said = read_out(asked, checks, value).unwrap();
        assert_eq!(said.why, "4 read: 7, FakeFlag_Done, 8, 9");
        let read = said.evidence.unwrap();
        assert_eq!(read[0], json!({ "name": "7", "checked": true }));
        assert_eq!(read[1]["value"]["live"], "false");
        assert_eq!(read[2], json!({ "name": "8", "checked": false }));
        assert_eq!(read[3], json!({ "name": "9", "flag": "no flag" }));
    }

    #[test]
    fn a_read_that_fails_fails_the_answer() {
        let asked = vec![Asked::Value("FakeFlag_Done".into())];
        let checks = |_: &[u64]| unreachable!("no hash was asked");
        let lost = |_: &str| anyhow::bail!("the fake game was lost");
        let err = read_out(asked, checks, lost).unwrap_err();
        assert_eq!(err.to_string(), "the fake game was lost");
    }
}
