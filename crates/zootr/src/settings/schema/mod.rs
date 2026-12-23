//! Every setting's definition, as the app and the CLI list them.

use super::*;

mod checks;
mod difficulty;
mod economy;
mod entrances;
use checks::{breakable_defs, check_defs};
use difficulty::difficulty_defs;
mod hints;
mod logic;
mod resources;
use economy::economy_defs;
use entrances::entrance_defs;
use hints::hint_defs;
use logic::logic_defs;
use resources::resource_defs;

/// Every setting, each panel's sections in the order they show.
pub fn schema() -> Vec<SettingDef> {
    let presets = PRESETS.iter().map(|p| SettingDef {
        parent: [Setting::KingZoraMoved, Setting::JabuOpen]
            .contains(&p.name)
            .then_some(Setting::RutoInJabu),
        ..toggle(p.name, p.place, p.label, p.what)
    });
    let mut all: Vec<SettingDef> = presets.collect();
    all.extend(logic_defs());
    all.extend(entrance_defs());
    all.extend(check_defs());
    all.extend(economy_defs());
    all.extend(breakable_defs());
    all.extend(pool_defs());
    all.extend(dungeon_defs());
    all.extend(hint_defs());
    all.extend(dream_world_defs());
    all.extend(enemy_defs());
    all.extend(enhancement_defs());
    all.extend(resource_defs());
    all.extend(difficulty_defs());
    all.push(start_def());
    all.push(pocket_def());
    all.extend(cutscene_defs());
    all.extend(trick_defs());
    for d in &mut all {
        d.gives = gives(d);
        d.archipelago = crate::ap::archipelago(d).unwrap_or(Archipelago::Offered);
        if let Kind::Choice { options, .. } = &mut d.kind {
            for o in options {
                o.archipelago = crate::ap::archipelago_option(d.id, &o.id);
            }
        }
    }
    // Stable, so each section keeps the order the panels above give it,
    // bar those `ORDER` lists.
    all.sort_by_key(|d| {
        let section = place::ALL
            .iter()
            .position(|p| p.group == d.group && p.section == d.section);
        (section, ORDER.iter().position(|id| *id == d.id))
    });
    all
}

/// `def`, a choice of `T`, with `pick` as its base game or off: see
/// [`Kind::Choice`].
fn base<T: ValueEnum>(mut def: SettingDef, pick: T) -> SettingDef {
    if let Kind::Choice { off, .. } = &mut def.kind {
        *off = Some(choice_id(pick));
    }
    def
}

