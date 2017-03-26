/* Optimized slide_hash for PowerPC processors with VMX instructions
 * Copyright (C) 2017-2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use core::arch::asm;

#[repr(align(16))]
struct aligned16<T>(T);

#[inline]
unsafe fn slide_hash_chain(table: *mut Pos, entries: u32, wsize: u16) {
    let vmx_wsize: aligned16<[u16; 8]> = aligned16([wsize; 8]);

    asm!(
        "lvx 1, 0, {vmx_wsize}",
        "mtctr {chunks}",
        "2:",
        "lvx 0, 0, {p}",
        "vsubuhs 0, 0, 1",
        "stvx 0, 0, {p}",
        "addi {p}, {p}, 16",
        "bdnz 2b",
        vmx_wsize = in(reg) &raw const vmx_wsize,
        chunks = in(reg) entries as usize / 8,
        p = inout(reg_nonzero) table => _,
        out("v0") _,
        out("v1") _,
        out("ctr") _,
        options(nostack),
    );
}

pub unsafe fn slide_hash_vmx(s: *mut deflate_state) {
    let wsize: u16 = (*s).w_size as u16;

    slide_hash_chain((*s).head, HASH_SIZE, wsize);
    slide_hash_chain((*s).prev, wsize as u32, wsize);
}
