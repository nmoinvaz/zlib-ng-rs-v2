/* Optimized slide_hash for MIPS processors with MSA instructions
 * Copyright (C) 2026 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use core::arch::asm;

#[inline]
unsafe fn slide_hash_chain(table: *mut Pos, mut entries: u32, wsize: u16) {
    let mut p: *mut Pos = table;

    loop {
        /* Do the pointer arithmetic early to hopefully overlap the vector unit */
        let q: *mut Pos = p;
        p = p.wrapping_add(32);
        asm!(
            ".set push",
            ".set msa",
            "fill.h $w0, {wsize}",
            "ld.h $w1, 0({q})",
            "ld.h $w2, 16({q})",
            "ld.h $w3, 32({q})",
            "ld.h $w4, 48({q})",
            "subs_u.h $w1, $w1, $w0",
            "subs_u.h $w2, $w2, $w0",
            "subs_u.h $w3, $w3, $w0",
            "subs_u.h $w4, $w4, $w0",
            "st.h $w1, 0({q})",
            "st.h $w2, 16({q})",
            "st.h $w3, 32({q})",
            "st.h $w4, 48({q})",
            ".set pop",
            q = in(reg) q,
            wsize = in(reg) wsize as u32,
            out("$f0") _, out("$f1") _, out("$f2") _, out("$f3") _, out("$f4") _,
            options(nostack),
        );

        entries -= 32;
        if entries == 0 {
            break;
        }
    }
}

pub unsafe fn slide_hash_msa(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE as u32, slide);
    slide_hash_chain((*s).prev, (*s).w_size, slide);
}