/// The items that join the pool or change how it gives them.
fn pool_defs() -> Vec<SettingDef> {
    vec![
        toggle(
            Setting::ProgressiveItems,
            place::ITEM_POOL,
            "Progressive Items",
            "Upgrade chests and gifts give the next level Link doesn't have: Hookshot then Longshot, the Goron Bracelet then Silver and Gold Gauntlets, Silver then Gold Scale, Fairy Ocarina then Time, and each bag, quiver and wallet up a size",
        ),
        base(
            choice(
                Setting::Bombchus,
                place::ITEM_POOL,
                "Bombchus",
                "What caps the Bombchus Link holds. The bomb bag's, as in the game. Their own cap of 40, so they open the same checks bombs do without waiting on the bag. Or three Bombchu Bags in the pool, holding 20, 30 and 40, and none until the first",
                Bombchus::label,
            ),
            Bombchus::BombBag,
        ),
        toggle(
            Setting::ShuffleNutBag,
            place::ITEM_POOL,
            "Shuffle the Nut Bag",
            "The Small Nut Bag is an item in the pool, and Link holds no Deku Nuts until he finds it. Off, the first nut he picks up brings it, as in the game",
        ),
        toggle(
            Setting::ShuffleStickBag,
            place::ITEM_POOL,
            "Shuffle the Stick Bag",
            "The Small Stick Bag is an item in the pool, and Link holds no Deku Sticks until he finds it. Off, the first stick he picks up brings it, as in the game",
        ),
        toggle(
            Setting::ShuffleLift,
            place::ITEM_POOL,
            "Shuffle lifting (Power Bracelet)",
            "The Power Bracelet is an item in the pool, and Link lifts nothing (pots, rocks, crates, bombs) until he finds it or a higher bracelet. Off, he lifts them from the start, as in the game",
        ),
        toggle(
            Setting::ShuffleSwim,
            place::ITEM_POOL,
            "Shuffle swimming (Bronze Scale)",
            "The Bronze Scale is an item in the pool, and Link voids out of deep water until he finds it or a higher scale. Iron Boots on, he sinks and walks as usual. Off, he swims from the start, as in the game",
        ),
        toggle(
            Setting::ShuffleJump,
            place::ITEM_POOL,
            "Shuffle jumping (Roc's Feather)",
            "Roc's Feather is an item in the pool, and Link can't jump until he finds it, whichever button jumps. Running off a ledge still drops him. Off, he jumps from the start, as in the remake",
        ),
        toggle(
            Setting::ShuffleMasks,
            place::ITEM_POOL,
            "Shuffle Masks",
            "The eight masks are items in the pool, less any Link starts with, and the Happy Mask Shop is sold out, its keeper gone. Off, the shop lends them in order, as in the game",
        ),
        toggle(
            Setting::ShuffleMagicMeter,
            place::ITEM_POOL,
            "Shuffle the Magic Meter",
            "A Magic Meter is an item in the pool, and only it or Doubled Magic turns the magic meter on. Off, the first spell, magic arrow, Lens of Truth or Improved Spin Link finds turns it on, as in the game. With Progressive Items on a Magic Meter joins the pool either way, so the meter always comes before the double",
        ),
    ]
}

