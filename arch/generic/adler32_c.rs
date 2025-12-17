/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::functable::FUNCTABLE_CALL;
use crate::zutil::*;
use core::ffi::c_uint;
use core::ptr::{copy_nonoverlapping, null_mut};

pub unsafe fn adler32_c(mut adler: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let mut sum2: u32;
    let mut n: c_uint;

    /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        return adler32_copy_len_1::<false>(adler, null_mut(), buf, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        return adler32_copy_len_16::<false>(adler, null_mut(), buf, len, sum2);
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
                ADLER_DO16!(adler, sum2, buf); /* 16 sums unrolled */
                buf = buf.add(16);
            }
            #[cfg(not(feature = "unroll_more"))]
            {
                ADLER_DO8!(adler, sum2, buf, 0); /* 8 sums unrolled */
                buf = buf.add(8);
            }
            n -= 1;
            if n == 0 {
                break;
            }
        }
        adler %= BASE;
        sum2 %= BASE;
    }

    /* do remaining bytes (less than NMAX, still just one modulo) */
    adler32_copy_len_64::<false>(adler, null_mut(), buf, len, sum2)
}

pub unsafe fn adler32_copy_c(mut adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler = FUNCTABLE_CALL!(adler32)(adler, src, len);
    copy_nonoverlapping(src, dst, len);
    adler
}
