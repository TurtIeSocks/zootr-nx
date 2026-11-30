//! The export's names for places, items and locations, all ours.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use super::unique_free;
use crate::ap::names;
use crate::ap::seed::Seed;
use crate::rules::vocab;
use crate::world::Era;

/// Names for the export: places, items and locations, all ours.
pub(in crate::ap) struct Namer {
    places: Vec<String>,
    progressive: bool,
    locations: BTreeMap<u64, String>,
}

impl Namer {
    pub(super) fn new(romfs: &Romfs, seeds: &[&Seed]) -> Result<Self> {
        let seed = seeds[0];
        // A node's name: its place word, with the era where the word lacks
        // one at its end, `kakariko-village-adult-alternative-adult`.
        let named = |node: &str, era: Era| match vocab::place_word(node) {
            Some(w) if w.ends_with("-child") || w.ends_with("-adult") => w.to_owned(),
            Some(w) => format!("{w}-{era}"),
            None => format!("place-{:08x}-{era}", crate::known::hash(node) >> 32),
        };
        let places = (seed.world.places.iter())
            .map(|(node, era)| match crate::logic::regions::split(node) {
                // An overworld region, `{node}#{region}`: the region, then
                // its copy's era and kind, `gerudo-valley-fortress-side-adult`.
                Some((node, region)) => {
                    let name = named(node, *era);
                    let copy = (name.find("-adult").or_else(|| name.find("-child")))
                        .map_or(name.as_str(), |at| &name[at..]);
                    format!("{region}{copy}")
                }
                None => named(node, *era),
            })
            .collect();
        Ok(Self {
            places,
            progressive: seed.dealt.new_game.progressive,
            locations: names::locations(romfs, &unique_free(seeds))?,
        })
    }

    pub fn place(&self, i: usize) -> String {
        self.places[i].clone()
    }

    /// Where a warp song leaves from: anywhere Link has been at that age.
    pub(super) fn hub(era: Era) -> String {
        format!("anywhere-{era}")
    }

    pub fn item(&self, actor: &str) -> Result<&'static str> {
        self.item_in(actor, None)
    }

    /// Whether the base has progressive items on.
    pub fn progressive(&self) -> bool {
        self.progressive
    }

    /// `actor`'s name in `form` (progressive items on or off), the base's
    /// without one.
    pub fn item_in(&self, actor: &str, form: Option<bool>) -> Result<&'static str> {
        names::item(actor, form.unwrap_or(self.progressive))
    }

    pub fn location(&self, hash: u64) -> Result<&str> {
        let name = self.locations.get(&hash).map(String::as_str);
        name.with_context(|| format!("no name for check {hash}"))
    }
}
