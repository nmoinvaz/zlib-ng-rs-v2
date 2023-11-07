/* adler32_avx512.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_avx512_p::*;
use crate::adler32_p::*;
#[cfg(feature = "x86_avx2")]
use crate::cpu_features::adler32_avx2;
#[cfg(all(feature = "x86_ssse3", not(feature = "x86_avx2")))]
use crate::cpu_features::adler32_ssse3;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl")]
unsafe fn adler32_fold_copy_impl<const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
    if src.is_null() {
        return 1;
    }
    if len == 0 {
        return adler;
    }

    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    loop {
        if len < 64 {
            /* This handles the remaining copies, just call normal adler checksum after this */
            if COPY {
                let storemask: __mmask64 = 0xFFFFFFFFFFFFFFFF >> (64 - len);
                let copy_vec: __m512i = _mm512_maskz_loadu_epi8(storemask, src as *const i8);
                _mm512_mask_storeu_epi8(dst as *mut i8, storemask, copy_vec);
            }

            #[cfg(feature = "x86_avx2")]
            return adler32_avx2(adler, src, len);
            #[cfg(all(feature = "x86_ssse3", not(feature = "x86_avx2")))]
            return adler32_ssse3(adler, src, len);
            #[cfg(not(any(feature = "x86_avx2", feature = "x86_ssse3")))]
            return adler32_len_16(adler0, src, len, adler1);
        }

        let (mut vbuf, mut vs1_0, mut vs3): (__m512i, __m512i, __m512i);

        let dot2v: __m512i = _mm512_set_epi8(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
                                             20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
                                             38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
                                             56, 57, 58, 59, 60, 61, 62, 63, 64);
        let dot3v: __m512i = _mm512_set1_epi16(1);
        let zero: __m512i = _mm512_setzero_si512();
        let mut k: usize;

        while len >= 64 {
            let mut vs1: __m512i = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler0 as i32));
            let mut vs2: __m512i = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler1 as i32));
            vs1_0 = vs1;
            vs3 = _mm512_setzero_si512();

            k = MIN!(len, NMAX as usize);
            k -= k % 64;
            len -= k;

            while k >= 64 {
                /*
                   vs1 = adler + sum(c[i])
                   vs2 = sum2 + 64 vs1 + sum( (64-i+1) c[i] )
                */
                vbuf = _mm512_loadu_si512(src as *const __m512i);

                if COPY {
                    _mm512_storeu_si512(dst as *mut __m512i, vbuf);
                    dst = dst.add(64);
                }

                src = src.add(64);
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

            adler0 = partial_hsum(vs1) % BASE;
            adler1 = _mm512_reduce_add_epu32(vs2) % BASE;
        }

        adler = adler0 | (adler1 << 16);

        /* Process tail (len < 64). */
        if len == 0 {
            return adler;
        }
    }
}

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl")]
pub unsafe fn adler32_fold_copy_avx512(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler32_fold_copy_impl::<true>(adler, dst, src, len)
}

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl")]
pub unsafe fn adler32_avx512(adler: u32, src: *const u8, len: usize) -> u32 {
    adler32_fold_copy_impl::<false>(adler, core::ptr::null_mut(), src, len)
}
