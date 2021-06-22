/* compare258_avx.rs -- AVX2 version of compare258
 * Copyright Mika T. Lindqvist  <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::ctz;
use crate::match_tpl::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};

/* UNALIGNED_OK, AVX2 intrinsic comparison */
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn compare256_unaligned_avx2_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> u32 {
    let mut len: u32 = 0;

    loop {
        let (mut ymm_src0, mut ymm_src1, mut ymm_cmp): (__m256i, __m256i, __m256i);
        ymm_src0 = _mm256_loadu_si256(src0 as *const __m256i);
        ymm_src1 = _mm256_loadu_si256(src1 as *const __m256i);
        ymm_cmp = _mm256_cmpeq_epi8(ymm_src0, ymm_src1); /* non-identical bytes = 00, identical bytes = FF */
        let mut mask: c_uint = _mm256_movemask_epi8(ymm_cmp) as c_uint;
        if mask != 0xFFFFFFFF {
            let match_byte: u32 = ctz(!mask) as u32; /* Invert bits so identical = 0 */
            return len + match_byte;
        }

        src0 = src0.add(32);
        src1 = src1.add(32);
        len += 32;

        ymm_src0 = _mm256_loadu_si256(src0 as *const __m256i);
        ymm_src1 = _mm256_loadu_si256(src1 as *const __m256i);
        ymm_cmp = _mm256_cmpeq_epi8(ymm_src0, ymm_src1);
        mask = _mm256_movemask_epi8(ymm_cmp) as c_uint;
        if mask != 0xFFFFFFFF {
            let match_byte: u32 = ctz(!mask) as u32;
            return len + match_byte;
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

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn compare258_unaligned_avx2_static(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
        return (*src0 == *src1) as u32;
    }

    compare256_unaligned_avx2_static(src0.add(2), src1.add(2)) + 2
}

#[target_feature(enable = "avx2")]
pub unsafe fn compare258_unaligned_avx2(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    compare258_unaligned_avx2_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "avx2")] longest_match_unaligned_avx2, compare256_unaligned_avx2_static, compare258_unaligned_avx2_static, false);
match_tpl!(#[target_feature(enable = "avx2")] longest_match_slow_unaligned_avx2, compare256_unaligned_avx2_static, compare258_unaligned_avx2_static, true);
