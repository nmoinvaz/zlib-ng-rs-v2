/* chunkset_avx2.rs -- AVX2 inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunk_permute_table::*;
use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

type chunk_t = __m256i;
type halfchunk_t = __m128i;

/* Populate don't cares so that this is a direct lookup (with some indirection into the permute table), because dist can
 * never be 0 - 2, we'll start with an offset, subtracting 3 from the input */
static perm_idx_lut: [lut_rem_pair; 29] = [
    pair(0, 2),                 /* 3 */
    pair(0, 0),                 /* don't care */
    pair(1 * 32, 2),            /* 5 */
    pair(2 * 32, 2),            /* 6 */
    pair(3 * 32, 4),            /* 7 */
    pair(0 * 32, 0),            /* don't care */
    pair(4 * 32, 5),            /* 9 */
    pair(5 * 32, 22),           /* 10 */
    pair(6 * 32, 21),           /* 11 */
    pair(7 * 32, 20),           /* 12 */
    pair(8 * 32, 6),            /* 13 */
    pair(9 * 32, 4),            /* 14 */
    pair(10 * 32, 2),           /* 15 */
    pair(0 * 32, 0),            /* don't care */
    pair(11 * 32, 15),          /* 17 */
    pair(11 * 32 + 16, 14),     /* 18 */
    pair(11 * 32 + 16 * 2, 13), /* 19 */
    pair(11 * 32 + 16 * 3, 12), /* 20 */
    pair(11 * 32 + 16 * 4, 11), /* 21 */
    pair(11 * 32 + 16 * 5, 10), /* 22 */
    pair(11 * 32 + 16 * 6, 9),  /* 23 */
    pair(11 * 32 + 16 * 7, 8),  /* 24 */
    pair(11 * 32 + 16 * 8, 7),  /* 25 */
    pair(11 * 32 + 16 * 9, 6),  /* 26 */
    pair(11 * 32 + 16 * 10, 5), /* 27 */
    pair(11 * 32 + 16 * 11, 4), /* 28 */
    pair(11 * 32 + 16 * 12, 3), /* 29 */
    pair(11 * 32 + 16 * 13, 2), /* 30 */
    pair(11 * 32 + 16 * 14, 1)  /* 31 */
];

static half_rem_vals: [u16; 13] = [
    1, 0, 1, 4, 2, 0, 7, 6, 5, 4, 3, 2, 1
];

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i16 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm256_set1_epi16(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i32 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm256_set1_epi32(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i64 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm256_set1_epi64x(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn chunkmemset_16(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_broadcastsi128_si256(_mm_loadu_si128(from as *const __m128i));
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

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut u32, dist: u32) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[(dist - 3) as usize];
    let permute_table_idx: *const u8 = (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize);
    let mut ret_vec: __m256i;
    /* While technically we only need to read 4 or 8 bytes into this vector register for a lot of cases, GCC is
     * compiling this to a shared load for all branches, preferring the simpler code.  Given that the buf value isn't in
     * GPRs to begin with the 256 bit load is _probably_ just as inexpensive */
    *chunk_rem = lut_rem.remval as u32;

    if dist < 16 {
        /* This simpler case still requires us to shuffle in 128 bit lanes, so we must apply a static offset after
         * broadcasting the first vector register to both halves. This is _marginally_ faster than doing two separate
         * shuffles and combining the halves later */
        let permute_xform: __m256i =
            _mm256_setr_epi8(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                             16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16);
        let mut perm_vec: __m256i = _mm256_load_si256(permute_table_idx as *const __m256i);
        let ret_vec0: __m128i = _mm_loadu_si128(buf as *const __m128i);
        perm_vec = _mm256_add_epi8(perm_vec, permute_xform);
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
#[target_feature(enable = "avx2")]
unsafe fn halfchunkmemset_2(from: *mut u8, chunk: &mut halfchunk_t) {
    let mut tmp: i16 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm_set1_epi16(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn halfchunkmemset_4(from: *mut u8, chunk: &mut halfchunk_t) {
    let mut tmp: i32 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm_set1_epi32(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn halfchunkmemset_8(from: *mut u8, chunk: &mut halfchunk_t) {
    let mut tmp: i64 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm_set1_epi64x(tmp);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn loadhalfchunk(s: *const u8, chunk: &mut halfchunk_t) {
    *chunk = _mm_loadu_si128(s as *const __m128i);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn storehalfchunk(out: *mut u8, chunk: &mut halfchunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn halfchunk2whole(chunk: halfchunk_t) -> chunk_t {
    /* We zero extend mostly to appease some memory sanitizers. These bytes are ultimately
     * unlikely to be actually written or read from */
    _mm256_zextsi128_si256(chunk)
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn GET_HALFCHUNK_MAG(buf: *mut u8, chunk_rem: &mut u32, dist: u32) -> halfchunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[(dist - 3) as usize];
    let perm_vec: __m128i;
    let mut ret_vec: __m128i;
    ret_vec = _mm_loadu_si128(buf as *const __m128i);
    *chunk_rem = half_rem_vals[(dist - 3) as usize] as u32;

    perm_vec = _mm_load_si128((&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize) as *const __m128i);
    ret_vec = _mm_shuffle_epi8(ret_vec, perm_vec);

    ret_vec
}

chunkcopy_tpl!(#[target_feature(enable = "avx2")] chunkcopy_avx2);
chunkunroll_tpl!(#[target_feature(enable = "avx2")] chunkunroll_avx2);
halfchunkcopy_tpl!(#[target_feature(enable = "avx2")] HALFCHUNKCOPY);
chunkset_tpl!(#[target_feature(enable = "avx2")] chunksize_avx2, chunkcopy_avx2, chunkmemset_avx2, chunkmemset_safe_avx2,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8, 16 => chunkmemset_16], HALFCHUNKCOPY);
inffast_tpl!($, #[target_feature(enable = "avx2")] inflate_fast_avx2, chunkcopy_avx2, chunkunroll_avx2, chunkmemset_avx2, chunkmemset_safe_avx2);
