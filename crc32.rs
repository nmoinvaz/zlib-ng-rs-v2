/* crc32.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2022 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * This interleaved implementation of a CRC makes use of pipelined multiple
 * arithmetic-logic units, commonly found in modern CPU cores. It is due to
 * Kadatch and Jenkins (2010). See doc/crc-doc.1.0.pdf in this distribution.
 */

use crate::crc32_braid_tbl::crc_table;
use crate::crc32_p::crc32_copy_small;
use crate::functable::FUNCTABLE_CALL;
use crate::zbuild::UNLIKELY;
use crate::zutil::CRC32_INITIAL_VALUE;
use core::ffi::c_uchar;
#[cfg(feature = "zlib_compat")]
use core::ffi::{c_uint, c_ulong};
use core::ptr::null_mut;

/* ========================================================================= */

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("get_crc_table")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_get_crc_table")))]
pub unsafe extern "C" fn get_crc_table() -> *const u32 {
    crc_table.as_ptr()
}

/* crc32 function meant for short buffers like gzip headers */
pub unsafe fn crc32_small(crc: u32, buf: *const u8, len: usize) -> u32 {
    if UNLIKELY(len >= 32) {
        return FUNCTABLE_CALL!(crc32)(crc, buf, len);
    }

    !crc32_copy_small::<32, false>(!crc, null_mut(), buf, len)
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_z"))]
pub unsafe extern "C" fn crc32_z(crc: c_ulong, buf: *const c_uchar, len: usize) -> c_ulong {
    if buf.is_null() {
        return CRC32_INITIAL_VALUE as c_ulong;
    }
    FUNCTABLE_CALL!(crc32)(crc as u32, buf, len) as c_ulong
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32_z"))]
pub unsafe extern "C" fn crc32_z(crc: u32, buf: *const c_uchar, len: usize) -> u32 {
    if buf.is_null() {
        return CRC32_INITIAL_VALUE;
    }
    FUNCTABLE_CALL!(crc32)(crc, buf, len)
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32"))]
pub unsafe extern "C" fn crc32(crc: c_ulong, buf: *const c_uchar, len: c_uint) -> c_ulong {
    if buf.is_null() {
        return CRC32_INITIAL_VALUE as c_ulong;
    }
    FUNCTABLE_CALL!(crc32)(crc as u32, buf, len as usize) as c_ulong
}
#[cfg(not(feature = "zlib_compat"))]
#[deprecated(note = "zng_crc32() is deprecated, use zng_crc32_z() instead.")]
#[unsafe(export_name = SYMBOL!("zng_crc32"))]
pub unsafe extern "C" fn crc32(crc: u32, buf: *const c_uchar, len: u32) -> u32 {
    if buf.is_null() {
        return CRC32_INITIAL_VALUE;
    }
    FUNCTABLE_CALL!(crc32)(crc, buf, len as usize)
}
