/* chunkset_ssse3.rs -- SSSE3 inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunk_128bit_perm_idx_lut::*;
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

#[inline]
#[target_feature(enable = "ssse3")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi16(zng_memread_2(from) as i16);
}

#[inline]
#[target_feature(enable = "ssse3")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi32(zng_memread_4(from) as i32);
}

#[inline]
#[target_feature(enable = "ssse3")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm_set1_epi64x(zng_memread_8(from) as i64);
}

#[inline]
#[target_feature(enable = "ssse3")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm_loadu_si128(s as *const __m128i);
}

#[inline]
#[target_feature(enable = "ssse3")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

#[inline]
#[target_feature(enable = "ssse3")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let (perm_vec, mut ret_vec): (__m128i, __m128i);
    ret_vec = _mm_loadu_si128(buf as *const __m128i);
    *chunk_rem = lut_rem.remval as usize;

    perm_vec = _mm_load_si128((&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize) as *const __m128i);
    ret_vec = _mm_shuffle_epi8(ret_vec, perm_vec);

    ret_vec
}

chunkcopy_tpl!(#[target_feature(enable = "ssse3")] chunkcopy_ssse3);
chunkunroll_tpl!(#[target_feature(enable = "ssse3")] chunkunroll_ssse3);
doublechunkcopy_tpl!(#[target_feature(enable = "ssse3")] DOUBLECHUNKCOPY);
chunkset_tpl!(false, #[target_feature(enable = "ssse3")] chunksize_ssse3, chunkcopy_ssse3, chunkmemset_ssse3, chunkmemset_safe_ssse3,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, false, true, #[target_feature(enable = "ssse3")] inflate_fast_wide_ssse3, chunksize_ssse3, chunkcopy_ssse3, chunkunroll_ssse3, chunkmemset_ssse3);
inffast_tpl!($, false, false, false, #[target_feature(enable = "ssse3")] pub inflate_fast_ssse3, chunksize_ssse3, chunkcopy_ssse3, chunkunroll_ssse3, chunkmemset_ssse3, inflate_fast_wide_ssse3);
inffast_tpl!($, false, true, false, #[target_feature(enable = "ssse3")] pub inflate_fast_safe_ssse3, chunksize_ssse3, chunkcopy_ssse3, chunkunroll_ssse3, chunkmemset_ssse3);
