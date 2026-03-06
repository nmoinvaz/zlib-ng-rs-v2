/* adler32_p.rs -- Private inline functions and macros shared with
 *                 different computation of the Adler-32 checksum
 *                 of a data stream.
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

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

#[inline(always)]
pub unsafe fn adler32_copy_tail<const MAX_LEN: usize, const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize, mut sum2: u32, REBASE: bool) -> u32 {
    if len != 0 {
        /* DO16 loop for large remainders only (scalar, risc-v). */
        if MAX_LEN >= 32 {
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
