/* chunkset_lsx.rs -- LSX inline functions to copy small data chunks, based on Intel SSSE3 implementation
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunk_128bit_perm_idx_lut::*;
use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_buffers::*;
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::lsxintrin_ext::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};
use core::mem::transmute;
use core::ptr::copy_nonoverlapping;

type chunk_t = [u8; 16];

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_2(from); 8]);
}

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_4(from); 4]);
}

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_8(from); 2]);
}

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = *(s as *const chunk_t);
}

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    *(out as *mut chunk_t) = *chunk;
}

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let mut ret_vec: chunk_t = [0; 16];
    *chunk_rem = lut_rem.remval as usize;

    asm!(
        "vld $vr0, {buf}, 0",
        "vld $vr1, {perm}, 0",
        lsx_shuffle_b!(0, 0, 1, 2, 3),
        "vst $vr0, {ret}, 0",
        buf = in(reg) buf,
        perm = in(reg) (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize),
        ret = in(reg) &raw mut ret_vec,
        out("$vr0") _, out("$vr1") _, out("$vr2") _, out("$vr3") _,
        options(nostack),
    );

    ret_vec
}

chunkcopy_tpl!(#[target_feature(enable = "lsx")] chunkcopy_lsx);
chunkunroll_tpl!(#[target_feature(enable = "lsx")] chunkunroll_lsx);
doublechunkcopy_tpl!(#[target_feature(enable = "lsx")] DOUBLECHUNKCOPY);
chunkset_tpl!(false, #[target_feature(enable = "lsx")] chunksize_lsx, chunkcopy_lsx, chunkmemset_lsx, chunkmemset_safe_lsx,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, false, true, #[target_feature(enable = "lsx")] inflate_fast_wide_lsx, chunksize_lsx, chunkcopy_lsx, chunkunroll_lsx, chunkmemset_lsx);
inffast_tpl!($, false, false, false, #[target_feature(enable = "lsx")] pub inflate_fast_lsx, chunksize_lsx, chunkcopy_lsx, chunkunroll_lsx, chunkmemset_lsx, inflate_fast_wide_lsx);
inffast_tpl!($, false, true, false, #[target_feature(enable = "lsx")] pub inflate_fast_safe_lsx, chunksize_lsx, chunkcopy_lsx, chunkunroll_lsx, chunkmemset_lsx);
