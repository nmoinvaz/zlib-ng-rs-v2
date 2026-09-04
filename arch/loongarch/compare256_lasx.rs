/* compare256_lasx.rs -- LASX version of compare256, based on Intel AVX2 implementation
 * Copyright Mika T. Lindqvist  <postmaster@raasu.org>
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::zng_ctz32;
use crate::lasxintrin_ext::*;
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};

/* Set a bit for each of the 32 bytes that are identical. */
#[inline]
#[target_feature(enable = "lasx")]
unsafe fn cmp_mask(src0: *const u8, src1: *const u8) -> c_uint {
    let mask: c_uint;
    asm!(
        "xvld $xr0, {src0}, 0",
        "xvld $xr1, {src1}, 0",
        "xvseq.b $xr0, $xr0, $xr1", /* non-identical bytes = 00, identical bytes = FF */
        lasx_movemask_b!("{mask}", 0, 0, "{tmp}"),
        src0 = in(reg) src0,
        src1 = in(reg) src1,
        mask = out(reg) mask,
        tmp = out(reg) _,
        out("$xr0") _, out("$xr1") _,
        options(pure, readonly, nostack),
    );
    mask
}

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn compare256_lasx_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;

    loop {
        let mut mask: c_uint = cmp_mask(src0, src1);
        if mask != 0xFFFFFFFF {
            return len + zng_ctz32(!mask); /* Invert bits so identical = 0 */
        }

        src0 = src0.add(32);
        src1 = src1.add(32);
        len += 32;

        mask = cmp_mask(src0, src1);
        if mask != 0xFFFFFFFF {
            return len + zng_ctz32(!mask);
        }

        src0 = src0.add(32);
        src1 = src1.add(32);
        len += 32;
        if len >= 256 {
            break;
        }
    }

    256
}

#[target_feature(enable = "lasx")]
pub unsafe fn compare256_lasx(src0: *const u8, src1: *const u8) -> u32 {
    compare256_lasx_static(src0, src1)
}

match_tpl!(#[target_feature(enable = "lasx")] longest_match_lasx, compare256_lasx_static, false, false);
match_tpl!(#[target_feature(enable = "lasx")] longest_match_slow_knuth_lasx, compare256_lasx_static, true, false);
match_tpl!(#[target_feature(enable = "lasx")] longest_match_slow_roll_lasx, compare256_lasx_static, true, true);
