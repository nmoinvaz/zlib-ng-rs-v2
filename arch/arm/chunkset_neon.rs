/* chunkset_neon.rs -- NEON inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunk_128bit_perm_idx_lut::*;
use crate::chunkset_tpl::*;
use crate::neon_intrins::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_buffers::*;
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;
#[cfg(target_arch = "arm")]
use neon::*;

/* The intrinsics of core::arch::arm are not stable yet, so these leave the vectors to the compiler. */
#[cfg(target_arch = "arm")]
mod neon {
    use core::mem::transmute;

    pub type uint8x16_t = [u8; 16];
    pub type uint16x8_t = [u16; 8];
    pub type uint32x4_t = [u32; 4];
    pub type uint64x2_t = [u64; 2];

    #[inline(always)]
    pub fn vdupq_n_u8(value: u8) -> uint8x16_t {
        [value; 16]
    }

    #[inline(always)]
    pub fn vdupq_n_u16(value: u16) -> uint16x8_t {
        [value; 8]
    }

    #[inline(always)]
    pub fn vdupq_n_u32(value: u32) -> uint32x4_t {
        [value; 4]
    }

    #[inline(always)]
    pub fn vdupq_n_u64(value: u64) -> uint64x2_t {
        [value; 2]
    }

    #[inline(always)]
    pub fn vreinterpretq_u8_u16(a: uint16x8_t) -> uint8x16_t {
        unsafe { transmute(a) }
    }

    #[inline(always)]
    pub fn vreinterpretq_u8_u32(a: uint32x4_t) -> uint8x16_t {
        unsafe { transmute(a) }
    }

    #[inline(always)]
    pub fn vreinterpretq_u8_u64(a: uint64x2_t) -> uint8x16_t {
        unsafe { transmute(a) }
    }

    #[inline(always)]
    pub unsafe fn vld1q_u8(ptr: *const u8) -> uint8x16_t {
        *(ptr as *const uint8x16_t)
    }

    #[inline(always)]
    pub unsafe fn vst1q_u8(ptr: *mut u8, val: uint8x16_t) {
        *(ptr as *mut uint8x16_t) = val;
    }

    pub type uint8x8_t = [u8; 8];
    #[repr(C)]
    pub struct uint8x8x2_t(pub uint8x8_t, pub uint8x8_t);

    #[inline(always)]
    pub unsafe fn vld1_u8(ptr: *const u8) -> uint8x8_t {
        *(ptr as *const uint8x8_t)
    }

    #[inline(always)]
    pub fn vtbl1_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t {
        b.map(|i| if i < 8 { a[i as usize] } else { 0 })
    }

    #[inline(always)]
    pub fn vtbl2_u8(a: uint8x8x2_t, b: uint8x8_t) -> uint8x8_t {
        b.map(|i| if i < 8 { a.0[i as usize] } else if i < 16 { a.1[i as usize - 8] } else { 0 })
    }

    #[inline(always)]
    pub fn vcombine_u8(low: uint8x8_t, high: uint8x8_t) -> uint8x16_t {
        unsafe { transmute([low, high]) }
    }
}

type chunk_t = uint8x16_t;

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vdupq_n_u8(*from);
}

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vreinterpretq_u8_u16(vdupq_n_u16(zng_memread_2(from)));
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vreinterpretq_u8_u32(vdupq_n_u32(zng_memread_4(from)));
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vreinterpretq_u8_u64(vdupq_n_u64(zng_memread_8(from)));
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = vld1q_u8(s);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    vst1q_u8(out, *chunk);
}

#[inline(always)]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let perm: *const u8 = (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize);
    *chunk_rem = lut_rem.remval as usize;

    /* This version of table is only available on aarch64 */
    #[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
    {
        let ret_vec: uint8x16_t = vld1q_u8(buf);

        let perm_vec: uint8x16_t = vld1q_u8_ex!(perm, 128);
        vqtbl1q_u8(ret_vec, perm_vec)
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "arm64ec")))]
    {
        let (ret0, ret1, a, b, perm_vec0, perm_vec1): (uint8x8_t, uint8x8_t, uint8x8_t, uint8x8_t, uint8x8_t, uint8x8_t);
        perm_vec0 = vld1_u8_ex!(perm, 64);
        perm_vec1 = vld1_u8_ex!(perm.add(8), 64);
        a = vld1_u8(buf);
        b = vld1_u8(buf.add(8));
        ret0 = vtbl1_u8(a, perm_vec0);
        let ab = uint8x8x2_t(a, b);
        ret1 = vtbl2_u8(ab, perm_vec1);
        vcombine_u8(ret0, ret1)
    }
}

chunkcopy_tpl!(chunkcopy_neon);
chunkunroll_tpl!(chunkunroll_neon);
doublechunkcopy_tpl!(DOUBLECHUNKCOPY);
chunkset_tpl!(false, chunksize_neon, chunkcopy_neon, chunkmemset_neon, chunkmemset_safe_neon,
              [1 => chunkmemset_1, 2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, false, true, inflate_fast_wide_neon, chunksize_neon, chunkcopy_neon, chunkunroll_neon, chunkmemset_neon);
inffast_tpl!($, false, false, false, pub inflate_fast_neon, chunksize_neon, chunkcopy_neon, chunkunroll_neon, chunkmemset_neon, inflate_fast_wide_neon);
inffast_tpl!($, false, true, false, pub inflate_fast_safe_neon, chunksize_neon, chunkcopy_neon, chunkunroll_neon, chunkmemset_neon);
