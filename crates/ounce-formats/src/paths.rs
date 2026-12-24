//! Names in paths. The game's own paths are text with `/` between folders
//! whatever the machine. A name a player or a file gives is checked before
//! it makes a path.

/// The file `path` names, without its folders.
pub fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, file)| file)
}

/// The file `path` names, without its folders or anything from its first
/// dot: `Work/Event/EventFlow/X.evfc` is `X`, and so is `X.pack.zs`.
pub fn stem(path: &str) -> &str {
    let file = file_name(path);
    file.split_once('.').map_or(file, |(stem, _)| stem)
}

/// Whether `name` is a plain file name, one that isn't hidden, so the path
/// made from it stays in its folder.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':', '\0'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_s_names_leave_out_its_folders_and_types() {
        let path = "Work/Fake/X_Y.fake__Kind.gyml";
        assert_eq!(file_name(path), "X_Y.fake__Kind.gyml");
        assert_eq!(stem(path), "X_Y");
        assert_eq!((file_name("X"), stem("X")), ("X", "X"));
        assert_eq!((file_name("Work/"), stem("Work/")), ("", ""));
        assert_eq!(stem("Work/.gyml"), "");
    }

    #[test]
    fn a_plain_name_has_no_folder_and_is_not_hidden() {
        assert!(plain_name("FakeCloth_Alb.01"));
        for name in [
            "",
            "../FakeCloth_Alb",
            "Fake/FakeCloth_Alb",
            "Fake\\FakeCloth_Alb",
            ".FakeCloth_Alb",
            "C:FakeCloth_Alb",
            "FakeCloth\0Alb",
        ] {
            assert!(!plain_name(name), "{name:?}");
        }
    }
}
