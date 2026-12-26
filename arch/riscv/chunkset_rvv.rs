/* chunkset_rvv.rs - RVV version of chunkset
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_buffers::*;
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};
use core::ptr::{copy, copy_nonoverlapping};

/*
 * RISC-V glibc would enable RVV optimized memcpy at runtime by IFUNC,
 * so we prefer using large size chunk and copy memory as much as possible.
 */
macro_rules! CHUNK_MEMSET_RVV_IMPL {
    ($v:expr, $chunk:ident, $elen:literal, $t:ty) => {
        let mut vl: usize;
        let mut len: usize = size_of_val($chunk) / size_of::<$t>();
        let val: $t = $v;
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
    CHUNK_MEMSET_RVV_IMPL!(zng_memread_2(from), chunk, 16, u16);
}

#[inline]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    CHUNK_MEMSET_RVV_IMPL!(zng_memread_4(from), chunk, 32, u32);
}

#[inline]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    CHUNK_MEMSET_RVV_IMPL!(zng_memread_8(from), chunk, 64, u64);
}

#[inline]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(s, chunk.data.as_mut_ptr() as *mut u8, size_of_val(chunk));
}

#[inline]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(chunk.data.as_ptr() as *const u8, out, size_of_val(chunk));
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
unsafe fn chunkcopy_rvv(mut out: *mut u8, mut from: *const u8, mut len: usize) -> *mut u8 {
    Assert!(len > 0, c"chunkcopy should never have a length 0");
    let dist: usize = (out as usize).wrapping_sub(from as usize);
    if (out as *const u8) < from || dist >= len {
        copy_nonoverlapping(from, out, len);
        out = out.add(len);
        from = from.add(len);
        return out;
    }

    let align: usize = (len - 1) % size_of::<chunk_t>() + 1;
    copy(from, out, size_of::<chunk_t>());
    out = out.add(align);
    from = from.add(align);
    len -= align;

    let vl: usize = (dist / size_of::<chunk_t>()) * size_of::<chunk_t>();
    while len > dist {
        copy_nonoverlapping(from, out, vl);
        out = out.add(vl);
        from = from.add(vl);
        len -= vl;
    }

    if len > 0 {
        copy_nonoverlapping(from, out, len);
        out = out.add(len);
    }
    out
}

chunkunroll_tpl!(chunkunroll_rvv);
get_chunk_mag_tpl!();
doublechunkcopy_tpl!(DOUBLECHUNKCOPY);
chunkset_tpl!(false, chunksize_rvv, chunkcopy_rvv, chunkmemset_rvv, chunkmemset_safe_rvv,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, false, true, inflate_fast_wide_rvv, chunksize_rvv, chunkcopy_rvv, chunkunroll_rvv, chunkmemset_rvv);
inffast_tpl!($, false, false, false, pub inflate_fast_rvv, chunksize_rvv, chunkcopy_rvv, chunkunroll_rvv, chunkmemset_rvv, inflate_fast_wide_rvv);
inffast_tpl!($, false, true, false, pub inflate_fast_safe_rvv, chunksize_rvv, chunkcopy_rvv, chunkunroll_rvv, chunkmemset_rvv);
