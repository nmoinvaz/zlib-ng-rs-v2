/* chunkset_sse2.rs -- SSE2 inline functions to copy small data chunks.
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
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

type chunk_t = __m128i;

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi16(zng_memread_2(from) as i16);
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi32(zng_memread_4(from) as i32);
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi64x(zng_memread_8(from) as i64);
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm_loadu_si128(s as *const __m128i);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

chunkcopy_tpl!(#[target_feature(enable = "sse2")] chunkcopy_sse2);
chunkunroll_tpl!(#[target_feature(enable = "sse2")] chunkunroll_sse2);
get_chunk_mag_tpl!();
doublechunkcopy_tpl!(#[target_feature(enable = "sse2")] DOUBLECHUNKCOPY);
chunkset_tpl!(false, #[target_feature(enable = "sse2")] chunksize_sse2, chunkcopy_sse2, chunkmemset_sse2, chunkmemset_safe_sse2,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, false, true, #[target_feature(enable = "sse2")] inflate_fast_wide_sse2, chunksize_sse2, chunkcopy_sse2, chunkunroll_sse2, chunkmemset_sse2);
inffast_tpl!($, false, false, false, #[target_feature(enable = "sse2")] pub inflate_fast_sse2, chunksize_sse2, chunkcopy_sse2, chunkunroll_sse2, chunkmemset_sse2, inflate_fast_wide_sse2);
inffast_tpl!($, false, true, false, #[target_feature(enable = "sse2")] pub inflate_fast_safe_sse2, chunksize_sse2, chunkcopy_sse2, chunkunroll_sse2, chunkmemset_sse2);
