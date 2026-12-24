//! Enums whose values go by a word of ours: what a flag takes, a setting is
//! saved as, or a file spells.

/// A type of a few values, each with its word.
pub trait Worded: Copy + 'static {
    /// Every value that can be asked for, in the order help lists them.
    const ALL: &'static [Self];

    /// Its word.
    fn word(self) -> &'static str;

    /// What help says of it, if anything.
    fn help(self) -> Option<&'static str> {
        None
    }

    /// Whether help leaves it out. Its word still reads.
    fn hidden(self) -> bool {
        false
    }

    /// The value `word` asks for.
    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.word() == word)
    }
}

/// A doc comment's text as help says it: without its last full stop.
pub fn said(doc: &'static str) -> Option<&'static str> {
    let doc = doc.trim();
    let said = doc.strip_suffix('.').unwrap_or(doc);
    (!said.is_empty()).then_some(said)
}

/// An enum that is [`Worded`]: each row is a variant and its word, and its
/// doc comment is its help. The word is written out: renaming a variant
/// mustn't change what a command line says. One serde saves too is held to
/// the same words by [`same_words`](crate::world::same_words) in its tests.
///
/// A row marked `hidden` is left out of help, and one marked `untyped`
/// can't be asked for by its word at all.
#[macro_export]
macro_rules! worded {
    (@all [$($all:ident)*]) => { &[$(Self::$all),*] };
    (@all [$($all:ident)*] $Variant:ident untyped; $($rest:tt)*) => {
        $crate::worded!(@all [$($all)*] $($rest)*)
    };
    (@all [$($all:ident)*] $Variant:ident $(hidden)?; $($rest:tt)*) => {
        $crate::worded!(@all [$($all)* $Variant] $($rest)*)
    };

    (@hidden hidden) => { true };
    (@hidden $(untyped)?) => { false };

    (@doc [$($line:literal)*]) => { concat!($($line),*) };
    (@doc [$($line:literal)*] [doc = $next:literal] $($rest:tt)*) => {
        $crate::worded!(@doc [$($line)* $next] $($rest)*)
    };
    (@doc [$($line:literal)*] [$($other:tt)*] $($rest:tt)*) => {
        $crate::worded!(@doc [$($line)*] $($rest)*)
    };

    ($(#[$($doc:tt)*])* pub enum $Kind:ident {
        $($(#[$($row:tt)*])* $Variant:ident = $word:literal $(, $mark:ident)?;)+
    }) => {
        $(#[$($doc)*])*
        pub enum $Kind {
            $($(#[$($row)*])* $Variant,)+
        }

        impl $Kind {
            /// Its word.
            pub const fn word(self) -> &'static str {
                match self {
                    $(Self::$Variant => $word,)+
                }
            }
        }

        impl $crate::worded::Worded for $Kind {
            const ALL: &'static [Self] =
                $crate::worded!(@all [] $($Variant $($mark)?;)+);

            fn word(self) -> &'static str {
                Self::word(self)
            }

            fn help(self) -> Option<&'static str> {
                $crate::worded::said(match self {
                    $(Self::$Variant => $crate::worded!(@doc [] $([$($row)*])*),)+
                })
            }

            fn hidden(self) -> bool {
                match self {
                    $(Self::$Variant => $crate::worded!(@hidden $($mark)?),)+
                }
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::Worded;

    worded! {
        /// Made up for these tests.
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub enum Fake {
            /// Up the hill,
            /// and down.
            #[default]
            Hill = "fake-hill";
            Lake = "the-fake-lake";
            /// An old name.
            Pond = "fake-pond", hidden;
            Sea = "fake-sea", untyped;
        }
    }

    #[test]
    fn a_word_goes_to_its_value_and_back() {
        assert_eq!(Fake::ALL, [Fake::Hill, Fake::Lake, Fake::Pond]);
        assert_eq!(Fake::default().word(), "fake-hill");
        for &fake in Fake::ALL {
            assert_eq!(Fake::from_word(fake.word()), Some(fake));
        }
        assert_eq!(Fake::from_word("fake-lake"), None);
        assert_eq!(Fake::from_word(Fake::Sea.word()), None);
    }

    #[test]
    fn help_is_the_doc_comment_and_leaves_out_what_is_hidden() {
        assert_eq!(Fake::Hill.help(), Some("Up the hill, and down"));
        assert_eq!(Fake::Lake.help(), None);
        let hidden = Fake::ALL.iter().filter(|f| f.hidden());
        assert!(hidden.eq(&[Fake::Pond]));
    }
}
