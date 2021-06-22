/* compare258_sse.rs -- SSE4.2 version of compare258
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Authors:
 *  Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *  Jim Guilford    <james.guilford@intel.com>
 *  Vinodh Gopal    <vinodh.gopal@intel.com>
 *     Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *  Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * Portions are Copyright (C) 2016 12Sided Technology, LLC.
 * Author:
 *  Phil Vachon     <pvachon@12sidedtech.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::match_tpl::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uchar, c_uint};

/* UNALIGNED_OK, SSE4.2 intrinsic comparison */
#[inline]
#[target_feature(enable = "sse4.2")]
unsafe fn compare256_unaligned_sse4_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> u32 {
    let mut len: u32 = 0;

    loop {
        const mode: c_int = _SIDD_UBYTE_OPS | _SIDD_CMP_EQUAL_EACH | _SIDD_NEGATIVE_POLARITY;
        let (mut xmm_src0, mut xmm_src1): (__m128i, __m128i);
        let mut ret: u32;

        xmm_src0 = _mm_loadu_si128(src0 as *const __m128i);
        xmm_src1 = _mm_loadu_si128(src1 as *const __m128i);
        ret = _mm_cmpestri::<mode>(xmm_src0, 16, xmm_src1, 16) as u32;
        if _mm_cmpestrc::<mode>(xmm_src0, 16, xmm_src1, 16) != 0 {
            return len + ret;
        }
        src0 = src0.add(16);
        src1 = src1.add(16);
        len += 16;

        xmm_src0 = _mm_loadu_si128(src0 as *const __m128i);
        xmm_src1 = _mm_loadu_si128(src1 as *const __m128i);
        ret = _mm_cmpestri::<mode>(xmm_src0, 16, xmm_src1, 16) as u32;
        if _mm_cmpestrc::<mode>(xmm_src0, 16, xmm_src1, 16) != 0 {
            return len + ret;
        }
        src0 = src0.add(16);
        src1 = src1.add(16);
        len += 16;
        if len >= 256 {
            break;
        }
    }

    256
}

#[inline]
#[target_feature(enable = "sse4.2")]
unsafe fn compare258_unaligned_sse4_static(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
        return (*src0 == *src1) as u32;
    }

    compare256_unaligned_sse4_static(src0.add(2), src1.add(2)) + 2
}

#[target_feature(enable = "sse4.2")]
pub unsafe fn compare258_unaligned_sse4(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    compare258_unaligned_sse4_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "sse4.2")] longest_match_unaligned_sse4, compare256_unaligned_sse4_static, compare258_unaligned_sse4_static, false);
match_tpl!(#[target_feature(enable = "sse4.2")] longest_match_slow_unaligned_sse4, compare256_unaligned_sse4_static, compare258_unaligned_sse4_static, true);
