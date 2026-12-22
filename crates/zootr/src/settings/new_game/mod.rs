//! What a seed's settings do to a new save: [`NewGame`], read from the
//! settings by id.

use super::choices::carried;
use super::*;
use crate::filler::Fillers;
use crate::packs::Packs;
use crate::world::Era;
use edits::choice_edits;

mod edits;
mod goals;
mod read;

/// How a new save starts: GameData default edits, the cutscenes skipped,
/// the chests and the starting items.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewGame {
    pub defaults: Vec<String>,
    pub skips: Skips,
    pub chest_size: ChestSize,
    /// A chest's look says what it holds (`chest_looks`).
    pub chest_looks: bool,
    /// Leave every check's item where it is: the CLI's `--vanilla`, and
    /// seeds from when Shuffle items was a setting.
    pub vanilla: bool,
    /// A randomizer, not a Vanilla+ game ([`super::randomized`]).
    pub randomized: bool,
    /// How much each ammo pack gives. The game's own in no randomizer.
    pub packs: Packs,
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
    /// Upgrade chests give their line's levels in order.
    pub progressive: bool,
    /// How the Door of Time opens.
    pub door: super::DoorOfTime,
    /// Which Business Scrubs are checks.
    pub scrubs: super::Scrubs,
    /// Whether the bean seller's first sale is a check.
    pub beans: Beans,
    /// Every soil is planted for Link: with the pack, or at the start when
    /// he starts with beans. Off while neither can be.
    pub plant_beans: bool,
    /// What each seller's checks ask: Shops & Merchants' price blocks.
    pub prices: crate::prices::Pricing,
    /// How many check slots each shop has: none with shopsanity off.
    pub shop_slots: Option<ShopSlots>,
    /// Each shop's count under Random, where the settings carry it.
    pub slot_parts: [Option<ShopSlots>; crate::shops::SHOPS.len()],
    /// Freestanding heart pieces are checks.
    pub freestanding: bool,
    /// Rupees, hearts and other pickups lying loose are checks.
    pub loose_items: bool,
    /// Gold Skulltulas' drops are checks.
    pub skulltulas: bool,
    /// Boss heart containers are checks.
    pub boss_hearts: bool,
    /// Pots are checks.
    pub pots: bool,
    /// Crates are checks.
    pub crates: bool,
    /// Small rocks are checks.
    pub rocks: bool,
    /// Grass shrubs are checks.
    pub grass: bool,
    /// Bushes are checks.
    pub bushes: bool,
    /// The trees that drop when bonked are checks.
    pub trees: bool,
    /// Beehives are checks.
    pub hives: bool,
    /// The butterflies that turn into fairies are checks.
    pub butterfly_fairies: bool,
    /// Each fairy lying in the world is a check.
    pub fairies: bool,
    /// Each cow gives a check for Epona's Song.
    pub cows: bool,
    /// Each readable sign gives a check the first time it's read.
    pub signs: bool,
    /// Each pond fish gives a check the first time Link lands it.
    pub fishsanity: bool,
    /// Where each dungeon's map and compass are. Unless vanilla, their
    /// chests are checks.
    pub maps: MapsCompasses,
    /// Where every dungeon's small keys are, and Ganon's Castle's boss
    /// key. Unless vanilla, their chests are checks.
    pub keys: DungeonKeys,
    /// Each dungeon's mode under Mixed, where the settings carry it
    /// ([`super::part`]) in place of the seed's roll.
    pub key_parts: [Option<crate::keys::KeyMode>; crate::keys::DUNGEONS.len()],
    /// Where the temples' boss keys are. Unless vanilla, their chests are
    /// checks.
    pub boss_keys: BossKeys,
    /// Where the thieves' keys are. Unless vanilla, the keys they carry
    /// are checks.
    pub fortress_keys: FortressKeys,
    /// Where the silver rupees are. Unless vanilla, their spots are checks.
    pub silver_rupees: SilverRupees,
    /// How the fortress carpenters start.
    pub gerudo_fortress: GerudoFortress,
    /// How much junk becomes ice traps.
    pub ice_traps: IceTraps,
    /// What a disguised trap is called on a shelf and in an offer.
    pub ice_trap_names: IceTrapNames,
    /// Which dungeon doors swap.
    pub dungeon_entrances: DungeonEntrances,
    /// The ways between overworld areas swap.
    pub overworld_entrances: bool,
    /// Whether the boss doors swap rooms.
    pub boss_entrances: BossEntrances,
    /// Whether the rooms' doors swap.
    pub interior_entrances: bool,
    /// Whether the grottos' holes and leaves swap.
    pub grotto_entrances: bool,
    /// Each age starts at a rolled arrival point, not Link's house or the
    /// Temple of Time.
    pub shuffle_spawns: bool,
    /// Each warp song lands at a rolled arrival point.
    pub shuffle_warp_songs: bool,
    /// Each of Kaepora Gaebora's rides lands at a rolled arrival point.
    pub shuffle_owl_drops: bool,
    /// Every shuffled kind of entrance in one pool.
    pub mixed_entrances: bool,
    /// Each shuffled entrance rolls on its own, not with its way back.
    pub decoupled_entrances: bool,
    /// When Jabu-Jabu waits in the adult fountain.
    pub adult_jabu: AdultJabu,
    /// Exits pinned by hand for a test, as `EXIT=TARGET` (a dungeon door
    /// by its dungeon's id).
    pub door_pins: Vec<String>,
    /// Each age's start an Archipelago seed carries, when starts shuffle.
    pub spawn_pins: Option<crate::entrances::SpawnPins>,
    /// Where each warp song and owl lands, from a seed's report replayed.
    pub warp_pins: Option<crate::entrances::Warps>,
    /// The checks the player's exclusion list names, by hash: each dealt
    /// one holds filler only (`generate::exclude`).
    pub excluded: BTreeSet<u64>,
    /// Where each exit leads, rolled with the seed.
    pub entrances: Entrances,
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
    /// The Small Nut Bag is in the pool, and nuts need a bag.
    pub shuffle_nut_bag: bool,
    /// The Small Stick Bag is in the pool, and sticks need a bag.
    pub shuffle_stick_bag: bool,
    /// The Kokiri Wallet is in the pool, and rupees need a wallet.
    pub shuffle_kokiri_wallet: bool,
    /// The Power Bracelet is in the pool, and lifting needs a bracelet.
    pub shuffle_lift: bool,
    /// The Bronze Scale is in the pool, and swimming needs a scale.
    pub shuffle_swim: bool,
    /// Roc's Feather is in the pool, and Link's jump needs it.
    pub shuffle_jump: bool,
    /// Any magic item turns the meter on, as in the game. Off, only the
    /// meter items do, and a Magic Meter is in the pool.
    pub shuffle_magic_meter: bool,
    /// Navi never talks on her own.
    pub quiet_navi: bool,
    /// Which enemy stands at each enemy placement.
    pub enemies: Enemies,
    /// How Shuffled enemies weigh the kinds they draw.
    pub enemy_odds: EnemyOdds,
    /// How hard Link is hit, and how tough and fast enemies are.
    pub difficulty: Difficulty,
    /// The enemy families Shuffled draws, by id
    /// ([`crate::enemies::shuffle::FAMILIES`]).
    pub enemy_kinds: Vec<&'static str>,
    /// How many cuccos Anju wants in her pen, when not all of them.
    pub anju_cuccos: Option<i32>,
    /// How many Big Poes the Poe collector's last check takes, when not the
    /// game's.
    pub big_poes: Option<i32>,
    /// Pond fish bite at once, tire at once and never get loose.
    pub fast_fishing: bool,
    /// How fast Link moves in the Bunny Hood.
    pub bunny_hood: Percent,
    /// Night-only Gold Skulltulas show by day too.
    pub day_skulltulas: bool,
    /// Breakables come back on every map load.
    pub breakables_respawn: bool,
    /// Triforce Hunt's pieces, when it's the win condition.
    pub hunt: Option<crate::hunt::Hunt>,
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
    pub on: BTreeSet<String>,
    /// Where a new game starts, as `MAP/SPOT`, instead of Link's house.
    pub spawn: Option<String>,
    /// A test course's ladder or gaps of blocks, built in the Iron Knuckle's
    /// arena.
    pub course: Option<crate::course::Course>,
    /// Placement fields set by hand for a test, as `HASH.PATH=VALUE`.
    pub fields: Vec<String>,
    /// Pouch items a new game is handed, by actor, beyond `start`.
    pub give: Vec<String>,
    /// Quest steps the opening moves on, as `(challenge, step)`.
    pub progress: Vec<(String, String)>,
    /// Ints the seed adds, at 0 and kept in the save.
    pub ints: Vec<String>,
    /// The items a chest grows for when its size matches its contents:
    /// what logic needs, or with no logic what isn't junk. Set once the
    /// items are placed (`ice_traps::wanted`).
    pub major: BTreeSet<String>,
    /// The copies standing in for other players' items, in an AP seed.
    pub foreign: Vec<crate::foreign::Foreign>,
    /// Every slot's name by number, in an AP seed, for received items'
    /// notices.
    pub players: std::collections::BTreeMap<u32, String>,
    /// The stones' hints AP picked, in an AP seed that has them: the seed
    /// picks none of its own.
    pub given_hints: Option<Vec<crate::hints::Hint>>,
    /// Where each item a dedicated hint asks for waits, in an AP seed: in
    /// any world, as AP placed it.
    pub given_dedicated: Option<Vec<crate::hints::Hint>>,
    /// The colors the seed paints.
    pub colors: crate::colors::Colors,
    /// The songs the seed plays.
    pub audio: crate::audio::Audio,
    /// The mods laid over the seed, top first.
    pub overlays: Vec<std::path::PathBuf>,
    /// Where its custom songs come from.
    pub music: crate::audio::custom::Sources,
    /// The code patch leaves the − menu's Randomizer tab out.
    pub no_randomizer_tab: bool,
}

