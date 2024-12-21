/* compare256_rle.rs -- 256 byte run-length encoding comparison
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
use crate::fallback_builtins::ctz;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
use crate::fallback_builtins::ctzll;
use core::ptr::copy_nonoverlapping;

pub type compare256_rle_func = unsafe fn(src0: *const u8, src1: *const u8) -> u32;

/* ALIGNED, byte comparison */
#[inline]
pub unsafe fn compare256_rle_c(src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src1 = src1.add(1);
        len += 1;
        if len >= 256 {
            break;
        }
    }

    256
}

/* 16-bit unaligned integer comparison */
#[inline]
pub unsafe fn compare256_rle_unaligned_16(src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;
    let (mut src0_cmp, mut src1_cmp): (u16, u16) = (0, 0);

    copy_nonoverlapping(src0, &raw mut src0_cmp as *mut u8, size_of_val(&src0_cmp));

    loop {
        copy_nonoverlapping(src1, &raw mut src1_cmp as *mut u8, size_of_val(&src1_cmp));
        if src0_cmp != src1_cmp {
            return len + (*src0 == *src1) as u32;
        }
        src1 = src1.add(2);
        len += 2;
        copy_nonoverlapping(src1, &raw mut src1_cmp as *mut u8, size_of_val(&src1_cmp));
        if src0_cmp != src1_cmp {
            return len + (*src0 == *src1) as u32;
        }
        src1 = src1.add(2);
        len += 2;
        copy_nonoverlapping(src1, &raw mut src1_cmp as *mut u8, size_of_val(&src1_cmp));
        if src0_cmp != src1_cmp {
            return len + (*src0 == *src1) as u32;
        }
        src1 = src1.add(2);
        len += 2;
        copy_nonoverlapping(src1, &raw mut src1_cmp as *mut u8, size_of_val(&src1_cmp));
        if src0_cmp != src1_cmp {
            return len + (*src0 == *src1) as u32;
        }
        src1 = src1.add(2);
        len += 2;
        if len >= 256 {
            break;
        }
    }

    256
}

/* 32-bit unaligned integer comparison */
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
#[inline]
pub unsafe fn compare256_rle_unaligned_32(src0: *const u8, mut src1: *const u8) -> u32 {
    let sv: u32;
    let mut len: u32 = 0;
    let mut src0_cmp: u16 = 0;

    copy_nonoverlapping(src0, &raw mut src0_cmp as *mut u8, size_of_val(&src0_cmp));
    sv = ((src0_cmp as u32) << 16) | src0_cmp as u32;

    loop {
        let mut mv: u32 = 0;

        copy_nonoverlapping(src1, &raw mut mv as *mut u8, size_of_val(&mv));

        let diff: u32 = sv ^ mv;
        if diff != 0 {
            let match_byte: u32 = if cfg!(target_endian = "little") { ctz(diff) / 8 } else { diff.leading_zeros() / 8 };
            return len + match_byte;
        }

        src1 = src1.add(4);
        len += 4;
        if len >= 256 {
            break;
        }
    }

    256
}

/* 64-bit unaligned integer comparison */
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
#[inline]
pub unsafe fn compare256_rle_unaligned_64(src0: *const u8, mut src1: *const u8) -> u32 {
    let src0_cmp32: u32;
    let mut len: u32 = 0;
    let mut src0_cmp: u16 = 0;
    let sv: u64;

    copy_nonoverlapping(src0, &raw mut src0_cmp as *mut u8, size_of_val(&src0_cmp));
    src0_cmp32 = ((src0_cmp as u32) << 16) | src0_cmp as u32;
    sv = ((src0_cmp32 as u64) << 32) | src0_cmp32 as u64;

    loop {
        let mut mv: u64 = 0;

        copy_nonoverlapping(src1, &raw mut mv as *mut u8, size_of_val(&mv));

        let diff: u64 = sv ^ mv;
        if diff != 0 {
            let match_byte: u64 = if cfg!(target_endian = "little") { ctzll(diff) as u64 / 8 } else { diff.leading_zeros() as u64 / 8 };
            return len + match_byte as u32;
        }

        src1 = src1.add(8);
        len += 8;
        if len >= 256 {
            break;
        }
    }

    256
}
