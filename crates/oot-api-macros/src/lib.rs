//! The macros behind `oot-api`, which is what our code imports. They only
//! turn what `oot-dump` reads into Rust.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result, anyhow};
use oot_dump::names::{Check, Checks, checks};
use oot_dump::{Quest, Quests, Source};
use proc_macro::{Span, TokenStream, TokenTree};

/// The API of the dump at a path from the workspace's root: a type for each
/// quest with a const for each step, the `Check` enum, and the `placement!`
/// macro. For `oot-api` alone.
#[proc_macro]
pub fn dump(input: TokenStream) -> TokenStream {
    let made = || {
        let path = path(input.into_iter().next())?;
        Ok(api(&source(&path)?.quests()?, &checks(&root()?)?, &path))
    };
    tokens(made(), Span::call_site())
}

/// `(DUMP, HASH)`: the actor placed as `HASH`, by its name's hash. For
/// `placement!` alone.
#[proc_macro]
pub fn __actor(input: TokenStream) -> TokenStream {
    // The dump, a comma, the hash.
    let mut input = input.into_iter();
    let (dump, hash) = (input.next(), input.nth(1));
    let span = hash.as_ref().map_or_else(Span::call_site, TokenTree::span);
    let made = || {
        let hash = hash
            .context("placement! takes a placement's hash")?
            .to_string();
        let hash = (hash.parse()).with_context(|| format!("{hash} isn't a placement's hash"))?;
        Ok(format!("{}u64", source(&path(dump)?)?.actor(hash)?))
    };
    tokens(made(), span)
}

/// The path in a string literal.
fn path(token: Option<TokenTree>) -> Result<String> {
    let text = token.map(|t| t.to_string()).unwrap_or_default();
    let path = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
    Ok(path
        .context("expected the dump's path, in quotes")?
        .to_owned())
}

/// The workspace of the crate being compiled.
fn root() -> Result<PathBuf> {
    let from = std::env::var("CARGO_MANIFEST_DIR").context("cargo runs the compiler")?;
    oot_dump::root(Path::new(&from))
}

/// The dump at `path`, or the lock, read once for the crate being compiled.
fn source(path: &str) -> Result<&'static Source> {
    static SOURCE: OnceLock<Result<Source, String>> = OnceLock::new();
    let open = || Source::open(&root()?, path);
    let source = SOURCE.get_or_init(|| open().map_err(|e| format!("{e:#}")));
    source.as_ref().map_err(|e| anyhow!("{e}"))
}

/// `rust` as tokens, its errors pointing at `span`.
fn tokens(rust: Result<String>, span: Span) -> TokenStream {
    let failed = rust.is_err();
    let made: TokenStream = or_error(rust)
        .parse()
        .expect("the Rust written here parses");
    if !failed {
        return made;
    }
    let at = |mut token: TokenTree| {
        token.set_span(span);
        token
    };
    made.into_iter().map(at).collect()
}

