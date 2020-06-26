/* memchunk_neon.rs -- NEON inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::memchunk_tpl::memchunk_tpl;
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
    pub type uint8x8x3_t = [[u8; 3]; 8];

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
    pub unsafe fn vld3_dup_u8(ptr: *const u8) -> uint8x8x3_t {
        [*(ptr as *const [u8; 3]); 8]
    }

    #[inline(always)]
    pub unsafe fn vst3_u8(ptr: *mut u8, val: uint8x8x3_t) {
        *(ptr as *mut uint8x8x3_t) = val;
    }
}

type memchunk_t = uint8x16_t;

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut memchunk_t) {
    *chunk = vld1q_dup_u8(from);
}

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut memchunk_t) {
    *chunk = vreinterpretq_u8_s16(vdupq_n_s16((from as *const i16).read_unaligned()));
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut memchunk_t) {
    *chunk = vreinterpretq_u8_s32(vdupq_n_s32((from as *const i32).read_unaligned()));
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut memchunk_t) {
    *chunk = vcombine_u8(vld1_u8(from), vld1_u8(from));
}

#[inline]
unsafe fn chunkmemset_3(mut out: *mut u8, from: *mut u8, mut dist: c_uint, mut len: c_uint) -> *mut u8 {
    let chunks: uint8x8x3_t;
    let sz: c_uint = size_of::<uint8x8x3_t>() as c_uint;
    if len < sz {
        out = chunkunroll_neon(out, &mut dist, &mut len);
        return chunkcopy_neon(out, out.wrapping_sub(dist as usize), len);
    }

    /* Load 3 bytes 'a,b,c' from FROM and duplicate across all lanes:
       chunks[0] = {a,a,a,a,a,a,a,a}
       chunks[1] = {b,b,b,b,b,b,b,b}
       chunks[2] = {c,c,c,c,c,c,c,c}. */
    chunks = vld3_dup_u8(from);

    let mut rem: c_uint = len % sz;
    len -= rem;
    while len != 0 {
        /* Store "a,b,c, ..., a,b,c". */
        vst3_u8(out, chunks);
        out = out.add(sz as usize);
        len -= sz;
    }

    if rem == 0 {
        return out;
    }

    /* Last, deal with the case when LEN is not a multiple of SZ. */
    out = chunkunroll_neon(out, &mut dist, &mut rem);
    chunkcopy_neon(out, out.wrapping_sub(dist as usize), rem)
}

#[cfg(target_arch = "aarch64")]
#[inline]
unsafe fn chunkmemset_6(mut out: *mut u8, from: *mut u8, mut dist: c_uint, mut len: c_uint) -> *mut u8 {
    let chunks: uint16x8x3_t;
    let sz: c_uint = size_of::<uint16x8x3_t>() as c_uint;
    if len < sz {
        out = chunkunroll_neon(out, &mut dist, &mut len);
        return chunkcopy_neon(out, out.wrapping_sub(dist as usize), len);
    }

    /* Load 6 bytes 'ab,cd,ef' from FROM and duplicate across all lanes:
       chunks[0] = {ab,ab,ab,ab,ab,ab,ab,ab}
       chunks[1] = {cd,cd,cd,cd,cd,cd,cd,cd}
       chunks[2] = {ef,ef,ef,ef,ef,ef,ef,ef}. */
    chunks = vld3q_dup_u16(from as *const u16);

    let mut rem: c_uint = len % sz;
    len -= rem;
    while len != 0 {
        /* Store "ab,cd,ef, ..., ab,cd,ef". */
        vst3q_u16(out as *mut u16, chunks);
        out = out.add(sz as usize);
        len -= sz;
    }

    if rem == 0 {
        return out;
    }

    /* Last, deal with the case when LEN is not a multiple of SZ. */
    out = chunkunroll_neon(out, &mut dist, &mut rem);
    chunkcopy_neon(out, out.wrapping_sub(dist as usize), rem)
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut memchunk_t) {
    *chunk = (s as *const memchunk_t).read_unaligned();
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut memchunk_t) {
    #[cfg(target_env = "msvc")]
    {
        /* Cast to memchunk_t pointer to avoid compiler error on MSVC ARM */
        let chunk: *mut memchunk_t = chunk;
        let target: *mut memchunk_t = chunk;
        copy_nonoverlapping(&raw const chunk as *const u8, target as *mut u8, size_of_val(&chunk));
    }
    #[cfg(not(target_env = "msvc"))]
    {
        (out as *mut memchunk_t).write_unaligned(*chunk);
    }
}

memchunk_tpl!(chunksize_neon, chunkcopy_neon, chunkcopy_safe_neon, chunkunroll_neon, chunkmemset_neon, chunkmemset_safe_neon,
              [1 => chunkmemset_1, 2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8],
              [3 => chunkmemset_3, #[cfg(target_arch = "aarch64")] 6 => chunkmemset_6]);
