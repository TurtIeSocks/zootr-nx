//! The running game's structs: each one's fields once, with their names,
//! types and places. The hook reads them where they are, the live tools
//! through a running game's memory, and the unicorn tests write their
//! fakes with them. See
//! `docs/superpowers/specs/2026-12-23-game-layout-design.md`.

use core::marker::PhantomData;

/// Where a `T` of the game's sits: an address that knows its struct.
#[repr(transparent)]
pub struct At<T>(pub usize, PhantomData<T>);

/// A `V` at a fixed place in a `T`.
pub struct Field<T, V>(usize, PhantomData<(T, V)>);

/// The way from a `T` to a `U` through structs nobody has named: a pointer
/// at each step's place.
pub struct Path<T, U, const N: usize>([usize; N], PhantomData<(T, U)>);

/// A struct the game keeps in rows.
pub trait InRows {
    /// How far one row is from the next.
    const SIZE: usize;
}

/// A line of [`FIELDS`](actor::FIELDS): a struct, one of its fields, and
/// where that is, a step for each pointer on the way. A struct's rows are
/// listed too, as `SIZE`.
pub struct Listed {
    pub of: &'static str,
    pub name: &'static str,
    pub steps: &'static [usize],
}

/// The pointer at `p + off`, or `None` if `p` or it is null.
///
/// # Safety
/// `p` is null or readable at `off`.
pub unsafe fn step(p: usize, off: usize) -> Option<usize> {
    if p == 0 {
        return None;
    }
    let v = unsafe { *((p + off) as *const usize) };
    (v != 0).then_some(v)
}

impl<T> At<T> {
    pub const fn new(at: usize) -> Self {
        Self(at, PhantomData)
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// # Safety
    /// A `T` is here, readable at `field`.
    #[inline(always)]
    pub unsafe fn get<V: Copy>(self, field: Field<T, V>) -> V {
        unsafe { *((self.0 + field.0) as *const V) }
    }

    /// # Safety
    /// A `T` is here, writable at `field`.
    #[inline(always)]
    pub unsafe fn set<V>(self, field: Field<T, V>, value: V) {
        unsafe { *((self.0 + field.0) as *mut V) = value }
    }

    /// What the pointer at `field` leads to, or `None` if it or this is
    /// null.
    ///
    /// # Safety
    /// This is null, or a `T` readable at `field`.
    #[inline(always)]
    pub unsafe fn to<U>(self, field: Field<T, At<U>>) -> Option<At<U>> {
        unsafe { step(self.0, field.0) }.map(At::new)
    }

    /// What `path` leads to, or `None` if a pointer on the way is null.
    ///
    /// # Safety
    /// This is null, or a `T` with `path`'s structs behind it.
    #[inline(always)]
    pub unsafe fn along<U, const N: usize>(self, path: Path<T, U, N>) -> Option<At<U>> {
        let mut at = At::<U>::new(self.0);
        for step in path.0 {
            at = unsafe { at.to(Field::new(step)) }?;
        }
        Some(at)
    }

    /// The struct held inside this one at `field`.
    pub const fn within<U>(self, field: Field<T, U>) -> At<U> {
        At::new(self.0 + field.0)
    }

    /// The struct this one is held inside, at `field`.
    pub const fn outer<U>(self, field: Field<U, T>) -> At<U> {
        At::new(self.0 - field.0)
    }

    /// The row `n` after this one.
    pub const fn nth(self, n: usize) -> Self
    where
        T: InRows,
    {
        Self::new(self.0 + n * T::SIZE)
    }
}

impl<T, V> Field<T, V> {
    pub const fn new(at: usize) -> Self {
        Self(at, PhantomData)
    }

    /// How far into its struct it is.
    pub const fn at(self) -> usize {
        self.0
    }

    /// Where the next field could start.
    pub const fn end(self) -> usize {
        self.0 + size_of::<V>()
    }

    /// A field of the struct this one holds, from the outer one.
    pub const fn then<W>(self, field: Field<V, W>) -> Field<T, W> {
        Field::new(self.0 + field.0)
    }

