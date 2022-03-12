/*
 * Compute the CRC32 using a parallelized folding approach with the PCLMULQDQ
 * instruction.
 *
 * A white paper describing this algorithm can be found at:
 * https://www.intel.com/content/dam/www/public/us/en/documents/white-papers/fast-crc-computation-generic-polynomials-pclmulqdq-paper.pdf
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Copyright (C) 2016 Marian Beermann (support for initial value)
 * Authors:
 *  Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *  Jim Guilford    <james.guilford@intel.com>
 *  Vinodh Gopal    <vinodh.gopal@intel.com>
 *  Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *  Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::cpu_features::crc32_byfour;
use crate::crc32_fold::crc32_fold;
#[cfg(feature = "x86_vpclmulqdq_crc")]
use crate::crc32_fold_vpclmulqdq::{fold_16_vpclmulqdq, fold_16_vpclmulqdq_nocp};
#[cfg(feature = "x86_vpclmulqdq_crc")]
use crate::x86_features::{x86_cpu_has_avx512, x86_cpu_has_vpclmulqdq};
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn fold_1(
    xmm_crc0: &mut __m128i,
    xmm_crc1: &mut __m128i,
    xmm_crc2: &mut __m128i,
    xmm_crc3: &mut __m128i,
) {
    let xmm_fold4: __m128i = _mm_set_epi32( 0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);

    let x_tmp3: __m128i;
    let ps_crc0: __m128;
    let ps_crc3: __m128;
    let ps_res: __m128;

    x_tmp3 = *xmm_crc3;

    *xmm_crc3 = *xmm_crc0;
    *xmm_crc0 = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
    *xmm_crc3 = _mm_clmulepi64_si128::<0x10>(*xmm_crc3, xmm_fold4);
    ps_crc0 = _mm_castsi128_ps(*xmm_crc0);
    ps_crc3 = _mm_castsi128_ps(*xmm_crc3);
    ps_res = _mm_xor_ps(ps_crc0, ps_crc3);

    *xmm_crc0 = *xmm_crc1;
    *xmm_crc1 = *xmm_crc2;
    *xmm_crc2 = x_tmp3;
    *xmm_crc3 = _mm_castps_si128(ps_res);
}

#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn fold_2(
    xmm_crc0: &mut __m128i,
    xmm_crc1: &mut __m128i,
    xmm_crc2: &mut __m128i,
    xmm_crc3: &mut __m128i,
) {
    let xmm_fold4: __m128i = _mm_set_epi32( 0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);

    let x_tmp3: __m128i;
    let x_tmp2: __m128i;
    let ps_crc0: __m128;
    let ps_crc1: __m128;
    let ps_crc2: __m128;
    let ps_crc3: __m128;
    let ps_res31: __m128;
    let ps_res20: __m128;

    x_tmp3 = *xmm_crc3;
    x_tmp2 = *xmm_crc2;

    *xmm_crc3 = *xmm_crc1;
    *xmm_crc1 = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold4);
    *xmm_crc3 = _mm_clmulepi64_si128::<0x10>(*xmm_crc3, xmm_fold4);
    ps_crc3 = _mm_castsi128_ps(*xmm_crc3);
    ps_crc1 = _mm_castsi128_ps(*xmm_crc1);
    ps_res31 = _mm_xor_ps(ps_crc3, ps_crc1);

    *xmm_crc2 = *xmm_crc0;
    *xmm_crc0 = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
    *xmm_crc2 = _mm_clmulepi64_si128::<0x10>(*xmm_crc2, xmm_fold4);
    ps_crc0 = _mm_castsi128_ps(*xmm_crc0);
    ps_crc2 = _mm_castsi128_ps(*xmm_crc2);
    ps_res20 = _mm_xor_ps(ps_crc0, ps_crc2);

    *xmm_crc0 = x_tmp2;
    *xmm_crc1 = x_tmp3;
    *xmm_crc2 = _mm_castps_si128(ps_res20);
    *xmm_crc3 = _mm_castps_si128(ps_res31);
}

#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn fold_3(
    xmm_crc0: &mut __m128i,
    xmm_crc1: &mut __m128i,
    xmm_crc2: &mut __m128i,
    xmm_crc3: &mut __m128i,
) {
    let xmm_fold4: __m128i = _mm_set_epi32( 0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);

    let x_tmp3: __m128i;
    let ps_crc0: __m128;
    let mut ps_crc1: __m128;
    let mut ps_crc2: __m128;
    let ps_crc3: __m128;
    let ps_res32: __m128;
    let ps_res21: __m128;
    let ps_res10: __m128;

    x_tmp3 = *xmm_crc3;

    *xmm_crc3 = *xmm_crc2;
    *xmm_crc2 = _mm_clmulepi64_si128::<0x01>(*xmm_crc2, xmm_fold4);
    *xmm_crc3 = _mm_clmulepi64_si128::<0x10>(*xmm_crc3, xmm_fold4);
    ps_crc2 = _mm_castsi128_ps(*xmm_crc2);
    ps_crc3 = _mm_castsi128_ps(*xmm_crc3);
    ps_res32 = _mm_xor_ps(ps_crc2, ps_crc3);

    *xmm_crc2 = *xmm_crc1;
    *xmm_crc1 = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold4);
    *xmm_crc2 = _mm_clmulepi64_si128::<0x10>(*xmm_crc2, xmm_fold4);
    ps_crc1 = _mm_castsi128_ps(*xmm_crc1);
    ps_crc2 = _mm_castsi128_ps(*xmm_crc2);
    ps_res21 = _mm_xor_ps(ps_crc1, ps_crc2);

    *xmm_crc1 = *xmm_crc0;
    *xmm_crc0 = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
    *xmm_crc1 = _mm_clmulepi64_si128::<0x10>(*xmm_crc1, xmm_fold4);
    ps_crc0 = _mm_castsi128_ps(*xmm_crc0);
    ps_crc1 = _mm_castsi128_ps(*xmm_crc1);
    ps_res10 = _mm_xor_ps(ps_crc0, ps_crc1);

    *xmm_crc0 = x_tmp3;
    *xmm_crc1 = _mm_castps_si128(ps_res10);
    *xmm_crc2 = _mm_castps_si128(ps_res21);
    *xmm_crc3 = _mm_castps_si128(ps_res32);
}

#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn fold_4(
    xmm_crc0: &mut __m128i,
    xmm_crc1: &mut __m128i,
    xmm_crc2: &mut __m128i,
    xmm_crc3: &mut __m128i,
) {
    let xmm_fold4: __m128i = _mm_set_epi32( 0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);

    let mut x_tmp0: __m128i;
    let mut x_tmp1: __m128i;
    let mut x_tmp2: __m128i;
    let mut x_tmp3: __m128i;
    let ps_crc0: __m128;
    let ps_crc1: __m128;
    let ps_crc2: __m128;
    let ps_crc3: __m128;
    let ps_t0: __m128;
    let ps_t1: __m128;
    let ps_t2: __m128;
    let ps_t3: __m128;
    let ps_res0: __m128;
    let ps_res1: __m128;
    let ps_res2: __m128;
    let ps_res3: __m128;

    x_tmp0 = *xmm_crc0;
    x_tmp1 = *xmm_crc1;
    x_tmp2 = *xmm_crc2;
    x_tmp3 = *xmm_crc3;

    *xmm_crc0 = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
    x_tmp0 = _mm_clmulepi64_si128::<0x10>(x_tmp0, xmm_fold4);
    ps_crc0 = _mm_castsi128_ps(*xmm_crc0);
    ps_t0 = _mm_castsi128_ps(x_tmp0);
    ps_res0 = _mm_xor_ps(ps_crc0, ps_t0);

    *xmm_crc1 = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold4);
    x_tmp1 = _mm_clmulepi64_si128::<0x10>(x_tmp1, xmm_fold4);
    ps_crc1 = _mm_castsi128_ps(*xmm_crc1);
    ps_t1 = _mm_castsi128_ps(x_tmp1);
    ps_res1 = _mm_xor_ps(ps_crc1, ps_t1);

    *xmm_crc2 = _mm_clmulepi64_si128::<0x01>(*xmm_crc2, xmm_fold4);
    x_tmp2 = _mm_clmulepi64_si128::<0x10>(x_tmp2, xmm_fold4);
    ps_crc2 = _mm_castsi128_ps(*xmm_crc2);
    ps_t2 = _mm_castsi128_ps(x_tmp2);
    ps_res2 = _mm_xor_ps(ps_crc2, ps_t2);

    *xmm_crc3 = _mm_clmulepi64_si128::<0x01>(*xmm_crc3, xmm_fold4);
    x_tmp3 = _mm_clmulepi64_si128::<0x10>(x_tmp3, xmm_fold4);
    ps_crc3 = _mm_castsi128_ps(*xmm_crc3);
    ps_t3 = _mm_castsi128_ps(x_tmp3);
    ps_res3 = _mm_xor_ps(ps_crc3, ps_t3);

    *xmm_crc0 = _mm_castps_si128(ps_res0);
    *xmm_crc1 = _mm_castps_si128(ps_res1);
    *xmm_crc2 = _mm_castps_si128(ps_res2);
    *xmm_crc3 = _mm_castps_si128(ps_res3);
}

#[repr(C, align(32))]
struct aligned32<T>(T);
#[repr(C, align(16))]
struct aligned16<T>(T);

static pshufb_shf_table: aligned32<[c_uint; 60]> = aligned32([
    0x84838281,0x88878685,0x8c8b8a89,0x008f8e8d, /* shl 15 (16 - 1)/shr1 */
    0x85848382,0x89888786,0x8d8c8b8a,0x01008f8e, /* shl 14 (16 - 3)/shr2 */
    0x86858483,0x8a898887,0x8e8d8c8b,0x0201008f, /* shl 13 (16 - 4)/shr3 */
    0x87868584,0x8b8a8988,0x8f8e8d8c,0x03020100, /* shl 12 (16 - 4)/shr4 */
    0x88878685,0x8c8b8a89,0x008f8e8d,0x04030201, /* shl 11 (16 - 5)/shr5 */
    0x89888786,0x8d8c8b8a,0x01008f8e,0x05040302, /* shl 10 (16 - 6)/shr6 */
    0x8a898887,0x8e8d8c8b,0x0201008f,0x06050403, /* shl  9 (16 - 7)/shr7 */
    0x8b8a8988,0x8f8e8d8c,0x03020100,0x07060504, /* shl  8 (16 - 8)/shr8 */
    0x8c8b8a89,0x008f8e8d,0x04030201,0x08070605, /* shl  7 (16 - 9)/shr9 */
    0x8d8c8b8a,0x01008f8e,0x05040302,0x09080706, /* shl  6 (16 -10)/shr10*/
    0x8e8d8c8b,0x0201008f,0x06050403,0x0a090807, /* shl  5 (16 -11)/shr11*/
    0x8f8e8d8c,0x03020100,0x07060504,0x0b0a0908, /* shl  4 (16 -12)/shr12*/
    0x008f8e8d,0x04030201,0x08070605,0x0c0b0a09, /* shl  3 (16 -13)/shr13*/
    0x01008f8e,0x05040302,0x09080706,0x0d0c0b0a, /* shl  2 (16 -14)/shr14*/
    0x0201008f,0x06050403,0x0a090807,0x0e0d0c0b  /* shl  1 (16 -15)/shr15*/
]);

