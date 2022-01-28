/* adler32_vmx.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Copyright (C) 2017-2021 Mika T. Lindqvist <postmaster@raasu.org>
 * Copyright (C) 2021 Adam Stylinski <kungfujesus06@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_int, c_uchar, c_uint};

#[repr(align(16))]
struct aligned16<T>(T);

#[inline]
unsafe fn vmx_handle_head_or_tail(pair: &mut [u32; 16], buf: *const c_uchar, len: usize) {
    for i in 0..len {
        pair[0] += *buf.add(i) as u32;
        pair[1] += pair[0];
    }
}

unsafe fn vmx_accum32(s: &mut aligned16<[u32; 16]>, mut buf: *const c_uchar, len: usize) {
    static t0: aligned16<[u8; 16]> = aligned16([16, 15, 14, 13, 12, 11, 10,  9,  8,  7,  6,  5,  4,  3,  2,  1]);

    let adacc: aligned16<[u32; 4]> = aligned16([s.0[0], 0, 0, 0]);
    /* The pair moves by one element, which goes the other way on little endian. */
    #[cfg(target_endian = "big")]
    let s2acc: aligned16<[u32; 4]> = aligned16([s.0[1], 0, 0, 0]);
    #[cfg(target_endian = "little")]
    let s2acc: aligned16<[u32; 4]> = aligned16([0, s.0[0], s.0[1], 0]);

    let num_iter: usize = len / 2;
    let rem: usize = len & 1;

    asm!(
        "lvx 0, 0, {t0}",
        "lvx 1, 0, {adacc}",
        "lvx 2, 0, {s2acc}",
        /* s3acc, s2acc_0 and adacc_0 */
        "vxor 3, 3, 3",
        "vxor 4, 4, 4",
        "vor 5, 1, 1",
        "cmpwi 0, {num_iter}, 0",
        "beq 0, 3f",
        "mtctr {num_iter}",
        "2:",
        "lvx 6, 0, {buf}",
        "lvx 7, {c16}, {buf}",
        "vsum4ubs 1, 6, 1",
        "vadduwm 3, 3, 5",
        "vmsumubm 2, 0, 6, 2",
        "vadduwm 3, 3, 1",
        "vsum4ubs 1, 7, 1",
        "vmsumubm 4, 0, 7, 4",
        "vor 5, 1, 1",
        "addi {buf}, {buf}, 32",
        "bdnz 2b",
        "3:",
        "cmpwi 0, {rem}, 0",
        "beq 0, 4f",
        "lvx 6, 0, {buf}",
        "vadduwm 3, 3, 1",
        "vmsumubm 2, 0, 6, 2",
        "vsum4ubs 1, 6, 1",
        "4:",
        /* s2acc += s2acc_0 + (s3acc << 4) */
        "vadduwm 2, 2, 4",
        "vspltisw 7, 4",
        "vslw 3, 3, 7",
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
        adacc = in(reg) &raw const adacc,
        s2acc = in(reg) &raw const s2acc,
        s = in(reg) &raw mut s.0,
        num_iter = in(reg) num_iter,
        rem = in(reg) rem,
        c4 = in(reg_nonzero) 4usize,
        c16 = in(reg_nonzero) 16usize,
        buf = inout(reg_nonzero) buf,
        out("v0") _,
        out("v1") _,
        out("v2") _,
        out("v3") _,
        out("v4") _,
        out("v5") _,
        out("v6") _,
        out("v7") _,
        out("ctr") _,
        out("cr0") _,
        options(nostack),
    );
}

pub unsafe fn adler32_vmx(mut adler: u32, buf: *const c_uchar, len: usize) -> u32 {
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
        return adler32_len_1(adler, buf, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        return adler32_len_16(adler, buf, len, sum2);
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
