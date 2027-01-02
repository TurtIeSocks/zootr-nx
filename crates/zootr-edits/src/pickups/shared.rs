//! The shared AI pack ([`GLOBAL_AI`]): graphs every pickup runs, which the
//! seed edits in place. A new AI or blackboard file name crashes or
//! silences the actor (research: upgrades off chests), so every branch the
//! seed adds goes into a graph the game already runs.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{ModBuilder, Romfs};
use roead::sarc::{Sarc, SarcWriter};

use super::{first_bag, landing, stale, taken};
use crate::fairies::stay;
use crate::known::GLOBAL_AI;
use crate::known::{Name, field};

/// Writes the pack with the take tick in the pickup event graph, no Small
/// Bomb Bag put in the chest bag module, and the stale-drop branch in the
/// drop graph when `need` names one, each size table entry resized. With
/// `foes`, a marked enemy's item lands on the floor. With `fairies`, one
/// taken doesn't scare off the rest.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    need: stale::Branches,
    foes: bool,
    fairies: bool,
) -> Result<()> {
    let data = romfs.read(GLOBAL_AI)?;
    let pack = Sarc::new(&data)?;
    let bags = first_bag::graph(&pack)?;
    let unbagged = first_bag::unbagged(pack.get_data(&bags).context("no chest bag module")?)?;
    let mut edits = vec![(taken::graph(), taken::ticked(&pack)?), (bags, unbagged)];
    if need.steps || need.hovering {
        edits.push((stale::graph(), stale::branched(&pack, need)?));
    }
    if foes {
        let dodongo = landing::dodongo(romfs)?;
        let dodongo = Sarc::new(&dodongo)?;
        let donors = landing::Donors::new(&pack, &dodongo)?;
        for graph in landing::graphs() {
            let old = pack.get_data(&graph);
            let old = old.with_context(|| format!("no {graph}"))?;
            let new = donors.landed(&graph, old).with_context(|| graph.clone())?;
            edits.push((graph, new));
        }
    }
    if fairies {
        let brain = stay::graph();
        let old = pack.get_data(&brain).context("no fairy brain")?;
        edits.push((brain, stay::calm(old)?));
    }
    let mut writer = SarcWriter::from_sarc(&pack);
    let mut sizes = Vec::new();
    for (file, new) in edits {
        let old = (pack.get_data(&file)).with_context(|| format!("no {file}"))?;
        let new_len = new.len();
        writer = writer.with_file(file.as_str(), new);
        sizes.push((file, old.len(), new_len));
    }
    builder.write(GLOBAL_AI, &writer.to_binary())?;
    for (file, old, new) in sizes {
        builder.resize(&file, old, new)?;
    }
    Ok(())
}

/// Copies the pack's first node of class `class` onto the end of `f`.
pub(crate) fn copy(pack: &Sarc, f: &mut File, class: &str) -> Result<usize> {
    let (from, node) = template(pack, class)?;
    f.copy_node(&from, node)
}

/// Copies onto `f` the name check both branches open with: the file name
/// of the pickup's own actor, whether it starts with `token`, and a node of
/// class `class` on the Bool `bool_prefix` + that name. Returns the check,
/// whose `Result` reads it, and that node.
pub(crate) fn name_check(
    pack: &Sarc,
    f: &mut File,
    token: &str,
    bool_prefix: &str,
    class: &Name,
) -> Result<(usize, usize)> {
    let copy = |f: &mut File, class: &Name| self::copy(pack, f, class.get());
    let (starts, name) = starts_with(pack, f, token)?;
    let concat = copy(f, field::QUERY_GENERIC_CONCAT_STRING)?;
    let flag = copy(f, class)?;

    let full_name = field::GAME_DATA_FULL_NAME.get();
    let text = |s: &str| Value::String(s.into());
    f.set_input(concat, "Input0", &text(bool_prefix))?;
    f.link(concat, "Input1", name, field::ACTOR_FILE_NAME.get())?;
    f.set_input(concat, "Input2", &text(""))?;
    f.set_input(flag, full_name, &text(""))?;
    f.link(flag, full_name, concat, "Output")?;
    Ok((starts, flag))
}

/// Whether the pickup's own actor file name starts with the prefix.
pub(crate) fn starts_with(pack: &Sarc, f: &mut File, prefix: &str) -> Result<(usize, usize)> {
    let own = copy(pack, f, field::QUERY_GENERIC_GET_OWN_ACTOR_LINK)?;
    let name = copy(pack, f, field::QUERY_GENERIC_GET_ACTOR_NAME)?;
    let starts = copy(pack, f, field::QUERY_GENERIC_STRING_STARTS_WITH)?;
    f.link(name, "Actor", own, "Actor")?;
    f.link(starts, "Input", name, field::ACTOR_FILE_NAME.get())?;
    f.set_input(starts, "Token", &Value::String(prefix.into()))?;
    Ok((starts, name))
}

/// `vanilla`'s own bool selector and do-nothing leaf, for copying.
pub(crate) fn selector_and_leaf(vanilla: &File) -> Result<(usize, usize)> {
    let select = vanilla.find_bool_selector().context("no bool selector")?;
    let nothing = (vanilla.find(field::ONESHOT_DO_NOTHING.get())).context("no do-nothing leaf")?;
    Ok((select, nothing))
}

/// The first node of class `class` the writer can copy, from the pack's
/// graphs in name order, so every seed takes the same one.
fn template(pack: &Sarc, class: &str) -> Result<(File, usize)> {
    let named = memchr::memmem::Finder::new(class);
    let mut graphs: Vec<_> = pack
        .files()
        .filter(|f| f.name().is_some_and(|n| n.ends_with(".ainb")))
        .filter(|f| named.find(f.data()).is_some())
        .collect();
    graphs.sort_by_key(|f| f.name().map(str::to_owned));
    for g in graphs {
        let Ok(from) = File::parse(g.data()) else {
            continue;
        };
        let Some(node) = from.find(class) else {
            continue;
        };
        if from.clone().copy_node(&from, node).is_ok() {
            return Ok((from, node));
        }
    }
    anyhow::bail!("no graph in the shared pack has a {class} to copy")
}
