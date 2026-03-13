/* crc32_armv8.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * Copyright (C) 2016 Yang Zhang
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::acle_intrins::*;
use crate::crc32_armv8_p::*;
use crate::zbuild::{OPTIMAL_CMP, UNLIKELY};
use core::ptr::{copy_nonoverlapping, null_mut};

#[inline]
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
unsafe fn crc32_copy_impl<const COPY: bool>(crc: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
    let mut c: u32 = !crc;

    if UNLIKELY(len == 1) {
        if COPY {
            *dst = *src;
        }
        c = __crc32b(c, *src);
        return !c;
    }

    /* Align to 8-byte boundary for tail processing */
    let align_diff: usize = ALIGN_DIFF!(src, 8);
    if align_diff != 0 {
        c = crc32_armv8_align::<COPY>(c, &mut dst, &mut src, &mut len, align_diff);
    }

    while len >= 64 {
        let d0: u64 = *(src as *const u64);
        let d1: u64 = *(src.add(8) as *const u64);
        let d2: u64 = *(src.add(16) as *const u64);
        let d3: u64 = *(src.add(24) as *const u64);
        let d4: u64 = *(src.add(32) as *const u64);
        let d5: u64 = *(src.add(40) as *const u64);
        let d6: u64 = *(src.add(48) as *const u64);
        let d7: u64 = *(src.add(56) as *const u64);

        if COPY {
            copy_nonoverlapping(&raw const d0 as *const u8, dst, 8);
            copy_nonoverlapping(&raw const d1 as *const u8, dst.add(8), 8);
            copy_nonoverlapping(&raw const d2 as *const u8, dst.add(16), 8);
            copy_nonoverlapping(&raw const d3 as *const u8, dst.add(24), 8);
            copy_nonoverlapping(&raw const d4 as *const u8, dst.add(32), 8);
            copy_nonoverlapping(&raw const d5 as *const u8, dst.add(40), 8);
            copy_nonoverlapping(&raw const d6 as *const u8, dst.add(48), 8);
            copy_nonoverlapping(&raw const d7 as *const u8, dst.add(56), 8);
            dst = dst.add(64);
        }

        c = __crc32d(c, d0);
        c = __crc32d(c, d1);
        c = __crc32d(c, d2);
        c = __crc32d(c, d3);
        c = __crc32d(c, d4);
        c = __crc32d(c, d5);
        c = __crc32d(c, d6);
        c = __crc32d(c, d7);

        src = src.add(64);
        len -= 64;
    }

    crc32_armv8_tail::<COPY>(c, dst, src, len)
}

#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_armv8(crc: u32, buf: *const u8, len: usize) -> u32 {
    crc32_copy_impl::<false>(crc, null_mut(), buf, len)
}

#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_copy_armv8(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    if OPTIMAL_CMP >= 32 {
        crc32_copy_impl::<true>(crc, dst, src, len)
    } else {
        /* Without unaligned access, interleaved stores get decomposed into byte ops */
        crc = crc32_armv8(crc, src, len);
        copy_nonoverlapping(src, dst, len);
        crc
    }
}
