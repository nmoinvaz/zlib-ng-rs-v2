/* adler32_msa.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Copyright (C) 2017-2026 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zbuild::UNLIKELY;
use core::arch::asm;
use core::ptr::{copy_nonoverlapping, null_mut};

#[cfg(target_pointer_width = "64")]
macro_rules! PTR_ADDIU {
    () => { "daddiu" };
}
#[cfg(target_pointer_width = "32")]
macro_rules! PTR_ADDIU {
    () => { "addiu" };
}

#[repr(align(16))]
struct aligned<T>(T);

#[inline(always)]
unsafe fn msa_accum32(s: *mut u32, buf: *const u8, len: usize) {
    static tc0: aligned<[u8; 16]> = aligned([16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    let mut adacc: aligned<[u64; 2]> = aligned([0; 2]);
    let mut s2acc: aligned<[u64; 2]> = aligned([0; 2]);
    /* The sums start at zero and the incoming s1 enters s2 here, so the vector work does not wait on the
     * previous call's checksum */
    *s.add(1) += (len * 16) as u32 * *s;
    asm!(
        ".set push",
        ".set msa",
        "ld.b $w0, 0({tc0})",
        "ldi.w $w1, 0",
        "ldi.w $w2, 0",
        "beqz {len}, 3f",
        "2:",
        "ld.b $w3, 0({buf})",
        "dotp_u.h $w4, $w0, $w3",
        "slli.w $w5, $w1, 4",
        "addv.w $w2, $w2, $w5",
        "hadd_u.w $w4, $w4, $w4",
        "addv.w $w2, $w2, $w4",
        "hadd_u.h $w3, $w3, $w3",
        "hadd_u.w $w3, $w3, $w3",
        "addv.w $w1, $w1, $w3",
        concat!(PTR_ADDIU!(), " {buf}, {buf}, 16"),
        concat!(PTR_ADDIU!(), " {len}, {len}, -1"),
        "bnez {len}, 2b",
        "3:",
        "hadd_u.d $w1, $w1, $w1",
        "hadd_u.d $w2, $w2, $w2",
        "st.d $w1, 0({adacc})",
        "st.d $w2, 0({s2acc})",
        ".set pop",
        tc0 = in(reg) &tc0,
        adacc = in(reg) &mut adacc,
        s2acc = in(reg) &mut s2acc,
        buf = inout(reg) buf => _,
        len = inout(reg) len => _,
        out("$f0") _, out("$f1") _, out("$f2") _, out("$f3") _, out("$f4") _, out("$f5") _,
        options(nostack),
    );
    *s = ((*s as u64 + adacc.0[0] + adacc.0[1]) % BASE as u64) as u32; /* Horizontal add and modulo */
    *s.add(1) = ((*s.add(1) as u64 + s2acc.0[0] + s2acc.0[1]) % BASE as u64) as u32; /* Horizontal add and modulo */
}

pub unsafe fn adler32_msa(mut adler: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let sum2: u32;
    let mut pair: [u32; 2] = [0; 2];
    /* Split Adler-32 into component sums, it can be supplied by
     * the caller sites (e.g. in a PNG file).     */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;
    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        return adler32_copy_tail::<1, false>(adler, null_mut(), buf, 1, sum2, true);
    }
    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        return adler32_copy_tail::<15, false>(adler, null_mut(), buf, len, sum2, true);
    }

    pair[0] = adler;
    pair[1] = sum2;

    // Align buffer
    let align_diff: usize = MIN!(ALIGN_DIFF!(buf, 16), len);
    let mut n: usize = NMAX as usize;
    if align_diff != 0 {
        let [pair0, pair1] = &mut pair;
        adler32_copy_align::<15, false>(pair0, null_mut(), buf, align_diff, pair1);

        buf = buf.add(align_diff);
        len -= align_diff;
        n -= align_diff;
    }

    while len >= 16 {
        n = MIN!(len, n);

        msa_accum32(pair.as_mut_ptr(), buf, n / 16);

        let k: usize = (n / 16) * 16;
        buf = buf.add(k);
        len -= k;
        n = NMAX as usize;
    }
    /* Process tail (len < 16).  */
    adler32_copy_tail::<15, false>(pair[0], null_mut(), buf, len, pair[1], len != 0 || align_diff != 0)
}

/* MSA stores can have higher latency than optimized memcpy */
pub unsafe fn adler32_copy_msa(mut adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler = adler32_msa(adler, src, len);
    copy_nonoverlapping(src, dst, len);
    adler
}
