//! What a seed's settings do to a new save: [`NewGame`], read from the
//! settings by id.

use super::choices::carried;
use super::*;
use crate::dungeon::KEYED;
use crate::packs::Packs;
use crate::world::Era;

mod read;

/// How a new save starts: GameData default edits, the cutscenes skipped,
/// the chests and the starting items.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewGame {
    pub defaults: Vec<String>,
    pub skips: Skips,
    pub chest_size: ChestSize,
    /// Leave every check's item where it is: the CLI's `--vanilla`, and
    /// seeds from when Shuffle items was a setting.
    pub vanilla: bool,
    /// A randomizer, not a Vanilla+ game ([`super::randomized`]).
    pub randomized: bool,
    /// Zelda's escape is the game's own, and a Closed Door of Time takes its
    /// song: Vanilla+, and seeds from before the stones brought it
    /// ([`SettingsVersion::MOAT_STONES`]).
    pub boss_moat: bool,
    /// A Closed Door of Time asks for no song: seeds dealt that way
    /// ([`SettingsVersion::STORY_NEEDS`]).
    pub songless_door: bool,
    /// How much each ammo pack gives. The game's own in no randomizer.
    pub packs: Packs,
    /// What breakables and enemies drop.
    pub drops: Drops,
    /// What a check holding ammo Link can't use yet gives.
    pub unusable_ammo: UnusableAmmo,
    /// The rupee it gives when no supply stands in.
    pub stand_in_rupee: StandInRupee,
    /// What the checks with no item of the game's bring, and the rupees
    /// traded for ammo.
    pub fillers: Fillers,
    /// Leave each chest's item where it is, and shuffle the other checks.
    pub keep_chests: bool,
    /// Leave Saria's and Zelda's ocarinas where they are: NPC Gifts off.
    pub keep_gifts: bool,
    /// What the Inventory panel's grid starts Link holding.
    pub start: starting::Start,
    /// How the Door of Time opens.
    pub door: super::DoorOfTime,
    /// Which Business Scrubs are checks.
    pub scrubs: super::Scrubs,
    /// Whether the bean seller's first sale is a check.
    pub beans: Beans,
    /// Every soil is planted for Link: with the pack, or at the start when
    /// he starts with beans. Off while neither can be.
    pub plant_beans: bool,
    /// What each seller's checks ask: the Shops panel's price blocks.
    pub prices: crate::prices::Pricing,
    /// How many check slots each shop has: none with shopsanity off.
    pub shop_slots: Option<ShopSlots>,
    /// Each shop's count under Random, where the settings carry it.
    pub slot_parts: [Option<ShopSlots>; SHOPS],
    /// Where each dungeon's map and compass are. Unless vanilla, their
    /// chests are checks.
    pub maps: MapsCompasses,
    /// Where every dungeon's small keys are, and Ganon's Castle's boss
    /// key. Unless vanilla, their chests are checks.
    pub keys: DungeonKeys,
    /// Whether each dungeon's shuffled small keys come as a ring.
    pub key_rings: KeyRings,
    /// Each dungeon's mode under Random rings, where the settings carry it
    /// ([`super::part`]) in place of the seed's roll.
    pub key_parts: [Option<KeyMode>; KEYED],
    /// Where the temples' boss keys are. Unless vanilla, their chests are
    /// checks.
    pub boss_keys: BossKeys,
    /// Where the thieves' keys are. Unless vanilla, the keys they carry
    /// are checks.
    pub fortress_keys: FortressKeys,
    /// Where the silver rupees are. Unless vanilla, their spots are checks.
    pub silver_rupees: SilverRupees,
    /// Each puzzle's mode under Mixed, as `key_parts`.
    pub silver_parts: [Option<super::SilverMode>; super::SILVER_PUZZLES],
    /// How the fortress carpenters start.
    pub gerudo_fortress: GerudoFortress,
    /// How much junk becomes ice traps.
    pub ice_traps: IceTraps,
    /// What a disguised trap is called on a shelf and in an offer.
    pub ice_trap_names: IceTrapNames,
    /// Which dungeon doors swap.
    pub dungeon_entrances: DungeonEntrances,
    /// Whether the boss doors swap rooms.
    pub boss_entrances: BossEntrances,
    /// When Jabu-Jabu waits in the adult fountain.
    pub adult_jabu: AdultJabu,
    /// The checks the player's exclusion list names, by hash: each dealt
    /// one holds filler only (`generate::exclude`).
    pub excluded: BTreeSet<u64>,
    /// The seed, for what's rolled while writing.
    pub seed: u64,
    /// Each priced check's price an Archipelago seed file carries, which
    /// its world rolled and its rules read. Empty for our own seeds.
    pub carried_prices: crate::prices::Carried,
    /// Link's age on a new file, random already rolled.
    pub age: Era,
    /// Whether `age` was rolled.
    pub random_age: bool,
    /// What caps Bombchus.
    pub bombchus: Bombchus,
    /// Which enemy stands at each enemy placement.
    pub enemies: Enemies,
    /// How Shuffled enemies weigh the kinds they draw.
    pub enemy_odds: EnemyOdds,
    /// Where the dogs are.
    pub dogs: super::Dogs,
    /// Where each moved dog is, when a seed's report says it. Empty, they're
    /// drawn from the seed.
    pub kept_dogs: crate::dogs::Spots,
    /// How hard Link is hit, and how tough and fast enemies are.
    pub difficulty: Difficulty,
    /// How many cuccos Anju wants in her pen, when not all of them.
    pub anju_cuccos: Option<i32>,
    /// How many Big Poes the Poe collector's last check takes, when not the
    /// game's.
    pub big_poes: Option<i32>,
    /// How fast Link moves in the Bunny Hood.
    pub bunny_hood: Percent,
    /// Triforce Hunt's pieces, when it's the win condition.
    pub hunt: Option<Hunt>,
    /// Whether Link wins by finding every dog.
    pub dog_hunt: bool,
    /// What raises the rainbow bridge.
    pub bridge: Bridge,
    /// The bridge's goal with Custom (`bridge-goal`).
    pub bridge_custom: String,
    /// How Link gets Ganon's Castle's boss key.
    pub ganons_boss_key: GanonsBossKey,
    /// The key's goal with Custom (`ganons-boss-key-goal`).
    pub key_custom: String,
    /// Whether Ganon's trials stand or start done.
    pub trials: Trials,
    /// How many stay up with Set Number (`ganons-trials-count`).
    pub trial_count: i32,
    /// What a gossip stone tells Link, if anything.
    pub stone_hints: StoneHints,
    /// Which checks the stones' item hints are drawn from.
    pub hint_distribution: HintDistribution,
    /// How closely they say where an item is.
    pub hint_clarity: HintClarity,
    /// How many of the stones name a barren area instead of an item.
    pub barren_hints: usize,
    /// How many of the stones say where a shuffled way leads.
    pub entrance_hints: usize,
    pub logic: Logic,
    /// Every toggle that's on, by id, for rules that read settings.
    pub on: Words,
    /// Where a new game starts, as `MAP/SPOT`, instead of Link's house.
    pub spawn: Option<String>,
    /// Placement fields set by hand for a test, as `HASH.PATH=VALUE`.
    pub fields: Vec<String>,
    /// Pouch items a new game is handed, by actor, beyond `start`.
    pub give: Vec<ItemName>,
    /// Quest steps the opening moves on, as `(challenge, step)`.
    pub progress: Vec<(String, String)>,
    /// Ints the seed adds, at 0 and kept in the save.
    pub ints: Vec<String>,
    /// The items a chest grows for when its size matches its contents:
    /// what logic needs, or with no logic what isn't junk. Set once the
    /// items are placed (`ice_traps::wanted`).
    pub major: BTreeSet<ItemName>,
    /// The code patch leaves the − menu's Randomizer tab out.
    pub no_randomizer_tab: bool,
}

