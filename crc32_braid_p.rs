/* Define N */
pub const N: usize = 5;
const _: () = assert!(N >= 1 && N <= 6, "N must be in 1..6");

/*
  Define W and the associated z_word_t type, and choose the tables for N and W.
 */
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "powerpc64"))]
mod word {
    pub const W: usize = 8;
    pub type z_word_t = u64;
    pub use crate::crc32_braid_tbl::n5w8::{crc_braid_big_table, crc_braid_table};
    pub use crate::crc32_braid_tbl::w8::crc_big_table;
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "powerpc64")))]
mod word {
    pub const W: usize = 4;
    pub type z_word_t = u32;
    pub use crate::crc32_braid_tbl::n5w4::{crc_braid_big_table, crc_braid_table};
    pub use crate::crc32_braid_tbl::w4::crc_big_table;
}
pub use word::*;

/* CRC polynomial. */
pub const POLY: u32 = 0xedb88320; /* p(x) reflected, with x^32 implied */
