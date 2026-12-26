//! What this build is, which release feed it updates from (a nightly build
//! reads the rolling `nightly` release, any other the latest release), and
//! the restart after an install.

use serde::Serialize;
use specta::Type;

/// What the sidebar says this build is.
#[derive(Serialize, Type)]
pub struct BuildInfo {
    version: String,
    /// The short commit it was built from, `*` when dirty. Empty without git.
    commit: String,
    /// A tagged build from the release workflow. Any other is a source build.
    release: bool,
    /// A nightly build, which updates only to newer nightlies.
    nightly: bool,
}

#[tauri::command]
#[specta::specta]
pub fn build_info(app: tauri::AppHandle) -> BuildInfo {
    BuildInfo {
        version: app.package_info().version.to_string(),
        commit: env!("ZNX_COMMIT").into(),
        release: option_env!("ZNX_RELEASE").is_some(),
        nightly: nightly(app.package_info().version.pre.as_str()),
    }
}

/// Restarts the app. Tauri's own restart opens the new copy before the old
/// one is gone, and the macOS Dock gives two running copies an icon each: the
/// new one lands beside the pinned icon. So there, it opens after the exit.
#[tauri::command]
#[specta::specta]
pub fn restart(app: tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    match reopen::on_exit(&app) {
        Ok(()) => return app.exit(0),
        Err(e) => log::warn!("Restarting the usual way: {e}"),
    }
    app.request_restart();
}

#[cfg(target_os = "macos")]
mod reopen {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};

    use tauri::Manager;

    /// Opens this app again once this process is gone.
    pub fn on_exit(app: &tauri::AppHandle) -> io::Result<()> {
        let binary = tauri::process::current_binary(&app.env())?;
        let bundle = bundle(&binary)
            .ok_or_else(|| io::Error::other(format!("{} isn't in an app", binary.display())))?;
        let mut open = Command::new("/usr/bin/open");
        open.arg(bundle);
        after(std::process::id(), &open).map(drop)
    }

    /// The `.app` that `binary` is the program of.
    pub(super) fn bundle(binary: &Path) -> Option<&Path> {
        let macos = binary
            .parent()
            .filter(|dir| dir.ends_with("Contents/MacOS"))?;
        macos.ancestors().nth(2)
    }

    /// Runs `then` once the process `pid` is gone, again for a few seconds
    /// while it fails: macOS lists an app for a moment after its process
    /// ends, and `open` fails until it doesn't (error -600). It waits in a
    /// process group of its own, since launchd ends what is left of an app's
    /// group along with the app.
    pub(super) fn after(pid: u32, then: &Command) -> io::Result<Child> {
        const WAIT: &str = r#"
            while kill -0 "$0" 2>/dev/null; do sleep 0.1; done
            for _ in $(seq 50); do "$@" && exit; sleep 0.1; done
            exit 1"#;
        Command::new("/bin/sh")
            .args(["-c", WAIT, &pid.to_string()])
            .arg(then.get_program())
            .args(then.get_args())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
    }
}

/// Whether a version's prerelease (`nightly.20261130.800`) marks a nightly
/// build, which nightly.yml makes every night from main.
fn nightly(pre: &str) -> bool {
    pre.split('.').next() == Some("nightly")
}

/// The part of the updater's feed URL that names the latest release, and
/// what a nightly build reads in its place: the rolling `nightly` release.
const LATEST_FEED: &str = "/releases/latest/download/";
const NIGHTLY_FEED: &str = "/releases/download/nightly/";

/// Points the updater's feed at the nightly release, so a nightly build
/// never updates to a stable release.
fn nightly_feed(updater: &mut serde_json::Value) {
    let urls: Vec<String> = updater["endpoints"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .map(|url| url.replace(LATEST_FEED, NIGHTLY_FEED))
        .collect();
    updater["endpoints"] = serde_json::json!(urls);
}

/// The app's context. A nightly build reads the nightly release's feed,
/// chosen by its compiled-in version. A debug build takes the updater's
/// feed and key from `ZOOTR_UPDATER_ENDPOINT` and `ZOOTR_UPDATER_PUBKEY`
/// when set, to try an install against a local `latest.json`. A release
/// build never reads them, so nothing outside the app can point a player
/// at another feed.
pub fn context() -> tauri::Context<tauri::Wry> {
    let mut context = tauri::generate_context!();
    let nightly = nightly(context.package_info().version.pre.as_str());
    if let Some(updater) = context.config_mut().plugins.0.get_mut("updater") {
        if nightly {
            nightly_feed(updater);
        }
        #[cfg(debug_assertions)]
        if let Ok(url) = std::env::var("ZOOTR_UPDATER_ENDPOINT") {
            updater["endpoints"] = serde_json::json!([url]);
        }
        #[cfg(debug_assertions)]
        if let Ok(key) = std::env::var("ZOOTR_UPDATER_PUBKEY") {
            updater["pubkey"] = key.into();
        }
    }
    context
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_nightly_prerelease_is_a_nightly() {
        assert!(nightly("nightly.20261130.800"));
        assert!(!nightly(""));
        assert!(!nightly("beta.1"));
        assert!(!nightly("nightlyish.1"));
    }

    #[test]
    fn a_nightly_reads_the_nightly_release_feed() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let mut updater = config["plugins"]["updater"].clone();
        nightly_feed(&mut updater);
        assert_eq!(
            updater["endpoints"],
            serde_json::json!([
                "https://github.com/TurtIeSocks/zootr-nx/releases/download/nightly/latest.json"
            ])
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_a_bundled_program_has_an_app_to_reopen() {
        use std::path::Path;
        let bundled = Path::new("/Applications/zootr-nx.app/Contents/MacOS/zootr-app");
        assert_eq!(
            reopen::bundle(bundled),
            Some(Path::new("/Applications/zootr-nx.app"))
        );
        assert_eq!(reopen::bundle(Path::new("target/debug/zootr-app")), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_app_opens_only_once_the_old_one_is_gone() {
        use std::process::Command;
        let opened = scratch::dir("restart-opened");
        let mut old = Command::new("sleep").arg("60").spawn().unwrap();
        let mut touch = Command::new("touch");
        touch.arg(&*opened);
        let mut waiting = reopen::after(old.id(), &touch).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let early = opened.exists();
        old.kill().unwrap();
        old.wait().unwrap();
        assert!(waiting.wait().unwrap().success());
        assert!(!early, "opened while the old one still ran");
        assert!(opened.exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_open_that_fails_is_tried_again() {
        use std::process::Command;
        let tried = scratch::dir("restart-tried");
        let mut gone = Command::new("true").spawn().unwrap();
        gone.wait().unwrap();
        // Fails once, then works.
        let mut open = Command::new("sh");
        open.args(["-c", r#"test -d "$0" || { mkdir "$0"; exit 1; }"#])
            .arg(&*tried);
        let status = reopen::after(gone.id(), &open).unwrap().wait().unwrap();
        assert!(status.success());
        assert!(tried.exists());
    }
}
