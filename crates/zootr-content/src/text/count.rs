//! A line that says how many: the game's own, with another number in it.

use anyhow::{Context, Result, bail};
use ounce_formats::Part;

use super::{is_english, language_of};

/// A line naming `from` of something, to name `to` of it.
#[derive(Clone, Copy, Debug)]
pub struct Count {
    pub from: i32,
    pub to: i32,
    /// The languages whose word for it changes too: each one's code, the
    /// line's word and the word for `to`.
    pub declined: &'static [(&'static str, &'static str, &'static str)],
}

/// The numbers the game spells out, in English and Russian. Every other
/// language writes digits.
const SPELLED: [(i32, [&str; 4]); 2] = [
    (3, ["Three", "three", "Три", "три"]),
    (5, ["Five", "five", "Пять", "пять"]),
];

/// One to nine, as the game writes them in English.
const WORDS: [&str; 9] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];

/// How a tag that gives a noun's forms starts: group 201, kind 10. Its
/// payload is each form, counted ones with their number, by length.
const FORMS: [u8; 5] = [0x0e, 201, 0, 10, 0];

impl Count {
    /// `line` of the text archive at `rel` with the new number.
    pub fn apply(&self, line: Vec<Part>, rel: &str) -> Result<Vec<Part>> {
        let english = is_english(rel);
        let mut out = Vec::with_capacity(line.len());
        let (mut found, mut shown) = (false, false);
        for part in line {
            out.push(match part {
                Part::Text(t) => {
                    let text = match self.find(&t) {
                        Some((at, len)) if !found => {
                            found = true;
                            let first = !shown && at == 0;
                            let to = self.number(english, first);
                            format!("{}{to}{}", &t[..at], &t[at + len..])
                        }
                        _ => t,
                    };
                    shown |= !text.is_empty();
                    Part::Text(self.decline(text, rel))
                }
                Part::Tag(tag) if tag.starts_with(&FORMS) => {
                    let (tag, counted) = self.forms(&tag, rel)?;
                    found |= counted;
                    Part::Tag(tag)
                }
                tag => tag,
            });
        }
        if !found {
            bail!("{rel} doesn't say {} in {out:?}", self.from);
        }
        Ok(out)
    }

    /// An English name, with no tags, with the new number.
    pub fn english(&self, name: &str) -> Result<String> {
        let (at, len) = (self.find(name)).with_context(|| format!("no {} in {name}", self.from))?;
        let to = self.number(true, at == 0);
        Ok(format!("{}{to}{}", &name[..at], &name[at + len..]))
    }

    /// Where `text` says the old number, and how long that is.
    fn find(&self, text: &str) -> Option<(usize, usize)> {
        let spelled = SPELLED.iter().filter(|(n, _)| *n == self.from);
        let digits = self.from.to_string();
        let mut says = spelled.flat_map(|(_, w)| *w).chain([digits.as_str()]);
        says.find_map(|w| Some((text.find(w)?, w.len())))
    }

    /// The new number, `first` in its line or not.
    fn number(&self, english: bool, first: bool) -> String {
        let word = usize::try_from(self.to - 1).ok().and_then(|i| WORDS.get(i));
        match word.filter(|_| english) {
            Some(w) if first => w[..1].to_uppercase() + &w[1..],
            Some(w) => (*w).to_owned(),
            None => self.to.to_string(),
        }
    }

    fn decline(&self, text: String, rel: &str) -> String {
        let speaks = |code: &str| language_of(rel).ends_with(code);
        match self.declined.iter().find(|(code, ..)| speaks(code)) {
            Some((_, old, new)) => text.replace(old, new),
            None => text,
        }
    }

    /// A [`FORMS`] tag with the new number in each form that has the old,
    /// and whether one did.
    fn forms(&self, tag: &[u8], rel: &str) -> Result<(Vec<u8>, bool)> {
        let cut = || format!("{rel} has a cut tag of forms");
        let mut rest = tag.get(FORMS.len() + 2..).with_context(cut)?;
        let (mut payload, mut counted) = (Vec::new(), false);
        while !rest.is_empty() {
            let (len, after) = rest.split_first_chunk::<2>().with_context(cut)?;
            let (form, after) =
                (after.split_at_checked(u16::from_le_bytes(*len).into())).with_context(cut)?;
            rest = after;
            let mut form = str::from_utf8(form)?.to_owned();
            if let Some((at, len)) = self.find(&form) {
                form.replace_range(at..at + len, &self.to.to_string());
                form = self.decline(form, rel);
                counted = true;
            }
            payload.extend(u16::try_from(form.len())?.to_le_bytes());
            payload.extend(form.into_bytes());
        }
        let len = u16::try_from(payload.len())?.to_le_bytes();
        Ok(([&FORMS[..], &len, &payload].concat(), counted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(from: i32, to: i32) -> Count {
        Count {
            from,
            to,
            declined: &[("pl", "bomb", "bomby")],
        }
    }

    fn text(t: &str) -> Vec<Part> {
        vec![Part::Text(t.into())]
    }

    #[test]
    fn english_spells_one_to_nine_and_starts_a_line_with_a_capital() {
        let en = "Mals/USen.Product.110.sarc.zs";
        let says = |from, to, t| count(from, to).apply(text(t), en).unwrap();
        assert_eq!(says(5, 3, "Five Bombs"), text("Three Bombs"));
        assert_eq!(says(5, 3, "You got five "), text("You got three "));
        assert_eq!(says(10, 6, "10 Arrows"), text("Six Arrows"));
        assert_eq!(
            says(10, 6, "You got 10 arrows!"),
            text("You got six arrows!")
        );
        assert_eq!(says(5, 12, "Five Bombs"), text("12 Bombs"));
    }

    #[test]
    fn another_language_writes_digits_and_declines_its_word() {
        let says = |rel: &str, t| count(5, 3).apply(text(t), rel).unwrap();
        assert_eq!(says("EUru.Product.110", "Пять бомб"), text("3 бомб"));
        assert_eq!(says("EUpl.Product.110", "5 bomb"), text("3 bomby"));
        assert_eq!(says("EUit.Product.110", "5 bombe"), text("3 bombe"));
    }

    #[test]
    fn a_tag_of_forms_is_counted_at_its_new_length() {
        let form = |s: &str| [&(s.len() as u16).to_le_bytes()[..], s.as_bytes()].concat();
        let tag = |forms: &[&str]| {
            let payload = forms.iter().flat_map(|s| form(s)).collect::<Vec<_>>();
            let len = (payload.len() as u16).to_le_bytes();
            vec![Part::Tag([&FORMS[..], &len, &payload].concat())]
        };
        let said = count(5, 12)
            .apply(tag(&["5 nuts", "0"]), "EUde.Product")
            .unwrap();
        assert_eq!(said, tag(&["12 nuts", "0"]));
    }

    #[test]
    fn a_line_without_the_number_is_refused() {
        assert!(count(5, 3).apply(text("Bombs"), "EUit.Product").is_err());
    }
}
