//! Encoding agnostic ways to read binary data

mod bit_reader_reverse;

pub(crate) use bit_reader_reverse::*;

/// A read of more bits than are left.
#[derive(Debug)]
#[non_exhaustive]
pub enum GetBitsError {
    NotEnoughRemainingBits { requested: usize, remaining: usize },
}

#[cfg(feature = "std")]
impl std::error::Error for GetBitsError {}

impl core::fmt::Display for GetBitsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            GetBitsError::NotEnoughRemainingBits {
                requested,
                remaining,
            } => {
                write!(
                    f,
                    "Can\'t read {requested} bits, only have {remaining} bits left"
                )
            }
        }
    }
}
