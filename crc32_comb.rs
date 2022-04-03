/* crc32_comb.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012, 2016, 2018 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Thanks to Rodney Brown <rbrown64@csc.com.au> for his contribution of faster
 * CRC methods: exclusive-oring 32 bits of data at a time, and pre-computing
 * tables for updating the shift register in one step with three exclusive-ors
 * instead of four steps with four exclusive-ors.  This results in about a
 * factor of two increase in speed on a Power PC G4 (PPC7455) using gcc -O3.
 */

use crate::crc32_comb_tbl::*;
use crate::crc32_p::*;
use crate::zconf::*;
#[cfg(feature = "zlib_compat")]
use core::ffi::c_ulong;

/* ========================================================================= */
unsafe fn crc32_combine_(mut crc1: u32, crc2: u32, mut len2: z_off64_t) -> u32 {
    if len2 > 0 {
        /* operator for 2^n zeros repeats every GF2_DIM n values */
        let mut n: usize = 0;
        while len2 != 0 {
            if len2 & 1 != 0 {
                crc1 = gf2_matrix_times((&raw const crc_comb[n]) as *const u32, crc1);
            }
            n = (n + 1) % GF2_DIM;
            len2 >>= 1;
        }
    }
    crc1 ^ crc2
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
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32_combine"))]
pub unsafe extern "C" fn crc32_combine64(crc1: u32, crc2: u32, len2: z_off64_t) -> u32 {
    crc32_combine_(crc1, crc2, len2)
}

/* ========================================================================= */
unsafe fn crc32_combine_gen_(op: *mut u32, mut len2: z_off64_t) {
    let mut row: u32;
    let mut i: usize;

    /* if len2 is zero or negative, return the identity matrix */
    if len2 <= 0 {
        row = 1;
        for j in 0..GF2_DIM {
            *op.add(j) = row;
            row <<= 1;
        }
        return;
    }

    /* at least one bit in len2 is set -- find it, and copy the operator
       corresponding to that position into op */
    i = 0;
    loop {
        if len2 & 1 != 0 {
            for j in 0..GF2_DIM {
                *op.add(j) = crc_comb[i][j];
            }
            break;
        }
        len2 >>= 1;
        i = (i + 1) % GF2_DIM;
    }

    /* for each remaining bit set in len2 (if any), multiply op by the operator
       corresponding to that position */
    loop {
        len2 >>= 1;
        i = (i + 1) % GF2_DIM;
        if len2 == 0 {
            break;
        }
        if len2 & 1 != 0 {
            for j in 0..GF2_DIM {
                *op.add(j) = gf2_matrix_times((&raw const crc_comb[i]) as *const u32, *op.add(j));
            }
        }
    }
}

/* ========================================================================= */
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_combine_gen"))]
pub unsafe extern "C" fn crc32_combine_gen(op: *mut u32, len2: z_off_t) {
    crc32_combine_gen_(op, len2 as z_off64_t);
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("crc32_combine_gen64")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_crc32_combine_gen")))]
pub unsafe extern "C" fn crc32_combine_gen64(op: *mut u32, len2: z_off64_t) {
    crc32_combine_gen_(op, len2);
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("crc32_combine_op")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_crc32_combine_op")))]
pub unsafe extern "C" fn crc32_combine_op(crc1: u32, crc2: u32, op: *const u32) -> u32 {
    gf2_matrix_times(op, crc1) ^ crc2
}
