//! The bug report zip: what the maintainer needs to replay a problem, and
//! never a game file. Built from plain data, so tests feed it temp folders.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

use crate::config::Config;
use crate::history::History;
use crate::playthroughs::{self, Runs};
use zootr_game::game::Release;
use zootr_game::logging;
use zootr_game::platform::home;
use zootr_game::zip::Builder;
use zootr_seed::generate::Extras;

/// A log over this many bytes keeps its last this many.
pub const LOG_TAIL: u64 = 5 * 1024 * 1024;

/// The save folder's files a replay needs: the six slots and the options.
const SLOTS: [&str; 6] = [
    "slot_00", "slot_01", "slot_02", "slot_03", "slot_04", "slot_05",
];
const OPTIONS: &str = "option.sav";

/// The seed a report is about.
pub struct Seed {
    pub name: String,
    /// The seed, settings and extras as one line.
    pub share: String,
    pub settings: Value,
    pub extras: Value,
    /// The seed's whole report, the spoiler.
    pub spoiler: Value,
}

/// Everything a report holds.
#[derive(Default)]
pub struct Input {
    pub version: String,
    pub commit: String,
    /// The run's name, for a run's report.
    pub run: Option<String>,
    /// The picked target's name and game build, or the run's. Never its
    /// paths.
    pub target: Option<(String, Option<Release>)>,
    /// The page the player was on.
    pub page: String,
    pub note: String,
    /// A quick report's: where the game was, a line each.
    pub moment: Vec<String>,
    /// Replaced by `~` in every text the zip holds.
    pub home: Option<PathBuf>,
    pub logs: PathBuf,
    /// The running session's app log.
    pub app_log: Option<PathBuf>,
    /// A run's report: the run's own app log, the lines logged for it.
    /// A panic on a thread working for no run is only in [`Self::app_log`].
    pub run_log: Option<PathBuf>,
    pub save_dir: Option<PathBuf>,
    pub seed: Option<Seed>,
    /// What couldn't be read, told in `report.md`.
    pub problems: Vec<String>,
}

impl Input {
    /// What this machine's picked target and installed seed give. A part
    /// that can't be read goes in `problems` and the rest still gets in.
    pub fn current(
        version: String,
        commit: String,
        page: String,
        note: String,
        app_log: Option<PathBuf>,
    ) -> Result<Self> {
        let mut input = Self {
            version,
            commit,
            page,
            note,
            home: home(),
            logs: logging::logs()?,
            app_log,
            ..Self::default()
        };
        match Config::load().map(|c| c.target()) {
            Ok(Ok(t)) => {
                input.target = Some((t.name, t.release));
                input.save_dir = t.save_dir;
            }
            Ok(Err(_)) => {}
            Err(e) => input.problems.push(format!("the config: {e:#}")),
        }
        match Self::installed_seed() {
            Ok(seed) => input.seed = seed,
            Err(e) => input.problems.push(format!("the installed seed: {e:#}")),
        }
        Ok(input)
    }

    fn installed_seed() -> Result<Option<Seed>> {
        let history = History::load()?;
        (history.installed().id)
            .map(|id| Seed::of(&history, id))
            .transpose()
    }

    /// What run `id` gives: its target, its seed, its logs folder and its
    /// save where it is now, with the running session's `app_log`. A part
    /// that can't be read goes in `problems` and the rest still gets in.
    pub fn for_run(
        version: String,
        commit: String,
        page: String,
        note: String,
        app_log: Option<PathBuf>,
        id: &str,
    ) -> Result<Self> {
        let input = Self {
            version,
            commit,
            page,
            note,
            home: home(),
            app_log,
            ..Self::default()
        };
        let config = Config::load()?;
        let runs = Runs::load()?;
        let (history, problem) = match History::load() {
            Ok(h) => (h, None),
            Err(e) => (History::default(), Some(format!("the history: {e:#}"))),
        };
        let mut input = input.with_run(&config, &runs, &history, id)?;
        input.problems.extend(problem);
        Ok(input)
    }

