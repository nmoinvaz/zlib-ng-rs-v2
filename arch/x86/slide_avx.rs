/*
 * AVX2 optimized hash slide, based on Intel's slide_sse implementation
 *
 * Copyright (C) 2017 Intel Corporation
 * Authors:
 *   Arjan van de Ven   <arjan@linux.intel.com>
 *   Jim Kukunas        <james.t.kukunas@linux.intel.com>
 *   Mika T. Lindqvist  <postmaster@raasu.org>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::deflate::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::c_uint;

#[target_feature(enable = "avx2")]
pub unsafe fn slide_hash_avx2(s: *mut deflate_state) {
    let mut p: *mut Pos;
    let mut n: c_uint;
    let wsize: u16 = (*s).w_size as u16;
    let zmm_wsize: __m256i = _mm256_set1_epi16(wsize as i16);

    n = (*s).hash_size;
    p = (*s).head.add(n as usize).wrapping_sub(16);
    loop {
        let (value, result): (__m256i, __m256i);

        value = _mm256_loadu_si256(p as *const __m256i);
        result = _mm256_subs_epu16(value, zmm_wsize);
        _mm256_storeu_si256(p as *mut __m256i, result);
        p = p.wrapping_sub(16);
        n -= 16;
        if n == 0 {
            break;
        }
    }

    n = wsize as c_uint;
    p = (*s).prev.add(n as usize).wrapping_sub(16);
    loop {
        let (value, result): (__m256i, __m256i);

        value = _mm256_loadu_si256(p as *const __m256i);
        result = _mm256_subs_epu16(value, zmm_wsize);
        _mm256_storeu_si256(p as *mut __m256i, result);

        p = p.wrapping_sub(16);
        n -= 16;
        if n == 0 {
            break;
        }
    }
}
