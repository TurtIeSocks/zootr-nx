//! What a new game's settings ask of the gifts, beside the items dealt. A
//! change to a gift waits for its setting, its item moving, or a
//! randomizer: a Vanilla+ game's gifts are the game's own.

use super::*;
use crate::settings::Words;

/// What a new game's settings ask of the gifts, beside the items dealt.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    /// The toggles that are on.
    pub on: &'a Words,
    /// A randomizer, not a Vanilla+ game ([`crate::settings::randomized`]).
    pub randomized: bool,
    /// Learning Songs is skipped: each song's scene is cut to its grant.
    pub skip_lessons: bool,
}

impl<'a> Rules<'a> {
    pub fn of(new_game: &'a crate::settings::NewGame) -> Self {
        Self {
            on: &new_game.on,
            randomized: new_game.randomized,
            skip_lessons: new_game.skips.songs(),
        }
    }

    /// A randomizer's with Learning Songs skipped, as most seeds are.
    #[cfg(test)]
    pub(crate) fn usual(on: &'a Words) -> Self {
        Self {
            on,
            randomized: true,
            skip_lessons: true,
        }
    }
}

/// The weeding and rock circle Kokiri pay until they're paid, however far
/// the story is.
pub(super) fn paid_late(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let paid = |flow: &FlowName| {
        (GIFTS.iter().find(|g| g.flow == flow))
            .and_then(Gift::found)
            .with_context(|| format!("{flow} pays no Bool"))
    };
    let weeding = paid(WEEDING)?;
    flows::edit(romfs, rewrites, WEEDING, |f| {
        weeding::offered_until_paid(f, &weeding)
    })?;
    let circle = paid(rock_circle::FLOW)?;
    flows::edit(romfs, rewrites, rock_circle::FLOW, |f| {
        rock_circle::paid_once_cleared(f, &circle)
    })
}

/// Biggoron hands his sword over without the three days' wait.
pub(crate) fn biggoron_ready(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, BIGGORON, waited)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The gifts' half of the Vanilla+ rule: a change to a gift comes from a
    // setting, a moved item or a randomizer, never from being a seed.
    #[test]
    fn with_nothing_on_and_nothing_moved_every_gift_is_the_games_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let game = crate::settings::NewGame::default();
        let mut rewrites = Rewrites::default();
        give_all(
            &romfs,
            &all,
            &mut rewrites,
            &HashMap::new(),
            Default::default(),
            Rules::of(&game),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        // Bonooru's grant sets a Bool for the tracker, which Link never sees.
        assert_eq!(
            rewrites.keys().collect::<Vec<_>>(),
            [&flows::rel(actor::NPC_BONOORU)]
        );
    }
}