    /// The `n`th of a repeated field, one every `apart` bytes.
    pub const fn nth(self, n: usize, apart: usize) -> Self {
        Self::new(self.0 + n * apart)
    }
}

impl<T, U, const N: usize> Path<T, U, N> {
    pub const fn new(steps: [usize; N]) -> Self {
        Self(steps, PhantomData)
    }

    /// Each pointer's place, in order.
    pub const fn steps(self) -> [usize; N] {
        self.0
    }
}

// By hand: a derive would ask the same of `T`, which only names a struct.
impl<T> Clone for At<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for At<T> {}
impl<T> PartialEq for At<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<T> Eq for At<T> {}
impl<T> core::fmt::Debug for At<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "{:#x}", self.0)
    }
}
impl<T, V> Clone for Field<T, V> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, V> Copy for Field<T, V> {}
impl<T, U, const N: usize> Clone for Path<T, U, N> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, U, const N: usize> Copy for Path<T, U, N> {}

/// Structs of the game's, each with its fields: `NAME: Type = place,`. A
/// pointer's type is an [`At`], a struct held inside is that struct, and a
/// place in brackets is a [`Path`]'s steps. `Name [size]` is a struct kept
/// [`InRows`]. Makes a type per struct, a const per field and `FIELDS`.
macro_rules! layout {
    ($(
        $(#[$doc:meta])*
        $T:ident $([$size:literal])? { $($(#[$about:meta])* $name:ident: $V:ty = $at:tt,)* }
    )*) => {
        $(
            $(#[$doc])*
            pub enum $T {}
            impl $T {
                $($crate::layout::field! { $(#[$about])* $name: $T, $V, $at })*
            }
            $(impl $crate::layout::InRows for $T {
                const SIZE: usize = $size;
            })?
        )*

        /// Every field here.
        pub const FIELDS: &[$crate::layout::Listed] = &[$(
            $($crate::layout::Listed { of: stringify!($T), name: "SIZE", steps: &[$size] },)?
            $($crate::layout::Listed {
                of: stringify!($T),
                name: stringify!($name),
                steps: $crate::layout::steps!($at),
            },)*
        )*];
    };
}

/// One of [`layout!`]'s consts, a [`Path`] when its place is in brackets.
macro_rules! field {
    ($(#[$about:meta])* $name:ident: $T:ident, $V:ty, [$($step:literal),*]) => {
        $(#[$about])*
        pub const $name: $crate::layout::Path<$T, $V, { [$($step),*].len() }> =
            $crate::layout::Path::new([$($step),*]);
    };
    ($(#[$about:meta])* $name:ident: $T:ident, $V:ty, $at:literal) => {
        $(#[$about])*
        pub const $name: $crate::layout::Field<$T, $V> = $crate::layout::Field::new($at);
    };
}

/// A place in [`layout!`] as its steps.
macro_rules! steps {
    ([$($step:literal),*]) => { &[$($step),*] };
    ($at:literal) => { &[$at] };
}

use {field, layout, steps};

pub mod actor;
#[cfg(not(target_os = "none"))]
mod host;
pub mod pouch;

#[cfg(not(target_os = "none"))]
pub use host::{Plain, fields};

#[cfg(test)]
mod tests {
    use super::*;

    layout! {
        /// A made-up struct, holding one and pointing at another.
        Hill {
            HEIGHT: u32 = 0x8,
            HOUSE: At<House> = 0x10,
            WELL: Well = 0x18,
            DOOR: Door = [0x10, 0x8],
            STEPS: [f32; 2] = 0x20,
        }
        House [0x10] {
            DOOR: At<Door> = 0x8,
        }
        Well {
            DEPTH: f32 = 0x4,
        }
        Door { OPEN: u8 = 0x1, }
    }

    /// Where `words` sit, as a `T`.
    fn place<T>(words: &mut [u64]) -> At<T> {
        At::new(words.as_mut_ptr() as usize)
    }

    #[test]
    fn a_field_reads_and_writes_at_its_place() {
        let mut words = [0u64, 7, 0, 0];
        let hill = place::<Hill>(&mut words);
        // SAFETY: the words outlive every read, and hold the fields.
        unsafe {
            assert_eq!(hill.get(Hill::HEIGHT), 7);
            hill.set(Hill::HEIGHT, 9);
        }
        assert_eq!(words[1], 9);
    }

    #[test]
    fn a_pointer_is_followed_unless_its_null() {
        let mut houses = [3u64, 0];
        let house = place::<House>(&mut houses);
        let mut words = [0, 0, house.0 as u64];
        let hill = place::<Hill>(&mut words);
        // SAFETY: as above.
        unsafe {
            assert_eq!(hill.to(Hill::HOUSE), Some(house));
            assert_eq!(house.to(House::DOOR), None, "a null field");
            assert_eq!(At::<Hill>::new(0).to(Hill::HOUSE), None, "a null struct");
        }
    }

    #[test]
    fn a_path_takes_each_step_and_stops_at_a_null() {
        let mut doors = [0x0100u64];
        let door = place::<Door>(&mut doors);
        let mut houses = [0, door.0 as u64];
        let house = place::<House>(&mut houses);
        let mut words = [0, 0, house.0 as u64];
        let hill = place::<Hill>(&mut words);
        // SAFETY: as above.
        unsafe {
            let found = hill.along(Hill::DOOR);
            assert_eq!(found, Some(door));
            assert_eq!(found.unwrap().get(Door::OPEN), 1);
            house.set(House::DOOR, At::new(0));
            assert_eq!(hill.along(Hill::DOOR), None);
        }
    }

    #[test]
    fn a_struct_inside_another_leads_back_out() {
        let hill = At::<Hill>::new(0x1000);
        let well: At<Well> = hill.within(Hill::WELL);
        assert_eq!(well.0, 0x1018);
        assert_eq!(well.outer(Hill::WELL), hill);
        assert_eq!(Hill::WELL.then(Well::DEPTH).at(), 0x1c);
    }

    #[test]
    fn rows_and_repeated_fields_sit_a_set_way_apart() {
        assert_eq!(At::<House>::new(0x1000).nth(3).0, 0x1030);
        assert_eq!(Hill::STEPS.nth(2, 0x10).at(), 0x40);
        assert_eq!(Hill::STEPS.end(), 0x28);
    }

    #[test]
    fn every_field_is_listed_with_its_struct() {
        let listed: Vec<_> = (FIELDS.iter()).map(|f| (f.of, f.name, f.steps)).collect();
        let expected: [(&str, &str, &[usize]); 9] = [
            ("Hill", "HEIGHT", &[0x8]),
            ("Hill", "HOUSE", &[0x10]),
            ("Hill", "WELL", &[0x18]),
            ("Hill", "DOOR", &[0x10, 0x8]),
            ("Hill", "STEPS", &[0x20]),
            ("House", "SIZE", &[0x10]),
            ("House", "DOOR", &[0x8]),
            ("Well", "DEPTH", &[0x4]),
            ("Door", "OPEN", &[0x1]),
        ];
        assert_eq!(listed, expected);
    }

    #[test]
    fn a_host_tool_reads_a_field_out_of_bytes() {
        let hill = At::<Hill>::from(0x1000);
        assert_eq!(Hill::STEPS.span(hill), (0x1020, 8));
        let mut bytes = vec![0; 0x28];
        bytes[0x8..0xc].copy_from_slice(&7u32.to_le_bytes());
        bytes[0x10..0x18].copy_from_slice(&0x2000u64.to_le_bytes());
        bytes[0x20..0x28].copy_from_slice(&[1.5f32, -2.0].bytes());
        assert_eq!(Hill::HEIGHT.read(&bytes), 7);
        assert_eq!(Hill::HOUSE.read(&bytes).addr(), 0x2000);
        assert_eq!(Hill::STEPS.read(&bytes), [1.5, -2.0]);
        assert!(!hill.is_null() && At::<Hill>::from(0).is_null());
    }
}
