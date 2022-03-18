/* adler32_avx512.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_avx512_p::*;
use crate::adler32_p::*;
#[cfg(feature = "x86_avx2_adler32")]
use crate::cpu_features::adler32_avx2;
#[cfg(not(feature = "x86_avx2_adler32"))]
use crate::zbuild::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uchar};

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl")]
pub unsafe fn adler32_avx512(mut adler: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let mut sum2: u32;

    /* For impossibly tiny sizes, use the smaller width versions. We still need
     * to check for compile time support for these but they are likely there */
    #[cfg(feature = "x86_avx2_adler32")]
    if len < 64 {
        return adler32_avx2(adler, buf, len);
    }

     /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* Only capture these corner cases if we didn't compile with SSE41 and AVX2 support
     * This should make for shorter compiled code */
    #[cfg(not(feature = "x86_avx2_adler32"))]
    {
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
    }

    let mut vs1: __m512i = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler as i32));
    let mut vs2: __m512i = _mm512_zextsi128_si512(_mm_cvtsi32_si128(sum2 as i32));

    let dot2v: __m512i = _mm512_set_epi8(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
                                         20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
                                         38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
                                         56, 57, 58, 59, 60, 61, 62, 63, 64);
    let dot3v: __m512i = _mm512_set1_epi16(1);
    let zero: __m512i = _mm512_setzero_si512();

    while len >= 64 {
        let mut vs1_0: __m512i = vs1;
        let mut vs3: __m512i = _mm512_setzero_si512();

        let mut k: c_int = if len < NMAX as usize { len as c_int } else { NMAX as c_int };
        k -= k % 64;
        len -= k as usize;

        while k >= 64 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 64 vs1 + sum( (64-i+1) c[i] )
            */
            let vbuf: __m512i = _mm512_loadu_si512(buf as *const __m512i);
            buf = buf.add(64);
            k -= 64;

            let vs1_sad: __m512i = _mm512_sad_epu8(vbuf, zero);
            let v_short_sum2: __m512i = _mm512_maddubs_epi16(vbuf, dot2v);
            vs1 = _mm512_add_epi32(vs1_sad, vs1);
            vs3 = _mm512_add_epi32(vs3, vs1_0);
            let vsum2: __m512i = _mm512_madd_epi16(v_short_sum2, dot3v);
            vs2 = _mm512_add_epi32(vsum2, vs2);
            vs1_0 = vs1;
        }

        vs3 = _mm512_slli_epi32(vs3, 6);
        vs2 = _mm512_add_epi32(vs2, vs3);

        adler = partial_hsum(vs1) % BASE;
        vs1 = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler as i32));
        sum2 = _mm512_reduce_add_epu32(vs2) % BASE;
        vs2 = _mm512_zextsi128_si512(_mm_cvtsi32_si128(sum2 as i32));
    }

    /* Process tail (len < 64). */
    adler32_len_16(adler, buf, len, sum2)
}
