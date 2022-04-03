/* adler32_sse4.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_fold::*;
use crate::adler32_p::*;
use crate::adler32_sse42_tpl::adler32_sse42_tpl;
use crate::adler32_ssse3_p::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

pub unsafe fn adler32_fold_reset_sse42(adler: *mut adler32_fold, init_adler: u32) {
    (*adler).nsums = init_adler;
}

pub unsafe fn adler32_fold_final_sse42(adler: *mut adler32_fold) -> u32 {
    (*adler).nsums
}

adler32_sse42_tpl!(adler32_fold_sse42, adler32_len_16);
adler32_sse42_tpl!(adler32_fold_copy_sse42, adler32_copy_len_16, dst);
