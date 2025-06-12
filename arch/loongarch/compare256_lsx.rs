/* compare256_lsx.rs -- LSX version of compare256, based on Intel SSE implementation
 * Copyright Adam Stylinski <kungfujesus06@gmail.com>
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::ctz;
use crate::lsxintrin_ext::*;
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_int, c_uchar, c_uint};

/* Set a bit for each of the 16 bytes that are identical. */
#[inline]
#[target_feature(enable = "lsx")]
unsafe fn cmp_mask(src0: *const u8, src1: *const u8) -> c_uint {
    let mask: c_uint;
    asm!(
        "vld $vr0, {src0}, 0",
        "vld $vr1, {src1}, 0",
        "vseq.b $vr0, $vr0, $vr1",
        lsx_movemask_b!("{mask}", 0, 0),
        src0 = in(reg) src0,
        src1 = in(reg) src1,
        mask = lateout(reg) mask,
        out("$vr0") _, out("$vr1") _,
        options(pure, readonly, nostack),
    );
    mask
}

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn compare256_lsx_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;
    let align_offset: c_int = (src0 as usize & 15) as c_int;
    let end0: *const u8 = src0.add(256);
    let end1: *const u8 = src1.add(256);

    /* Do the first load unaligned, than all subsequent ones we have at least
     * one aligned load. Sadly aligning both loads is probably unrealistic */
    let mut mask: c_uint = cmp_mask(src0, src1);

    /* Compiler _may_ turn this branch into a ptest + movemask,
     * since a lot of those uops are shared and fused */
    if mask != 0xFFFF {
        let match_byte: u32 = ctz(!mask) as u32;
        return len + match_byte;
    }

    let align_adv: c_int = 16 - align_offset;
    len += align_adv as u32;
    src0 = src0.add(align_adv as usize);
    src1 = src1.add(align_adv as usize);

    /* Do a flooring division (should just be a shift right) */
    let num_iter: c_int = ((256 - len) / 16) as c_int;

    for _ in 0..num_iter {
        mask = cmp_mask(src0, src1);

        /* Compiler _may_ turn this branch into a ptest + movemask,
         * since a lot of those uops are shared and fused */
        if mask != 0xFFFF {
            let match_byte: u32 = ctz(!mask) as u32;
            return len + match_byte;
        }

        len += 16;
        src0 = src0.add(16);
        src1 = src1.add(16);
    }

    if align_offset != 0 {
        src0 = end0.sub(16);
        src1 = end1.sub(16);
        len = 256 - 16;

        mask = cmp_mask(src0, src1);

        if mask != 0xFFFF {
            let match_byte: u32 = ctz(!mask) as u32;
            return len + match_byte;
        }
    }

    256
}

#[target_feature(enable = "lsx")]
pub unsafe fn compare256_lsx(src0: *const u8, src1: *const u8) -> u32 {
    compare256_lsx_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "lsx")] longest_match_lsx, compare256_lsx_static, false);
match_tpl!(#[target_feature(enable = "lsx")] longest_match_slow_lsx, compare256_lsx_static, true);
