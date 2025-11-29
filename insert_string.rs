/* insert_string.rs -- insert_string integer hash variant
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::insert_string_tpl::*;
use crate::zutil::*;
use core::ffi::c_uint;

const HASH_SLIDE: u32 = 16;

macro_rules! HASH_CALC {
    ($h:expr, $val:expr) => {
        $h = $val.wrapping_mul(2654435761) >> HASH_SLIDE
    };
}
macro_rules! HASH_CALC_VAR {
    ($s:expr, $h:ident) => {
        $h
    };
}
macro_rules! HASH_CALC_VAR_INIT {
    ($h:ident) => {
        let mut $h: u32;
    };
}

insert_string_tpl!(update_hash, insert_string, quick_insert_string, quick_insert_value);
