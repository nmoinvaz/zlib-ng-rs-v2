/* chunkset_avx2.rs -- AVX2 inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunk_256bit_perm_idx_lut::*;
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

type chunk_t = __m256i;
type halfchunk_t = __m128i;

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi8(*from as i8);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi16(zng_memread_2(from) as i16);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi32(zng_memread_4(from) as i32);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi64x(zng_memread_8(from) as i64);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn chunkmemset_16(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_broadcastsi128_si256(_mm_loadu_si128(from as *const __m128i));
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm256_loadu_si256(s as *const __m256i);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm256_storeu_si256(out as *mut __m256i, *chunk);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let permute_table_idx: *const u8 = (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize);
    let mut ret_vec: __m256i;
    /* While technically we only need to read 4 or 8 bytes into this vector register for a lot of cases, GCC is
     * compiling this to a shared load for all branches, preferring the simpler code.  Given that the buf value isn't in
     * GPRs to begin with the 256 bit load is _probably_ just as inexpensive */
    *chunk_rem = lut_rem.remval as usize;

    if dist < 16 {
        /* This simpler case still requires us to shuffle in 128 bit lanes, so we must apply a static offset after
         * broadcasting the first vector register to both halves. This is _marginally_ faster than doing two separate
         * shuffles and combining the halves later */
        let perm_vec: __m256i = _mm256_load_si256(permute_table_idx as *const __m256i);
        let ret_vec0: __m128i = _mm_loadu_si128(buf as *const __m128i);
        ret_vec = _mm256_inserti128_si256(_mm256_castsi128_si256(ret_vec0), ret_vec0, 1);
        ret_vec = _mm256_shuffle_epi8(ret_vec, perm_vec);
    } else {
        let ret_vec0: __m128i = _mm_loadu_si128(buf as *const __m128i);
        let ret_vec1: __m128i = _mm_loadu_si128(buf.add(16) as *const __m128i);
        /* Take advantage of the fact that only the latter half of the 256 bit vector will actually differ */
        let perm_vec1: __m128i = _mm_load_si128(permute_table_idx as *const __m128i);
        let xlane_permutes: __m128i = _mm_cmpgt_epi8(_mm_set1_epi8(16), perm_vec1);
        let xlane_res: __m128i = _mm_shuffle_epi8(ret_vec0, perm_vec1);
        /* Since we can't wrap twice, we can simply keep the later half exactly how it is instead of having to _also_
         * shuffle those values */
        let latter_half: __m128i = _mm_blendv_epi8(ret_vec1, xlane_res, xlane_permutes);
        ret_vec = _mm256_inserti128_si256(_mm256_castsi128_si256(ret_vec0), latter_half, 1);
    }

    ret_vec
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn loadhalfchunk(s: *const u8, chunk: &mut halfchunk_t) {
    *chunk = _mm_loadu_si128(s as *const __m128i);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn storehalfchunk(out: *mut u8, chunk: &mut halfchunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
fn halfchunk2whole(chunk: &mut halfchunk_t) -> chunk_t {
    /* We zero extend mostly to appease some memory sanitizers. These bytes are ultimately
     * unlikely to be actually written or read from */
    _mm256_zextsi128_si256(*chunk)
}

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn GET_HALFCHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> halfchunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let perm_vec: __m128i;
    let mut ret_vec: __m128i;
    ret_vec = _mm_loadu_si128(buf as *const __m128i);
    *chunk_rem = half_rem_vals[dist - 3] as usize;

    perm_vec = _mm_load_si128((&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize) as *const __m128i);
    ret_vec = _mm_shuffle_epi8(ret_vec, perm_vec);

    ret_vec
}

chunkcopy_tpl!(#[target_feature(enable = "avx2,bmi1,bmi2")] chunkcopy_avx2);
chunkunroll_tpl!(#[target_feature(enable = "avx2,bmi1,bmi2")] chunkunroll_avx2);
halfchunkcopy_tpl!(#[target_feature(enable = "avx2,bmi1,bmi2")] HALFCHUNKCOPY);
doublechunkcopy_tpl!(#[target_feature(enable = "avx2,bmi1,bmi2")] DOUBLECHUNKCOPY);
chunkset_tpl!(false, #[target_feature(enable = "avx2,bmi1,bmi2")] chunksize_avx2, chunkcopy_avx2, chunkmemset_avx2, chunkmemset_safe_avx2,
              [1 => chunkmemset_1, 2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8, 16 => chunkmemset_16], HALFCHUNKCOPY);
inffast_tpl!($, false, false, true, #[target_feature(enable = "avx2,bmi1,bmi2")] inflate_fast_wide_avx2, chunksize_avx2, chunkcopy_avx2, chunkunroll_avx2, chunkmemset_avx2);
inffast_tpl!($, false, false, false, #[target_feature(enable = "avx2,bmi1,bmi2")] pub inflate_fast_avx2, chunksize_avx2, chunkcopy_avx2, chunkunroll_avx2, chunkmemset_avx2, inflate_fast_wide_avx2);
inffast_tpl!($, false, true, false, #[target_feature(enable = "avx2,bmi1,bmi2")] pub inflate_fast_safe_avx2, chunksize_avx2, chunkcopy_avx2, chunkunroll_avx2, chunkmemset_avx2);
