/* Copyright (C) 1995-2011, 2016 Mark Adler
 * Copyright (C) 2017 ARM Holdings Inc.
 * Authors:
 *   Adenilson Cavalcanti <adenilson.cavalcanti@arm.com>
 *   Adam Stylinski <kungfujesus06@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
use crate::neon_intrins::*;
use core::ffi::{c_int, c_uint};
use core::ptr::null_mut;

#[repr(C, align(64))]
struct aligned64<T>(T);

static taps: aligned64<[u16; 64]> = aligned64([
    64, 63, 62, 61, 60, 59, 58, 57,
    56, 55, 54, 53, 52, 51, 50, 49,
    48, 47, 46, 45, 44, 43, 42, 41,
    40, 39, 38, 37, 36, 35, 34, 33,
    32, 31, 30, 29, 28, 27, 26, 25,
    24, 23, 22, 21, 20, 19, 18, 17,
    16, 15, 14, 13, 12, 11, 10, 9,
    8, 7, 6, 5, 4, 3, 2, 1 ]);

#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
#[inline(always)]
unsafe fn NEON_accum32_copy(s: &mut [u32; 2], mut dst: *mut u8, mut buf: *const u8, len: usize) {
    let mut adacc: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc_0: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc_1: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc_2: uint32x4_t = vdupq_n_u32(0);

    adacc = vsetq_lane_u32(s[0], adacc, 0);
    s2acc = vsetq_lane_u32(s[1], s2acc, 0);

    let mut s3acc: uint32x4_t = vdupq_n_u32(0);
    let mut adacc_prev: uint32x4_t = adacc;

    let (mut s2_0, mut s2_1, mut s2_2, mut s2_3): (uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t);
    s2_0 = vdupq_n_u16(0);
    (s2_1, s2_2, s2_3) = (s2_0, s2_0, s2_0);

    let (mut s2_4, mut s2_5, mut s2_6, mut s2_7): (uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t);
    s2_4 = vdupq_n_u16(0);
    (s2_5, s2_6, s2_7) = (s2_4, s2_4, s2_4);

    let num_iter: usize = len >> 2;
    let mut rem: c_int = (len & 3) as c_int;

    for _ in 0..num_iter {
        let d0: uint8x16_t = vld1q_u8(buf);
        let d1: uint8x16_t = vld1q_u8(buf.add(16));
        let d2: uint8x16_t = vld1q_u8(buf.add(32));
        let d3: uint8x16_t = vld1q_u8(buf.add(48));

        vst1q_u8(dst, d0);
        vst1q_u8(dst.add(16), d1);
        vst1q_u8(dst.add(32), d2);
        vst1q_u8(dst.add(48), d3);
        dst = dst.add(64);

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

        adacc_prev = adacc;
        buf = buf.add(64);
    }

    s3acc = vshlq_n_u32(s3acc, 6);

    if rem != 0 {
        let mut s3acc_0: uint32x4_t = vdupq_n_u32(0);
        while rem != 0 {
            rem -= 1;
            let d0: uint8x16_t = vld1q_u8(buf);
            vst1q_u8(dst, d0);
            dst = dst.add(16);
            let adler: uint16x8_t;
            adler = vpaddlq_u8(d0);
            s2_6 = vaddw_u8(s2_6, vget_low_u8(d0));
            s2_7 = vaddw_high_u8(s2_7, d0);
            adacc = vpadalq_u16(adacc, adler);
            s3acc_0 = vaddq_u32(s3acc_0, adacc_prev);
            adacc_prev = adacc;
            buf = buf.add(16);
        }

        s3acc_0 = vshlq_n_u32(s3acc_0, 4);
        s3acc = vaddq_u32(s3acc_0, s3acc);
    }

    let t0_t3: uint16x8x4_t = vld1q_u16_x4(taps.0.as_ptr());
    let t4_t7: uint16x8x4_t = vld1q_u16_x4(taps.0.as_ptr().add(32));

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

    let (adacc2, s2acc2, r#as): (uint32x2_t, uint32x2_t, uint32x2_t);
    s2acc = vaddq_u32(s2acc, s3acc);
    adacc2 = vpadd_u32(vget_low_u32(adacc), vget_high_u32(adacc));
    s2acc2 = vpadd_u32(vget_low_u32(s2acc), vget_high_u32(s2acc));
    r#as = vpadd_u32(adacc2, s2acc2);
    s[0] = vget_lane_u32(r#as, 0);
    s[1] = vget_lane_u32(r#as, 1);
}

#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
#[inline(always)]
unsafe fn NEON_accum32(s: &mut [u32; 2], mut buf: *const u8, len: usize) {
    let mut adacc: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc_0: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc_1: uint32x4_t = vdupq_n_u32(0);
    let mut s2acc_2: uint32x4_t = vdupq_n_u32(0);

    adacc = vsetq_lane_u32(s[0], adacc, 0);
    s2acc = vsetq_lane_u32(s[1], s2acc, 0);

    let mut s3acc: uint32x4_t = vdupq_n_u32(0);
    let mut adacc_prev: uint32x4_t = adacc;

    let (mut s2_0, mut s2_1, mut s2_2, mut s2_3): (uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t);
    s2_0 = vdupq_n_u16(0);
    (s2_1, s2_2, s2_3) = (s2_0, s2_0, s2_0);

    let (mut s2_4, mut s2_5, mut s2_6, mut s2_7): (uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t);
    s2_4 = vdupq_n_u16(0);
    (s2_5, s2_6, s2_7) = (s2_4, s2_4, s2_4);

    let num_iter: usize = len >> 2;
    let mut rem: c_int = (len & 3) as c_int;

    for _ in 0..num_iter {
        let d0_d3: uint8x16x4_t = vld1q_u8_x4(buf);

        /* Unfortunately it doesn't look like there's a direct sum 8 bit to 32
         * bit instruction, we'll have to make due summing to 16 bits first */
        let (hsum, hsum_fold): (uint16x8x2_t, uint16x8x2_t);
        hsum = uint16x8x2_t(vpaddlq_u8(d0_d3.0), vpaddlq_u8(d0_d3.1));

        hsum_fold = uint16x8x2_t(vpadalq_u8(hsum.0, d0_d3.2), vpadalq_u8(hsum.1, d0_d3.3));

        adacc = vpadalq_u16(adacc, hsum_fold.0);
        s3acc = vaddq_u32(s3acc, adacc_prev);
        adacc = vpadalq_u16(adacc, hsum_fold.1);

        /* If we do straight widening additions to the 16 bit values, we don't incur
         * the usual penalties of a pairwise add. We can defer the multiplications
         * until the very end. These will not overflow because we are incurring at
         * most 408 loop iterations (NMAX / 64), and a given lane is only going to be
         * summed into once. This means for the maximum input size, the largest value
         * we will see is 255 * 102 = 26010, safely under uint16 max */
        s2_0 = vaddw_u8(s2_0, vget_low_u8(d0_d3.0));
        s2_1 = vaddw_high_u8(s2_1, d0_d3.0);
        s2_2 = vaddw_u8(s2_2, vget_low_u8(d0_d3.1));
        s2_3 = vaddw_high_u8(s2_3, d0_d3.1);
        s2_4 = vaddw_u8(s2_4, vget_low_u8(d0_d3.2));
        s2_5 = vaddw_high_u8(s2_5, d0_d3.2);
        s2_6 = vaddw_u8(s2_6, vget_low_u8(d0_d3.3));
        s2_7 = vaddw_high_u8(s2_7, d0_d3.3);

        adacc_prev = adacc;
        buf = buf.add(64);
    }

    s3acc = vshlq_n_u32(s3acc, 6);

    if rem != 0 {
        let mut s3acc_0: uint32x4_t = vdupq_n_u32(0);
        while rem != 0 {
            rem -= 1;
            let d0: uint8x16_t = vld1q_u8(buf);
            let adler: uint16x8_t;
            adler = vpaddlq_u8(d0);
            s2_6 = vaddw_u8(s2_6, vget_low_u8(d0));
            s2_7 = vaddw_high_u8(s2_7, d0);
            adacc = vpadalq_u16(adacc, adler);
            s3acc_0 = vaddq_u32(s3acc_0, adacc_prev);
            adacc_prev = adacc;
            buf = buf.add(16);
        }

        s3acc_0 = vshlq_n_u32(s3acc_0, 4);
        s3acc = vaddq_u32(s3acc_0, s3acc);
    }

    let t0_t3: uint16x8x4_t = vld1q_u16_x4(taps.0.as_ptr());
    let t4_t7: uint16x8x4_t = vld1q_u16_x4(taps.0.as_ptr().add(32));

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

    let (adacc2, s2acc2, r#as): (uint32x2_t, uint32x2_t, uint32x2_t);
    s2acc = vaddq_u32(s2acc, s3acc);
    adacc2 = vpadd_u32(vget_low_u32(adacc), vget_high_u32(adacc));
    s2acc2 = vpadd_u32(vget_low_u32(s2acc), vget_high_u32(s2acc));
    r#as = vpadd_u32(adacc2, s2acc2);
    s[0] = vget_lane_u32(r#as, 0);
    s[1] = vget_lane_u32(r#as, 1);
}

/* The intrinsics of core::arch::arm are not stable yet, so this leaves the vectors to the compiler. */
#[cfg(target_arch = "arm")]
#[inline(always)]
unsafe fn NEON_accum32_copy(s: &mut [u32; 2], mut dst: *mut u8, mut buf: *const u8, len: usize) {
    let mut adacc: u32 = s[0];
    let mut s2acc: u32 = s[1];

    let mut s3acc: u32 = 0;
    let mut adacc_prev: u32 = adacc;

    let mut s2: [u16; 64] = [0; 64];

    let num_iter: usize = len >> 2;
    let mut rem: c_int = (len & 3) as c_int;

    for _ in 0..num_iter {
        let d: &[u8; 64] = &*(buf as *const [u8; 64]);
        *(dst as *mut [u8; 64]) = *d;
        dst = dst.add(64);
        let mut hsum: u32 = 0;
        for k in 0..64 {
            hsum += d[k] as u32;
            s2[k] += d[k] as u16;
        }
        adacc += hsum;
        s3acc += adacc_prev;

        adacc_prev = adacc;
        buf = buf.add(64);
    }

    s3acc <<= 6;

    if rem != 0 {
        let mut s3acc_0: u32 = 0;
        while rem != 0 {
            rem -= 1;
            let d: &[u8; 16] = &*(buf as *const [u8; 16]);
            *(dst as *mut [u8; 16]) = *d;
            dst = dst.add(16);
            let mut adler: u32 = 0;
            for k in 0..16 {
                adler += d[k] as u32;
                s2[k + 48] += d[k] as u16;
            }
            adacc += adler;
            s3acc_0 += adacc_prev;
            adacc_prev = adacc;
            buf = buf.add(16);
        }

        s3acc_0 <<= 4;
        s3acc += s3acc_0;
    }

    for k in 0..64 {
        s2acc += taps.0[k] as u32 * s2[k] as u32;
    }

    s[0] = adacc;
    s[1] = s2acc + s3acc;
}

#[cfg(target_arch = "arm")]
#[inline(always)]
unsafe fn NEON_accum32(s: &mut [u32; 2], mut buf: *const u8, len: usize) {
    let mut adacc: u32 = s[0];
    let mut s2acc: u32 = s[1];

    let mut s3acc: u32 = 0;
    let mut adacc_prev: u32 = adacc;

    let mut s2: [u16; 64] = [0; 64];

    let num_iter: usize = len >> 2;
    let mut rem: c_int = (len & 3) as c_int;

    for _ in 0..num_iter {
        let d: &[u8; 64] = &*(buf as *const [u8; 64]);
        let mut hsum: u32 = 0;
        for k in 0..64 {
            hsum += d[k] as u32;
            s2[k] += d[k] as u16;
        }
        adacc += hsum;
        s3acc += adacc_prev;

        adacc_prev = adacc;
        buf = buf.add(64);
    }

    s3acc <<= 6;

    if rem != 0 {
        let mut s3acc_0: u32 = 0;
        while rem != 0 {
            rem -= 1;
            let d: &[u8; 16] = &*(buf as *const [u8; 16]);
            let mut adler: u32 = 0;
            for k in 0..16 {
                adler += d[k] as u32;
                s2[k + 48] += d[k] as u16;
            }
            adacc += adler;
            s3acc_0 += adacc_prev;
            adacc_prev = adacc;
            buf = buf.add(16);
        }

        s3acc_0 <<= 4;
        s3acc += s3acc_0;
    }

    for k in 0..64 {
        s2acc += taps.0[k] as u32 * s2[k] as u32;
    }

    s[0] = adacc;
    s[1] = s2acc + s3acc;
}

unsafe fn NEON_handle_tail(pair: &mut [u32; 2], buf: *const u8, len: usize) {
    for i in 0..len {
        pair[0] = pair[0].wrapping_add(*buf.add(i as usize) as u32);
        pair[1] = pair[1].wrapping_add(pair[0]);
    }
}

#[inline(always)]
unsafe fn adler32_fold_copy_impl<const COPY: bool>(mut adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    /* split Adler-32 into component sums */
    let sum2: u32 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if len == 1 {
        if COPY {
            *dst = *src;
        }
        return adler32_len_1(adler, src, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if src.is_null() {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if len < 16 {
        if COPY {
            return adler32_copy_len_16(adler, src, dst, len, sum2);
        } else {
            return adler32_len_16(adler, src, len, sum2);
        }
    }

    let mut pair: [u32; 2] = [0; 2];
    let mut n: c_int = NMAX as c_int;
    let mut done: c_uint = 0;

    /* Split Adler-32 into component sums, it can be supplied by
     * the caller sites (e.g. in a PNG file).
     */
    pair[0] = adler;
    pair[1] = sum2;

    /* If memory is not SIMD aligned, do scalar sums to an aligned
     * offset, provided that doing so doesn't completely eliminate
     * SIMD operation. Aligned loads are still faster on ARM, even
     * though there's no explicit aligned load instruction. Note:
     * on Android and iOS, their ABIs specify stricter alignment
     * requirements for the 2,3,4x register ld1 variants. Clang for
     * these platforms emits an alignment hint in the instruction for exactly
     * 256 bits. Several ARM SIPs have small penalties for cacheline
     * crossing loads as well (so really 512 bits is the optimal alignment
     * of the buffer). 32 bytes should strike a balance, though. Clang and
     * GCC on Linux will not emit this hint in the encoded instruction and
     * it's unclear how many SIPs will benefit from it. For Android/iOS, we
     * fallback to 4x loads and 4x stores, instead. In the copying variant we
     * do this anyway, as ld1x4 seems to block ILP when stores are in the mix */
    let align_offset: c_uint = (src as usize & 31) as c_uint;
    let mut align_adj: c_uint = if align_offset != 0 { 32 - align_offset } else { 0 };

    if align_offset != 0 && len >= (16 + align_adj) as usize {
        NEON_handle_tail(&mut pair, src, align_adj as usize);

        if COPY {
            let mut src_noalias: *const u8 = src;
            let mut dst_noalias: *mut u8 = dst;
            let mut cpy_len: c_uint = align_adj;

            while cpy_len != 0 {
                cpy_len -= 1;
                *dst_noalias = *src_noalias;
                dst_noalias = dst_noalias.add(1);
                src_noalias = src_noalias.add(1);
            }
        }

        n -= align_adj as c_int;
        done += align_adj;
    } else {
        /* If here, we failed the len criteria test, it wouldn't be
         * worthwhile to do scalar aligning sums */
        align_adj = 0;
    }

    while (done as usize) < len {
        let remaining: c_int = (len - done as usize) as c_int;
        n = MIN!(remaining, if done == align_adj { n } else { NMAX as c_int });

        if n < 16 {
            break;
        }

        if COPY {
            NEON_accum32_copy(&mut pair, dst.add(done as usize), src.add(done as usize), n as usize >> 4);
        } else {
            NEON_accum32(&mut pair, src.add(done as usize), n as usize >> 4);
        }

        pair[0] %= BASE;
        pair[1] %= BASE;

        let actual_nsums: c_int = (n >> 4) << 4;
        done += actual_nsums as c_uint;
    }

    /* Handle the tail elements. */
    if (done as usize) < len {
        NEON_handle_tail(&mut pair, src.add(done as usize), len - done as usize);
        if COPY {
            let mut src_noalias: *const u8 = src.add(done as usize);
            let mut dst_noalias: *mut u8 = dst.add(done as usize);
            while done as usize != len {
                done += 1;
                *dst_noalias = *src_noalias;
                dst_noalias = dst_noalias.add(1);
                src_noalias = src_noalias.add(1);
            }
        }
        pair[0] %= BASE;
        pair[1] %= BASE;
    }

    /* D = B * 65536 + A, see: https://en.wikipedia.org/wiki/Adler-32. */
    (pair[1] << 16) | pair[0]
}

pub unsafe fn adler32_neon(adler: u32, src: *const u8, len: usize) -> u32 {
    adler32_fold_copy_impl::<false>(adler, null_mut(), src, len)
}

pub unsafe fn adler32_fold_copy_neon(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    if !dst.is_null() { adler32_fold_copy_impl::<true>(adler, dst, src, len) } else { adler32_fold_copy_impl::<false>(adler, dst, src, len) }
}
