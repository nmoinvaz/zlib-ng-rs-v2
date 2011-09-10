/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-1996 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: adler32.c,v 1.10 1996/05/22 11:52:18 me Exp $ */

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
        s1 %= BASE;
        s2 %= BASE;
    }
    (s2 << 16) | s1
}
