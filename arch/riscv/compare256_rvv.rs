/* compare256_rvv.rs - RVV version of compare256
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};

#[inline(always)]
unsafe fn compare256_rvv_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;
    let mut vl: usize;
    let mut found_diff: isize;

    loop {
        asm!(
            ".option push",
            ".option arch, +v",
            "vsetvli {vl}, {avl}, e8, m4, ta, ma",
            "vle8.v v8, ({src0})",
            "vle8.v v12, ({src1})",
            "vmsne.vv v0, v8, v12",
            "vfirst.m {found_diff}, v0",
            ".option pop",
            vl = out(reg) vl,
            avl = in(reg) (256 - len) as usize,
            src0 = in(reg) src0,
            src1 = in(reg) src1,
            found_diff = lateout(reg) found_diff,
            out("v0") _, out("v8") _, out("v9") _, out("v10") _, out("v11") _,
            out("v12") _, out("v13") _, out("v14") _, out("v15") _,
            options(pure, readonly, nostack),
        );
        if found_diff >= 0 {
            return len + found_diff as u32;
        }
        src0 = src0.add(vl);
        src1 = src1.add(vl);
        len += vl as u32;
        if len >= 256 {
            break;
        }
    }

    256
}

pub unsafe fn compare256_rvv(src0: *const u8, src1: *const u8) -> u32 {
    compare256_rvv_static(src0, src1)
}

match_tpl!(longest_match_rvv, compare256_rvv_static, false, false);
match_tpl!(longest_match_slow_knuth_rvv, compare256_rvv_static, true, false);
match_tpl!(longest_match_slow_roll_rvv, compare256_rvv_static, true, true);
