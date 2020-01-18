/* insert_string_acle.rs -- insert_string variant using ACLE's CRC instructions
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::crc32_acle::__crc32w;
use crate::deflate::*;
use crate::insert_string_tpl::insert_string_tpl;
use crate::zutil::*;
use core::ffi::c_uint;

macro_rules! UPDATE_HASH {
    ($s:expr, $h:expr, $val:expr) => {
        $h = __crc32w(0, $val)
    };
}

insert_string_tpl!(insert_string_acle, quick_insert_string_acle);
