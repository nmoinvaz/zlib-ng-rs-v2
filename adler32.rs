/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2007 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::zutil::*;
use core::ffi::{c_uint, c_ulong};

const BASE: c_ulong = 65521; /* largest prime smaller than 65536 */
const NMAX: uInt = 5552;
/* NMAX is the largest n such that 255n(n+1)/2 + (n+1)(BASE-1) <= 2^32-1 */

macro_rules! DO1 {
    ($buf:ident, $i:expr, $s1:ident, $s2:ident) => {
        $s1 += *$buf.add($i) as c_ulong;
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
macro_rules! DO16 {
    ($buf:ident, $($s:ident),*) => { DO8!($buf, 0, $($s),*); DO8!($buf, 8, $($s),*); };
}

/* use NO_DIVIDE if your processor does not do division in hardware */
#[cfg(feature = "no_divide")]
macro_rules! MOD {
    ($a:ident) => {
        if $a >= (BASE << 16) {
            $a -= BASE << 16;
        }
        if $a >= (BASE << 15) {
            $a -= BASE << 15;
        }
        if $a >= (BASE << 14) {
            $a -= BASE << 14;
        }
        if $a >= (BASE << 13) {
            $a -= BASE << 13;
        }
        if $a >= (BASE << 12) {
            $a -= BASE << 12;
        }
        if $a >= (BASE << 11) {
            $a -= BASE << 11;
        }
        if $a >= (BASE << 10) {
            $a -= BASE << 10;
        }
        if $a >= (BASE << 9) {
            $a -= BASE << 9;
        }
        if $a >= (BASE << 8) {
            $a -= BASE << 8;
        }
        if $a >= (BASE << 7) {
            $a -= BASE << 7;
        }
        if $a >= (BASE << 6) {
            $a -= BASE << 6;
        }
        if $a >= (BASE << 5) {
            $a -= BASE << 5;
        }
        if $a >= (BASE << 4) {
            $a -= BASE << 4;
        }
        if $a >= (BASE << 3) {
            $a -= BASE << 3;
        }
        if $a >= (BASE << 2) {
            $a -= BASE << 2;
        }
        if $a >= (BASE << 1) {
            $a -= BASE << 1;
        }
        if $a >= BASE {
            $a -= BASE;
        }
    };
}
#[cfg(feature = "no_divide")]
macro_rules! MOD4 {
    ($a:ident) => {
        if $a >= (BASE << 4) {
            $a -= BASE << 4;
        }
        if $a >= (BASE << 3) {
            $a -= BASE << 3;
        }
        if $a >= (BASE << 2) {
            $a -= BASE << 2;
        }
        if $a >= (BASE << 1) {
            $a -= BASE << 1;
        }
        if $a >= BASE {
            $a -= BASE;
        }
    };
}
#[cfg(not(feature = "no_divide"))]
macro_rules! MOD {
    ($a:ident) => {
        $a %= BASE;
    };
}
#[cfg(not(feature = "no_divide"))]
macro_rules! MOD4 {
    ($a:ident) => {
        $a %= BASE;
    };
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32(mut adler: uLong, mut buf: *const Bytef, mut len: uInt) -> uLong {
    let mut sum2: c_ulong;
    let mut n: c_uint;

    /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if len == 1 {
        adler += *buf as c_ulong;
        if adler >= BASE {
            adler -= BASE;
        }
        sum2 += adler;
        if sum2 >= BASE {
            sum2 -= BASE;
        }
        return adler | (sum2 << 16);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if buf.is_null() {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if len < 16 {
        while len != 0 {
            len -= 1;
            adler += *buf as c_ulong;
            buf = buf.add(1);
            sum2 += adler;
        }
        if adler >= BASE {
            adler -= BASE;
        }
        MOD4!(sum2); /* only added so many BASE's */
        return adler | (sum2 << 16);
    }

    /* do length NMAX blocks -- requires just one modulo operation */
    while len >= NMAX {
        len -= NMAX;
        n = NMAX / 16; /* NMAX is divisible by 16 */
        loop {
            DO16!(buf, adler, sum2); /* 16 sums unrolled */
            buf = buf.add(16);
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
        while len >= 16 {
            len -= 16;
            DO16!(buf, adler, sum2);
            buf = buf.add(16);
        }
        while len != 0 {
            len -= 1;
            adler += *buf as c_ulong;
            buf = buf.add(1);
            sum2 += adler;
        }
        MOD!(adler);
        MOD!(sum2);
    }

    /* return recombined sums */
    adler | (sum2 << 16)
}

/* ========================================================================= */
unsafe fn adler32_combine_(adler1: uLong, adler2: uLong, len2: z_off64_t) -> uLong {
    let mut sum1: c_ulong;
    let mut sum2: c_ulong;
    let rem: c_uint;

    /* the derivation of this formula is left as an exercise for the reader */
    rem = if size_of::<z_off64_t>() > size_of::<c_ulong>() {
        (len2 % BASE as z_off64_t) as c_uint
    } else {
        (len2 as c_ulong % BASE) as c_uint
    };
    sum1 = adler1 & 0xffff;
    sum2 = rem as c_ulong * sum1;
    MOD!(sum2);
    sum1 += (adler2 & 0xffff) + BASE - 1;
    sum2 += ((adler1 >> 16) & 0xffff) + ((adler2 >> 16) & 0xffff) + BASE - rem as c_ulong;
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_combine(adler1: uLong, adler2: uLong, len2: z_off_t) -> uLong {
    adler32_combine_(adler1, adler2, len2 as z_off64_t)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_combine64(adler1: uLong, adler2: uLong, len2: z_off64_t) -> uLong {
    adler32_combine_(adler1, adler2, len2)
}