#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn partial_fold(
    len: usize,
    xmm_crc0: &mut __m128i,
    xmm_crc1: &mut __m128i,
    xmm_crc2: &mut __m128i,
    xmm_crc3: &mut __m128i,
    xmm_crc_part: &mut __m128i,
) {
    let xmm_fold4: __m128i = _mm_set_epi32( 0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);
    let xmm_mask3: __m128i = _mm_set1_epi32(0x80808080_u32 as i32);

    let xmm_shl: __m128i;
    let mut xmm_shr: __m128i;
    let xmm_tmp1: __m128i;
    let xmm_tmp2: __m128i;
    let xmm_tmp3: __m128i;
    let mut xmm_a0_0: __m128i;
    let xmm_a0_1: __m128i;
    let ps_crc3: __m128;
    let psa0_0: __m128;
    let psa0_1: __m128;
    let mut ps_res: __m128;

    xmm_shl = _mm_load_si128((&raw const pshufb_shf_table.0 as *const __m128i).add(len - 1));
    xmm_shr = xmm_shl;
    xmm_shr = _mm_xor_si128(xmm_shr, xmm_mask3);

    xmm_a0_0 = _mm_shuffle_epi8(*xmm_crc0, xmm_shl);

    *xmm_crc0 = _mm_shuffle_epi8(*xmm_crc0, xmm_shr);
    xmm_tmp1 = _mm_shuffle_epi8(*xmm_crc1, xmm_shl);
    *xmm_crc0 = _mm_or_si128(*xmm_crc0, xmm_tmp1);

    *xmm_crc1 = _mm_shuffle_epi8(*xmm_crc1, xmm_shr);
    xmm_tmp2 = _mm_shuffle_epi8(*xmm_crc2, xmm_shl);
    *xmm_crc1 = _mm_or_si128(*xmm_crc1, xmm_tmp2);

    *xmm_crc2 = _mm_shuffle_epi8(*xmm_crc2, xmm_shr);
    xmm_tmp3 = _mm_shuffle_epi8(*xmm_crc3, xmm_shl);
    *xmm_crc2 = _mm_or_si128(*xmm_crc2, xmm_tmp3);

    *xmm_crc3 = _mm_shuffle_epi8(*xmm_crc3, xmm_shr);
    *xmm_crc_part = _mm_shuffle_epi8(*xmm_crc_part, xmm_shl);
    *xmm_crc3 = _mm_or_si128(*xmm_crc3, *xmm_crc_part);

    xmm_a0_1 = _mm_clmulepi64_si128::<0x10>(xmm_a0_0, xmm_fold4);
    xmm_a0_0 = _mm_clmulepi64_si128::<0x01>(xmm_a0_0, xmm_fold4);

    ps_crc3 = _mm_castsi128_ps(*xmm_crc3);
    psa0_0 = _mm_castsi128_ps(xmm_a0_0);
    psa0_1 = _mm_castsi128_ps(xmm_a0_1);

    ps_res = _mm_xor_ps(ps_crc3, psa0_0);
    ps_res = _mm_xor_ps(ps_res, psa0_1);

    *xmm_crc3 = _mm_castps_si128(ps_res);
}

