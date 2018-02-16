/* crc_pclmulqdq.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::crc_folding::*;
use crate::crc32::crc32;
use crate::deflate::*;
use crate::x86::x86_cpu_has_pclmulqdq;
use crate::zutil::*;
use core::ffi::{c_long, c_uchar, c_ulong};
use core::ptr::copy_nonoverlapping;

pub unsafe fn crc_reset(s: *mut deflate_state) {
    if x86_cpu_has_pclmulqdq != 0 {
        crc_fold_init(s);
        return;
    }
    (*(*s).strm).adler = crc32(0, core::ptr::null(), 0) as _;
}

pub unsafe fn crc_finalize(s: *mut deflate_state) {
    if x86_cpu_has_pclmulqdq != 0 {
        (*(*s).strm).adler = crc_fold_512to32(s) as _;
    }
}

pub unsafe fn copy_with_crc(strm: *mut z_stream, dst: *mut c_uchar, size: c_ulong) {
    if x86_cpu_has_pclmulqdq != 0 {
        crc_fold_copy((*strm).state as *mut deflate_state, dst, (*strm).next_in, size as c_long);
        return;
    }
    copy_nonoverlapping((*strm).next_in, dst, size as usize);
    (*strm).adler = crc32((*strm).adler as u32, dst, size as u32) as _;
}
