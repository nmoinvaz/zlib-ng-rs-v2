/* compare256_sse2.rs -- SSE2 version of compare256
 * Copyright Adam Stylinski <kungfujesus06@gmail.com>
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
use core::ffi::{c_int, c_uchar, c_uint};

#[inline]
#[target_feature(enable = "sse2")]
unsafe fn compare256_sse2_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let (mut xmm_src0, mut xmm_src1, mut xmm_cmp): (__m128i, __m128i, __m128i);

    /* Do the first load unaligned, than all subsequent ones we have at least
     * one aligned load. Sadly aligning both loads is probably unrealistic */
    xmm_src0 = _mm_loadu_si128(src0 as *const __m128i);
    xmm_src1 = _mm_loadu_si128(src1 as *const __m128i);
    xmm_cmp = _mm_cmpeq_epi8(xmm_src0, xmm_src1);

    let mut mask: c_uint = _mm_movemask_epi8(xmm_cmp) as c_uint;

    /* Compiler _may_ turn this branch into a ptest + movemask,
     * since a lot of those uops are shared and fused */
    if mask != 0xFFFF {
        return zng_ctz32(!mask);
    }

    let last0: *const u8 = src0.add(240);
    let last1: *const u8 = src1.add(240);

    let align_offset: c_int = (src0 as usize & 15) as c_int;
    let align_adv: c_int = 16 - align_offset;
    let mut len: u32 = align_adv as u32;

    src0 = src0.add(align_adv as usize);
    src1 = src1.add(align_adv as usize);

    for _ in 0..15 {
        xmm_src0 = _mm_load_si128(src0 as *const __m128i);
        xmm_src1 = _mm_loadu_si128(src1 as *const __m128i);
        xmm_cmp = _mm_cmpeq_epi8(xmm_src0, xmm_src1);

        mask = _mm_movemask_epi8(xmm_cmp) as c_uint;

        /* Compiler _may_ turn this branch into a ptest + movemask,
         * since a lot of those uops are shared and fused */
        if mask != 0xFFFF {
            return len + zng_ctz32(!mask);
        }

        len += 16;
        src0 = src0.add(16);
        src1 = src1.add(16);
    }

    if align_offset != 0 {
        xmm_src0 = _mm_loadu_si128(last0 as *const __m128i);
        xmm_src1 = _mm_loadu_si128(last1 as *const __m128i);
        xmm_cmp = _mm_cmpeq_epi8(xmm_src0, xmm_src1);

        mask = _mm_movemask_epi8(xmm_cmp) as c_uint;

        if mask != 0xFFFF {
            return 240 + zng_ctz32(!mask);
        }
    }

    256
}

#[target_feature(enable = "sse2")]
pub unsafe fn compare256_sse2(src0: *const u8, src1: *const u8) -> u32 {
    compare256_sse2_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "sse2")] longest_match_sse2, compare256_sse2_static, false, false);
match_tpl!(#[target_feature(enable = "sse2")] longest_match_slow_knuth_sse2, compare256_sse2_static, true, false);
match_tpl!(#[target_feature(enable = "sse2")] longest_match_slow_roll_sse2, compare256_sse2_static, true, true);
