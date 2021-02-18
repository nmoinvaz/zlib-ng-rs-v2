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
unsafe fn slide_hash_sse2_chain(mut table: *mut Pos, mut entries: u32, wsize: __m128i) {
    table = table.add(entries as usize);
    table = table.wrapping_sub(8);

    loop {
        let (value, result): (__m128i, __m128i);

        value = _mm_loadu_si128(table as *const __m128i);
        result = _mm_subs_epu16(value, wsize);
        _mm_storeu_si128(table as *mut __m128i, result);

        table = table.wrapping_sub(8);
        entries -= 8;
        if entries == 0 {
            break;
        }
    }
}

#[target_feature(enable = "sse2")]
pub unsafe fn slide_hash_sse2(s: *mut deflate_state) {
    let wsize: u16 = (*s).w_size as u16;
    let xmm_wsize: __m128i = _mm_set1_epi16(wsize as i16);

    slide_hash_sse2_chain((*s).head, HASH_SIZE, xmm_wsize);
    slide_hash_sse2_chain((*s).prev, wsize as u32, xmm_wsize);
}
