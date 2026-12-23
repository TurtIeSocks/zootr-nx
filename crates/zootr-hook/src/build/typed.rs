//! Offsets that say what's there: a function's with what it takes and gives
//! back, a global's with what it points at. Each is still one number.

use core::fmt;
use core::marker::PhantomData;

use crate::layout::{At, step};

/// Where a function of the game's starts in `main`, `F` the fn pointer it's
/// called as.
#[repr(transparent)]
pub struct Func<F>(u32, PhantomData<F>);

/// Where `main` keeps a pointer to a `T`, or to a pointer to one: the slots
/// in the GOT are a `Global<Pointers<T>>`.
#[repr(transparent)]
pub struct Global<T>(u32, PhantomData<T>);

impl<F: Copy> Func<F> {
    /// The function in the `main` loaded at `main`.
    ///
    /// # Safety
    /// This build's `main` is there, and has an `F` at this offset.
    #[inline(always)]
    pub unsafe fn of(self, main: usize) -> F {
        const { assert!(size_of::<F>() == size_of::<usize>()) };
        unsafe { core::mem::transmute_copy(&(main + self.0 as usize)) }
    }
}

impl<T> Global<T> {
    /// What it points at in the `main` loaded at `main`, or `None` before
    /// the game has made it.
    ///
    /// # Safety
    /// This build's `main` is there.
    #[inline(always)]
    pub unsafe fn of(self, main: usize) -> Option<At<T>> {
        unsafe { step(main, self.0 as usize) }.map(At::new)
    }
}

/// What both are besides: a number. By hand, since a derive would ask the
/// same of the type, which only says what's there.
macro_rules! number {
    ($($Offset:ident)*) => {$(
        impl<T> $Offset<T> {
            pub const fn new(at: u32) -> Self {
                Self(at, PhantomData)
            }

            /// How far into `main` it is.
            pub const fn at(self) -> u32 {
                self.0
            }
        }
        impl<T> Clone for $Offset<T> {
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<T> Copy for $Offset<T> {}
        impl<T> PartialEq for $Offset<T> {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }
        impl<T> fmt::Debug for $Offset<T> {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "{:#x}", self.0)
            }
        }
    )*};
}

number! { Func Global }

/// A group of the [`Build`](super::Build) whose rows say what's there.
/// `name(taken: Type) -> Type;` is a function the hook calls, and `name:
/// Type;` anything else. Makes the group, and each row's type under the
/// row's name, for [`Offsets`](super::Offsets).
macro_rules! typed {
    ($(#[$doc:meta])* $Group:ident {$(
        $(#[$about:meta])*
        $row:ident $(($($taken:tt: $of:ty),*) $(-> $back:ty)?)? $(: $what:ty)?;
    )*}) => {
        $(
            #[allow(non_camel_case_types)]
            pub type $row = $($crate::build::Func<
                unsafe extern "C" fn($($taken: $of),*) $(-> $back)?
            >)? $($what)?;
        )*

        $(#[$doc])*
        #[repr(C)]
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $Group {
            $($(#[$about])* pub $row: $row,)*
        }
    };
}

pub(super) use typed;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{At, Pointers};

    /// A made-up struct.
    pub struct Well(u32);

    typed! {
        /// A made-up group.
        Fakes {
            /// Raises the water by `by` and says how high it is.
            raise(well: At<Well>, _: usize, by: u32) -> u32;
            drain(well: At<Well>);
            well: Global<Well>;
            wells: Global<Pointers<Well>>;
            name: u32;
        }
    }

    const FAKES: Fakes = Fakes {
        raise: Func::new(0x40),
        drain: Func::new(0x40),
        well: Global::new(0x8),
        wells: Global::new(0x10),
        name: 0x1234,
    };

    unsafe extern "C" fn raise_it(well: At<Well>, _: usize, by: u32) -> u32 {
        unsafe {
            (*well.ptr()).0 += by;
            (*well.ptr()).0
        }
    }

    unsafe extern "C" fn drain_it(well: At<Well>) {
        unsafe { (*well.ptr()).0 = 0 }
    }

    #[test]
    fn a_function_is_called_as_its_row_says() {
        let mut well = Well(3);
        let at = At::new(&raw mut well as usize);
        // Each image starts 0x40 before its function.
        let image = |function: usize| function - 0x40;
        // SAFETY: the functions are the rows' types, the well outlives them.
        unsafe {
            let raise = FAKES.raise.of(image(raise_it as *const () as usize));
            assert_eq!(raise(at, 0, 4), 7);
            FAKES.drain.of(image(drain_it as *const () as usize))(at);
        }
        assert_eq!(well.0, 0);
    }

    #[test]
    fn a_global_leads_to_what_its_row_says() {
        let mut well = Well(5);
        let mut cell = &raw mut well as usize;
        let image = [0, &raw mut well as usize, &raw mut cell as usize];
        let main = image.as_ptr() as usize;
        // SAFETY: the image, the cell and the well outlive the reads.
        unsafe {
            assert_eq!((*FAKES.well.of(main).unwrap().ptr()).0, 5);
            let first = FAKES.wells.of(main).unwrap().pick(0).unwrap();
            assert_eq!((*first.ptr()).0, 5);
            assert_eq!(Global::<Well>::new(0).of(main), None);
        }
    }

    #[test]
    fn a_row_is_still_one_number() {
        assert_eq!(size_of::<Fakes>(), 5 * size_of::<u32>());
        assert_eq!((FAKES.raise.at(), FAKES.wells.at()), (0x40, 0x10));
        assert_eq!(FAKES.raise, Func::new(0x40));
        assert_ne!(FAKES.well, Global::new(0x9));
        assert_eq!(
            format!("{FAKES:?}"),
            "Fakes { raise: 0x40, drain: 0x40, well: 0x8, wells: 0x10, name: 4660 }"
        );
    }
}
