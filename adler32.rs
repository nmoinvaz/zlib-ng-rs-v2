/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2004 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::zlib::*;
use core::ffi::{c_int, c_ulong};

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
#[cfg(not(feature = "no_divide"))]
macro_rules! MOD {
    ($a:ident) => {
        $a %= BASE;
    };
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32(adler: uLong, mut buf: *const Bytef, mut len: uInt) -> uLong {
    let mut s1: c_ulong = adler & 0xffff;
    let mut s2: c_ulong = (adler >> 16) & 0xffff;
    let mut k: c_int;

    if buf.is_null() {
        return 1;
    }

    while len > 0 {
        k = if len < NMAX { len } else { NMAX } as c_int;
        len -= k as uInt;
        while k >= 16 {
            DO16!(buf, s1, s2);
            buf = buf.add(16);
            k -= 16;
        }
        while k != 0 {
            s1 += *buf as c_ulong;
            buf = buf.add(1);
            s2 += s1;
            k -= 1;
        }
        MOD!(s1);
        MOD!(s2);
    }
    (s2 << 16) | s1
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_combine(adler1: uLong, adler2: uLong, mut len2: uLong) -> uLong {
    let mut s1: c_ulong;
    let mut s2: c_ulong;

    len2 %= BASE;
    s1 = adler1 & 0xffff;
    s2 = len2.wrapping_mul(s1);
    MOD!(s2);
    s1 += (adler2 & 0xffff) + BASE - 1;
    s2 += ((adler1 >> 16) & 0xffff) + ((adler2 >> 16) & 0xffff) + BASE - len2;
    if s1 > BASE {
        s1 -= BASE;
    }
    if s1 > BASE {
        s1 -= BASE;
    }
    if s2 > (BASE << 1) {
        s2 -= BASE << 1;
    }
    if s2 > BASE {
        s2 -= BASE;
    }
    (s2 << 16) | s1
}
