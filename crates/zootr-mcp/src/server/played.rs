//! The tools on the run's game, through a client of a fake run.

use std::path::Path;

use rmcp::model::CallToolRequestParams;

use super::*;

/// A served fake run, in play.
pub(super) async fn playing() -> (crate::fake_world::Client, crate::fake_world::FakeWorld) {
    let (server, world) =
        crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
    world.grant();
    let (client, ..) = crate::fake_world::client(server, std::future::pending()).await;
    let said = crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
    assert_eq!(said["outcome"], "in play", "{said}");
    (client, world)
}

/// A served fake run of the start `name`, in play, its looks answered by
/// `looker` when given.
async fn playing_as(
    name: &str,
    looker: Option<crate::run::Looker>,
) -> (crate::fake_world::Client, crate::fake_world::FakeWorld) {
    let (sense, times) = (Duration::from_secs(10), crate::fake_world::QUICK);
    let (server, world) = match looker {
        Some(looker) => crate::fake_world::served_looking(sense, times, looker),
        None => crate::fake_world::served(sense, times),
    };
    world.grant();
    let (client, ..) = crate::fake_world::client(server, std::future::pending()).await;
    let said = crate::fake_world::call(&client, "start", json!({ "name": name })).await;
    assert_eq!(said["outcome"], "in play", "{said}");
    (client, world)
}

/// A looker that answers every question true, keeping the frames it's
/// asked about.
fn seeing_true() -> (crate::run::Looker, Arc<std::sync::Mutex<Vec<String>>>) {
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = asked.clone();
    let looker: crate::run::Looker = Arc::new(move |frame: &Path, questions: &[String]| {
        let name = frame.file_name().unwrap().to_string_lossy().into_owned();
        kept.lock().unwrap().push(name);
        Ok(zootr_live::look::Looked {
            answers: questions.iter().map(|q| (q.clone(), json!(true))).collect(),
            model: "FakeModel".into(),
            secs: 0.5,
            frame: Some(frame.to_path_buf()),
        })
    });
    (looker, asked)
}

/// `tool`'s whole result for `args`: the picture is no structured
/// content.
async fn result(
    client: &crate::fake_world::Client,
    tool: &'static str,
    args: Value,
) -> CallToolResult {
    let mut params = CallToolRequestParams::new(tool);
    if let Value::Object(args) = args {
        params = params.with_arguments(args);
    }
    client.call_tool(params).await.unwrap()
}

/// `tool`'s answer to `args`, a refusal as `outcome` that read nothing
/// of the game and saved no frame.
pub(super) async fn unread(
    client: &crate::fake_world::Client,
    world: &crate::fake_world::FakeWorld,
    tool: &'static str,
    args: Value,
    outcome: &str,
) -> Value {
    use std::sync::atomic::Ordering::SeqCst;
    let fakes = &world.fakes;
    let read = || {
        (
            fakes.called.load(SeqCst),
            fakes.states.load(SeqCst),
            fakes.reaches.load(SeqCst),
        )
    };
    let before = read();
    let said = crate::fake_world::call(client, tool, args).await;
    assert_eq!(
        (&said["kind"], &said["outcome"]),
        (&json!("refused"), &json!(outcome)),
        "{said}"
    );
    assert_eq!(read(), before, "{tool} read the game: {said}");
    assert!(
        said.get("frame").is_none() && said.get("link").is_none(),
        "{said}"
    );
    said
}

/// The answer a game with no parts gives a verb that reaches it.
pub(super) fn reached(said: &Value) {
    assert_eq!(
        (&said["kind"], &said["outcome"]),
        (&json!("gave up"), &json!("failed")),
        "{said}"
    );
    let why = said["why"].as_str().unwrap();
    assert!(why.contains("the fake game has no parts"), "{said}");
}

