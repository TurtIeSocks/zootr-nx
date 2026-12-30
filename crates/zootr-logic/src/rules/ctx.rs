//! What a seed's rules resolve against: its toggles, lines and rolls.

use std::sync::Arc;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::Need;
use super::opened::Opened;
use super::rooms::{Place, place_of};
use crate::entrances::{Entrances, Shuffle, Spawns, Start, Warps};
use crate::holders::enemies::{Defeats, Draw, Dump};
use crate::keys::KeyModes;
use crate::settings::{
    AdultJabu, At, DoorSong, DungeonKeys, Id, KeyRings, NewGame, Setting, SilverModes, Trial,
    Words, value_word,
};
use crate::world::Era;
use zootr_game::worded::Worded;
use zootr_ids::dogs::Spots;

/// What a seed's rules resolve against.
#[derive(Clone)]
pub struct Ctx {
    pub progressive: bool,
    /// The levels the seed's upgrade lines hold.
    pub lines: crate::progressive::Lines,
    /// Toggles that are on.
    pub on: Words,
    /// The seed prices roll on.
    pub seed: u64,
    /// What each seller's checks ask, rolled from `seed`.
    pub prices: crate::prices::Pricing,
    /// The prices an Archipelago seed file carries, asked before any roll.
    pub carried: crate::prices::Carried,
    /// Whether each player's world rolls the prices: a priced check's
    /// wallet is a word naming its price's tier. Only the export sets it.
    pub carried_prices: bool,
    /// How each dungeon's keys are dealt: as copies, logic asks for them.
    pub keys: crate::keys::KeyModes,
    /// Toggles left open, each a [`Need::Setting`] instead of always or
    /// never. Only the Archipelago export opens any.
    pub open: Words,
    /// Where each dungeon door leads, while dungeon entrances shuffle.
    pub entrances: Option<Entrances>,
    /// Link's age on a new file.
    pub age: Era,
    /// Where each age starts, and where Warp (N64) takes it.
    pub spawns: Spawns,
    /// Where each warp song and owl lands, those that shuffle.
    pub warps: Warps,
    /// Starts, each with its age, the world says where each lands
    /// ([`crate::logic::Starts::landings`]). Only the export asks.
    pub landing: Vec<(Era, Start)>,
    /// When Jabu-Jabu waits in the adult fountain, read by the word
    /// `adult-jabu-jabu`.
    pub adult_jabu: AdultJabu,
    /// Whether this is a randomizer, read by the word `randomizer`.
    pub randomized: bool,
    /// What a Closed Door of Time asks of its song, read by the words
    /// `door-song-played`, `door-song-held` and `door-song-unasked`.
    pub door_song: DoorSong,
    /// What raises the rainbow bridge, as goal text, read by the word
    /// `rainbow-bridge`. `None` stands open.
    pub bridge: Option<String>,
    /// The win's goal with a hunt, as goal text. `None`: Link wins
    /// in Ganondorf's stage.
    pub win: Option<String>,
    /// The goal that gives Ganon's Boss Key, read by `ganons-boss-key`.
    /// `None`: the key comes as keys do.
    pub ganon_goal: Option<String>,
    /// How the silver rupees are dealt, read by the words `silver:<slug>`.
    pub silver: SilverModes,
    /// Ganon's trials that start cleared, read by the words
    /// `trial-down:<trial>`.
    pub trials_down: Vec<Trial>,
    /// What the seed's enemy draw reads.
    pub draw: Draw,
    /// Where each dog that can be anywhere is ([`crate::dog_spots::roaming`]).
    pub dogs: Spots,
    /// Whether Link wins by finding every dog, so logic finds each one.
    pub dog_hunt: bool,
    /// The kinds the draw left standing, read by `defeat`. Unread, as a
    /// tool or the load check has it, `defeat` is always met: a world
    /// ([`crate::logic::World::from_data`]) reads them before it resolves.
    pub defeats: Option<Arc<Defeats>>,
    /// The level the water stands at, in a place with `[water]`: what
    /// `water:<level>` reads. Logic sets it for each level's copy of a
    /// part; elsewhere it's `None`, and every `water:` word is unmet.
    pub water: Option<String>,
    /// The words opened so far, in a ctx that remembers
    /// ([`Ctx::remembering`]).
    pub opened: Opened,
}

