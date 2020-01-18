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

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
macro_rules! UPDATE_HASH {
    ($s:expr, $h:expr, $val:expr) => {
        if (*$s).level < TRIGGER_LEVEL {
            $h = 3483 * ($val & 0xff) +
                 23081 * (($val >> 8) & 0xff) +
                 6954 * (($val >> 16) & 0xff) +
                 20947 * (($val >> 24) & 0xff);
        } else {
            $h = 25881 * ($val & 0xff) +
                 24674 * (($val >> 8) & 0xff) +
                 25811 * (($val >> 16) & 0xff);
        }
    };
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
macro_rules! UPDATE_HASH {
    ($s:expr, $h:expr, $val:expr) => {
        (*$s).ins_h = (((*$s).ins_h << (*$s).hash_shift) ^ ($val >> ((MIN_MATCH - 1) * 8))) & (*$s).hash_mask;
        $h = (*$s).ins_h;
    };
}

insert_string_tpl!(insert_string_c, quick_insert_string_c);
