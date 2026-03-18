/* Copyright (C) 1995-2011, 2016 Mark Adler
 * Copyright (C) 2017 ARM Holdings Inc.
 * Copyright (C) 2025 Nathan Moinvaziri
 * Authors:
 *   Adenilson Cavalcanti <adenilson.cavalcanti@arm.com>
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Nathan Moinvaziri <nathan@nathanm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_neon_tpl::*;
use crate::adler32_p::*;
#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
use crate::neon_intrins::*;
use crate::zbuild::{OPTIMAL_CMP, UNLIKELY};
use core::ffi::c_int;
use core::ptr::{copy_nonoverlapping, null_mut};

#[repr(C, align(64))]
struct aligned64<T>(T);

adler32_neon_tpl!(true, #[inline] #[target_feature(enable = "neon,dotprod")]);

#[target_feature(enable = "neon,dotprod")]
pub unsafe fn adler32_neon_dotprod(adler: u32, src: *const u8, len: usize) -> u32 {
    adler32_copy_impl::<false>(adler, null_mut(), src, len)
}

#[target_feature(enable = "neon,dotprod")]
pub unsafe fn adler32_copy_neon_dotprod(mut adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    if OPTIMAL_CMP >= 32 {
        adler32_copy_impl::<true>(adler, dst, src, len)
    } else {
        /* Without unaligned access, interleaved stores get decomposed into byte ops */
        adler = adler32_neon_dotprod(adler, src, len);
        copy_nonoverlapping(src, dst, len);
        adler
    }
}
