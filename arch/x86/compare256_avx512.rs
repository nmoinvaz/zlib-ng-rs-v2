/* compare256_avx512.rs -- AVX512 version of compare256
 * Copyright (C) 2025 Hans Kristian Rosbach
 * Based on AVX2 implementation by Mika T. Lindqvist
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::{zng_ctz32, zng_ctz64};
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn compare256_avx512_static(src0: *const u8, src1: *const u8) -> u32 {
    let (zmm_src0_4, zmm_src1_4): (__m512i, __m512i);
    let (zmm_src0_3, zmm_src1_3): (__m512i, __m512i);
    let (zmm_src0_2, zmm_src1_2): (__m512i, __m512i);
    let (zmm_src0_1, zmm_src1_1): (__m512i, __m512i);
    let (xmm_src0_0, xmm_src1_0): (__m128i, __m128i);
    let (mask_1, mask_2, mask_3, mask_4): (u64, u64, u64, u64);
    let mask_0: u32;

    // First do a 16byte round before increasing to 64bytes, this reduces the
    // penalty for the short matches, and those are usually the most common ones.
    // This requires us to overlap on the last round, giving a small penalty
    // on matches of 192+ bytes (Still faster than AVX2 though).

    // 16 bytes
    xmm_src0_0 = _mm_loadu_si128(src0 as *const __m128i);
    xmm_src1_0 = _mm_loadu_si128(src1 as *const __m128i);
    mask_0 = _mm_cmpeq_epu8_mask(xmm_src0_0, xmm_src1_0) as u32;
    if mask_0 != 0x0000FFFF {
        return zng_ctz32(!mask_0); /* Invert bits so identical = 0 */
    }

    // 64 bytes
    zmm_src0_1 = _mm512_loadu_si512(src0.add(16) as *const __m512i);
    zmm_src1_1 = _mm512_loadu_si512(src1.add(16) as *const __m512i);
    mask_1 = _mm512_cmpeq_epu8_mask(zmm_src0_1, zmm_src1_1);
    if mask_1 != 0xFFFFFFFFFFFFFFFF {
        return 16 + zng_ctz64(!mask_1);
    }

    // 64 bytes
    zmm_src0_2 = _mm512_loadu_si512(src0.add(80) as *const __m512i);
    zmm_src1_2 = _mm512_loadu_si512(src1.add(80) as *const __m512i);
    mask_2 = _mm512_cmpeq_epu8_mask(zmm_src0_2, zmm_src1_2);
    if mask_2 != 0xFFFFFFFFFFFFFFFF {
        return 80 + zng_ctz64(!mask_2);
    }

    // 64 bytes
    zmm_src0_3 = _mm512_loadu_si512(src0.add(144) as *const __m512i);
    zmm_src1_3 = _mm512_loadu_si512(src1.add(144) as *const __m512i);
    mask_3 = _mm512_cmpeq_epu8_mask(zmm_src0_3, zmm_src1_3);
    if mask_3 != 0xFFFFFFFFFFFFFFFF {
        return 144 + zng_ctz64(!mask_3);
    }

    // 64 bytes (overlaps the previous 16 bytes for fast tail processing)
    zmm_src0_4 = _mm512_loadu_si512(src0.add(192) as *const __m512i);
    zmm_src1_4 = _mm512_loadu_si512(src1.add(192) as *const __m512i);
    mask_4 = _mm512_cmpeq_epu8_mask(zmm_src0_4, zmm_src1_4);
    if mask_4 != 0xFFFFFFFFFFFFFFFF {
        return 192 + zng_ctz64(!mask_4);
    }

    256
}

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
pub unsafe fn compare256_avx512(src0: *const u8, src1: *const u8) -> u32 {
    compare256_avx512_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] longest_match_avx512, compare256_avx512_static, false, false);
match_tpl!(#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] longest_match_slow_knuth_avx512, compare256_avx512_static, true, false);
match_tpl!(#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] longest_match_slow_roll_avx512, compare256_avx512_static, true, true);
