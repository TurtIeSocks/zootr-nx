//! What a seed's rules resolve against: its toggles, lines and rolls.

use std::collections::BTreeSet;
use std::sync::Arc;

use anyhow::Result;
use clap::ValueEnum;
use ounce_formats::Romfs;

use super::Need;
use super::rooms::{Place, place_of};
use crate::enemies::shuffle::{Defeats, Draw, Dump};
use crate::entrances::{Entrances, Shuffle, Spawns};
use crate::settings::{
    AdultJabu, DungeonKeys, NewGame, PROGRESSIVE, SHUFFLE_KOKIRI_WALLET, SilverRupees, choice_id,
    value_word,
};
use crate::world::Era;

/// What a seed's rules resolve against.
#[derive(Clone)]
pub struct Ctx {
    pub progressive: bool,
    /// The levels the seed's upgrade lines hold.
    pub lines: crate::progressive::Lines,
    /// Toggles that are on.
    pub on: BTreeSet<String>,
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
    pub open: BTreeSet<String>,
    /// Where each dungeon door leads, while dungeon entrances shuffle.
    pub entrances: Option<Entrances>,
    /// Link's age on a new file.
    pub age: Era,
    /// Where each age starts, and where Warp (N64) takes it.
    pub spawns: Spawns,
    /// Starts (age, map, spot) the world says where each lands
    /// ([`crate::logic::Starts::landings`]). Only the export asks.
    pub landing: Vec<(Era, String, String)>,
    /// When Jabu-Jabu waits in the adult fountain, read by the word
    /// `adult-jabu-jabu`.
    pub adult_jabu: AdultJabu,
    /// How the silver rupees are dealt, read by the words `silver:<slug>`.
    pub silver: SilverRupees,
    /// What the seed's enemy draw reads.
    pub draw: Draw,
    /// The kinds the draw left standing, read by `defeat`. Unread, as a
    /// tool or the load check has it, `defeat` is always met: a world
    /// ([`crate::logic::World::from_data`]) reads them before it resolves.
    pub defeats: Option<Arc<Defeats>>,
    /// The level the water stands at, in a place with `[water]`: what
    /// `water:<level>` reads. Logic sets it for each level's copy of a
    /// part; elsewhere it's `None`, and every `water:` word is unmet.
    pub water: Option<String>,
}

impl Ctx {
    /// Toggle `id`: met when on, unmet when off, left to the player when
    /// open.
    /// This, with the water standing at `level`.
    pub fn at_water(&self, level: Option<&str>) -> Self {
        Self {
            water: level.map(str::to_owned),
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

    pub fn setting(&self, id: &str) -> Need {
        if self.open.contains(id) {
            Need::Setting(id.into())
        } else if self.on.contains(id) {
            Need::Always
        } else {
            Need::Never
        }
    }

    pub fn new(new_game: &NewGame) -> Self {
        Self {
            progressive: new_game.progressive,
            lines: crate::progressive::Lines::of(new_game),
            on: crate::settings::valued(&new_game.on),
            seed: new_game.seed,
            prices: new_game.prices,
            carried: new_game.carried_prices.clone(),
            carried_prices: false,
            keys: new_game.key_modes(),
            open: BTreeSet::new(),
            entrances: Shuffle::of(new_game)
                .any()
                .then(|| new_game.entrances.clone()),
            age: new_game.age,
            spawns: new_game.entrances.spawns.clone(),
            landing: Vec::new(),
            adult_jabu: new_game.adult_jabu,
            silver: new_game.silver_rupees,
            draw: Draw::of(new_game),
            defeats: None,
            water: None,
        }
    }

    /// Progressive items and every toggle off: what the load check
    /// resolves each rule against.
    pub fn for_checks() -> Self {
        Self {
            progressive: true,
            lines: Default::default(),
            on: BTreeSet::new(),
            seed: 0,
            prices: Default::default(),
            carried: Default::default(),
            carried_prices: false,
            keys: crate::keys::KeyModes::roll(DungeonKeys::Vanilla, 0),
            open: BTreeSet::new(),
            entrances: None,
            age: Era::Child,
            spawns: Spawns::default(),
            landing: Vec::new(),
            adult_jabu: AdultJabu::Off,
            silver: SilverRupees::Vanilla,
            draw: Draw::default(),
            defeats: None,
            water: None,
        }
    }

    /// What `form` needs with the seed's progressive items, or with the
    /// setting left open, either form behind its own word: one id names a
    /// level's items each way (`rules::item`), and the export's world
    /// has to hold both.
    pub fn progressive(&self, form: impl Fn(bool) -> Result<Need>) -> Result<Need> {
        self.either(PROGRESSIVE, self.progressive, form)
    }

    /// What `form` needs with toggle `id` as the seed has it (`on`), or
    /// with it left open, either form behind its own word.
    fn either(&self, id: &str, on: bool, form: impl Fn(bool) -> Result<Need>) -> Result<Need> {
        if !self.open.contains(id) {
            return form(on);
        }
        let (on, off) = (form(true)?, form(false)?);
        if on == off {
            return Ok(on);
        }
        Ok(Need::Any(vec![
            Need::All(vec![self.setting(id), on]),
            Need::All(vec![self.setting(&value_word(id, "off")), off]),
        ]))
    }

    /// With choice `id` left open (only the Archipelago export opens any),
    /// each open value's `ask` behind its own word, so the need is the same
    /// whichever value a seed picks. `None` with none open: the caller asks
    /// the seed's own value.
    pub fn each_open<T: ValueEnum + Copy>(
        &self,
        id: &str,
        ask: impl Fn(T) -> Need,
    ) -> Option<Need> {
        let forms: Vec<Need> = (T::value_variants().iter().copied())
            .filter_map(|value| {
                let word = value_word(id, &choice_id(value));
                self.open.contains(&word).then(|| match ask(value) {
                    Need::Always => Need::Setting(word),
                    ask => Need::All(vec![Need::Setting(word), ask]),
                })
            })
            .collect();
        (!forms.is_empty()).then_some(Need::Any(forms))
    }

    /// A seller's `prices` on this seed.
    pub fn prices_on(&self, prices: crate::prices::Prices) -> crate::prices::Asking {
        crate::prices::Pricing::carried(prices, self.seed, self.carried.clone())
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
        let shuffled = self.on.contains(SHUFFLE_KOKIRI_WALLET);
        self.either(SHUFFLE_KOKIRI_WALLET, shuffled, |kokiri| {
            self.progressive(|p| crate::shops::wallet(price, p, kokiri, self.lines))
        })
    }
}
