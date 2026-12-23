//! What only the host's tools need: a field's bytes, for memory they reach
//! through a bridge.

use super::{At, Field, Listed, actor, chest, data, heap, menu, pouch, world};

/// A value as the game keeps it, little endian.
pub trait Plain: Copy {
    /// `bytes` are as many as the value takes.
    fn from_bytes(bytes: &[u8]) -> Self;

    fn bytes(self) -> Vec<u8>;
}

macro_rules! plain {
    ($($N:ty)*) => {$(
        impl Plain for $N {
            fn from_bytes(bytes: &[u8]) -> Self {
                Self::from_le_bytes(bytes.try_into().unwrap())
            }

            fn bytes(self) -> Vec<u8> {
                self.to_le_bytes().to_vec()
            }
        }
    )*};
}
plain!(u8 u16 u32 u64 usize i32 f32);

impl<V: Plain, const N: usize> Plain for [V; N] {
    fn from_bytes(bytes: &[u8]) -> Self {
        let each = size_of::<V>();
        core::array::from_fn(|i| V::from_bytes(&bytes[i * each..(i + 1) * each]))
    }

    fn bytes(self) -> Vec<u8> {
        self.into_iter().flat_map(V::bytes).collect()
    }
}

impl<T> Plain for At<T> {
    fn from_bytes(bytes: &[u8]) -> Self {
        u64::from_bytes(bytes).into()
    }

    fn bytes(self) -> Vec<u8> {
        self.addr().bytes()
    }
}

/// An address in a running game.
impl<T> From<u64> for At<T> {
    fn from(at: u64) -> Self {
        Self::new(at as usize)
    }
}

impl<T> At<T> {
    pub const fn addr(self) -> u64 {
        self.0 as u64
    }
}

impl<T, V: Plain> Field<T, V> {
    /// Where it is in the `T` at `of`, and how many bytes it takes.
    pub const fn span(self, of: At<T>) -> (u64, usize) {
        (of.addr() + self.at() as u64, size_of::<V>())
    }

    /// Its value in `bytes`, a `T`'s from its start on.
    pub fn read(self, bytes: &[u8]) -> V {
        V::from_bytes(&bytes[self.at()..self.end()])
    }
}

/// Every field of every list.
pub fn fields() -> impl Iterator<Item = &'static Listed> {
    let lists = [
        actor::FIELDS,
        chest::FIELDS,
        data::FIELDS,
        heap::FIELDS,
        menu::FIELDS,
        pouch::FIELDS,
        world::FIELDS,
    ];
    lists.into_iter().flatten()
}
