/* compare256_avx2.rs -- AVX2 version of compare256
 * Copyright Mika T. Lindqvist  <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::zng_ctz32;
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn compare256_avx2_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        let (mut ymm_src0, mut ymm_src1, mut ymm_cmp): (__m256i, __m256i, __m256i);
        ymm_src0 = _mm256_loadu_si256(src0 as *const __m256i);
        ymm_src1 = _mm256_loadu_si256(src1 as *const __m256i);
        ymm_cmp = _mm256_cmpeq_epi8(ymm_src0, ymm_src1); /* non-identical bytes = 00, identical bytes = FF */
        let mut mask: c_uint = _mm256_movemask_epi8(ymm_cmp) as c_uint;
        if mask != 0xFFFFFFFF {
            return len + zng_ctz32(!mask); /* Invert bits so identical = 0 */
        }

        src0 = src0.add(32);
        src1 = src1.add(32);
        len += 32;

        ymm_src0 = _mm256_loadu_si256(src0 as *const __m256i);
        ymm_src1 = _mm256_loadu_si256(src1 as *const __m256i);
        ymm_cmp = _mm256_cmpeq_epi8(ymm_src0, ymm_src1);
        mask = _mm256_movemask_epi8(ymm_cmp) as c_uint;
        if mask != 0xFFFFFFFF {
            return len + zng_ctz32(!mask);
        }

        src0 = src0.add(32);
        src1 = src1.add(32);
        len += 32;
        if len >= 256 {
            break;
        }
    }

    256
}

#[target_feature(enable = "avx2,bmi1,bmi2")]
pub unsafe fn compare256_avx2(src0: *const u8, src1: *const u8) -> u32 {
    compare256_avx2_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "avx2,bmi1,bmi2")] longest_match_avx2, compare256_avx2_static, false, false);
match_tpl!(#[target_feature(enable = "avx2,bmi1,bmi2")] longest_match_slow_knuth_avx2, compare256_avx2_static, true, false);
match_tpl!(#[target_feature(enable = "avx2,bmi1,bmi2")] longest_match_slow_roll_avx2, compare256_avx2_static, true, true);
