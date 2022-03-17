/* chunkset_avx.rs -- AVX inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::chunkset_tpl;
use crate::zbuild::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

type chunk_t = __m256i;

const CHUNK_SIZE: usize = 32;

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi8(*(from as *const i8));
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i16 = 0;
    zmemcpy_2!(&raw mut tmp, from);
    *chunk = _mm256_set1_epi16(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i32 = 0;
    zmemcpy_4!(&raw mut tmp, from);
    *chunk = _mm256_set1_epi32(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i64 = 0;
    zmemcpy_8!(&raw mut tmp, from);
    *chunk = _mm256_set1_epi64x(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm256_loadu_si256(s as *const __m256i);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm256_storeu_si256(out as *mut __m256i, *chunk);
}

chunkset_tpl!(#[target_feature(enable = "avx2")] chunksize_avx, chunkcopy_avx, chunkunroll_avx, chunkmemset_avx, chunkmemset_safe_avx,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