#[inline]
#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn crc32_fold_load(fold: *const __m128i, fold0: &mut __m128i, fold1: &mut __m128i, fold2: &mut __m128i, fold3: &mut __m128i) {
    *fold0 = _mm_load_si128(fold);
    *fold1 = _mm_load_si128(fold.add(1));
    *fold2 = _mm_load_si128(fold.add(2));
    *fold3 = _mm_load_si128(fold.add(3));
}

#[inline]
#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn crc32_fold_save(fold: *mut __m128i, fold0: __m128i, fold1: __m128i, fold2: __m128i, fold3: __m128i) {
    _mm_storeu_si128(fold, fold0);
    _mm_storeu_si128(fold.add(1), fold1);
    _mm_storeu_si128(fold.add(2), fold2);
    _mm_storeu_si128(fold.add(3), fold3);
}

#[inline]
#[target_feature(enable = "pclmulqdq,sse4.2")]
unsafe fn crc32_fold_save_partial(fold: *mut __m128i, foldp: __m128i) {
    _mm_store_si128(fold.add(4), foldp);
}

#[target_feature(enable = "pclmulqdq,sse4.2")]
pub unsafe fn crc32_fold_reset_pclmulqdq(crc: *mut crc32_fold) -> u32 {
    let xmm_crc0: __m128i = _mm_cvtsi32_si128(0x9db42487_u32 as i32);
    let xmm_zero: __m128i = _mm_setzero_si128();
    crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, xmm_crc0, xmm_zero, xmm_zero, xmm_zero);
    0
}

