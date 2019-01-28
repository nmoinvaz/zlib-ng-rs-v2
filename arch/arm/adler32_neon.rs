/* Copyright (C) 1995-2011, 2016 Mark Adler
 * Copyright (C) 2017 ARM Holdings Inc.
 * Author: Adenilson Cavalcanti <adenilson.cavalcanti@arm.com>
 *
 * This software is provided 'as-is', without any express or implied
 * warranty.  In no event will the authors be held liable for any damages
 * arising from the use of this software.
 * Permission is granted to anyone to use this software for any purpose,
 * including commercial applications, and to alter it and redistribute it
 * freely, subject to the following restrictions:
 * 1. The origin of this software must not be misrepresented; you must not
 *  claim that you wrote the original software. If you use this software
 *    in a product, an acknowledgment in the product documentation would be
 *    appreciated but is not required.
 * 2. Altered source versions must be plainly marked as such, and must not be
 *    misrepresented as being the original software.
 * 3. This notice may not be removed or altered from any source distribution.
 */

use crate::adler32_p::*;
#[cfg(target_arch = "aarch64")]
use core::arch::aarch64::*;
use core::ffi::{c_int, c_uchar, c_uint};

#[cfg(target_arch = "aarch64")]
unsafe fn NEON_accum32(s: &mut [u32; 2], mut buf: *const c_uchar, mut len: usize) {
    static taps: [u8; 32] = [
        32, 31, 30, 29, 28, 27, 26, 25,
        24, 23, 22, 21, 20, 19, 18, 17,
        16, 15, 14, 13, 12, 11, 10, 9,
        8, 7, 6, 5, 4, 3, 2, 1 ];

    let (adacc2, s2acc2, r#as): (uint32x2_t, uint32x2_t, uint32x2_t);
    let (t0, t1): (uint8x16_t, uint8x16_t) = (vld1q_u8(taps.as_ptr()), vld1q_u8(taps.as_ptr().add(16)));

    let (mut adacc, mut s2acc): (uint32x4_t, uint32x4_t) = (vdupq_n_u32(0), vdupq_n_u32(0));
    adacc = vsetq_lane_u32(s[0], adacc, 0);
    s2acc = vsetq_lane_u32(s[1], s2acc, 0);

    while len >= 2 {
        let (d0, d1): (uint8x16_t, uint8x16_t) = (vld1q_u8(buf), vld1q_u8(buf.add(16)));
        let (mut adler, mut sum2): (uint16x8_t, uint16x8_t);
        s2acc = vaddq_u32(s2acc, vshlq_n_u32(adacc, 5));
        adler = vpaddlq_u8(       d0);
        adler = vpadalq_u8(adler, d1);
        sum2 = vmull_u8(      vget_low_u8(t0), vget_low_u8(d0));
        sum2 = vmlal_u8(sum2, vget_high_u8(t0), vget_high_u8(d0));
        sum2 = vmlal_u8(sum2, vget_low_u8(t1), vget_low_u8(d1));
        sum2 = vmlal_u8(sum2, vget_high_u8(t1), vget_high_u8(d1));
        adacc = vpadalq_u16(adacc, adler);
        s2acc = vpadalq_u16(s2acc, sum2);
        len -= 2;
        buf = buf.add(32);
    }

    while len > 0 {
        let d0: uint8x16_t = vld1q_u8(buf);
        let (adler, mut sum2): (uint16x8_t, uint16x8_t);
        s2acc = vaddq_u32(s2acc, vshlq_n_u32(adacc, 4));
        adler = vpaddlq_u8(d0);
        sum2 = vmull_u8(      vget_low_u8(t1), vget_low_u8(d0));
        sum2 = vmlal_u8(sum2, vget_high_u8(t1), vget_high_u8(d0));
        adacc = vpadalq_u16(adacc, adler);
        s2acc = vpadalq_u16(s2acc, sum2);
        buf = buf.add(16);
        len -= 1;
    }

    adacc2 = vpadd_u32(vget_low_u32(adacc), vget_high_u32(adacc));
    s2acc2 = vpadd_u32(vget_low_u32(s2acc), vget_high_u32(s2acc));
    r#as = vpadd_u32(adacc2, s2acc2);
    s[0] = vget_lane_u32(r#as, 0);
    s[1] = vget_lane_u32(r#as, 1);
}

/* The intrinsics of core::arch::arm are not stable yet, so this leaves the vectors to the compiler. */
#[cfg(target_arch = "arm")]
unsafe fn NEON_accum32(s: &mut [u32; 2], mut buf: *const c_uchar, mut len: usize) {
    static taps: [u8; 32] = [
        32, 31, 30, 29, 28, 27, 26, 25,
        24, 23, 22, 21, 20, 19, 18, 17,
        16, 15, 14, 13, 12, 11, 10, 9,
        8, 7, 6, 5, 4, 3, 2, 1 ];

    let mut adacc: u32 = s[0];
    let mut s2acc: u32 = s[1];

    while len >= 2 {
        let d: &[u8; 32] = &*(buf as *const [u8; 32]);
        let mut adler: u32 = 0;
        let mut sum2: u32 = 0;
        s2acc += adacc << 5;
        for k in 0..32 {
            adler += d[k] as u32;
            sum2 += taps[k] as u32 * d[k] as u32;
        }
        adacc += adler;
        s2acc += sum2;
        len -= 2;
        buf = buf.add(32);
    }

    while len > 0 {
        let d: &[u8; 16] = &*(buf as *const [u8; 16]);
        let mut adler: u32 = 0;
        let mut sum2: u32 = 0;
        s2acc += adacc << 4;
        for k in 0..16 {
            adler += d[k] as u32;
            sum2 += taps[k + 16] as u32 * d[k] as u32;
        }
        adacc += adler;
        s2acc += sum2;
        buf = buf.add(16);
        len -= 1;
    }

    s[0] = adacc;
    s[1] = s2acc;
}

unsafe fn NEON_handle_tail(pair: &mut [u32; 2], buf: *const c_uchar, len: usize) {
    /* Oldie K&R code integration. */
    for i in 0..len {
        pair[0] += *buf.add(i) as u32;
        pair[1] += pair[0];
    }
}

pub unsafe fn adler32_neon(mut adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    /* split Adler-32 into component sums */
    let sum2: u32 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if len == 1 {
        return adler32_len_1(adler, buf, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if buf.is_null() {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if len < 16 {
        return adler32_len_16(adler, buf, len, sum2);
    }

    /* The largest prime smaller than 65536. */
    const M_BASE: u32 = 65521;
    /* This is the threshold where doing accumulation may overflow. */
    const M_NMAX: c_int = 5552;

    let mut pair: [u32; 2] = [0; 2];
    let mut n: c_int = M_NMAX;
    let mut done: c_uint = 0;
    /* Oldie K&R code integration. */
    let mut i: c_uint;

    /* Split Adler-32 into component sums, it can be supplied by
     * the caller sites (e.g. in a PNG file).
     */
    pair[0] = adler;
    pair[1] = sum2;

    i = 0;
    while (i as usize) < len {
        if i.wrapping_add(n as c_uint) as usize > len {
            n = (len - i as usize) as c_int;
        }

        if n < 16 {
            break;
        }

        NEON_accum32(&mut pair, buf.add(i as usize), n as usize / 16);
        pair[0] %= M_BASE;
        pair[1] %= M_BASE;

        done = done.wrapping_add((n / 16 * 16) as c_uint);
        i = i.wrapping_add(n as c_uint);
    }

    /* Handle the tail elements. */
    if (done as usize) < len {
        NEON_handle_tail(&mut pair, buf.add(done as usize), len - done as usize);
        pair[0] %= M_BASE;
        pair[1] %= M_BASE;
    }

    /* D = B * 65536 + A, see: https://en.wikipedia.org/wiki/Adler-32. */
    (pair[1] << 16) | pair[0]
}
