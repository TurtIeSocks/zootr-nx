//! What tests ask of a mod with a seed's colors in it: whether they show.

use std::collections::HashMap;
use std::rc::Rc;

use ounce_romfs::Romfs;

use super::catalog::WHITE;
use super::*;

/// A mod's files, each read once: the UI's atlas is 64 MB.
pub struct Painted<F> {
    own: F,
    read: HashMap<String, Rc<Vec<u8>>>,
}

impl<F: Fn(&str) -> Option<Vec<u8>>> Painted<F> {
    /// `own` gives the mod's own file at a path, if it writes one.
    pub fn new(own: F) -> Self {
        Self {
            own,
            read: HashMap::new(),
        }
    }

    /// Fails unless each write of `palettes` shows: its part holds another
    /// color than the game's, and a texture painted as a copy is named by
    /// every model that's to show it, in place of the one it copies. A sky
    /// keeps no color to tell by, so it isn't asked.
    pub fn all_show<'a>(&mut self, palettes: impl IntoIterator<Item = &'a Palette>) -> Result<()> {
        for palette in palettes {
            for write in palette.writes.iter().filter(|w| tells(w)) {
                for path in self.painted(write)? {
                    let vanilla = check_file(&self.file(&path)?, write).is_ok();
                    ensure!(!vanilla, "{}: {path} has the game's color", palette.id);
                }
            }
        }
        Ok(())
    }

    /// Fails unless each icon `palettes` tint is as vivid as a part they tint
    /// on the item. A tint's channel stops at 255, so an icon darker than its
    /// model can't be brought to the same color by its own brightness.
    pub fn icons_match<'a>(
        &mut self,
        game: &Romfs,
        palettes: impl IntoIterator<Item = &'a Palette>,
    ) -> Result<()> {
        for palette in palettes {
            let (mut icons, mut items) = (Vec::new(), Vec::new());
            for write in palette.writes {
                let Kind::Tint { texture, part, .. } = write.kind else {
                    continue;
                };
                let was = texture.texels(&game.read(texture.path())?)?.rgba;
                let copy = self.painted(write)?.swap_remove(0);
                let rgba = texture.texels(&self.file(&copy)?)?.rgba;
                let texels = rgba.chunks(4).zip(was.chunks(4));
                let taken: Vec<u8> = (texels.zip(paint::places(was.len())))
                    .filter(|((_, was), at)| part.take(was, *at).is_some())
                    .flat_map(|((px, _), _)| px.iter().copied())
                    .collect();
                let vivid = paint::hsv(mean(&taken, Part::ALL)).1;
                match texture.path().starts_with(crate::paths::ICONS) {
                    true => icons.push((copy, vivid)),
                    false => items.push(vivid),
                }
            }
            for (icon, vivid) in icons {
                let off = items.iter().map(|i| (i - vivid).abs()).fold(1.0, f32::min);
                ensure!(off <= 0.1, "{}: {icon} is {off:.2} off", palette.id);
            }
        }
        Ok(())
    }

    fn file(&mut self, path: &str) -> Result<Rc<Vec<u8>>> {
        if let Some(kept) = self.read.get(path) {
            return Ok(Rc::clone(kept));
        }
        let data = (self.own)(path).with_context(|| format!("{path} isn't written"))?;
        let data = Rc::new(data);
        self.read.insert(path.to_owned(), Rc::clone(&data));
        Ok(data)
    }

    /// The files `write` painted, each copy named by its models.
    fn painted(&mut self, write: &Write) -> Result<Vec<String>> {
        let Some((texture, copy)) = write.texture().and_then(|t| Some((t, t.copy.as_ref()?)))
        else {
            return Ok(write.files().into_iter().map(Into::into).collect());
        };
        let path = texture.path();
        let albedos = copy
            .names(path)
            .map(|(alias, models)| (path, alias, models));
        let metal = texture.metal.map(|m| (m, name(m), copy.models.paths()));
        let mut out = Vec::new();
        for (path, alias, models) in albedos.chain(metal) {
            let to = marked(alias, copy.mark)?;
            for model in models {
                let model = self.file(model)?;
                let names = |n: &str| model.windows(n.len()).any(|w| w == n.as_bytes());
                ensure!(
                    names(&to) && !names(alias),
                    "a model of {to}'s names {alias}"
                );
            }
            let copied = path.replace(name(path), &to);
            self.file(&copied)?;
            ensure!(self.file(path).is_err(), "{path} is another's too");
            if Some(path) != texture.metal {
                out.push(copied);
            }
        }
        Ok(out)
    }
}

/// Whether `write`'s part tells a pick from the game's color: the shine on
/// Link's hair stays white under a lighter one.
fn tells(write: &Write) -> bool {
    match write.kind {
        Kind::Param { .. } => write.vanilla() != Some(WHITE),
        Kind::Sky => false,
        _ => true,
    }
}
