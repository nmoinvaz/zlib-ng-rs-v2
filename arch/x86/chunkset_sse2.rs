/* chunkset_sse2.rs -- SSE2 inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::chunkset_tpl;
use crate::zbuild::MIN;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

type chunk_t = __m128i;

const CHUNK_SIZE: usize = 16;

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi8(*(from as *const i8));
}

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi16((from as *const i16).read_unaligned());
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi32((from as *const i32).read_unaligned());
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi64x((from as *const i64).read_unaligned());
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm_loadu_si128(s as *const __m128i);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

chunkset_tpl!(#[target_feature(enable = "sse2")] chunksize_sse2, chunkcopy_sse2, chunkcopy_safe_sse2, chunkunroll_sse2, chunkmemset_sse2, chunkmemset_safe_sse2,
              [1 => chunkmemset_1, 2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
