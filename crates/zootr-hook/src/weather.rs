//! The weather a player picks on the Randomizer page. The game reads it by
//! itself: each map's list of weathers asks the saved number.

/// What [`WEATHER`](crate::saved::WEATHER) holds, by its number. Saves hold
/// the number, so a new one goes last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Weather {
    /// The seed's own.
    Default,
    Clear,
    Cloudy,
    LightSnow,
    Snowstorm,
    Rain,
    Thunderstorm,
}

impl Weather {
    /// Each one a player picks over the seed's own.
    pub const PICKED: [Self; 6] = [
        Self::Clear,
        Self::Cloudy,
        Self::LightSnow,
        Self::Snowstorm,
        Self::Rain,
        Self::Thunderstorm,
    ];
}