impl NewGame {
    /// What `prices`' checks ask on this seed.
    pub fn asking(&self, prices: crate::prices::Prices) -> crate::prices::Asking {
        crate::prices::Pricing::carried(prices, self.seed, self.carried_prices.clone())
    }

    /// Whether Link can warp back to his start ([`super::RETURN_TO_START`]).
    pub fn returns(&self) -> bool {
        self.on.contains(super::RETURN_TO_START)
    }

    /// Whether a seed fills with logic: items shuffle and logic is on.
    /// Otherwise items stay put or scatter at random.
    pub fn fills(&self) -> bool {
        self.logic == Logic::Glitchless && !self.vanilla
    }

    /// A test's new game: the defaults, with key rings and the boss keys
    /// shuffled.
    #[cfg(test)]
    pub(crate) fn rings() -> Self {
        Self {
            keys: DungeonKeys::Rings,
            boss_keys: BossKeys::Shuffled,
            ..Self::default()
        }
    }

    /// How each dungeon's small keys come, `keys` read with the mixed roll
    /// done off `seed`. A pure function of the two, so a seed always deals
    /// the same keys and a door reroll can't shift them.
    pub fn key_modes(&self) -> crate::keys::KeyModes {
        let jailed = crate::carpenters::jailed_count(self.gerudo_fortress);
        crate::keys::KeyModes::roll(self.keys, self.seed)
            .with_parts(&self.key_parts)
            .with_bosses(self.boss_keys)
            .with_ganon_goal(self.ganons_boss_key.preset().is_some())
            .with_fortress(self.fortress_keys, jailed, self.seed)
    }