#[target_feature(enable = "pclmulqdq,sse4.2")]
pub unsafe fn crc32_fold_copy_pclmulqdq(crc: *mut crc32_fold, mut dst: *mut u8, mut src: *const u8, mut len: usize) {
    let algn_diff: usize;
    let (mut xmm_t0, mut xmm_t1, mut xmm_t2, mut xmm_t3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
    let (mut xmm_crc0, mut xmm_crc1, mut xmm_crc2, mut xmm_crc3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
    let mut xmm_crc_part: __m128i;
    let mut partial_buf = aligned16([0 as c_uchar; 16]);

    crc32_fold_load(&raw const (*crc).fold as *const __m128i, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

    'done: {
        'partial: {
            if len < 16 {
                if len == 0 {
                    return;
                }

                copy_nonoverlapping(src, &raw mut partial_buf.0 as *mut c_uchar, len);
                xmm_crc_part = _mm_load_si128(&raw const partial_buf.0 as *const __m128i);
                copy_nonoverlapping(&raw const partial_buf.0 as *const c_uchar, dst, len);
                break 'partial;
            }

            algn_diff = (16 - (src as usize & 0xF)) & 0xF;
            if algn_diff != 0 {
                xmm_crc_part = _mm_loadu_si128(src as *const __m128i);
                _mm_storeu_si128(dst as *mut __m128i, xmm_crc_part);

                dst = dst.add(algn_diff);
                src = src.add(algn_diff);
                len -= algn_diff;

                partial_fold(algn_diff, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);
            } else {
                xmm_crc_part = _mm_setzero_si128();
            }

            #[cfg(feature = "x86_vpclmulqdq_crc")]
            if x86_cpu_has_vpclmulqdq != 0 && x86_cpu_has_avx512 != 0 && len >= 256 {
                let n: usize = fold_16_vpclmulqdq(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, dst, src, len);

                len -= n;
                src = src.add(n);
                dst = dst.add(n);
            }

            while len >= 64 {
                crc32_fold_load(src as *const __m128i, &mut xmm_t0, &mut xmm_t1, &mut xmm_t2, &mut xmm_t3);

                fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                crc32_fold_save(dst as *mut __m128i, xmm_t0, xmm_t1, xmm_t2, xmm_t3);

                xmm_crc0 = _mm_xor_si128(xmm_crc0, xmm_t0);
                xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t1);
                xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t2);
                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t3);

                src = src.add(64);
                dst = dst.add(64);
                len -= 64;
            }

            /*
             * len = num bytes left - 64
             */
            if len >= 48 {
                xmm_t0 = _mm_load_si128(src as *const __m128i);
                xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                xmm_t2 = _mm_load_si128((src as *const __m128i).add(2));

                fold_3(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);

                xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t0);
                xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t1);
                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t2);
                len -= 48;
                if len == 0 {
                    break 'done;
                }

                dst = dst.add(48);
                copy_nonoverlapping((src as *const __m128i).add(3) as *const c_uchar, &raw mut xmm_crc_part as *mut c_uchar, len);
            } else if len >= 32 {
                xmm_t0 = _mm_load_si128(src as *const __m128i);
                xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));

                fold_2(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);

                xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t0);
                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t1);

                len -= 32;
                if len == 0 {
                    break 'done;
                }

                dst = dst.add(32);
                copy_nonoverlapping((src as *const __m128i).add(2) as *const c_uchar, &raw mut xmm_crc_part as *mut c_uchar, len);
            } else if len >= 16 {
                xmm_t0 = _mm_load_si128(src as *const __m128i);

                fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                _mm_storeu_si128(dst as *mut __m128i, xmm_t0);

                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);

                len -= 16;
                if len == 0 {
                    break 'done;
                }

                dst = dst.add(16);
                copy_nonoverlapping((src as *const __m128i).add(1) as *const c_uchar, &raw mut xmm_crc_part as *mut c_uchar, len);
            } else {
                if len == 0 {
                    break 'done;
                }
                copy_nonoverlapping(src, &raw mut xmm_crc_part as *mut c_uchar, len);
            }

            _mm_storeu_si128(&raw mut partial_buf.0 as *mut __m128i, xmm_crc_part);
            copy_nonoverlapping(&raw const partial_buf.0 as *const c_uchar, dst, len);
        }
        partial_fold(len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);
    }
    crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3);
    crc32_fold_save_partial(&raw mut (*crc).fold as *mut __m128i, xmm_crc_part);
}

