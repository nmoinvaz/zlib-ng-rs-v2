/* chunkset_lasx.rs -- LASX inline functions to copy small data chunks, based on Intel AVX2 implementation
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::chunk_256bit_perm_idx_lut::*;
use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_buffers::*;
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::lasxintrin_ext::*;
use crate::lsxintrin_ext::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};
use core::mem::transmute;
use core::ptr::copy_nonoverlapping;

type chunk_t = [u8; 32];
type halfchunk_t = [u8; 16];

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_2(from); 16]);
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_4(from); 8]);
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_8(from); 4]);
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn chunkmemset_16(from: *mut u8, chunk: &mut chunk_t) {
    asm!(
        "vld $vr0, {from}, 0",
        lasx_broadcast_128!(0),
        "xvst $xr0, {chunk}, 0",
        from = in(reg) from,
        chunk = in(reg) chunk,
        out("$xr0") _,
        options(nostack),
    );
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = *(s as *const chunk_t);
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    *(out as *mut chunk_t) = *chunk;
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let permute_table_idx: *const u8 = (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize);
    let mut ret_vec: chunk_t = [0; 32];
    /* While technically we only need to read 4 or 8 bytes into this vector register for a lot of cases, GCC is
     * compiling this to a shared load for all branches, preferring the simpler code.  Given that the buf value isn't in
     * GPRs to begin with the 256 bit load is _probably_ just as inexpensive */
    *chunk_rem = lut_rem.remval as usize;

    if dist < 16 {
        /* This simpler case still requires us to shuffle in 128 bit lanes, so we must apply a static offset after
         * broadcasting the first vector register to both halves. This is _marginally_ faster than doing two separate
         * shuffles and combining the halves later */
        asm!(
            "xvld $xr3, {perm}, 0",
            "vld $vr0, {buf}, 0",
            __lasx_concat_128!(0, 0),
            lasx_shuffle_b!(0, 0, 3, 1, 2),
            "xvst $xr0, {ret}, 0",
            buf = in(reg) buf,
            perm = in(reg) permute_table_idx,
            ret = in(reg) &raw mut ret_vec,
            out("$xr0") _, out("$xr1") _, out("$xr2") _, out("$xr3") _,
            options(nostack),
        );
    } else {
        asm!(
            "vld $vr0, {buf}, 0",
            "vld $vr1, {buf}, 16",
            /* Take advantage of the fact that only the latter half of the 256 bit vector will actually differ */
            "vld $vr2, {perm}, 0",
            "vrepli.b $vr3, 16",
            "vslt.b $vr3, $vr2, $vr3", /* xlane_permutes */
            lsx_shuffle_b!(4, 0, 2, 5, 6), /* xlane_res */
            /* Since we can't wrap twice, we can simply keep the later half exactly how it is instead of having to _also_
             * shuffle those values */
            "vbitsel.v $vr1, $vr1, $vr4, $vr3",
            __lasx_concat_128!(0, 1),
            "xvst $xr0, {ret}, 0",
            buf = in(reg) buf,
            perm = in(reg) permute_table_idx,
            ret = in(reg) &raw mut ret_vec,
            out("$xr0") _, out("$xr1") _, out("$xr2") _, out("$xr3") _, out("$xr4") _, out("$xr5") _, out("$xr6") _,
            options(nostack),
        );
    }

    ret_vec
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn loadhalfchunk(s: *const u8, chunk: &mut halfchunk_t) {
    *chunk = *(s as *const halfchunk_t);
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn storehalfchunk(out: *mut u8, chunk: &mut halfchunk_t) {
    *(out as *mut halfchunk_t) = *chunk;
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn halfchunk2whole(chunk: &mut halfchunk_t) -> chunk_t {
    let mut whole: chunk_t = [0; 32];
    /* We zero extend mostly to appease some memory sanitizers. These bytes are ultimately
     * unlikely to be actually written or read from */
    asm!(
        "vld $vr0, {chunk}, 0",
        lasx_zext_128!(1, 0),
        "xvst $xr1, {whole}, 0",
        chunk = in(reg) chunk,
        whole = in(reg) &raw mut whole,
        out("$xr0") _, out("$xr1") _,
        options(nostack),
    );
    whole
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn GET_HALFCHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> halfchunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let mut ret_vec: halfchunk_t = [0; 16];
    *chunk_rem = half_rem_vals[dist - 3] as usize;

    asm!(
        "vld $vr0, {buf}, 0",
        "vld $vr1, {perm}, 0",
        lsx_shuffle_b!(0, 0, 1, 2, 3),
        "vst $vr0, {ret}, 0",
        buf = in(reg) buf,
        perm = in(reg) (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize),
        ret = in(reg) &raw mut ret_vec,
        out("$xr0") _, out("$xr1") _, out("$xr2") _, out("$xr3") _,
        options(nostack),
    );

    ret_vec
}

chunkcopy_tpl!(#[target_feature(enable = "lasx")] chunkcopy_lasx);
chunkunroll_tpl!(#[target_feature(enable = "lasx")] chunkunroll_lasx);
halfchunkcopy_tpl!(#[target_feature(enable = "lasx")] HALFCHUNKCOPY);
doublechunkcopy_tpl!(#[target_feature(enable = "lasx")] DOUBLECHUNKCOPY);
chunkset_tpl!(false, #[target_feature(enable = "lasx")] chunksize_lasx, chunkcopy_lasx, chunkmemset_lasx, chunkmemset_safe_lasx,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8, 16 => chunkmemset_16], HALFCHUNKCOPY);
inffast_tpl!($, false, false, true, #[target_feature(enable = "lasx")] inflate_fast_wide_lasx, chunksize_lasx, chunkcopy_lasx, chunkunroll_lasx, chunkmemset_lasx);
inffast_tpl!($, false, false, false, #[target_feature(enable = "lasx")] pub inflate_fast_lasx, chunksize_lasx, chunkcopy_lasx, chunkunroll_lasx, chunkmemset_lasx, inflate_fast_wide_lasx);
inffast_tpl!($, false, true, false, #[target_feature(enable = "lasx")] pub inflate_fast_safe_lasx, chunksize_lasx, chunkcopy_lasx, chunkunroll_lasx, chunkmemset_lasx);
