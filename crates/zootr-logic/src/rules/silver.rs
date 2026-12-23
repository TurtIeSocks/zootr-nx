//! What a silver rupee puzzle's door asks for.

use super::{Ctx, Need};
use crate::holders::silver::{PER_PUZZLE, Puzzle, numbered, pouch, rupee};
use crate::known::ItemName;
use crate::settings::{Setting, SilverRupees};

/// What puzzle `nn`'s door asks for as `ctx` deals its rupees, `taken`
/// the `rupee:` words of its rupees the rooms place. With Silver Rupees
/// left open, each value's ask behind its word ([`Ctx::each_open`]).
pub fn need(nn: usize, ctx: &Ctx, taken: &[String]) -> Need {
    let ask = |mode| asks(nn, mode, taken);
    ctx.each_open(Setting::SilverRupees, ask)
        .unwrap_or_else(|| ask(ctx.silver))
}

/// What puzzle `nn`'s door asks for as `mode` deals its rupees. Vanilla
/// rupees are each taken where its room places it (`taken`); with none
/// placed they lie in the room before the door, so reaching it reaches
/// them.
fn asks(nn: usize, mode: SilverRupees, taken: &[String]) -> Need {
    let items = |item: ItemName, count| Need::Items {
        actors: vec![item.to_string()],
        count,
    };
    match mode {
        SilverRupees::Vanilla if taken.is_empty() => Need::Always,
        SilverRupees::Vanilla => Need::All(taken.iter().map(|w| Need::Flag(w.clone())).collect()),
        SilverRupees::Shuffled => items(rupee(nn), PER_PUZZLE as u32),
        SilverRupees::Pouches => items(pouch(nn), 1),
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
    use crate::settings::Words;

    #[test]
    fn an_open_silver_door_asks_each_value_s_form_behind_its_word() {
        use SilverRupees::{Pouches, Shuffled, Vanilla};
        let ctx = |silver, open: &[SilverRupees]| Ctx {
            silver,
            open: Words::of(open.iter().copied()),
            ..Ctx::for_checks()
        };
        let behind = |mode: SilverRupees| Need::Setting(mode.at().to_string());
        let all = [Vanilla, Shuffled, Pouches];
        let open = need(3, &ctx(Vanilla, &all), &[]);
        // The same whichever the seed deals, so the export's edge is too.
        assert_eq!(open, need(3, &ctx(Pouches, &all), &[]));
        let form = |mode| Need::All(vec![behind(mode), asks(3, mode, &[])]);
        let each = vec![behind(Vanilla), form(Shuffled), form(Pouches)];
        assert_eq!(open, Need::Any(each));
        // Left closed, the seed's own value.
        assert_eq!(need(3, &ctx(Pouches, &[]), &[]), asks(3, Pouches, &[]));
        assert_eq!(need_behind(|_| true, &ctx(Vanilla, &[])), None);
    }
}