/// What bosses and dungeons give, and where keys land.
fn dungeon_defs() -> Vec<SettingDef> {
    vec![
        base(
            choice(
                Setting::DungeonRewards,
                place::DUNGEONS,
                "Dungeon Rewards",
                "Where the three Spiritual Stones and six medallions are. With Vanilla each boss gives its own, in the scene after the fight, and Rauru gives Light. With Bosses the nine are shuffled among the eight bosses and Rauru. With Anywhere each turns up at any check, and the bosses and Rauru can give any item",
                DungeonRewards::label,
            ),
            DungeonRewards::Vanilla,
        ),
        choice(
            Setting::MapsCompasses,
            place::DUNGEONS,
            "Maps and Compasses",
            "Each dungeon's map and compass, as copies that mark their own dungeon wherever Link finds them. Keys stay where they are. With Vanilla each stays in the chest that held it. With Start with them Link holds all 20 from the start, and the 20 chests that held them become checks, each bringing a Red Rupee to the pool. With Own Dungeon each copy turns up at a check in its own dungeon. With Any Dungeon each copy turns up at a check in any dungeon. With Overworld each copy turns up at a check outside every dungeon. With Anywhere each copy turns up at any check. With any shuffled pick the 20 copies join the pool and their chests become checks",
            MapsCompasses::label,
        ),
        choice(
            Setting::Keys,
            place::DUNGEONS,
            "Small Keys",
            "With Start, Link holds every dungeon's small keys from the start. With Key rings, each dungeon's small keys come as one ring that opens all its small-key doors. With Keysanity, each small key comes on its own. With Rings or Keysanity, each dungeon rolls its own from the seed: its small keys come as one ring, or one at a time. Rings and small keys turn up at random checks anywhere, their own dungeon included. The chests that held them become checks. With Start each brings a Red Rupee to the pool. With Key rings, one of a dungeon's rupees becomes its ring. The two keys lying in the open stay where they are. Ganon's Castle's boss key goes with them, its chest included, unless a Ganon's Boss Key goal gives it: held with Start, anywhere otherwise",
            DungeonKeys::label,
        ),
        toggle(
            Setting::LockOverworldDoors,
            place::DUNGEONS,
            "Lock Overworld Doors",
            "Shop and house doors in the overworld are locked until you find their keys. Each key is an item anywhere in the world",
        ),
        base(
            choice(
                Setting::BossKeys,
                place::DUNGEONS,
                "Boss Keys",
                "The boss keys of the Forest, Fire, Water, Shadow and Spirit Temples. With Start, Link holds them from the start. With Shuffled, each turns up at a random check anywhere, its own dungeon included. Either way the five chests that held them become checks, with Start each bringing a Red Rupee to the pool. Ganon's Castle's boss key has a row of its own, Ganon's Boss Key",
                BossKeys::label,
            ),
            BossKeys::Vanilla,
        ),
        base(
            choice(
                Setting::GanonsBossKey,
                place::DUNGEONS,
                "Ganon's Boss Key",
                "With Keys, Ganon's Castle's boss key goes as Small Keys deal it. Every other option is a goal: the key leaves the pool, and Link gets it the moment the goal is met, wherever he is, as Six Medallions, Stones and Medallions (all nine), Every Boss (the eight dungeon bosses) or Skulltula Hunt (50 Gold Skulltula tokens) say. Random rolls one of those four from the seed. Its chest becomes a check. With Custom, the key waits on a goal of your own",
                GanonsBossKey::label,
            ),
            GanonsBossKey::Keys,
        ),
        any_of(
            &[Requires::is(GanonsBossKey::Custom)],
            goal(
                Setting::GanonsBossKeyGoal,
                place::DUNGEONS,
                "Ganon's Boss Key Goal",
                "The goal that gives Ganon's Boss Key with Custom, in the words Bridge Goal takes",
                "6 of medallions",
            ),
        ),
        unless(
            GerudoFortress::Freed,
            choice(
                Setting::FortressKeys,
                place::DUNGEONS,
                "Fortress Keys",
                "One Gerudo Fortress key for each cell left jailed: four with Normal, one with Fast, none with Freed. With Start, Link holds them from the start, so every cell opens whatever the thieves drop. With Key rings, one ring opens every jailed cell. With Keysanity, each key comes on its own. With Rings or Keysanity, the seed rolls which. The ring or keys turn up at a random check, anywhere. Except with Vanilla, the keys the thieves carry become checks",
                FortressKeys::label,
            ),
        ),
        base(
            choice(
                Setting::SilverRupees,
                place::DUNGEONS,
                "Silver Rupees",
                "With Shuffled, each of the 85 silver rupees is an item in the pool, and the spot where one lay holds whatever the seed puts there. A puzzle's door opens once Link holds all 5 of its rupees, wherever he found them. With Pouches, each puzzle's 5 rupees come together in one pouch",
                SilverRupees::label,
            ),
            SilverRupees::Vanilla,
        ),
        toggle(
            Setting::BossHearts,
            place::DUNGEONS,
            "Boss Heart Containers",
            "The heart container each of the eight bosses leaves behind is a check",
        ),
    ]
}

/// The Dream World: the Hall of Fallen Foes' checks, each beside its kind's
/// own toggle.
fn dream_world_defs() -> Vec<SettingDef> {
    vec![requires(
        Setting::Chests,
        toggle(
            Setting::BossRushChests,
            place::DREAM_WORLD,
            "Boss Rush Chests",
            "With chests on, the ten chests in the Boss Rush's rest room are checks too. Logic reaches the first eight through a bed once Zelda is met and Sheik has taught the Prelude, each after its rush's monument shows. Off, each holds its Gold Rupee as always",
        ),
    )]
}

