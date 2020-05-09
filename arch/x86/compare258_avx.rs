/* compare258_avx.rs -- AVX2 version of compare258
 * Copyright Mika T. Lindqvist  <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::ctz;
use crate::match_p::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uchar, c_uint};

/* UNALIGNED_OK, AVX2 intrinsic comparison */
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn compare256_unaligned_avx2_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> i32 {
    let mut len: i32 = 0;

    loop {
        let (mut ymm_src0, mut ymm_src1, mut ymm_cmp): (__m256i, __m256i, __m256i);
        ymm_src0 = _mm256_loadu_si256(src0 as *const __m256i);
        ymm_src1 = _mm256_loadu_si256(src1 as *const __m256i);
        ymm_cmp = _mm256_cmpeq_epi8(ymm_src0, ymm_src1); /* non-identical bytes = 00, identical bytes = FF */
        let mut mask: c_int = _mm256_movemask_epi8(ymm_cmp);
        if mask as c_uint != 0xFFFFFFFF {
            let match_byte: c_int = ctz(!mask as u32) as c_int; /* Invert bits so identical = 0 */
            return len + match_byte;
        }

        src0 = src0.add(32);
        src1 = src1.add(32);
        len += 32;

        ymm_src0 = _mm256_loadu_si256(src0 as *const __m256i);
        ymm_src1 = _mm256_loadu_si256(src1 as *const __m256i);
        ymm_cmp = _mm256_cmpeq_epi8(ymm_src0, ymm_src1);
        mask = _mm256_movemask_epi8(ymm_cmp);
        if mask as c_uint != 0xFFFFFFFF {
            let match_byte: c_int = ctz(!mask as u32) as c_int;
            return len + match_byte;
        }

        src0 = src0.add(32);
        src1 = src1.add(32);
        len += 32;
        if len >= 256 {
            break;
        }
    }

    len
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn compare258_unaligned_avx2_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> i32 {
    if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
        return (*src0 == *src1) as i32;
    }

    src0 = src0.add(2);
    src1 = src1.add(2);
    if *src0 != *src1 {
        return 2;
    }
    if *src0.add(1) != *src1.add(1) {
        return 3;
    }

    compare256_unaligned_avx2_static(src0, src1) + 2
}

#[target_feature(enable = "avx2")]
pub unsafe fn compare258_unaligned_avx2(src0: *const c_uchar, src1: *const c_uchar) -> i32 {
    compare258_unaligned_avx2_static(src0, src1)
}

match_p!(#[target_feature(enable = "avx2")] longest_match_unaligned_avx2, compare256_unaligned_avx2_static, compare258_unaligned_avx2_static);
