/* insert_string.rs -- make insert_string functions from static inlined functions
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::insert_string_p::{insert_knuth_batch_head_static, insert_knuth_batch_static, insert_knuth_stepped_static, insert_roll_batch_static};
use core::ffi::c_uchar;

pub unsafe fn insert_knuth_batch(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    insert_knuth_batch_static(s, window, str, count);
}

pub unsafe fn insert_knuth_stepped(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32, step: u32) {
    insert_knuth_stepped_static(s, window, str, count, step);
}

pub unsafe fn insert_roll_batch(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    insert_roll_batch_static(s, window, str, count);
}

pub unsafe fn insert_knuth_batch_head(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    insert_knuth_batch_head_static(s, window, str, count);
}
