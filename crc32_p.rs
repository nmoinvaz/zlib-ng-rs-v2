/* crc32_p.rs -- Private inline functions and macros shared with
 *              different computation of the CRC-32 checksum
 *              of a data stream.
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_braid_tbl::crc_table;
use core::ptr::copy_nonoverlapping;

macro_rules! CRC_DO1 {
    ($c:expr, $buf:expr, $i:expr) => {
        $c = crc_table[(($c ^ *$buf.add($i) as u32) & 0xff) as usize] ^ ($c >> 8)
    };
}
macro_rules! CRC_DO2 {
    ($c:expr, $buf:expr, $i:expr) => {{ CRC_DO1!($c, $buf, $i); CRC_DO1!($c, $buf, $i + 1); }};
}
macro_rules! CRC_DO4 {
    ($c:expr, $buf:expr, $i:expr) => {{ CRC_DO2!($c, $buf, $i); CRC_DO2!($c, $buf, $i + 2); }};
}
macro_rules! CRC_DO8 {
    ($c:expr, $buf:expr, $i:expr) => {{ CRC_DO4!($c, $buf, $i); CRC_DO4!($c, $buf, $i + 4); }};
}

#[inline(always)]
pub unsafe fn crc32_copy_small<const MAX_LEN: usize, const COPY: bool>(mut crc: u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize) -> u32 {
    if MAX_LEN >= 8 {
        while len >= 8 {
            if COPY {
                copy_nonoverlapping(buf, dst, 8);
                dst = dst.add(8);
            }
            CRC_DO8!(crc, buf, 0);
            buf = buf.add(8);
            len -= 8;
        }
    }
    if len & 4 != 0 {
        if COPY {
            copy_nonoverlapping(buf, dst, 4);
            dst = dst.add(4);
        }
        CRC_DO4!(crc, buf, 0);
        buf = buf.add(4);
    }
    if len & 2 != 0 {
        if COPY {
            copy_nonoverlapping(buf, dst, 2);
            dst = dst.add(2);
        }
        CRC_DO2!(crc, buf, 0);
        buf = buf.add(2);
    }
    if len & 1 != 0 {
        if COPY {
            *dst = *buf;
        }
        CRC_DO1!(crc, buf, 0);
    }

    crc
}
