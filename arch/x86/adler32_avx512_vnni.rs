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
use crate::arch_functions::{adler32_avx2, adler32_ssse3};
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,avx512vnni,bmi1,bmi2")]
pub unsafe fn adler32_avx512_vnni(mut adler: u32, mut src: *const u8, mut len: usize) -> u32 {
    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    loop {
        if len < 32 {
            /* LLVM 17+ omits vzeroupper here: https://github.com/llvm/llvm-project/issues/251253 */
            _mm256_zeroupper();
            return adler32_ssse3(adler, src, len);
        }

        if len < 64 {
            return adler32_avx2(adler, src, len);
        }

        let dot2v: __m512i = _mm512_set_epi8(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
                                             20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
                                             38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
                                             56, 57, 58, 59, 60, 61, 62, 63, 64);

        let (mut vs1, mut vs2_0): (__m512i, __m512i);

        while len >= 64 {
            vs1 = _mm512_setzero_si512();
            vs2_0 = _mm512_setzero_si512();
            let mut k: usize = ALIGN_DOWN!(MIN!(len, NMAX as usize), 64);
            len -= k;
            /* The sums start at zero and the incoming s1 enters s2 here, so the vector work does not wait on the
             * previous call's checksum */
            adler1 += k as u32 * adler0;
            let mut vs1_0: __m512i = vs1;
            let mut vs3: __m512i = _mm512_setzero_si512();

            let mut vs2_1: __m512i = _mm512_setzero_si512();
            let mut vs2_2: __m512i = _mm512_setzero_si512();
            let mut vs2_3: __m512i = _mm512_setzero_si512();

            let (mut vbuf0, mut vbuf1, mut vbuf2, mut vbuf3): (__m512i, __m512i, __m512i, __m512i);

            /* Remainder peeling for 256-byte alignment boundaries */
            while k % 256 != 0 {
                vbuf0 = _mm512_loadu_si512(src as *const __m512i);
                src = src.add(64);
                k -= 64;

                let vs1_sad: __m512i = _mm512_sad_epu8(vbuf0, _mm512_setzero_si512());
                vs1 = _mm512_add_epi32(vs1, vs1_sad);
                vs3 = _mm512_add_epi32(vs3, vs1_0);
                vs2_0 = _mm512_dpbusd_epi32(vs2_0, vbuf0, dot2v);
                vs1_0 = vs1;
            }

            /* Manually unrolled by 4 to maximize ILP with separate accumulators */
            while k >= 256 {
                vbuf0 = _mm512_loadu_si512(src as *const __m512i);
                vbuf1 = _mm512_loadu_si512(src.add(64) as *const __m512i);
                vbuf2 = _mm512_loadu_si512(src.add(128) as *const __m512i);
                vbuf3 = _mm512_loadu_si512(src.add(192) as *const __m512i);
                src = src.add(256);
                k -= 256;

                // Chunk 0
                let vs1_sad0: __m512i = _mm512_sad_epu8(vbuf0, _mm512_setzero_si512());
                vs1 = _mm512_add_epi32(vs1, vs1_sad0);
                vs3 = _mm512_add_epi32(vs3, vs1_0);
                vs2_0 = _mm512_dpbusd_epi32(vs2_0, vbuf0, dot2v);

                // Chunk 1
                vs3 = _mm512_add_epi32(vs3, vs1);
                let vs1_sad1: __m512i = _mm512_sad_epu8(vbuf1, _mm512_setzero_si512());
                vs1 = _mm512_add_epi32(vs1, vs1_sad1);
                vs2_1 = _mm512_dpbusd_epi32(vs2_1, vbuf1, dot2v);

                // Chunk 2
                vs3 = _mm512_add_epi32(vs3, vs1);
                let vs1_sad2: __m512i = _mm512_sad_epu8(vbuf2, _mm512_setzero_si512());
                vs1 = _mm512_add_epi32(vs1, vs1_sad2);
                vs2_2 = _mm512_dpbusd_epi32(vs2_2, vbuf2, dot2v);

                // Chunk 3
                vs3 = _mm512_add_epi32(vs3, vs1);
                let vs1_sad3: __m512i = _mm512_sad_epu8(vbuf3, _mm512_setzero_si512());
                vs1 = _mm512_add_epi32(vs1, vs1_sad3);
                vs2_3 = _mm512_dpbusd_epi32(vs2_3, vbuf3, dot2v);

                vs1_0 = vs1;
            }

            /* Scale baseline accumulators by 64 bytes. 128 rolls over the sign bit
             * and the dot product instruction forces the multiplicand to be interpreted
             * as signed prior to the accumulation */
            vs3 = _mm512_slli_epi32(vs3, 6);
            vs2_0 = _mm512_add_epi32(vs2_0, vs3);

            vs2_0 = _mm512_add_epi32(vs2_0, vs2_1);
            vs2_2 = _mm512_add_epi32(vs2_2, vs2_3);
            vs2_0 = _mm512_add_epi32(vs2_0, vs2_2);

            adler0 = (adler0 + partial_hsum(vs1)) % BASE;
            adler1 = (adler1 + _mm512_reduce_add_epu32(vs2_0)) % BASE;
        }

        adler = adler0 | (adler1 << 16);

        /* Process tail (len < 64). */
        if len == 0 {
            return adler;
        }
    }
}
/* Use 256-bit vectors when copying because 512-bit variant is slower for numerous architectural reasons */
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,avx512vnni,bmi1,bmi2")]
pub unsafe fn adler32_copy_avx512_vnni(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    loop {
        if len < 32 {
            let storemask: __mmask32 = _bzhi_u32(0xFFFFFFFF, len as u32);
            let copy_vec: __m256i = _mm256_maskz_loadu_epi8(storemask, src as *const i8);
            _mm256_mask_storeu_epi8(dst as *mut i8, storemask, copy_vec);

            return adler32_ssse3(adler, src, len);
        }

        let dot2v: __m256i = _mm256_set_epi8(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
                                             20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32);

        let (mut vs1, mut vs2_0): (__m256i, __m256i);

        while len >= 32 {
            vs1 = _mm256_setzero_si256();
            vs2_0 = _mm256_setzero_si256();
            let mut k: usize = ALIGN_DOWN!(MIN!(len, NMAX as usize), 32);
            len -= k;
            /* The sums start at zero and the incoming s1 enters s2 here, so the vector work does not wait on the
             * previous call's checksum */
            adler1 += k as u32 * adler0;

            let mut vs1_0: __m256i = vs1;
            let mut vs3: __m256i = _mm256_setzero_si256();

            let mut vs2_1: __m256i = _mm256_setzero_si256();
            let mut vs2_2: __m256i = _mm256_setzero_si256();
            let mut vs2_3: __m256i = _mm256_setzero_si256();

            let (mut vbuf0, mut vbuf1, mut vbuf2, mut vbuf3): (__m256i, __m256i, __m256i, __m256i);

            while k % 128 != 0 {
                vbuf0 = _mm256_loadu_si256(src as *const __m256i);
                _mm256_storeu_si256(dst as *mut __m256i, vbuf0);
                dst = dst.add(32);
                src = src.add(32);
                k -= 32;

                let vs1_sad: __m256i = _mm256_sad_epu8(vbuf0, _mm256_setzero_si256());
                vs1 = _mm256_add_epi32(vs1, vs1_sad);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                vs2_0 = _mm256_dpbusd_epi32(vs2_0, vbuf0, dot2v);
                vs1_0 = vs1;
            }

            /* Manually unrolled by 4 blocks (128 bytes total per iteration) */
            while k >= 128 {
                vbuf0 = _mm256_loadu_si256(src as *const __m256i);
                vbuf1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
                vbuf2 = _mm256_loadu_si256(src.add(64) as *const __m256i);
                vbuf3 = _mm256_loadu_si256(src.add(96) as *const __m256i);
                src = src.add(128);
                k -= 128;

                _mm256_storeu_si256(dst as *mut __m256i, vbuf0);
                _mm256_storeu_si256(dst.add(32) as *mut __m256i, vbuf1);
                _mm256_storeu_si256(dst.add(64) as *mut __m256i, vbuf2);
                _mm256_storeu_si256(dst.add(96) as *mut __m256i, vbuf3);
                dst = dst.add(128);

                let vs1_sad0: __m256i = _mm256_sad_epu8(vbuf0, _mm256_setzero_si256());
                vs1 = _mm256_add_epi32(vs1, vs1_sad0);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                vs2_0 = _mm256_dpbusd_epi32(vs2_0, vbuf0, dot2v);

                vs3 = _mm256_add_epi32(vs3, vs1);
                let vs1_sad1: __m256i = _mm256_sad_epu8(vbuf1, _mm256_setzero_si256());
                vs1 = _mm256_add_epi32(vs1, vs1_sad1);
                vs2_1 = _mm256_dpbusd_epi32(vs2_1, vbuf1, dot2v);

                vs3 = _mm256_add_epi32(vs3, vs1);
                let vs1_sad2: __m256i = _mm256_sad_epu8(vbuf2, _mm256_setzero_si256());
                vs1 = _mm256_add_epi32(vs1, vs1_sad2);
                vs2_2 = _mm256_dpbusd_epi32(vs2_2, vbuf2, dot2v);

                vs3 = _mm256_add_epi32(vs3, vs1);
                let vs1_sad3: __m256i = _mm256_sad_epu8(vbuf3, _mm256_setzero_si256());
                vs1 = _mm256_add_epi32(vs1, vs1_sad3);
                vs2_3 = _mm256_dpbusd_epi32(vs2_3, vbuf3, dot2v);

                vs1_0 = vs1;
            }

            vs3 = _mm256_slli_epi32(vs3, 5);
            vs2_0 = _mm256_add_epi32(vs2_0, vs3);

            vs2_0 = _mm256_add_epi32(vs2_0, vs2_1);
            vs2_2 = _mm256_add_epi32(vs2_2, vs2_3);
            vs2_0 = _mm256_add_epi32(vs2_0, vs2_2);

            adler0 = (adler0 + partial_hsum256(vs1)) % BASE;
            adler1 = (adler1 + hsum256(vs2_0)) % BASE;
        }

        adler = adler0 | (adler1 << 16);

        /* Process tail (len < 32). */
        if len == 0 {
            return adler;
        }
    }
}