impl Ctx {
    /// This, with the water standing at `level`.
    pub fn at_water(&self, level: Option<&str>) -> Self {
        Self {
            water: level.map(str::to_owned),
            opened: self.opened.shared(),
            ..self.clone()
        }
    }

    /// This, opening each word once: for a read of many rules by one book,
    /// or by copies of it that differ in their keys files alone.
    pub fn remembering(&self) -> Self {
        Self {
            opened: Opened::new(),
            ..self.clone()
        }
    }

    /// This at each water level of the place in `places` that holds the
    /// map `node`, as logic resolves a rule at each level's copy of a
    /// part; this alone where the place has no water levels.
    pub fn at_levels(&self, places: &[Place], node: &str) -> Vec<Self> {
        match place_of(places, node).and_then(|p| p.water.as_ref()) {
            Some(w) => (w.levels.iter()).map(|l| self.at_water(Some(l))).collect(),
            None => vec![self.clone()],
        }
    }

    /// Toggle `id`: met when on, unmet when off, left to the player when
    /// open.
    pub fn setting(&self, id: Setting) -> Need {
        self.at(id)
    }

    /// [`Self::word`] for a toggle, or a choice at one of its picks.
    pub fn at(&self, at: impl Into<At>) -> Need {
        self.word(&at.into().word())
    }

    /// [`Self::setting`] for a word a rule reads: a toggle's id, or a
    /// setting's value as `id=value`.
    pub fn word(&self, id: &str) -> Need {
        if self.open.contains(id) {
            Need::Setting(id.into())
        } else if self.on.contains(id) {
            Need::Always
        } else {
            Need::Never
        }
    }

    /// What the rules read as on `new_game`, its doors leading where
    /// `entrances` says.
    pub fn new(new_game: &NewGame, entrances: &Entrances) -> Self {
        Self {
            progressive: new_game.on.has(Setting::ProgressiveItems),
            lines: crate::progressive::Lines::of(new_game),
            on: crate::settings::valued(&new_game.on),
            seed: new_game.seed,
            prices: new_game.prices,
            carried: new_game.carried_prices.clone(),
            carried_prices: false,
            keys: KeyModes::of(new_game),
            open: Words::default(),
            entrances: Shuffle::of(new_game).any().then(|| entrances.clone()),
            age: new_game.age,
            spawns: entrances.spawns.clone(),
            warps: entrances.warps.clone(),
            landing: Vec::new(),
            adult_jabu: new_game.adult_jabu,
            randomized: new_game.randomized,
            door_song: new_game.door_song(),
            bridge: (new_game.bridge).need_text(&new_game.bridge_custom, new_game.seed),
            win: new_game.win(),
            ganon_goal: (new_game.ganons_boss_key).goal_text(&new_game.key_custom, new_game.seed),
            silver: SilverModes::of(new_game),
            trials_down: new_game.trials_down(),
            draw: Draw::of(new_game),
            dogs: crate::dog_spots::roaming(new_game),
            dog_hunt: new_game.dog_hunt,
            defeats: None,
            water: None,
            opened: Opened::default(),
        }
    }

    /// [`Self::new`] before the seed rolls: each shuffled door leads
    /// nowhere, and Link starts and lands where the game has him.
    pub fn unrolled(new_game: &NewGame) -> Self {
        Self::new(new_game, &Entrances::default())
    }

    /// Progressive items and every toggle off: what the load check
    /// resolves each rule against.
    pub fn for_checks() -> Self {
        Self {
            progressive: true,
            lines: Default::default(),
            on: Words::default(),
            seed: 0,
            prices: Default::default(),
            carried: Default::default(),
            carried_prices: false,
            keys: crate::keys::KeyModes::roll(DungeonKeys::Vanilla, KeyRings::Off, 0),
            open: Words::default(),
            entrances: None,
            age: Era::Child,
            spawns: Spawns::default(),
            warps: Warps::default(),
            landing: Vec::new(),
            adult_jabu: AdultJabu::Off,
            randomized: true,
            door_song: DoorSong::Held,
            bridge: None,
            win: None,
            ganon_goal: None,
            silver: SilverModes::default(),
            trials_down: Vec::new(),
            draw: Draw::default(),
            dogs: Spots::default(),
            dog_hunt: false,
            defeats: None,
            water: None,
            opened: Opened::default(),
        }
    }

