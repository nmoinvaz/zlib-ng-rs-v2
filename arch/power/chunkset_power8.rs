/* chunkset_power8.rs -- VSX inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::chunkset_tpl;
use crate::zbuild::MIN;
use core::ffi::{c_uchar, c_uint};
use core::mem::transmute;
use core::ptr::copy_nonoverlapping;

/* The intrinsics of core::arch::powerpc64 are not stable yet, so this leaves the vectors to the compiler. */
type chunk_t = [u8; 16];

const CHUNK_SIZE: usize = 16;

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = [*from; 16];
}

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([(from as *const u16).read_unaligned(); 8]);
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([(from as *const u32).read_unaligned(); 4]);
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([(from as *const u64).read_unaligned(); 2]);
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = *(s as *const chunk_t);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    *(out as *mut chunk_t) = *chunk;
}

chunkset_tpl!(chunksize_power8, chunkcopy_power8, chunkcopy_safe_power8, chunkunroll_power8, chunkmemset_power8, chunkmemset_safe_power8,
              [1 => chunkmemset_1, 2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