    /// This report made about run `id` of `runs`.
    fn with_run(
        mut self,
        config: &Config,
        runs: &Runs,
        history: &History,
        id: &str,
    ) -> Result<Self> {
        let run = runs.get(id)?;
        let target = (config.targets.iter()).find(|t| t.name == run.target);
        self.run = Some(run.name.clone());
        self.target = Some((run.target.clone(), target.and_then(|t| t.release)));
        self.logs = runs.logs(id)?;
        let app = self.logs.join(playthroughs::APP_LOG);
        self.run_log = app.is_file().then_some(app);
        match runs.save_now(config, id) {
            Ok(dir) => self.save_dir = Some(dir),
            Err(e) => self.problems.push(format!("the run's save: {e:#}")),
        }
        if let Some(seed) = run.seed_id() {
            match Seed::of(history, seed) {
                Ok(seed) => self.seed = Some(seed),
                Err(e) => self.problems.push(format!("the run's seed: {e:#}")),
            }
        }
        Ok(self)
    }
}

impl Seed {
    /// History entry `id`'s seed.
    fn of(history: &History, id: u32) -> Result<Self> {
        let entry = history.get(id)?;
        let extras = public(&entry.extras);
        Ok(Self {
            name: entry.label.name.clone(),
            share: zootr_seed::share::encode(entry.brief.seed, &entry.settings, &extras),
            settings: serde_json::to_value(&entry.settings)?,
            extras: serde_json::to_value(&extras)?,
            spoiler: serde_json::to_value(history.report(id)?)?,
        })
    }
}

/// `extras` to send on: its folders and files by name alone, and no address
/// for its Archipelago room, which anyone could join by.
fn public(extras: &Extras) -> Extras {
    let mut extras = extras.clone();
    let paths = (extras.overlays.iter_mut())
        .chain(&mut extras.music_folders)
        .chain(&mut extras.n64_rom);
    for path in paths {
        *path = path.file_name().unwrap_or_default().into();
    }
    if let Some(ap) = &mut extras.ap {
        ap.server.clear();
    }
    extras
}

/// `name` as a file or folder can be called: its letters and digits, the
/// rest dashes.
pub(crate) fn dashed(name: &str) -> String {
    (name.chars())
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// `name` [`dashed`] with none at its ends, `fallback` for none, at most
/// 40 long.
fn slug(name: &str, fallback: &str) -> String {
    let name = dashed(name);
    let name = name.trim_matches('-');
    let name = if name.is_empty() { fallback } else { name };
    name.chars().take(40).collect()
}

/// `zootr-report-<seed name or app>-<time>.zip`.
pub fn file_name(seed: Option<&str>) -> String {
    let name = slug(seed.unwrap_or_default(), "app");
    let time = jiff::ZonedDateTime::now().strftime("%Y-%m-%d-%H%M%S");
    format!("zootr-report-{name}-{time}.zip")
}

/// A new folder for a quick report about `name`, `reports/<time>-<name>`
/// beside the config.
pub fn quick_folder(name: Option<&str>) -> Result<PathBuf> {
    let name = slug(name.unwrap_or_default(), "app");
    let time = jiff::ZonedDateTime::now().strftime("%Y-%m-%d-%H%M%S");
    let folder = quick_reports()?.join(format!("{time}-{name}"));
    std::fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    Ok(folder)
}

/// Where quick reports go, beside the config.
pub fn quick_reports() -> Result<PathBuf> {
    Ok(zootr_game::platform::config_file()?.with_file_name("reports"))
}

/// `zootr-<run's name>-<what>-<time>.<ext>`: what a run's Share menu
/// saves, `what` being `mod`, `save` or `spoiler`.
pub fn export_file_name(run: &str, what: &str, ext: &str) -> String {
    let name = slug(run, "run");
    let time = jiff::ZonedDateTime::now().strftime("%Y-%m-%d-%H%M%S");
    format!("zootr-{name}-{what}-{time}.{ext}")
}

/// `text` with the home folder written `~`, its backslashes doubled as JSON
/// has them or not.
fn scrub(text: &str, home: Option<&Path>) -> String {
    match home.map(|h| h.display().to_string()) {
        Some(h) if !h.is_empty() => (text.replace(&h.replace('\\', r"\\"), "~")).replace(&h, "~"),
        _ => text.to_owned(),
    }
}

/// The last [`LOG_TAIL`] bytes of `path`, from the start of a line.
fn tail(path: &Path) -> Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let cut = len > LOG_TAIL;
    if cut {
        file.seek(SeekFrom::Start(len - LOG_TAIL))?;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    if cut && let Some(at) = bytes.iter().position(|&b| b == b'\n') {
        bytes.drain(..=at);
    }
    Ok(bytes)
}

/// The newest `<kind>-*.log` in `dir`: the names carry their time.
fn newest(dir: &Path, kind: &str) -> Option<PathBuf> {
    let prefix = format!("{kind}-");
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with(&prefix) && name.ends_with(".log")
        })
        .max()
}