macro_rules! ONCE {
    ($first:ident, $op:expr) => {
        if $first != 0 {
            $first = 0;
            $op;
        }
    };
}
macro_rules! XOR_INITIAL {
    ($where:ident, $xmm_initial:ident, $first:ident) => { ONCE!($first, $where = _mm_xor_si128($where, $xmm_initial)) };
}

#[target_feature(enable = "pclmulqdq,sse4.2")]
pub unsafe fn crc32_fold_pclmulqdq(crc: *mut crc32_fold, mut src: *const u8, mut len: usize, init_crc: u32) {
    let algn_diff: usize;
    let (mut xmm_t0, mut xmm_t1, mut xmm_t2, mut xmm_t3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
    let (mut xmm_crc0, mut xmm_crc1, mut xmm_crc2, mut xmm_crc3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
    let mut xmm_crc_part: __m128i;
    let xmm_initial: __m128i = _mm_cvtsi32_si128(init_crc as i32);
    xmm_crc_part = _mm_setzero_si128();
    let mut first: i32 = (init_crc != 0) as i32;

    /* Technically the CRC functions don't even call this for input < 64, but a bare minimum of 31
     * bytes of input is needed for the aligning load that occurs.  If there's an initial CRC, to
     * carry it forward through the folded CRC there must be 16 - src % 16 + 16 bytes available, which
     * by definition can be up to 15 bytes + one full vector load. */
    debug_assert!(len >= 31 || first == 0);
    crc32_fold_load(&raw const (*crc).fold as *const __m128i, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

    'partial_nocpy: {
        if len < 16 {
            break 'partial_nocpy;
        }

        algn_diff = (16 - (src as usize & 0xF)) & 0xF;
        if algn_diff != 0 {
            if algn_diff >= 4 || init_crc == 0 {
                xmm_crc_part = _mm_loadu_si128(src as *const __m128i);

                src = src.add(algn_diff);
                len -= algn_diff;

                XOR_INITIAL!(xmm_crc_part, xmm_initial, first);
                partial_fold(algn_diff, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);
            } else {
                xmm_t0 = _mm_loadu_si128(src as *const __m128i);
                xmm_crc_part = _mm_loadu_si128((src as *const __m128i).add(1));
                XOR_INITIAL!(xmm_t0, xmm_initial, first);
                fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
                partial_fold(algn_diff, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);

                src = src.add(algn_diff + 16);
                len -= algn_diff + 16;
            }

            xmm_crc_part = _mm_setzero_si128();
        }

        #[cfg(feature = "x86_vpclmulqdq_crc")]
        if x86_cpu_has_vpclmulqdq != 0 && x86_cpu_has_avx512 != 0 && len >= 256 {
            let n: usize = fold_16_vpclmulqdq_nocp(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, src, len,
                xmm_initial, first);
            first = 0;

            len -= n;
            src = src.add(n);
        }

        while len >= 64 {
            crc32_fold_load(src as *const __m128i, &mut xmm_t0, &mut xmm_t1, &mut xmm_t2, &mut xmm_t3);
            XOR_INITIAL!(xmm_t0, xmm_initial, first);
            fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

            xmm_crc0 = _mm_xor_si128(xmm_crc0, xmm_t0);
            xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t1);
            xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t2);
            xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t3);

            src = src.add(64);
            len -= 64;
        }

        /*
         * len = num bytes left - 64
         */
        if len >= 48 {
            xmm_t0 = _mm_load_si128(src as *const __m128i);
            xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
            xmm_t2 = _mm_load_si128((src as *const __m128i).add(2));
            XOR_INITIAL!(xmm_t0, xmm_initial, first);

            fold_3(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

            xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t0);
            xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t1);
            xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t2);
            len -= 48;
            src = src.add(48);
        } else if len >= 32 {
            xmm_t0 = _mm_load_si128(src as *const __m128i);
            xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
            XOR_INITIAL!(xmm_t0, xmm_initial, first);

            fold_2(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

            xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t0);
            xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t1);

            len -= 32;
            src = src.add(32);
        } else if len >= 16 {
            xmm_t0 = _mm_load_si128(src as *const __m128i);
            XOR_INITIAL!(xmm_t0, xmm_initial, first);

            fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

            xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);

            len -= 16;
            src = src.add(16);
        }
    }

    if len != 0 {
        copy_nonoverlapping(src, &raw mut xmm_crc_part as *mut u8, len);
        partial_fold(len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);
    }

    crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3);
}

