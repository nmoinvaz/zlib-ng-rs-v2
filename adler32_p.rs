/* adler32_p.rs -- Private inline functions and macros shared with
 *                 different computation of the Adler-32 checksum
 *                 of a data stream.
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_uchar, c_uint};

pub const BASE: u32 = 65521; /* largest prime smaller than 65536 */
pub const NMAX: c_uint = 5552;
/* NMAX is the largest n such that 255n(n+1)/2 + (n+1)(BASE-1) <= 2^32-1 */

macro_rules! DO1 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => {
        $sum1 += *$buf.add($i) as u32;
        $sum2 += $sum1;
    };
}
macro_rules! DO2 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => { DO1!($sum1, $sum2, $buf, $i); DO1!($sum1, $sum2, $buf, $i + 1); };
}
macro_rules! DO4 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => { DO2!($sum1, $sum2, $buf, $i); DO2!($sum1, $sum2, $buf, $i + 2); };
}
macro_rules! DO8 {
    ($sum1:ident, $sum2:ident, $buf:ident, $i:expr) => { DO4!($sum1, $sum2, $buf, $i); DO4!($sum1, $sum2, $buf, $i + 4); };
}
macro_rules! DO16 {
    ($sum1:ident, $sum2:ident, $buf:ident) => { DO8!($sum1, $sum2, $buf, 0); DO8!($sum1, $sum2, $buf, 8); };
}

/* use NO_DIVIDE if your processor does not do division in hardware --
   try it both ways to see which is faster */
/* note that this assumes BASE is 65521, where 65536 % 65521 == 15
   (thank you to John Reiser for pointing this out) */
#[cfg(feature = "no_divide")]
macro_rules! CHOP {
    ($a:ident) => {
        let tmp = $a >> 16;
        $a &= 0xffff;
        $a += (tmp << 4) - tmp;
    };
}
#[cfg(feature = "no_divide")]
macro_rules! MOD28 {
    ($a:ident) => {
        CHOP!($a);
        if $a >= BASE {
            $a -= BASE;
        }
    };
}
#[cfg(feature = "no_divide")]
macro_rules! MOD {
    ($a:ident) => {
        CHOP!($a);
        MOD28!($a);
    };
}
#[cfg(feature = "no_divide")]
macro_rules! MOD63 {
    ($a:ident) => { /* this assumes a is not negative */
        let mut tmp: z_off64_t = $a >> 32;
        $a &= 0xffffffff;
        $a += (tmp << 8) - (tmp << 5) + tmp;
        tmp = $a >> 16;
        $a &= 0xffff;
        $a += (tmp << 4) - tmp;
        tmp = $a >> 16;
        $a &= 0xffff;
        $a += (tmp << 4) - tmp;
        if $a >= BASE as z_off64_t {
            $a -= BASE as z_off64_t;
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
macro_rules! MOD28 {
    ($a:ident) => {
        $a %= BASE;
    };
}
#[cfg(not(feature = "no_divide"))]
macro_rules! MOD63 {
    ($a:ident) => {
        $a %= BASE as z_off64_t;
    };
}

#[inline]
pub unsafe fn adler32_len_1(mut adler: u32, buf: *const c_uchar, mut sum2: u32) -> u32 {
    adler += *buf as u32;
    if adler >= BASE {
        adler -= BASE;
    }
    sum2 += adler;
    if sum2 >= BASE {
        sum2 -= BASE;
    }
    adler | (sum2 << 16)
}

#[inline]
pub unsafe fn adler32_len_16(mut adler: u32, mut buf: *const c_uchar, mut len: usize, mut sum2: u32) -> u32 {
    while len != 0 {
        len -= 1;
        adler += *buf as u32;
        buf = buf.add(1);
        sum2 += adler;
    }
    if adler >= BASE {
        adler -= BASE;
    }
    MOD28!(sum2); /* only added so many BASE's */
    adler | (sum2 << 16)
}

#[inline]
pub unsafe fn adler32_len_64(mut adler: u32, mut buf: *const c_uchar, mut len: usize, mut sum2: u32) -> u32 {
    while len >= 16 {
        len -= 16;
        DO16!(adler, sum2, buf);
        buf = buf.add(16);
    }
    /* Process tail (len < 16).  */
    adler32_len_16(adler, buf, len, sum2)
}
