/* compare256_power9.rs - Power9 version of compare256
 * Copyright (C) 2019 Matheus Castanho <msc@linux.ibm.com>, IBM
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};

#[cfg(target_endian = "little")]
macro_rules! count_match {
    () => { "vctzlsbb {cmplen}, 0" };
}
#[cfg(target_endian = "big")]
macro_rules! count_match {
    () => { "vclzlsbb {cmplen}, 0" };
}

#[inline(always)]
unsafe fn compare256_power9_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 0;
    let mut cmplen: u32;

    loop {
        asm!(
            "lxv 32, 0({src0})",
            "lxv 33, 0({src1})",
            /* Compare 16 bytes at a time. Each byte of vc will be either
             * all ones or all zeroes, depending on the result of the comparison. */
            "vcmpneb 0, 0, 1",
            /* Since the index of matching bytes will contain only zeroes
             * on vc (since we used cmpne), counting the number of consecutive
             * bytes where LSB == 0 is the same as counting the length of the match. */
            count_match!(),
            src0 = in(reg_nonzero) src0,
            src1 = in(reg_nonzero) src1,
            cmplen = lateout(reg) cmplen,
            out("v0") _,
            out("v1") _,
            options(pure, readonly, nostack),
        );
        if cmplen != 16 {
            return len + cmplen;
        }

        src0 = src0.add(16);
        src1 = src1.add(16);
        len += 16;
        if len >= 256 {
            break;
        }
    }

    256
}

pub unsafe fn compare256_power9(src0: *const u8, src1: *const u8) -> u32 {
    compare256_power9_static(src0, src1)
}

match_tpl!(longest_match_power9, compare256_power9_static, false, false);
match_tpl!(longest_match_slow_knuth_power9, compare256_power9_static, true, false);
match_tpl!(longest_match_slow_roll_power9, compare256_power9_static, true, true);
