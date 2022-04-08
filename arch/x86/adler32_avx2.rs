/* adler32_avx2.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_avx2_p::*;
use crate::adler32_avx2_tpl::*;
use crate::adler32_p::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

adler32_avx2_tpl!(adler32_avx2, adler32_len_16, sub32);
adler32_avx2_tpl!(adler32_fold_copy_avx2, adler32_copy_len_16, copy_sub32, dst);

/*
#[target_feature(enable = "avx2")]
pub unsafe fn adler32_avx2(adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    if buf.is_null() {
        return 1;
    }
    if len == 0 {
        return adler;
    }
    adler32_fold_avx2(adler, buf, len)
}
*/