/// Which enemies stand where, and the kinds Shuffled draws.
fn enemy_defs() -> Vec<SettingDef> {
    let shuffled = || Requires::not(Enemies::Vanilla);
    // Not ready for players yet: the app shows them with developer tools.
    let mut defs = vec![
        experimental(base(
            choice(
                Setting::Enemies,
                place::ENEMIES,
                "Shuffle Enemies",
                "Which kind of enemy stands at each spot. Shuffled gives each enemy's spot a kind drawn from the seed, of its habitat: one on the ground or in the air, on a wall, or in water. Bosses, Gold Skulltulas, scrubs and other enemies that hold a check stay put. Where beating enemies opens something, logic asks for what beats the ones drawn there",
                Enemies::label,
            ),
            Enemies::Vanilla,
        )),
        experimental(any_of(
            &[shuffled()],
            choice(
                Setting::EnemyOdds,
                place::ENEMIES,
                "Enemy Odds",
                "Weighted draws each kind as often as the game places it, so Iron Knuckles stay rare. Uniform draws every kind left on as often as any other",
                EnemyOdds::label,
            ),
        )),
    ];
    let kinds = crate::enemies::shuffle::FAMILIES.iter().map(|f| {
        let def = toggle(f.id, place::ENEMY_KINDS, f.label, place::ENEMY_KINDS.about);
        experimental(any_of(
            &[shuffled()],
            SettingDef {
                kind: Kind::Toggle { default: true },
                ..def
            },
        ))
    });
    defs.extend(kinds);
    defs
}

