/*
 * LASX optimized hash slide, based on Intel AVX2 implementation
 *
 * Copyright (C) 2017 Intel Corporation
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * Authors:
 *   Arjan van de Ven   <arjan@linux.intel.com>
 *   Jim Kukunas        <james.t.kukunas@linux.intel.com>
 *   Mika T. Lindqvist  <postmaster@raasu.org>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::deflate::*;
use core::arch::asm;

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn slide_hash_chain(mut table: *mut Pos, entries: u32, wsize: u16) {
    table = table.add(entries as usize);
    table = table.wrapping_sub(32);

    asm!(
        "xvreplgr2vr.h $xr0, {wsize}",
        "2:",
        "xvld $xr1, {table}, 0",
        "xvld $xr2, {table}, 32",
        "xvssub.hu $xr1, $xr1, $xr0",
        "xvssub.hu $xr2, $xr2, $xr0",
        "xvst $xr1, {table}, 0",
        "xvst $xr2, {table}, 32",
        "addi.d {table}, {table}, -64",
        "addi.w {entries}, {entries}, -32",
        "bnez {entries}, 2b",
        wsize = in(reg) wsize,
        table = inout(reg) table => _,
        entries = inout(reg) entries => _,
        out("$xr0") _, out("$xr1") _, out("$xr2") _,
        options(nostack),
    );
}

#[target_feature(enable = "lasx")]
pub unsafe fn slide_hash_lasx(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE, slide);
    slide_hash_chain((*s).prev, (*s).w_size, slide);
}

#[target_feature(enable = "lasx")]
pub unsafe fn slide_hash_head_lasx(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE, slide);
}
