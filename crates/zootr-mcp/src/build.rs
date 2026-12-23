//! Which build a server is, and whether a start is written for it.

use std::error::Error;
use std::fmt;

/// The build a start or a server that names none is.
const MAIN: &str = "main";

/// The build this server is: its name, and free text about it for the
/// report.
#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub name: String,
    pub commit: Option<String>,
}

/// `text` as a build's name, for the command line: one plain word.
pub fn word(text: &str) -> Result<String, String> {
    match zootr_services::kept::plain(text) {
        true => Ok(text.to_owned()),
        false => Err(format!("a build is one plain word, not {text:?}")),
    }
}

/// A start written for another build: its `Display` is the line the lead
/// reads.
#[derive(Debug)]
pub struct WrongBuild(String);

impl fmt::Display for WrongBuild {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for WrongBuild {}

impl Build {
    /// The build `name`, `main` when none, with its `commit` text.
    pub fn new(name: Option<String>, commit: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| MAIN.into()),
            commit,
        }
    }

    /// Whether a start named `start` and written for `theirs` (`None`
    /// being main) is for this build. Refuses with the lead's next step.
    pub fn allows(&self, start: &str, theirs: Option<&str>) -> Result<(), WrongBuild> {
        let theirs = theirs.unwrap_or(MAIN);
        let ours = &self.name;
        let next = format!("the lead runs `zootr-mcp check {start}`, then dispatches again");
        match (theirs == *ours, theirs == MAIN) {
            (true, _) => Ok(()),
            (false, true) => Err(WrongBuild(format!(
                "start {start} names no build and this server is {ours}'s: {next}"
            ))),
            (false, false) => Err(WrongBuild(format!(
                "start {start} is for build {theirs} and this server is {ours}'s: {next}"
            ))),
        }
    }
}

impl Default for Build {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl fmt::Display for Build {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.commit {
            Some(commit) => write!(f, "{} at {commit}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(name: &str) -> Build {
        Build::new(Some(name.into()), None)
    }

    fn said(build: &Build, theirs: Option<&str>) -> String {
        build.allows("fake-start", theirs).unwrap_err().to_string()
    }

    #[test]
    fn the_same_build_passes_and_main_and_none_are_the_same() {
        let (main, branch) = (Build::default(), fake("fake-branch"));
        for theirs in [None, Some("main")] {
            assert!(main.allows("fake-start", theirs).is_ok());
        }
        assert!(branch.allows("fake-start", Some("fake-branch")).is_ok());
        assert_eq!(main, fake("main"));
    }

    #[test]
    fn each_wrong_pair_says_its_line() {
        let next = "the lead runs `zootr-mcp check fake-start`, then dispatches again";
        let branch = fake("fake-branch");
        let none =
            format!("start fake-start names no build and this server is fake-branch's: {next}");
        assert_eq!(said(&branch, None), none);
        assert_eq!(said(&branch, Some("main")), none);
        let other = format!(
            "start fake-start is for build fake-other and this server is fake-branch's: {next}"
        );
        assert_eq!(said(&branch, Some("fake-other")), other);
        let main =
            format!("start fake-start is for build fake-branch and this server is main's: {next}");
        assert_eq!(said(&Build::default(), Some("fake-branch")), main);
    }

    #[test]
    fn the_servers_build_is_one_plain_word() {
        assert_eq!(word("fake-branch").unwrap(), "fake-branch");
        let said = word("fake branch/1").unwrap_err();
        assert_eq!(said, "a build is one plain word, not \"fake branch/1\"");
    }

    #[test]
    fn a_build_says_its_commit_text_when_it_has_one() {
        assert_eq!(Build::default().to_string(), "main");
        let text = Some("abc1234, 3 files changed since".into());
        let build = Build::new(Some("fake-branch".into()), text);
        assert_eq!(
            build.to_string(),
            "fake-branch at abc1234, 3 files changed since"
        );
    }
}
