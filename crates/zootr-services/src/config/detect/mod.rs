//! A target filled in from the shape of a folder the player picks: a game
//! played through its builder, a game that builds the patch in, a mod
//! loader's data folder, or an app.

mod builder;

pub(super) use builder::built_in;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::mods_root::SUBFOLDER;
use super::rebuild::MANIFEST;
use super::{Target, socket_env};

/// What a picked folder was recognized as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// A game folder with the build's patch list at its top.
    BuildsPatchIn,
    /// A mod loader's data folder: `load/` beside `nand/`.
    ModLoader,
    /// A macOS app bundle.
    App,
    /// A game played through its builder: its version folder, a profile, or a launcher's data folder.
    Builder,
}

/// A target filled in from a folder. Fields it couldn't tell stay empty,
/// for the player to fill in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Detected {
    /// None when nothing about the folder was recognized.
    pub shape: Option<Shape>,
    pub target: Target,
}

impl Target {
    /// A target filled in from the shape of `folder`, named after it.
    pub fn from_folder(folder: &Path) -> Detected {
        let bundle = folder.is_dir() && folder.extension().is_some_and(|e| e == "app");
        let name = match bundle {
            true => folder.file_stem(),
            false => folder.file_name(),
        };
        let name = name
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut target = Target {
            name,
            app: PathBuf::new(),
            mod_dir: PathBuf::new(),
            settings_file: None,
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
            harness: false,
        };
        let shape = if let Some(builder) = builder::Builder::of(folder) {
            target.app = builder.program.clone().unwrap_or_default();
            target.mod_dir = builder.mod_dir().unwrap_or_default();
            target.args = builder.args();
            if let Some(stem) = target.app.file_stem() {
                target.name = stem.to_string_lossy().into_owned();
            }
            target.socket();
            Some(Shape::Builder)
        } else if folder.join(MANIFEST).is_file() {
            target.app = game_app(folder).unwrap_or_default();
            target.mod_dir = folder.join("mods").join(SUBFOLDER);
            target.socket();
            Some(Shape::BuildsPatchIn)
        } else if folder.join("load").is_dir() && folder.join("nand").is_dir() {
            let title = title();
            target.mod_dir = folder.join("load").join(&title).join(SUBFOLDER);
            target.save_dir = only_save(&folder.join("nand/user/save"), &title);
            Some(Shape::ModLoader)
        } else if bundle {
            target.app = folder.to_owned();
            Some(Shape::App)
        } else {
            None
        };
        Detected { shape, target }
    }

    /// The control socket of a game that builds the patch in, named after
    /// the target.
    fn socket(&mut self) {
        self.bridge = socket_env::bridge_for(&self.name);
        if self.bridge.is_some() {
            self.env = socket_env::LINES.map(String::from).to_vec();
        }
    }
}

/// The game's title id, as its folders are named.
fn title() -> String {
    format!("{:016X}", zootr_game::game::TITLE)
}

/// The top-level program of a game folder: the one named like the folder,
/// ignoring case, else the only one.
fn game_app(folder: &Path) -> Option<PathBuf> {
    let programs: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| is_program(p))
        .collect();
    let name = folder.file_name()?.to_string_lossy().to_lowercase();
    let named = (programs.iter()).find(|p| {
        p.file_stem()
            .is_some_and(|s| s.to_string_lossy().to_lowercase() == name)
    });
    match (named, programs.as_slice()) {
        (Some(p), _) => Some(p.clone()),
        (None, [only]) => Some(only.clone()),
        _ => None,
    }
}

/// Whether `path` is a file that can be run.
pub(super) fn is_program(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    }
}

/// The game's save folder under `saves`, when exactly one exists. Each user
/// keeps one, a few folders down.
fn only_save(saves: &Path, title: &str) -> Option<PathBuf> {
    let mut found = vec![];
    find_named(saves, title, 3, &mut found);
    match found.as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}

