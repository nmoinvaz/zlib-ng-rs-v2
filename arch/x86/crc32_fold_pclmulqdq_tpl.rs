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
 *     Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *     Jim Guilford    <james.guilford@intel.com>
 *     Vinodh Gopal    <vinodh.gopal@intel.com>
 *     Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *     Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The function that copies names the destination, the other one the initial value. */
macro_rules! crc32_fold_pclmulqdq_tpl {
    ($X86_VPCLMULQDQ:tt, [$(#[$target:meta])*] $NAME:ident, ($($dst:ident)?), ($($init_crc:ident, $xmm_initial:ident, $first:ident)?)) => {
        $(#[$target])*
        pub unsafe fn $NAME(crc: *mut crc32_fold, $(mut $dst: *mut u8,)? mut src: *const u8, mut len: usize $(, $init_crc: u32)?) {
            const COPY: bool = !<[&str]>::is_empty(&[$(stringify!($dst))?]);
            let algn_diff: usize;
            let (mut xmm_t0, mut xmm_t1, mut xmm_t2, mut xmm_t3): (__m128i, __m128i, __m128i, __m128i);
            let (mut xmm_crc0, mut xmm_crc1, mut xmm_crc2, mut xmm_crc3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
            let mut xmm_crc_part: __m128i = _mm_setzero_si128();
            let mut partial_buf = aligned16([0 as c_uchar; 16]);
            $(
            let $xmm_initial: __m128i = _mm_cvtsi32_si128($init_crc as i32);
            let mut $first: i32 = ($init_crc != 0) as i32;

            /* The CRC functions don't call this for input < 16, as a minimum of 16 bytes of input is needed
             * for the aligning load that occurs.  If there's an initial CRC, to carry it forward through
             * the folded CRC there must be 16 - src % 16 + 16 bytes available, which by definition can be
             * up to 15 bytes + one full vector load. */
            debug_assert!(len >= 16 || $first == 0);
            )?
            crc32_fold_load(&raw const (*crc).fold as *const __m128i, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

            'partial: {
                if len < 16 {
                    if len == 0 {
                        return;
                    }

                    copy_nonoverlapping(src, &raw mut partial_buf.0 as *mut c_uchar, len);
                    xmm_crc_part = _mm_load_si128(&raw const partial_buf.0 as *const __m128i);
                    $(
                    copy_nonoverlapping(&raw const partial_buf.0 as *const c_uchar, $dst, len);
                    )?
                    break 'partial;
                }

                algn_diff = (16 - (src as usize & 0xF)) & 0xF;
                if algn_diff != 0 {
                    xmm_crc_part = _mm_loadu_si128(src as *const __m128i);
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_crc_part);
                    $dst = $dst.add(algn_diff);
                    )?
                    $(
                    XOR_INITIAL128!(xmm_crc_part, $xmm_initial, $first);

                    if algn_diff < 4 && $init_crc != 0 {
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
                            break 'partial;
                        }

                        src = src.add(16);
                        len -= 16;
                    }
                    )?

                    partial_fold(algn_diff, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);

                    src = src.add(algn_diff);
                    len -= algn_diff;
                }

                #[cfg($X86_VPCLMULQDQ)]
                if len >= 256 {
                    let n: usize;
                    $(
                    n = fold_16_vpclmulqdq_copy(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, $dst, src, len);
                    $dst = $dst.add(n);
                    )?
                    $(
                    n = fold_16_vpclmulqdq(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, src, len,
                        $xmm_initial, $first);
                    $first = 0;
                    )?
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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, chorba8);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), chorba7);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), chorba6);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), chorba5);
                    _mm_storeu_si128(($dst as *mut __m128i).add(4), chorba4);
                    _mm_storeu_si128(($dst as *mut __m128i).add(5), chorba3);
                    _mm_storeu_si128(($dst as *mut __m128i).add(6), chorba2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(7), chorba1);
                    $dst = $dst.add(16 * 8);
                    )?
                    $(
                    XOR_INITIAL128!(chorba8, $xmm_initial, $first);
                    )?
                    chorba2 = _mm_xor_si128(chorba2, chorba8);
                    chorba1 = _mm_xor_si128(chorba1, chorba7);
                    src = src.add(16 * 8);
                    len -= 16 * 8;

                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                    xmm_t2 = _mm_load_si128((src as *const __m128i).add(2));
                    xmm_t3 = _mm_load_si128((src as *const __m128i).add(3));

                    fold_12(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?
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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?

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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?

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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?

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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?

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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?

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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?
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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?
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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    _mm_storeu_si128(($dst as *mut __m128i).add(3), xmm_t3);
                    $dst = $dst.add(64);
                    )?
                    $(
                    XOR_INITIAL128!(xmm_t0, $xmm_initial, $first);
                    )?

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
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    _mm_storeu_si128(($dst as *mut __m128i).add(2), xmm_t2);
                    $dst = $dst.add(48);
                    )?
                    $(
                    XOR_INITIAL128!(xmm_t0, $xmm_initial, $first);
                    )?
                    fold_3(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                    xmm_crc1 = _mm_xor_si128(xmm_crc1, xmm_t0);
                    xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t1);
                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t2);
                } else if len >= 32 {
                    len -= 32;

                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    xmm_t1 = _mm_load_si128((src as *const __m128i).add(1));
                    src = src.add(32);
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    _mm_storeu_si128(($dst as *mut __m128i).add(1), xmm_t1);
                    $dst = $dst.add(32);
                    )?
                    $(
                    XOR_INITIAL128!(xmm_t0, $xmm_initial, $first);
                    )?
                    fold_2(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                    xmm_crc2 = _mm_xor_si128(xmm_crc2, xmm_t0);
                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t1);
                } else if len >= 16 {
                    len -= 16;
                    xmm_t0 = _mm_load_si128(src as *const __m128i);
                    src = src.add(16);
                    $(
                    _mm_storeu_si128($dst as *mut __m128i, xmm_t0);
                    $dst = $dst.add(16);
                    )?
                    $(
                    XOR_INITIAL128!(xmm_t0, $xmm_initial, $first);
                    )?
                    fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
                }
            }

            if len != 0 {
                copy_nonoverlapping(src, &raw mut xmm_crc_part as *mut u8, len);
                $(
                _mm_storeu_si128(&raw mut partial_buf.0 as *mut __m128i, xmm_crc_part);
                copy_nonoverlapping(&raw const partial_buf.0 as *const c_uchar, $dst, len);
                )?
                partial_fold(len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);
            }

            crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, &xmm_crc0, &xmm_crc1, &xmm_crc2, &xmm_crc3);
        }
    };
}
pub(crate) use crc32_fold_pclmulqdq_tpl;
