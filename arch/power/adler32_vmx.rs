/* adler32_vmx.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Copyright (C) 2017-2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_int, c_uchar, c_uint};

#[repr(align(16))]
struct aligned16<T>(T);

#[inline]
unsafe fn vmx_handle_head_or_tail(pair: &mut [u32; 2], buf: *const c_uchar, len: usize) {
    for i in 0..len {
        pair[0] += *buf.add(i) as u32;
        pair[1] += pair[0];
    }
}

unsafe fn vmx_accum32(s: &mut [u32; 2], mut buf: *const c_uchar, len: usize) {
    static tc0: aligned16<[u8; 16]> = aligned16([16, 15, 14, 13, 12, 11, 10,  9,  8,  7,  6,  5,  4,  3,  2,  1]);

    let mut adacc: aligned16<[u32; 4]> = aligned16([s[0], 0, 0, 0]);
    let mut s2acc: aligned16<[u32; 4]> = aligned16([s[1], 0, 0, 0]);

    asm!(
        "lvx 0, 0, {t0}",
        "lvx 1, 0, {adacc}",
        "lvx 2, 0, {s2acc}",
        "vspltisb 7, 1",
        "vspltish 8, 1",
        "vspltisw 9, 4",
        "mtctr {len}",
        "2:",
        "lvx 3, 0, {buf}",
        /* sum2 = t0 * d0 */
        "vmuloub 4, 0, 3",
        "vmuleub 5, 0, 3",
        "vadduhm 4, 4, 5",
        /* s2acc += adacc << 4 */
        "vslw 5, 1, 9",
        "vadduwm 2, 2, 5",
        /* s2acc += vec_hadduw(sum2) */
        "vmulouh 5, 4, 8",
        "vmuleuh 6, 4, 8",
        "vadduwm 5, 5, 6",
        "vadduwm 2, 2, 5",
        /* adacc += vec_hadduw(vec_hadduh(d0)) */
        "vmuloub 5, 3, 7",
        "vmuleub 6, 3, 7",
        "vadduhm 4, 5, 6",
        "vmulouh 5, 4, 8",
        "vmuleuh 6, 4, 8",
        "vadduwm 5, 5, 6",
        "vadduwm 1, 1, 5",
        "addi {buf}, {buf}, 16",
        "bdnz 2b",
        "stvx 1, 0, {adacc}",
        "stvx 2, 0, {s2acc}",
        t0 = in(reg) &raw const tc0,
        adacc = in(reg) &raw mut adacc,
        s2acc = in(reg) &raw mut s2acc,
        len = in(reg) len,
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
        out("ctr") _,
        options(nostack),
    );

    s[0] = adacc.0[0].wrapping_add(adacc.0[1]).wrapping_add(adacc.0[2]).wrapping_add(adacc.0[3]); /* Horizontal add */
    s[1] = s2acc.0[0].wrapping_add(s2acc.0[1]).wrapping_add(s2acc.0[2]).wrapping_add(s2acc.0[3]); /* Horizontal add */
}

pub unsafe fn adler32_vmx(mut adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    let sum2: u32;
    let mut pair: [u32; 2] = [0; 2];
    let mut n: c_int = NMAX as c_int;
    let mut done: c_uint = 0;
    let mut i: c_uint;

    /* Split Adler-32 into component sums, it can be supplied by
     * the caller sites (e.g. in a PNG file).
     */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;
    pair[0] = adler;
    pair[1] = sum2;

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
        vmx_handle_head_or_tail(&mut pair, buf, al as usize);
        pair[0] %= BASE;
        pair[1] %= BASE;

        done += al;
    }
    i = al;
    while (i as usize) < len {
        if i.wrapping_add(n as c_uint) as usize > len {
            n = (len - i as usize) as c_int;
        }

        if n < 16 {
            break;
        }

        vmx_accum32(&mut pair, buf.add(i as usize), n as usize / 16);
        pair[0] %= BASE;
        pair[1] %= BASE;

        done = done.wrapping_add((n / 16) as c_uint * 16);
        i = i.wrapping_add(n as c_uint);
    }

    /* Handle the tail elements. */
    if (done as usize) < len {
        vmx_handle_head_or_tail(&mut pair, buf.add(done as usize), len - done as usize);
        pair[0] %= BASE;
        pair[1] %= BASE;
    }

    /* D = B * 65536 + A, see: https://en.wikipedia.org/wiki/Adler-32. */
    (pair[1] << 16) | pair[0]
}
