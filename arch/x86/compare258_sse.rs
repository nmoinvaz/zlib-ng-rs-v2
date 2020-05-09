/* compare258_sse.rs -- SSE4.2 version of compare258
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Authors:
 *  Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *  Jim Guilford    <james.guilford@intel.com>
 *  Vinodh Gopal    <vinodh.gopal@intel.com>
 *     Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *  Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * Portions are Copyright (C) 2016 12Sided Technology, LLC.
 * Author:
 *  Phil Vachon     <pvachon@12sidedtech.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::match_p::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};

macro_rules! compare258_asm {
    ($ax:tt, $cx:tt, $dx:tt, $src0:expr, $src1:expr) => {{
        let mut ax: isize = 16;
        asm!(
            "2:",
            concat!("movdqu {xmm_src0}, [{src0} + ", $ax, " - 16]"),
            concat!("pcmpestri {xmm_src0}, [{src1} + ", $ax, " - 16], 0x18"),
            "jc 3f",
            concat!("add ", $ax, ", 16"),

            concat!("movdqu {xmm_src0}, [{src0} + ", $ax, " - 16]"),
            concat!("pcmpestri {xmm_src0}, [{src1} + ", $ax, " - 16], 0x18"),
            "jc 3f",
            concat!("add ", $ax, ", 16"),

            concat!("cmp ", $ax, ", 256 + 16"),
            "jb 2b",

            concat!("movzx ", $dx, ", word ptr [{src0} + ", $ax, " - 16]"),
            concat!("xor dx, [{src1} + ", $ax, " - 16]"),
            "jnz 4f",

            concat!("add ", $ax, ", 2"),
            "jmp 5f",
            "4:",
            concat!("rep bsf ", $cx, ", ", $dx),
            concat!("shr ", $cx, ", 3"),
            "3:",
            concat!("add ", $ax, ", ", $cx),
            "5:",
            src0 = in(reg) $src0,
            src1 = in(reg) $src1,
            xmm_src0 = out(xmm_reg) _,
            inout($ax) ax,
            inout($dx) 16_isize => _,
            out($cx) _,
            options(nostack, readonly),
        );
        (ax - 16) as i32
    }};
}

/* UNALIGNED_OK, SSE4.2 intrinsic comparison */
#[inline]
#[target_feature(enable = "sse4.2")]
unsafe fn compare258_unaligned_sse4_static(src0: *const c_uchar, src1: *const c_uchar) -> i32 {
    #[cfg(target_arch = "x86")]
    return compare258_asm!("eax", "ecx", "edx", src0, src1);
    #[cfg(target_arch = "x86_64")]
    return compare258_asm!("rax", "rcx", "rdx", src0, src1);
}

#[target_feature(enable = "sse4.2")]
pub unsafe fn compare258_unaligned_sse4(src0: *const c_uchar, src1: *const c_uchar) -> i32 {
    compare258_unaligned_sse4_static(src0, src1)
}

match_p!(#[target_feature(enable = "sse4.2")] longest_match_unaligned_sse4, compare258_unaligned_sse4_static);
