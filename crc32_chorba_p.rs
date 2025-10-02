/* crc32_chorba_p.rs -- crc32 chorba interface
 * Copyright (C) 2021 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* Size thresholds for Chorba algorithm variants */
pub const CHORBA_LARGE_THRESHOLD: usize = size_of::<chorba_word_t>() * 64 * 1024;
pub const CHORBA_MEDIUM_UPPER_THRESHOLD: usize = 32768;
pub const CHORBA_MEDIUM_LOWER_THRESHOLD: usize = 8192;
pub const CHORBA_SMALL_THRESHOLD_64BIT: usize = 72;
#[cfg(target_pointer_width = "64")]
mod word {
    pub const CHORBA_SMALL_THRESHOLD: usize = 72;
    pub const CHORBA_W: usize = 8;
    pub type chorba_word_t = u64;
}
#[cfg(not(target_pointer_width = "64"))]
mod word {
    pub const CHORBA_SMALL_THRESHOLD: usize = 80;
    pub const CHORBA_W: usize = 4;
    pub type chorba_word_t = u32;
}
pub use word::*;

macro_rules! CHORBA_WORD_FROM_LE {
    ($word:expr) => { chorba_word_t::from_le($word) };
}
#[allow(unused_imports)]
pub(crate) use CHORBA_WORD_FROM_LE;

#[cfg(not(feature = "without_chorba"))]
#[allow(unused_imports)]
pub use crate::crc32_chorba_c::{crc32_chorba_118960_nondestructive, crc32_chorba_32768_nondestructive, crc32_chorba_small_nondestructive, crc32_chorba_small_nondestructive_32bit};
