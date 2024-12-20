/* deflate_rle.rs -- compress data using RLE strategy of deflation algorithm
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::compare256_rle::*;
use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar};

#[inline]
unsafe fn compare256_rle(src0: *const u8, src1: *const u8) -> u32 {
    if OPTIMAL_CMP == 8 {
        return compare256_rle_8(src0, src1);
    }
    #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
    return compare256_rle_64(src0, src1);
    #[cfg(all(any(feature = "have_builtin_ctz", target_env = "msvc"), not(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))))]
    return compare256_rle_32(src0, src1);
    #[cfg(not(any(feature = "have_builtin_ctz", feature = "have_builtin_ctzll", target_env = "msvc")))]
    compare256_rle_16(src0, src1)
}

/* ===========================================================================
 * For Z_RLE, simply look for runs of bytes, generate matches only of distance
 * one.  Do not maintain a hash table.  (It will be regenerated if this run of
 * deflate switches away from Z_RLE.)
 */
pub unsafe fn deflate_rle(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut bflush: c_int = 0;  /* set if current block must be flushed */
    let mut scan: *mut c_uchar; /* scan goes up to strend for length of run */
    let mut match_len: u32 = 0;

    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need STD_MAX_MATCH bytes
         * for the longest run, plus one for the unrolled loop.
         */
        if (*s).lookahead <= STD_MAX_MATCH {
            fill_window(s);
            if (*s).lookahead <= STD_MAX_MATCH && flush == Z_NO_FLUSH {
                return need_more;
            }
            if (*s).lookahead == 0 {
                break; /* flush the current block */
            }
        }

        /* See how many times the previous byte repeats */
        if (*s).lookahead >= STD_MIN_MATCH && (*s).strstart > 0 {
            scan = (*s).window.add((*s).strstart as usize - 1);
            if *scan == *scan.add(1) && *scan.add(1) == *scan.add(2) {
                match_len = compare256_rle(scan, scan.add(3)) + 2;
                match_len = MIN!(match_len, (*s).lookahead);
                match_len = MIN!(match_len, STD_MAX_MATCH);
            }
            Assert!(scan.add(match_len as usize) <= (*s).window.add((*s).window_size as usize).sub(1), c"wild scan");
        }

        /* Emit match if have run of STD_MIN_MATCH or longer, else emit literal */
        if match_len >= STD_MIN_MATCH {
            Assert!((*s).strstart <= u16::MAX as u32, c"strstart should fit in uint16_t");
            check_match(s, (*s).strstart as Pos, ((*s).strstart - 1) as Pos, match_len as c_int);

            bflush = zng_tr_tally_dist(s, 1, match_len - STD_MIN_MATCH);

            (*s).lookahead -= match_len;
            (*s).strstart += match_len;
            match_len = 0;
        } else {
            /* No match, output a literal byte */
            bflush = zng_tr_tally_lit(s, *(*s).window.add((*s).strstart as usize));
            (*s).lookahead -= 1;
            (*s).strstart += 1;
        }
        if bflush != 0 {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = 0;
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).sym_next != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}
