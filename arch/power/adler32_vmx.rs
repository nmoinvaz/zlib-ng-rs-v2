/* adler32_vmx.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Copyright (C) 2017-2023 Mika T. Lindqvist <postmaster@raasu.org>
 * Copyright (C) 2021 Adam Stylinski <kungfujesus06@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zbuild::*;
use core::arch::asm;
use core::ffi::{c_int, c_uint};
use core::ptr::{copy_nonoverlapping, null_mut};

#[repr(align(16))]
struct aligned16<T>(T);

#[inline]
unsafe fn vmx_handle_head_or_tail(pair: &mut [u32; 16], buf: *const u8, len: usize) {
    for i in 0..len {
        pair[0] += *buf.add(i as usize) as u32;
        pair[1] += pair[0];
    }
}

unsafe fn vmx_accum32(s: &mut aligned16<[u32; 16]>, mut buf: *const u8, len: usize) {
    /* Different taps for the separable components of sums */
    static t0: aligned16<[u8; 16]> = aligned16([64, 63, 62, 61, 60, 59, 58, 57, 56, 55, 54, 53, 52, 51, 50, 49]);
    static t1: aligned16<[u8; 16]> = aligned16([48, 47, 46, 45, 44, 43, 42, 41, 40, 39, 38, 37, 36, 35, 34, 33]);
    static t2: aligned16<[u8; 16]> = aligned16([32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17]);
    static t3: aligned16<[u8; 16]> = aligned16([16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);

    let adacc: aligned16<[u32; 4]> = aligned16([s.0[0], 0, 0, 0]);
    let s2acc: aligned16<[u32; 4]> = aligned16([s.0[1], 0, 0, 0]);

    let num_iter: usize = len / 4;
    let rem: usize = len & 3;

    asm!(
        "lvx 0, 0, {t0}",
        "lvx 9, 0, {t1}",
        "lvx 10, 0, {t2}",
        "lvx 11, 0, {t3}",
        "lvx 1, 0, {adacc}",
        "lvx 2, 0, {s2acc}",
        /* s3acc, s3acc_0, adacc_prev and adacc_prev_0 */
        "vxor 3, 3, 3",
        "vxor 8, 8, 8",
        "vor 5, 1, 1",
        "vxor 12, 12, 12",
        /* s2acc_0, s2acc_1 and s2acc_2 */
        "vxor 4, 4, 4",
        "vxor 13, 13, 13",
        "vxor 14, 14, 14",
        /* Maintain a running sum of a second half, this might help use break yet another
         * data dependency bubble in the sum */
        "vxor 15, 15, 15",
        "cmpwi 0, {num_iter}, 0",
        "beq 0, 3f",
        "mtctr {num_iter}",
        "2:",
        "lvx 16, 0, {buf}",
        "lvx 17, {c16}, {buf}",
        "lvx 18, {c32}, {buf}",
        "lvx 19, {c48}, {buf}",
        /* The core operation of the loop, basically
         * what is being unrolled below */
        "vsum4ubs 1, 16, 1",
        "vadduwm 3, 3, 5",
        "vadduwm 8, 8, 12",
        "vmsumubm 2, 0, 16, 2",
        /* interleave dependent sums in here */
        "vsum4ubs 15, 17, 15",
        "vmsumubm 4, 9, 17, 4",
        "vsum4ubs 1, 18, 1",
        "vmsumubm 13, 10, 18, 13",
        "vmsumubm 14, 11, 19, 14",
        "vsum4ubs 15, 19, 15",
        "vor 5, 1, 1",
        "vor 12, 15, 15",
        "addi {buf}, {buf}, 64",
        "bdnz 2b",
        "3:",
        "vadduwm 1, 1, 15",
        "vadduwm 3, 3, 8",
        "vspltisw 7, 6",
        "vslw 3, 3, 7",
        "cmpwi 0, {rem}, 0",
        "beq 0, 5f",
        "vspltisw 7, 4",
        "vadduwm 5, 12, 5",
        "vslw 5, 5, 7",
        "mtctr {rem}",
        "4:",
        "lvx 16, 0, {buf}",
        "vsum4ubs 1, 16, 1",
        "vadduwm 3, 3, 5",
        "vmsumubm 2, 11, 16, 2",
        "vslw 5, 1, 7",
        "addi {buf}, {buf}, 16",
        "bdnz 4b",
        "5:",
        /* Sum up independent second sums */
        "vadduwm 2, 2, 4",
        "vadduwm 14, 13, 14",
        "vadduwm 2, 2, 14",
        "vadduwm 2, 2, 3",
        "vsldoi 6, 1, 1, 8",
        "vsldoi 7, 2, 2, 8",
        "vadduwm 1, 1, 6",
        "vadduwm 2, 2, 7",
        "vsldoi 6, 1, 1, 4",
        "vsldoi 7, 2, 2, 4",
        "vadduwm 1, 1, 6",
        "vadduwm 2, 2, 7",
        "stvewx 1, 0, {s}",
        "stvewx 2, {c4}, {s}",
        t0 = in(reg) &raw const t0,
        t1 = in(reg) &raw const t1,
        t2 = in(reg) &raw const t2,
        t3 = in(reg) &raw const t3,
        adacc = in(reg) &raw const adacc,
        s2acc = in(reg) &raw const s2acc,
        s = in(reg) &raw mut s.0,
        num_iter = in(reg) num_iter,
        rem = in(reg) rem,
        c4 = in(reg_nonzero) 4usize,
        c16 = in(reg_nonzero) 16usize,
        c32 = in(reg_nonzero) 32usize,
        c48 = in(reg_nonzero) 48usize,
        buf = inout(reg_nonzero) buf,
        out("v0") _,
        out("v1") _,
        out("v2") _,
        out("v3") _,
        out("v4") _,
        out("v5") _,
        out("v6") _,
        out("v7") _,
        out("v8") _,
        out("v9") _,
        out("v10") _,
        out("v11") _,
        out("v12") _,
        out("v13") _,
        out("v14") _,
        out("v15") _,
        out("v16") _,
        out("v17") _,
        out("v18") _,
        out("v19") _,
        out("ctr") _,
        out("cr0") _,
        options(nostack),
    );
}

