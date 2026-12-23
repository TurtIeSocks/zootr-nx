//! The names in the game's own paths, which are text with `/` between
//! folders whatever the machine.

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
}
