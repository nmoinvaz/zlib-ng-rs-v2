/* slide_neon.rs -- Optimized hash table shifting for ARM with support for NEON instructions
 * Copyright (C) 2017-2020 Mika T. Lindqvist
 *
 * Authors:
 * Mika T. Lindqvist <postmaster@raasu.org>
 * Jun He <jun.he@arm.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
#[cfg(target_arch = "aarch64")]
use core::arch::aarch64::*;
use core::ffi::c_uint;

/* SIMD version of hash_chain rebase */
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn slide_hash_chain(table: *mut Pos, entries: c_uint, window_size: u16) {
    let v: uint16x8_t;
    let mut p: *mut u16;
    let mut n: usize;

    let size: usize = entries as usize * size_of::<Pos>();
    Assert!(size % size_of::<uint16x8_t>() * 8 == 0, c"hash table size err");

    Assert!(size_of::<Pos>() == 2, c"Wrong Pos size");
    v = vdupq_n_u16(window_size);

    p = table;
    n = size / (size_of::<uint16x8_t>() * 8);
    loop {
        for k in 0..8 {
            vst1q_u16(p.add(k * 8), vqsubq_u16(vld1q_u16(p.add(k * 8)), v));
        }
        p = p.add(8 * 8);
        n -= 1;
        if n == 0 {
            break;
        }
    }
}

#[cfg(target_arch = "arm")]
#[inline(always)]
unsafe fn slide_hash_chain(table: *mut Pos, entries: c_uint, window_size: u16) {
    /* The intrinsics of core::arch::arm are not stable yet. */
    let mut p: *mut [u16; 64];
    let mut n: usize;

    let size: usize = entries as usize * size_of::<Pos>();
    Assert!(size % 16 * 8 == 0, c"hash table size err");

    Assert!(size_of::<Pos>() == 2, c"Wrong Pos size");

    p = table as *mut [u16; 64];
    n = size / (16 * 8);
    loop {
        for h in &mut *p {
            *h = h.saturating_sub(window_size);
        }
        p = p.add(1);
        n -= 1;
        if n == 0 {
            break;
        }
    }
}

pub unsafe fn slide_hash_neon(s: *mut deflate_state) {
    let wsize: c_uint = (*s).w_size;

    slide_hash_chain((*s).head, (*s).hash_size, wsize as u16);
    slide_hash_chain((*s).prev, wsize, wsize as u16);
}