#[inline]
unsafe fn adler32_impl(mut adler: u32, buf: *const u8, len: usize) -> u32 {
    let sum2: u32;
    let mut pair: aligned16<[u32; 16]> = aligned16([0; 16]);
    let mut n: c_int = NMAX as c_int;
    let mut done: c_uint = 0;
    let mut i: c_uint;

    /* Split Adler-32 into component sums, it can be supplied by
     * the caller sites (e.g. in a PNG file).
     */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;
    pair.0[0] = adler;
    pair.0[1] = sum2;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        return adler32_copy_len_1::<false>(adler, null_mut(), buf, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        return adler32_copy_len_16::<false>(adler, null_mut(), buf, len, sum2);
    }

    // Align buffer
    let mut al: c_uint = 0;
    if buf as usize & 0xf != 0 {
        al = 16 - (buf as usize & 0xf) as c_uint;
        if al as usize > len {
            al = len as c_uint;
        }
        vmx_handle_head_or_tail(&mut pair.0, buf, al as usize);

        done += al;
        /* Rather than rebasing, we can reduce the max sums for the
         * first round only */
        n -= al as c_int;
    }
    i = al;
    while (i as usize) < len {
        let remaining: c_int = (len - i as usize) as c_int;
        n = MIN!(remaining, if i == al { n } else { NMAX as c_int });

        if n < 16 {
            break;
        }

        vmx_accum32(&mut pair, buf.add(i as usize), n as usize / 16);
        pair.0[0] %= BASE;
        pair.0[1] %= BASE;

        done = done.wrapping_add((n / 16) as c_uint * 16);
        i = i.wrapping_add(n as c_uint);
    }

    /* Handle the tail elements. */
    if (done as usize) < len {
        vmx_handle_head_or_tail(&mut pair.0, buf.add(done as usize), len - done as usize);
        pair.0[0] %= BASE;
        pair.0[1] %= BASE;
    }

    /* D = B * 65536 + A, see: https://en.wikipedia.org/wiki/Adler-32. */
    (pair.0[1] << 16) | pair.0[0]
}

pub unsafe fn adler32_vmx(adler: u32, buf: *const u8, len: usize) -> u32 {
    adler32_impl(adler, buf, len)
}

/* VMX stores can have higher latency than optimized memcpy */
pub unsafe fn adler32_copy_vmx(mut adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler = adler32_impl(adler, src, len);
    copy_nonoverlapping(src, dst, len);
    adler
}