/// The comfort and gameplay changes, and the items either Link can use.
fn enhancement_defs() -> Vec<SettingDef> {
    let both = (crate::ageless::toggles::TOGGLES.iter())
        .map(|t| toggle(t.id, place::BOTH_AGES, t.label, t.about));
    let mut defs = vec![
        base(
            choice(
                Setting::ChestSize,
                place::COMFORT,
                "Chest Size",
                "All small makes every big chest a small one, which opens without the big chest's long animation. Matches contents makes a chest big when it holds an item the seed needs, the boss key chest when it holds a boss key, and small otherwise. What a chest holds doesn't change",
                ChestSize::label,
            ),
            ChestSize::Vanilla,
        ),
        toggle(
            Setting::ChestLooks,
            place::COMFORT,
            "Chest Looks Match Contents",
            "A chest's metal turns gold when it holds an item the seed needs, or its dungeon's color when it holds a key. A chest holding a Gold Skulltula token is stained dark with a skull, and one holding a heart is tinted rose with a heart. Anything else looks as it always does. Works with every Chest Size",
        ),
        toggle(
            Setting::QuietNavi,
            place::COMFORT,
            "Quiet Navi",
            "Navi never stops Link to talk on her own: the Lost Woods warning, dungeon and quest tips, and reminders. Hints you ask her for still work",
        ),
        toggle(
            Setting::OneTapSongs,
            place::COMFORT,
            "One-Tap Songs",
            "With the ocarina out and the songbook open (hold ZL), Y on a song plays it, as if Link had entered its notes. A still plays its preview",
        ),
        toggle(
            Setting::HookshotSelect,
            place::COMFORT,
            "Hookshot Select",
            "Holding both the Hookshot and the Longshot, Link picks which one to fire: A on its pause menu slot, then left or right, or its own entry in Quick Swap. For testing what the Hookshot alone reaches",
        ),
        toggle(
            Setting::KeepProgress,
            place::COMFORT,
            "Continue Keeps Progress",
            "After a Game Over, Try Again puts Link back in the area with everything he has found. Off, it loads the last save, and anything since is lost",
        ),
        toggle(
            Setting::KeyColors,
            place::COMFORT,
            "Keys in Dungeon Colors",
            "Each dungeon's keys have a color of their own. Shuffled keys always do",
        ),
        toggle(
            Setting::MenuCycling,
            place::COMFORT,
            "Pick Masks and Trade Items",
            "Holding several masks or trade items, Link picks which one to use: A on their pause menu slot, then left or right, or Quick Swap. Always on in a randomizer, where he can hold several at once",
        ),
        toggle(
            Setting::RandomizerTab,
            place::COMFORT,
            "Randomizer Tab",
            "A tab in the − menu that tracks the checks of each area",
        ),
        always(toggle(
            Setting::ReturnToStart,
            place::COMFORT,
            "Return to Start",
            "Warp (N64), on the pause menu's System page, takes Link back to where he starts, or to the entrance of the dungeon he's in. A card tells a new game about it. Always on in a randomizer, where he can get stuck",
        )),
        toggle(
            Setting::FastFishing,
            place::TIME_SAVERS,
            "Fast Fishing",
            "At the fishing pond, a hooked fish tires at once and never gets loose, so it reels straight in",
        ),
        toggle(
            Setting::FishingAnySize,
            place::TIME_SAVERS,
            "Any Fish Wins",
            "Any fish you keep wins the prize",
        ),
        toggle(
            Setting::DampeFirstDig,
            place::TIME_SAVERS,
            "Dampe's First Dig",
            "The first paid dig finds the prize. No extra fee",
        ),
        number(
            Setting::AnjuCuccoCount,
            place::TIME_SAVERS,
            "Anju's Cucco Count",
            "How many of her seven cuccos Anju needs in the pen before she gives her check. At 7, she wants them all, as in the game",
            (1, crate::time_savers::CUCCOS, 1),
            crate::time_savers::CUCCOS,
        ),
        toggle(
            Setting::BowlingAllPrizes,
            place::TIME_SAVERS,
            "All Bowling Prizes on One Win",
            "The first win gives all three prizes",
        ),
        toggle(
            Setting::MemoryGameOneRound,
            place::TIME_SAVERS,
            "One Round of Skull Kid's Game",
            "Win the first session for the prize",
        ),
        number(
            Setting::BigPoeCount,
            place::TIME_SAVERS,
            "Big Poe Count",
            "How many Big Poes the Poe collector buys before he gives his last check. At 10, his first comes with the fifth and his last with the tenth, as in the game. At 5 or fewer, both come at once",
            (1, crate::time_savers::BIG_POES, 1),
            crate::time_savers::BIG_POES,
        ),
        toggle(
            Setting::ChestGameSureWin,
            place::TIME_SAVERS,
            "Sure Win at the Treasure Chest Game",
            "Every room's chests both hold the key",
        ),
        toggle(
            Setting::TalonOneCucco,
            place::TIME_SAVERS,
            "One Super Cucco",
            "Talon's game ends at the first super cucco found",
        ),
        toggle(
            Setting::SkipEponaRace,
            place::TIME_SAVERS,
            "Skip Epona's Race",
            "Epona is already won from Ingo, so Link rides her once he has Epona's Song. Malon still teaches her song",
        ),
        toggle(
            Setting::BiggoronNoClock,
            place::TIME_SAVERS,
            "Biggoron Keeps No Clock",
            "His sword is ready as soon as Link brings the Claim Check, and the mushroom, frog and eye drops never spoil",
        ),
        toggle(
            Setting::OwlAlwaysFlies,
            place::TIME_SAVERS,
            "Kaepora Always Flies",
            "Kaepora Gaebora on Death Mountain's summit offers his flight down to Kakariko whatever Link holds. Off, he offers it only once Link has Din's Fire",
        ),
        number(
            Setting::BunnyHoodSpeed,
            place::GAMEPLAY,
            "Bunny Hood Speed %",
            "How fast Link moves while he wears the Bunny Hood: his run, a hop out of it and the slide as he stops. 100 is his own speed, 150 half again as fast. Backflips and side hops keep theirs",
            (100, 150, 10),
            100,
        ),
        toggle(
            Setting::DaySkulltulas,
            place::GAMEPLAY,
            "Gold Skulltulas by Day",
            "Gold Skulltulas that only come out at night show at any hour",
        ),
        toggle(
            Setting::BlueFireArrows,
            place::GAMEPLAY,
            "Blue Fire Arrows",
            "Ice Arrows act like Blue Fire, making them able to melt red ice. Item placement logic will respect this option, so it might be required to use this to progress",
        ),
    ];
    defs.extend(both);
    defs
}

