/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

#[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", not(target_env = "msvc")))]
use crate::adler32_neon::adler32_neon;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};

const BASE: u32 = 65521; /* largest prime smaller than 65536 */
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
#[cfg(not(feature = "unroll_less"))]
macro_rules! DO16 {
    ($buf:ident, $($s:ident),*) => { DO8!($buf, 0, $($s),*); DO8!($buf, 8, $($s),*); };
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

/* ========================================================================= */
#[cfg_attr(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", not(target_env = "msvc")), allow(unused_mut))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_z(mut adler: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    #[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", not(target_env = "msvc")))]
    return adler32_neon(adler, buf, len);

    #[cfg(not(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", not(target_env = "msvc"))))]
    {
        let mut sum2: u32;
        let mut n: c_uint;

        /* split Adler-32 into component sums */
        sum2 = (adler >> 16) & 0xffff;
        adler &= 0xffff;

        /* in case user likes doing a byte at a time, keep it fast */
        if len == 1 {
            adler += *buf as u32;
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
                adler += *buf as u32;
                buf = buf.add(1);
                sum2 += adler;
            }
            if adler >= BASE {
                adler -= BASE;
            }
            MOD28!(sum2); /* only added so many BASE's */
            return adler | (sum2 << 16);
        }

        /* do length NMAX blocks -- requires just one modulo operation */
        while len >= NMAX as usize {
            len -= NMAX as usize;
            #[cfg(not(feature = "unroll_less"))]
            {
                n = NMAX / 16; /* NMAX is divisible by 16 */
            }
            #[cfg(feature = "unroll_less")]
            {
                n = NMAX / 8; /* NMAX is divisible by 8 */
            }
            loop {
                #[cfg(not(feature = "unroll_less"))]
                {
                    DO16!(buf, adler, sum2); /* 16 sums unrolled */
                    buf = buf.add(16);
                }
                #[cfg(feature = "unroll_less")]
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
            #[cfg(not(feature = "unroll_less"))]
            while len >= 16 {
                len -= 16;
                DO16!(buf, adler, sum2);
                buf = buf.add(16);
            }
            #[cfg(feature = "unroll_less")]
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
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32(adler: u32, buf: *const c_uchar, len: u32) -> u32 {
    adler32_z(adler, buf, len as usize)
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_combine(adler1: u32, adler2: u32, len2: z_off_t) -> u32 {
    adler32_combine_(adler1, adler2, len2 as z_off64_t)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_combine64(adler1: u32, adler2: u32, len2: z_off64_t) -> u32 {
    adler32_combine_(adler1, adler2, len2)
}
