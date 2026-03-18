/* Copyright (C) 1995-2011, 2016 Mark Adler
 * Copyright (C) 2017 ARM Holdings Inc.
 * Copyright (C) 2025 Nathan Moinvaziri
 * Authors:
 *   Adenilson Cavalcanti <adenilson.cavalcanti@arm.com>
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Nathan Moinvaziri <nathan@nathanm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

macro_rules! adler32_neon_tpl {
    ($USE_DOTPROD:tt, $(#[$attr:meta])*) => {
        /* Multiplication table for dotprod - must be uint8_t for vdotq_u32 */
        #[cfg($USE_DOTPROD)]
        type tap_t = u8;
        #[cfg(not($USE_DOTPROD))]
        type tap_t = u16;

        static taps: aligned64<[tap_t; 64]> = aligned64([
            64, 63, 62, 61, 60, 59, 58, 57,
            56, 55, 54, 53, 52, 51, 50, 49,
            48, 47, 46, 45, 44, 43, 42, 41,
            40, 39, 38, 37, 36, 35, 34, 33,
            32, 31, 30, 29, 28, 27, 26, 25,
            24, 23, 22, 21, 20, 19, 18, 17,
            16, 15, 14, 13, 12, 11, 10, 9,
            8, 7, 6, 5, 4, 3, 2, 1 ]);

        $(#[$attr])*
        unsafe fn adler32_copy_impl<const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
            /* split Adler-32 into component sums */
            let sum2: u32 = (adler >> 16) & 0xffff;
            adler &= 0xffff;

            /* in case user likes doing a byte at a time, keep it fast */
            if UNLIKELY(len == 1) {
                return adler32_copy_tail::<1, COPY>(adler, dst, src, 1, sum2, true);
            }

            /* in case short lengths are provided, keep it somewhat fast */
            if UNLIKELY(len < 16) {
                return adler32_copy_tail::<15, COPY>(adler, dst, src, len, sum2, true);
            }

            let mut pair: [u32; 2] = [0; 2];

            /* Split Adler-32 into component sums, it can be supplied by
             * the caller sites (e.g. in a PNG file).
             */
            pair[0] = adler;
            pair[1] = sum2;

            /* If memory is not SIMD aligned, do scalar sums to an aligned
             * offset, provided that doing so doesn't completely eliminate
             * SIMD operation. Aligned loads are still faster on ARM, even
             * when there's no explicit aligned load instruction. Note:
             * the code currently emits an alignment hint in the instruction
             * for exactly 256 bits when supported by the compiler. Several ARM
             * SIPs have small penalties for cacheline crossing loads as well (so
             * really 512 bits is the optimal alignment of the buffer). 32 bytes
             * should strike a balance, though. The Cortex-A8 and Cortex-A9
             * processors are documented to benefit from 128 bit and 64 bit
             * alignment, but it's unclear which other SIPs will benefit from it.
             * In the copying variant we use fallback to 4x loads and 4x stores,
             * as ld1x4 seems to block ILP when stores are in the mix */
            let align_diff: usize = MIN!(ALIGN_DIFF!(src, 32), len);
            let mut n: usize = NMAX_ALIGNED32 as usize;
            if align_diff != 0 {
                let [sum1, sum2] = &mut pair;
                adler32_copy_align::<31, COPY>(sum1, dst, src, align_diff, sum2);

                if COPY {
                    dst = dst.add(align_diff);
                }
                src = src.add(align_diff);
                len -= align_diff;
                n = ALIGN_DOWN!(n - align_diff, 32);
            }

            while len >= 16 {
                n = MIN!(len, n);

                #[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
                {
                    /* Use 4 independent accumulator sets to break dependency chains
                     * and allow better instruction-level parallelism */
                    #[cfg($USE_DOTPROD)]
                    let (mut adacc_a, mut adacc_b, mut adacc_c, mut adacc_d): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
                        (vdupq_n_u32(0), vdupq_n_u32(0), vdupq_n_u32(0), vdupq_n_u32(0));
                    #[cfg($USE_DOTPROD)]
                    let (mut s2acc_a, mut s2acc_b, mut s2acc_c, mut s2acc_d): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
                        (vdupq_n_u32(0), vdupq_n_u32(0), vdupq_n_u32(0), vdupq_n_u32(0));
                    #[cfg($USE_DOTPROD)]
                    let (mut s1sums_a, mut s1sums_b, mut s1sums_c, mut s1sums_d): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
                        (vdupq_n_u32(0), vdupq_n_u32(0), vdupq_n_u32(0), vdupq_n_u32(0));
                    #[cfg($USE_DOTPROD)]
                    {
                        adacc_a = vsetq_lane_u32(pair[0], adacc_a, 0);
                        s2acc_a = vsetq_lane_u32(pair[1], s2acc_a, 0);
                    }

                    /* Load multiplication tables as uint8x16_t for dotprod */
                    #[cfg($USE_DOTPROD)]
                    let (t0, t1, t2, t3): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                        (vld1q_u8(taps.0.as_ptr()), vld1q_u8(taps.0.as_ptr().add(16)), vld1q_u8(taps.0.as_ptr().add(32)), vld1q_u8(taps.0.as_ptr().add(48)));

                    /* Vector of ones for s1 accumulation */
                    #[cfg($USE_DOTPROD)]
                    let ones: uint8x16_t = vdupq_n_u8(1);

                    #[cfg(not($USE_DOTPROD))]
                    let (mut adacc, mut s2acc): (uint32x4_t, uint32x4_t) = (vsetq_lane_u32(pair[0], vdupq_n_u32(0), 0), vsetq_lane_u32(pair[1], vdupq_n_u32(0), 0));

                    #[cfg(not($USE_DOTPROD))]
                    let mut s3acc: uint32x4_t = vdupq_n_u32(0);
                    #[cfg(not($USE_DOTPROD))]
                    let mut adacc_prev: uint32x4_t = adacc;

                    #[cfg(not($USE_DOTPROD))]
                    let (mut s2acc_0, mut s2acc_1, mut s2acc_2): (uint32x4_t, uint32x4_t, uint32x4_t) = (vdupq_n_u32(0), vdupq_n_u32(0), vdupq_n_u32(0));

                    #[cfg(not($USE_DOTPROD))]
                    let (mut s2_0, mut s2_1, mut s2_2, mut s2_3): (uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t) =
                        (vdupq_n_u16(0), vdupq_n_u16(0), vdupq_n_u16(0), vdupq_n_u16(0));
                    #[cfg(not($USE_DOTPROD))]
                    let (mut s2_4, mut s2_5, mut s2_6, mut s2_7): (uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t) =
                        (vdupq_n_u16(0), vdupq_n_u16(0), vdupq_n_u16(0), vdupq_n_u16(0));

                    let num_iter: usize = (n >> 4) >> 2;
                    let mut rem: c_int = ((n >> 4) & 3) as c_int;

                    for _ in 0..num_iter {
                        let (d0, d1, d2, d3): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t);

                        /* In the copying variant we use 4x loads and 4x stores,
                         * as ld1x4 seems to block ILP when stores are in the mix */
                        if COPY {
                            d0 = vld1q_u8_ex!(src, 128);
                            d1 = vld1q_u8_ex!(src.add(16), 128);
                            d2 = vld1q_u8_ex!(src.add(32), 128);
                            d3 = vld1q_u8_ex!(src.add(48), 128);

                            vst1q_u8(dst, d0);
                            vst1q_u8(dst.add(16), d1);
                            vst1q_u8(dst.add(32), d2);
                            vst1q_u8(dst.add(48), d3);
                            dst = dst.add(64);
                        } else {
                            let d0_d3: uint8x16x4_t = vld1q_u8_x4_ex!(src, 256);
                            d0 = d0_d3.0;
                            d1 = d0_d3.1;
                            d2 = d0_d3.2;
                            d3 = d0_d3.3;
                        }

                        /* Each 16-byte chunk uses its own accumulator set so that
                         * successive dotprod instructions are independent and can
                         * be pipelined without stalling on the previous result */
                        #[cfg($USE_DOTPROD)]
                        {
                            s1sums_a = vaddq_u32(s1sums_a, adacc_a);
                            adacc_a = vdotq_u32(adacc_a, d0, ones);
                            s2acc_a = vdotq_u32(s2acc_a, d0, t0);

                            s1sums_b = vaddq_u32(s1sums_b, adacc_b);
                            adacc_b = vdotq_u32(adacc_b, d1, ones);
                            s2acc_b = vdotq_u32(s2acc_b, d1, t1);

                            s1sums_c = vaddq_u32(s1sums_c, adacc_c);
                            adacc_c = vdotq_u32(adacc_c, d2, ones);
                            s2acc_c = vdotq_u32(s2acc_c, d2, t2);

                            s1sums_d = vaddq_u32(s1sums_d, adacc_d);
                            adacc_d = vdotq_u32(adacc_d, d3, ones);
                            s2acc_d = vdotq_u32(s2acc_d, d3, t3);
                        }
                        #[cfg(not($USE_DOTPROD))]
                        {
                            /* Unfortunately it doesn't look like there's a direct sum 8 bit to 32
                             * bit instruction, we'll have to make due summing to 16 bits first */
                            let (hsum, hsum_fold): (uint16x8x2_t, uint16x8x2_t);
                            hsum = uint16x8x2_t(vpaddlq_u8(d0), vpaddlq_u8(d1));

                            hsum_fold = uint16x8x2_t(vpadalq_u8(hsum.0, d2), vpadalq_u8(hsum.1, d3));

                            adacc = vpadalq_u16(adacc, hsum_fold.0);
                            s3acc = vaddq_u32(s3acc, adacc_prev);
                            adacc = vpadalq_u16(adacc, hsum_fold.1);

                            /* If we do straight widening additions to the 16 bit values, we don't incur
                             * the usual penalties of a pairwise add. We can defer the multiplications
                             * until the very end. These will not overflow because we are incurring at
                             * most 408 loop iterations (NMAX / 64), and a given lane is only going to be
                             * summed into once. This means for the maximum input size, the largest value
                             * we will see is 255 * 102 = 26010, safely under uint16 max */
                            s2_0 = vaddw_u8(s2_0, vget_low_u8(d0));
                            s2_1 = vaddw_high_u8(s2_1, d0);
                            s2_2 = vaddw_u8(s2_2, vget_low_u8(d1));
                            s2_3 = vaddw_high_u8(s2_3, d1);
                            s2_4 = vaddw_u8(s2_4, vget_low_u8(d2));
                            s2_5 = vaddw_high_u8(s2_5, d2);
                            s2_6 = vaddw_u8(s2_6, vget_low_u8(d3));
                            s2_7 = vaddw_high_u8(s2_7, d3);
                        }

                        #[cfg(not($USE_DOTPROD))]
                                                {
                            adacc_prev = adacc;
                        }
                        src = src.add(64);
                    }

                    /* Combine 4 independent accumulator sets into single vectors
                     * for the remainder loop and final reduction */
                    #[cfg($USE_DOTPROD)]
                    let mut adacc: uint32x4_t = vaddq_u32(vaddq_u32(adacc_a, adacc_b), vaddq_u32(adacc_c, adacc_d));
                    #[cfg($USE_DOTPROD)]
                    let mut s2acc: uint32x4_t = vaddq_u32(vaddq_u32(s2acc_a, s2acc_b), vaddq_u32(s2acc_c, s2acc_d));
                    #[cfg($USE_DOTPROD)]
                    let s1sums: uint32x4_t = vaddq_u32(vaddq_u32(s1sums_a, s1sums_b), vaddq_u32(s1sums_c, s1sums_d));
                    #[cfg($USE_DOTPROD)]
                    let mut s3acc: uint32x4_t = vshlq_n_u32(s1sums, 6);
                    #[cfg($USE_DOTPROD)]
                    let mut adacc_prev: uint32x4_t = adacc;
                    #[cfg(not($USE_DOTPROD))]
                    {
                        s3acc = vshlq_n_u32(s3acc, 6);
                    }

                    if rem != 0 {
                        let mut s3acc_0: uint32x4_t = vdupq_n_u32(0);
                        while rem != 0 {
                            rem -= 1;
                            let d0: uint8x16_t = vld1q_u8_ex!(src, 128);
                            if COPY {
                                vst1q_u8(dst, d0);
                                dst = dst.add(16);
                            }

                            #[cfg($USE_DOTPROD)]
                            {
                                s3acc_0 = vaddq_u32(s3acc_0, adacc_prev);
                                adacc = vdotq_u32(adacc, d0, ones);
                                s2acc = vdotq_u32(s2acc, d0, t3);
                            }
                            #[cfg(not($USE_DOTPROD))]
                            {
                                let hsum: uint16x8_t;
                                hsum = vpaddlq_u8(d0);
                                s2_6 = vaddw_u8(s2_6, vget_low_u8(d0));
                                s2_7 = vaddw_high_u8(s2_7, d0);
                                adacc = vpadalq_u16(adacc, hsum);
                                s3acc_0 = vaddq_u32(s3acc_0, adacc_prev);
                            }

                            adacc_prev = adacc;
                            src = src.add(16);
                        }

                        s3acc_0 = vshlq_n_u32(s3acc_0, 4);
                        s3acc = vaddq_u32(s3acc_0, s3acc);
                    }

                    /* Dotprod computes weighted sums inline, so final reduction is simple */
                    #[cfg($USE_DOTPROD)]
                    {
                        s2acc = vaddq_u32(s2acc, s3acc);
                        pair[0] = vaddvq_u32(adacc);
                        pair[1] = vaddvq_u32(s2acc);
                    }
                    #[cfg(not($USE_DOTPROD))]
                    {
                        let t0_t3: uint16x8x4_t = vld1q_u16_x4_ex!(taps.0.as_ptr(), 256);
                        let t4_t7: uint16x8x4_t = vld1q_u16_x4_ex!(taps.0.as_ptr().add(32), 256);

                        s2acc = vmlal_high_u16(s2acc, t0_t3.0, s2_0);
                        s2acc_0 = vmlal_u16(s2acc_0, vget_low_u16(t0_t3.0), vget_low_u16(s2_0));
                        s2acc_1 = vmlal_high_u16(s2acc_1, t0_t3.1, s2_1);
                        s2acc_2 = vmlal_u16(s2acc_2, vget_low_u16(t0_t3.1), vget_low_u16(s2_1));

                        s2acc = vmlal_high_u16(s2acc, t0_t3.2, s2_2);
                        s2acc_0 = vmlal_u16(s2acc_0, vget_low_u16(t0_t3.2), vget_low_u16(s2_2));
                        s2acc_1 = vmlal_high_u16(s2acc_1, t0_t3.3, s2_3);
                        s2acc_2 = vmlal_u16(s2acc_2, vget_low_u16(t0_t3.3), vget_low_u16(s2_3));

                        s2acc = vmlal_high_u16(s2acc, t4_t7.0, s2_4);
                        s2acc_0 = vmlal_u16(s2acc_0, vget_low_u16(t4_t7.0), vget_low_u16(s2_4));
                        s2acc_1 = vmlal_high_u16(s2acc_1, t4_t7.1, s2_5);
                        s2acc_2 = vmlal_u16(s2acc_2, vget_low_u16(t4_t7.1), vget_low_u16(s2_5));

                        s2acc = vmlal_high_u16(s2acc, t4_t7.2, s2_6);
                        s2acc_0 = vmlal_u16(s2acc_0, vget_low_u16(t4_t7.2), vget_low_u16(s2_6));
                        s2acc_1 = vmlal_high_u16(s2acc_1, t4_t7.3, s2_7);
                        s2acc_2 = vmlal_u16(s2acc_2, vget_low_u16(t4_t7.3), vget_low_u16(s2_7));

                        s2acc = vaddq_u32(s2acc_0, s2acc);
                        s2acc_2 = vaddq_u32(s2acc_1, s2acc_2);
                        s2acc = vaddq_u32(s2acc, s2acc_2);

                        s2acc = vaddq_u32(s2acc, s3acc);
                        pair[0] = vaddvq_u32(adacc);
                        pair[1] = vaddvq_u32(s2acc);
                    }
                }
                /* The intrinsics of core::arch::arm are not stable yet, so this leaves the vectors to the compiler. */
                #[cfg(target_arch = "arm")]
                {
                    let mut adacc: u32 = pair[0];
                    let mut s2acc: u32 = pair[1];

                    let mut s3acc: u32 = 0;
                    let mut adacc_prev: u32 = adacc;

                    let mut s2: [u16; 64] = [0; 64];

                    let num_iter: usize = (n >> 4) >> 2;
                    let mut rem: c_int = ((n >> 4) & 3) as c_int;

                    for _ in 0..num_iter {
                        let d: &[u8; 64] = &*(src as *const [u8; 64]);
                        if COPY {
                            *(dst as *mut [u8; 64]) = *d;
                            dst = dst.add(64);
                        }
                        let mut hsum: u32 = 0;
                        for k in 0..64 {
                            hsum += d[k] as u32;
                            s2[k] += d[k] as u16;
                        }
                        adacc += hsum;
                        s3acc += adacc_prev;

                        adacc_prev = adacc;
                        src = src.add(64);
                    }

                    s3acc <<= 6;

                    if rem != 0 {
                        let mut s3acc_0: u32 = 0;
                        while rem != 0 {
                            rem -= 1;
                            let d: &[u8; 16] = &*(src as *const [u8; 16]);
                            if COPY {
                                *(dst as *mut [u8; 16]) = *d;
                                dst = dst.add(16);
                            }
                            let mut hsum: u32 = 0;
                            for k in 0..16 {
                                hsum += d[k] as u32;
                                s2[k + 48] += d[k] as u16;
                            }
                            adacc += hsum;
                            s3acc_0 += adacc_prev;
                            adacc_prev = adacc;
                            src = src.add(16);
                        }

                        s3acc_0 <<= 4;
                        s3acc += s3acc_0;
                    }

                    for k in 0..64 {
                        s2acc += taps.0[k] as u32 * s2[k] as u32;
                    }

                    pair[0] = adacc;
                    pair[1] = s2acc + s3acc;
                }

                pair[0] %= BASE;
                pair[1] %= BASE;

                len -= (n >> 4) << 4;
                n = NMAX_ALIGNED32 as usize;
            }

            /* Process tail (len < 16).  */
            adler32_copy_tail::<15, COPY>(pair[0], dst, src, len, pair[1], len != 0 || align_diff != 0)
        }
    };
}
pub(crate) use adler32_neon_tpl;
