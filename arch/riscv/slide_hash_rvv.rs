/* slide_hash_rvv.rs - RVV version of slide_hash
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use core::arch::asm;

#[inline]
unsafe fn slide_hash_chain(mut table: *mut Pos, mut entries: u32, wsize: u16) {
    let mut vl: usize;
    while entries > 0 {
        asm!(
            ".option push",
            ".option arch, +v",
            "vsetvli {vl}, {entries}, e16, m4, ta, ma",
            "vle16.v v8, ({table})",
            "vssubu.vx v12, v8, {wsize}",
            "vse16.v v12, ({table})",
            ".option pop",
            vl = out(reg) vl,
            entries = in(reg) entries as usize,
            table = in(reg) table,
            wsize = in(reg) wsize as usize,
            out("v8") _, out("v9") _, out("v10") _, out("v11") _,
            out("v12") _, out("v13") _, out("v14") _, out("v15") _,
            options(nostack),
        );
        table = table.add(vl);
        entries -= vl as u32;
    }
}

pub unsafe fn slide_hash_rvv(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE, slide);
    slide_hash_chain((*s).prev, (*s).w_size, slide);
}

pub unsafe fn slide_hash_head_rvv(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE, slide);
}
