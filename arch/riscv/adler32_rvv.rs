/* adler32_rvv.rs - RVV version of adler32
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use core::arch::asm;
use core::ptr::{copy_nonoverlapping, null_mut};

#[inline]
unsafe fn adler32_rvv_impl<const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut src: *const u8, len: usize) -> u32 {
    /* split Adler-32 into component sums */
    let mut sum2: u32 = (adler >> 16) & 0xffff;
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
            copy_nonoverlapping(src, dst, len);
        }
        return adler32_len_16(adler, src, len, sum2);
    }

    let mut left: usize = len;
    let mut vl: usize;
    asm!(".option push", ".option arch, +v", "vsetvli {vl}, zero, e8, m1, ta, ma", ".option pop",
         vl = out(reg) vl, options(nomem, nostack));
    vl = if vl > 256 { 256 } else { vl };

    /*
     * We accumulate 8-bit data, and to prevent overflow, we have to use a 32-bit accumulator.
     * However, adding 8-bit data into a 32-bit accumulator isn't efficient. We use 16-bit & 32-bit
     * accumulators to boost performance.
     *
     * The block_size is the largest multiple of vl that <= 256, because overflow would occur when
     * vl > 256 (255 * 256 <= UINT16_MAX).
     *
     * We accumulate 8-bit data into a 16-bit accumulator and then
     * move the data into the 32-bit accumulator at the last iteration.
     */
    let block_size: usize = (256 / vl) * vl;
    let nmax_limit: usize = NMAX as usize / block_size;
    let cnt: usize = 0;
    let (sum2_sum, adler_sum): (usize, usize);

    /* v4 is v_buf32_accu, v8 is v_adler32_prev_accu, v2 is v_buf16_accu and v1 is v_buf8 */
    asm!(
        ".option push",
        ".option arch, +v",
        "vsetvli zero, {vl}, e32, m4, ta, ma",
        "vmv.v.x v4, zero",
        "vmv.v.x v8, zero",
        "bltu {left}, {block_size}, 4f",
        "2:",
        "vsetvli zero, {vl}, e16, m2, ta, ma",
        "vmv.v.x v2, zero",
        "mv {subprob}, {block_size}",
        "3:",
        "vsetvli zero, {vl}, e8, m1, ta, ma",
        "vle8.v v1, ({src})",
        ".if {COPY}",
        "vse8.v v1, ({dst})",
        "add {dst}, {dst}, {vl}",
        ".endif",
        "vsetvli zero, {vl}, e16, m2, ta, ma",
        "vwaddu.wv v8, v8, v2",
        "vsetvli zero, {vl}, e8, m1, ta, ma",
        "vwaddu.wv v2, v2, v1",
        "add {src}, {src}, {vl}",
        "sub {subprob}, {subprob}, {vl}",
        "bnez {subprob}, 3b",
        "vsetvli zero, {vl}, e32, m4, ta, ma",
        "vmacc.vx v8, {steps}, v4",
        "vsetvli zero, {vl}, e16, m2, ta, ma",
        "vwaddu.wv v4, v4, v2",
        "sub {left}, {left}, {block_size}",
        /* do modulo once each block of NMAX size */
        "addi {cnt}, {cnt}, 1",
        "bltu {cnt}, {nmax_limit}, 7f",
        "vsetvli zero, {vl}, e32, m4, ta, ma",
        "vremu.vx v8, v8, {base}",
        "vremu.vx v4, v4, {base}",
        "li {cnt}, 0",
        "7:",
        "bgeu {left}, {block_size}, 2b",
        "4:",
        /* the left len <= 256 now, we can use 16-bit accum safely */
        "vsetvli zero, {vl}, e16, m2, ta, ma",
        "vmv.v.x v2, zero",
        "mv {res}, {left}",
        "bltu {left}, {vl}, 6f",
        "5:",
        "vsetvli zero, {vl}, e8, m1, ta, ma",
        "vle8.v v1, ({src})",
        ".if {COPY}",
        "vse8.v v1, ({dst})",
        "add {dst}, {dst}, {vl}",
        ".endif",
        "vsetvli zero, {vl}, e16, m2, ta, ma",
        "vwaddu.wv v8, v8, v2",
        "vsetvli zero, {vl}, e8, m1, ta, ma",
        "vwaddu.wv v2, v2, v1",
        "add {src}, {src}, {vl}",
        "sub {left}, {left}, {vl}",
        "bgeu {left}, {vl}, 5b",
        "6:",
        "divu {res}, {res}, {vl}",
        "vsetvli zero, {vl}, e32, m4, ta, ma",
        "vmacc.vx v8, {res}, v4",
        "vremu.vx v8, v8, {base}",
        "vsetvli zero, {vl}, e16, m2, ta, ma",
        "vwaddu.wv v4, v4, v2",

        /* v12 is v_seq, v_rev_seq and v_sum32_accu */
        "vsetvli zero, {vl}, e32, m4, ta, ma",
        "vid.v v12",
        "vrsub.vx v12, v12, {vl}",
        "vmul.vv v12, v4, v12",

        "vmul.vx v16, v8, {vl}",
        "vadd.vv v12, v12, v16",

        "vmv.s.x v1, zero",
        "vredsum.vs v1, v12, v1",
        "vmv.x.s {sum2_sum}, v1",

        "vmv.s.x v1, zero",
        "vredsum.vs v1, v4, v1",
        "vmv.x.s {adler_sum}, v1",
        ".option pop",
        vl = in(reg) vl,
        block_size = in(reg) block_size,
        steps = in(reg) block_size / vl,
        base = in(reg) BASE as usize,
        nmax_limit = in(reg) nmax_limit,
        cnt = inout(reg) cnt => _,
        left = inout(reg) left,
        COPY = const COPY as usize,
        dst = inout(reg) dst,
        src = inout(reg) src,
        subprob = out(reg) _,
        res = out(reg) _,
        sum2_sum = lateout(reg) sum2_sum,
        adler_sum = lateout(reg) adler_sum,
        out("v1") _, out("v2") _, out("v3") _, out("v4") _, out("v5") _, out("v6") _, out("v7") _,
        out("v8") _, out("v9") _, out("v10") _, out("v11") _, out("v12") _, out("v13") _, out("v14") _,
        out("v15") _, out("v16") _, out("v17") _, out("v18") _, out("v19") _,
        options(nostack),
    );

    let sum2_sum: u32 = sum2_sum as u32 % BASE;

    sum2 = (sum2 as usize).wrapping_add((sum2_sum as usize).wrapping_add((adler as usize).wrapping_mul((len - left) % BASE as usize))) as u32;

    let adler_sum: u32 = adler_sum as u32 % BASE;

    adler += adler_sum;

    sum2 %= BASE;
    adler %= BASE;

    while left != 0 {
        left -= 1;
        if COPY {
            *dst = *src;
            dst = dst.add(1);
        }
        adler = adler.wrapping_add(*src as u32);
        src = src.add(1);
        sum2 = sum2.wrapping_add(adler);
    }

    sum2 %= BASE;
    adler %= BASE;

    adler | (sum2 << 16)
}

pub unsafe fn adler32_fold_copy_rvv(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler32_rvv_impl::<true>(adler, dst, src, len)
}

pub unsafe fn adler32_rvv(adler: u32, buf: *const u8, len: usize) -> u32 {
    adler32_rvv_impl::<false>(adler, null_mut(), buf, len)
}