/// The Rust for `quests` and `checks`, and for a `placement!` that asks the
/// dump at `path`.
fn api(quests: &Quests, checks: &Checks, path: &str) -> String {
    let mut rust = format!(
        "/// The dump this comes from, by its path from the workspace's root.\n\
         pub const DUMP: &str = {path:?};\n"
    );
    for (quest, Quest { name, steps }) in quests {
        let saved: Vec<u32> = steps.iter().map(|s| s.saved).collect();
        let named = steps
            .iter()
            .enumerate()
            .filter_map(|(at, s)| Some((at, s.name.as_ref()?)));
        let consts: String = named
            .map(|(at, step)| {
                format!(
                    "pub const {step}: crate::Step = \
                     crate::Step::new({name:#x}, Self::SAVED, {at}, {step:?});\n"
                )
            })
            .collect();
        rust += &format!(
            "/// A quest's steps.\n\
             pub enum {quest} {{}}\n\
             #[allow(non_upper_case_globals)]\n\
             impl {quest} {{\n\
             const SAVED: &'static [u32] = &{saved:?};\n\
             {consts}}}\n"
        );
    }
    rust += "/// A check with a name for players, worth its hash.\n\
             #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
             #[repr(u64)]\n\
             pub enum Check {\n";
    for (variant, Check { name, hash }) in &checks.named {
        let doc = format!("`{name}`, {hash}.");
        rust += &format!("#[doc = {doc:?}]\n{variant} = {hash},\n");
    }
    rust += "}\n";
    // A changed file rebuilds what uses the names. From `oot-api`'s `src`.
    for file in &checks.files {
        let file = format!("../../../{file}");
        rust += &format!("const _: &str = include_str!({file:?});\n");
    }
    rust += &format!(
        "/// The [`Placement`] with this hash, which the game has to have.\n\
         #[macro_export]\n\
         macro_rules! placement {{\n\
         ($hash:literal) => {{\n\
         $crate::Placement::new($hash, $crate::__actor!({path:?}, $hash))\n\
         }};\n\
         }}\n"
    );
    rust
}

/// `rust`, else a compile error that says what went wrong.
fn or_error(rust: Result<String>) -> String {
    rust.unwrap_or_else(|e| format!("::core::compile_error!({:?})", format!("{e:#}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oot_dump::Step;

    fn step(saved: u32, name: Option<&str>) -> Step {
        let name = name.map(str::to_owned);
        Step { saved, name }
    }

    #[test]
    fn a_quest_is_a_type_with_a_const_for_each_named_step() {
        let steps = vec![
            step(7, None),
            step(5, Some("Step01")),
            step(9, Some("Step01_2")),
        ];
        let quests = [("SageOfFake".to_owned(), Quest { name: 0xab, steps })].into();
        let rust = api(&quests, &Checks::default(), "dump/oot.nup");
        for want in [
            "pub enum SageOfFake {}",
            "const SAVED: &'static [u32] = &[7, 5, 9];",
            "pub const Step01: crate::Step = crate::Step::new(0xab, Self::SAVED, 1, \"Step01\");",
            "pub const Step01_2: crate::Step = crate::Step::new(0xab, Self::SAVED, 2, \"Step01_2\");",
        ] {
            assert!(rust.contains(want), "no {want} in\n{rust}");
        }
        assert_eq!(rust.matches("crate::Step::new").count(), 2, "{rust}");
    }

    #[test]
    fn a_check_is_a_variant_worth_its_hash() {
        let (name, hash) = ("FH Fake's Pot".to_owned(), 12345678901234567890);
        let checks = Checks {
            named: [("FHFakesPot".to_owned(), Check { name, hash })].into(),
            files: vec!["crates/fake/checks.toml".to_owned()],
        };
        let rust = api(&Quests::new(), &checks, "dump/oot.nup");
        for want in [
            "#[repr(u64)]\npub enum Check {\n",
            "#[doc = \"`FH Fake's Pot`, 12345678901234567890.\"]\nFHFakesPot = 12345678901234567890,\n",
            "const _: &str = include_str!(\"../../../crates/fake/checks.toml\");\n",
        ] {
            assert!(rust.contains(want), "no {want} in\n{rust}");
        }
    }

    #[test]
    fn a_placement_asks_the_same_dump_for_its_actor() {
        let rust = api(&Quests::new(), &Checks::default(), "dump/oot.nup");
        let want = "$crate::Placement::new($hash, $crate::__actor!(\"dump/oot.nup\", $hash))";
        assert!(rust.contains(want), "{rust}");
    }

    #[test]
    fn the_dumps_path_is_there_for_the_lock_to_read_the_same_one() {
        let rust = api(&Quests::new(), &Checks::default(), "dump/oot.nup");
        let want = "pub const DUMP: &str = \"dump/oot.nup\";";
        assert!(rust.contains(want), "{rust}");
    }

    #[test]
    fn an_error_becomes_a_compile_error_with_its_cause() {
        assert_eq!(or_error(Ok("1".into())), "1");
        let err = anyhow::anyhow!("no \"x\"").context("reading");
        assert_eq!(
            or_error(Err(err)),
            r#"::core::compile_error!("reading: no \"x\"")"#
        );
    }
}
