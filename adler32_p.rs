/* adler32_p.rs -- Private inline functions and macros shared with
 *                 different computation of the Adler-32 checksum
 *                 of a data stream.
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::zbuild::OPTIMAL_CMP;
use crate::zmemory::zng_memread_8;
use core::ffi::c_uint;
use core::ptr::copy_nonoverlapping;

pub const BASE: u32 = 65521; /* largest prime smaller than 65536 */
pub const NMAX: c_uint = 5552;
/* NMAX is the largest n such that 255n(n+1)/2 + (n+1)(BASE-1) <= 2^32-1 */
pub const NMAX_ALIGNED32: c_uint = NMAX & !31;
/* NMAX rounded down to a multiple of 32 is 5536 */

macro_rules! ADLER_DO1 {
    ($sum1:expr, $sum2:expr, $buf:ident, $i:expr) => {
        $sum1 += *$buf.add($i) as u32;
        $sum2 += $sum1;
    };
}
macro_rules! ADLER_DO2 {
    ($sum1:expr, $sum2:expr, $buf:ident, $i:expr) => { ADLER_DO1!($sum1, $sum2, $buf, $i); ADLER_DO1!($sum1, $sum2, $buf, $i + 1); };
}
macro_rules! ADLER_DO4 {
    ($sum1:expr, $sum2:expr, $buf:ident, $i:expr) => { ADLER_DO2!($sum1, $sum2, $buf, $i); ADLER_DO2!($sum1, $sum2, $buf, $i + 2); };
}
macro_rules! ADLER_DO8 {
    ($sum1:expr, $sum2:expr, $buf:ident, $i:expr) => { ADLER_DO4!($sum1, $sum2, $buf, $i); ADLER_DO4!($sum1, $sum2, $buf, $i + 4); };
}
macro_rules! ADLER_DO16 {
    ($sum1:expr, $sum2:expr, $buf:ident) => { ADLER_DO8!($sum1, $sum2, $buf, 0); ADLER_DO8!($sum1, $sum2, $buf, 8); };
}
#[allow(unused_imports)]
pub(crate) use {ADLER_DO1, ADLER_DO2, ADLER_DO4, ADLER_DO8, ADLER_DO16};

#[inline(always)]
pub unsafe fn adler32_copy_align<const MAX_LEN: usize, const COPY: bool>(adler: &mut u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize, sum2: &mut u32) {
    if len & 1 != 0 {
        if COPY {
            *dst = *buf;
            dst = dst.add(1);
        }
        ADLER_DO1!(*adler, *sum2, buf, 0);
        buf = buf.add(1);
    }
    if len & 2 != 0 {
        if COPY {
            copy_nonoverlapping(buf, dst, 2);
            dst = dst.add(2);
        }
        ADLER_DO2!(*adler, *sum2, buf, 0);
        buf = buf.add(2);
    }
    while len >= 4 {
        if COPY {
            copy_nonoverlapping(buf, dst, 4);
            dst = dst.add(4);
        }
        len -= 4;
        ADLER_DO4!(*adler, *sum2, buf, 0);
        buf = buf.add(4);
    }
}

/* SIMD Within A Register (SWAR) scalar adler32. Splits bytes into
 * even/odd lanes packed as 4x16-bit in uint64_t, with prefix sums for s2.
 * Reduction uses multiply-and-shift with positional weight constants.
 *
 * Technique pioneered by Michael Niedermayer <michaelni@gmx.at>.
 * Max chunk: 23 iterations * 8 bytes = 184 (255*23 = 5865 < 65535). */
pub const ADLER32_SWAR_MAX_BYTES: usize = 23 * 8;
const ADLER32_SWAR_EVEN_MASK: u64 = 0x00FF00FF00FF00FF;
const ADLER32_SWAR_HSUM: u64 = 0x1000100010001;

