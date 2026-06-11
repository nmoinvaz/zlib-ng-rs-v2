/* adler32_avx2_p.rs -- adler32 avx2 utility functions
 * Copyright (C) 2022 Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

/* 32 bit horizontal sum, adapted from Agner Fog's vector library. */
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
pub fn hsum256(x: __m256i) -> u32 {
    let sum1: __m128i = _mm_add_epi32(_mm256_extracti128_si256(x, 1),
                                      _mm256_castsi256_si128(x));
    let sum2: __m128i = _mm_add_epi32(sum1, _mm_unpackhi_epi64(sum1, sum1));
    let sum3: __m128i = _mm_add_epi32(sum2, _mm_shuffle_epi32(sum2, 1));
    _mm_cvtsi128_si32(sum3) as u32
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
pub fn partial_hsum256(x: __m256i) -> u32 {
    /* We need a permutation vector to extract every other integer. The
     * rest are going to be zeros */
    let perm_vec: __m256i = _mm256_setr_epi32(0, 2, 4, 6, 1, 1, 1, 1);
    let non_zero: __m256i = _mm256_permutevar8x32_epi32(x, perm_vec);
    let non_zero_sse: __m128i = _mm256_castsi256_si128(non_zero);
    let sum2: __m128i = _mm_add_epi32(non_zero_sse, _mm_unpackhi_epi64(non_zero_sse, non_zero_sse));
    let sum3: __m128i = _mm_add_epi32(sum2, _mm_shuffle_epi32(sum2, 1));
    _mm_cvtsi128_si32(sum3) as u32
}
