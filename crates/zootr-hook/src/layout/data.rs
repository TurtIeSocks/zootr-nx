//! GameData: a table of values for each type, and each placement's own key.

use core::marker::PhantomData;

use super::{At, Field, InRows};

super::layout! {
    /// The GameData manager.
    GameData {
        /// One for each type, as its [`Kind`] says.
        TABLES: Table = 0x8,
        /// The BoolExps', whose rows are [`Exp`]s.
        EXPS: Table = 0xc30,
        KEY_COUNT: u32 = 0xc58,
        /// Sorted by key.
        KEYS: At<Key> = 0xc60,
    }

    Table [0x60] {
        COUNT: u32 = 0x8,
        /// As its [`Kind`] says.
        ROWS: At<Rows> = 0x10,
        /// Each name's hash, then its value's row.
        MAP: At<[u32; 2]> = 0x18,
        MAP_SIZE: u32 = 0x24,
    }

    Rows {}

    /// A placement's own value: 0 while it's whole, more once it broke.
    Key [0x10] {
        PLACED: u64 = 0x0,
        VALUE: u8 = 0xc,
    }

    /// A BoolExp's program.
    Exp [0x18] {
        COUNT: u32 = 0x8,
        OPS: At<Op> = 0x10,
    }

    Op [0xc] {
        VALUE: u32 = 0x0,
        HASH: u32 = 0x4,
        KIND: u8 = 0x8,
    }

    BoolRow [0x18] { VALUE: Bool = 0x16, }
    /// A UInt's and a Float's too.
    IntRow [0x28] { VALUE: Int = 0x1c, }
    IntArrayRow [0x40] { VALUE: Array<u32> = 0x20, }
    EnumRow [0x38] { VALUE: Int = 0x1c, }
    EnumArrayRow [0x50] { VALUE: Array<u32> = 0x20, }
    Vector3Row [0x40] { VALUE: Vector3 = 0x24, }
    String16Row [0x78] { VALUE: String16 = 0x44, }
    /// A WString16's too.
    String32Row [0xa8] { VALUE: String32 = 0x54, }
    String64Row [0x108] { VALUE: String64 = 0x74, }
    String64ArrayRow [0x90] { VALUE: Array<String64Item> = 0x70, }
    BinaryRow [0x48] { VALUE: Binary = 0x18, }
    /// A UInt64's too.
    Int64Row [0x30] { VALUE: Int64 = 0x20, }
    Int64ArrayRow [0x48] { VALUE: Array<u64> = 0x28, }
    WString16ArrayRow [0x70] { VALUE: Array<WString16Item> = 0x50, }

    Bool { NOW: u8 = 0x0, }
    /// Any number of 4 bytes.
    Int {
        NOW: i32 = 0x0,
        SAVED: i32 = 0x4,
    }
    Array<T> {
        LEN: usize = 0x0,
        VALUES: At<T> = 0x8,
        SAVED: Array<T> = 0x10,
    }
    Vector3 { NOW: [f32; 3] = 0x0, }
    String16 { NOW: [u8; 16] = 0x0, }
    String32 { NOW: [u8; 32] = 0x0, }
    /// Its NUL included.
    String64 {
        /// The first byte, 0 when it's empty.
        FIRST: u8 = 0x0,
        NOW: [u8; 64] = 0x0,
        SAVED_FIRST: u8 = 0x50,
        SAVED: [u8; 64] = 0x50,
    }
    String64Item [0x50] { TEXT: [u8; 64] = 0xc, }
    Binary {
        ROOM: usize = 0x0,
        BYTES: At<u8> = 0x8,
        SIZE: usize = 0x10,
        SAVED: Binary = 0x18,
    }
    Int64 { NOW: u64 = 0x0, }
    WString16Item [0x30] { TEXT: [u8; 32] = 0xc, }
}

impl<T> At<Array<T>> {
    /// Its values, or `None` with no list of them.
    ///
    /// # Safety
    /// This is an array of GameData's, and the slice is gone before the game
    /// changes it.
    #[inline(always)]
    pub unsafe fn values<'a>(self) -> Option<&'a mut [T]> {
        let len = unsafe { self.get(Array::LEN) };
        let values = unsafe { self.get(Array::VALUES) };
        (!values.is_null()).then(|| unsafe { core::slice::from_raw_parts_mut(values.ptr(), len) })
    }
}

/// A type of GameData's, its value a `V`: its table's place in
/// [`GameData::TABLES`], how far one of its rows is from the next, and where
/// in each the value is.
pub struct Kind<V>(pub (usize, usize, usize), PhantomData<V>);

impl<V> Kind<V> {
    const fn new<R: InRows>(table: usize, value: Field<R, V>) -> Self {
        Self((table, R::SIZE, value.at()), PhantomData)
    }
}

// Two more, BoolArray and BinaryArray, have no layout confirmed.
pub const BOOL: Kind<Bool> = Kind::new(0, BoolRow::VALUE);
pub const INT: Kind<Int> = Kind::new(2, IntRow::VALUE);
pub const INT_ARRAY: Kind<Array<u32>> = Kind::new(3, IntArrayRow::VALUE);
pub const FLOAT: Kind<Int> = Kind::new(4, IntRow::VALUE);
pub const FLOAT_ARRAY: Kind<Array<u32>> = Kind::new(5, IntArrayRow::VALUE);
pub const ENUM: Kind<Int> = Kind::new(6, EnumRow::VALUE);
pub const ENUM_ARRAY: Kind<Array<u32>> = Kind::new(7, EnumArrayRow::VALUE);
pub const VECTOR3: Kind<Vector3> = Kind::new(10, Vector3Row::VALUE);
pub const STRING16: Kind<String16> = Kind::new(12, String16Row::VALUE);
pub const STRING32: Kind<String32> = Kind::new(14, String32Row::VALUE);
pub const STRING64: Kind<String64> = Kind::new(16, String64Row::VALUE);
pub const STRING64_ARRAY: Kind<Array<String64Item>> = Kind::new(17, String64ArrayRow::VALUE);
pub const BINARY: Kind<Binary> = Kind::new(18, BinaryRow::VALUE);
pub const UINT: Kind<Int> = Kind::new(20, IntRow::VALUE);
pub const UINT_ARRAY: Kind<Array<u32>> = Kind::new(21, IntArrayRow::VALUE);
pub const INT64: Kind<Int64> = Kind::new(22, Int64Row::VALUE);
pub const INT64_ARRAY: Kind<Array<u64>> = Kind::new(23, Int64ArrayRow::VALUE);
pub const UINT64: Kind<Int64> = Kind::new(24, Int64Row::VALUE);
pub const UINT64_ARRAY: Kind<Array<u64>> = Kind::new(25, Int64ArrayRow::VALUE);
pub const WSTRING16: Kind<String32> = Kind::new(26, String32Row::VALUE);
pub const WSTRING16_ARRAY: Kind<Array<WString16Item>> = Kind::new(27, WString16ArrayRow::VALUE);
