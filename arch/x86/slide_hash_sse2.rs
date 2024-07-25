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
unsafe fn slide_hash_chain(table0: *mut Pos, table1: *mut Pos, entries0: u32, entries1: u32, wsize: __m128i) {
    let mut entries: u32;
    let mut table: *mut Pos;
    let (mut value0, mut value1, mut result0, mut result1): (__m128i, __m128i, __m128i, __m128i);

    let mut on_chain: i32 = 0;

    loop {
        table = if on_chain != 0 { table1 } else { table0 };
        entries = if on_chain != 0 { entries1 } else { entries0 };

        table = table.add(entries as usize);
        table = table.wrapping_sub(16);

        /* ZALLOC allocates this pointer unless the user chose a custom allocator.
         * Our alloc function is aligned to 64 byte boundaries */
        loop {
            value0 = _mm_load_si128(table as *const __m128i);
            value1 = _mm_load_si128(table.add(8) as *const __m128i);
            result0 = _mm_subs_epu16(value0, wsize);
            result1 = _mm_subs_epu16(value1, wsize);
            _mm_store_si128(table as *mut __m128i, result0);
            _mm_store_si128(table.add(8) as *mut __m128i, result1);

            table = table.wrapping_sub(16);
            entries -= 16;
            if entries == 0 {
                break;
            }
        }

        on_chain += 1;
        if on_chain > 1 {
            return;
        }
    }
}

#[target_feature(enable = "sse2")]
pub unsafe fn slide_hash_sse2(s: *mut deflate_state) {
    Assert!((*s).w_size <= u16::MAX as u32, c"w_size should fit in uint16_t");
    let wsize: u16 = (*s).w_size as u16;
    let xmm_wsize: __m128i = _mm_set1_epi16(wsize as i16);

    debug_assert!((*s).head as usize & 15 == 0);
    debug_assert!((*s).prev as usize & 15 == 0);

    slide_hash_chain((*s).head, (*s).prev, HASH_SIZE, wsize as u32, xmm_wsize);
}