/// Pro: tricks logic leaves out until one is on. Each only changes what a
/// logic word expects.
fn trick_defs() -> Vec<SettingDef> {
    vec![
        toggle(
            Setting::TrickNoLens,
            place::TRICKS,
            "No Lens of Truth",
            "Logic expects Link to find what the Lens of Truth shows without it: invisible chests, fake walls and hidden floors. Off, it asks for the Lens and the magic to use it",
        ),
        toggle(
            Setting::TrickNoGoronTunic,
            place::TRICKS,
            "No Goron Tunic",
            "Logic expects Link through the hot rooms of Death Mountain Crater and the Fire Temple on the heat timer, without the Goron Tunic. Off, it asks for the tunic",
        ),
        toggle(
            Setting::TrickNoZoraTunic,
            place::TRICKS,
            "No Zora Tunic",
            "Logic expects Link through underwater stretches on the drowning timer, without the Zora Tunic. Off, it asks for the tunic",
        ),
        toggle(
            Setting::TrickDeku3fNoRange,
            place::TRICKS,
            "3F Deku Without Range",
            "Logic expects Link up the ivy by the Deku Tree's Map chest to its 3F past the Skullwalltulas on it, without killing them first. Off, it asks for something that kills them from the ivy's foot: the Slingshot, Bow, Boomerang, Hookshot, Longshot or Megaton Hammer",
        ),
        toggle(
            Setting::TrickReverseMirageDesert,
            place::TRICKS,
            "Reverse Mirage Desert",
            "Logic expects an adult Link back across the Mirage Desert from the Desert Colossus, following the guide the Lens of Truth shows, so its checks open from either end. Off, logic reaches them only from the Gerudo Fortress's side",
        ),
        toggle(
            Setting::TrickLakeBeanHover,
            place::TRICKS,
            "Lake Hylia Bean Hover",
            "Logic expects an adult Link off Lake Hylia's bean leaf in the Hover Boots, onto the small island where the Fire Arrows land. Off, it asks for a full lake and the swim",
        ),
    ]
}

/// The starting inventory.
fn start_def() -> SettingDef {
    SettingDef {
        kind: Kind::Inventory {
            default: starting::Start::of(&starting::DEFAULT),
        },
        ..toggle(
            Setting::StartInventory,
            place::START,
            "Starting Inventory",
            "What a new game starts with. Each item leaves the shuffle, and wherever it was found holds a Blue Rupee instead. The Scarecrow's Song comes with a melody: L R L R L R L R",
        )
    }
}

/// Link's Pocket, whose picks of a reward wait until the rewards move.
fn pocket_def() -> SettingDef {
    let mut def = base(
        choice(
            Setting::LinksPocket,
            place::START,
            "Link's Pocket",
            "A check Link is given as a new game starts. Stone or Medallion puts one of the nine dungeon rewards there, Stone one of the three Spiritual Stones, Medallion one of the six medallions and Anything any item. The first three wait on Dungeon Rewards at Bosses or Anywhere",
            LinksPocket::label,
        ),
        LinksPocket::Off,
    );
    if let Kind::Choice { options, .. } = &mut def.kind {
        for o in options {
            if LinksPocket::from_str(&o.id, false).is_ok_and(LinksPocket::is_reward) {
                o.requires = vec![Requires::not(DungeonRewards::Vanilla)];
            }
        }
    }
    SettingDef {
        randomizes: true,
        ..def
    }
}

