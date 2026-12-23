//! The keys of a keyboard: `cmd+k`, `Enter`, `shift+Tab`.

use anyhow::{Context, Result, ensure};
use objc2_app_kit::NSEventModifierFlags;

/// One key and what's held with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Key {
    /// The key's number on a US keyboard, which the page reads as its
    /// `code`.
    pub code: u16,
    /// What it types, with what's held.
    pub typed: char,
    pub held: NSEventModifierFlags,
}

/// The characters keys 0 to 50 type, in the keys' order.
const PLAIN: &str = "asdfhgzxcv§bqweryt123465=97-80]ou[ip\rlj'k;\\,/nm.\t `";
/// The same with shift.
const SHIFTED: &str = "ASDFHGZXCV±BQWERYT!@#$^%+(&_*)}OU{IP\rLJ\"K:|<?NM>\t ~";

/// Keys with a name, their numbers, and what AppKit says each types.
const NAMED: [(&str, u16, char); 14] = [
    ("enter", 36, '\r'),
    ("tab", 48, '\t'),
    ("space", 49, ' '),
    ("backspace", 51, '\u{7f}'),
    ("escape", 53, '\u{1b}'),
    ("home", 115, '\u{f729}'),
    ("pageup", 116, '\u{f72c}'),
    ("delete", 117, '\u{f728}'),
    ("end", 119, '\u{f72b}'),
    ("pagedown", 121, '\u{f72d}'),
    ("left", 123, '\u{f702}'),
    ("right", 124, '\u{f703}'),
    ("down", 125, '\u{f701}'),
    ("up", 126, '\u{f700}'),
];

const HELD: [(&str, NSEventModifierFlags); 4] = [
    ("cmd", NSEventModifierFlags::Command),
    ("shift", NSEventModifierFlags::Shift),
    ("alt", NSEventModifierFlags::Option),
    ("ctrl", NSEventModifierFlags::Control),
];

impl Key {
    /// The key that types `c`. One no US key does goes as key 0.
    pub(super) fn typing(c: char) -> Self {
        let on = |keys: &str| keys.chars().position(|k| k == c);
        let (code, held) = match (on(PLAIN), on(SHIFTED)) {
            (Some(code), _) => (code, NSEventModifierFlags::empty()),
            (None, Some(code)) => (code, NSEventModifierFlags::Shift),
            (None, None) => (0, NSEventModifierFlags::empty()),
        };
        Self {
            code: code as u16,
            typed: c,
            held,
        }
    }

    /// `text` as a key with others held: `cmd+k`, `Enter`.
    pub(super) fn named(text: &str) -> Result<Self> {
        let mut parts: Vec<_> = text.split('+').collect();
        let last = parts.pop().unwrap_or_default();
        let mut held = NSEventModifierFlags::empty();
        for part in parts {
            let part = part.to_lowercase();
            let one = HELD.iter().find(|(name, _)| *name == part);
            held |= one
                .with_context(|| format!("{part:?} isn't cmd, shift, alt or ctrl"))?
                .1;
        }
        let low = last.to_lowercase();
        let named = NAMED.iter().find(|(name, ..)| *name == low);
        if let Some(&(_, code, typed)) = named {
            return Ok(Self { code, typed, held });
        }
        let mut chars = last.chars();
        let (c, rest) = (chars.next(), chars.next());
        let names = NAMED.map(|(name, ..)| name).join(", ");
        ensure!(
            c.is_some() && rest.is_none(),
            "a key is one character or one of {names}, not {last:?}"
        );
        let key = Self::typing(c.unwrap_or_default());
        Ok(Self {
            held: key.held | held,
            ..key
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_has_its_number_and_what_is_held() {
        assert_eq!(PLAIN.chars().count(), 51);
        assert_eq!(SHIFTED.chars().count(), 51);
        for (c, code) in [('a', 0), ('5', 23), ('k', 40), ('.', 47), ('`', 50)] {
            assert_eq!(Key::typing(c).code, code, "{c}");
        }
        let up = Key::typing('K');
        assert_eq!((up.code, up.held), (40, NSEventModifierFlags::Shift));
        let find = Key::named("cmd+k").unwrap();
        assert_eq!((find.code, find.typed), (40, 'k'));
        assert_eq!(find.held, NSEventModifierFlags::Command);
        assert_eq!(Key::named("Enter").unwrap().typed, '\r');
        for bad in ["", "cmd+", "hyper+k", "F99"] {
            assert!(Key::named(bad).is_err(), "{bad}");
        }
    }
}
