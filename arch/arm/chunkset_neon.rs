/* chunkset_neon.rs -- NEON inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::chunkset_tpl;
use crate::zbuild::MIN;
#[cfg(target_arch = "aarch64")]
use core::arch::aarch64::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;
#[cfg(target_arch = "arm")]
use neon::*;

/* The intrinsics of core::arch::arm are not stable yet, so these leave the vectors to the compiler. */
#[cfg(target_arch = "arm")]
mod neon {
    use core::mem::transmute;

    pub type uint8x8_t = [u8; 8];
    pub type uint8x16_t = [u8; 16];
    pub type int16x8_t = [i16; 8];
    pub type int32x4_t = [i32; 4];

    #[inline(always)]
    pub unsafe fn vld1q_dup_u8(ptr: *const u8) -> uint8x16_t {
        [*ptr; 16]
    }

    #[inline(always)]
    pub fn vdupq_n_s16(value: i16) -> int16x8_t {
        [value; 8]
    }

    #[inline(always)]
    pub fn vdupq_n_s32(value: i32) -> int32x4_t {
        [value; 4]
    }

    #[inline(always)]
    pub fn vreinterpretq_u8_s16(a: int16x8_t) -> uint8x16_t {
        unsafe { transmute(a) }
    }

    #[inline(always)]
    pub fn vreinterpretq_u8_s32(a: int32x4_t) -> uint8x16_t {
        unsafe { transmute(a) }
    }

    #[inline(always)]
    pub unsafe fn vld1_u8(ptr: *const u8) -> uint8x8_t {
        *(ptr as *const uint8x8_t)
    }

    #[inline(always)]
    pub fn vcombine_u8(low: uint8x8_t, high: uint8x8_t) -> uint8x16_t {
        unsafe { transmute([low, high]) }
    }

    #[inline(always)]
    pub unsafe fn vld1q_u8(ptr: *const u8) -> uint8x16_t {
        *(ptr as *const uint8x16_t)
    }

    #[inline(always)]
    pub unsafe fn vst1q_u8(ptr: *mut u8, val: uint8x16_t) {
        *(ptr as *mut uint8x16_t) = val;
    }
}

type chunk_t = uint8x16_t;

const CHUNK_SIZE: usize = 16;

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vld1q_dup_u8(from);
}

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vreinterpretq_u8_s16(vdupq_n_s16((from as *const i16).read_unaligned()));
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vreinterpretq_u8_s32(vdupq_n_s32((from as *const i32).read_unaligned()));
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = vcombine_u8(vld1_u8(from), vld1_u8(from));
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = vld1q_u8(s);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    vst1q_u8(out, *chunk);
}

chunkset_tpl!(chunksize_neon, chunkcopy_neon, chunkcopy_safe_neon, chunkunroll_neon, chunkmemset_neon, chunkmemset_safe_neon,
              [1 => chunkmemset_1, 2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
