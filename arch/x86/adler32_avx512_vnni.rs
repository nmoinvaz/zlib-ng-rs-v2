/* adler32_avx512_vnni.rs -- compute the Adler-32 checksum of a data stream
 * Based on Brian Bockelman's AVX2 version
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
#[cfg(feature = "x86_avx2_adler32")]
use crate::cpu_features::adler32_avx2;
#[cfg(feature = "x86_sse41_adler32")]
use crate::cpu_features::adler32_sse41;
#[cfg(not(any(feature = "x86_avx2_adler32", feature = "x86_sse41_adler32")))]
use crate::zbuild::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uchar};

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,avx512vnni")]
fn partial_hsum(x: __m512i) -> u32 {
    /* We need a permutation vector to extract every other integer. The
     * rest are going to be zeros. Marking this const so the compiler stands
     * a better chance of keeping this resident in a register through entire
     * loop execution. We certainly have enough zmm registers (32) */
    let perm_vec: __m512i = _mm512_setr_epi32(0, 2, 4, 6, 8, 10, 12, 14,
                                              1, 1, 1, 1, 1,  1,  1,  1);

    let non_zero: __m512i = _mm512_permutexvar_epi32(perm_vec, x);

    /* From here, it's a simple 256 bit wide reduction sum */
    let non_zero_avx: __m256i = _mm512_castsi512_si256(non_zero);

    /* See Agner Fog's vectorclass for a decent reference. Essentially, phadd is
     * pretty slow, much slower than the longer instruction sequence below */
    let sum1: __m128i = _mm_add_epi32(_mm256_extracti128_si256(non_zero_avx, 1),
                                      _mm256_castsi256_si128(non_zero_avx));
    let sum2: __m128i = _mm_add_epi32(sum1, _mm_unpackhi_epi64(sum1, sum1));
    let sum3: __m128i = _mm_add_epi32(sum2, _mm_shuffle_epi32(sum2, 1));
    _mm_cvtsi128_si32(sum3) as u32
}

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn adler32_avx512_vnni(mut adler: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let mut sum2: u32;

    /* For impossibly tiny sizes, use the smaller width versions. We still need
     * to check for compile time support for these but they are likely there */
    #[cfg(feature = "x86_sse41_adler32")]
    if len < 32 {
        return adler32_sse41(adler, buf, len);
    }

    #[cfg(feature = "x86_avx2_adler32")]
    if len < 64 {
        return adler32_avx2(adler, buf, len);
    }

     /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* Only capture these corner cases if we didn't compile with SSE41 and AVX2 support
     * This should make for shorter compiled code */
    #[cfg(not(any(feature = "x86_avx2_adler32", feature = "x86_sse41_adler32")))]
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

    /* We want to place initial adler sum at vector position 0, as it is one of the lanes that line up
     * with the sum of absolute differences' reduction sum. If we do this, we can get away with a partial,
     * less expensive horizontal sum for the vs1 component at the end. It also happens to be marginally better
     * (by a single cycle) to do this with the ancient vmovd insruction, and simply allow the register to be
     * aliased up to a 512 bit wide zmm */
    let mut vs1: __m512i = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler as i32));
    let mut vs2: __m512i = _mm512_zextsi128_si512(_mm_cvtsi32_si128(sum2 as i32));

    let dot2v: __m512i = _mm512_set_epi8(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
                                         20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
                                         38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
                                         56, 57, 58, 59, 60, 61, 62, 63, 64);

    let zero: __m512i = _mm512_setzero_si512();

    while len >= 64 {
        let mut k: c_int = if len < NMAX as usize { len as c_int } else { NMAX as c_int };
        k -= k % 64;
        len -= k as usize;
        let mut vs1_0: __m512i = vs1;
        let mut vs3: __m512i = _mm512_setzero_si512();

        /* We might get a tad bit more ILP here if we sum to a second register in the loop */
        let mut vs2_1: __m512i = _mm512_setzero_si512();
        let (mut vbuf0, mut vbuf1): (__m512i, __m512i);

        /* Remainder peeling */
        if k % 128 != 0 {
            vbuf1 = _mm512_loadu_si512(buf as *const __m512i);
            buf = buf.add(64);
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
            vbuf0 = _mm512_loadu_si512(buf as *const __m512i);
            vbuf1 = _mm512_loadu_si512(buf.add(64) as *const __m512i);
            buf = buf.add(128);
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

        adler = partial_hsum(vs1) % BASE;
        vs1 = _mm512_zextsi128_si512(_mm_cvtsi32_si128(adler as i32));
        sum2 = _mm512_reduce_add_epi32(vs2) as u32 % BASE;
        vs2 = _mm512_zextsi128_si512(_mm_cvtsi32_si128(sum2 as i32));
    }

    /* Process tail (len < 64). */
    adler32_len_16(adler, buf, len, sum2)
}
