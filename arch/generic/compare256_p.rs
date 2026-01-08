/* compare256_p.rs -- 256 byte memory comparison with match length return
 * Copyright (C) 2020 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
use crate::fallback_builtins::ctz;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64")))]
use crate::fallback_builtins::ctzll;
use crate::zmemory::*;

/* 8-bit integer comparison */
#[inline]
pub unsafe fn compare256_8(mut src0: *const u8, mut src1: *const u8) -> u32 {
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

/* 16-bit integer comparison */
#[inline]
pub unsafe fn compare256_16(mut src0: *const u8, mut src1: *const u8) -> u32 {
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

/* 32-bit integer comparison */
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
#[inline]
pub unsafe fn compare256_32(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        let (sv, mv): (u32, u32);

        sv = zng_memread_4(src0);
        mv = zng_memread_4(src1);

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

/* 64-bit integer comparison */
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64")))]
#[inline]
pub unsafe fn compare256_64(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        let (sv, mv): (u64, u64);

        sv = zng_memread_8(src0);
        mv = zng_memread_8(src1);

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
