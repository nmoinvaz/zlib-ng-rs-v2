/* compare256_rle.rs -- 256 byte run-length encoding comparison
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::fallback_builtins::zng_first_diff_byte64;
use crate::zmemory::*;

pub type compare256_rle_func = unsafe fn(src0: *const u8, src1: *const u8) -> u32;

/* 8-bit RLE comparison for hardware without unaligned loads */
#[inline(always)]
pub unsafe fn compare256_rle_8(src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;
    let val: u8 = *src0;

    loop {
        if val != *src1 {
            return len;
        }
        if val != *src1.add(1) {
            return len + 1;
        }
        if val != *src1.add(2) {
            return len + 2;
        }
        if val != *src1.add(3) {
            return len + 3;
        }
        if val != *src1.add(4) {
            return len + 4;
        }
        if val != *src1.add(5) {
            return len + 5;
        }
        if val != *src1.add(6) {
            return len + 6;
        }
        if val != *src1.add(7) {
            return len + 7;
        }
        src1 = src1.add(8);
        len += 8;
        if len >= 256 {
            break;
        }
    }

    256
}

/* 64-bit RLE comparison for hardware with unaligned loads */
#[inline(always)]
pub unsafe fn compare256_rle_64(src0: *const u8, mut src1: *const u8) -> u32 {
    let src0_cmp32: u32;
    let mut len: u32 = 0;
    let src0_cmp: u16;
    let sv: u64;
    let mut mv: u64;
    let mut diff: u64;

    src0_cmp = zng_memread_2(src0);
    src0_cmp32 = ((src0_cmp as u32) << 16) | src0_cmp as u32;
    sv = ((src0_cmp32 as u64) << 32) | src0_cmp32 as u64;

    loop {
        mv = zng_memread_8(src1);
        diff = sv ^ mv;
        if diff != 0 {
            return len + zng_first_diff_byte64(diff);
        }

        src1 = src1.add(8);
        len += 8;
        if len >= 256 {
            break;
        }
    }

    256
}