/// `calls` reach a quiet game a frame each, and are refused on a busy
/// screen (but those that clear it) and past the box.
pub(super) async fn gated(calls: &[(&'static str, Value)]) {
    use crate::fake_world::call;
    let (client, world) = playing().await;
    for (n, (tool, args)) in calls.iter().enumerate() {
        let said = call(&client, tool, args.clone()).await;
        reached(&said);
        assert_eq!(said["frame"], format!("f{:03}", n + 1), "{said}");
    }
    world.fakes.opening(true);
    let (tool, args) = &calls[0];
    let busy = call(&client, tool, args.clone()).await;
    assert_eq!(busy["open"], true, "{busy}");
    for (tool, args) in calls {
        let said = call(&client, tool, args.clone()).await;
        let through = PLAYED
            .iter()
            .any(|t| t.name == *tool && t.role == Role::Clears);
        match through {
            true => reached(&said),
            false => assert_eq!(said["outcome"], "screen busy", "{said}"),
        }
    }
    world.pass(crate::fake_world::QUICK.minute * 20);
    for (tool, args) in calls {
        let said = call(&client, tool, args.clone()).await;
        assert_eq!(said["outcome"], "box over", "{said}");
    }
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn start_says_the_open_question_and_the_card() {
    let (server, world) =
        crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
    world.grant();
    let (client, ..) = crate::fake_world::client(server, std::future::pending()).await;
    let said = crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
    let evidence = &said["evidence"];
    assert_eq!(evidence["open"]["question"], 1, "{said}");
    assert_eq!(evidence["open"]["ask"], "Does the fake door open?");
    assert_eq!(evidence["card"], CARD);
    assert_eq!(evidence["seed"], "7", "a seed is an id: text");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn dismiss_says_whether_the_screen_went_quiet() {
    let (client, world) = playing().await;
    let quiet = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(
        (&quiet["kind"], &quiet["outcome"]),
        (&json!("done"), &json!("quiet")),
        "{quiet}"
    );
    assert_eq!(quiet["frame"], "f001");
    world.fakes.opening(true);
    world.fakes.sticking();
    let stuck = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(
        (&stuck["kind"], &stuck["outcome"]),
        (&json!("gave up"), &json!("still busy")),
        "{stuck}"
    );
    assert_eq!(stuck["open"], true);
    assert_eq!(stuck["frame"], "f002");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn an_act_link_dies_in_gives_up_as_died() {
    let (client, world) = playing().await;
    world.fakes.killing(true);
    let died = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(
        (&died["kind"], &died["outcome"]),
        (&json!("gave up"), &json!("died")),
        "{died}"
    );
    let why = died["why"].as_str().unwrap();
    assert!(why.contains("Try Again") && why.contains("quiet"), "{why}");
    let state = crate::fake_world::call(&client, "state", json!({})).await;
    assert_eq!(state["kind"], "done", "a sense still answers: {state}");
    assert_eq!(state["evidence"]["dead"], true, "{state}");
    world.fakes.killing(false);
    let back = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(back["outcome"], "quiet", "{back}");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn past_the_box_acts_are_refused_and_senses_answer() {
    let (client, world) = playing().await;
    world.pass(crate::fake_world::QUICK.minute * 20);
    let refused = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(
        (&refused["kind"], &refused["outcome"]),
        (&json!("refused"), &json!("box over")),
        "{refused}"
    );
    assert!(
        refused["why"].as_str().unwrap().contains("senses"),
        "{refused}"
    );
    let state = crate::fake_world::call(&client, "state", json!({})).await;
    assert_eq!(state["kind"], "done", "{state}");
    assert_eq!(state["clock"], json!({ "run": 20, "question": 20 }));
    let seen = crate::fake_world::call(&client, "see", json!({})).await;
    assert_eq!(seen["kind"], "done", "{seen}");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn past_the_questions_minutes_acts_are_refused_until_it_is_answered() {
    let (client, world) = playing().await;
    let frame = crate::fake_world::call(&client, "dismiss", json!({})).await["frame"].clone();
    world.pass(crate::fake_world::QUICK.minute * 5);
    let refused = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(refused["outcome"], "question over", "{refused}");
    assert!(
        refused["why"].as_str().unwrap().contains("answer it"),
        "{refused}"
    );
    let args = json!({ "question": 1, "verdict": "no", "frames": [frame] });
    let answered = crate::fake_world::call(&client, "answer", args).await;
    assert_eq!(answered["kind"], "done", "{answered}");
    let again = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(again["kind"], "done", "{again}");
    assert_eq!(again["clock"], json!({ "run": 5, "question": 0 }));
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn after_a_busy_act_acts_are_refused_until_dismiss_reads_the_screen_quiet() {
    let (server, world) =
        crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
    world.grant();
    let (client, ..) = crate::fake_world::client(server.clone(), std::future::pending()).await;
    crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
    let act = || {
        let verb = |_: &mut dyn Play, _: &Runner, _| Ok(Said::done("FakeActed", "fake"));
        let pending = std::future::pending();
        server.playing(
            "FakeAct",
            Role::Act,
            Duration::from_secs(10),
            Nothing {},
            pending,
            |_, _, _| Ok(()),
            verb,
        )
    };
    let outcome = |result: CallToolResult| result.structured_content.unwrap()["outcome"].clone();
    world.fakes.opening(true);
    let busy = act().await.structured_content.unwrap();
    assert_eq!(
        (&busy["outcome"], &busy["open"]),
        (&json!("FakeActed"), &json!(true))
    );
    assert_eq!(outcome(act().await), "screen busy");
    let dismissed = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(dismissed["outcome"], "quiet", "{dismissed}");
    assert_eq!(outcome(act().await), "FakeActed");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn an_act_cancelled_mid_way_leaves_the_screen_busy_for_the_next_act() {
    let (server, world) =
        crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
    world.grant();
    let (client, ..) = crate::fake_world::client(server.clone(), std::future::pending()).await;
    crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
    world.fakes.opening(false);
    let (began, begun) = std::sync::mpsc::channel();
    let (go, gone) = std::sync::mpsc::channel::<()>();
    let (cancel, cancelled) = tokio::sync::oneshot::channel::<()>();
    let verb = move |_: &mut dyn Play, _: &Runner, _| {
        began.send(()).unwrap();
        gone.recv_timeout(Duration::from_secs(60)).unwrap();
        anyhow::bail!("FakeCutShort")
    };
    let cancelled = async {
        let _ = cancelled.await;
    };
    let acting = server.clone();
    let first = tokio::spawn(async move {
        let act = Duration::from_secs(10);
        let ready = |_: &Runner, _: &Known, _| Ok(());
        (acting.playing(
            "FakeAct",
            Role::Act,
            act,
            Nothing {},
            cancelled,
            ready,
            verb,
        ))
        .await
    });
    tokio::task::spawn_blocking(move || begun.recv_timeout(Duration::from_secs(60)).unwrap())
        .await
        .unwrap();
    cancel.send(()).unwrap();
    go.send(()).unwrap();
    let cut = first.await.unwrap().structured_content.unwrap();
    assert_ne!(cut["kind"], "done", "{cut}");
    let verb = |_: &mut dyn Play, _: &Runner, _| Ok(Said::done("FakeActed", "fake"));
    let next = server.playing(
        "FakeAct",
        Role::Act,
        Duration::from_secs(10),
        Nothing {},
        std::future::pending(),
        |_, _, _| Ok(()),
        verb,
    );
    let next = next.await.structured_content.unwrap();
    assert_eq!(next["outcome"], "screen busy", "{next}");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn see_and_frame_give_up_when_the_game_shows_nothing() {
    let (client, world) = playing().await;
    world.fakes.blinding(true);
    let seen = crate::fake_world::call(&client, "see", json!({})).await;
    assert_eq!(
        (&seen["kind"], &seen["outcome"]),
        (&json!("gave up"), &json!("failed")),
        "{seen}"
    );
    assert!(
        seen["why"]
            .as_str()
            .unwrap()
            .contains("the fake game shows nothing")
    );
    let framed = crate::fake_world::call(&client, "frame", json!({ "name": "fake-door" })).await;
    assert_eq!(
        (&framed["kind"], &framed["outcome"]),
        (&json!("gave up"), &json!("failed"))
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn an_act_with_no_picture_says_why_and_still_answers() {
    let (client, world) = playing().await;
    world.fakes.blinding(true);
    let said = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(said["kind"], "done", "{said}");
    assert_eq!(said.get("frame"), None);
    assert!(
        said["unframed"]
            .as_str()
            .unwrap()
            .contains("the fake game shows nothing"),
        "{said}"
    );
    client.cancel().await.unwrap();
}

/// A 4x4 PNG at `path`, as a picture from elsewhere.
fn stray(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image::RgbImage::new(4, 4)
        .save_with_format(path, image::ImageFormat::Png)
        .unwrap();
}

#[tokio::test]
async fn a_picture_that_lands_late_is_never_a_frame_and_its_id_isnt_used_again() {
    let (client, world) = playing().await;
    world.fakes.blinding(true);
    let unframed = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert!(unframed.get("frame").is_none(), "{unframed}");
    let files = world.files();
    stray(&files.plays.join(&files.run).join("frames").join("f001.png"));
    world.fakes.blinding(false);
    let said = crate::fake_world::call(&client, "dismiss", json!({})).await;
    assert_eq!(said["frame"], "f002", "{said}");
    let late = crate::fake_world::call(&client, "see", json!({ "frame": "f001" })).await;
    assert_eq!(late["outcome"], "unknown frame", "{late}");
    let frames = files.plays.join(&files.run).join("frames");
    assert_eq!(image::open(frames.join("f002.png")).unwrap().width(), 1280);
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn frames_left_in_the_folder_by_an_earlier_server_are_not_this_runs() {
    let (server, world) =
        crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
    let files = world.files();
    stray(&files.plays.join(&files.run).join("frames").join("f001.png"));
    world.grant();
    let (client, ..) = crate::fake_world::client(server, std::future::pending()).await;
    crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
    let seen = crate::fake_world::call(&client, "see", json!({ "frame": "f001" })).await;
    assert_eq!(seen["outcome"], "unknown frame", "{seen}");
    let args = json!({ "question": 1, "verdict": "yes", "frames": ["f001"] });
    let answer = crate::fake_world::call(&client, "answer", args).await;
    assert_eq!(answer["outcome"], "unknown frame", "{answer}");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn see_shows_now_or_an_earlier_frame_as_a_picture() {
    let (client, _world) = playing().await;
    let now = result(&client, "see", json!({})).await;
    let said = now.structured_content.clone().unwrap();
    assert_eq!(
        (&said["kind"], &said["frame"]),
        (&json!("done"), &json!("f001")),
        "{said}"
    );
    let image = now
        .content
        .iter()
        .find_map(|c| c.as_image())
        .expect("a picture");
    assert_eq!(image.mime_type, "image/jpeg");
    let earlier = result(&client, "see", json!({ "frame": "f001" })).await;
    assert!(earlier.content.iter().any(|c| c.as_image().is_some()));
    let unknown = crate::fake_world::call(&client, "see", json!({ "frame": "f099" })).await;
    assert_eq!(
        (&unknown["kind"], &unknown["outcome"]),
        (&json!("refused"), &json!("unknown frame"))
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn frame_saves_evidence_once_under_a_plain_name() {
    let (client, world) = playing().await;
    let args = json!({ "name": "fake-door", "caption": "the fake door, shut" });
    let said = crate::fake_world::call(&client, "frame", args.clone()).await;
    assert_eq!(
        (&said["kind"], &said["frame"]),
        (&json!("done"), &json!("f001")),
        "{said}"
    );
    let evidence = world.evidence();
    let jpeg = image::open(evidence.join("fake-door.jpg")).unwrap();
    assert_eq!(jpeg.width().max(jpeg.height()), 900);
    let captions = std::fs::read_to_string(evidence.join("captions.tsv")).unwrap();
    assert!(
        captions.ends_with("\tfake-door.jpg\tthe fake door, shut\n"),
        "{captions}"
    );
    assert_eq!(
        said["evidence"]["mirror"],
        json!(
            Path::new("fake-mirror")
                .join(captions_dir(&evidence))
                .join("fake-door.jpg")
        )
    );
    let again = crate::fake_world::call(&client, "frame", args).await;
    assert_eq!(
        (&again["kind"], &again["outcome"]),
        (&json!("refused"), &json!("name taken"))
    );
    let bad = crate::fake_world::call(&client, "frame", json!({ "name": "../fake" })).await;
    assert_eq!(
        (&bad["kind"], &bad["outcome"]),
        (&json!("refused"), &json!("bad name"))
    );
    assert!(bad.get("link").is_none(), "a refusal reads nothing: {bad}");
    let id = crate::fake_world::call(&client, "frame", json!({ "name": "f002" })).await;
    assert_eq!(id["outcome"], "bad name", "{id}");
    let split = json!({ "name": "fake-split", "caption": "fake\tdoor\r\nshut" });
    crate::fake_world::call(&client, "frame", split).await;
    let captions = std::fs::read_to_string(evidence.join("captions.tsv")).unwrap();
    assert_eq!(captions.lines().count(), 2, "{captions:?}");
    assert!(
        captions.ends_with("\tfake-split.jpg\tfake door  shut\n"),
        "{captions:?}"
    );
    let seen = crate::fake_world::call(&client, "see", json!({ "frame": "fake-door" })).await;
    assert_eq!(seen["frame"], "f001", "{seen}");
    assert!(
        seen["why"].as_str().unwrap().contains("evidence at"),
        "{seen}"
    );
    client.cancel().await.unwrap();
}

/// The date and session folders `evidence` ends in.
fn captions_dir(evidence: &Path) -> std::path::PathBuf {
    let mut parts = evidence.components().rev().take(2).collect::<Vec<_>>();
    parts.reverse();
    parts.iter().collect()
}

#[tokio::test]
async fn look_answers_in_words_never_a_picture_and_its_frame_is_the_runs() {
    let (looker, asked) = seeing_true();
    let (client, world) = playing_as("fake-look", Some(looker)).await;
    let args = json!({ "questions": ["Is a FakeBox open?", "What does the FakeSign say?:"] });
    let now = result(&client, "look", args).await;
    let said = now.structured_content.clone().unwrap();
    assert_eq!(
        (&said["kind"], &said["outcome"], &said["frame"]),
        (&json!("done"), &json!("looked"), &json!("f001")),
        "{said}"
    );
    assert_eq!(said["evidence"]["answers"]["Is a FakeBox open?"], true);
    assert_eq!(said["evidence"]["model"], "FakeModel");
    assert!(now.content.iter().all(|c| c.as_image().is_none()));
    let args = json!({ "questions": ["Is a FakeBox open?"], "frame": "f001" });
    let earlier = crate::fake_world::call(&client, "look", args).await;
    assert_eq!(earlier["frame"], "f001", "{earlier}");
    assert_eq!(*asked.lock().unwrap(), ["f001.png", "f001.png"]);
    let log = std::fs::read_to_string(world.evidence().join("log.txt")).unwrap();
    let last: Vec<&str> = log.lines().last().unwrap().split('\t').collect();
    assert_eq!(
        last[3..],
        ["done: looked", "f001", r#"{"Is a FakeBox open?":true}"#]
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn a_runs_eyes_say_which_of_see_and_look_it_has() {
    let (looker, _) = seeing_true();
    let one = json!({ "questions": ["Is a FakeBox open?"] });
    let (client, world) = playing_as("fake-run", Some(looker.clone())).await;
    unread(&client, &world, "look", one.clone(), "not this run's eyes").await;
    client.cancel().await.unwrap();
    let (client, world) = playing_as("fake-look", Some(looker.clone())).await;
    unread(&client, &world, "see", json!({}), "not this run's eyes").await;
    client.cancel().await.unwrap();
    let (client, _world) = playing_as("fake-both", Some(looker)).await;
    let seen = crate::fake_world::call(&client, "see", json!({})).await;
    assert_eq!(seen["kind"], "done", "{seen}");
    let looked = crate::fake_world::call(&client, "look", one).await;
    assert_eq!(looked["kind"], "done", "{looked}");
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn look_refuses_without_a_model_or_questions_and_gives_up_when_the_model_fails() {
    let one = json!({ "questions": ["Is a FakeBox open?"] });
    let (client, world) = playing_as("fake-look", None).await;
    unread(&client, &world, "look", one.clone(), "no eyes").await;
    client.cancel().await.unwrap();
    let failing: crate::run::Looker =
        Arc::new(|_: &Path, _: &[String]| Err(anyhow::anyhow!("FakeModel's image is too big")));
    let (client, world) = playing_as("fake-look", Some(failing)).await;
    for questions in [json!([]), json!(vec!["Is a FakeBox open?"; 9])] {
        let args = json!({ "questions": questions });
        unread(&client, &world, "look", args, "bad questions").await;
    }
    let failed = crate::fake_world::call(&client, "look", one).await;
    assert_eq!(
        (&failed["kind"], &failed["outcome"], &failed["frame"]),
        (&json!("gave up"), &json!("unanswered"), &json!("f001")),
        "{failed}"
    );
    assert!(
        failed["why"].as_str().unwrap().contains("too big"),
        "{failed}"
    );
    client.cancel().await.unwrap();
}
