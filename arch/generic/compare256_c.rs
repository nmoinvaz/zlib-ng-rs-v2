/* compare256.rs -- 256 byte memory comparison with match length return
 * Copyright (C) 2020 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::zng_first_diff_byte64;
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};

/* 8-bit integer comparison for hardware without unaligned loads */
#[inline]
unsafe fn compare256_8_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        if *src0 != *src1 {
            return len;
        }
        if *src0.add(1) != *src1.add(1) {
            return len + 1;
        }
        if *src0.add(2) != *src1.add(2) {
            return len + 2;
        }
        if *src0.add(3) != *src1.add(3) {
            return len + 3;
        }
        if *src0.add(4) != *src1.add(4) {
            return len + 4;
        }
        if *src0.add(5) != *src1.add(5) {
            return len + 5;
        }
        if *src0.add(6) != *src1.add(6) {
            return len + 6;
        }
        if *src0.add(7) != *src1.add(7) {
            return len + 7;
        }
        src0 = src0.add(8);
        src1 = src1.add(8);
        len += 8;
        if len >= 256 {
            break;
        }
    }

    256
}

/* 64-bit integer comparison for hardware with unaligned loads */
#[inline]
unsafe fn compare256_64_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        let mut sv: u64 = zng_memread_8(src0);
        let mut mv: u64 = zng_memread_8(src1);
        let mut diff: u64 = sv ^ mv;
        if diff != 0 {
            return len + zng_first_diff_byte64(diff);
        }
        src0 = src0.add(8);
        src1 = src1.add(8);
        len += 8;

        sv = zng_memread_8(src0);
        mv = zng_memread_8(src1);
        diff = sv ^ mv;
        if diff != 0 {
            return len + zng_first_diff_byte64(diff);
        }
        src0 = src0.add(8);
        src1 = src1.add(8);
        len += 8;
        if len >= 256 {
            break;
        }
    }

    256
}

#[inline(always)]
unsafe fn COMPARE256(src0: *const u8, src1: *const u8) -> u32 {
    if OPTIMAL_CMP == 8 { compare256_8_static(src0, src1) } else { compare256_64_static(src0, src1) }
}

#[cfg(feature = "with_all_fallbacks")]
pub unsafe fn compare256_8(src0: *const u8, src1: *const u8) -> u32 {
    compare256_8_static(src0, src1)
}

#[cfg(feature = "with_all_fallbacks")]
pub unsafe fn compare256_64(src0: *const u8, src1: *const u8) -> u32 {
    compare256_64_static(src0, src1)
}

pub unsafe fn compare256_c(src0: *const u8, src1: *const u8) -> u32 {
    COMPARE256(src0, src1)
}

// Generate longest_match_c
match_tpl!(longest_match_c, COMPARE256, false);

// Generate longest_match_slow_c
match_tpl!(longest_match_slow_c, COMPARE256, true);
