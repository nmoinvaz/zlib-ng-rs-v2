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
    ($NAME:ident, ($($dst:ident, $partial_buf:ident)?), ($($init_crc:ident, $xmm_initial:ident, $first:ident)?)) => {
        #[target_feature(enable = "pclmulqdq,sse4.2")]
        pub unsafe fn $NAME(crc: *mut crc32_fold, $(mut $dst: *mut u8,)? mut src: *const u8, mut len: usize $(, $init_crc: u32)?) {
            let algn_diff: usize;
            let (mut xmm_t0, mut xmm_t1, mut xmm_t2, mut xmm_t3): (__m128i, __m128i, __m128i, __m128i);
            let (mut xmm_crc0, mut xmm_crc1, mut xmm_crc2, mut xmm_crc3) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
            let mut xmm_crc_part: __m128i = _mm_setzero_si128();
            $(
            let mut $partial_buf = aligned16([0 as c_uchar; 16]);
            )?
            $(
            let $xmm_initial: __m128i = _mm_cvtsi32_si128($init_crc as i32);
            let mut $first: i32 = ($init_crc != 0) as i32;

            /* Technically the CRC functions don't even call this for input < 64, but a bare minimum of 31
             * bytes of input is needed for the aligning load that occurs.  If there's an initial CRC, to
             * carry it forward through the folded CRC there must be 16 - src % 16 + 16 bytes available, which
             * by definition can be up to 15 bytes + one full vector load. */
            debug_assert!(len >= 31 || $first == 0);
            )?
            crc32_fold_load(&raw const (*crc).fold as *const __m128i, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

            'partial: {
                if len < 16 {
                    $(
                    if len == 0 {
                        return;
                    }

                    copy_nonoverlapping(src, &raw mut $partial_buf.0 as *mut c_uchar, len);
                    xmm_crc_part = _mm_load_si128(&raw const $partial_buf.0 as *const __m128i);
                    copy_nonoverlapping(&raw const $partial_buf.0 as *const c_uchar, $dst, len);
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
                    XOR_INITIAL!(xmm_crc_part, $xmm_initial, $first);

                    if algn_diff < 4 && $init_crc != 0 {
                        xmm_t0 = xmm_crc_part;
                        xmm_crc_part = _mm_loadu_si128((src as *const __m128i).add(1));
                        fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);
                        xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
                        src = src.add(16);
                        len -= 16;
                    }
                    )?

                    partial_fold(algn_diff, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);

                    src = src.add(algn_diff);
                    len -= algn_diff;
                }

                #[cfg(feature = "x86_vpclmulqdq_crc")]
                if x86_cpu_has_vpclmulqdq != 0 && x86_cpu_has_avx512 != 0 && len >= 256 {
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
                    XOR_INITIAL!(xmm_t0, $xmm_initial, $first);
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
                    XOR_INITIAL!(xmm_t0, $xmm_initial, $first);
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
                    XOR_INITIAL!(xmm_t0, $xmm_initial, $first);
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
                    XOR_INITIAL!(xmm_t0, $xmm_initial, $first);
                    )?
                    fold_1(&mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3);

                    xmm_crc3 = _mm_xor_si128(xmm_crc3, xmm_t0);
                }
            }

            if len != 0 {
                copy_nonoverlapping(src, &raw mut xmm_crc_part as *mut u8, len);
                $(
                _mm_storeu_si128(&raw mut $partial_buf.0 as *mut __m128i, xmm_crc_part);
                copy_nonoverlapping(&raw const $partial_buf.0 as *const c_uchar, $dst, len);
                )?
                partial_fold(len, &mut xmm_crc0, &mut xmm_crc1, &mut xmm_crc2, &mut xmm_crc3, &mut xmm_crc_part);
            }

            crc32_fold_save(&raw mut (*crc).fold as *mut __m128i, xmm_crc0, xmm_crc1, xmm_crc2, xmm_crc3);
        }
    };
}
pub(crate) use crc32_fold_pclmulqdq_tpl;
