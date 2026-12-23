//! The items' pictures in the menus.

use super::*;

/// Icons a seed may write as copies of the game's: each and the one it
/// copies.
const COPIES: [(&Tex, &Tex); 1] = [(&files::icon::KOKIRI_WALLET, &files::icon::WALLET_SMALL)];

/// Paint each copy the seed `has` as the icon it copies.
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

    /// The shuffled Kokiri Wallet shows the game's, and its icon is a copy a
    /// seed writes only then.
    #[test]
    fn the_kokiri_wallets_copy_is_painted_where_a_seed_has_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (own, like) = (
            files::icon::KOKIRI_WALLET.path(),
            files::icon::WALLET_SMALL.path(),
        );
        let colors = Colors::from([("wallets".to_owned(), Picked::of([32, 80, 208]))]);
        for shuffled in [false, true] {
            let dir = scratch::dir("zootr-colors-wallet");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            if shuffled {
                builder.add(own, &romfs.read(like).unwrap(), like).unwrap();
            }
            write(&mut builder, &colors, &[]).unwrap();
            let painted = builder.read(like).unwrap();
            // Not `assert_eq`: it would print the whole picture.
            assert!(painted != romfs.read(like).unwrap());
            assert!(builder.read(own).ok() == shuffled.then_some(painted));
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

    /// Painted by every palette at once, as the belt and the vest are, an
    /// icon keeps its outline and whatever no part takes.
    #[test]
    fn an_icon_keeps_its_outline_and_what_no_part_takes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut icons: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
        for palette in PALETTES {
            for job in jobs(palette, &Picked::of([230, 80, 170])).unwrap() {
                let icon = |t: &&Tex| t.path().starts_with(crate::paths::ICONS);
                if let Some(t) = job.write.texture().filter(icon) {
                    icons.entry(t.path()).or_default().push(job);
                }
            }
        }
        for (path, jobs) in icons {
            let was = top_level(&romfs.read(path).unwrap()).unwrap().rgba;
            let mut rgba = was.clone();
            paint_jobs(&mut rgba, &jobs, true).unwrap();
            let part = |j: &Job| match j.write.kind {
                Kind::Band { part, .. } | Kind::Tint { part, .. } => part,
                _ => unreachable!("an icon is a texture"),
            };
            let parts: Vec<Part> = jobs.iter().map(part).collect();
            let texels = rgba.chunks(4).zip(was.chunks(4));
            for (at, (px, was)) in paint::heights(was.len()).zip(texels) {
                assert_eq!(px[3], was[3], "{path}");
                let taken = parts.iter().any(|p| p.take(was, at).is_some());
                assert!(taken || px == was, "{path} at {at}");
                assert!(!taken || was[3] > 0, "{path} paints a clear texel");
            }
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

    /// A tint's channel stops at 255, so an icon darker than its model
    /// can't be brought to the same color by its own brightness.
    #[test]
    fn a_tinted_icon_is_as_vivid_as_its_model() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut far = Vec::new();
        for palette in PALETTES.iter().filter(|p| is_item(p)) {
            for pick in [[176, 48, 48], [32, 80, 208], [208, 32, 144], [230, 200, 60]] {
                let (mut icons, mut models) = (Vec::new(), Vec::new());
                for job in jobs(palette, &Picked::of(pick)).unwrap() {
                    let Kind::Tint { texture, part, .. } = job.write.kind else {
                        continue;
                    };
                    let path = texture.path();
                    let was = top_level(&romfs.read(path).unwrap()).unwrap().rgba;
                    let mut rgba = was.clone();
                    paint_jobs(&mut rgba, &[job], true).unwrap();
                    let mut texels = rgba
                        .chunks(4)
                        .zip(was.chunks(4))
                        .zip(paint::heights(was.len()));
                    let mut painted = Vec::new();
                    for ((px, was), at) in &mut texels {
                        if part.take(was, at).is_some() {
                            painted.extend_from_slice(px);
                        }
                    }
                    let vivid = paint::hsv(mean(&painted, Part::ALL)).1;
                    match path.starts_with(crate::paths::ICONS) {
                        true => icons.push((path, vivid)),
                        false => models.push(vivid),
                    }
                }
                for (path, vivid) in icons {
                    let off = models.iter().map(|m| (m - vivid).abs());
                    let off = off.fold(1.0, f32::min);
                    if off > 0.1 {
                        far.push(format!("{} {pick:?} {path}: {off:.2} off", palette.id));
                    }
                }
            }
        }
        assert!(far.is_empty(), "{}", far.join("\n"));
    }
}
