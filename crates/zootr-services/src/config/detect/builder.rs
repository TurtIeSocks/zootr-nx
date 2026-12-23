//! A game played through its builder: the version folder its program is
//! in, and the player's profile it plays. The program builds the game into
//! `builds/` as it needs and starts it from there, so a target runs the
//! program and never a game folder inside `builds/`, whose name changes
//! with each build.

use std::path::{Path, PathBuf};

use super::game_app;
use crate::config::PROFILE;
use crate::config::mods_root::SUBFOLDER;
use crate::config::rebuild::MANIFEST;

/// The folder a version folder builds its game folders in.
const BUILDS: &str = "builds";
/// A launcher's description of one version folder.
const VERSION: &str = "version.json";
/// A standalone version folder's own profile.
const OWN_PROFILE: &str = "profile";

/// What a picked folder says about a game played through its builder.
#[derive(Debug, PartialEq)]
pub(super) struct Builder {
    /// The builder's program, when its version folder was found.
    pub program: Option<PathBuf>,
    /// The profile to play, when one was found.
    pub profile: Option<PathBuf>,
}

impl Builder {
    /// The builder and profile `folder` belongs to: a game folder in
    /// `builds/` stands for its version folder, a profile for itself, a
    /// version folder for its program, and a launcher's data folder for
    /// both. None for any other folder.
    pub fn of(folder: &Path) -> Option<Self> {
        if folder.join(MANIFEST).is_file() {
            return Self::of(built_in(folder)?);
        }
        if folder.join(PROFILE).is_file() {
            return Some(Self::playing(folder));
        }
        if let Some(data) = launcher_data(folder) {
            let program = game_app(folder);
            let profile = profile_for(data, Some(folder));
            return Some(Self { program, profile });
        }
        if folder.join(BUILDS).is_dir() || is_profile(&folder.join(OWN_PROFILE)) {
            let program = game_app(folder);
            let profile = Some(folder.join(OWN_PROFILE));
            return Some(Self { program, profile });
        }
        if folder.join("versions").is_dir() && folder.join("profiles").is_dir() {
            let profile = profile_for(folder, None);
            let program = (profile.as_deref()).and_then(|p| version_of(folder, p));
            let program = program.and_then(|v| game_app(&v));
            return Some(Self { program, profile });
        }
        None
    }

    /// A profile, and its builder when its place shows it: a standalone
    /// version folder's own, or a launcher's.
    fn playing(profile: &Path) -> Self {
        let parent = profile.parent();
        let version = match parent.filter(|p| named(p, "profiles")) {
            Some(profiles) => profiles.parent().and_then(|d| version_of(d, profile)),
            None if named(profile, OWN_PROFILE) => parent.map(Path::to_owned),
            None => None,
        };
        let program = version.and_then(|v| game_app(&v));
        let profile = Some(profile.to_owned());
        Self { program, profile }
    }

    /// The profile's mod folder: the one already holding the randomizer's
    /// patch, whatever its name, else a new one.
    pub fn mod_dir(&self) -> Option<PathBuf> {
        let mods = self.profile.as_ref()?.join("mods");
        let ours = |m: &Path| zootr_patch::patch::exefs(m).is_file();
        Some(folders(&mods, ours).next().unwrap_or(mods.join(SUBFOLDER)))
    }

    /// The arguments that play the profile.
    pub fn args(&self) -> Vec<String> {
        let Some(profile) = &self.profile else {
            return vec![];
        };
        let profile = profile.to_string_lossy().into_owned();
        ["play", "--profile", &profile].map(String::from).to_vec()
    }
}

/// The version folder of a game folder inside its `builds/`.
pub(in crate::config) fn built_in(game: &Path) -> Option<&Path> {
    let builds = game.parent().filter(|p| named(p, BUILDS))?;
    game.join(MANIFEST).is_file().then_some(())?;
    builds.parent()
}

/// The data folder of a launcher's version folder: `versions/<id>/`, with
/// `profiles/` beside `versions/`.
fn launcher_data(version: &Path) -> Option<&Path> {
    version.join(VERSION).is_file().then_some(())?;
    let versions = version.parent().filter(|p| named(p, "versions"))?;
    let data = versions.parent()?;
    data.join("profiles").is_dir().then_some(data)
}

/// The profile to play from a launcher's data folder: of those playing
/// `version` (every one, without it), `default`, else the only one.
fn profile_for(data: &Path, version: Option<&Path>) -> Option<PathBuf> {
    let plays = |p: &PathBuf| version.is_none_or(|v| version_of(data, p).as_deref() == Some(v));
    let found: Vec<PathBuf> = (folders(&data.join("profiles"), is_profile))
        .filter(plays)
        .collect();
    let default = found.iter().find(|p| named(p, "default"));
    match (default, found.as_slice()) {
        (Some(p), _) | (None, [p]) => Some(p.clone()),
        _ => None,
    }
}

