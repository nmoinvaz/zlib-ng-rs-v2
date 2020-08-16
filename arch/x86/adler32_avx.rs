/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uchar};

#[repr(align(32))]
struct ALIGNED_32<T>(T);

#[target_feature(enable = "avx2")]
pub unsafe fn adler32_avx2(mut adler: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let mut sum2: u32;

     /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        return adler32_len_1(adler, buf, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        return adler32_len_16(adler, buf, len, sum2);
    }

    let (mut s1, mut s2): (ALIGNED_32<[u32; 8]>, ALIGNED_32<[u32; 8]>) = (ALIGNED_32([0; 8]), ALIGNED_32([0; 8]));

    s1.0[7] = adler; // TODO: would a masked load be faster?
    s2.0[7] = sum2;

    let dot1: ALIGNED_32<[i8; 32]> = ALIGNED_32(
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
         1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
    let dot1v: __m256i = _mm256_load_si256(dot1.0.as_ptr() as *const __m256i);
    let dot2: ALIGNED_32<[i8; 32]> = ALIGNED_32(
        [32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17,
         16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    let dot2v: __m256i = _mm256_load_si256(dot2.0.as_ptr() as *const __m256i);
    let dot3: ALIGNED_32<[i16; 16]> = ALIGNED_32(
        [1, 1, 1, 1, 1, 1, 1, 1,  1, 1, 1, 1, 1, 1, 1, 1]);
    let dot3v: __m256i = _mm256_load_si256(dot3.0.as_ptr() as *const __m256i);

    // We will need to multiply by
    let shift: ALIGNED_32<[i8; 16]> = ALIGNED_32([5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let shiftv: __m128i = _mm_load_si128(shift.0.as_ptr() as *const __m128i);

    while len >= 32 {
        let mut vs1: __m256i = _mm256_load_si256(s1.0.as_ptr() as *const __m256i);
        let mut vs2: __m256i = _mm256_load_si256(s2.0.as_ptr() as *const __m256i);
        let mut vs1_0: __m256i = vs1;

        let mut k: c_int = if len < NMAX as usize { len as c_int } else { NMAX as c_int };
        k -= k % 32;
        len -= k as usize;

        while k >= 32 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
            */
            let vbuf: __m256i = _mm256_loadu_si256(buf as *const __m256i);
            buf = buf.add(32);
            k -= 32;

            let v_short_sum1: __m256i = _mm256_maddubs_epi16(vbuf, dot1v); // multiply-add, resulting in 8 shorts.
            let vsum1: __m256i = _mm256_madd_epi16(v_short_sum1, dot3v);   // sum 8 shorts to 4 int32_t;
            let v_short_sum2: __m256i = _mm256_maddubs_epi16(vbuf, dot2v);
            vs1 = _mm256_add_epi32(vsum1, vs1);
            let mut vsum2: __m256i = _mm256_madd_epi16(v_short_sum2, dot3v);
            vs1_0 = _mm256_sll_epi32(vs1_0, shiftv);
            vsum2 = _mm256_add_epi32(vsum2, vs2);
            vs2 = _mm256_add_epi32(vsum2, vs1_0);
            vs1_0 = vs1;
        }

        // At this point, we have partial sums stored in vs1 and vs2.  There are AVX512 instructions that
        // would allow us to sum these quickly (VP4DPWSSD).  For now, just unpack and move on.
        let mut s1_unpack: ALIGNED_32<[u32; 8]> = ALIGNED_32([0; 8]);
        let mut s2_unpack: ALIGNED_32<[u32; 8]> = ALIGNED_32([0; 8]);

        _mm256_store_si256(s1_unpack.0.as_mut_ptr() as *mut __m256i, vs1);
        _mm256_store_si256(s2_unpack.0.as_mut_ptr() as *mut __m256i, vs2);

        adler = (s1_unpack.0[0] % BASE) + (s1_unpack.0[1] % BASE) + (s1_unpack.0[2] % BASE) + (s1_unpack.0[3] % BASE) +
                (s1_unpack.0[4] % BASE) + (s1_unpack.0[5] % BASE) + (s1_unpack.0[6] % BASE) + (s1_unpack.0[7] % BASE);
        adler %= BASE;
        s1.0[7] = adler;

        sum2 = (s2_unpack.0[0] % BASE) + (s2_unpack.0[1] % BASE) + (s2_unpack.0[2] % BASE) + (s2_unpack.0[3] % BASE) +
               (s2_unpack.0[4] % BASE) + (s2_unpack.0[5] % BASE) + (s2_unpack.0[6] % BASE) + (s2_unpack.0[7] % BASE);
        sum2 %= BASE;
        s2.0[7] = sum2;
    }

    while len != 0 {
        len -= 1;
        adler += *buf as u32;
        buf = buf.add(1);
        sum2 += adler;
    }
    adler %= BASE;
    sum2 %= BASE;

    /* return recombined sums */
    adler | (sum2 << 16)
}