#[inline(always)]
pub unsafe fn adler32_swar<const COPY: bool>(adler: &mut u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize, sum2: &mut u32) {
    let (mut sum_even, mut sum_odd, mut prefix_even, mut prefix_odd): (u64, u64, u64, u64) = (0, 0, 0, 0);

    *sum2 += *adler * len as u32;

    while len >= 16 {
        let v0: u64 = zng_memread_8(buf);
        let v1: u64 = zng_memread_8(buf.add(8));
        if COPY {
            copy_nonoverlapping(&raw const v0 as *const u8, dst, size_of_val(&v0));
            copy_nonoverlapping(&raw const v1 as *const u8, dst.add(8), size_of_val(&v1));
            dst = dst.add(16);
        }

        prefix_even += sum_even;
        prefix_odd += sum_odd;
        sum_even += v0 & ADLER32_SWAR_EVEN_MASK;
        sum_odd += (v0 >> 8) & ADLER32_SWAR_EVEN_MASK;

        prefix_even += sum_even;
        prefix_odd += sum_odd;
        sum_even += v1 & ADLER32_SWAR_EVEN_MASK;
        sum_odd += (v1 >> 8) & ADLER32_SWAR_EVEN_MASK;

        buf = buf.add(16);
        len -= 16;
    }

    /* Handle remaining 8 bytes if present */
    if len >= 8 {
        let v: u64 = zng_memread_8(buf);
        if COPY {
            copy_nonoverlapping(&raw const v as *const u8, dst, size_of_val(&v));
        }

        prefix_even += sum_even;
        prefix_odd += sum_odd;
        sum_even += v & ADLER32_SWAR_EVEN_MASK;
        sum_odd += (v >> 8) & ADLER32_SWAR_EVEN_MASK;
    }

    /* Horizontal sum of 4x16-bit lanes for s1 */
    *adler += ((sum_even + sum_odd).wrapping_mul(ADLER32_SWAR_HSUM) >> 48) as u32;

    /* Widen prefix sums to 32-bit pairs and horizontal sum for s2 */
    let pe_lo: u64 = prefix_even & 0xFFFF0000FFFF;
    let pe_hi: u64 = (prefix_even >> 16) & 0xFFFF0000FFFF;
    let po_lo: u64 = prefix_odd & 0xFFFF0000FFFF;
    let po_hi: u64 = (prefix_odd >> 16) & 0xFFFF0000FFFF;

    *sum2 += ((pe_lo + po_lo + pe_hi + po_hi).wrapping_mul(0x800000008) >> 32) as u32;

    /* Positional weights [8,7,6,5,4,3,2,1] per 8-byte group for s2.
     * On big-endian the even mask captures odd-index memory bytes (b1,b3,b5,b7)
     * so HSUM (+1 per odd-index byte) must be applied to sum_even, not sum_odd. */
    if cfg!(target_endian = "little") {
        *sum2 += 2 * (sum_even.wrapping_mul(0x4000300020001) >> 48) as u32
            + (sum_odd.wrapping_mul(ADLER32_SWAR_HSUM) >> 48) as u32
            + 2 * (sum_odd.wrapping_mul(0x3000200010000) >> 48) as u32;
    } else {
        *sum2 += 2 * (sum_even.wrapping_mul(0x0000100020003) >> 48) as u32
            + (sum_even.wrapping_mul(ADLER32_SWAR_HSUM) >> 48) as u32
            + 2 * (sum_odd.wrapping_mul(0x1000200030004) >> 48) as u32;
    }
}

#[inline(always)]
pub unsafe fn adler32_copy_tail<const MAX_LEN: usize, const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize, mut sum2: u32, REBASE: bool) -> u32 {
    if len != 0 {
        if OPTIMAL_CMP >= 64 {
            /* Process using packed 64-bit arithmetic */
            while len >= 8 {
                let chunk: usize = MIN!(ALIGN_DOWN!(len, 8), ADLER32_SWAR_MAX_BYTES);
                adler32_swar::<COPY>(&mut adler, dst, buf, chunk, &mut sum2);
                buf = buf.add(chunk);
                if COPY {
                    dst = dst.add(chunk);
                }
                len -= chunk;
            }
        /* DO16 loop for large remainders only (scalar, risc-v). */
        } else if MAX_LEN >= 32 {
            while len >= 16 {
                if COPY {
                    copy_nonoverlapping(buf, dst, 16);
                    dst = dst.add(16);
                }
                len -= 16;
                ADLER_DO16!(adler, sum2, buf);
                buf = buf.add(16);
            }
        }
        /* DO4 loop avoids GCC x86 register pressure from hoisted DO8/DO16 loads. */
        while len >= 4 {
            if COPY {
                copy_nonoverlapping(buf, dst, 4);
                dst = dst.add(4);
            }
            len -= 4;
            ADLER_DO4!(adler, sum2, buf, 0);
            buf = buf.add(4);
        }
        if len & 2 != 0 {
            if COPY {
                copy_nonoverlapping(buf, dst, 2);
                dst = dst.add(2);
            }
            ADLER_DO2!(adler, sum2, buf, 0);
            buf = buf.add(2);
        }
        if len & 1 != 0 {
            if COPY {
                *dst = *buf;
            }
            ADLER_DO1!(adler, sum2, buf, 0);
        }
    }
    if REBASE {
        adler %= BASE;
        sum2 %= BASE;
    }
    /* D = B * 65536 + A, see: https://en.wikipedia.org/wiki/Adler-32. */
    adler | (sum2 << 16)
}