/// What a [`DoorOfTime::Closed`] door asks of the Song of Time, once Link has
/// the moat's gifts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DoorSong {
    /// Played at the altar, on the Ocarina of Time, as the game has it.
    Played,
    /// Held, and never played.
    #[default]
    Held,
    /// Nothing.
    Unasked,
}

impl NewGame {
    pub fn door_song(&self) -> DoorSong {
        match (self.boss_moat, self.songless_door) {
            (true, _) => DoorSong::Played,
            (false, true) => DoorSong::Unasked,
            (false, false) => DoorSong::Held,
        }
    }

    /// The enemy families Shuffled draws, by id ([`ENEMY_KINDS`]).
    pub fn enemy_kinds(&self) -> Vec<Setting> {
        let kinds = ENEMY_KINDS.map(|(id, _)| id).into_iter();
        kinds.filter(|&id| self.on.has(At::On(id))).collect()
    }

    /// What `prices`' checks ask on this seed.
    pub fn asking(&self, prices: crate::prices::Prices) -> crate::prices::Asking {
        crate::prices::Asking {
            prices,
            seed: self.seed,
            carried: self.carried_prices.clone(),
        }
    }

    /// Ganon's trials that start cleared ([`Trials::down`]). It reads
    /// `seed`, so ask once that's set.
    pub fn trials_down(&self) -> Vec<Trial> {
        self.trials.down(self.trial_count, self.seed)
    }

