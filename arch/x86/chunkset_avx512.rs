/* chunkset_avx512.rs -- AVX512 inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::avx2_tables::*;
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
type mask_t = __mmask32;
type halfmask_t = __mmask16;

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn gen_half_mask(len: c_uint) -> halfmask_t {
    _bzhi_u32(0xffff, len) as halfmask_t
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn gen_mask(len: c_uint) -> mask_t {
    _bzhi_u32(0xffffffff, len) as mask_t
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i16 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm256_set1_epi16(tmp);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i32 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm256_set1_epi32(tmp);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: i64 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = _mm256_set1_epi64x(tmp);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn chunkmemset_16(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_broadcastsi128_si256(_mm_loadu_si128(from as *const __m128i));
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm256_loadu_si256(s as *const __m256i);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm256_storeu_si256(out as *mut __m256i, *chunk);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn storechunk_mask(out: *mut u8, mask: mask_t, chunk: &mut chunk_t) {
    _mm256_mask_storeu_epi8(out as *mut i8, mask, *chunk);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn CHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: c_uint) -> *mut u8 {
    Assert!(len > 0, c"chunkcopy should never have a length 0");

    let rem: c_uint = len % size_of::<chunk_t>() as c_uint;
    let rem_mask: mask_t = gen_mask(rem);

    /* Since this is only ever called if dist >= a chunk, we don't need a masked load */
    let mut chunk: chunk_t = core::mem::zeroed();
    loadchunk(from, &mut chunk);
    _mm256_mask_storeu_epi8(out as *mut i8, rem_mask, chunk);
    out = out.add(rem as usize);
    from = from.add(rem as usize);
    len -= rem;

    while len > 0 {
        loadchunk(from, &mut chunk);
        storechunk(out, &mut chunk);
        out = out.add(size_of::<chunk_t>());
        from = from.add(size_of::<chunk_t>());
        len -= size_of::<chunk_t>() as c_uint;
    }

    out
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut u32, dist: u32) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[(dist - 3) as usize];
    let permute_table_idx: *const u8 = (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize);
    let mut ret_vec: __m256i;
    *chunk_rem = lut_rem.remval as u32;

    /* See the AVX2 implementation for more detailed comments. This is that + some masked
     * loads to avoid an out of bounds read on the heap */

    if dist < 16 {
        let permute_xform: __m256i =
            _mm256_setr_epi8(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                             16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16);
        let mut perm_vec: __m256i = _mm256_load_si256(permute_table_idx as *const __m256i);
        let load_mask: halfmask_t = gen_half_mask(dist);
        let ret_vec0: __m128i = _mm_maskz_loadu_epi8(load_mask, buf as *const i8);
        perm_vec = _mm256_add_epi8(perm_vec, permute_xform);
        ret_vec = _mm256_inserti128_si256(_mm256_castsi128_si256(ret_vec0), ret_vec0, 1);
        ret_vec = _mm256_shuffle_epi8(ret_vec, perm_vec);
    } else {
        let load_mask: halfmask_t = gen_half_mask(dist - 16);
        let ret_vec0: __m128i = _mm_loadu_si128(buf as *const __m128i);
        let ret_vec1: __m128i = _mm_maskz_loadu_epi8(load_mask, buf.add(16) as *const i8);
        let perm_vec1: __m128i = _mm_load_si128(permute_table_idx as *const __m128i);
        let xlane_mask: halfmask_t = _mm_cmp_epi8_mask(perm_vec1, _mm_set1_epi8(15), _MM_CMPINT_LE);
        let latter_half: __m128i = _mm_mask_shuffle_epi8(ret_vec1, xlane_mask, ret_vec0, perm_vec1);
        ret_vec = _mm256_inserti128_si256(_mm256_castsi128_si256(ret_vec0), latter_half, 1);
    }

    ret_vec
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn loadhalfchunk(s: *const u8, chunk: &mut halfchunk_t) {
    *chunk = _mm_loadu_si128(s as *const __m128i);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn storehalfchunk(out: *mut u8, chunk: &mut halfchunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn halfchunk2whole(chunk: &mut halfchunk_t) -> chunk_t {
    /* We zero extend mostly to appease some memory sanitizers. These bytes are ultimately
     * unlikely to be actually written or read from */
    _mm256_zextsi128_si256(*chunk)
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn GET_HALFCHUNK_MAG(buf: *mut u8, chunk_rem: &mut u32, dist: u32) -> halfchunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[(dist - 3) as usize];
    let perm_vec: __m128i;
    let mut ret_vec: __m128i;
    let load_mask: halfmask_t = gen_half_mask(dist);
    ret_vec = _mm_maskz_loadu_epi8(load_mask, buf as *const i8);
    *chunk_rem = half_rem_vals[(dist - 3) as usize] as u32;

    perm_vec = _mm_load_si128((&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize) as *const __m128i);
    ret_vec = _mm_shuffle_epi8(ret_vec, perm_vec);

    ret_vec
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")]
unsafe fn HALFCHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: c_uint) -> *mut u8 {
    Assert!(len > 0, c"chunkcopy should never have a length 0");

    let rem: c_uint = len % size_of::<halfchunk_t>() as c_uint;
    let rem_mask: halfmask_t = gen_half_mask(rem);

    /* Since this is only ever called if dist >= a chunk, we don't need a masked load */
    let mut chunk: halfchunk_t = core::mem::zeroed();
    loadhalfchunk(from, &mut chunk);
    _mm_mask_storeu_epi8(out as *mut i8, rem_mask, chunk);
    out = out.add(rem as usize);
    from = from.add(rem as usize);
    len -= rem;

    while len > 0 {
        loadhalfchunk(from, &mut chunk);
        storehalfchunk(out, &mut chunk);
        out = out.add(size_of::<halfchunk_t>());
        from = from.add(size_of::<halfchunk_t>());
        len -= size_of::<halfchunk_t>() as c_uint;
    }

    out
}

chunkunroll_tpl!(#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")] chunkunroll_avx512);
chunkset_tpl!(true, #[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")] chunksize_avx512, CHUNKCOPY, chunkmemset_avx512, chunkmemset_safe_avx512,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8, 16 => chunkmemset_16], HALFCHUNKCOPY);
inffast_tpl!($, true, #[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi2")] inflate_fast_avx512, CHUNKCOPY, chunkunroll_avx512, chunkmemset_avx512);
