/* crc32.rs -- crc32 folding interface
 * Copyright (C) 2021 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* crc32.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2022 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * This interleaved implementation of a CRC makes use of pipelined multiple
 * arithmetic-logic units, commonly found in modern CPU cores. It is due to
 * Kadatch and Jenkins (2010). See doc/crc-doc.1.0.pdf in this distribution.
 */

use crate::crc32_braid_p::z_word_t;
use crate::zbuild::OPTIMAL_CMP;
use crate::crc32_braid_tbl::crc_table;
use crate::functable::FUNCTABLE_CALL;
use crate::zutil::CRC32_INITIAL_VALUE;
use core::ffi::c_uchar;
#[cfg(feature = "zlib_compat")]
use core::ffi::{c_uint, c_ulong};

/* Size thresholds for Chorba algorithm variants */
pub const CHORBA_LARGE_THRESHOLD: usize = size_of::<z_word_t>() * 64 * 1024;
pub const CHORBA_MEDIUM_UPPER_THRESHOLD: usize = 32768;
pub const CHORBA_MEDIUM_LOWER_THRESHOLD: usize = 8192;
pub const CHORBA_SMALL_THRESHOLD_64BIT: usize = 72;
pub const CHORBA_SMALL_THRESHOLD: usize = if OPTIMAL_CMP == 64 { 72 } else { 80 };

/* a field of this type aligns the field after it to 16 bytes */
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct align16;

/* ========================================================================= */

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("get_crc_table")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_get_crc_table")))]
pub unsafe extern "C" fn get_crc_table() -> *const u32 {
    crc_table.as_ptr()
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
#[unsafe(export_name = SYMBOL!("zng_crc32"))]
pub unsafe extern "C" fn crc32(crc: u32, buf: *const c_uchar, len: u32) -> u32 {
    if buf.is_null() {
        return CRC32_INITIAL_VALUE;
    }
    FUNCTABLE_CALL!(crc32)(crc, buf, len as usize)
}
