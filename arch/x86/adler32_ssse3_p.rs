/* adler32_ssse3_p.rs -- adler32 ssse3 utility functions
 * Copyright (C) 2022 Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[inline]
#[target_feature(enable = "ssse3")]
pub fn partial_hsum(x: __m128i) -> u32 {
    let second_int: __m128i = _mm_bsrli_si128(x, 8);
    let sum: __m128i = _mm_add_epi32(x, second_int);
    _mm_cvtsi128_si32(sum) as u32
}

#[inline]
#[target_feature(enable = "ssse3")]
pub fn hsum(x: __m128i) -> u32 {
    let sum1: __m128i = _mm_unpackhi_epi64(x, x);
    let sum2: __m128i = _mm_add_epi32(x, sum1);
    let sum3: __m128i = _mm_shuffle_epi32(sum2, 0x01);
    let sum4: __m128i = _mm_add_epi32(sum2, sum3);
    _mm_cvtsi128_si32(sum4) as u32
}
