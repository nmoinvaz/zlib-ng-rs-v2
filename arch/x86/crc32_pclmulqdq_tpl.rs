/* crc32_pclmulqdq_tpl.rs -- Compute the CRC32 using a parallelized folding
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

/* The first argument is a dollar sign. The second says whether the module also folds with VPCLMULQDQ,
 * the third whether its functions have AVX-512. */
macro_rules! crc32_pclmulqdq_tpl {
    ($d:tt, $X86_VPCLMULQDQ:tt, $AVX512:tt, [$(#[$target:meta])*]) => {
        use crate::crc32_p::crc32_copy_small;
        #[cfg(target_arch = "x86")]
        use core::arch::x86::*;
        #[cfg(target_arch = "x86_64")]
        use core::arch::x86_64::*;
        #[cfg(not(any($AVX512, all(target_feature = "avx512bw", target_feature = "avx512vl"))))]
        use core::ptr::copy_nonoverlapping;

        /* 512-bit VPCLMULQDQ path requires AVX-512F */
        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f")))]
        macro_rules! z512_xor3_epi64 {
            ($d a:expr, $d b:expr, $d c:expr) => {
                _mm512_ternarylogic_epi64::<0x96>($d a, $d b, $d c)
            };
        }
        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f"), any($AVX512, target_feature = "avx512dq")))]
        macro_rules! z512_inserti64x2 {
            ($d a:expr, $d b:expr, $d imm:expr) => {
                _mm512_inserti64x2::<$d imm>($d a, $d b)
            };
        }
        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f"), not(any($AVX512, target_feature = "avx512dq"))))]
        macro_rules! z512_inserti64x2 {
            ($d a:expr, $d b:expr, $d imm:expr) => {
                _mm512_inserti32x4::<$d imm>($d a, $d b)
            };
        }
        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f"), any($AVX512, target_feature = "avx512dq")))]
        macro_rules! z512_extracti64x2 {
            ($d a:expr, $d imm:expr) => {
                _mm512_extracti64x2_epi64::<$d imm>($d a)
            };
        }
        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f"), not(any($AVX512, target_feature = "avx512dq"))))]
        macro_rules! z512_extracti64x2 {
            ($d a:expr, $d imm:expr) => {
                _mm512_extracti32x4_epi32::<$d imm>($d a)
            };
        }
        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, all(target_feature = "avx512f", target_feature = "avx512vl"))))]
        macro_rules! z128_xor3_epi64 {
            ($d a:expr, $d b:expr, $d c:expr) => {
                _mm_ternarylogic_epi64::<0x96>($d a, $d b, $d c)
            };
        }

        /* 256-bit VPCLMULQDQ macros (doesn't require AVX-512) */
        #[cfg(all($X86_VPCLMULQDQ, not(any($AVX512, target_feature = "avx512f"))))]
        macro_rules! z256_xor3_epi64 {
            ($d a:expr, $d b:expr, $d c:expr) => {
                _mm256_xor_si256(_mm256_xor_si256($d a, $d b), $d c)
            };
        }

        #[cfg(not(all($X86_VPCLMULQDQ, any($AVX512, all(target_feature = "avx512f", target_feature = "avx512vl")))))]
        macro_rules! z128_xor3_epi64 {
            ($d a:expr, $d b:expr, $d c:expr) => {
                _mm_xor_si128(_mm_xor_si128($d a, $d b), $d c)
            };
        }

        #[inline]
        $(#[$target])*
        unsafe fn fold_state_1(
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
            xmm_fold4: __m128i,
        ) {
            let x_low: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
            let x_high: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc0, xmm_fold4);

            *xmm_crc0 = *xmm_crc1;
            *xmm_crc1 = *xmm_crc2;
            *xmm_crc2 = *xmm_crc3;
            *xmm_crc3 = _mm_xor_si128(x_low, x_high);
        }

        #[inline]
        $(#[$target])*
        unsafe fn fold_state_2(
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
            xmm_fold4: __m128i,
        ) {
            let x_low0: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
            let x_high0: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc0, xmm_fold4);
            let x_low1: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold4);
            let x_high1: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc1, xmm_fold4);

            *xmm_crc0 = *xmm_crc2;
            *xmm_crc1 = *xmm_crc3;
            *xmm_crc2 = _mm_xor_si128(x_low0, x_high0);
            *xmm_crc3 = _mm_xor_si128(x_low1, x_high1);
        }

        #[inline]
        $(#[$target])*
        unsafe fn fold_state_3(
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
            xmm_fold4: __m128i,
        ) {
            let x_low0: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
            let x_high0: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc0, xmm_fold4);
            let x_low1: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold4);
            let x_high1: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc1, xmm_fold4);
            let x_low2: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc2, xmm_fold4);
            let x_high2: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc2, xmm_fold4);

            *xmm_crc0 = *xmm_crc3;
            *xmm_crc1 = _mm_xor_si128(x_low0, x_high0);
            *xmm_crc2 = _mm_xor_si128(x_low1, x_high1);
            *xmm_crc3 = _mm_xor_si128(x_low2, x_high2);
        }

        #[inline]
        $(#[$target])*
        unsafe fn fold_state_4(
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
            xmm_fold4: __m128i,
        ) {
            let x_low0: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold4);
            let x_high0: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc0, xmm_fold4);
            let x_low1: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold4);
            let x_high1: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc1, xmm_fold4);
            let x_low2: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc2, xmm_fold4);
            let x_high2: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc2, xmm_fold4);
            let x_low3: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc3, xmm_fold4);
            let x_high3: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc3, xmm_fold4);

            *xmm_crc0 = _mm_xor_si128(x_low0, x_high0);
            *xmm_crc1 = _mm_xor_si128(x_low1, x_high1);
            *xmm_crc2 = _mm_xor_si128(x_low2, x_high2);
            *xmm_crc3 = _mm_xor_si128(x_low3, x_high3);
        }

        #[inline]
        $(#[$target])*
        unsafe fn fold_state_12(
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
        ) {
            let xmm_fold12: __m128i = _mm_set_epi64x(0x596C8D81, 0xF5E48C85);
            let x_low0: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc0, xmm_fold12);
            let x_high0: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc0, xmm_fold12);
            let x_low1: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc1, xmm_fold12);
            let x_high1: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc1, xmm_fold12);
            let x_low2: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc2, xmm_fold12);
            let x_high2: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc2, xmm_fold12);
            let x_low3: __m128i = _mm_clmulepi64_si128::<0x01>(*xmm_crc3, xmm_fold12);
            let x_high3: __m128i = _mm_clmulepi64_si128::<0x10>(*xmm_crc3, xmm_fold12);

            *xmm_crc0 = _mm_xor_si128(x_low0, x_high0);
            *xmm_crc1 = _mm_xor_si128(x_low1, x_high1);
            *xmm_crc2 = _mm_xor_si128(x_low2, x_high2);
            *xmm_crc3 = _mm_xor_si128(x_low3, x_high3);
        }

        /* 512-bit fold function requires AVX-512F */
        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f")))]
        #[inline]
        $(#[$target])*
        unsafe fn fold_state_16(zmm_crc0: &mut __m512i, zmm_crc1: &mut __m512i, zmm_crc2: &mut __m512i, zmm_crc3: &mut __m512i,
            zmm_t0: __m512i, zmm_t1: __m512i, zmm_t2: __m512i, zmm_t3: __m512i, zmm_fold16: __m512i) {
            let z_low0: __m512i = _mm512_clmulepi64_epi128(*zmm_crc0, zmm_fold16, 0x01);
            let z_high0: __m512i = _mm512_clmulepi64_epi128(*zmm_crc0, zmm_fold16, 0x10);
            let z_low1: __m512i = _mm512_clmulepi64_epi128(*zmm_crc1, zmm_fold16, 0x01);
            let z_high1: __m512i = _mm512_clmulepi64_epi128(*zmm_crc1, zmm_fold16, 0x10);
            let z_low2: __m512i = _mm512_clmulepi64_epi128(*zmm_crc2, zmm_fold16, 0x01);
            let z_high2: __m512i = _mm512_clmulepi64_epi128(*zmm_crc2, zmm_fold16, 0x10);
            let z_low3: __m512i = _mm512_clmulepi64_epi128(*zmm_crc3, zmm_fold16, 0x01);
            let z_high3: __m512i = _mm512_clmulepi64_epi128(*zmm_crc3, zmm_fold16, 0x10);

            *zmm_crc0 = z512_xor3_epi64!(z_low0, z_high0, zmm_t0);
            *zmm_crc1 = z512_xor3_epi64!(z_low1, z_high1, zmm_t1);
            *zmm_crc2 = z512_xor3_epi64!(z_low2, z_high2, zmm_t2);
            *zmm_crc3 = z512_xor3_epi64!(z_low3, z_high3, zmm_t3);
        }

        #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f")))]
        #[inline]
        $(#[$target])*
        unsafe fn fold_block_16<const COPY: bool>(
            src: &mut *const u8,
            dst: &mut *mut u8,
            len: &mut usize,
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
        ) {
            *len -= 256;

            let (mut zmm_crc0, mut zmm_crc1, mut zmm_crc2, mut zmm_crc3): (__m512i, __m512i, __m512i, __m512i);
            let (mut zmm_t0, mut zmm_t1, mut zmm_t2, mut zmm_t3): (__m512i, __m512i, __m512i, __m512i);
            let (mut z_low0, mut z_high0): (__m512i, __m512i);
            let zmm_fold4: __m512i = _mm512_set4_epi32(0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);
            let zmm_fold16: __m512i = _mm512_set4_epi32(0x00000001, 0x1542778a, 0x00000001, 0x322d1430);

            zmm_crc0 = _mm512_loadu_si512(*src as *const __m512i);
            zmm_crc1 = _mm512_loadu_si512((*src as *const __m512i).add(1));
            zmm_crc2 = _mm512_loadu_si512((*src as *const __m512i).add(2));
            zmm_crc3 = _mm512_loadu_si512((*src as *const __m512i).add(3));
            *src = (*src).add(256);
            if COPY {
                _mm512_storeu_si512(*dst as *mut __m512i, zmm_crc0);
                _mm512_storeu_si512((*dst as *mut __m512i).add(1), zmm_crc1);
                _mm512_storeu_si512((*dst as *mut __m512i).add(2), zmm_crc2);
                _mm512_storeu_si512((*dst as *mut __m512i).add(3), zmm_crc3);
                *dst = (*dst).add(256);
            }

            // Fold existing xmm state into first 64 bytes
            zmm_t0 = _mm512_castsi128_si512(*xmm_crc0);
            zmm_t0 = z512_inserti64x2!(zmm_t0, *xmm_crc1, 1);
            zmm_t0 = z512_inserti64x2!(zmm_t0, *xmm_crc2, 2);
            zmm_t0 = z512_inserti64x2!(zmm_t0, *xmm_crc3, 3);

            z_low0 = _mm512_clmulepi64_epi128(zmm_t0, zmm_fold4, 0x01);
            z_high0 = _mm512_clmulepi64_epi128(zmm_t0, zmm_fold4, 0x10);
            zmm_crc0 = z512_xor3_epi64!(zmm_crc0, z_low0, z_high0);

            while *len >= 256 {
                *len -= 256;
                zmm_t0 = _mm512_loadu_si512(*src as *const __m512i);
                zmm_t1 = _mm512_loadu_si512((*src as *const __m512i).add(1));
                zmm_t2 = _mm512_loadu_si512((*src as *const __m512i).add(2));
                zmm_t3 = _mm512_loadu_si512((*src as *const __m512i).add(3));
                *src = (*src).add(256);

                fold_state_16(&mut zmm_crc0, &mut zmm_crc1, &mut zmm_crc2, &mut zmm_crc3, zmm_t0, zmm_t1, zmm_t2, zmm_t3, zmm_fold16);
                if COPY {
                    _mm512_storeu_si512(*dst as *mut __m512i, zmm_t0);
                    _mm512_storeu_si512((*dst as *mut __m512i).add(1), zmm_t1);
                    _mm512_storeu_si512((*dst as *mut __m512i).add(2), zmm_t2);
                    _mm512_storeu_si512((*dst as *mut __m512i).add(3), zmm_t3);
                    *dst = (*dst).add(256);
                }
            }

            // zmm_crc[0,1,2,3] -> zmm_crc0
            z_low0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
            z_high0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
            zmm_crc0 = z512_xor3_epi64!(z_low0, z_high0, zmm_crc1);

            z_low0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
            z_high0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
            zmm_crc0 = z512_xor3_epi64!(z_low0, z_high0, zmm_crc2);

            z_low0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
            z_high0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
            zmm_crc0 = z512_xor3_epi64!(z_low0, z_high0, zmm_crc3);

            // zmm_crc0 -> xmm_crc[0, 1, 2, 3]
            *xmm_crc0 = z512_extracti64x2!(zmm_crc0, 0);
            *xmm_crc1 = z512_extracti64x2!(zmm_crc0, 1);
            *xmm_crc2 = z512_extracti64x2!(zmm_crc0, 2);
            *xmm_crc3 = z512_extracti64x2!(zmm_crc0, 3);
        }
        /* 256-bit fold function for VPCLMULQDQ without AVX-512 */
        #[cfg(all($X86_VPCLMULQDQ, not(any($AVX512, target_feature = "avx512f"))))]
        #[inline]
        $(#[$target])*
        unsafe fn fold_state_8(ymm_crc0: &mut __m256i, ymm_crc1: &mut __m256i, ymm_crc2: &mut __m256i, ymm_crc3: &mut __m256i,
            ymm_t0: __m256i, ymm_t1: __m256i, ymm_t2: __m256i, ymm_t3: __m256i, ymm_fold8: __m256i) {
            let y_low0: __m256i = _mm256_clmulepi64_epi128(*ymm_crc0, ymm_fold8, 0x01);
            let y_high0: __m256i = _mm256_clmulepi64_epi128(*ymm_crc0, ymm_fold8, 0x10);
            let y_low1: __m256i = _mm256_clmulepi64_epi128(*ymm_crc1, ymm_fold8, 0x01);
            let y_high1: __m256i = _mm256_clmulepi64_epi128(*ymm_crc1, ymm_fold8, 0x10);
            let y_low2: __m256i = _mm256_clmulepi64_epi128(*ymm_crc2, ymm_fold8, 0x01);
            let y_high2: __m256i = _mm256_clmulepi64_epi128(*ymm_crc2, ymm_fold8, 0x10);
            let y_low3: __m256i = _mm256_clmulepi64_epi128(*ymm_crc3, ymm_fold8, 0x01);
            let y_high3: __m256i = _mm256_clmulepi64_epi128(*ymm_crc3, ymm_fold8, 0x10);

            *ymm_crc0 = z256_xor3_epi64!(y_low0, y_high0, ymm_t0);
            *ymm_crc1 = z256_xor3_epi64!(y_low1, y_high1, ymm_t1);
            *ymm_crc2 = z256_xor3_epi64!(y_low2, y_high2, ymm_t2);
            *ymm_crc3 = z256_xor3_epi64!(y_low3, y_high3, ymm_t3);
        }

        #[cfg(all($X86_VPCLMULQDQ, not(any($AVX512, target_feature = "avx512f"))))]
        #[inline]
        $(#[$target])*
        unsafe fn fold_block_8<const COPY: bool>(
            src: &mut *const u8,
            dst: &mut *mut u8,
            len: &mut usize,
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
            xmm_fold4: __m128i,
        ) {
            *len -= 128;

            let (mut ymm_crc0, mut ymm_crc1, mut ymm_crc2, mut ymm_crc3): (__m256i, __m256i, __m256i, __m256i);
            let (mut ymm_t0, mut ymm_t1, mut ymm_t2, mut ymm_t3): (__m256i, __m256i, __m256i, __m256i);
            let (mut y_low0, mut y_high0): (__m256i, __m256i);
            let ymm_fold4: __m256i = _mm256_set_epi32(
                0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32,
                0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);
            let ymm_fold8: __m256i = _mm256_set_epi32(
                0x00000001, 0xe88ef372_u32 as i32, 0x00000001, 0x4a7fe880,
                0x00000001, 0xe88ef372_u32 as i32, 0x00000001, 0x4a7fe880);

            ymm_crc0 = _mm256_loadu_si256(*src as *const __m256i);
            ymm_crc1 = _mm256_loadu_si256((*src as *const __m256i).add(1));
            ymm_crc2 = _mm256_loadu_si256((*src as *const __m256i).add(2));
            ymm_crc3 = _mm256_loadu_si256((*src as *const __m256i).add(3));
            *src = (*src).add(128);
            if COPY {
                _mm256_storeu_si256(*dst as *mut __m256i, ymm_crc0);
                _mm256_storeu_si256((*dst as *mut __m256i).add(1), ymm_crc1);
                _mm256_storeu_si256((*dst as *mut __m256i).add(2), ymm_crc2);
                _mm256_storeu_si256((*dst as *mut __m256i).add(3), ymm_crc3);
                *dst = (*dst).add(128);
            }

            // Fold existing xmm state into first 32 bytes
            ymm_t0 = _mm256_castsi128_si256(*xmm_crc0);
            ymm_t0 = _mm256_inserti128_si256(ymm_t0, *xmm_crc1, 1);

            y_low0 = _mm256_clmulepi64_epi128(ymm_t0, ymm_fold4, 0x01);
            y_high0 = _mm256_clmulepi64_epi128(ymm_t0, ymm_fold4, 0x10);
            ymm_crc0 = z256_xor3_epi64!(ymm_crc0, y_low0, y_high0);

            ymm_t0 = _mm256_castsi128_si256(*xmm_crc2);
            ymm_t0 = _mm256_inserti128_si256(ymm_t0, *xmm_crc3, 1);

            y_low0 = _mm256_clmulepi64_epi128(ymm_t0, ymm_fold4, 0x01);
            y_high0 = _mm256_clmulepi64_epi128(ymm_t0, ymm_fold4, 0x10);
            ymm_crc1 = z256_xor3_epi64!(ymm_crc1, y_low0, y_high0);

            while *len >= 128 {
                *len -= 128;
                ymm_t0 = _mm256_loadu_si256(*src as *const __m256i);
                ymm_t1 = _mm256_loadu_si256((*src as *const __m256i).add(1));
                ymm_t2 = _mm256_loadu_si256((*src as *const __m256i).add(2));
                ymm_t3 = _mm256_loadu_si256((*src as *const __m256i).add(3));
                *src = (*src).add(128);

                fold_state_8(&mut ymm_crc0, &mut ymm_crc1, &mut ymm_crc2, &mut ymm_crc3, ymm_t0, ymm_t1, ymm_t2, ymm_t3, ymm_fold8);
                if COPY {
                    _mm256_storeu_si256(*dst as *mut __m256i, ymm_t0);
                    _mm256_storeu_si256((*dst as *mut __m256i).add(1), ymm_t1);
                    _mm256_storeu_si256((*dst as *mut __m256i).add(2), ymm_t2);
                    _mm256_storeu_si256((*dst as *mut __m256i).add(3), ymm_t3);
                    *dst = (*dst).add(128);
                }
            }

            // Extract 8 x 128-bit lanes from 4 x 256-bit registers
            let xmm_a0: __m128i = _mm256_castsi256_si128(ymm_crc0);
            let xmm_a1: __m128i = _mm256_extracti128_si256(ymm_crc0, 1);
            let xmm_a2: __m128i = _mm256_castsi256_si128(ymm_crc1);
            let xmm_a3: __m128i = _mm256_extracti128_si256(ymm_crc1, 1);
            let xmm_a4: __m128i = _mm256_castsi256_si128(ymm_crc2);
            let xmm_a5: __m128i = _mm256_extracti128_si256(ymm_crc2, 1);
            let xmm_a6: __m128i = _mm256_castsi256_si128(ymm_crc3);
            let xmm_a7: __m128i = _mm256_extracti128_si256(ymm_crc3, 1);

            // Fold 8 -> 4 using xmm_fold4 (fold by 64 bytes = gap between lane N and lane N+4)
            let (mut x_low, mut x_high): (__m128i, __m128i);
            x_low = _mm_clmulepi64_si128::<0x01>(xmm_a0, xmm_fold4);
            x_high = _mm_clmulepi64_si128::<0x10>(xmm_a0, xmm_fold4);
            *xmm_crc0 = z128_xor3_epi64!(x_low, x_high, xmm_a4);

            x_low = _mm_clmulepi64_si128::<0x01>(xmm_a1, xmm_fold4);
            x_high = _mm_clmulepi64_si128::<0x10>(xmm_a1, xmm_fold4);
            *xmm_crc1 = z128_xor3_epi64!(x_low, x_high, xmm_a5);

            x_low = _mm_clmulepi64_si128::<0x01>(xmm_a2, xmm_fold4);
            x_high = _mm_clmulepi64_si128::<0x10>(xmm_a2, xmm_fold4);
            *xmm_crc2 = z128_xor3_epi64!(x_low, x_high, xmm_a6);

            x_low = _mm_clmulepi64_si128::<0x01>(xmm_a3, xmm_fold4);
            x_high = _mm_clmulepi64_si128::<0x10>(xmm_a3, xmm_fold4);
            *xmm_crc3 = z128_xor3_epi64!(x_low, x_high, xmm_a7);
        }

        /* Chorba folding algorithm implemented from https://arxiv.org/abs/2412.16398
         * We interleave the PCLMUL-based folds with 8x scaled generator polynomial copies; we read
         * 8x QWORDS and then XOR them into the stream at the following offsets: 6, 9, 10, 16, 20, 22,
         * 24, 25, 27, 28, 30, 31, 32 - this is detailed in the paper as "generator_64_bits_unrolled_8" */
        #[cfg(not($X86_VPCLMULQDQ))]
        #[inline]
        $(#[$target])*
        unsafe fn fold_block_chorba<const COPY: bool>(
            src: &mut *const u8,
            dst: &mut *mut u8,
            len: &mut usize,
            xmm_crc0: &mut __m128i,
            xmm_crc1: &mut __m128i,
            xmm_crc2: &mut __m128i,
            xmm_crc3: &mut __m128i,
            xmm_fold4: __m128i,
        ) {
            let (mut xmm_t0, mut xmm_t1, mut xmm_t2, mut xmm_t3): (__m128i, __m128i, __m128i, __m128i);

            /* Without AVX-512VL only the variant that does not copy gains from Chorba */
            if COPY && !cfg!(target_feature = "avx512vl") {
                return;
            }
            while *len >= 512 + 64 + (16 * 8) {
            let chorba8: __m128i = _mm_load_si128(*src as *const __m128i);
            let chorba7: __m128i = _mm_load_si128((*src as *const __m128i).add(1));
            let chorba6: __m128i = _mm_load_si128((*src as *const __m128i).add(2));
            let chorba5: __m128i = _mm_load_si128((*src as *const __m128i).add(3));
            let chorba4: __m128i = _mm_load_si128((*src as *const __m128i).add(4));
            let chorba3: __m128i = _mm_load_si128((*src as *const __m128i).add(5));
            let mut chorba2: __m128i = _mm_load_si128((*src as *const __m128i).add(6));
            let mut chorba1: __m128i = _mm_load_si128((*src as *const __m128i).add(7));
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, chorba8);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), chorba7);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), chorba6);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), chorba5);
                _mm_storeu_si128((*dst as *mut __m128i).add(4), chorba4);
                _mm_storeu_si128((*dst as *mut __m128i).add(5), chorba3);
                _mm_storeu_si128((*dst as *mut __m128i).add(6), chorba2);
                _mm_storeu_si128((*dst as *mut __m128i).add(7), chorba1);
                *dst = (*dst).add(16 * 8);
            }

            chorba2 = _mm_xor_si128(chorba2, chorba8);
            chorba1 = _mm_xor_si128(chorba1, chorba7);
            *src = (*src).add(16 * 8);
            *len -= 16 * 8;

            xmm_t0 = _mm_load_si128(*src as *const __m128i);
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(1));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(2));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(3));

            fold_state_12(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = z128_xor3_epi64!(xmm_t0, chorba6, *xmm_crc0);
            *xmm_crc1 = _mm_xor_si128(z128_xor3_epi64!(xmm_t1, chorba5, chorba8), *xmm_crc1);
            *xmm_crc2 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t2, chorba4, chorba8), chorba7, *xmm_crc2);
            *xmm_crc3 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t3, chorba3, chorba7), chorba6, *xmm_crc3);

            xmm_t0 = _mm_load_si128((*src as *const __m128i).add(4));
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(5));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(6));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(7));

            fold_state_4(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3, xmm_fold4);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t0, chorba2, chorba6), chorba5, *xmm_crc0);
            *xmm_crc1 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t1, chorba1, chorba4), chorba5, *xmm_crc1);
            *xmm_crc2 = _mm_xor_si128(z128_xor3_epi64!(xmm_t2, chorba3, chorba4), *xmm_crc2);
            *xmm_crc3 = _mm_xor_si128(z128_xor3_epi64!(xmm_t3, chorba2, chorba3), *xmm_crc3);

            xmm_t0 = _mm_load_si128((*src as *const __m128i).add(8));
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(9));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(10));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(11));

            fold_state_4(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3, xmm_fold4);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t0, chorba1, chorba2), chorba8, *xmm_crc0);
            *xmm_crc1 = _mm_xor_si128(z128_xor3_epi64!(xmm_t1, chorba1, chorba7), *xmm_crc1);
            *xmm_crc2 = z128_xor3_epi64!(xmm_t2, chorba6, *xmm_crc2);
            *xmm_crc3 = z128_xor3_epi64!(xmm_t3, chorba5, *xmm_crc3);

            xmm_t0 = _mm_load_si128((*src as *const __m128i).add(12));
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(13));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(14));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(15));

            fold_state_4(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3, xmm_fold4);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = _mm_xor_si128(z128_xor3_epi64!(xmm_t0, chorba4, chorba8), *xmm_crc0);
            *xmm_crc1 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t1, chorba3, chorba8), chorba7, *xmm_crc1);
            *xmm_crc2 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t2, chorba2, chorba8), chorba7, chorba6), *xmm_crc2);
            *xmm_crc3 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t3, chorba1, chorba7), chorba6, chorba5), *xmm_crc3);

            xmm_t0 = _mm_load_si128((*src as *const __m128i).add(16));
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(17));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(18));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(19));

            fold_state_4(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3, xmm_fold4);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t0, chorba4, chorba8), chorba6, chorba5), *xmm_crc0);
            *xmm_crc1 = z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t1, chorba3, chorba4), chorba8, chorba7), chorba5, *xmm_crc1);
            *xmm_crc2 = z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t2, chorba2, chorba3), chorba4, chorba7), chorba6, *xmm_crc2);
            *xmm_crc3 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t3, chorba1, chorba2), chorba3, chorba8), chorba6, chorba5), *xmm_crc3);

            xmm_t0 = _mm_load_si128((*src as *const __m128i).add(20));
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(21));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(22));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(23));

            fold_state_4(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3, xmm_fold4);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t0, chorba1, chorba2), chorba4, chorba8), chorba7, chorba5), *xmm_crc0);
            *xmm_crc1 = z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t1, chorba1, chorba3), chorba4, chorba7), chorba6, *xmm_crc1);
            *xmm_crc2 = z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t2, chorba2, chorba3), chorba8, chorba6), chorba5, *xmm_crc2);
            *xmm_crc3 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t3, chorba1, chorba2), chorba4, chorba8), chorba7, chorba5), *xmm_crc3);

            xmm_t0 = _mm_load_si128((*src as *const __m128i).add(24));
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(25));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(26));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(27));

            fold_state_4(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3, xmm_fold4);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t0, chorba1, chorba3), chorba4, chorba8), chorba7, chorba6), *xmm_crc0);
            *xmm_crc1 = z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t1, chorba2, chorba3), chorba7, chorba6), chorba5, *xmm_crc1);
            *xmm_crc2 = z128_xor3_epi64!(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t2, chorba1, chorba2), chorba4, chorba6), chorba5, *xmm_crc2);
            *xmm_crc3 = _mm_xor_si128(z128_xor3_epi64!(z128_xor3_epi64!(xmm_t3, chorba1, chorba3), chorba4, chorba5), *xmm_crc3);

            xmm_t0 = _mm_load_si128((*src as *const __m128i).add(28));
            xmm_t1 = _mm_load_si128((*src as *const __m128i).add(29));
            xmm_t2 = _mm_load_si128((*src as *const __m128i).add(30));
            xmm_t3 = _mm_load_si128((*src as *const __m128i).add(31));

            fold_state_4(xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3, xmm_fold4);
            if COPY {
                _mm_storeu_si128(*dst as *mut __m128i, xmm_t0);
                _mm_storeu_si128((*dst as *mut __m128i).add(1), xmm_t1);
                _mm_storeu_si128((*dst as *mut __m128i).add(2), xmm_t2);
                _mm_storeu_si128((*dst as *mut __m128i).add(3), xmm_t3);
                *dst = (*dst).add(64);
            }

            *xmm_crc0 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t0, chorba2, chorba3), chorba4, *xmm_crc0);
            *xmm_crc1 = z128_xor3_epi64!(z128_xor3_epi64!(xmm_t1, chorba1, chorba2), chorba3, *xmm_crc1);
            *xmm_crc2 = _mm_xor_si128(z128_xor3_epi64!(xmm_t2, chorba1, chorba2), *xmm_crc2);
            *xmm_crc3 = z128_xor3_epi64!(xmm_t3, chorba1, *xmm_crc3);

            *len -= 512;
            *src = (*src).add(512);
        }
        }

        #[inline]
        $(#[$target])*
        unsafe fn crc32_copy_impl<const COPY: bool>(mut crc: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
            let mut copy_len: usize = len;
            if len >= 16 {
                /* Calculate 16-byte alignment offset */
                let align_diff: usize = ALIGN_DIFF!(src, 16);

                /* If total length is less than (alignment bytes + 16), use the faster small method.
                 * Handles both initially small buffers and cases where alignment would leave < 16 bytes */
                copy_len = if len < align_diff + 16 { len } else { align_diff };
            }

            if copy_len > 0 {
                crc = !crc32_copy_small::<31, COPY>(!crc, dst, src, copy_len);
                src = src.add(copy_len);
                len -= copy_len;
                if COPY {
                    dst = dst.add(copy_len);
                }
            }

            if len == 0 {
                return crc;
            }

            let xmm_fold4: __m128i = _mm_set_epi32(0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);

            let (mut xmm_t0, mut xmm_t1, mut xmm_t2, mut xmm_t3): (__m128i, __m128i, __m128i, __m128i);
            let mut xmm_crc0: __m128i = _mm_cvtsi32_si128(0x9db42487_u32 as i32);
            let mut xmm_crc1: __m128i = _mm_setzero_si128();
            let mut xmm_crc2: __m128i = _mm_setzero_si128();
            let mut xmm_crc3: __m128i = _mm_setzero_si128();

            if crc != 0 {
                // Process the first 16 bytes and handle initial CRC
                len -= 16;
                xmm_t0 = _mm_load_si128(src as *const __m128i);
                src = src.add(16);

                fold_state_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, xmm_fold4);
                if COPY {
                    _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                    dst = dst.add(16);
                }
                xmm_crc3 = z128_xor3_epi64!(xmm_crc3, xmm_t0, _mm_cvtsi32_si128(crc as i32));
            }

            /* 512-bit VPCLMULQDQ path requires AVX-512F */
            #[cfg(all($X86_VPCLMULQDQ, any($AVX512, target_feature = "avx512f")))]
            if len >= 256 {
                fold_block_16::<COPY>(&mut src, &mut dst, &mut len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
            }

            /* 256-bit VPCLMULQDQ path (doesn't require AVX-512F) */
            #[cfg(all($X86_VPCLMULQDQ, not(any($AVX512, target_feature = "avx512f"))))]
            if len >= 128 {
                fold_block_8::<COPY>(&mut src, &mut dst, &mut len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, xmm_fold4);
            }

            /* Chorba algorithm for PCLMULQDQ path (when VPCLMULQDQ not available) */
            #[cfg(not($X86_VPCLMULQDQ))]
            if len >= 512 + 64 + (16 * 8) {
                fold_block_chorba::<COPY>(&mut src, &mut dst, &mut len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, xmm_fold4);
            }

            while len >= 64 {
                len -= 64;
                xmm_t0 = _mm_load_si128(src as *const __m128i);
                xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                xmm_t2 = _mm_load_si128((src as *const __m128i).add(2));
                xmm_t3 = _mm_load_si128((src as *const __m128i).add(3));
                src = src.add(64);

                fold_state_4(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, xmm_fold4);
                if COPY {
                    _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128((dst as *mut __m128i).add(3), xmm_t3);
                    dst = dst.add(64);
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

                fold_state_3(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, xmm_fold4);
                if COPY {
                    _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128((dst as *mut __m128i).add(2), xmm_t2);
                    dst = dst.add(48);
                }

                xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t0);
                xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t1);
                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t2);
            } else if len >= 32 {
                len -= 32;

                xmm_t0 = _mm_load_si128(src as *const __m128i);
                xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                src = src.add(32);

                fold_state_2(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, xmm_fold4);
                if COPY {
                    _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128((dst as *mut __m128i).add(1), xmm_t1);
                    dst = dst.add(32);
                }

                xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t0);
                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t1);
            } else if len >= 16 {
                len -= 16;
                xmm_t0 = _mm_load_si128(src as *const __m128i);
                src = src.add(16);

                fold_state_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, xmm_fold4);
                if COPY {
                    _mm_storeu_si128(dst as *mut __m128i, xmm_t0);
                    dst = dst.add(16);
                }

                xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
            }

            let k12: __m128i = _mm_set_epi32(0x00000001, 0x751997d0, 0x00000000, 0xccaa009e_u32 as i32);
            let barrett_k: __m128i = _mm_set_epi32(0x00000001, 0xdb710640_u32 as i32, 0xb4e5b025_u32 as i32, 0xf7011641_u32 as i32);

            /* Fold 4x128-bit into a single 128-bit value using k1/k2 constants */
            let x_low0: __m128i = _mm_clmulepi64_si128::<0x01>(xmm_crc0, k12);
            let x_high0: __m128i = _mm_clmulepi64_si128::<0x10>(xmm_crc0, k12);
            xmm_crc1 = z128_xor3_epi64!(xmm_crc1, x_low0, x_high0);

            let x_low1: __m128i = _mm_clmulepi64_si128::<0x01>(xmm_crc1, k12);
            let x_high1: __m128i = _mm_clmulepi64_si128::<0x10>(xmm_crc1, k12);
            xmm_crc2 = z128_xor3_epi64!(xmm_crc2, x_low1, x_high1);

            let x_low2: __m128i = _mm_clmulepi64_si128::<0x01>(xmm_crc2, k12);
            let x_high2: __m128i = _mm_clmulepi64_si128::<0x10>(xmm_crc2, k12);
            xmm_crc3 = z128_xor3_epi64!(xmm_crc3, x_low2, x_high2);

            /* Fold remaining bytes into the 128-bit state */
            if len != 0 {
                let xmm_mask3: __m128i = _mm_set1_epi32(0x80808080_u32 as i32);
                let xmm_seq: __m128i = _mm_setr_epi8(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);

                /* Create masks to shift bytes for partial input */
                let xmm_shl: __m128i = _mm_add_epi8(xmm_seq, _mm_set1_epi8((len as i8).wrapping_sub(16)));
                let xmm_shr: __m128i = _mm_xor_si128(xmm_shl, xmm_mask3);

                /* Shift out bytes from crc3 to make space for new data */
                let xmm_overflow: __m128i = _mm_shuffle_epi8(xmm_crc3, xmm_shl);
                xmm_crc3 = _mm_shuffle_epi8(xmm_crc3, xmm_shr);

                /* Insert the partial input into crc3 */
                #[cfg(any($AVX512, all(target_feature = "avx512bw", target_feature = "avx512vl")))]
                let k: __mmask16 = ((1 << len) - 1) as __mmask16;
                #[cfg(any($AVX512, all(target_feature = "avx512bw", target_feature = "avx512vl")))]
                let xmm_crc_part: __m128i = _mm_maskz_loadu_epi8(k, src as *const i8);
                #[cfg(any($AVX512, all(target_feature = "avx512bw", target_feature = "avx512vl")))]
                if COPY {
                    _mm_mask_storeu_epi8(dst as *mut i8, k, xmm_crc_part);
                }
                #[cfg(not(any($AVX512, all(target_feature = "avx512bw", target_feature = "avx512vl"))))]
                let mut xmm_crc_part: __m128i = _mm_setzero_si128();
                #[cfg(not(any($AVX512, all(target_feature = "avx512bw", target_feature = "avx512vl"))))]
                copy_nonoverlapping(src, &raw mut xmm_crc_part as *mut u8, len);
                #[cfg(not(any($AVX512, all(target_feature = "avx512bw", target_feature = "avx512vl"))))]
                if COPY {
                    copy_nonoverlapping(src, dst, len);
                }
                let part_aligned: __m128i = _mm_shuffle_epi8(xmm_crc_part, xmm_shl);
                xmm_crc3 = _mm_xor_si128(xmm_crc3, part_aligned);

                /* Fold the bytes that were shifted out back into crc3 */
                let ovf_low: __m128i = _mm_clmulepi64_si128::<0x01>(xmm_overflow, k12);
                let ovf_high: __m128i = _mm_clmulepi64_si128::<0x10>(xmm_overflow, k12);
                xmm_crc3 = z128_xor3_epi64!(xmm_crc3, ovf_low, ovf_high);
            }

            /* Reduce 128-bits to 32-bits using two-stage Barrett reduction */
            let mut x_tmp0: __m128i = _mm_clmulepi64_si128::<0x00>(xmm_crc3, barrett_k);
            let mut x_tmp1: __m128i = _mm_clmulepi64_si128::<0x10>(x_tmp0, barrett_k);

            x_tmp1 = _mm_blend_epi16::<0xcf>(x_tmp1, _mm_setzero_si128());
            x_tmp0 = _mm_xor_si128(x_tmp1, xmm_crc3);

            let x_res_a: __m128i = _mm_clmulepi64_si128::<0x01>(x_tmp0, barrett_k);
            let x_res_b: __m128i = _mm_clmulepi64_si128::<0x10>(x_res_a, barrett_k);

            crc = _mm_extract_epi32::<2>(x_res_b) as u32;

            !crc
        }
    };
}
pub(crate) use crc32_pclmulqdq_tpl;
