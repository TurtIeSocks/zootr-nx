//! `zootr probe calls`: what a user of the game's sound or effect table calls.

use anyhow::Result;
use clap::Args;
use ounce_romfs::Romfs;
use zootr_game::known::{EFFECTS, SOUNDS};

#[derive(Args)]
pub struct Calls {
    user: String,
    grep: Option<String>,
    /// Instead, this call and every call under it.
    #[arg(long)]
    tree: Option<String>,
    /// Instead, the calls right under this container.
    #[arg(long, conflicts_with = "tree")]
    children: Option<String>,
    /// Instead, the call each action and property trigger plays.
    #[arg(long, conflicts_with_all = ["tree", "children"])]
    triggers: bool,
    /// Each call's kind (asset or container), its param offset (calls
    /// that share one play the same thing) and an asset's names, by
    /// field bit: `1:` is the stream it plays, `2:` its category.
    #[arg(long, conflicts_with_all = ["tree", "children", "triggers"])]
    params: bool,
    /// The effect table's user of that name, not the sound table's.
    /// Every user of it for `*`.
    #[arg(long)]
    effects: bool,
}

/// Prints the calls `asked` for: a user's, or its tree, one call's children
/// or its triggers. With `params`, each call's kind, parameter offset and
/// asset names, of every user for `*`.
pub(super) fn calls(romfs: &Romfs, asked: Calls) -> Result<()> {
    let Calls {
        user,
        grep,
        tree,
        children,
        triggers,
        params,
        effects,
    } = asked;
    let file = romfs.read(if effects { EFFECTS } else { SOUNDS })?;
    let grep = grep.unwrap_or_default().to_lowercase();
    if params {
        let every = user == "*";
        let users = match every {
            // Any text in the effect table may name a user.
            true if effects => (file.split(|b| *b == 0))
                .filter_map(|name| Some(std::str::from_utf8(name).ok()?.to_owned()))
                .filter(|name| !name.is_empty())
                .collect(),
            true => zootr_cosmetics::audio::banked_users(&romfs.read(zootr_game::known::BANKS)?)?,
            false => vec![user],
        };
        for user in users {
            let table = match ounce_formats::xlink::calls(&file, &user) {
                Err(_) if every => continue,
                table => table?,
            };
            let names = ounce_formats::xlink::call_names(&file, &user)?;
            for (name, call) in names.iter().zip(&table) {
                let (kind, names) = match call.container {
                    true => ("container", String::new()),
                    false => {
                        let names = ounce_formats::xlink::asset_names(&file, call.param)?;
                        let names = names.iter().map(|(bit, n)| format!("{bit}:{n}"));
                        ("asset", names.collect::<Vec<_>>().join(" "))
                    }
                };
                let seen = match every {
                    true => format!("{name} {names}"),
                    false => name.to_string(),
                };
                if seen.to_lowercase().contains(&grep) {
                    let at = if every {
                        format!("{user}\t")
                    } else {
                        String::new()
                    };
                    println!("{at}{name}\t{kind}\t{:#x}\t{names}", call.param);
                }
            }
        }
        return Ok(());
    }
    let names = match (tree, children) {
        (Some(key), _) => ounce_formats::xlink::tree_names(&file, &user, &key)?,
        (_, Some(key)) => ounce_formats::xlink::child_names(&file, &user, &key)?,
        _ if triggers => ounce_formats::xlink::trigger_names(&file, &user)?,
        _ => ounce_formats::xlink::call_names(&file, &user)?,
    };
    for name in names {
        if name.to_lowercase().contains(&grep) {
            println!("{name}");
        }
    }
    Ok(())
}
