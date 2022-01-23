/* compare256_sse2.rs -- SSE2 version of compare256
 * Copyright Adam Stylinski <kungfujesus06@gmail.com>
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
use core::ffi::{c_int, c_uchar, c_uint};

#[inline]
#[target_feature(enable = "sse2")]
unsafe fn compare256_unaligned_sse2_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;
    let align_offset: c_int = (src0 as usize & 15) as c_int;
    let end0: *const u8 = src0.add(256);
    let end1: *const u8 = src1.add(256);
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
        let match_byte: u32 = ctz(!mask) as u32;
        return len + match_byte;
    }

    let align_adv: c_int = 16 - align_offset;
    len += align_adv as u32;
    src0 = src0.add(align_adv as usize);
    src1 = src1.add(align_adv as usize);

    /* Do a flooring division (should just be a shift right) */
    let num_iter: c_int = ((256 - len) / 16) as c_int;

    for _ in 0..num_iter {
        xmm_src0 = _mm_load_si128(src0 as *const __m128i);
        xmm_src1 = _mm_loadu_si128(src1 as *const __m128i);
        xmm_cmp = _mm_cmpeq_epi8(xmm_src0, xmm_src1);

        mask = _mm_movemask_epi8(xmm_cmp) as c_uint;

        /* Compiler _may_ turn this branch into a ptest + movemask,
         * since a lot of those uops are shared and fused */
        if mask != 0xFFFF {
            let match_byte: u32 = ctz(!mask) as u32;
            return len + match_byte;
        }

        len += 16;
        src0 = src0.add(16);
        src1 = src1.add(16);
    }

    if align_offset != 0 {
        src0 = end0.sub(16);
        src1 = end1.sub(16);
        len = 256 - 16;

        xmm_src0 = _mm_loadu_si128(src0 as *const __m128i);
        xmm_src1 = _mm_loadu_si128(src1 as *const __m128i);
        xmm_cmp = _mm_cmpeq_epi8(xmm_src0, xmm_src1);

        mask = _mm_movemask_epi8(xmm_cmp) as c_uint;

        if mask != 0xFFFF {
            let match_byte: u32 = ctz(!mask) as u32;
            return len + match_byte;
        }
    }

    256
}

#[target_feature(enable = "sse2")]
pub unsafe fn compare256_unaligned_sse2(src0: *const u8, src1: *const u8) -> u32 {
    compare256_unaligned_sse2_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "sse2")] longest_match_unaligned_sse2, compare256_unaligned_sse2_static, false);
match_tpl!(#[target_feature(enable = "sse2")] longest_match_slow_unaligned_sse2, compare256_unaligned_sse2_static, true);
