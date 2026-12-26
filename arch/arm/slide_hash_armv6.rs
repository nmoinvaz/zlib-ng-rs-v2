/* slide_hash_armv6.rs -- Optimized hash table shifting for ARMv6 with support for SIMD instructions
 * Copyright (C) 2023 Cameron Cawley
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::acle_intrins::*;
use crate::deflate::*;

/* SIMD version of hash_chain rebase */
#[inline]
unsafe fn slide_hash_chain(mut table: *mut Pos, entries: u32, wsize: u16) {
    let v: uint16x2_t;
    let (mut p0, mut p1, mut p2, mut p3): (uint16x2_t, uint16x2_t, uint16x2_t, uint16x2_t);
    let mut n: usize;

    let size: usize = entries as usize * size_of::<Pos>();
    Assert!(size % (size_of::<uint16x2_t>() * 4) == 0, c"hash table size err");

    Assert!(size_of::<Pos>() == 2, c"Wrong Pos size");
    v = wsize as u32 | ((wsize as u32) << 16);

    n = size / (size_of::<uint16x2_t>() * 4);
    loop {
        p0 = *(table as *const uint16x2_t);
        p1 = *(table.add(2) as *const uint16x2_t);
        p2 = *(table.add(4) as *const uint16x2_t);
        p3 = *(table.add(6) as *const uint16x2_t);
        p0 = __uqsub16(p0, v);
        p1 = __uqsub16(p1, v);
        p2 = __uqsub16(p2, v);
        p3 = __uqsub16(p3, v);
        *(table as *mut uint16x2_t) = p0;
        *(table.add(2) as *mut uint16x2_t) = p1;
        *(table.add(4) as *mut uint16x2_t) = p2;
        *(table.add(6) as *mut uint16x2_t) = p3;
        table = table.add(8);
        n -= 1;
        if n == 0 {
            break;
        }
    }
}

pub unsafe fn slide_hash_armv6(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE as u32, slide);
    slide_hash_chain((*s).prev, (*s).w_size, slide);
}

pub unsafe fn slide_hash_head_armv6(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE as u32, slide);
}
