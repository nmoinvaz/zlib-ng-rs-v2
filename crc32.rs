/* crc32.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012, 2016, 2018 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Thanks to Rodney Brown <rbrown64@csc.com.au> for his contribution of faster
 * CRC methods: exclusive-oring 32 bits of data at a time, and pre-computing
 * tables for updating the shift register in one step with three exclusive-ors
 * instead of four steps with four exclusive-ors.  This results in about a
 * factor of two increase in speed on a Power PC G4 (PPC7455) using gcc -O3.
 */

use crate::crc32_tbl::*;
use crate::functable::functable;
use core::ffi::c_uchar;
#[cfg(feature = "zlib_compat")]
use core::ffi::{c_uint, c_ulong};

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("get_crc_table")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_get_crc_table")))]
pub unsafe extern "C" fn get_crc_table() -> *const u32 {
    &raw const crc_table as *const u32
}

/* ========================================================================= */
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_z"))]
pub unsafe extern "C" fn crc32_z(crc: c_ulong, buf: *const c_uchar, len: usize) -> c_ulong {
    if buf.is_null() {
        return 0;
    }

    (functable.get().crc32)(crc as u32, buf, len as u64) as c_ulong
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32_z"))]
pub unsafe extern "C" fn crc32_z(crc: u32, buf: *const c_uchar, len: usize) -> u32 {
    if buf.is_null() {
        return 0;
    }

    (functable.get().crc32)(crc, buf, len as u64)
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32"))]
pub unsafe extern "C" fn crc32(crc: c_ulong, buf: *const c_uchar, len: c_uint) -> c_ulong {
    crc32_z(crc as u32 as c_ulong, buf, len as usize)
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32"))]
pub unsafe extern "C" fn crc32(crc: u32, buf: *const c_uchar, len: u32) -> u32 {
    crc32_z(crc, buf, len as usize)
}

/* ========================================================================= */
#[cfg(target_endian = "little")]
macro_rules! DOSWAP {
    ($crc:expr) => { $crc };
}
#[cfg(target_endian = "little")]
macro_rules! DO1 {
    ($c:ident, $buf:ident) => {
        $c = crc_table[0][(($c ^ *$buf as u32) & 0xff) as usize] ^ ($c >> 8);
        $buf = $buf.add(1);
    };
}
#[cfg(target_endian = "little")]
macro_rules! DO4 {
    ($c:ident, $buf4:ident) => {
        $c ^= *$buf4;
        $buf4 = $buf4.add(1);
        $c = crc_table[3][($c & 0xff) as usize] ^ crc_table[2][(($c >> 8) & 0xff) as usize] ^
            crc_table[1][(($c >> 16) & 0xff) as usize] ^ crc_table[0][($c >> 24) as usize];
    };
}
#[cfg(target_endian = "big")]
macro_rules! DOSWAP {
    ($crc:expr) => { ZSWAP32!($crc) };
}
#[cfg(target_endian = "big")]
macro_rules! DO1 {
    ($c:ident, $buf:ident) => {
        $c = crc_table[4][(($c >> 24) ^ *$buf as u32) as usize] ^ ($c << 8);
        $buf = $buf.add(1);
    };
}
#[cfg(target_endian = "big")]
macro_rules! DO4 {
    ($c:ident, $buf4:ident) => {
        $c ^= *$buf4;
        $buf4 = $buf4.add(1);
        $c = crc_table[4][($c & 0xff) as usize] ^ crc_table[5][(($c >> 8) & 0xff) as usize] ^
            crc_table[6][(($c >> 16) & 0xff) as usize] ^ crc_table[7][($c >> 24) as usize];
    };
}
#[cfg(feature = "unroll_more")]
macro_rules! DO32 {
    ($c:ident, $buf4:ident) => {
        DO4!($c, $buf4); DO4!($c, $buf4); DO4!($c, $buf4); DO4!($c, $buf4);
        DO4!($c, $buf4); DO4!($c, $buf4); DO4!($c, $buf4); DO4!($c, $buf4);
    };
}

/* ========================================================================= */
pub unsafe fn crc32_byfour(crc: u32, mut buf: *const c_uchar, mut len: u64) -> u32 {
    let mut c: u32;
    let mut buf4: *const u32;

    c = DOSWAP!(crc);
    c = !c;
    while len != 0 && buf as usize & 3 != 0 {
        DO1!(c, buf);
        len -= 1;
    }

    buf4 = buf as *const u32;

    #[cfg(feature = "unroll_more")]
    while len >= 32 {
        DO32!(c, buf4);
        len -= 32;
    }

    while len >= 4 {
        DO4!(c, buf4);
        len -= 4;
    }
    buf = buf4 as *const c_uchar;

    while len != 0 {
        DO1!(c, buf);
        len -= 1;
    }
    c = !c;
    DOSWAP!(c)
}