/// The version folder a launcher's profile plays: the one its `version`
/// names by id, else by release, else the only one.
fn version_of(data: &Path, profile: &Path) -> Option<PathBuf> {
    let version = |dir: &Path| read(&dir.join(VERSION));
    let found: Vec<PathBuf> = folders(&data.join("versions"), |v| version(v).is_some()).collect();
    let wanted = read(&profile.join(PROFILE)).and_then(|p| p["version"].as_str().map(String::from));
    let by = |key: &str| {
        let wanted = wanted.as_deref()?;
        (found.iter()).find(|v| version(v).is_some_and(|j| j[key] == wanted))
    };
    match (by("id").or_else(|| by("version")), found.as_slice()) {
        (Some(v), _) | (None, [v]) => Some(v.clone()),
        _ => None,
    }
}

/// The folders in `dir` that pass `keep`, by name.
fn folders(dir: &Path, keep: impl Fn(&Path) -> bool) -> impl Iterator<Item = PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir() && keep(p))
        .collect();
    found.sort();
    found.into_iter()
}

fn is_profile(dir: &Path) -> bool {
    dir.join(PROFILE).is_file()
}

fn read(file: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// Whether `dir` is named `name`, ignoring case.
fn named(dir: &Path, name: &str) -> bool {
    (dir.file_name()).is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{file, program};
    use super::*;
    use crate::config::tests::scratch;

    /// A launcher's data folder in `dir`: version folders `(id, release)`,
    /// each with its program, and profiles `(id, version)`.
    fn launcher(dir: &Path, versions: &[(&str, &str)], profiles: &[(&str, &str)]) -> PathBuf {
        let data = dir.join("data");
        for (id, release) in versions {
            let v = data.join("versions").join(id);
            let json = format!(r#"{{"id":"{id}","version":"{release}"}}"#);
            file(&v.join(VERSION), false);
            std::fs::write(v.join(VERSION), json).unwrap();
            file(&v.join(program("Fake")), true);
        }
        for (id, version) in profiles {
            let p = data.join("profiles").join(id).join(PROFILE);
            file(&p, false);
            std::fs::write(p, format!(r#"{{"version":"{version}"}}"#)).unwrap();
        }
        data
    }

    fn found(program: Option<PathBuf>, profile: Option<PathBuf>) -> Option<Builder> {
        Some(Builder { program, profile })
    }

    #[test]
    fn a_launchers_folders_each_find_the_program_and_the_profile() {
        let dir = scratch("builder-launcher");
        let data = launcher(&dir, &[("aa", "v1"), ("bb", "v2")], &[("default", "v2")]);
        let version = data.join("versions/bb");
        let profile = data.join("profiles/default");
        let both = found(Some(version.join(program("Fake"))), Some(profile.clone()));
        assert_eq!(Builder::of(&data), both, "the data folder");
        assert_eq!(Builder::of(&version), both, "the version folder");
        assert_eq!(Builder::of(&profile), both, "the profile");
        let game = version.join("builds/0123abcd");
        file(&game.join(MANIFEST), false);
        assert_eq!(Builder::of(&game), both, "a game folder it built");
        let other = data.join("versions/aa");
        let none = found(Some(other.join(program("Fake"))), None);
        assert_eq!(Builder::of(&other), none, "no profile plays it");
    }

    #[test]
    fn a_profile_names_its_version_by_id_or_release() {
        let dir = scratch("builder-version");
        let data = launcher(
            &dir,
            &[("aa", "v1"), ("bb", "v1")],
            &[("p-1", "bb"), ("p-2", "v1")],
        );
        let of = |p: &str| version_of(&data, &data.join("profiles").join(p));
        assert_eq!(of("p-1"), Some(data.join("versions/bb")));
        assert_eq!(
            of("p-2"),
            Some(data.join("versions/aa")),
            "the first by release"
        );
        assert_eq!(profile_for(&data, None), None, "two profiles, no default");
    }

    #[test]
    fn a_standalone_copy_plays_its_own_profile() {
        let dir = scratch("builder-standalone");
        let version = dir.join("Fake");
        std::fs::create_dir_all(version.join(BUILDS)).unwrap();
        file(&version.join(program("Fake")), true);
        let profile = version.join(OWN_PROFILE);
        let both = found(Some(version.join(program("Fake"))), Some(profile.clone()));
        assert_eq!(Builder::of(&version), both, "before its first play");
        file(&profile.join(PROFILE), false);
        assert_eq!(Builder::of(&profile), both);
        let args = Builder::of(&version).unwrap().args();
        assert_eq!(args, ["play", "--profile", &*profile.to_string_lossy()]);
    }

    #[test]
    fn a_profile_keeps_the_mod_folder_it_already_has() {
        let dir = scratch("builder-mods");
        let profile = dir.join("p");
        file(&profile.join(PROFILE), false);
        let builder = Builder::of(&profile).unwrap();
        assert_eq!(builder.mod_dir(), Some(profile.join("mods/zootr")));
        let renamed = profile.join("mods/Fake Rando");
        file(&zootr_patch::patch::exefs(&renamed), false);
        assert_eq!(builder.mod_dir(), Some(renamed));
    }

    #[test]
    fn a_game_folder_elsewhere_is_no_builders() {
        let dir = scratch("builder-none");
        file(&dir.join("FakeGame").join(MANIFEST), false);
        assert_eq!(Builder::of(&dir.join("FakeGame")), None);
        assert_eq!(Builder::of(&dir), None);
    }
}
