//! The items' pictures in the menus, and our own items' textures.

use super::*;

/// Textures a seed may write from the game's: each and the one it's drawn
/// from.
const COPIES: [(&Tex, &Tex); 3] = [
    (&files::icon::KOKIRI_WALLET, &files::icon::WALLET_SMALL),
    (&files::icon::KOKIRIS_FEATHER, &files::ADULT_FEATHER),
    (&files::ITEM_FEATHER, &files::ADULT_FEATHER),
];

/// Paint each copy the seed `has` as the one it's drawn from.
pub(super) fn copy<'a>(
    by_file: &mut BTreeMap<&'a str, Vec<(&'a Tex, Vec<Job<'a>>)>>,
    has: impl Fn(&str) -> bool,
) {
    for (copy, like) in COPIES {
        let Some(painted) = by_file.get(like.path()).filter(|_| has(copy.path())) else {
            continue;
        };
        let jobs = painted.iter().map(|(_, jobs)| (copy, jobs.clone()));
        by_file.insert(copy.path(), jobs.collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shuffled Kokiri Wallet shows the game's, and Kokiri's Feather the
    /// one on Link's cap: a seed writes the copies only then.
    #[test]
    fn a_copy_is_painted_where_a_seed_has_it() {
        let blue = Picked::of([32, 80, 208]);
        let palettes = ["wallets", "feather", "feather"];
        for ((own, like), id) in COPIES.into_iter().zip(palettes) {
            let jobs = || jobs(palette(id).unwrap(), &blue).unwrap();
            for shuffled in [false, true] {
                let mut by_file = BTreeMap::from([(like.path(), vec![(like, jobs())])]);
                copy(&mut by_file, |path| shuffled && path == own.path());
                let painted = by_file
                    .get(own.path())
                    .map(|p| (p[0].0.path(), p[0].1.len()));
                assert_eq!(painted, shuffled.then(|| (own.path(), jobs().len())));
            }
        }
    }

    /// Link's and his items' palettes that no menu draws.
    const NO_ICON: [&str; 6] = ["hair", "brows", "eyes", "undershirt", "feather", "sheaths"];

    fn is_item(p: &Palette) -> bool {
        matches!(p.group, Group::Gear | Group::Masks | Group::Bags)
    }

    /// An item's picture in the menus follows its palette.
    #[test]
    fn every_item_palette_paints_its_icon() {
        let icon = |w: &Write| {
            w.texture()
                .is_some_and(|t| t.path().starts_with(crate::paths::ICONS))
        };
        for p in PALETTES {
            let item = p.group == Group::Link || is_item(p);
            let item = item && !NO_ICON.contains(&p.id);
            assert_eq!(p.writes.iter().any(icon), item, "{}", p.id);
        }
    }

    /// Painted by two palettes at once, an icon keeps its outline and
    /// whatever no part takes.
    #[test]
    fn an_icon_keeps_its_outline_and_what_no_part_takes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vest = &files::icon::GORON_TUNIC;
        let on_vest = |j: &Job| j.write.texture().is_some_and(|t| t.path() == vest.path());
        let mut jobs: Vec<_> = (PALETTES.iter())
            .flat_map(|p| jobs(p, &Picked::of([230, 80, 170])).unwrap())
            .collect();
        jobs.retain(on_vest);
        assert!(jobs.iter().any(|j| j.palette.id != jobs[0].palette.id));
        let was = top_level(&romfs.read(vest.path()).unwrap()).unwrap().rgba;
        let mut rgba = was.clone();
        paint_jobs(&mut rgba, &jobs, true).unwrap();
        let part = |j: &Job| match j.write.kind {
            Kind::Band { part, .. } | Kind::Tint { part, .. } => part,
            _ => unreachable!("an icon is a texture"),
        };
        let parts: Vec<Part> = jobs.iter().map(part).collect();
        let texels = rgba.chunks(4).zip(was.chunks(4));
        for (at, (px, was)) in paint::places(was.len()).zip(texels) {
            assert_eq!(px[3], was[3]);
            let taken = parts.iter().any(|p| p.take(was, at).is_some());
            assert!(taken || px == was, "at {at:?}");
            assert!(!taken || was[3] > 0, "a clear texel is painted at {at:?}");
        }
    }

    /// An icon's art can draw a part in another color than the model wears
    /// (the tunics' belts are red). Its paint lands by the model's anyway.
    #[test]
    fn an_icons_part_lands_by_a_part_of_the_model() {
        let mut far = Vec::new();
        for palette in PALETTES {
            for pick in [[32, 160, 64], [32, 80, 208], [208, 32, 144]] {
                let jobs = jobs(palette, &Picked::of(pick)).unwrap();
                let icon = |j: &&Job| {
                    let path = j.write.texture().map(Tex::path);
                    path.is_some_and(|p| p.starts_with(crate::paths::ICONS))
                };
                let (icons, models): (Vec<_>, Vec<_>) = jobs.iter().partition(icon);
                for icon in icons {
                    if let Some(like) = icon.write.like {
                        let worn = models.iter().any(|m| m.write.vanilla() == Some(like));
                        assert!(worn, "{} has no part of {like:?}", palette.id);
                    }
                    let hue = |j: &Job| paint::hsv(j.goal).0 * 360.0;
                    let slot = models.iter().filter(|m| m.write.slot == icon.write.slot);
                    let off = slot.map(|m| {
                        let off = (hue(m) - hue(icon)).abs();
                        off.min(360.0 - off)
                    });
                    let off = off.fold(360.0, f32::min);
                    if off > 20.0 {
                        let path = icon.write.texture().unwrap().path();
                        far.push(format!("{} {pick:?} {path}: {off:.0} off", palette.id));
                    }
                }
            }
        }
        assert!(far.is_empty(), "{}", far.join("\n"));
    }
}