/// The zip's `report.md`, naming what `problems` say couldn't be read.
fn summary(input: &Input, problems: &[String]) -> String {
    let mut lines = vec![
        "# zootr-nx bug report".to_owned(),
        String::new(),
        format!(
            "- App: {} ({})",
            input.version,
            if input.commit.is_empty() {
                "no commit"
            } else {
                &input.commit
            }
        ),
        format!(
            "- System: {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    ];
    if let Some(run) = &input.run {
        lines.push(format!("- Run: {run}"));
    }
    if let Some((name, release)) = &input.target {
        let game = release.map_or("any build", Release::name);
        lines.push(format!("- Target: {name}, game {game}"));
    }
    lines.push(format!("- Page: {}", input.page));
    if let Some(seed) = &input.seed {
        lines.push(format!("- Seed: {}", seed.name));
        lines.push(format!("- Share: {}", seed.share));
    } else if input.run.is_some() {
        lines.push("- Seed: none yet".to_owned());
    } else {
        lines.push("- Seed: none installed".to_owned());
    }
    for problem in problems {
        lines.push(format!("- Couldn't read {problem}"));
    }
    lines.extend(["".into(), "## What happened".into(), "".into()]);
    lines.push(input.note.clone());
    if !input.moment.is_empty() {
        lines.extend(["".into(), "## At that moment".into(), "".into()]);
        lines.extend(input.moment.iter().map(|line| format!("- {line}")));
    }
    scrub(&lines.join("\n"), input.home.as_deref())
}

/// Adds the file `path` to `zip` as `name`.
fn add_file(zip: &mut Builder, name: String, path: &Path) -> Result<()> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    zip.add(name, data);
    Ok(())
}

/// The files of `dir`'s `slot_NN` folders and its `option.sav`, each with
/// its name in the zip, under `save/`.
fn save_files(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    for slot in SLOTS {
        let folder = dir.join(slot);
        let files = match std::fs::read_dir(&folder) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            files => files.and_then(|f| f.collect::<std::io::Result<Vec<_>>>()),
        };
        let files = files.with_context(|| format!("reading {}", folder.display()))?;
        let mut files: Vec<_> = files.iter().map(|e| e.path()).collect();
        files.sort();
        for file in files.into_iter().filter(|f| f.is_file()) {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            found.push((format!("save/{slot}/{name}"), file));
        }
    }
    let option = dir.join(OPTIONS);
    if option.is_file() {
        found.push((format!("save/{OPTIONS}"), option));
    }
    Ok(found)
}

/// Writes `zip` to `out` whole: a failure leaves what `out` was.
fn finish(zip: &Builder, out: &Path) -> Result<()> {
    let mut bytes = Vec::new();
    zip.write(&mut bytes)?;
    zootr_game::durable::replace(out, bytes).with_context(|| format!("writing {}", out.display()))
}

/// Adds every file under `dir` to `zip`, named by its path from `dir`
/// below `root/`, folders in name order. Files named in `skip` stay out
/// wherever they are.
fn add_tree(zip: &mut Builder, dir: &Path, root: &str, skip: &[&str]) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let file = entry.file_name().to_string_lossy().into_owned();
        if skip.contains(&file.as_str()) {
            continue;
        }
        let name = format!("{root}/{file}");
        match entry.file_type()? {
            t if t.is_dir() => add_tree(zip, &entry.path(), &name, skip)?,
            t if t.is_file() => add_file(zip, name, &entry.path())?,
            _ => {}
        }
    }
    Ok(())
}

