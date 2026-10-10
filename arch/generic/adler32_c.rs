/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zutil::*;
use core::ptr::{copy_nonoverlapping, null_mut};

pub unsafe fn adler32_c(mut adler: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let mut sum2: u32;
    let mut n: usize;

    /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        return adler32_copy_tail::<1, false>(adler, null_mut(), buf, 1, sum2, true);
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        return adler32_copy_tail::<15, false>(adler, null_mut(), buf, len, sum2, true);
    }

    /* Align source to 8 bytes so SWAR loads are naturally aligned */
    let align_diff: usize = ALIGN_DIFF!(buf, 8);
    let mut nmax: usize = NMAX_ALIGNED8 as usize;
    if align_diff != 0 {
        adler32_copy_align::<7, false>(&mut adler, null_mut(), buf, align_diff, &mut sum2);
        buf = buf.add(align_diff);
        len -= align_diff;
        nmax = ALIGN_DOWN!(nmax - align_diff, 8);
    }

    /* do length at most NMAX blocks -- requires just one modulo operation */
    while len >= nmax {
        len -= nmax;
        n = nmax;

        loop {
            let chunk: usize = MIN!(ALIGN_DOWN!(n, 8), ADLER32_SWAR_MAX_BYTES);
            adler32_swar::<false>(&mut adler, null_mut(), buf, chunk, &mut sum2);
            buf = buf.add(chunk);
            n -= chunk;
            if n < 8 {
                break;
            }
        }

        adler %= BASE;
        sum2 %= BASE;
        nmax = NMAX_ALIGNED8 as usize;
    }

    /* do remaining bytes (less than NMAX, still just one modulo) */
    adler32_copy_tail::<{ NMAX as usize - 1 }, false>(adler, null_mut(), buf, len, sum2, len != 0)
}

pub unsafe fn adler32_copy_c(mut adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler = adler32_c(adler, src, len);
    copy_nonoverlapping(src, dst, len);
    adler
}
