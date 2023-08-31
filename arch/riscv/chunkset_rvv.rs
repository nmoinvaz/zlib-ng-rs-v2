/* chunkset_rvv.rs - General version of chunkset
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
use core::ffi::{c_uchar, c_uint};
use core::ptr::{copy, copy_nonoverlapping};

/*
 * It's not a optimized implemantation using RISC-V RVV, but a general optimized one.
 *
 * RISC-V glibc would enable RVV optimized memcpy at runtime by IFUNC,
 * so we prefer using large size chunk and copy memory as much as possible.
 */
const CHUNK_SIZE: usize = 32;

/* We don't have a 32-byte datatype for RISC-V arch. */
#[repr(C)]
struct chunk_s {
    data: [u8; CHUNK_SIZE],
}
type chunk_t = chunk_s;

#[inline]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(s, chunk.data.as_mut_ptr(), CHUNK_SIZE);
}

#[inline]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(chunk.data.as_ptr(), out, CHUNK_SIZE);
}

/*
 * Assuming that the length is non-zero, and that `from` lags `out` by at least
 * sizeof chunk_t bytes, please see the comments in chunkset_tpl.rs.
 *
 * We load/store a single chunk once in the `CHUNKCOPY`.
 * However, RISC-V glibc would enable RVV optimized memcpy at runtime by IFUNC,
 * such that, we prefer copy large memory size once to make good use of the the RVV advance.
 *
 * To be aligned to the other platforms, we did't modify `CHUNKCOPY` method a lot,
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
    if dist >= len as isize {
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
chunkset_tpl!(chunksize_rvv, chunkcopy_rvv, chunkmemset_rvv, chunkmemset_safe_rvv, []);
inffast_tpl!($, inflate_fast_rvv, chunkcopy_rvv, chunkunroll_rvv, chunkmemset_rvv, chunkmemset_safe_rvv);
