/* crc32_p.rs -- Private inline functions and macros shared with
 *              different computation of the CRC-32 checksum
 *              of a data stream.
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_braid_tbl::crc_table;
use core::ptr::copy_nonoverlapping;

macro_rules! CRC_DO1 {
    ($c:ident, $buf:ident) => {
        $c = crc_table[(($c ^ *$buf as u32) & 0xff) as usize] ^ ($c >> 8);
        $buf = $buf.add(1);
    };
}
macro_rules! CRC_DO8 {
    ($c:ident, $buf:ident) => {
        CRC_DO1!($c, $buf); CRC_DO1!($c, $buf); CRC_DO1!($c, $buf); CRC_DO1!($c, $buf); CRC_DO1!($c, $buf); CRC_DO1!($c, $buf); CRC_DO1!($c, $buf); CRC_DO1!($c, $buf);
    };
}
pub(crate) use CRC_DO1;

#[inline(always)]
pub unsafe fn crc32_copy_small<const COPY: bool>(crc: u32, dst: *mut u8, mut buf: *const u8, mut len: usize) -> u32 {
    let mut c: u32 = crc;
    if COPY {
        copy_nonoverlapping(buf, dst, len);
    }
    while len >= 8 {
        len -= 8;
        CRC_DO8!(c, buf);
    }
    while len != 0 {
        len -= 1;
        CRC_DO1!(c, buf);
    }

    !c
}
