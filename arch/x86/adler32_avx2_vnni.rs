/* adler32_avx2_vnni.rs -- compute the Adler-32 checksum of a data stream
 * Based on Brian Bockelman's AVX2 version
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_avx2_p::*;
use crate::adler32_p::*;
use crate::arch_functions::adler32_ssse3;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[target_feature(enable = "avx2,avxvnni,bmi1,bmi2")]
pub unsafe fn adler32_avx2_vnni(mut adler: u32, mut src: *const u8, mut len: usize) -> u32 {
    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    loop {
        if len < 16 {
            return adler32_copy_tail::<15, false>(adler0, core::ptr::null_mut(), src, len, adler1, true);
        } else if len < 32 {
            /* LLVM 17+ omits vzeroupper here: https://github.com/llvm/llvm-project/issues/251253 */
            _mm256_zeroupper();
            return adler32_ssse3(adler, src, len);
        }

        let dot2v: __m256i = _mm256_setr_epi8(64, 63, 62, 61, 60, 59, 58, 57, 56, 55, 54, 53, 52, 51, 50, 49, 48, 47,
                                              46, 45, 44, 43, 42, 41, 40, 39, 38, 37, 36, 35, 34, 33);
        let dot2v_0: __m256i = _mm256_setr_epi8(32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15,
                                                14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1);

        /* Just like the avx512 version but we need to split over 2 registers */
        let (mut vs1a, mut vs2a, mut vs2_0a): (__m256i, __m256i, __m256i);
        let (mut vs1b, mut vs2b, mut vs2_0b): (__m256i, __m256i, __m256i);

        while len >= 32 {
            vs1a = _mm256_setzero_si256();
            vs2a = _mm256_setzero_si256();

            vs1b = _mm256_setzero_si256();
            vs2b = _mm256_setzero_si256();

            let mut vs1_0a: __m256i = vs1a;
            let mut vs1_0b: __m256i = vs1b;
            let mut vs3: __m256i = _mm256_setzero_si256();
            let mut vs3b: __m256i = _mm256_setzero_si256();
            vs2_0a = _mm256_setzero_si256();
            vs2_0b = _mm256_setzero_si256();

            let mut k: usize = ALIGN_DOWN!(MIN!(len, NMAX as usize), 32);
            len -= k;
            /* The sums start at zero and the incoming s1 enters s2 here, so the vector work does not wait on the
             * previous call's checksum */
            adler1 += k as u32 * adler0;

            /* We might get a tad bit more ILP here if we sum to a second register in the loop */
            let (mut vbuf0, mut vbuf1, mut vbuf2, mut vbuf3): (__m256i, __m256i, __m256i, __m256i);

            /* Manually unrolled this loop by 4 for a decent amount of ILP */
            while k >= 128 {
                /*
                   vs1 = adler + sum(c[i])
                   vs2 = sum2 + 64 vs1 + sum( (64-i+1) c[i] )
                */
                vbuf0 = _mm256_loadu_si256(src as *const __m256i);
                vbuf1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
                vbuf2 = _mm256_loadu_si256(src.add(64) as *const __m256i);
                vbuf3 = _mm256_loadu_si256(src.add(96) as *const __m256i);
                src = src.add(128);
                k -= 128;

                let mut vs1_sada: __m256i = _mm256_sad_epu8(vbuf0, _mm256_setzero_si256());
                let mut vs1_sadb: __m256i = _mm256_sad_epu8(vbuf1, _mm256_setzero_si256());

                vs1a = _mm256_add_epi32(vs1a, vs1_sada);
                vs1b = _mm256_add_epi32(vs1b, vs1_sadb);

                vs3 = _mm256_add_epi32(vs3, vs1_0a);
                vs3b = _mm256_add_epi32(vs3b, vs1_0b);

                vs2a = _mm256_dpbusd_avx_epi32(vs2a, vbuf0, dot2v);
                vs2b = _mm256_dpbusd_avx_epi32(vs2b, vbuf1, dot2v_0);

                vs3 = _mm256_add_epi32(vs3, vs1a);
                vs3b = _mm256_add_epi32(vs3b, vs1b);

                vs1_sada = _mm256_sad_epu8(vbuf2, _mm256_setzero_si256());
                vs1_sadb = _mm256_sad_epu8(vbuf3, _mm256_setzero_si256());

                vs1a = _mm256_add_epi32(vs1a, vs1_sada);
                vs1b = _mm256_add_epi32(vs1b, vs1_sadb);

                vs2_0a = _mm256_dpbusd_avx_epi32(vs2_0a, vbuf2, dot2v);
                vs2_0b = _mm256_dpbusd_avx_epi32(vs2_0b, vbuf3, dot2v_0);

                vs1_0a = vs1a;
                vs1_0b = vs1b;
            }

            vs3 = _mm256_add_epi32(vs3, vs3b);
            vs3 = _mm256_slli_epi32(vs3, 6);
            vs2_0a = _mm256_add_epi32(vs2_0a, vs2_0b);
            vs2a = _mm256_add_epi32(vs2a, vs3);
            vs2a = _mm256_add_epi32(vs2a, vs2_0a);
            vs2a = _mm256_add_epi32(vs2a, vs2b);
            vs1a = _mm256_add_epi32(vs1a, vs1b);
            vs1_0a = _mm256_add_epi32(vs1_0a, vs1_0b);

            vs3 = _mm256_setzero_si256();

            while k >= 32 {
                let vbuf: __m256i = _mm256_loadu_si256(src as *const __m256i);
                src = src.add(32);
                k -= 32;

                let vs1_sad: __m256i = _mm256_sad_epu8(vbuf, _mm256_setzero_si256()); // Sum of abs diff, resulting in 2 x int32's

                vs1a = _mm256_add_epi32(vs1a, vs1_sad);
                vs3 = _mm256_add_epi32(vs3, vs1_0a);
                vs2a = _mm256_dpbusd_avx_epi32(vs2a, vbuf, dot2v_0);
                vs1_0a = vs1a;
            }

            vs3 = _mm256_slli_epi32(vs3, 5);
            vs2a = _mm256_add_epi32(vs2a, vs3);

            adler0 = (adler0 + partial_hsum256(vs1a)) % BASE;
            adler1 = (adler1 + hsum256(vs2a)) % BASE;
        }

        adler = adler0 | (adler1 << 16);

        if len == 0 {
            return adler;
        }
    }
}

