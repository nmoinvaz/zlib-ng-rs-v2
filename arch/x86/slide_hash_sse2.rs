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

#[inline]
#[target_feature(enable = "sse2")]
unsafe fn slide_hash_chain(mut table: *mut Pos, mut entries: u32, wsize: __m128i) {
    table = table.add(entries as usize);
    table = table.wrapping_sub(16);

    /* alloc_deflate() ensures this pointer is aligned on an 64 byte boundary */
    loop {
        let (value1, value2, result1, result2): (__m128i, __m128i, __m128i, __m128i);

        value1 = _mm_load_si128(table as *const __m128i);
        value2 = _mm_load_si128(table.add(8) as *const __m128i);
        result1 = _mm_subs_epu16(value1, wsize);
        result2 = _mm_subs_epu16(value2, wsize);
        _mm_store_si128(table as *mut __m128i, result1);
        _mm_store_si128(table.add(8) as *mut __m128i, result2);

        table = table.wrapping_sub(16);
        entries -= 16;
        if entries == 0 {
            break;
        }
    }
}

#[target_feature(enable = "sse2")]
pub unsafe fn slide_hash_sse2(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;
    let xmm_slide: __m128i = _mm_set1_epi16(slide as i16);

    slide_hash_chain((*s).head, HASH_SIZE, xmm_slide);
    slide_hash_chain((*s).prev, (*s).w_size, xmm_slide);
}

#[target_feature(enable = "sse2")]
pub unsafe fn slide_hash_head_sse2(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;
    let xmm_slide: __m128i = _mm_set1_epi16(slide as i16);

    slide_hash_chain((*s).head, HASH_SIZE, xmm_slide);
}
