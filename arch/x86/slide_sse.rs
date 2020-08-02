/*
 * SSE optimized hash slide
 *
 * Copyright (C) 2017 Intel Corporation
 * Authors:
 *   Arjan van de Ven   <arjan@linux.intel.com>
 *   Jim Kukunas        <james.t.kukunas@linux.intel.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::deflate::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::c_uint;

#[target_feature(enable = "sse2")]
pub unsafe fn slide_hash_sse2(s: *mut deflate_state) {
    let mut p: *mut Pos;
    let mut n: c_uint;
    let wsize: u16 = (*s).w_size as u16;
    let xmm_wsize: __m128i = _mm_set1_epi16(wsize as i16);

    n = (*s).hash_size;
    p = (*s).head.add(n as usize).wrapping_sub(8);
    loop {
        let (value, result): (__m128i, __m128i);

        value = _mm_loadu_si128(p as *const __m128i);
        result = _mm_subs_epu16(value, xmm_wsize);
        _mm_storeu_si128(p as *mut __m128i, result);
        p = p.wrapping_sub(8);
        n -= 8;
        if n == 0 {
            break;
        }
    }

    n = wsize as c_uint;
    p = (*s).prev.add(n as usize).wrapping_sub(8);
    loop {
        let (value, result): (__m128i, __m128i);

        value = _mm_loadu_si128(p as *const __m128i);
        result = _mm_subs_epu16(value, xmm_wsize);
        _mm_storeu_si128(p as *mut __m128i, result);

        p = p.wrapping_sub(8);
        n -= 8;
        if n == 0 {
            break;
        }
    }
}
