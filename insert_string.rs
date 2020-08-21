/* insert_string_c -- insert_string variant for c
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::insert_string_tpl::insert_string_tpl;
use crate::zutil::*;
use core::ffi::c_uint;

/* ===========================================================================
 * Update a hash value with the given input byte
 * IN  assertion: all calls to to UPDATE_HASH are made with consecutive
 *    input characters, so that a running hash key can be computed from the
 *    previous key instead of complete recalculation each time.
 */
const HASH_SLIDE: u32 = 16; // Number of bits to slide hash

macro_rules! UPDATE_HASH {
    ($s:expr, $h:expr, $val:expr) => {
        $h = $val.wrapping_mul(2654435761) >> HASH_SLIDE
    };
}

insert_string_tpl!(insert_string_c, quick_insert_string_c);