    /// Whether Link can warp back to his start ([`Setting::ReturnToStart`]).
    pub fn returns(&self) -> bool {
        self.on.has(Setting::ReturnToStart)
    }

    /// Whether each small key lands inside its own dungeon.
    pub fn keys_inside(&self) -> bool {
        self.keys == DungeonKeys::OwnDungeon && !self.vanilla
    }

    /// Whether the Water Temple and the Spirit Temple each get a spare
    /// small key ([`Setting::SpareSmallKeys`]): only where small keys can
    /// come one at a time, as the row waits on.
    pub fn spare_keys(&self) -> bool {
        let singles = self.keys.copies() && self.key_rings != KeyRings::On;
        self.on.has(Setting::SpareSmallKeys) && singles && !self.vanilla
    }

    /// The goal that wins the seed, in the goals' words. `None`: Link wins
    /// by beating Ganon.
    pub fn win(&self) -> Option<String> {
        let dogs = self.dog_hunt.then(|| crate::dogs::HUNTED.to_owned());
        self.hunt.map(Hunt::text).or(dogs)
    }

    /// Whether the save keeps which dogs Link has found.
    pub fn finds_dogs(&self) -> bool {
        let souls = self.on.has(Setting::DogSouls);
        self.dog_hunt || souls || self.dogs != super::Dogs::Vanilla
    }

    /// Whether dogs moved anywhere can be in dungeons
    /// ([`Setting::DogsInDungeons`]).
    pub fn dogs_in_dungeons(&self) -> bool {
        self.dogs == super::Dogs::Anywhere && self.on.has(Setting::DogsInDungeons)
    }

    /// Whether a seed fills with logic: items shuffle and logic is on.
    /// Otherwise items stay put or scatter at random.
    pub fn fills(&self) -> bool {
        self.logic == Logic::Glitchless && !self.vanilla
    }

    /// A test's new game: the defaults, with key rings and the boss keys
    /// shuffled.
    #[cfg(any(test, feature = "fixture"))]
    pub fn rings() -> Self {
        Self {
            keys: DungeonKeys::Anywhere,
            key_rings: KeyRings::On,
            boss_keys: BossKeys::Anywhere,
            ..Self::default()
        }
    }

    /// Fit the start to `pouch`, the seed's own table (`inventory::seeded`),
    /// and mark what it then holds, as [`Start::settle`] says. Returns what
    /// came down.
    pub fn settle_start(&mut self, pouch: &crate::pouch::Pouch) -> Vec<String> {
        let notes = self.start.settle(pouch);
        for d in self.start.defaults() {
            if !self.defaults.contains(&d) {
                self.defaults.push(d);
            }
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shuffled_ability_is_found_not_handed_over() {
        let on = |id: Setting| Settings::from([(id, true.into())]);
        let game = NewGame::from_settings(&on(Setting::ShuffleLift)).unwrap();
        assert!(!game.give.contains(crate::known::ours::name::POWER_BRACELET));
        assert_eq!(game.give.len(), 2);
    }

    /// Every seed fills with logic unless logic is off. A default seed has
    /// no check to fill, so every item stays where it always is.
    #[test]
    fn every_seed_fills_unless_logic_is_off() {
        let of = |settings: &Settings| NewGame::from_settings(settings).unwrap().fills();
        assert!(of(&Settings::new()));
        let mut randomizer = super::super::favorites::randomizer();
        assert!(of(&randomizer));
        randomizer.set(Setting::Logic, Logic::NoLogic);
        assert!(!of(&randomizer));
    }
}