/// Every folder named `name`, ignoring case, in `dir` and up to `depth`
/// folders below it.
fn find_named(dir: &Path, name: &str, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(|e| e.ok().map(|e| e.path())) {
        if !path.is_dir() {
            continue;
        }
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
        {
            found.push(path);
        } else if depth > 0 {
            find_named(&path, name, depth - 1, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::scratch;

    /// An empty file at `path`, its folders made, runnable when `program`.
    pub(super) fn file(path: &Path, program: bool) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
        #[cfg(unix)]
        if program {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        #[cfg(not(unix))]
        let _ = program;
    }

    /// A program's file name on this system.
    pub(super) fn program(name: &str) -> String {
        if cfg!(unix) {
            name.to_owned()
        } else {
            format!("{name}.exe")
        }
    }

    #[test]
    fn a_game_that_builds_the_patch_in_fills_app_mods_and_socket() {
        let dir = scratch("detect-builds");
        let game = dir.join("FakeGame");
        file(&game.join(MANIFEST), false);
        file(&game.join(program("other")), true);
        file(&game.join(program("fakegame")), true);
        let found = Target::from_folder(&game);
        assert_eq!(found.shape, Some(Shape::BuildsPatchIn));
        let t = found.target;
        assert_eq!(t.name, "FakeGame");
        assert_eq!(t.app, game.join(program("fakegame")));
        assert_eq!(t.mod_dir, game.join("mods/zootr"));
        assert_eq!(t.manifest().unwrap(), game.join(MANIFEST));
        assert_eq!(t.env, socket_env::LINES);
        assert!(t.launch_env(None).is_ok(), "the socket lines have a bridge");
        assert_eq!(t.rebuild, None, "a rebuild is never guessed");
    }

    #[test]
    fn a_game_folder_its_builder_made_plays_through_the_builder() {
        let dir = scratch("detect-builder");
        let version = dir.join("FakeVersion");
        file(&version.join(program("Fake")), true);
        let game = version.join("builds/0123abcd");
        file(&game.join(MANIFEST), false);
        file(&game.join(program("fake-game")), true);
        let found = Target::from_folder(&game);
        assert_eq!(found.shape, Some(Shape::Builder));
        let t = found.target;
        assert_eq!(t.name, "Fake");
        assert_eq!(t.app, version.join(program("Fake")));
        assert_eq!(t.mod_dir, version.join("profile/mods/zootr"));
        assert_eq!(t.args[..2], ["play", "--profile"]);
        assert_eq!(t.env, socket_env::LINES);
    }

    #[test]
    fn a_game_folder_takes_its_only_program_or_none() {
        let dir = scratch("detect-only");
        let game = dir.join("FakeGame");
        file(&game.join(MANIFEST), false);
        file(&game.join(program("run")), true);
        assert_eq!(
            Target::from_folder(&game).target.app,
            game.join(program("run"))
        );
        file(&game.join(program("tool")), true);
        assert_eq!(Target::from_folder(&game).target.app, PathBuf::new());
    }

    #[test]
    fn a_mod_loaders_data_folder_fills_the_mods_and_its_one_save() {
        let dir = scratch("detect-loader");
        let data = dir.join("data");
        std::fs::create_dir_all(data.join("load")).unwrap();
        let saves = data.join("nand/user/save/0000000000000000");
        let save = saves.join("FAKEUSER").join(title());
        std::fs::create_dir_all(&save).unwrap();
        let found = Target::from_folder(&data);
        assert_eq!(found.shape, Some(Shape::ModLoader));
        let t = found.target;
        assert_eq!(t.mod_dir, data.join("load").join(title()).join("zootr"));
        assert_eq!(t.save_dir, Some(save));
        assert_eq!(t.app, PathBuf::new(), "the app is still asked");
        assert!(t.env.is_empty() && t.bridge.is_none());
        std::fs::create_dir_all(saves.join("FAKEOTHER").join(title())).unwrap();
        let two = Target::from_folder(&data).target;
        assert_eq!(two.save_dir, None, "two saves: the player picks");
    }

    #[test]
    fn an_app_bundle_fills_the_app() {
        let dir = scratch("detect-app");
        let app = dir.join("Fake Game.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        let found = Target::from_folder(&app);
        assert_eq!(found.shape, Some(Shape::App));
        assert_eq!(found.target.name, "Fake Game");
        assert_eq!(found.target.app, app);
        assert_eq!(found.target.mod_dir, PathBuf::new());
    }

    #[test]
    fn any_other_folder_fills_nothing() {
        let dir = scratch("detect-other");
        file(&dir.join("readme.txt"), false);
        std::fs::create_dir_all(dir.join("load")).unwrap();
        let found = Target::from_folder(&dir);
        assert_eq!(found.shape, None);
        assert_eq!(found.target.app, PathBuf::new());
        assert_eq!(found.target.mod_dir, PathBuf::new());
        assert_eq!(found.target.save_dir, None);
    }
}