static crc_k: aligned16<[c_uint; 12]> = aligned16([
    0xccaa009e, 0x00000000, /* rk1 */
    0x751997d0, 0x00000001, /* rk2 */
    0xccaa009e, 0x00000000, /* rk5 */
    0x63cd6124, 0x00000001, /* rk6 */
    0xf7011640, 0x00000001, /* rk7 */
    0xdb710640, 0x00000001  /* rk8 */
]);

static crc_mask: aligned16<[c_uint; 4]> = aligned16([
    0xFFFFFFFF, 0xFFFFFFFF, 0x00000000, 0x00000000
]);

static crc_mask2: aligned16<[c_uint; 4]> = aligned16([
    0x00000000, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF
]);

#[target_feature(enable = "pclmulqdq,sse4.2")]
pub unsafe fn crc32_fold_final_pclmulqdq(crc: *mut crc32_fold) -> u32 {
    let xmm_mask: __m128i = _mm_load_si128(&raw const crc_mask.0 as *const __m128i);
    let xmm_mask2: __m128i = _mm_load_si128(&raw const crc_mask2.0 as *const __m128i);
    let (mut xmm_crc0, mut xmm_crc1, mut xmm_crc2, mut xmm_crc3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
    let x_tmp0: __m128i;
    let x_tmp1: __m128i;
    let x_tmp2: __m128i;
    let mut crc_fold: __m128i;

    crc32_fold_load(&raw const (*crc).fold as *const __m128i, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

    /*
     * k1
     */
    crc_fold = _mm_load_si128(&raw const crc_k.0 as *const __m128i);

    x_tmp0 = _mm_clmulepi64_si128::<0x10>(xmm_crc0, crc_fold);
    xmm_crc0 = _mm_clmulepi64_si128::<0x01>(xmm_crc0, crc_fold);
    xmm_crc1 = _mm_xor_si128(xmm_crc1, x_tmp0);
    xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_crc0);

    x_tmp1 = _mm_clmulepi64_si128::<0x10>(xmm_crc1, crc_fold);
    xmm_crc1 = _mm_clmulepi64_si128::<0x01>(xmm_crc1, crc_fold);
    xmm_crc2 = _mm_xor_si128(xmm_crc2, x_tmp1);
    xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_crc1);

    x_tmp2 = _mm_clmulepi64_si128::<0x10>(xmm_crc2, crc_fold);
    xmm_crc2 = _mm_clmulepi64_si128::<0x01>(xmm_crc2, crc_fold);
    xmm_crc3 = _mm_xor_si128(xmm_crc3, x_tmp2);
    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_crc2);

    /*
     * k5
     */
    crc_fold = _mm_load_si128((&raw const crc_k.0 as *const __m128i).add(1));

    xmm_crc0 = xmm_crc3;
    xmm_crc3 = _mm_clmulepi64_si128::<0x00>(xmm_crc3, crc_fold);
    xmm_crc0 = _mm_srli_si128::<8>(xmm_crc0);
    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_crc0);

    xmm_crc0 = xmm_crc3;
    xmm_crc3 = _mm_slli_si128::<4>(xmm_crc3);
    xmm_crc3 = _mm_clmulepi64_si128::<0x10>(xmm_crc3, crc_fold);
    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_crc0);
    xmm_crc3 = _mm_and_si128(xmm_crc3, xmm_mask2);

    /*
     * k7
     */
    xmm_crc1 = xmm_crc3;
    xmm_crc2 = xmm_crc3;
    crc_fold = _mm_load_si128((&raw const crc_k.0 as *const __m128i).add(2));

    xmm_crc3 = _mm_clmulepi64_si128::<0x00>(xmm_crc3, crc_fold);
    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_crc2);
    xmm_crc3 = _mm_and_si128(xmm_crc3, xmm_mask);

    xmm_crc2 = xmm_crc3;
    xmm_crc3 = _mm_clmulepi64_si128::<0x10>(xmm_crc3, crc_fold);
    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_crc2);
    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_crc1);

    (*crc).value = !(_mm_extract_epi32::<2>(xmm_crc3) as u32);

    (*crc).value
}

#[target_feature(enable = "pclmulqdq,sse4.2")]
pub unsafe fn crc32_pclmulqdq(crc32: u32, buf: *const c_uchar, len: u64) -> u32 {
    /* For lens < 64, crc32_byfour method is faster. The CRC32 instruction for
     * these short lengths might also prove to be effective */
    if len < 64 {
        return crc32_byfour(crc32, buf, len);
    }

    #[repr(C, align(16))]
    struct aligned(crc32_fold);
    let mut crc_state: aligned = core::mem::zeroed();
    crc32_fold_reset_pclmulqdq(&mut crc_state.0);
    crc32_fold_pclmulqdq(&mut crc_state.0, buf, len as usize, crc32);
    crc32_fold_final_pclmulqdq(&mut crc_state.0)
}
