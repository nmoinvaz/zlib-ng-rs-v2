/* compare256.rs -- 256 byte memory comparison with match length return
 * Copyright (C) 2020 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::compare256_p::*;
use crate::deflate::*;
use crate::match_tpl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};

// Set optimal COMPARE256 function variant
#[inline(always)]
unsafe fn COMPARE256(src0: *const u8, src1: *const u8) -> u32 {
    if OPTIMAL_CMP == 8 {
        return compare256_8(src0, src1);
    }
    #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64")))]
    return compare256_64(src0, src1);
    #[cfg(all(any(feature = "have_builtin_ctz", target_env = "msvc"), not(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64")))))]
    return compare256_32(src0, src1);
    #[cfg(not(any(feature = "have_builtin_ctz", feature = "have_builtin_ctzll", target_env = "msvc")))]
    compare256_16(src0, src1)
}

pub unsafe fn compare256_c(src0: *const u8, src1: *const u8) -> u32 {
    COMPARE256(src0, src1)
}

// Generate longest_match_c
match_tpl!(longest_match_c, COMPARE256, false);

// Generate longest_match_slow_c
match_tpl!(longest_match_slow_c, COMPARE256, true);
