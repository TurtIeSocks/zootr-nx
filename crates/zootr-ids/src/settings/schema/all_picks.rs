//! What a section's All sets each setting to that isn't a toggle.

use super::*;

/// The choices All picks for. One left out has no pick that is more "on"
/// than the rest, so All only brings back the player's own.
const PICKS: [At; 24] = [
    AdultJabu::Always.at(),
    Beans::Shuffled.at(),
    Bombchus::Bag.at(),
    BossEntrances::On.at(),
    BossKeys::Anywhere.at(),
    ChestSize::Matches.at(),
    DoorOfTime::Open.at(),
    DungeonEntrances::OnGanon.at(),
    DungeonKeys::Anywhere.at(),
    DungeonRewards::Anywhere.at(),
    Enemies::Shuffled.at(),
    FortressKeys::Singles.at(),
    Frogs::All.at(),
    GerudoFortress::Freed.at(),
    IceTraps::Some.at(),
    // Its default: with the keys anywhere, each comes on its own.
    KeyRings::Off.at(),
    LinksPocket::Anything.at(),
    MapsCompasses::Anywhere.at(),
    OpenForest::Open.at(),
    Scrubs::All.at(),
    ShopSlots::Eight.at(),
    SilverRupees::Shuffled.at(),
    StoneHints::Always.at(),
    Trials::Done.at(),
];

/// The numbers All sets.
const NUMBERS: [(Setting, i32); 3] = [
    (Setting::AnjuCuccoCount, 1),
    (Setting::BigPoeCount, 1),
    (Setting::BunnyHoodSpeed, 150),
];

/// `def`'s [`SettingDef::all`].
pub(super) fn all_pick(def: &SettingDef) -> Option<Value> {
    let picks = PICKS.iter().filter_map(|at| match *at {
        At::Pick(Pick(id, pick)) => Some((id, pick.into())),
        At::On(_) | At::Off(_) => None,
    });
    let numbers = NUMBERS.map(|(id, n)| (id, n.into()));
    (picks.chain(numbers)).find_map(|(id, value)| (id == def.id).then_some(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each is a value its setting takes, and turns something on. Key Rings
    /// stays at its default, so All swaps rings for keys one at a time.
    #[test]
    fn each_pick_is_one_its_setting_has_and_isn_t_its_default() {
        let picked: Vec<_> = schema().iter().filter(|d| d.all.is_some()).collect();
        assert_eq!(picked.len(), PICKS.len() + NUMBERS.len());
        for d in picked {
            let all = d.all.clone().unwrap();
            let takes = match &d.kind {
                Kind::Choice { options, .. } => options.iter().any(|o| all == *o.id),
                Kind::Number { min, max, step, .. } => {
                    snap(all.as_i64().unwrap(), *min, *max, *step).map(Value::from)
                        == Some(all.clone())
                }
                _ => false,
            };
            assert!(takes, "{} takes {all}", d.id);
            let default = all == d.kind.default_value();
            assert_eq!(default, d.id == Setting::KeyRings, "{}", d.id);
        }
    }

    /// A section's None puts a number at its default, so the default is what
    /// the original game has.
    #[test]
    fn a_number_the_game_has_starts_at_its_vanilla_value() {
        let vanilla = [
            (Setting::AnjuCuccoCount, 7),
            (Setting::BigPoeCount, 10),
            (Setting::BunnyHoodSpeed, 100),
            (Setting::DamageMultiplier, 100),
            (Setting::EnemyHealth, 100),
            (Setting::EnemySpeed, 100),
        ];
        for (id, n) in vanilla {
            assert_eq!(def(id).kind.default_value(), n, "{id}");
        }
    }
}
