/*
 * LSX optimized hash slide, based on Intel SSE implementation
 *
 * Copyright (C) 2017 Intel Corporation
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * Authors:
 *   Arjan van de Ven   <arjan@linux.intel.com>
 *   Jim Kukunas        <james.t.kukunas@linux.intel.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::deflate::*;
use core::arch::asm;

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn slide_hash_chain(table0: *mut Pos, table1: *mut Pos, entries0: u32, entries1: u32, wsize: u16) {
    let mut entries: u32;
    let mut table: *mut Pos;

    let mut on_chain: i32 = 0;

    loop {
        table = if on_chain != 0 { table1 } else { table0 };
        entries = if on_chain != 0 { entries1 } else { entries0 };

        table = table.add(entries as usize);
        table = table.wrapping_sub(16);

        /* ZALLOC allocates this pointer unless the user chose a custom allocator.
         * Our alloc function is aligned to 64 byte boundaries */
        asm!(
            "vreplgr2vr.h $vr0, {wsize}",
            "2:",
            "vld $vr1, {table}, 0",
            "vld $vr2, {table}, 16",
            "vssub.hu $vr1, $vr1, $vr0",
            "vssub.hu $vr2, $vr2, $vr0",
            "vst $vr1, {table}, 0",
            "vst $vr2, {table}, 16",
            "addi.d {table}, {table}, -32",
            "addi.w {entries}, {entries}, -16",
            "bnez {entries}, 2b",
            wsize = in(reg) wsize,
            table = inout(reg) table => _,
            entries = inout(reg) entries => _,
            out("$vr0") _, out("$vr1") _, out("$vr2") _,
            options(nostack),
        );

        on_chain += 1;
        if on_chain > 1 {
            return;
        }
    }
}

#[target_feature(enable = "lsx")]
pub unsafe fn slide_hash_lsx(s: *mut deflate_state) {
    Assert!((*s).w_size <= u16::MAX as u32, c"w_size should fit in uint16_t");
    let wsize: u16 = (*s).w_size as u16;

    debug_assert!((*s).head as usize & 15 == 0);
    debug_assert!((*s).prev as usize & 15 == 0);

    slide_hash_chain((*s).head, (*s).prev, HASH_SIZE, wsize as u32, wsize);
}