/* There's a data dependency bubble to pop here to maximize throughput but I haven't been able to quite factor
 * out exactly what gets us there. I'm leaving this here as this is the closest I managed to get. For performance
 * cores on Raptor Lake, the avx2 copy function is faster. For E-cores, this function is faster. There's
 * likely some sophisticated fusion happening on Raptor Cove that is just not happening on Gracemont */

#[cfg(any())]
#[target_feature(enable = "avx2,avxvnni,bmi1,bmi2")]
pub unsafe fn adler32_copy_avx2_vnni(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    loop {
        if len < 16 {
            return adler32_copy_tail::<15, true>(adler0, dst, src, len, adler1, true);
        } else if len < 32 {
            return adler32_copy_sse42(adler, dst, src, len);
        }

        let dot2v: __m256i = _mm256_setr_epi8(64, 63, 62, 61, 60, 59, 58, 57, 56, 55, 54, 53, 52, 51, 50, 49, 48, 47,
                                              46, 45, 44, 43, 42, 41, 40, 39, 38, 37, 36, 35, 34, 33);
        let dot2v_0: __m256i = _mm256_setr_epi8(32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15,
                                                14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1);

        let (mut vs1, mut vs2, mut vs2_0, mut vs3_0): (__m256i, __m256i, __m256i, __m256i);

        while len >= 32 {
            vs1 = _mm256_zextsi128_si256(_mm_cvtsi32_si128(adler0 as i32));
            vs2 = _mm256_zextsi128_si256(_mm_cvtsi32_si128(adler1 as i32));
            let mut vs1_0: __m256i = vs1;
            let mut vs1_1: __m256i = _mm256_setzero_si256();
            let mut vs3: __m256i = _mm256_setzero_si256();
            vs2_0 = vs3;
            vs3_0 = vs3;

            let mut k: usize = MIN!(len, NMAX as usize);
            k -= k % 32;
            len -= k;

            /* We might get a tad bit more ILP here if we sum to a second register in the loop */
            let (mut vbuf0, mut vbuf1): (__m256i, __m256i);

            /* Manually unrolled this loop by 2 for a decent amount of ILP */
            while k >= 64 {
                /*
                   vs1 = adler + sum(c[i])
                   vs2 = sum2 + 64 vs1 + sum( (64-i+1) c[i] )
                */
                vbuf0 = _mm256_loadu_si256(src as *const __m256i);
                vbuf1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
                _mm256_storeu_si256(dst as *mut __m256i, vbuf0);
                _mm256_storeu_si256(dst.add(32) as *mut __m256i, vbuf1);
                src = src.add(64);
                dst = dst.add(64);
                k -= 64;

                let vs1_sad: __m256i = _mm256_sad_epu8(vbuf0, _mm256_setzero_si256());
                let vs1_sad2: __m256i = _mm256_sad_epu8(vbuf1, _mm256_setzero_si256());

                /* multiply-add, resulting in 16 ints. Fuse with sum stage from prior versions, as we now have the dp
                 * instructions to eliminate them */
                vs2 = _mm256_dpbusd_avx_epi32(vs2, vbuf0, dot2v);
                vs2_0 = _mm256_dpbusd_avx_epi32(vs2_0, vbuf1, dot2v_0);

                vs1_0 = _mm256_add_epi32(vs1_0, vs1_sad);
                vs1_1 = _mm256_add_epi32(vs1_1, vs1_sad2);

                vs3_0 = _mm256_add_epi32(vs3_0, vs1_1);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                vs1_0 = vs1;
            }

            vs2 = _mm256_add_epi32(vs2_0, vs2);
            vs3 = _mm256_slli_epi32(vs3, 6);
            vs2 = _mm256_add_epi32(vs2, vs3);
            vs2 = _mm256_add_epi32(vs3_0, vs2);
            vs3 = _mm256_setzero_si256();

            while k >= 32 {
                let vbuf: __m256i = _mm256_loadu_si256(src as *const __m256i);
                _mm256_storeu_si256(dst as *mut __m256i, vbuf);
                src = src.add(32);
                dst = dst.add(32);
                k -= 32;

                let vs1_sad: __m256i = _mm256_sad_epu8(vbuf, _mm256_setzero_si256()); // Sum of abs diff, resulting in 2 x int32's

                vs1 = _mm256_add_epi32(vs1, vs1_sad);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                vs2 = _mm256_dpbusd_avx_epi32(vs2, vbuf, dot2v_0);
                vs1_0 = vs1;
            }

            vs3 = _mm256_slli_epi32(vs3, 5);
            vs2 = _mm256_add_epi32(vs2, vs3);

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
