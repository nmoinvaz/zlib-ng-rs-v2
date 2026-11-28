/* crc32_braid_comb.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * This interleaved implementation of a CRC makes use of pipelined multiple
 * arithmetic-logic units, commonly found in modern CPU cores. It is due to
 * Kadatch and Jenkins (2010). See doc/crc-doc.1.0.pdf in this distribution.
 */

use crate::crc32_braid_comb_p::*;
use crate::crc32_braid_tbl::x2n_table;
use crate::zconf::*;
#[cfg(feature = "zlib_compat")]
use core::ffi::c_ulong;

/* ========================================================================= */
unsafe fn crc32_combine_(crc1: u32, crc2: u32, len2: z_off64_t) -> u32 {
    if len2 < 0 {
        return 0;
    }
    multmodp(x2nmodp(len2, 3, &x2n_table), crc1) ^ crc2
}
unsafe fn crc32_combine_gen_(len2: z_off64_t) -> u32 {
    if len2 < 0 {
        return 0;
    }
    x2nmodp(len2, 3, &x2n_table)
}
unsafe fn crc32_combine_op_(crc1: u32, crc2: u32, op: u32) -> u32 {
    if op == 0 {
        return 0;
    }
    multmodp(op, crc1) ^ crc2
}

/* ========================================================================= */

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_combine"))]
pub unsafe extern "C" fn crc32_combine(crc1: c_ulong, crc2: c_ulong, len2: z_off_t) -> c_ulong {
    crc32_combine_(crc1 as u32, crc2 as u32, len2 as z_off64_t) as c_ulong
}
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_combine64"))]
pub unsafe extern "C" fn crc32_combine64(crc1: c_ulong, crc2: c_ulong, len2: z_off64_t) -> c_ulong {
    crc32_combine_(crc1 as u32, crc2 as u32, len2) as c_ulong
}
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_combine_gen"))]
pub unsafe extern "C" fn crc32_combine_gen(len2: z_off_t) -> c_ulong {
    crc32_combine_gen_(len2 as z_off64_t) as c_ulong
}
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_combine_gen64"))]
pub unsafe extern "C" fn crc32_combine_gen64(len2: z_off64_t) -> c_ulong {
    crc32_combine_gen_(len2) as c_ulong
}
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_combine_op"))]
pub unsafe extern "C" fn crc32_combine_op(crc1: c_ulong, crc2: c_ulong, op: c_ulong) -> c_ulong {
    crc32_combine_op_(crc1 as u32, crc2 as u32, op as u32) as c_ulong
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32_combine"))]
pub unsafe extern "C" fn crc32_combine64(crc1: u32, crc2: u32, len2: z_off64_t) -> u32 {
    crc32_combine_(crc1, crc2, len2)
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32_combine_gen"))]
pub unsafe extern "C" fn crc32_combine_gen(len2: z_off64_t) -> u32 {
    crc32_combine_gen_(len2)
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32_combine_op"))]
pub unsafe extern "C" fn crc32_combine_op(crc1: u32, crc2: u32, op: u32) -> u32 {
    crc32_combine_op_(crc1, crc2, op)
}

/* ========================================================================= */
