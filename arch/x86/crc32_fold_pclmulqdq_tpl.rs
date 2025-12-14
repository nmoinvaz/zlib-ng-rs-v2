/* crc32_fold_pclmulqdq_tpl.rs -- Compute the CRC32 using a parallelized folding
 * approach with the PCLMULQDQ and VPCMULQDQ instructions.
 *
 * A white paper describing this algorithm can be found at:
 *     doc/crc-pclmulqdq.pdf
 *
 * Copyright (C) 2020 Wangyang Guo (wangyang.guo@intel.com) (VPCLMULQDQ support)
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Copyright (C) 2016 Marian Beermann (support for initial value)
 * Authors:
 *     Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *     Jim Guilford    <james.guilford@intel.com>
 *     Vinodh Gopal    <vinodh.gopal@intel.com>
 *     Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *     Jim Kukunas     <james.t.kukunas@linux.intel.com>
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
macro_rules! crc32_fold_pclmulqdq_tpl {
    ($X86_VPCLMULQDQ:tt, [$(#[$target:meta])*]) => {
        use crate::crc32_braid_p::CRC_DO1;
        use crate::crc32_braid_tbl::crc_table;
        #[cfg($X86_VPCLMULQDQ)]
        use crate::crc32_fold_pclmulqdq_tpl::XOR_INITIAL512;
        use crate::crc32_fold_pclmulqdq_tpl::{ONCE, XOR_INITIAL128};
        #[cfg(target_arch = "x86")]
        use core::arch::x86::*;
        #[cfg(target_arch = "x86_64")]
        use core::arch::x86_64::*;
        use core::ffi::{c_uchar, c_uint};
        use core::ptr::copy_nonoverlapping;

        #[repr(C, align(32))]
        struct aligned32<T>(T);
        #[repr(C, align(16))]
        struct aligned16<T>(T);

        /* size_of::<__m128i>() * (4 folds) */
        const CRC32_FOLD_BUFFER_SIZE: usize = 16 * 4;

        #[repr(C)]
        struct crc32_fold {
            fold: [u8; CRC32_FOLD_BUFFER_SIZE],
            value: u32,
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

        #[cfg($X86_VPCLMULQDQ)]
        #[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
        unsafe fn fold_16<const COPY: bool>(xmm_crc0: &mut __m128i, xmm_crc1: &mut __m128i, xmm_crc2: &mut __m128i, xmm_crc3: &mut __m128i,
            mut dst: *mut u8, mut src: *const u8, mut len: usize, init_crc: __m128i, mut first: i32) -> usize {
            let zmm_initial: __m512i = _mm512_zextsi128_si512(init_crc);
            let (mut zmm_t0, mut zmm_t1, mut zmm_t2, mut zmm_t3): (__m512i, __m512i, __m512i, __m512i);
            let (mut zmm_crc0, mut zmm_crc1, mut zmm_crc2, mut zmm_crc3): (__m512i, __m512i, __m512i, __m512i);
            let (mut z0, mut z1, mut z2, mut z3): (__m512i, __m512i, __m512i, __m512i);
            let len_tmp: usize = len;
            let zmm_fold4: __m512i = _mm512_set4_epi32(
                0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);
            let zmm_fold16: __m512i = _mm512_set4_epi32(
                0x00000001, 0x1542778a, 0x00000001, 0x322d1430);

            // zmm register init
            zmm_crc0 = _mm512_setzero_si512();
            zmm_t0 = _mm512_loadu_si512(src as *const __m512i);
            if !COPY {
                XOR_INITIAL512!(zmm_t0, zmm_initial, first);
            }
            zmm_crc1 = _mm512_loadu_si512((src as *const __m512i).add(1));
            zmm_crc2 = _mm512_loadu_si512((src as *const __m512i).add(2));
            zmm_crc3 = _mm512_loadu_si512((src as *const __m512i).add(3));

            /* already have intermediate CRC in xmm registers
                * fold4 with 4 xmm_crc to get zmm_crc0
            */
            zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc0, 0);
            zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc1, 1);
            zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc2, 2);
            zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc3, 3);
            z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
            zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
            zmm_crc0 = _mm512_ternarylogic_epi32(zmm_crc0, z0, zmm_t0, 0x96);

            if COPY {
                _mm512_storeu_si512(dst as *mut __m512i, zmm_t0);
                _mm512_storeu_si512((dst as *mut __m512i).add(1), zmm_crc1);
                _mm512_storeu_si512((dst as *mut __m512i).add(2), zmm_crc2);
                _mm512_storeu_si512((dst as *mut __m512i).add(3), zmm_crc3);
                dst = dst.add(256);
            }
            len -= 256;
            src = src.add(256);

            // fold-16 loops
            while len >= 256 {
                zmm_t0 = _mm512_loadu_si512(src as *const __m512i);
                zmm_t1 = _mm512_loadu_si512((src as *const __m512i).add(1));
                zmm_t2 = _mm512_loadu_si512((src as *const __m512i).add(2));
                zmm_t3 = _mm512_loadu_si512((src as *const __m512i).add(3));

                z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold16, 0x01);
                z1 = _mm512_clmulepi64_epi128(zmm_crc1, zmm_fold16, 0x01);
                z2 = _mm512_clmulepi64_epi128(zmm_crc2, zmm_fold16, 0x01);
                z3 = _mm512_clmulepi64_epi128(zmm_crc3, zmm_fold16, 0x01);

                zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold16, 0x10);
                zmm_crc1 = _mm512_clmulepi64_epi128(zmm_crc1, zmm_fold16, 0x10);
                zmm_crc2 = _mm512_clmulepi64_epi128(zmm_crc2, zmm_fold16, 0x10);
                zmm_crc3 = _mm512_clmulepi64_epi128(zmm_crc3, zmm_fold16, 0x10);

                zmm_crc0 = _mm512_ternarylogic_epi32(zmm_crc0, z0, zmm_t0, 0x96);
                zmm_crc1 = _mm512_ternarylogic_epi32(zmm_crc1, z1, zmm_t1, 0x96);
                zmm_crc2 = _mm512_ternarylogic_epi32(zmm_crc2, z2, zmm_t2, 0x96);
                zmm_crc3 = _mm512_ternarylogic_epi32(zmm_crc3, z3, zmm_t3, 0x96);

                if COPY {
                    _mm512_storeu_si512(dst as *mut __m512i, zmm_t0);
                    _mm512_storeu_si512((dst as *mut __m512i).add(1), zmm_t1);
                    _mm512_storeu_si512((dst as *mut __m512i).add(2), zmm_t2);
                    _mm512_storeu_si512((dst as *mut __m512i).add(3), zmm_t3);
                    dst = dst.add(256);
                }
                len -= 256;
                src = src.add(256);
            }
            // zmm_crc[0,1,2,3] -> zmm_crc0
            z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
            zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
            zmm_crc0 = _mm512_ternarylogic_epi32(zmm_crc0, z0, zmm_crc1, 0x96);

            z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
            zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
            zmm_crc0 = _mm512_ternarylogic_epi32(zmm_crc0, z0, zmm_crc2, 0x96);

            z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
            zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
            zmm_crc0 = _mm512_ternarylogic_epi32(zmm_crc0, z0, zmm_crc3, 0x96);

            // zmm_crc0 -> xmm_crc[0, 1, 2, 3]
            *xmm_crc0 = _mm512_extracti32x4_epi32(zmm_crc0, 0);
            *xmm_crc1 = _mm512_extracti32x4_epi32(zmm_crc0, 1);
            *xmm_crc2 = _mm512_extracti32x4_epi32(zmm_crc0, 2);
            *xmm_crc3 = _mm512_extracti32x4_epi32(zmm_crc0, 3);

            len_tmp - len  // return n bytes processed
        }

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
        unsafe fn crc32_small(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
            let mut c: u32 = !crc & 0xffffffff;

            while len != 0 {
                len -= 1;
                CRC_DO1!(c, buf);
            }

            c ^ 0xffffffff
        }

        #[inline]
        unsafe fn crc32_small_copy(crc: u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize) -> u32 {
            let mut c: u32 = !crc & 0xffffffff;

            while len != 0 {
                len -= 1;
                *dst = *buf;
                dst = dst.add(1);
                CRC_DO1!(c, buf);
            }

            c ^ 0xffffffff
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

        #[inline]
        $(#[$target])*
        unsafe fn crc32_fold_reset(crc: *mut crc32_fold) -> u32 {
            let xmm_crc0: __m128i = _mm_cvtsi32_si128(0x9db42487_u32 as i32);
            let xmm_zero: __m128i = _mm_setzero_si128();
            crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, &xmm_crc0, &xmm_zero, &xmm_zero, &xmm_zero);
            0
        }

        #[inline]
        $(#[$target])*
        unsafe fn crc32_fold_final(crc: *mut crc32_fold) -> u32 {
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
        $(#[$target])*
        unsafe fn crc32_fold_copy<const COPY: bool>(crc: *mut crc32_fold, mut dst: *mut u8, mut src: *const u8, mut len: usize, init_crc: u32) {
            let algn_diff: usize;
            let (mut xmm_t0, mut xmm_t1, mut xmm_t2, mut xmm_t3): (__m128i, __m128i, __m128i, __m128i);
            let (mut xmm_crc0, mut xmm_crc1, mut xmm_crc2, mut xmm_crc3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
            let mut xmm_crc_part: __m128i = _mm_setzero_si128();
            let mut partial_buf = aligned16([0 as c_uchar; 16]);
            let xmm_initial: __m128i = _mm_cvtsi32_si128(init_crc as i32);
            let mut first: i32 = (init_crc != 0) as i32;

            if !COPY {
                /* The CRC functions don't call this for input < 16, as a minimum of 16 bytes of input is needed
                 * for the aligning load that occurs.  If there's an initial CRC, to carry it forward through
                 * the folded CRC there must be 16 - src % 16 + 16 bytes available, which by definition can be
                 * up to 15 bytes + one full vector load. */
                Assert!(len >= 16 || first == 0, c"Insufficient data for initial CRC");
            }
            crc32_fold_load(&raw const (*crc).fold as *const __m128i, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

            'partial: {
                if len < 16 {
                    if len == 0 {
                        return;
                    }

                    copy_nonoverlapping(src, &raw mut partial_buf.0 as *mut c_uchar, len);
                    xmm_crc_part = _mm_load_si128(&raw const partial_buf.0 as *const __m128i);
                    if COPY {
                        copy_nonoverlapping(&raw const partial_buf.0 as *const c_uchar, dst, len);
                    }
                    break 'partial;
                }

                algn_diff = (16 - (src as usize & 0xF)) & 0xF;
                if algn_diff != 0 {
                    xmm_crc_part = _mm_loadu_si128(src as *const __m128i);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_crc_part);
                        dst = dst.add(algn_diff);
                    } else {
                        XOR_INITIAL128!(xmm_crc_part, xmm_initial, first);

                        if algn_diff < 4 && init_crc != 0 {
                            xmm_t0 = xmm_crc_part;
                            if len >= 32 {
                                xmm_crc_part = _mm_loadu_si128((src as *const __m128i).add(1));
                                fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
                            } else {
                                copy_nonoverlapping(src.add(16), &raw mut partial_buf.0 as *mut c_uchar, len - 16);
                                xmm_crc_part = _mm_load_si128(&raw const partial_buf.0 as *const __m128i);
                                fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
                                src = src.add(16);
                                len -= 16;
                                if COPY {
                                    dst = dst.sub(algn_diff);
                                }
                                break 'partial;
                            }

                            src = src.add(16);
                            len -= 16;
                        }
                    }

                    partial_fold(algn_diff, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);

                    src = src.add(algn_diff);
                    len -= algn_diff;
                }

                #[cfg($X86_VPCLMULQDQ)]
                if len >= 256 {
                    let n: usize;
                    if COPY {
                        n = fold_16::<true>(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, dst, src, len, xmm_initial, first);
                        dst = dst.add(n);
                    } else {
                        n = fold_16::<false>(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, dst, src, len, xmm_initial, first);
                        first = 0;
                    }
                    len -= n;
                    src = src.add(n);
                }

                /* Implement Chorba algorithm from https://arxiv.org/abs/2412.16398
                 * We interleave the PCLMUL-base folds with 8x scaled generator
                 * polynomial copies; we read 8x QWORDS and then XOR them into
                 * the stream at the following offsets: 6, 9, 10, 16, 20, 22,
                 * 24, 25, 27, 28, 30, 31, 32 - this is detailed in the paper
                 * as "generator_64_bits_unrolled_8" */
                while (!COPY || cfg!(any($X86_VPCLMULQDQ, target_feature = "avx512vl"))) && len >= 512 + 64 + 16 * 8 {
                    #[allow(unused_mut)]
                    let mut chorba8: __m128i = _mm_load_si128(src as *const __m128i);
                    let chorba7: __m128i = _mm_load_si128((src as *const __m128i).add(1));
                    let chorba6: __m128i = _mm_load_si128((src as *const __m128i).add(2));
                    let chorba5: __m128i = _mm_load_si128((src as *const __m128i).add(3));
                    let chorba4: __m128i = _mm_load_si128((src as *const __m128i).add(4));
                    let chorba3: __m128i = _mm_load_si128((src as *const __m128i).add(5));
                    let mut chorba2: __m128i = _mm_load_si128((src as *const __m128i).add(6));
                    let mut chorba1: __m128i = _mm_load_si128((src as *const __m128i).add(7));
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, chorba8);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), chorba7);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), chorba6);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), chorba5);
                        _mm_storeu_si128((dst as *mut __m128i).add(4), chorba4);
                        _mm_storeu_si128((dst as *mut __m128i).add(5), chorba3);
                        _mm_storeu_si128((dst as *mut __m128i).add(6), chorba2);
                        _mm_storeu_si128((dst as *mut __m128i).add(7), chorba1);
                        dst = dst.add(16 * 8);
                    } else {
                        XOR_INITIAL128!(chorba8, xmm_initial, first);
                    }
                    chorba2 = _mm_xor_si128(chorba2, chorba8);
                    chorba1 = _mm_xor_si128(chorba1, chorba7);
                    src = src.add(16 * 8);
                    len -= 16 * 8;

                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(2));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(3));

                    fold_12(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }
                    xmm_t0 = _mm_xor_si128(xmm_t0, chorba6);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(xmm_t1, chorba5), chorba8);
                    xmm_t2 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t2, chorba4), chorba8), chorba7);
                    xmm_t3 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t3, chorba3), chorba7), chorba6);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    xmm_t0 = _mm_load_si128((src as *const __m128i).add(4));
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(5));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(6));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(7));

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }

                    xmm_t0 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t0, chorba2), chorba6), chorba5);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t1, chorba1), chorba4), chorba5);
                    xmm_t2 = _mm_xor_si128(_mm_xor_si128(xmm_t2, chorba3), chorba4);
                    xmm_t3 = _mm_xor_si128(_mm_xor_si128(xmm_t3, chorba2), chorba3);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    xmm_t0 = _mm_load_si128((src as *const __m128i).add(8));
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(9));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(10));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(11));

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }

                    xmm_t0 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t0, chorba1), chorba2), chorba8);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(xmm_t1, chorba1), chorba7);
                    xmm_t2 = _mm_xor_si128(xmm_t2, chorba6);
                    xmm_t3 = _mm_xor_si128(xmm_t3, chorba5);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    xmm_t0 = _mm_load_si128((src as *const __m128i).add(12));
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(13));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(14));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(15));

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }

                    xmm_t0 = _mm_xor_si128(_mm_xor_si128(xmm_t0, chorba4), chorba8);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t1, chorba3), chorba8), chorba7);
                    xmm_t2 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t2, chorba2), chorba8), chorba7), chorba6);
                    xmm_t3 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t3, chorba1), chorba7), chorba6), chorba5);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    xmm_t0 = _mm_load_si128((src as *const __m128i).add(16));
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(17));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(18));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(19));

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }

                    xmm_t0 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t0, chorba4), chorba8), chorba6), chorba5);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t1, chorba3), chorba4), chorba8), chorba7), chorba5);
                    xmm_t2 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t2, chorba2), chorba3), chorba4), chorba7), chorba6);
                    xmm_t3 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t3, chorba1), chorba2), chorba3), chorba8), chorba6), chorba5);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    xmm_t0 = _mm_load_si128((src as *const __m128i).add(20));
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(21));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(22));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(23));

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }

                    xmm_t0 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t0, chorba1), chorba2), chorba4), chorba8), chorba7), chorba5);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t1, chorba1), chorba3), chorba4), chorba7), chorba6);
                    xmm_t2 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t2, chorba2), chorba3), chorba8), chorba6), chorba5);
                    xmm_t3 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t3, chorba1), chorba2), chorba4), chorba8), chorba7), chorba5);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    xmm_t0 = _mm_load_si128((src as *const __m128i).add(24));
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(25));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(26));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(27));

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }
                    xmm_t0 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t0, chorba1), chorba3), chorba4), chorba8), chorba7), chorba6);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t1, chorba2), chorba3), chorba7), chorba6), chorba5);
                    xmm_t2 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t2, chorba1), chorba2), chorba4), chorba6), chorba5);
                    xmm_t3 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t3, chorba1), chorba3), chorba4), chorba5);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    xmm_t0 = _mm_load_si128((src as *const __m128i).add(28));
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(29));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(30));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(31));

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    }
                    xmm_t0 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t0, chorba2), chorba3), chorba4);
                    xmm_t1 = _mm_xor_si128(_mm_xor_si128(_mm_xor_si128(xmm_t1, chorba1), chorba2), chorba3);
                    xmm_t2 = _mm_xor_si128(_mm_xor_si128(xmm_t2, chorba1), chorba2);
                    xmm_t3 = _mm_xor_si128(xmm_t3, chorba1);
                    xmm_crc0 = _mm_xor_si128(xmm_t0, xmm_crc0);
                    xmm_crc1 = _mm_xor_si128(xmm_t1, xmm_crc1);
                    xmm_crc2 = _mm_xor_si128(xmm_t2, xmm_crc2);
                    xmm_crc3 = _mm_xor_si128(xmm_t3, xmm_crc3);

                    len -= 512;
                    src = src.add(512);
                }

                while len >= 64 {
                    len -= 64;
                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(2));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(3));
                    src = src.add(64);

                    fold_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                        dst = dst.add(64);
                    } else {
                        XOR_INITIAL128!(xmm_t0, xmm_initial, first);
                    }

                    xmm_crc0 = _mm_xor_si128(xmm_crc0, xmm_t0);
                    xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t1);
                    xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t2);
                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t3);
                }

                /*
                 * len = num bytes left - 64
                 */
                if len >= 48 {
                    len -= 48;

                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(2));
                    src = src.add(48);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                        dst = dst.add(48);
                    } else {
                        XOR_INITIAL128!(xmm_t0, xmm_initial, first);
                    }
                    fold_3(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                    xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t0);
                    xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t1);
                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t2);
                } else if len >= 32 {
                    len -= 32;

                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                    src = src.add(32);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                        dst = dst.add(32);
                    } else {
                        XOR_INITIAL128!(xmm_t0, xmm_initial, first);
                    }
                    fold_2(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                    xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t0);
                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t1);
                } else if len >= 16 {
                    len -= 16;
                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    src = src.add(16);
                    if COPY {
                        _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                        dst = dst.add(16);
                    } else {
                        XOR_INITIAL128!(xmm_t0, xmm_initial, first);
                    }
                    fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
                }
            }

            if len != 0 {
                copy_nonoverlapping(src, &raw mut xmm_crc_part as *mut u8, len);
                if COPY {
                    _mm_storeu_si128(&raw mut partial_buf.0 as *mut __m128i, xmm_crc_part);
                    copy_nonoverlapping(&raw const partial_buf.0 as *const c_uchar, dst, len);
                }
                partial_fold(len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);
            }

            crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, &xmm_crc0, &xmm_crc1, &xmm_crc2, &xmm_crc3);
        }
    };
}
pub(crate) use crc32_fold_pclmulqdq_tpl;