/// A cutscene skip, which Skip All turns on.
fn cutscene(
    skip: Skip,
    place: Place,
    label: &'static str,
    description: &'static str,
) -> SettingDef {
    SettingDef {
        parent: Some(Setting::Skip(Skip::All)),
        ..toggle(Setting::Skip(skip), place, label, description)
    }
}

/// Skip All, then each skip by name, then each area's.
fn cutscene_defs() -> Vec<SettingDef> {
    let mut defs = vec![
        toggle(
            Setting::Skip(Skip::All),
            place::CUTSCENES,
            "Skip All Cutscenes",
            "Turns on every skip below. Cutscenes that give an item, set a flag or move Link still play",
        ),
        cutscene(
            Skip::Intro,
            place::CUTSCENES,
            "Skip the Intro",
            "A new game starts with Link in control, without the opening movie and Navi's wake-up",
        ),
        cutscene(
            Skip::Saria,
            place::CUTSCENES,
            "Skip Saria's Greeting",
            "Link leaves his house without the forest pan or Saria running up to greet him",
        ),
        cutscene(
            Skip::Owl,
            place::CUTSCENES,
            "Skip Kaepora Gaebora",
            "The owl never stops Link to talk, and his flights are cut. His rides still take Link where he offers",
        ),
        cutscene(
            Skip::GreatDeku,
            place::CUTSCENES,
            "Skip Meeting the Great Deku Tree",
            "His mouth is open from the start, and the forest quest is where his talk leaves it",
        ),
        cutscene(
            Skip::Arrivals,
            place::CUTSCENES,
            "Skip Area Intros",
            "Reaching an area for the first time skips its camera pan. Any quest step the arrival sets still happens",
        ),
    ];
    let areas = AREAS.iter().map(|&(area, label, _)| {
        cutscene(
            area,
            place::CUTSCENE_AREAS,
            label,
            place::CUTSCENE_AREAS.about,
        )
    });
    defs.extend(areas);
    defs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The enemy randomizer isn't ready for players: each of its settings
    /// shows only with developer tools, and a seed keeps its enemies
    /// unless one is picked.
    #[test]
    fn the_enemies_settings_are_experimental_and_vanilla() {
        let defs = enemy_defs();
        assert_eq!(defs.len(), 2 + crate::enemies::shuffle::FAMILIES.len());
        assert!(
            defs.iter().all(|d| d.experimental),
            "every one experimental"
        );
        let vanilla = Enemies::Vanilla.word();
        assert!(matches!(&defs[0].kind, Kind::Choice { default, .. } if *default == vanilla));
    }

    /// The app draws a choice of two with a base pick as a switch, and a
    /// choice of three side by side only without one: so a base pick is
    /// one of the options, and the peers have none.
    #[test]
    fn a_base_pick_is_the_default_option_and_peers_have_none() {
        for d in schema() {
            let Kind::Choice {
                default,
                options,
                off,
                ..
            } = &d.kind
            else {
                continue;
            };
            match off {
                Some(pick) => {
                    assert!(options.iter().any(|o| o.id == *pick), "{} has it", d.id);
                    assert_eq!(pick, default, "{}: the base game is the default", d.id);
                }
                None => assert!(
                    options.len() > 3
                        || [
                            Setting::Logic,
                            Setting::StartingAge,
                            Setting::EnemyOdds,
                            Setting::HintDistribution,
                            Setting::HintClarity,
                            Setting::UnusableAmmo
                        ]
                        .contains(&d.id),
                    "{} has {} options and no base pick",
                    d.id,
                    options.len()
                ),
            }
        }
        let switches = [Setting::GanonsTrials, Setting::Beans, Setting::Enemies];
        for id in switches {
            let def = schema()
                .into_iter()
                .find(|d| d.id == id)
                .expect("a setting");
            let Kind::Choice { options, off, .. } = def.kind else {
                panic!("{id} is a choice");
            };
            assert!(options.len() == 2 && off.is_some(), "{id} is a switch");
        }
    }
}
