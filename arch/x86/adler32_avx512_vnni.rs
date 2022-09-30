/* adler32_avx512_vnni.rs -- compute the Adler-32 checksum of a data stream
 * Based on Brian Bockelman's AVX2 version
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_avx2_p::*;
use crate::adler32_avx512_p::*;
use crate::adler32_p::*;
#[cfg(feature = "x86_avx2_adler32")]
use crate::cpu_features::adler32_avx2;
#[cfg(feature = "x86_ssse3_adler32")]
use crate::cpu_features::adler32_ssse3;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::c_ulong;

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn adler32_avx512_vnni(mut adler: u32, mut src: *const u8, mut len: usize) -> u32 {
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
        if len < 32 {
            #[cfg(feature = "x86_ssse3_adler32")]
            return adler32_ssse3(adler, src, len);
            #[cfg(not(feature = "x86_ssse3_adler32"))]
            return adler32_len_16(adler0, src, len, adler1);
        }

        if len < 64 {
            #[cfg(feature = "x86_avx2_adler32")]
            return adler32_avx2(adler, src, len);
            #[cfg(not(feature = "x86_avx2_adler32"))]
            return adler32_len_16(adler0, src, len, adler1);
        }

        let dot2v: __m512i = _mm512_set_epi8(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
                                             20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
                                             38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
                                             56, 57, 58, 59, 60, 61, 62, 63, 64);

        let zero: __m512i = _mm512_setzero_si512();
        let (mut vs1, mut vs2): (__m512i, __m512i);

        while len >= 64 {
            vs1 = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler0 as i32));
            vs2 = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler1 as i32));
            let mut k: usize = MIN!(len, NMAX as usize);
            k -= k % 64;
            len -= k;
            let mut vs1_0: __m512i = vs1;
            let mut vs3: __m512i = _mm512_setzero_si512();

            /* We might get a tad bit more ILP here if we sum to a second register in the loop */
            let mut vs2_1: __m512i = _mm512_setzero_si512();
            let (mut vbuf0, mut vbuf1): (__m512i, __m512i);

            /* Remainder peeling */
            if k % 128 != 0 {
                vbuf1 = _mm512_loadu_si512(src as *const __m512i);

                src = src.add(64);
                k -= 64;

                let vs1_sad: __m512i = _mm512_sad_epu8(vbuf1, zero);
                vs1 = _mm512_add_epi32(vs1, vs1_sad);
                vs3 = _mm512_add_epi32(vs3, vs1_0);
                vs2 = _mm512_dpbusd_epi32(vs2, vbuf1, dot2v);
                vs1_0 = vs1;
            }

            /* Manually unrolled this loop by 2 for an decent amount of ILP */
            while k >= 128 {
                /*
                   vs1 = adler + sum(c[i])
                   vs2 = sum2 + 64 vs1 + sum( (64-i+1) c[i] )
                */
                vbuf0 = _mm512_loadu_si512(src as *const __m512i);
                vbuf1 = _mm512_loadu_si512(src.add(64) as *const __m512i);
                src = src.add(128);
                k -= 128;

                let mut vs1_sad: __m512i = _mm512_sad_epu8(vbuf0, zero);
                vs1 = _mm512_add_epi32(vs1, vs1_sad);
                vs3 = _mm512_add_epi32(vs3, vs1_0);
                /* multiply-add, resulting in 16 ints. Fuse with sum stage from prior versions, as we now have the dp
                 * instructions to eliminate them */
                vs2 = _mm512_dpbusd_epi32(vs2, vbuf0, dot2v);

                vs3 = _mm512_add_epi32(vs3, vs1);
                vs1_sad = _mm512_sad_epu8(vbuf1, zero);
                vs1 = _mm512_add_epi32(vs1, vs1_sad);
                vs2_1 = _mm512_dpbusd_epi32(vs2_1, vbuf1, dot2v);
                vs1_0 = vs1;
            }

            vs3 = _mm512_slli_epi32(vs3, 6);
            vs2 = _mm512_add_epi32(vs2, vs3);
            vs2 = _mm512_add_epi32(vs2, vs2_1);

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

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn adler32_fold_copy_avx512_vnni(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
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
        if len < 32 {
            /* This handles the remaining copies, just call normal adler checksum after this */
            let storemask: __mmask32 = (0xFFFFFFFF as c_ulong >> (32 - len)) as __mmask32;
            let copy_vec: __m256i = _mm256_maskz_loadu_epi8(storemask, src as *const i8);
            _mm256_mask_storeu_epi8(dst as *mut i8, storemask, copy_vec);

            #[cfg(feature = "x86_ssse3_adler32")]
            return adler32_ssse3(adler, src, len);
            #[cfg(not(feature = "x86_ssse3_adler32"))]
            return adler32_len_16(adler0, src, len, adler1);
        }

        let dot2v: __m256i = _mm256_set_epi8(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
                                             20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32);

        let zero: __m256i = _mm256_setzero_si256();
        let (mut vs1, mut vs2): (__m256i, __m256i);

        while len >= 32 {
            vs1 = _mm256_zextsi128_si256(_mm_cvtsi32_si128(adler0 as i32));
            vs2 = _mm256_zextsi128_si256(_mm_cvtsi32_si128(adler1 as i32));
            let mut k: usize = MIN!(len, NMAX as usize);
            k -= k % 32;
            len -= k;
            let mut vs1_0: __m256i = vs1;
            let mut vs3: __m256i = _mm256_setzero_si256();
            /* We might get a tad bit more ILP here if we sum to a second register in the loop */
            let mut vs2_1: __m256i = _mm256_setzero_si256();
            let (mut vbuf0, mut vbuf1): (__m256i, __m256i);

            /* Remainder peeling */
            if k % 64 != 0 {
                vbuf1 = _mm256_loadu_si256(src as *const __m256i);
                _mm256_storeu_si256(dst as *mut __m256i, vbuf1);
                dst = dst.add(32);

                src = src.add(32);
                k -= 32;

                let vs1_sad: __m256i = _mm256_sad_epu8(vbuf1, zero);
                vs1 = _mm256_add_epi32(vs1, vs1_sad);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                vs2 = _mm256_dpbusd_epi32(vs2, vbuf1, dot2v);
                vs1_0 = vs1;
            }

            /* Manually unrolled this loop by 2 for an decent amount of ILP */
            while k >= 64 {
                /*
                   vs1 = adler + sum(c[i])
                   vs2 = sum2 + 64 vs1 + sum( (64-i+1) c[i] )
                */
                vbuf0 = _mm256_loadu_si256(src as *const __m256i);
                vbuf1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
                _mm256_storeu_si256(dst as *mut __m256i, vbuf0);
                _mm256_storeu_si256(dst.add(32) as *mut __m256i, vbuf1);
                dst = dst.add(64);
                src = src.add(64);
                k -= 64;

                let mut vs1_sad: __m256i = _mm256_sad_epu8(vbuf0, zero);
                vs1 = _mm256_add_epi32(vs1, vs1_sad);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                /* multiply-add, resulting in 16 ints. Fuse with sum stage from prior versions, as we now have the dp
                 * instructions to eliminate them */
                vs2 = _mm256_dpbusd_epi32(vs2, vbuf0, dot2v);

                vs3 = _mm256_add_epi32(vs3, vs1);
                vs1_sad = _mm256_sad_epu8(vbuf1, zero);
                vs1 = _mm256_add_epi32(vs1, vs1_sad);
                vs2_1 = _mm256_dpbusd_epi32(vs2_1, vbuf1, dot2v);
                vs1_0 = vs1;
            }

            vs3 = _mm256_slli_epi32(vs3, 5);
            vs2 = _mm256_add_epi32(vs2, vs3);
            vs2 = _mm256_add_epi32(vs2, vs2_1);

            adler0 = partial_hsum256(vs1) % BASE;
            adler1 = hsum256(vs2) % BASE;
        }

        adler = adler0 | (adler1 << 16);

        /* Process tail (len < 64). */
        if len == 0 {
            return adler;
        }
    }
}
