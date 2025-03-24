/* chunkset_rvv.rs - RVV version of chunkset
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};
use core::ptr::{copy, copy_nonoverlapping};

/*
 * RISC-V glibc would enable RVV optimized memcpy at runtime by IFUNC,
 * so we prefer using large size chunk and copy memory as much as possible.
 */
const CHUNK_SIZE: usize = 32;

macro_rules! CHUNK_MEMSET_RVV_IMPL {
    ($from:ident, $chunk:ident, $elen:literal, $t:ty) => {
        let mut vl: usize;
        let mut len: usize = CHUNK_SIZE / size_of::<$t>();
        let val: $t = ($from as *const $t).read_unaligned();
        let mut chunk_p: *mut $t = $chunk as *mut chunk_t as *mut $t;
        loop {
            asm!(
                ".option push",
                ".option arch, +v",
                concat!("vsetvli {vl}, {len}, e", $elen, ", m4, ta, ma"),
                "vmv.v.x v8, {val}",
                concat!("vse", $elen, ".v v8, ({chunk_p})"),
                ".option pop",
                vl = out(reg) vl,
                len = in(reg) len,
                val = in(reg) val as usize,
                chunk_p = in(reg) chunk_p,
                out("v8") _, out("v9") _, out("v10") _, out("v11") _,
                options(nostack),
            );
            len -= vl;
            chunk_p = chunk_p.add(vl);
            if len == 0 {
                break;
            }
        }
    };
}

/* We don't have a 32-byte datatype for RISC-V arch. */
#[repr(C)]
struct chunk_s {
    data: [u64; 4],
}
type chunk_t = chunk_s;

#[inline]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    CHUNK_MEMSET_RVV_IMPL!(from, chunk, 16, u16);
}

#[inline]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    CHUNK_MEMSET_RVV_IMPL!(from, chunk, 32, u32);
}

#[inline]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    CHUNK_MEMSET_RVV_IMPL!(from, chunk, 64, u64);
}

#[inline]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(s, chunk.data.as_mut_ptr() as *mut u8, CHUNK_SIZE);
}

#[inline]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(chunk.data.as_ptr() as *const u8, out, CHUNK_SIZE);
}

/*
 * Assuming that the length is non-zero, and that `from` lags `out` by at least
 * sizeof chunk_t bytes, please see the comments in chunkset_tpl.rs.
 *
 * We load/store a single chunk once in the `CHUNKCOPY`.
 * However, RISC-V glibc would enable RVV optimized memcpy at runtime by IFUNC,
 * such that, we prefer copy large memory size once to make good use of the the RVV advance.
 *
 * To be aligned to the other platforms, we didn't modify `CHUNKCOPY` method a lot,
 * but we still copy as much memory as possible for some conditions.
 *
 * case 1: out - from >= len (no overlap)
 *         We can use memcpy to copy `len` size once
 *         because the memory layout would be the same.
 *
 * case 2: overlap
 *         We copy N chunks using memcpy at once, aiming to achieve our goal:
 *         to copy as much memory as possible.
 *
 *         After using a single memcpy to copy N chunks, we have to use series of
 *         loadchunk and storechunk to ensure the result is correct.
 */
#[inline]
unsafe fn chunkcopy_rvv(mut out: *mut u8, mut from: *const u8, mut len: c_uint) -> *mut u8 {
    Assert!(len > 0, c"chunkcopy should never have a length 0");
    let align: i32 = ((len as usize - 1) % size_of::<chunk_t>() + 1) as i32;
    copy(from, out, size_of::<chunk_t>());
    out = out.add(align as usize);
    from = from.add(align as usize);
    len -= align as c_uint;
    let mut dist: isize = (out as isize).wrapping_sub(from as isize);
    if dist < 0 || dist >= len as isize {
        copy_nonoverlapping(from, out, len as usize);
        out = out.add(len as usize);
        from = from.add(len as usize);
        return out;
    }
    if dist as usize >= size_of::<chunk_t>() {
        dist = (dist as usize / size_of::<chunk_t>() * size_of::<chunk_t>()) as isize;
        copy_nonoverlapping(from, out, dist as usize);
        out = out.add(dist as usize);
        from = from.add(dist as usize);
        len -= dist as c_uint;
    }
    while len > 0 {
        copy(from, out, size_of::<chunk_t>());
        out = out.add(size_of::<chunk_t>());
        from = from.add(size_of::<chunk_t>());
        len -= size_of::<chunk_t>() as c_uint;
    }
    out
}

chunkunroll_tpl!(chunkunroll_rvv);
get_chunk_mag_tpl!();
chunkset_tpl!(false, chunksize_rvv, chunkcopy_rvv, chunkmemset_rvv, chunkmemset_safe_rvv,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, inflate_fast_rvv, chunkcopy_rvv, chunkunroll_rvv, chunkmemset_rvv);