    /// Fit the start to `pouch`, the seed's own table (`Pouch::seeded`),
    /// and mark what it then holds, as [`Start::settle`] says. Returns what
    /// came down.
    pub fn settle_start(&mut self, pouch: &crate::inventory::Pouch) -> Vec<String> {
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

    /// What a randomizer's new game with no ability shuffled is handed:
    /// each ability's item.
    pub(super) fn unshuffled_abilities() -> Vec<String> {
        [
            crate::power_bracelet::BRACELET,
            crate::bronze_scale::SCALE,
            crate::rocs_feather::FEATHER,
        ]
        .map(|a| a.to_string())
        .to_vec()
    }

    #[test]
    fn a_shuffled_ability_is_found_not_handed_over() {
        let on = |id: &str| Settings::from([(id.into(), true.into())]);
        let game = NewGame::from_settings(&on(SHUFFLE_LIFT), &[]).unwrap();
        assert!(
            !game
                .give
                .contains(&crate::power_bracelet::BRACELET.to_string())
        );
        assert_eq!(game.give.len(), 2);
    }

    /// Every seed fills with logic unless logic is off. A default seed has
    /// no check to fill, so every item stays where it always is.
    #[test]
    fn every_seed_fills_unless_logic_is_off() {
        let of = |settings: &Settings| NewGame::from_settings(settings, &[]).unwrap().fills();
        assert!(of(&Settings::new()));
        let mut randomizer = super::super::favorites::randomizer();
        assert!(of(&randomizer));
        randomizer.insert(LOGIC.into(), choice_id(Logic::NoLogic).into());
        assert!(!of(&randomizer));
    }

    #[test]
    fn a_settled_start_marks_the_ammo_its_new_bags_hold() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let randomizer = super::super::favorites::randomizer();
        let mut new_game = NewGame::from_settings(&randomizer, &[]).unwrap();
        let nuts = format!("IsGet.{}=true", crate::known::item::DEKU_NUT);
        assert!(!new_game.defaults.contains(&nuts));
        let pouch = crate::inventory::Pouch::load(&romfs)
            .unwrap()
            .seeded(&new_game);
        new_game.settle_start(&pouch);
        assert!(new_game.start.holds(Item::NutBag));
        assert!(new_game.defaults.contains(&nuts), "{:?}", new_game.defaults);
        // With every setting off, the first nut brings its bag.
        let mut vanilla = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        let pouch = crate::inventory::Pouch::load(&romfs)
            .unwrap()
            .seeded(&vanilla);
        vanilla.settle_start(&pouch);
        assert_eq!(vanilla.start, Default::default());
        assert!(!vanilla.defaults.contains(&nuts), "{:?}", vanilla.defaults);
    }
}
