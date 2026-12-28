//! Nuts and sticks among the drops wait for their bag while a seed shuffles
//! it. The game unlocks each ammo's drops by a flag of its own: bombs and
//! arrows by what fires them, but nuts by a step of the Deku Tree and sticks
//! by childhood, since a first one brings its bag. A locked ammo is passed
//! over where a table gives what Link is shortest of, and is a Green Rupee
//! where one rolls.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlMap};

use super::part;
use super::table::reference;
use crate::ammo;
use crate::gamedata::{GameData, Op};
use crate::known::{FlagName, ItemName, field, flag, item};
use crate::progressive::Lines;

/// Each ammo a starter bag holds, and what the game unlocks its drops by.
const BAGGED: [(&ItemName, &FlagName); 2] = [
    (
        item::OBJ_DEKU_NUT,
        flag::GET_STONE_OF_FOREST_IS_AFTER_GO_INSIDE_EXP,
    ),
    (item::OBJ_DEKU_STICK, flag::SEQUENCE_IS_CHILDHOOD),
];

/// The BoolExp `ammo`'s drops unlock by: the game's own flag, and its bag.
fn unlocked(ammo: &ItemName) -> String {
    format!("ZootrUnlocks{ammo}")
}

/// Each of [`BAGGED`] whose bag `lines`' seed shuffles, with that bag.
fn waiting(
    lines: Lines,
) -> impl Iterator<Item = (&'static ItemName, &'static FlagName, &'static ItemName)> {
    (BAGGED.into_iter()).filter_map(move |(ammo, by)| Some((ammo, by, ammo::need(ammo, lines)?.1)))
}

/// The program of each BoolExp [`lock`] names.
pub fn exps(gd: &GameData, lines: Lines) -> Result<Vec<(String, Vec<Op>)>> {
    waiting(lines)
        .map(|(ammo, by, bag)| {
            let mut program = vec![Op::read(gd, by.get())?];
            program.extend(ammo::owns(bag, lines));
            program.push(Op::And);
            Ok((unlocked(ammo), program))
        })
        .collect()
}

/// Has the drop globals' `lottery` unlock each ammo with its bag too.
pub(super) fn lock(lottery: &mut BymlMap, lines: Lines) -> Result<()> {
    for (ammo, by, _) in waiting(lines) {
        let actor = Byml::String(reference(ammo).into());
        let row = part(lottery, field::DROP_UNLOCK_CONDITION)?
            .as_mut_array()?
            .iter_mut()
            .filter_map(|row| row.as_mut_map().ok())
            .find(|row| row.get(field::ACTOR.get()) == Some(&actor))
            .with_context(|| format!("nothing unlocks {ammo}"))?;
        let own = part(row, field::GAME_DATA_NAME)?;
        ensure!(
            *own == Byml::String(by.get().into()),
            "{ammo} unlocks by {own:?}"
        );
        *own = Byml::String(unlocked(ammo).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drops::GLOBALS;
    use crate::game::dev_dump;
    use crate::known::Name;
    use ounce_formats::{BymlDoc, murmur3};

    /// Only sticks' bag is shuffled.
    const STICKS: fn() -> Lines = || Lines {
        stick_bag: true,
        ..Lines::default()
    };

    #[test]
    fn a_shuffled_bags_ammo_drops_once_link_owns_any_of_its_bags() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        assert!(exps(&gd, Lines::default()).unwrap().is_empty());
        assert_eq!(exps(&gd, Lines::widest(false)).unwrap().len(), 2);
        let exps = exps(&gd, STICKS()).unwrap();
        let name = exps[0].0.clone();
        assert_eq!(name, unlocked(item::OBJ_DEKU_STICK));
        let new = GameData::edited(&romfs, |root| crate::gamedata::add_exps(root, &exps)).unwrap();
        let program = new.expr(&name).unwrap().unwrap();
        let child = new.name(murmur3(flag::SEQUENCE_IS_CHILDHOOD.get()));
        assert!(program.starts_with(&format!("{child} && ")), "{program}");
        for bag in [
            item::STICK_BAG_SMALL,
            item::STICK_BAG_MEDIUM,
            item::STICK_BAG_LARGE,
        ] {
            let owned = new.name(murmur3(crate::gamedata::got_flag(bag)));
            assert!(program.contains(&owned), "{program}");
        }
    }

    #[test]
    fn only_a_shuffled_bags_ammo_changes_its_lock() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let globals = BymlDoc::parse(&romfs.read(GLOBALS).unwrap()).unwrap();
        let locks = |lines| {
            let mut root = globals.root.as_map().unwrap().clone();
            let lottery = part(&mut root, field::DROP_LOTTERY_MASTER_DATA).unwrap();
            let lottery = lottery.as_mut_map().unwrap();
            lock(lottery, lines).unwrap();
            let rows = lottery[field::DROP_UNLOCK_CONDITION.get()].as_array();
            let text = |row: &Byml, key: &Name| {
                let row = row.as_map().unwrap();
                row[key.get()].as_string().unwrap().to_string()
            };
            (rows.unwrap().iter())
                .map(|row| (text(row, field::ACTOR), text(row, field::GAME_DATA_NAME)))
                .collect::<Vec<_>>()
        };
        let vanilla = locks(Lines::default());
        let new = locks(STICKS());
        let changed: Vec<_> = (new.iter().zip(&vanilla))
            .filter(|(new, old)| new != old)
            .map(|(new, _)| new.clone())
            .collect();
        let sticks = item::OBJ_DEKU_STICK;
        assert_eq!(changed, [(reference(sticks), unlocked(sticks))]);
    }
}
