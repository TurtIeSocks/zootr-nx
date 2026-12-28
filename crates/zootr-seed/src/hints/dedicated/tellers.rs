//! Who tells each dedicated hint: one thing Link walks up to and hears, or
//! two that say the same (Zelda and the soldier, the diary in each age),
//! however many items it names. See
//! `docs/superpowers/specs/2026-12-28-every-hint-on-the-tracker-design.md`.

/// One teller. Its name is the key of its read Bool ([`super::super::read_flag`])
/// and of the seed's history, so it never changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Teller {
    pub name: &'static str,
    /// What the player calls it.
    pub title: &'static str,
}

macro_rules! tellers {
    ($($(#[$doc:meta])* $id:ident = $name:literal, $title:literal;)*) => {
        $($(#[$doc])* pub const $id: Teller = Teller { name: $name, title: $title };)*
        #[cfg(test)]
        pub const ALL: &[Teller] = &[$($id),*];
    };
}

tellers! {
    /// Both ages' diaries.
    DIARY = "dampes-diary", "Dampé's diary";
    TEN_TOKENS = "tokens-10", "Cursed son (10 tokens)";
    TWENTY_TOKENS = "tokens-20", "Cursed son (20 tokens)";
    THIRTY_TOKENS = "tokens-30", "Cursed son (30 tokens)";
    FORTY_TOKENS = "tokens-40", "Cursed son (40 tokens)";
    FIFTY_TOKENS = "tokens-50", "Cursed son (50 tokens)";
    HUNDRED_TOKENS = "tokens-100", "Cursed rich man (100 tokens)";
    ALTAR_CHILD = "altar-child", "Temple of Time altar (child)";
    ALTAR_ADULT = "altar-adult", "Temple of Time altar (adult)";
    SHEIK = "castle-sheik", "Sheik in Ganon's Castle";
    /// Zelda, then the wounded soldier once she has fled.
    OCARINA = "ocarina-of-time", "Zelda and the wounded soldier";
    MIDO = "mido", "Mido";
    BIGGORON = "biggoron", "Biggoron";
    MASK_SHOP = "mask-shop", "Mask Shop board";
    STONE_BIRD = "stone-bird", "Hyrule Castle stone bird";
    FOREST_TRIAL = "trial-forest", "Forest Trial's bars";
    FIRE_TRIAL = "trial-fire", "Fire Trial's bars";
    WATER_TRIAL = "trial-water", "Water Trial's bars";
    SPIRIT_TRIAL = "trial-spirit", "Spirit Trial's bars";
    SHADOW_TRIAL = "trial-shadow", "Shadow Trial's bars";
    LIGHT_TRIAL = "trial-light", "Light Trial's bars";
    FOREST_DOOR = "boss-door-forest", "Forest Temple's boss door";
    FIRE_DOOR = "boss-door-fire", "Fire Temple's boss door";
    WATER_DOOR = "boss-door-water", "Water Temple's boss door";
    SHADOW_DOOR = "boss-door-shadow", "Shadow Temple's boss door";
    SPIRIT_DOOR = "boss-door-spirit", "Spirit Temple's boss door";
    CASTLE_DOOR = "boss-door-castle", "Ganon's Castle's boss door";
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::SPECS;
    use super::*;

    /// Each teller tells some line, and no two share a name or a title.
    #[test]
    fn each_teller_is_its_own_and_tells_a_line() {
        let by = || SPECS.iter().flat_map(|s| s.lines).map(|l| l.by);
        let set = |of: fn(&Teller) -> &'static str| ALL.iter().map(of).collect::<BTreeSet<_>>();
        assert_eq!(set(|t| t.name), by().map(|t| t.name).collect());
        assert_eq!(set(|t| t.name).len(), ALL.len());
        assert_eq!(set(|t| t.title).len(), ALL.len());
        assert_eq!(ALL.len(), 27);
    }
}
