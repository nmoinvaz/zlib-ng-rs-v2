/* insert_string_sse42.rs -- insert_string integer hash variant using SSE4.2's CRC instructions
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::insert_string_tpl::*;
use crate::zutil::*;
#[cfg(all(feature = "x86_sse42_crc_intrin", target_arch = "x86"))]
use core::arch::x86::_mm_crc32_u32;
#[cfg(all(feature = "x86_sse42_crc_intrin", target_arch = "x86_64"))]
use core::arch::x86_64::_mm_crc32_u32;
use core::ffi::c_uint;

#[cfg(feature = "x86_sse42_crc_intrin")]
macro_rules! HASH_CALC {
    ($s:expr, $h:expr, $val:expr) => {
        $h = _mm_crc32_u32($h, $val)
    };
}
#[cfg(not(feature = "x86_sse42_crc_intrin"))]
macro_rules! HASH_CALC {
    ($s:expr, $h:expr, $val:expr) => {
        core::arch::asm!("crc32 {0:e}, {1:e}", inout(reg) $h, in(reg) $val, options(nomem, nostack))
    };
}
macro_rules! HASH_CALC_VAR {
    ($s:expr, $h:ident) => {
        $h
    };
}
macro_rules! HASH_CALC_VAR_INIT {
    ($h:ident) => {
        let mut $h: u32 = 0;
    };
}

insert_string_tpl!(#[target_feature(enable = "sse4.2")] update_hash_sse42, insert_string_sse42, quick_insert_string_sse42);