/// Writes the save folder `dir` as a zip at `out`: its slots and options,
/// under `save/`, never the account. A folder with none is an error, so an
/// empty zip is never handed over.
pub fn write_save(dir: &Path, out: &Path) -> Result<()> {
    let files = save_files(dir)?;
    anyhow::ensure!(!files.is_empty(), "{} holds no save yet", dir.display());
    let mut zip = Builder::new();
    for (name, file) in files {
        add_file(&mut zip, name, &file)?;
    }
    finish(&zip, out)
}

/// Writes every file of the folder `dir` as a zip at `out`, under `name/`,
/// leaving out the files named in `skip`.
pub fn write_folder(dir: &Path, name: &str, skip: &[&str], out: &Path) -> Result<()> {
    let mut zip = Builder::new();
    add_tree(&mut zip, dir, name, skip)?;
    finish(&zip, out)
}

/// Writes the report zip to `out`. A log or a save that won't read is told
/// in `report.md` and the rest still gets in.
pub fn write(input: &Input, out: &Path) -> Result<()> {
    let mut problems = input.problems.clone();
    let mut zip = Builder::new();
    let home = input.home.as_deref();
    let text = |zip: &mut Builder, name: &str, body: &str| {
        zip.add(name.to_owned(), scrub(body, home).into_bytes());
    };
    if let Some(seed) = &input.seed {
        let settings = serde_json::json!({ "settings": seed.settings, "extras": seed.extras });
        text(
            &mut zip,
            "settings.json",
            &serde_json::to_string_pretty(&settings)?,
        );
        text(
            &mut zip,
            "spoiler.json",
            &serde_json::to_string_pretty(&seed.spoiler)?,
        );
    }
    let app = input.app_log.clone().or_else(|| newest(&input.logs, "app"));
    let logs = [
        input.run_log.clone(),
        app,
        input.seed.as_ref().and(newest(&input.logs, "generate")),
        newest(&input.logs, "live"),
    ];
    for log in logs.into_iter().flatten() {
        let name = log.file_name().unwrap_or_default().to_string_lossy();
        match tail(&log) {
            Ok(body) => text(
                &mut zip,
                &format!("logs/{name}"),
                &String::from_utf8_lossy(&body),
            ),
            Err(e) => problems.push(format!("the log {name}: {e:#}")),
        }
    }
    if input.seed.is_some()
        && let Some(dir) = &input.save_dir
    {
        let files = save_files(dir).unwrap_or_else(|e| {
            problems.push(format!("the save: {e:#}"));
            Vec::new()
        });
        for (name, file) in files {
            if let Err(e) = add_file(&mut zip, name, &file) {
                problems.push(format!("the save: {e:#}"));
            }
        }
    }
    text(&mut zip, "report.md", &summary(input, &problems));
    finish(&zip, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed() -> Seed {
        Seed {
            name: "Test seed".into(),
            share: "ZR2-abc".into(),
            settings: serde_json::json!({"a": 1}),
            extras: serde_json::json!({}),
            spoiler: serde_json::json!({"spots": []}),
        }
    }

    fn put(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// A temp config with logs, a save folder and a seed.
    fn input(root: &Path) -> Input {
        put(&root.join("logs/app-2026-01-01-000000.log"), b"app line\n");
        put(&root.join("logs/generate-2026-01-01-000000.log"), b"old\n");
        put(&root.join("logs/generate-2026-02-01-000000.log"), b"new\n");
        put(&root.join("logs/live-2026-01-01-000000.log"), b"live\n");
        let save = root.join("save");
        put(&save.join("slot_00/progress.sav"), b"slot");
        put(&save.join("slot_05/progress.sav"), b"slot5");
        put(&save.join("slot_06/progress.sav"), b"not a slot");
        put(&save.join("option.sav"), b"options");
        put(&save.join("account.sav"), b"account");
        Input {
            version: "1.2.3".into(),
            commit: "abc123".into(),
            target: Some(("Main".into(), Some(Release::V111))),
            page: "Play".into(),
            note: "It broke".into(),
            home: Some(root.to_owned()),
            logs: root.join("logs"),
            save_dir: Some(save),
            seed: Some(seed()),
            ..Input::default()
        }
    }

    fn names(zip: &Path) -> Vec<String> {
        let files = zootr_game::zip::files(&std::fs::read(zip).unwrap()).unwrap();
        let mut names: Vec<_> = files.keys().cloned().collect();
        names.sort();
        names
    }

    fn read(zip: &Path, name: &str) -> String {
        let files = zootr_game::zip::files(&std::fs::read(zip).unwrap()).unwrap();
        String::from_utf8(files[name].clone()).unwrap()
    }

    #[test]
    fn a_save_zip_holds_the_slots_and_options_and_never_the_account() {
        let root = scratch::dir("zootr-report-save");
        let input = input(&root);
        let out = root.join("save.zip");
        write_save(input.save_dir.as_deref().unwrap(), &out).unwrap();
        assert_eq!(
            names(&out),
            [
                "save/option.sav",
                "save/slot_00/progress.sav",
                "save/slot_05/progress.sav"
            ]
        );
        assert_eq!(read(&out, "save/slot_05/progress.sav"), "slot5");
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let none = root.join("none.zip");
        let err = write_save(&empty, &none).unwrap_err();
        assert!(err.to_string().contains("no save yet"), "{err}");
        assert!(!none.exists(), "nothing written");
        assert!(write_save(&empty, &out).is_err());
        assert_eq!(read(&out, "save/slot_05/progress.sav"), "slot5", "kept");
    }

    /// A folder stands in for a log that won't read.
    #[test]
    fn a_log_that_wont_read_is_told_and_the_rest_gets_in() {
        let root = scratch::dir("zootr-report-bad-log");
        let input = input(&root);
        std::fs::create_dir_all(root.join("logs/live-2026-03-01-000000.log")).unwrap();
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        assert!(names(&out).contains(&"spoiler.json".to_owned()));
        let md = read(&out, "report.md");
        assert!(md.contains("- Couldn't read "), "{md}");
        assert!(md.contains("live-2026-03-01-000000.log"), "{md}");
    }

    #[test]
    fn a_home_with_backslashes_is_a_tilde_in_json_too() {
        let root = scratch::dir("zootr-report-windows-home");
        let mut input = input(&root);
        input.home = Some(r"C:\Users\fake".into());
        let path = r"C:\Users\fake\mods";
        input.seed.as_mut().unwrap().settings = serde_json::json!({ "at": path });
        input.note = path.into();
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        for name in ["settings.json", "report.md"] {
            let text = read(&out, name);
            assert!(text.contains('~') && !text.contains("fake"), "{text}");
        }
    }

    /// Its mods and music may sit outside the home folder, and anyone with
    /// the address can join the room.
    #[test]
    fn a_seeds_folders_and_its_rooms_address_stay_out() {
        let root = scratch::dir("zootr-report-private");
        let (.., mut history) = runs(&root);
        let ap = serde_json::json!({
            "world_version": "1", "settings": {}, "seed": 1, "slot": "Fake",
            "player": 1, "placements": {}, "server": "fake.example:1234",
        });
        let extras = Extras {
            overlays: vec!["/fake-drive/private/mod".into()],
            music_folders: vec!["/fake-drive/private/songs".into()],
            n64_rom: Some("/fake-drive/private/rom.z64".into()),
            ap: serde_json::from_value(ap).unwrap(),
            ..Default::default()
        };
        let report = zootr_seed::generate::fixture::report(5);
        let id = history
            .add(Default::default(), extras, Default::default(), report)
            .id;
        let seed = Seed::of(&history, id).unwrap();
        let text = seed.extras.to_string();
        assert!(
            !text.contains("private") && !text.contains("fake.example"),
            "{text}"
        );
        assert!(
            text.contains("\"mod\"") && text.contains("rom.z64"),
            "{text}"
        );
        let shared = zootr_seed::share::decode(&seed.share).unwrap();
        assert_eq!(shared.extras.ap.unwrap().server, "");
    }

    #[test]
    fn a_folder_zip_holds_every_file_below_its_name_but_the_install_stamp() {
        let root = scratch::dir("zootr-report-folder");
        put(&root.join("mod/romfs/a/b.bin"), b"b");
        put(&root.join("mod/exefs/main.npdm"), b"npdm");
        put(&root.join("mod/spoiler.txt"), b"spoiler");
        put(&root.join("mod/.zootr-seed"), b"build\n/fake/romfs\nZR2-x");
        let out = root.join("mod.zip");
        write_folder(
            &root.join("mod"),
            "mod",
            &[zootr_seed::generate::STAMP],
            &out,
        )
        .unwrap();
        assert_eq!(
            names(&out),
            [
                "mod/exefs/main.npdm",
                "mod/romfs/a/b.bin",
                "mod/spoiler.txt"
            ]
        );
        assert_eq!(read(&out, "mod/romfs/a/b.bin"), "b");
        assert!(write_folder(&root.join("gone"), "mod", &[], &root.join("x.zip")).is_err());
    }

    #[test]
    fn an_export_is_named_for_its_run_and_what_it_holds() {
        let name = export_file_name("My run: 2!", "mod", "zip");
        assert!(name.starts_with("zootr-My-run--2-mod-"), "{name}");
        assert!(name.ends_with(".zip"));
        assert!(export_file_name("", "save", "zip").starts_with("zootr-run-save-"));
    }

    #[test]
    fn writes_every_file_and_skips_the_account() {
        let root = scratch::dir("zootr-report-all");
        let input = input(&root);
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        assert_eq!(
            names(&out),
            [
                "logs/app-2026-01-01-000000.log",
                "logs/generate-2026-02-01-000000.log",
                "logs/live-2026-01-01-000000.log",
                "report.md",
                "save/option.sav",
                "save/slot_00/progress.sav",
                "save/slot_05/progress.sav",
                "settings.json",
                "spoiler.json",
            ]
        );
        let md = read(&out, "report.md");
        assert!(md.contains("1.2.3 (abc123)"));
        assert!(md.contains("Target: Main, game 1.1.1"));
        assert!(md.contains("Share: ZR2-abc"));
        assert!(md.contains("It broke"));
        assert!(!md.contains("At that moment"));
        assert!(read(&out, "settings.json").contains("\"a\": 1"));
    }

    #[test]
    fn a_quick_report_says_where_the_game_was() {
        let root = scratch::dir("zootr-report-moment");
        let mut input = input(&root);
        input.moment = vec!["Map: FakeMap".into(), "Age: child".into()];
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        let md = read(&out, "report.md");
        assert!(
            md.ends_with("It broke\n\n## At that moment\n\n- Map: FakeMap\n- Age: child"),
            "{md}"
        );
    }

    #[test]
    fn with_no_seed_only_the_report_and_logs() {
        let root = scratch::dir("zootr-report-none");
        let mut input = input(&root);
        input.seed = None;
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        assert_eq!(
            names(&out),
            [
                "logs/app-2026-01-01-000000.log",
                "logs/live-2026-01-01-000000.log",
                "report.md"
            ]
        );
    }

    #[test]
    fn a_long_log_keeps_its_last_five_megabytes() {
        let root = scratch::dir("zootr-report-long");
        let mut input = input(&root);
        let line = "x".repeat(99) + "\n";
        let big = line.repeat(60_000) + "the last line\n";
        put(&root.join("logs/app-2026-03-01-000000.log"), big.as_bytes());
        input.app_log = Some(root.join("logs/app-2026-03-01-000000.log"));
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        let log = read(&out, "logs/app-2026-03-01-000000.log");
        assert!(log.len() as u64 <= LOG_TAIL);
        assert!(log.len() as u64 > LOG_TAIL - 200);
        assert!(log.ends_with("the last line\n"));
        assert!(log.starts_with(&line));
    }

    #[test]
    fn home_reads_as_a_tilde() {
        let root = scratch::dir("zootr-report-home");
        let mut input = input(&root);
        let home = root.display().to_string();
        put(
            &root.join("logs/app-2026-03-01-000000.log"),
            format!("opened {home}/dump\n").as_bytes(),
        );
        input.note = format!("see {home}/x");
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        let log = read(&out, "logs/app-2026-03-01-000000.log");
        assert_eq!(log, "opened ~/dump\n");
        let md = read(&out, "report.md");
        assert!(md.contains("see ~/x"));
        assert!(!md.contains(&home));
    }

    /// A temp root with `FakeTarget` on 1.1.1, its runs and its history.
    fn runs(root: &Path) -> (Config, Runs, History) {
        let config = Config {
            targets: vec![crate::config::Target {
                release: Some(Release::V111),
                ..crate::config::tests::target("FakeTarget", None)
            }],
            ..Default::default()
        };
        let runs = Runs::empty(&root.join("playthroughs"));
        let history = History::load_from(root.join("history")).unwrap();
        (config, runs, history)
    }

    fn new_run(config: &Config, runs: &mut Runs, name: &str) -> String {
        let kind = crate::playthroughs::Kind::Standard;
        (runs.create(config, "FakeTarget", name, "", kind))
            .unwrap()
            .id
            .clone()
    }

    #[test]
    fn a_runs_report_packs_its_seed_logs_and_save() {
        let root = scratch::dir("zootr-report-run");
        let (config, mut runs, mut history) = runs(&root);
        let id = new_run(&config, &mut runs, "Fake run");
        let report = zootr_seed::generate::fixture::report(5);
        let seed = (history.add(
            Default::default(),
            Default::default(),
            Default::default(),
            report,
        ))
        .id;
        runs.get_mut(&id).unwrap().seed = Some(seed.to_string());
        let logs = runs.logs(&id).unwrap();
        put(&logs.join(playthroughs::APP_LOG), b"run line\n");
        put(&logs.join("generate-2026-01-01-000000.log"), b"built\n");
        let session = root.join("logs/app-2026-01-01-000000.log");
        put(&session, b"a panic on no run's thread\n");
        put(
            &root.join("logs/generate-2026-02-01-000000.log"),
            b"other\n",
        );
        let save = runs.save_dir(runs.get(&id).unwrap());
        put(&save.join("slot_00/progress.sav"), b"slot");
        let base = Input {
            logs: root.join("logs"),
            app_log: Some(session),
            ..Input::default()
        };
        let input = base.with_run(&config, &runs, &history, &id).unwrap();
        let out = root.join("out.zip");
        write(&input, &out).unwrap();
        assert_eq!(
            names(&out),
            [
                "logs/app-2026-01-01-000000.log",
                "logs/app.log",
                "logs/generate-2026-01-01-000000.log",
                "report.md",
                "save/slot_00/progress.sav",
                "settings.json",
                "spoiler.json",
            ]
        );
        assert_eq!(read(&out, "logs/app.log"), "run line\n");
        assert_eq!(
            read(&out, "logs/app-2026-01-01-000000.log"),
            "a panic on no run's thread\n",
            "the session's log comes too (#1769)"
        );
        let md = read(&out, "report.md");
        assert!(md.contains("- Run: Fake run"), "{md}");
        assert!(md.contains("Target: FakeTarget, game 1.1.1"), "{md}");
        let spoiler: Value = serde_json::from_str(&read(&out, "spoiler.json")).unwrap();
        assert_eq!(
            spoiler,
            serde_json::to_value(history.report(seed).unwrap()).unwrap()
        );
    }

    #[test]
    fn a_run_with_no_seed_yet_reports_no_seed() {
        let root = scratch::dir("zootr-report-run-new");
        let (config, mut runs, history) = runs(&root);
        let id = new_run(&config, &mut runs, "");
        let input = Input::default()
            .with_run(&config, &runs, &history, &id)
            .unwrap();
        assert!(input.seed.is_none() && input.run_log.is_none());
        let md = summary(&input, &[]);
        assert!(
            md.contains("- Run: Playthrough 1") && md.contains("- Seed: none yet"),
            "{md}"
        );
        assert!(
            Input::default()
                .with_run(&config, &runs, &history, "0")
                .is_err()
        );
    }

    #[test]
    fn the_file_name_holds_the_seed_or_app() {
        assert!(file_name(None).starts_with("zootr-report-app-"));
        assert!(file_name(Some("My seed!")).starts_with("zootr-report-My-seed-"));
        assert!(file_name(Some("x")).ends_with(".zip"));
    }
}
