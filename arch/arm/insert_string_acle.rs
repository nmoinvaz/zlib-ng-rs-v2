/* insert_string_acle.rs -- insert_string integer hash variant using ACLE's CRC instructions
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::acle_intrins::*;
use crate::deflate::*;
use crate::insert_string_tpl::*;
use crate::zutil::*;
use core::ffi::c_uint;

macro_rules! HASH_CALC {
    ($s:expr, $h:expr, $val:expr) => {
        $h = __crc32w(0, $val)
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

insert_string_tpl!(#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))] update_hash_acle, insert_string_acle, quick_insert_string_acle);
