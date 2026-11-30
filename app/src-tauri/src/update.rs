//! What this build is, and which release feed it updates from: a nightly
//! build reads the rolling `nightly` release, any other the latest release.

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
}
