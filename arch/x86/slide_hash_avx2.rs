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

#[inline]
#[target_feature(enable = "avx2,bmi2")]
unsafe fn slide_hash_chain(mut table: *mut Pos, mut entries: u32, wsize: __m256i) {
    table = table.add(entries as usize);
    table = table.wrapping_sub(16);

    loop {
        let (value, result): (__m256i, __m256i);

        value = _mm256_loadu_si256(table as *const __m256i);
        result = _mm256_subs_epu16(value, wsize);
        _mm256_storeu_si256(table as *mut __m256i, result);

        table = table.wrapping_sub(16);
        entries -= 16;
        if entries == 0 {
            break;
        }
    }
}

#[target_feature(enable = "avx2,bmi2")]
pub unsafe fn slide_hash_avx2(s: *mut deflate_state) {
    Assert!((*s).w_size <= u16::MAX as u32, c"w_size should fit in uint16_t");
    let wsize: u16 = (*s).w_size as u16;
    let ymm_wsize: __m256i = _mm256_set1_epi16(wsize as i16);

    slide_hash_chain((*s).head, HASH_SIZE, ymm_wsize);
    slide_hash_chain((*s).prev, wsize as u32, ymm_wsize);
}
