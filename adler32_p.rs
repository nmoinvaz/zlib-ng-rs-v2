/* adler32_p.rs -- Private inline functions and macros shared with
 *                 different computation of the Adler-32 checksum
 *                 of a data stream.
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::c_uint;
use core::ptr::{copy_nonoverlapping, null_mut};

pub const BASE: u32 = 65521; /* largest prime smaller than 65536 */
pub const NMAX: c_uint = 5552;
/* NMAX is the largest n such that 255n(n+1)/2 + (n+1)(BASE-1) <= 2^32-1 */

macro_rules! ADLER_DO1 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => {
        $sum1 += *$buf.add($i) as u32;
        $sum2 += $sum1;
    };
}
macro_rules! ADLER_DO2 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => { ADLER_DO1!($sum1, $sum2, $buf, $i); ADLER_DO1!($sum1, $sum2, $buf, $i + 1); };
}
macro_rules! ADLER_DO4 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => { ADLER_DO2!($sum1, $sum2, $buf, $i); ADLER_DO2!($sum1, $sum2, $buf, $i + 2); };
}
macro_rules! ADLER_DO8 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => { ADLER_DO4!($sum1, $sum2, $buf, $i); ADLER_DO4!($sum1, $sum2, $buf, $i + 4); };
}
macro_rules! ADLER_DO16 {
    ($sum1:ident, $sum2:ident, $buf:ident) => { ADLER_DO8!($sum1, $sum2, $buf, 0); ADLER_DO8!($sum1, $sum2, $buf, 8); };
}
#[allow(unused_imports)]
pub(crate) use {ADLER_DO1, ADLER_DO2, ADLER_DO4, ADLER_DO8, ADLER_DO16};

#[inline]
pub unsafe fn adler32_copy_len_1<const COPY: bool>(mut adler: u32, dst: *mut u8, buf: *const u8, mut sum2: u32) -> u32 {
    let c: u8 = *buf;
    if COPY {
        *dst = c;
    }
    adler += c as u32;
    adler %= BASE;
    sum2 += adler;
    sum2 %= BASE;
    adler | (sum2 << 16)
}

#[inline]
pub unsafe fn adler32_copy_len_16<const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize, mut sum2: u32) -> u32 {
    while len != 0 {
        len -= 1;
        let c: u8 = *buf;
        buf = buf.add(1);
        if COPY {
            *dst = c;
            dst = dst.add(1);
        }
        adler += c as u32;
        sum2 += adler;
    }
    adler %= BASE;
    sum2 %= BASE; /* only added so many BASE's */
    /* return recombined sums */
    adler | (sum2 << 16)
}

#[inline]
pub unsafe fn adler32_copy_len_64<const COPY: bool>(mut adler: u32, dst: *mut u8, mut buf: *const u8, mut len: usize, mut sum2: u32) -> u32 {
    let src: *const u8 = buf;
    let src_len: usize = len;
    #[cfg(feature = "unroll_more")]
    while len >= 16 {
        len -= 16;
        ADLER_DO16!(adler, sum2, buf);
        buf = buf.add(16);
    }
    #[cfg(not(feature = "unroll_more"))]
    while len >= 8 {
        len -= 8;
        ADLER_DO8!(adler, sum2, buf, 0);
        buf = buf.add(8);
    }
    /* Process tail (len < 16).  */
    adler = adler32_copy_len_16::<false>(adler, null_mut(), buf, len, sum2);
    if COPY {
        copy_nonoverlapping(src, dst, src_len);
    }
    adler
}
