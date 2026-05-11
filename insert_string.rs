/* insert_string.rs -- make insert_string functions from static inlined functions
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::insert_string_p::{insert_string_roll_static, insert_string_static};
use core::ffi::c_uchar;

pub unsafe fn insert_string(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    insert_string_static(s, window, str, count);
}

pub unsafe fn insert_string_roll(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    insert_string_roll_static(s, window, str, count);
}
