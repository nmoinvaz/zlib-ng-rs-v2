/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-1996 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: adler32.c,v 1.6 1995/05/03 17:27:08 jloup Exp $ */

use crate::zlib::*;
use core::ffi::{c_int, c_ulong};

const BASE: c_ulong = 65521; /* largest prime smaller than 65536 */
const NMAX: uInt = 5552;
/* NMAX is the largest n such that 255n(n+1)/2 + (n+1)(BASE-1) <= 2^32-1 */

macro_rules! DO1 {
    ($buf:ident, $s1:ident, $s2:ident) => {
        $s1 += *$buf as c_ulong;
        $buf = $buf.add(1);
        $s2 += $s1;
    };
}
macro_rules! DO2 {
    ($($a:ident),*) => { DO1!($($a),*); DO1!($($a),*); };
}
macro_rules! DO4 {
    ($($a:ident),*) => { DO2!($($a),*); DO2!($($a),*); };
}
macro_rules! DO8 {
    ($($a:ident),*) => { DO4!($($a),*); DO4!($($a),*); };
}
macro_rules! DO16 {
    ($($a:ident),*) => { DO8!($($a),*); DO8!($($a),*); };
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
            k -= 16;
        }
        while k != 0 {
            DO1!(buf, s1, s2);
            k -= 1;
        }
        s1 %= BASE;
        s2 %= BASE;
    }
    (s2 << 16) | s1
}