    /// What `form` needs with the seed's progressive items, or with the
    /// setting left open, either form behind its own word: one id names a
    /// level's items each way (`rules::item`), and the export's world
    /// has to hold both.
    pub fn progressive(&self, form: impl Fn(bool) -> Result<Need>) -> Result<Need> {
        self.either(Setting::ProgressiveItems, self.progressive, form)
    }

    /// What `form` needs with toggle `id` as the seed has it (`on`), or
    /// with it left open, either form behind its own word.
    fn either(&self, id: Setting, on: bool, form: impl Fn(bool) -> Result<Need>) -> Result<Need> {
        if !self.open.has(id) {
            return form(on);
        }
        let (on, off) = (form(true)?, form(false)?);
        if on == off {
            return Ok(on);
        }
        Ok(Need::Any(vec![
            Need::All(vec![self.setting(id), on]),
            Need::All(vec![self.at(At::Off(id)), off]),
        ]))
    }

    /// With choice `id` left open (only the Archipelago export opens any),
    /// each open value's `ask` behind its own word, so the need is the same
    /// whichever value a seed picks. `None` with none open: the caller asks
    /// the seed's own value.
    pub fn each_open<T: Worded>(&self, id: impl Into<Id>, ask: impl Fn(T) -> Need) -> Option<Need> {
        let open = self.try_each_open(id, |value| Ok(Some(ask(value))));
        open.expect("asks that can't fail")
    }

    /// [`Self::each_open`] with asks that can fail, or skip a value
    /// (`None`) that never reaches logic.
    pub fn try_each_open<T: Worded>(
        &self,
        id: impl Into<Id>,
        ask: impl Fn(T) -> Result<Option<Need>>,
    ) -> Result<Option<Need>> {
        let id = id.into();
        let mut forms = Vec::new();
        for &value in T::ALL {
            let word = value_word(id, value.word());
            if !self.open.contains(&word) {
                continue;
            }
            forms.extend(ask(value)?.map(|ask| match ask {
                Need::Always => Need::Setting(word),
                ask => Need::All(vec![Need::Setting(word), ask]),
            }));
        }
        Ok((!forms.is_empty()).then_some(Need::Any(forms)))
    }

    /// A seller's `prices` on this seed.
    pub fn prices_on(&self, prices: crate::prices::Prices) -> crate::prices::Asking {
        crate::prices::Asking {
            prices,
            seed: self.seed,
            carried: self.carried.clone(),
        }
    }

    /// This ctx with the kinds its draw leaves standing, for `defeat` to
    /// ask what beats them; `None` when it has them already.
    pub fn with_defeats(&self, romfs: &Romfs) -> Result<Option<Self>> {
        if self.defeats.is_some() {
            return Ok(None);
        }
        let defeats = Defeats::new(Dump::of(romfs)?, &self.draw);
        Ok(Some(Self {
            defeats: Some(Arc::new(defeats)),
            ..self.clone()
        }))
    }

    /// The wallet that holds `price` rupees, as the seed deals wallets.
    pub fn wallet(&self, price: i32) -> Result<Need> {
        let shuffled = self.on.has(Setting::ShuffleKokiriWallet);
        self.either(Setting::ShuffleKokiriWallet, shuffled, |kokiri| {
            self.progressive(|p| super::wallet::wallet(price, p, kokiri, self.lines))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Have;
    use super::super::tests::gift_of;
    use super::*;
    use crate::vocab::Item;

    /// Nayru's Great Fairy asks 300 rupees, past the Kokiri Wallet: an
    /// item set (`logic sample`) names the wallet that holds it by word.
    #[test]
    fn a_wallet_word_pays_the_dearest_great_fairy() {
        needs_names!();
        let nayru = gift_of("Great Fairy of Nayru");
        let rupees = crate::holders::gifts::offering(nayru.hash()).unwrap();
        let ctx = Ctx {
            progressive: true,
            ..Ctx::for_checks()
        };
        let pay = ctx.wallet(rupees).unwrap();
        assert!(!pay.met(&Have::default(), Era::Adult));
        for wallet in [Item::AdultsWallet, Item::GiantsWallet] {
            assert!(
                pay.met(&crate::rules::holding(&[wallet]), Era::Adult),
                "{wallet}"
            );
        }
    }
}
