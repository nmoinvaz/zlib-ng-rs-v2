/*
 * Compute the CRC32 using a parallelized folding approach with the PCLMULQDQ
 * instruction.
 *
 * A white paper describing this algorithm can be found at:
 *     doc/crc-pclmulqdq.pdf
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

macro_rules! ONCE {
    ($first:ident, $op:expr) => {
        if $first != 0 {
            $first = 0;
            $op;
        }
    };
}
macro_rules! XOR_INITIAL128 {
    ($where:ident, $xmm_initial:ident, $first:ident) => { ONCE!($first, $where = _mm_xor_si128($where, $xmm_initial)) };
}
pub(crate) use {ONCE, XOR_INITIAL128};
#[cfg(feature = "x86_vpclmulqdq_crc")]
macro_rules! XOR_INITIAL512 {
    ($where:ident, $zmm_initial:ident, $first:ident) => { ONCE!($first, $where = _mm512_xor_si512($where, $zmm_initial)) };
}
#[cfg(feature = "x86_vpclmulqdq_crc")]
pub(crate) use XOR_INITIAL512;

/* The first argument says whether the module also folds with VPCLMULQDQ. */
macro_rules! crc32_pclmulqdq_tpl {
    ($X86_VPCLMULQDQ:meta, [$(#[$target:meta])*], $CRC32_FOLD_COPY:ident, $CRC32_FOLD:ident, $CRC32_FOLD_RESET:ident, $CRC32_FOLD_FINAL:ident, $CRC32:ident) => {
        use crate::crc32::crc32_fold;
        use crate::crc32_braid_p::CRC_DO1;
        use crate::crc32_braid_tbl::crc_table;
        use crate::crc32_fold_pclmulqdq_tpl::crc32_fold_pclmulqdq_tpl;
        #[$X86_VPCLMULQDQ]
        use crate::crc32_fold_vpclmulqdq_tpl::crc32_fold_vpclmulqdq_tpl;
        #[$X86_VPCLMULQDQ]
        use crate::crc32_pclmulqdq_tpl::XOR_INITIAL512;
        use crate::crc32_pclmulqdq_tpl::{ONCE, XOR_INITIAL128};
        #[cfg(target_arch = "x86")]
        use core::arch::x86::*;
        #[cfg(target_arch = "x86_64")]
        use core::arch::x86_64::*;
        use core::ffi::{c_uchar, c_uint};
        use core::ptr::copy_nonoverlapping;

        $(#[$target])*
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

        $(#[$target])*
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

        $(#[$target])*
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

        $(#[$target])*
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

        #[cfg(not(feature = "without_chorba"))]
        $(#[$target])*
        unsafe fn fold_12(
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
        ) {
            let xmm_fold12: __m128i = _mm_set_epi64x(0x596C8D81, 0xF5E48C85);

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

            *xmm_crc0 = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold12);
            x_tmp0 = _mm_clmulepi64_si128::<0x10>(x_tmp0, xmm_fold12);
            ps_crc0 = _mm_castsi128_ps(*xmm_crc0);
            ps_t0 = _mm_castsi128_ps(x_tmp0);
            ps_res0 = _mm_xor_ps(ps_crc0, ps_t0);

            *xmm_crc1 = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold12);
            x_tmp1 = _mm_clmulepi64_si128::<0x10>(x_tmp1, xmm_fold12);
            ps_crc1 = _mm_castsi128_ps(*xmm_crc1);
            ps_t1 = _mm_castsi128_ps(x_tmp1);
            ps_res1 = _mm_xor_ps(ps_crc1, ps_t1);

            *xmm_crc2 = _mm_clmulepi64_si128::<0x01>(*xmm_crc2, xmm_fold12);
            x_tmp2 = _mm_clmulepi64_si128::<0x10>(x_tmp2, xmm_fold12);
            ps_crc2 = _mm_castsi128_ps(*xmm_crc2);
            ps_t2 = _mm_castsi128_ps(x_tmp2);
            ps_res2 = _mm_xor_ps(ps_crc2, ps_t2);

            *xmm_crc3 = _mm_clmulepi64_si128::<0x01>(*xmm_crc3, xmm_fold12);
            x_tmp3 = _mm_clmulepi64_si128::<0x10>(x_tmp3, xmm_fold12);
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

        $(#[$target])*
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

            xmm_shl = _mm_load_si128((&raw const pshufb_shf_table.0 as *const c_uint).add(4 * (len - 1)) as *const __m128i);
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
        $(#[$target])*
        unsafe fn crc32_fold_load(fold: *const __m128i, fold0: &mut __m128i, fold1: &mut __m128i, fold2: &mut __m128i, fold3: &mut __m128i) {
            *fold0 = _mm_load_si128(fold);
            *fold1 = _mm_load_si128(fold.add(1));
            *fold2 = _mm_load_si128(fold.add(2));
            *fold3 = _mm_load_si128(fold.add(3));
        }

        #[inline]
        $(#[$target])*
        unsafe fn crc32_fold_save(fold: *mut __m128i, fold0: &__m128i, fold1: &__m128i,
                                  fold2: &__m128i, fold3: &__m128i) {
            _mm_storeu_si128(fold, *fold0);
            _mm_storeu_si128(fold.add(1), *fold1);
            _mm_storeu_si128(fold.add(2), *fold2);
            _mm_storeu_si128(fold.add(3), *fold3);
        }

        $(#[$target])*
        pub unsafe fn $CRC32_FOLD_RESET(crc: *mut crc32_fold) -> u32 {
            let xmm_crc0: __m128i = _mm_cvtsi32_si128(0x9db42487_u32 as i32);
            let xmm_zero: __m128i = _mm_setzero_si128();
            crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, &xmm_crc0, &xmm_zero, &xmm_zero, &xmm_zero);
            0
        }

        #[$X86_VPCLMULQDQ]
        crc32_fold_vpclmulqdq_tpl!(fold_16_vpclmulqdq, (), (init_crc, zmm_initial, first));
        crc32_fold_pclmulqdq_tpl!($X86_VPCLMULQDQ, [$(#[$target])*] $CRC32_FOLD, (), (init_crc, xmm_initial, first));
        #[$X86_VPCLMULQDQ]
        crc32_fold_vpclmulqdq_tpl!(fold_16_vpclmulqdq_copy, (dst), ());
        crc32_fold_pclmulqdq_tpl!($X86_VPCLMULQDQ, [$(#[$target])*] $CRC32_FOLD_COPY, (dst), ());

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

        $(#[$target])*
        pub unsafe fn $CRC32_FOLD_FINAL(crc: *mut crc32_fold) -> u32 {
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
            crc_fold = _mm_load_si128((&raw const crc_k.0 as *const c_uint).add(4) as *const __m128i);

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
            crc_fold = _mm_load_si128((&raw const crc_k.0 as *const c_uint).add(8) as *const __m128i);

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

        #[inline]
        unsafe fn crc32_small(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
            let mut c: u32 = !crc & 0xffffffff;

            while len != 0 {
                len -= 1;
                CRC_DO1!(c, buf);
            }

            c ^ 0xffffffff
        }

        $(#[$target])*
        pub unsafe fn $CRC32(crc32: u32, buf: *const u8, len: usize) -> u32 {
            /* For lens smaller than ~12, crc32_small method is faster.
             * But there are also minimum requirements for the pclmul functions due to alignment */
            if len < 16 {
                return crc32_small(crc32, buf, len);
            }

            #[repr(C, align(16))]
            struct aligned(crc32_fold);
            let mut crc_state: aligned = core::mem::zeroed();
            $CRC32_FOLD_RESET(&mut crc_state.0);
            $CRC32_FOLD(&mut crc_state.0, buf, len, crc32);
            $CRC32_FOLD_FINAL(&mut crc_state.0)
        }
    };
}
pub(crate) use crc32_pclmulqdq_tpl;
