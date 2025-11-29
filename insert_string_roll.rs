/* insert_string_roll.rs -- insert_string rolling hash variant
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::insert_string_tpl::insert_string_tpl;
use crate::zutil::*;
use core::ffi::c_uint;

const HASH_SLIDE: u32 = 5;

macro_rules! HASH_CALC {
    ($h:expr, $val:expr) => {
        $h = ($h << HASH_SLIDE) ^ $val as u8 as u32
    };
}
macro_rules! HASH_CALC_VAR {
    ($s:expr, $h:ident) => {
        (*$s).ins_h
    };
}
macro_rules! HASH_CALC_VAR_INIT {
    ($h:ident) => {};
}
macro_rules! HASH_CALC_READ {
    ($val:ident, $strstart:expr) => {
        $val = *$strstart as u32
    };
}
const HASH_CALC_MASK: u32 = 32768 - 1;
const HASH_CALC_OFFSET: usize = STD_MIN_MATCH as usize - 1;

insert_string_tpl!(update_hash_roll, insert_string_roll, quick_insert_string_roll, quick_insert_value_roll);
