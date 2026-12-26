/* chunkset_avx512.rs -- AVX512 inline functions to copy small data chunks.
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

type chunk_t = __m256i;
type halfchunk_t = __m128i;
type mask_t = __mmask32;
type halfmask_t = __mmask16;

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
fn gen_half_mask(len: usize) -> halfmask_t {
    _bzhi_u32(0xffff, len as c_uint) as halfmask_t
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
fn gen_mask(len: usize) -> mask_t {
    _bzhi_u32(0xffffffff, len as c_uint) as mask_t
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi8(*from as i8);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi16(zng_memread_2(from) as i16);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi32(zng_memread_4(from) as i32);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_set1_epi64x(zng_memread_8(from) as i64);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn chunkmemset_16(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = _mm256_broadcastsi128_si256(_mm_loadu_si128(from as *const __m128i));
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = _mm256_loadu_si256(s as *const __m256i);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    _mm256_storeu_si256(out as *mut __m256i, *chunk);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn loadchunk_masked(s: *const u8, chunk: &mut chunk_t, len: usize) {
    *chunk = _mm256_maskz_loadu_epi8(gen_mask(len), s as *const i8);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn storechunk_masked(out: *mut u8, chunk: &mut chunk_t, len: usize) {
    _mm256_mask_storeu_epi8(out as *mut i8, gen_mask(len), *chunk);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn CHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: usize) -> *mut u8 {
    Assert!(len > 0, c"chunkcopy should never have a length 0");

    let mut chunk: chunk_t = core::mem::zeroed();
    let mut rem: usize = len % size_of::<chunk_t>();

    if len < size_of::<chunk_t>() {
        let rem_mask: mask_t = gen_mask(rem);
        chunk = _mm256_maskz_loadu_epi8(rem_mask, from as *const i8);
        _mm256_mask_storeu_epi8(out as *mut i8, rem_mask, chunk);
        return out.add(rem);
    }

    loadchunk(from, &mut chunk);
    rem = if rem == 0 { size_of::<chunk_t>() } else { rem };
    storechunk(out, &mut chunk);
    out = out.add(rem);
    from = from.add(rem);
    len -= rem;

    while len > 0 {
        loadchunk(from, &mut chunk);
        storechunk(out, &mut chunk);
        out = out.add(size_of::<chunk_t>());
        from = from.add(size_of::<chunk_t>());
        len -= size_of::<chunk_t>();
    }

    out
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> chunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let permute_table_idx: *const u8 = (&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize);
    let mut ret_vec: __m256i;
    *chunk_rem = lut_rem.remval as usize;

    /* See the AVX2 implementation for more detailed comments. This is that + some masked
     * loads to avoid an out of bounds read on the heap */

    if dist < 16 {
        let perm_vec: __m256i = _mm256_load_si256(permute_table_idx as *const __m256i);
        let load_mask: halfmask_t = gen_half_mask(dist);
        let ret_vec0: __m128i = _mm_maskz_loadu_epi8(load_mask, buf as *const i8);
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
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn storehalfchunk(out: *mut u8, chunk: &mut halfchunk_t) {
    _mm_storeu_si128(out as *mut __m128i, *chunk);
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
fn halfchunk2whole(chunk: &mut halfchunk_t) -> chunk_t {
    /* We zero extend mostly to appease some memory sanitizers. These bytes are ultimately
     * unlikely to be actually written or read from */
    _mm256_zextsi128_si256(*chunk)
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn GET_HALFCHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> halfchunk_t {
    let lut_rem: lut_rem_pair = perm_idx_lut[dist - 3];
    let perm_vec: __m128i;
    let mut ret_vec: __m128i;
    let load_mask: halfmask_t = gen_half_mask(dist);
    ret_vec = _mm_maskz_loadu_epi8(load_mask, buf as *const i8);
    *chunk_rem = half_rem_vals[dist - 3] as usize;

    perm_vec = _mm_load_si128((&raw const permute_table.0 as *const u8).add(lut_rem.idx as usize) as *const __m128i);
    ret_vec = _mm_shuffle_epi8(ret_vec, perm_vec);

    ret_vec
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
unsafe fn HALFCHUNKCOPY(out: *mut u8, from: *const u8, len: usize) -> *mut u8 {
    Assert!(len > 0, c"chunkcopy should never have a length 0");
    let chunk: halfchunk_t;

    let mut rem: usize = len % size_of::<halfchunk_t>();
    if rem == 0 {
        rem = size_of::<halfchunk_t>();
    }

    let rem_mask: halfmask_t = gen_half_mask(rem);
    chunk = _mm_maskz_loadu_epi8(rem_mask, from as *const i8);
    _mm_mask_storeu_epi8(out as *mut i8, rem_mask, chunk);

    out.add(rem)
}

chunkunroll_tpl!(#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] chunkunroll_avx512);
doublechunkcopy_tpl!(#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] DOUBLECHUNKCOPY);
chunkset_tpl!(true, #[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] chunksize_avx512, CHUNKCOPY, chunkmemset_avx512, chunkmemset_safe_avx512,
              [1 => chunkmemset_1, 2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8, 16 => chunkmemset_16], HALFCHUNKCOPY);
inffast_tpl!($, true, false, true, #[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] inflate_fast_wide_avx512, chunksize_avx512, CHUNKCOPY, chunkunroll_avx512, chunkmemset_avx512);
inffast_tpl!($, true, false, false, #[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] pub inflate_fast_avx512, chunksize_avx512, CHUNKCOPY, chunkunroll_avx512, chunkmemset_avx512, inflate_fast_wide_avx512);
inffast_tpl!($, true, true, false, #[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")] pub inflate_fast_safe_avx512, chunksize_avx512, CHUNKCOPY, chunkunroll_avx512, chunkmemset_avx512);
