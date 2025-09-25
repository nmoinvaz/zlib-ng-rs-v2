/* crc32_armv8.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * Copyright (C) 2016 Yang Zhang
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::acle_intrins::*;
use crate::crc32::crc32_fold;
use crate::zbuild::UNLIKELY;
use core::ptr::copy_nonoverlapping;

#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_armv8(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let mut c: u32;
    let mut buf2: u16;
    let mut buf4: u32;
    let mut buf8: u64;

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

        if len >= size_of::<u16>() && (buf as usize & (size_of::<u32>() - 1)) != 0 {
            buf2 = *(buf as *const u16);
            c = __crc32h(c, buf2);
            buf = buf.add(size_of::<u16>());
            len -= size_of::<u16>();
        }

        if len >= size_of::<u32>() && (buf as usize & (size_of::<u64>() - 1)) != 0 {
            buf4 = *(buf as *const u32);
            c = __crc32w(c, buf4);
            buf = buf.add(size_of::<u32>());
            len -= size_of::<u32>();
        }
    }

    while len >= size_of::<u64>() {
        buf8 = *(buf as *const u64);
        c = __crc32d(c, buf8);
        buf = buf.add(size_of::<u64>());
        len -= size_of::<u64>();
    }

    if len & size_of::<u32>() != 0 {
        buf4 = *(buf as *const u32);
        c = __crc32w(c, buf4);
        buf = buf.add(size_of::<u32>());
    }

    if len & size_of::<u16>() != 0 {
        buf2 = *(buf as *const u16);
        c = __crc32h(c, buf2);
        buf = buf.add(size_of::<u16>());
    }

    if len & size_of::<u8>() != 0 {
        c = __crc32b(c, *buf);
    }

    c = !c;
    c
}

/* Note: Based on generic crc32_fold_* implementation with functable call replaced by direct call. */
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_fold_copy_armv8(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = crc32_armv8((*crc).value, src, len);
    copy_nonoverlapping(src, dst, len);
}

#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_fold_armv8(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32) {
    Z_UNUSED!(init_crc);
    (*crc).value = crc32_armv8((*crc).value, src, len);
}
