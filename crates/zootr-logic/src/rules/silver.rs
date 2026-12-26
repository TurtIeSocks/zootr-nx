//! What a silver rupee puzzle's door asks for.

use super::{Ctx, Need};
use crate::holders::silver::{Puzzle, copies, numbered, part};
use crate::settings::{Setting, SilverMode, SilverRupees};

/// What puzzle `nn`'s door asks for as `ctx` deals its rupees, `taken`
/// the `rupee:` words of its rupees the rooms place. With Silver Rupees
/// left open, each value's ask behind its word ([`Ctx::each_open`]), and
/// under Mixed each of the puzzle's modes behind its part's word.
pub fn need(nn: usize, ctx: &Ctx, taken: &[String]) -> Need {
    let own = || asks(nn, ctx.silver.mode(nn), taken);
    let dealt = |mode| asks(nn, Some(mode), taken);
    let ask = |rupees| match rupees {
        SilverRupees::Vanilla => asks(nn, None, taken),
        SilverRupees::Shuffled => dealt(SilverMode::Shuffled),
        SilverRupees::Pouches => dealt(SilverMode::Pouches),
        SilverRupees::Mixed => ctx.each_open(part(nn), dealt).unwrap_or_else(own),
    };
    (ctx.each_open(Setting::SilverRupees, ask)).unwrap_or_else(own)
}

/// What puzzle `nn`'s door asks for as `mode` deals its rupees. With no
/// mode they're vanilla, each taken where its room places it (`taken`);
/// with none placed they lie in the room before the door, so reaching it
/// reaches them.
fn asks(nn: usize, mode: Option<SilverMode>, taken: &[String]) -> Need {
    match mode.map(|mode| copies(nn, mode)) {
        None if taken.is_empty() => Need::Always,
        None => Need::All(taken.iter().map(|w| Need::Flag(w.clone())).collect()),
        Some((item, count)) => Need::Items {
            actors: vec![item.to_string()],
            count: count as u32,
        },
    }
}

/// What logic adds to something behind every puzzle `behind` picks: each
/// one's rupees as `ctx` deals them. Nothing with vanilla rupees, which
/// reaching the door reaches.
pub fn need_behind(behind: impl Fn(&Puzzle) -> bool, ctx: &Ctx) -> Option<Need> {
    let needs: Vec<Need> = (numbered().filter(|(_, p)| behind(p)))
        .map(|(nn, _)| need(nn, ctx, &[]))
        .filter(|n| *n != Need::Always)
        .collect();
    (!needs.is_empty()).then_some(Need::All(needs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{SilverModes, Words, value_word};
    use zootr_game::worded::Worded;

    #[test]
    fn an_open_silver_door_asks_each_value_s_form_behind_its_word() {
        use SilverRupees::{Mixed, Pouches, Shuffled, Vanilla};
        let ctx = |rupees, open: &[SilverRupees]| Ctx {
            silver: SilverModes::unrolled(rupees),
            open: Words::of(open.iter().copied()),
            ..Ctx::for_checks()
        };
        let behind = |mode: SilverRupees| Need::Setting(mode.at().to_string());
        let all = [Vanilla, Shuffled, Pouches];
        let open = need(3, &ctx(Vanilla, &all), &[]);
        // The same whichever the seed deals, so the export's edge is too.
        assert_eq!(open, need(3, &ctx(Pouches, &all), &[]));
        let rupees = asks(3, Some(SilverMode::Shuffled), &[]);
        let pouch = asks(3, Some(SilverMode::Pouches), &[]);
        let form = |mode, ask: &Need| Need::All(vec![behind(mode), ask.clone()]);
        let each = vec![
            behind(Vanilla),
            form(Shuffled, &rupees),
            form(Pouches, &pouch),
        ];
        assert_eq!(open, Need::Any(each));
        // Left closed, the seed's own value.
        assert_eq!(need(3, &ctx(Pouches, &[]), &[]), pouch);
        // Mixed asks each of the puzzle's modes behind its part's word.
        let word = |mode: SilverMode| value_word(part(3), mode.word());
        let mut mixed = ctx(Vanilla, &[Mixed]);
        mixed.open.extend(SilverMode::ALL.iter().map(|&m| word(m)));
        let half = |mode, ask| Need::All(vec![Need::Setting(word(mode)), ask]);
        let halves = Need::Any(vec![
            half(SilverMode::Shuffled, rupees),
            half(SilverMode::Pouches, pouch),
        ]);
        assert_eq!(need(3, &mixed, &[]), Need::Any(vec![form(Mixed, &halves)]));
        assert_eq!(need_behind(|_| true, &ctx(Vanilla, &[])), None);
    }
}
