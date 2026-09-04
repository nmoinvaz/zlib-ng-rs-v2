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
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn slide_hash_chain(mut table: *mut Pos, mut entries: u32, wsize: __m256i) {
    table = table.add(entries as usize);
    table = table.wrapping_sub(32);

    loop {
        let (value1, value2, result1, result2): (__m256i, __m256i, __m256i, __m256i);

        value1 = _mm256_load_si256(table as *const __m256i);
        value2 = _mm256_load_si256(table.add(16) as *const __m256i);
        result1 = _mm256_subs_epu16(value1, wsize);
        result2 = _mm256_subs_epu16(value2, wsize);
        _mm256_store_si256(table as *mut __m256i, result1);
        _mm256_store_si256(table.add(16) as *mut __m256i, result2);

        table = table.wrapping_sub(32);
        entries -= 32;
        if entries == 0 {
            break;
        }
    }
}

#[target_feature(enable = "avx2,bmi1,bmi2")]
pub unsafe fn slide_hash_avx2(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;
    let ymm_slide: __m256i = _mm256_set1_epi16(slide as i16);

    slide_hash_chain((*s).head, HASH_SIZE, ymm_slide);
    slide_hash_chain((*s).prev, (*s).w_size, ymm_slide);
}

#[target_feature(enable = "avx2,bmi1,bmi2")]
pub unsafe fn slide_hash_head_avx2(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;
    let ymm_slide: __m256i = _mm256_set1_epi16(slide as i16);

    slide_hash_chain((*s).head, HASH_SIZE, ymm_slide);
}
