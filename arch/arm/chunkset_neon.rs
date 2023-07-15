/* chunkset_neon.rs -- NEON inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunk_permute_table::*;
use crate::chunkset_tpl::*;
#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
use crate::neon_intrins::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_p::*;
use crate::inftrees::*;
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

const CHUNK_SIZE: usize = 16;

static perm_idx_lut: [lut_rem_pair; 13] = [
    pair(0, 1),       /* 3 */
    pair(0, 0),       /* don't care */
    pair(1 * 32, 1),  /* 5 */
    pair(2 * 32, 4),  /* 6 */
    pair(3 * 32, 2),  /* 7 */
    pair(0 * 32, 0),  /* don't care */
    pair(4 * 32, 7),  /* 9 */
    pair(5 * 32, 6),  /* 10 */
    pair(6 * 32, 5),  /* 11 */
    pair(7 * 32, 4),  /* 12 */
    pair(8 * 32, 3),  /* 13 */
    pair(9 * 32, 2),  /* 14 */
    pair(10 * 32, 1), /* 15 */
];

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: u16 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = vreinterpretq_u8_u16(vdupq_n_u16(tmp));
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: u32 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = vreinterpretq_u8_u32(vdupq_n_u32(tmp));
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: u64 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = vreinterpretq_u8_u64(vdupq_n_u64(tmp));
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
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut u32, dist: u32) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[(dist - 3) as usize];
    let perm: *const u8 = (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize);
    *chunk_rem = lut_rem.remval as u32;

    /* This version of table is only available on aarch64 */
    #[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
    {
        let ret_vec: uint8x16_t = vld1q_u8(buf);

        let perm_vec: uint8x16_t = vld1q_u8(perm);
        vqtbl1q_u8(ret_vec, perm_vec)
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "arm64ec")))]
    {
        let (ret0, ret1, a, b, perm_vec0, perm_vec1): (uint8x8_t, uint8x8_t, uint8x8_t, uint8x8_t, uint8x8_t, uint8x8_t);
        perm_vec0 = vld1_u8(perm);
        perm_vec1 = vld1_u8(perm.add(8));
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
chunkset_tpl!(chunksize_neon, chunkcopy_neon, chunkmemset_neon, chunkmemset_safe_neon,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, inflate_fast_neon, chunkcopy_neon, chunkunroll_neon, chunkmemset_neon, chunkmemset_safe_neon);
