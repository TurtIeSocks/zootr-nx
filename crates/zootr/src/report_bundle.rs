//! The bug report zip: what the maintainer needs to replay a problem, and
//! never a game file. Built from plain data, so tests feed it temp folders.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::config::{Config, home};
use crate::game::Release;
use crate::history::History;
use crate::logging;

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
    /// The picked target's name and game build. Never its paths.
    pub target: Option<(String, Option<Release>)>,
    /// The page the player was on.
    pub page: String,
    pub note: String,
    /// Replaced by `~` in every text the zip holds.
    pub home: Option<PathBuf>,
    pub logs: PathBuf,
    /// The running session's app log.
    pub app_log: Option<PathBuf>,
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
        if history.installed().id.is_none() {
            return Ok(None);
        }
        let entry = history.installed_entry()?;
        Ok(Some(Seed {
            name: entry.label.name.clone(),
            share: crate::share::encode(entry.brief.seed, &entry.settings, &entry.extras),
            settings: serde_json::to_value(&entry.settings)?,
            extras: serde_json::to_value(&entry.extras)?,
            spoiler: serde_json::to_value(history.installed_report()?)?,
        }))
    }
}

/// `zootr-report-<seed name or app>-<time>.zip`.
pub fn file_name(seed: Option<&str>) -> String {
    let name: String = seed
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-');
    let name = if name.is_empty() { "app" } else { name };
    let name: String = name.chars().take(40).collect();
    let time = jiff::Zoned::now().strftime("%Y-%m-%d-%H%M%S");
    format!("zootr-report-{name}-{time}.zip")
}

/// `text` with the home folder written `~`.
fn scrub(text: &str, home: Option<&Path>) -> String {
    match home.map(|h| h.display().to_string()) {
        Some(h) if !h.is_empty() => text.replace(&h, "~"),
        _ => text.to_owned(),
    }
}

/// The last [`LOG_TAIL`] bytes of `path`, from the start of a line.
fn tail(path: &Path) -> Result<Vec<u8>> {
    let mut file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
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

/// The zip's `report.md`.
fn summary(input: &Input) -> String {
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
    if let Some((name, release)) = &input.target {
        let game = release.map_or("any build", Release::name);
        lines.push(format!("- Target: {name}, game {game}"));
    }
    lines.push(format!("- Page: {}", input.page));
    if let Some(seed) = &input.seed {
        lines.push(format!("- Seed: {}", seed.name));
        lines.push(format!("- Share: {}", seed.share));
    } else {
        lines.push("- Seed: none installed".to_owned());
    }
    for problem in &input.problems {
        lines.push(format!("- Couldn't read {problem}"));
    }
    lines.extend(["".into(), "## What happened".into(), "".into()]);
    lines.push(input.note.clone());
    scrub(&lines.join("\n"), input.home.as_deref())
}

/// Adds `path`'s `slot_NN` folders and `option.sav` under `save/`.
fn add_save(zip: &mut ZipWriter<File>, dir: &Path) -> Result<()> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut add = |name: String, path: &Path| -> Result<()> {
        zip.start_file(name, options)?;
        zip.write_all(&std::fs::read(path)?)?;
        Ok(())
    };
    for slot in SLOTS {
        let Ok(files) = std::fs::read_dir(dir.join(slot)) else {
            continue;
        };
        let mut files: Vec<_> = files.filter_map(|e| Some(e.ok()?.path())).collect();
        files.sort();
        for file in files.iter().filter(|f| f.is_file()) {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            add(format!("save/{slot}/{name}"), file)?;
        }
    }
    let option = dir.join(OPTIONS);
    if option.is_file() {
        add(format!("save/{OPTIONS}"), &option)?;
    }
    Ok(())
}

/// Writes the report zip to `out`.
pub fn write(input: &Input, out: &Path) -> Result<()> {
    let file = File::create(out).with_context(|| format!("writing {}", out.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let home = input.home.as_deref();
    let text = |zip: &mut ZipWriter<File>, name: &str, body: &str| -> Result<()> {
        zip.start_file(name, options)?;
        zip.write_all(scrub(body, home).as_bytes())?;
        Ok(())
    };
    text(&mut zip, "report.md", &summary(input))?;
    if let Some(seed) = &input.seed {
        let settings = serde_json::json!({ "settings": seed.settings, "extras": seed.extras });
        text(
            &mut zip,
            "settings.json",
            &serde_json::to_string_pretty(&settings)?,
        )?;
        text(
            &mut zip,
            "spoiler.json",
            &serde_json::to_string_pretty(&seed.spoiler)?,
        )?;
    }
    let app = input.app_log.clone().or_else(|| newest(&input.logs, "app"));
    let logs = [
        app,
        input.seed.as_ref().and(newest(&input.logs, "generate")),
        newest(&input.logs, "live"),
    ];
    for log in logs.into_iter().flatten() {
        let name = log.file_name().unwrap_or_default().to_string_lossy();
        let body = String::from_utf8_lossy(&tail(&log)?).into_owned();
        text(&mut zip, &format!("logs/{name}"), &body)?;
    }
    if input.seed.is_some()
        && let Some(dir) = &input.save_dir
    {
        add_save(&mut zip, dir)?;
    }
    zip.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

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
        let mut z = zip::ZipArchive::new(File::open(zip).unwrap()).unwrap();
        let mut names: Vec<_> = (0..z.len())
            .map(|i| z.by_index(i).unwrap().name().unwrap().into_owned())
            .collect();
        names.sort();
        names
    }

    fn read(zip: &Path, name: &str) -> String {
        let mut z = zip::ZipArchive::new(File::open(zip).unwrap()).unwrap();
        let mut text = String::new();
        z.by_name(name).unwrap().read_to_string(&mut text).unwrap();
        text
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
        assert!(read(&out, "settings.json").contains("\"a\": 1"));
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

    #[test]
    fn the_file_name_holds_the_seed_or_app() {
        assert!(file_name(None).starts_with("zootr-report-app-"));
        assert!(file_name(Some("My seed!")).starts_with("zootr-report-My-seed-"));
        assert!(file_name(Some("x")).ends_with(".zip"));
    }
}
