/* chunkset_sse41.rs -- SSE4 inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* This requires SSE2 support. While it's implicit with SSE4, we can minimize
 * code size by sharing the chunkcopy functions, which will certainly compile
 * to identical machine code */
use crate::chunk_permute_table::*;
use crate::chunkset_sse2::{chunkcopy_sse2, chunkunroll_sse2};
use crate::chunkset_tpl::chunkset_tpl;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint, c_void};
use core::ptr::copy_nonoverlapping;

type chunk_t = __m128i;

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

#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i16 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm_set1_epi16(tmp);
}

#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i32 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm_set1_epi32(tmp);
}

#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i64 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm_set1_epi64x(tmp);
}

#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm_loadu_si128(s as *const __m128i);
}

#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut u32, dist: u32) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[(dist - 3) as usize];
    let (perm_vec, mut ret_vec): (__m128i, __m128i);
    ret_vec = _mm_loadu_si128(buf as *const __m128i);
    *chunk_rem = lut_rem.remval as u32;

    perm_vec = _mm_load_si128((&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize) as *const __m128i);
    ret_vec = _mm_shuffle_epi8(ret_vec, perm_vec);

    ret_vec
}

chunkset_tpl!(#[target_feature(enable = "sse4.1")] chunksize_sse41, chunkcopy_sse2, chunkmemset_sse41, chunkmemset_safe_sse41,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, #[target_feature(enable = "sse4.1")] inflate_fast_sse41, chunkcopy_sse2, chunkunroll_sse2, chunkmemset_sse41, chunkmemset_safe_sse41);
