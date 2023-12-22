/* crc32_acle.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * Copyright (C) 2016 Yang Zhang
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
*/

use crate::acle_intrins::*;
use crate::zbuild::UNLIKELY;
use core::ffi::c_uchar;

#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_acle(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let mut c: u32;
    let mut buf2: *const u16;
    let mut buf4: *const u32;
    let mut buf8: *const u64;

    c = !crc;

    if UNLIKELY(len == 1) {
        c = __crc32b(c, *buf);
        c = !c;
        return c;
    }

    if buf as usize & (size_of::<u64>() - 1) != 0 {
        if len != 0 && (buf as usize & 1) != 0 {
            c = __crc32b(c, *buf);
            buf = buf.add(1);
            len -= 1;
        }

        if len >= size_of::<u16>() && (buf as usize & size_of::<u16>()) != 0 {
            buf2 = buf as *const u16;
            c = __crc32h(c, *buf2);
            buf2 = buf2.add(1);
            len -= size_of::<u16>();
            buf4 = buf2 as *const u32;
        } else {
            buf4 = buf as *const u32;
        }

        if len >= size_of::<u32>() && (buf as usize & size_of::<u32>()) != 0 {
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            len -= size_of::<u32>();
        }

        buf8 = buf4 as *const u64;
    } else {
        buf8 = buf as *const u64;
    }

    while len >= size_of::<u64>() {
        c = __crc32d(c, buf8.read_unaligned());
        buf8 = buf8.add(1);
        len -= size_of::<u64>();
    }

    if len >= size_of::<u32>() {
        buf4 = buf8 as *const u32;
        c = __crc32w(c, *buf4);
        buf4 = buf4.add(1);
        len -= size_of::<u32>();
        buf2 = buf4 as *const u16;
    } else {
        buf2 = buf8 as *const u16;
    }

    if len >= size_of::<u16>() {
        c = __crc32h(c, *buf2);
        buf2 = buf2.add(1);
        len -= size_of::<u16>();
    }

    buf = buf2 as *const c_uchar;
    if len != 0 {
        c = __crc32b(c, *buf);
    }

    c = !c;
    c
}
