//! What a finished seed puts on the Randomizer tab (znx menu spec, Data):
//! its checks, the dungeons' and the stones' lines and the ways between its
//! areas, as lines of the page's message file. The page is
//! [`crate::znx_menu`]'s.

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_hook::ui::znx;

use crate::entrances::Entrances;
use crate::gamedata::GameData;
use crate::generate::Spot;
use crate::hints::Hint;
use crate::known::pane;
use crate::settings::NewGame;
use crate::text::{Line, NewFile};

mod data;
mod hops;
mod panel;

/// Our page's message file, in every language, with the tab's data for
/// the seed's `spots` (their stand-ins' taken flags on them), the ways
/// between their areas through `entrances`, and its stones' `hints`.
pub fn page_text(
    romfs: &Romfs,
    gd: &GameData,
    spots: &[Spot],
    new_game: &NewGame,
    entrances: &Entrances,
    hints: &[Hint],
) -> Result<NewFile> {
    let mut lines = data::lines(gd, spots)?;
    let panel = panel::lines(romfs, gd, spots, hints, &new_game.packs)?;
    lines.extend(panel.into_iter().map(Line::from));
    let (folders, areas) = data::folders(spots);
    let [maps, hops] = hops::lines(romfs, entrances, &folders, areas)?;
    lines.push((data::label(znx::MAPS), maps).into());
    lines.push((data::label(znx::HOPS), hops).into());
    let guide = [pane::PA_GUIDE_00, pane::T_GUIDE_00];
    let guide = guide.map(|n| n.get()).join("/");
    lines.push((data::label(znx::GUIDE_PANE), guide).into());
    Ok(crate::znx_menu::text(lines))
}
