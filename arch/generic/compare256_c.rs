/* compare256.rs -- 256 byte memory comparison with match length return
 * Copyright (C) 2020 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
use crate::fallback_builtins::ctz;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
use crate::fallback_builtins::ctzll;
use crate::match_tpl::*;
use crate::zutil::*;
use crate::zutil_p::*;
use core::ffi::{c_uchar, c_uint};
#[cfg(any(feature = "have_builtin_ctz", feature = "have_builtin_ctzll", target_env = "msvc"))]
use core::ptr::copy_nonoverlapping;

/* ALIGNED, byte comparison */
#[inline]
unsafe fn compare256_c_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if len >= 256 {
            break;
        }
    }

    256
}

pub unsafe fn compare256_c(src0: *const u8, src1: *const u8) -> u32 {
    compare256_c_static(src0, src1)
}

match_tpl!(longest_match_c, compare256_c_static, false);
match_tpl!(longest_match_slow_c, compare256_c_static, true);

/* 16-bit unaligned integer comparison */
#[inline]
unsafe fn compare256_unaligned_16_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        if zng_memcmp_2(src0, src1) != 0 {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if zng_memcmp_2(src0, src1) != 0 {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if zng_memcmp_2(src0, src1) != 0 {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if zng_memcmp_2(src0, src1) != 0 {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if len >= 256 {
            break;
        }
    }

    256
}

pub unsafe fn compare256_unaligned_16(src0: *const u8, src1: *const u8) -> u32 {
    compare256_unaligned_16_static(src0, src1)
}

match_tpl!(longest_match_unaligned_16, compare256_unaligned_16_static, false);
match_tpl!(longest_match_slow_unaligned_16, compare256_unaligned_16_static, true);

/* 32-bit unaligned integer comparison */
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
#[inline]
unsafe fn compare256_unaligned_32_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        let (mut sv, mut mv): (u32, u32) = (0, 0);

        copy_nonoverlapping(src0, &raw mut sv as *mut u8, size_of_val(&sv));
        copy_nonoverlapping(src1, &raw mut mv as *mut u8, size_of_val(&mv));

        let diff: u32 = sv ^ mv;

        if diff != 0 {
            let match_byte: u32 = if cfg!(target_endian = "little") { ctz(diff) / 8 } else { diff.leading_zeros() / 8 };
            return len + match_byte;
        }

        src0 = src0.add(4);
        src1 = src1.add(4);
        len += 4;
        if len >= 256 {
            break;
        }
    }

    256
}

#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
pub unsafe fn compare256_unaligned_32(src0: *const u8, src1: *const u8) -> u32 {
    compare256_unaligned_32_static(src0, src1)
}

#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
match_tpl!(longest_match_unaligned_32, compare256_unaligned_32_static, false);
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
match_tpl!(longest_match_slow_unaligned_32, compare256_unaligned_32_static, true);

/* 64-bit integer comparison */
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
#[inline]
unsafe fn compare256_unaligned_64_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        let (mut sv, mut mv): (u64, u64) = (0, 0);

        copy_nonoverlapping(src0, &raw mut sv as *mut u8, size_of_val(&sv));
        copy_nonoverlapping(src1, &raw mut mv as *mut u8, size_of_val(&mv));

        let diff: u64 = sv ^ mv;

        if diff != 0 {
            let match_byte: u64 = if cfg!(target_endian = "little") { ctzll(diff) as u64 / 8 } else { diff.leading_zeros() as u64 / 8 };
            return len + match_byte as u32;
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

#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
pub unsafe fn compare256_unaligned_64(src0: *const u8, src1: *const u8) -> u32 {
    compare256_unaligned_64_static(src0, src1)
}

#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
match_tpl!(longest_match_unaligned_64, compare256_unaligned_64_static, false);
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
match_tpl!(longest_match_slow_unaligned_64, compare256_unaligned_64_static, true);
