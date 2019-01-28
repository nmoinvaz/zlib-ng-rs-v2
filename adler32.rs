/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::adler32_p::*;
use crate::functable::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};

const NMAX: c_uint = 5552;
/* NMAX is the largest n such that 255n(n+1)/2 + (n+1)(BASE-1) <= 2^32-1 */

macro_rules! DO1 {
    ($buf:ident, $i:expr, $s1:ident, $s2:ident) => {
        $s1 += *$buf.add($i) as u32;
        $s2 += $s1;
    };
}
macro_rules! DO2 {
    ($buf:ident, $i:expr, $($s:ident),*) => { DO1!($buf, $i, $($s),*); DO1!($buf, $i + 1, $($s),*); };
}
macro_rules! DO4 {
    ($buf:ident, $i:expr, $($s:ident),*) => { DO2!($buf, $i, $($s),*); DO2!($buf, $i + 2, $($s),*); };
}
macro_rules! DO8 {
    ($buf:ident, $i:expr, $($s:ident),*) => { DO4!($buf, $i, $($s),*); DO4!($buf, $i + 4, $($s),*); };
}
#[cfg(feature = "unroll_more")]
macro_rules! DO16 {
    ($buf:ident, $($s:ident),*) => { DO8!($buf, 0, $($s),*); DO8!($buf, 8, $($s),*); };
}

/* ========================================================================= */
pub unsafe fn adler32_c(mut adler: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let mut sum2: u32;
    let mut n: c_uint;

    /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if len == 1 {
        return adler32_len_1(adler, buf, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if buf.is_null() {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if len < 16 {
        return adler32_len_16(adler, buf, len, sum2);
    }

    /* do length NMAX blocks -- requires just one modulo operation */
    while len >= NMAX as usize {
        len -= NMAX as usize;
        #[cfg(feature = "unroll_more")]
        {
            n = NMAX / 16; /* NMAX is divisible by 16 */
        }
        #[cfg(not(feature = "unroll_more"))]
        {
            n = NMAX / 8; /* NMAX is divisible by 8 */
        }
        loop {
            #[cfg(feature = "unroll_more")]
            {
                DO16!(buf, adler, sum2); /* 16 sums unrolled */
                buf = buf.add(16);
            }
            #[cfg(not(feature = "unroll_more"))]
            {
                DO8!(buf, 0, adler, sum2); /* 8 sums unrolled */
                buf = buf.add(8);
            }
            n -= 1;
            if n == 0 {
                break;
            }
        }
        MOD!(adler);
        MOD!(sum2);
    }

    /* do remaining bytes (less than NMAX, still just one modulo) */
    if len != 0 { /* avoid modulos if none remaining */
        #[cfg(feature = "unroll_more")]
        while len >= 16 {
            len -= 16;
            DO16!(buf, adler, sum2);
            buf = buf.add(16);
        }
        #[cfg(not(feature = "unroll_more"))]
        while len >= 8 {
            len -= 8;
            DO8!(buf, 0, adler, sum2);
            buf = buf.add(8);
        }
        while len != 0 {
            len -= 1;
            adler += *buf as u32;
            buf = buf.add(1);
            sum2 += adler;
        }
        MOD!(adler);
        MOD!(sum2);
    }

    /* return recombined sums */
    adler | (sum2 << 16)
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_adler32_z"))]
pub unsafe extern "C" fn adler32_z(adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    (functable.get().adler32)(adler, buf, len)
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_adler32"))]
pub unsafe extern "C" fn adler32(adler: u32, buf: *const c_uchar, len: u32) -> u32 {
    (functable.get().adler32)(adler, buf, len as usize)
}

/* ========================================================================= */
unsafe fn adler32_combine_(adler1: u32, adler2: u32, mut len2: z_off64_t) -> u32 {
    let mut sum1: u32;
    let mut sum2: u32;
    let rem: c_uint;

    /* for negative len, return invalid adler32 as a clue for debugging */
    if len2 < 0 {
        return 0xffffffff;
    }

    /* the derivation of this formula is left as an exercise for the reader */
    MOD63!(len2); /* assumes len2 >= 0 */
    rem = len2 as c_uint;
    sum1 = adler1 & 0xffff;
    sum2 = rem as u32 * sum1;
    MOD!(sum2);
    sum1 += (adler2 & 0xffff) + BASE - 1;
    sum2 += ((adler1 >> 16) & 0xffff) + ((adler2 >> 16) & 0xffff) + BASE - rem as u32;
    if sum1 >= BASE {
        sum1 -= BASE;
    }
    if sum1 >= BASE {
        sum1 -= BASE;
    }
    if sum2 >= (BASE << 1) {
        sum2 -= BASE << 1;
    }
    if sum2 >= BASE {
        sum2 -= BASE;
    }
    sum1 | (sum2 << 16)
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_adler32_combine"))]
pub unsafe extern "C" fn adler32_combine(adler1: u32, adler2: u32, len2: z_off_t) -> u32 {
    adler32_combine_(adler1, adler2, len2 as z_off64_t)
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_adler32_combine64"))]
pub unsafe extern "C" fn adler32_combine64(adler1: u32, adler2: u32, len2: z_off64_t) -> u32 {
    adler32_combine_(adler1, adler2, len2)
}
