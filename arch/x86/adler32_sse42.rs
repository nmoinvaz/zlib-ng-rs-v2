/* adler32_sse42.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zbuild::UNLIKELY;
use crate::adler32_ssse3_p::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[target_feature(enable = "sse4.2")]
pub unsafe fn adler32_copy_sse42(adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    if UNLIKELY(len < 16) {
        return adler32_copy_tail::<15, true>(adler0, dst, src, len, adler1, true);
    }

    let (mut vbuf, mut vbuf_0): (__m128i, __m128i);
    let (mut vs1_0, mut vs3, mut vs1, mut vs2, mut vs2_0): (__m128i, __m128i, __m128i, __m128i, __m128i);
    let (mut v_sad_sum1, mut v_short_sum2, mut v_short_sum2_0): (__m128i, __m128i, __m128i);
    let (mut v_sad_sum2, mut vsum2, mut vsum2_0): (__m128i, __m128i, __m128i);
    let dot2v: __m128i = _mm_setr_epi8(32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17);
    let dot2v_0: __m128i = _mm_setr_epi8(16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1);
    let dot3v: __m128i = _mm_set1_epi16(1);

    while len >= 16 {
        let mut k: usize = ALIGN_DOWN!(MIN!(len, NMAX as usize), 16);
        len -= k;
        /* The sums start at zero and the incoming s1 enters s2 here, so the vector work does not wait on the
         * previous call's checksum */
        adler1 += k as u32 * adler0;

        vs1 = _mm_setzero_si128();
        vs2 = _mm_setzero_si128();

        vs3 = _mm_setzero_si128();
        vs2_0 = _mm_setzero_si128();
        vs1_0 = vs1;

        while k >= 32 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
            */
            vbuf = _mm_loadu_si128(src as *const __m128i);
            vbuf_0 = _mm_loadu_si128(src.add(16) as *const __m128i);
            src = src.add(32);
            k -= 32;

            v_sad_sum1 = _mm_sad_epu8(vbuf, _mm_setzero_si128());
            v_sad_sum2 = _mm_sad_epu8(vbuf_0, _mm_setzero_si128());
            _mm_storeu_si128(dst as *mut __m128i, vbuf);
            _mm_storeu_si128(dst.add(16) as *mut __m128i, vbuf_0);
            dst = dst.add(32);

            v_short_sum2 = _mm_maddubs_epi16(vbuf, dot2v);
            v_short_sum2_0 = _mm_maddubs_epi16(vbuf_0, dot2v_0);

            vs1 = _mm_add_epi32(v_sad_sum1, vs1);
            vs3 = _mm_add_epi32(vs1_0, vs3);

            vsum2 = _mm_madd_epi16(v_short_sum2, dot3v);
            vsum2_0 = _mm_madd_epi16(v_short_sum2_0, dot3v);
            vs1 = _mm_add_epi32(v_sad_sum2, vs1);
            vs2 = _mm_add_epi32(vsum2, vs2);
            vs2_0 = _mm_add_epi32(vsum2_0, vs2_0);
            vs1_0 = vs1;
        }

        vs2 = _mm_add_epi32(vs2_0, vs2);
        vs3 = _mm_slli_epi32(vs3, 5);
        vs2 = _mm_add_epi32(vs3, vs2);
        vs3 = _mm_setzero_si128();

        while k >= 16 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
            */
            vbuf = _mm_loadu_si128(src as *const __m128i);
            src = src.add(16);
            k -= 16;

            v_sad_sum1 = _mm_sad_epu8(vbuf, _mm_setzero_si128());
            v_short_sum2 = _mm_maddubs_epi16(vbuf, dot2v_0);

            vs1 = _mm_add_epi32(v_sad_sum1, vs1);
            vs3 = _mm_add_epi32(vs1_0, vs3);
            vsum2 = _mm_madd_epi16(v_short_sum2, dot3v);
            vs2 = _mm_add_epi32(vsum2, vs2);
            vs1_0 = vs1;

            _mm_storeu_si128(dst as *mut __m128i, vbuf);
            dst = dst.add(16);
        }

        vs3 = _mm_slli_epi32(vs3, 4);
        vs2 = _mm_add_epi32(vs2, vs3);

        adler0 = (adler0 + partial_hsum(vs1)) % BASE;
        adler1 = (adler1 + hsum(vs2)) % BASE;
    }

    /* If this is true, there's fewer than 16 elements remaining */
    if len != 0 {
        return adler32_copy_tail::<15, true>(adler0, dst, src, len, adler1, true);
    }

    adler0 | (adler1 << 16)
}
