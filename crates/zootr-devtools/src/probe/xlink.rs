//! `zootr probe calls`: what a user of the game's sound table calls.

use anyhow::Result;
use ounce_romfs::Romfs;

/// Prints `user`'s calls whose names contain `grep`, or its tree, one
/// call's children or its triggers. With `params`, each call's kind,
/// parameter offset and asset names, of every user for `*`.
pub(super) fn calls(
    romfs: &Romfs,
    user: String,
    grep: Option<String>,
    tree: Option<String>,
    children: Option<String>,
    triggers: bool,
    params: bool,
) -> Result<()> {
    let file = romfs.read(zootr_game::known::SOUNDS)?;
    let grep = grep.unwrap_or_default().to_lowercase();
    if params {
        let every = user == "*";
        let users = match every {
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
