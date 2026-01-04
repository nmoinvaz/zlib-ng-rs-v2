/* crc32_armv8.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * Copyright (C) 2016 Yang Zhang
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::acle_intrins::*;
use crate::zbuild::UNLIKELY;
use core::ptr::copy_nonoverlapping;

#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_armv8(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let mut c: u32 = !crc;

    if UNLIKELY(len == 1) {
        c = __crc32b(c, *buf);
        c = !c;
        return c;
    }

    let align_diff: usize = ALIGN_DIFF!(buf, 8);
    if align_diff != 0 {
        if len != 0 && (align_diff & 1) != 0 {
            c = __crc32b(c, *buf);
            buf = buf.add(1);
            len -= 1;
        }

        if len >= 2 && (align_diff & 2) != 0 {
            c = __crc32h(c, *(buf as *const u16));
            buf = buf.add(2);
            len -= 2;
        }

        if len >= 4 && (align_diff & 4) != 0 {
            c = __crc32w(c, *(buf as *const u32));
            buf = buf.add(4);
            len -= 4;
        }
    }

    while len >= 8 {
        c = __crc32d(c, *(buf as *const u64));
        buf = buf.add(8);
        len -= 8;
    }

    if len & 4 != 0 {
        c = __crc32w(c, *(buf as *const u32));
        buf = buf.add(4);
    }

    if len & 2 != 0 {
        c = __crc32h(c, *(buf as *const u16));
        buf = buf.add(2);
    }

    if len & 1 != 0 {
        c = __crc32b(c, *buf);
    }

    c = !c;
    c
}

#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_copy_armv8(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_armv8(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
