//! What dungeons' maps, compasses and keys are, in the Dungeons section's
//! order: the maps and compasses, the small keys, whether they come as a ring,
//! how each dungeon's roll comes, the temples' boss keys, and the Fortress's.

use crate::settings::picks;

picks! {
    /// Where each dungeon's map and compass are: in the chest that held them,
    /// held from the start, or shuffled to the checks of their own dungeon, of
    /// any dungeon, outside every dungeon, or anywhere.
    MapsCompasses for Setting::MapsCompasses {
        /// In the chest that held them, as in the game
        #[default]
        Vanilla = "vanilla": DungeonKeys::Vanilla.label();
        /// Held from the start, so the chests that held them are checks
        Start = "start": DungeonKeys::Start.label();
        /// Each at a check in its own dungeon
        OwnDungeon = "own-dungeon": "Own Dungeon";
        /// Each at a check in any dungeon
        AnyDungeon = "any-dungeon": "Any Dungeon";
        /// Each at a check outside every dungeon
        Overworld = "overworld": "Overworld";
        /// Each at any check
        Anywhere = "anywhere": "Anywhere";
    }
}

impl MapsCompasses {
    /// Whether the chests that held the maps and compasses are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether Link holds every map and compass from the start, so no copy
    /// is dealt.
    pub fn held(self) -> bool {
        self == Self::Start
    }

    /// Whether the copies are dealt from the pool: the four shuffled picks.
    /// Their actors, lines and flag sets are written only for these.
    pub fn dealt(self) -> bool {
        self.moved() && !self.held()
    }

    /// Whether the pick names a region each copy must land in. Those copies
    /// can't wait behind the filler that may go anywhere.
    pub fn pinned(self) -> bool {
        matches!(self, Self::OwnDungeon | Self::AnyDungeon | Self::Overworld)
    }
}

picks! {
    /// Where a dungeon's small keys are: in their chests, held from the
    /// start, or shuffled. Whether a shuffled dungeon's come as a ring is
    /// [`KeyRings`]'s.
    DungeonKeys for Setting::Keys {
        /// Found in their chests, as in the game
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Held from the start, so the chests that held them are checks
        Start = "start": "Start with them";
        /// Each at a check in its own dungeon
        OwnDungeon = "own-dungeon": MapsCompasses::OwnDungeon.label();
        /// Each at any check
        Anywhere = "anywhere": MapsCompasses::Anywhere.label();
    }
}

impl DungeonKeys {
    /// Whether the chests that held keys are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether small keys come as copies the hook credits to their own
    /// dungeon.
    pub fn copies(self) -> bool {
        matches!(self, Self::OwnDungeon | Self::Anywhere)
    }

    /// This pick with no key held to its own dungeon.
    pub fn freed(self) -> Self {
        match self {
            Self::OwnDungeon => Self::Anywhere,
            pick => pick,
        }
    }
}

picks! {
    /// Whether a dungeon's shuffled small keys come as one ring.
    KeyRings for Setting::KeyRings {
        /// Each small key on its own
        #[default]
        Off = "off": "Off";
        /// Each dungeon's small keys as one ring
        On = "on": "On";
        /// Each dungeon rolls its own from the seed: a ring, or its keys one
        /// by one
        Random = "random": "Random";
    }
}

/// The dungeons with small keys.
pub const KEYED: usize = 8;

picks! {
    /// How one dungeon's small keys come: as its ring, or one key at a time.
    KeyMode {
        /// One copy, which fills the dungeon's counter at once
        Rings = "rings";
        /// One copy for each key, each adding one to the counter. Keys left in
        /// their chests or held from the start ask the same counts.
        #[default]
        Singles = "singles";
    }
}

impl KeyMode {
    /// How many copies `keys` stands for: one ring, or that many keys.
    pub fn count(self, keys: u32) -> u32 {
        match self {
            Self::Rings => 1,
            Self::Singles => keys,
        }
    }

    /// A roll between the two, each as likely.
    pub fn flip(rng: &mut crate::rng::Rng) -> Self {
        match rng.below(2) {
            0 => Self::Rings,
            _ => Self::Singles,
        }
    }
}

picks! {
    /// Where the temples' boss keys are: as [`DungeonKeys`], or on their
    /// dungeons' key rings.
    BossKeys for Setting::BossKeys {
        /// Found in their chests, as in the game
        #[default]
        Vanilla = "vanilla": DungeonKeys::Vanilla.label();
        /// Held from the start, so the chests that held them are checks
        Start = "start": DungeonKeys::Start.label();
        /// Each at a check in its own dungeon
        OwnDungeon = "own-dungeon": DungeonKeys::OwnDungeon.label();
        /// Each at any check
        Anywhere = "anywhere": DungeonKeys::Anywhere.label();
        /// Each on its dungeon's key ring. A dungeon whose small keys come one
        /// at a time has no ring, so its boss key lands where they do
        /// ([`crate::keys::KeyModes::boss`])
        Rings = "rings": "On Keyrings";
    }
}

impl BossKeys {
    /// Where a boss key that goes with the small keys is: Ganon's Castle's,
    /// and every one in settings saved before this one.
    pub fn following(keys: DungeonKeys) -> Self {
        match keys {
            DungeonKeys::Vanilla => Self::Vanilla,
            DungeonKeys::Start => Self::Start,
            DungeonKeys::OwnDungeon => Self::OwnDungeon,
            DungeonKeys::Anywhere => Self::Anywhere,
        }
    }

    /// Whether each comes as a copy of its own, dealt to a check.
    pub fn copies(self) -> bool {
        matches!(self, Self::OwnDungeon | Self::Anywhere)
    }

    /// This pick with no key held to its own dungeon.
    pub fn freed(self) -> Self {
        match self {
            Self::OwnDungeon => Self::Anywhere,
            pick => pick,
        }
    }

    /// Whether the chests that held them are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }
}

picks! {
    /// Where the Gerudo thieves' keys are, one for each cell left jailed.
    FortressKeys for Setting::FortressKeys {
        /// Carried by the thieves, as in the game
        #[default]
        Vanilla = "vanilla": DungeonKeys::Vanilla.label();
        /// Held from the start, so the keys the thieves carry are checks
        Start = "start": DungeonKeys::Start.label();
        /// One ring for every cell, at any check, and the thieves' keys are
        /// checks
        Rings = "rings": "Key rings";
        /// Each key on its own, at any check, and the thieves' keys are checks
        Singles = "singles": "Keysanity";
        /// The seed rolls a ring or the keys one by one
        Mixed = "mixed": "Rings or Keysanity";
    }
}

impl FortressKeys {
    /// Whether the keys the thieves carry are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether the keys come as copies the hook credits to the Fortress.
    pub fn copies(self) -> bool {
        matches!(self, Self::Rings | Self::Singles | Self::Mixed)
    }
}
