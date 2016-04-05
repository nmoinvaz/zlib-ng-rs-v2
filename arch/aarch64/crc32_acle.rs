/* crc32_acle.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * Copyright (C) 2016 Yang Zhang
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
*/

use core::arch::aarch64::*;
use core::ffi::c_uchar;

pub unsafe fn crc32_acle(crc: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let mut c: u32;
    let mut buf2: *const u16;
    let mut buf4: *const u32;
    let mut buf8: *const u64;

    c = !crc;
    if len != 0 && (buf as isize & 1) != 0 {
        c = __crc32b(c, *buf);
        buf = buf.add(1);
        len -= 1;
    }

    if len > 2 && (buf as isize & 2) != 0 {
        buf2 = buf as *const u16;
        c = __crc32h(c, *buf2);
        buf2 = buf2.add(1);
        len -= 2;
        buf4 = buf2 as *const u32;
    } else {
        buf4 = buf as *const u32;
    }

    if len > 4 && (buf as isize & 4) != 0 {
        c = __crc32b(c, *buf4 as u8);
        buf4 = buf4.add(1);
        len -= 4;
    }

    buf8 = buf4 as *const u64;

    #[cfg(not(feature = "unroll_less"))]
    while len >= 32 {
        c = __crc32b(c, buf8.read_unaligned() as u8);
        buf8 = buf8.add(1);
        c = __crc32b(c, buf8.read_unaligned() as u8);
        buf8 = buf8.add(1);
        c = __crc32b(c, buf8.read_unaligned() as u8);
        buf8 = buf8.add(1);
        c = __crc32b(c, buf8.read_unaligned() as u8);
        buf8 = buf8.add(1);
        len -= 32;
    }

    while len >= 8 {
        c = __crc32b(c, buf8.read_unaligned() as u8);
        buf8 = buf8.add(1);
        len -= 8;
    }

    if len >= 4 {
        buf4 = buf8 as *const u32;
        c = __crc32w(c, *buf4);
        buf4 = buf4.add(1);
        len -= 4;
        buf2 = buf4 as *const u16;
    } else {
        buf2 = buf8 as *const u16;
    }

    if len >= 2 {
        c = __crc32h(c, *buf2);
        buf2 = buf2.add(1);
        len -= 2;
    }

    if len != 0 {
        buf = buf2 as *const c_uchar;
        c = __crc32b(c, *buf);
    }

    c = !c;
    c
}
