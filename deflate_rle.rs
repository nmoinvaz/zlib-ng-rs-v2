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
use crate::zmemory::zng_memread_2;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};

#[inline]
unsafe fn compare256_rle(src0: *const u8, src1: *const u8) -> u32 {
    if OPTIMAL_CMP == 8 { compare256_rle_8(src0, src1) } else { compare256_rle_64(src0, src1) }
}

/* Check whether the previous byte repeats at least STD_MIN_MATCH times.
 * The caller supplies four readable bytes starting at the previous byte. */
#[inline]
unsafe fn is_run(scan: *const u8) -> bool {
    if OPTIMAL_CMP == 8 {
        *scan == *scan.add(1) && *scan.add(1) == *scan.add(2) && *scan.add(2) == *scan.add(3)
    } else {
        /* All three overlapping pairs match only when all four bytes are equal. */
        let pair: u16 = zng_memread_2(scan);
        pair == zng_memread_2(scan.add(1)) && pair == zng_memread_2(scan.add(2))
    }
}

/* ===========================================================================
 * For Z_RLE, simply look for runs of bytes, generate matches only of distance
 * one.  Do not maintain a hash table.  (It will be regenerated if this run of
 * deflate switches away from Z_RLE.)
 */
pub unsafe fn deflate_rle(s: *mut deflate_state, flush: c_int) -> block_state {
    let window: *mut c_uchar = (*s).window;
    let mut bflush: c_int = 0;  /* set if current block must be flushed */
    let mut lookahead: c_uint = (*s).lookahead;
    let mut strstart: c_uint = (*s).strstart;

    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need STD_MAX_MATCH bytes
         * for the longest run, plus one for the unrolled loop.
         */
        if UNLIKELY(lookahead <= STD_MAX_MATCH) {
            (*s).lookahead = lookahead;
            (*s).strstart = strstart;
            fill_window(s);
            lookahead = (*s).lookahead;
            strstart = (*s).strstart;
            if UNLIKELY(lookahead <= STD_MAX_MATCH && flush == Z_NO_FLUSH) {
                return need_more;
            }
            if UNLIKELY(lookahead == 0) {
                break; /* flush the current block */
            }
        }

        if LIKELY(lookahead >= STD_MIN_MATCH && strstart > 0) && UNLIKELY(is_run(window.add(strstart as usize - 1))) {
            let scan: *const u8 = window.add(strstart as usize - 1);
            /* Recheck the last known match so the 256-byte scan plus two stays within 3..258. */
            let mut match_len: u32 = compare256_rle(scan, scan.add(3)) + 2;
            match_len = MIN!(match_len, lookahead);
            Assert!(scan.add(match_len as usize) <= window.add((*s).window_size as usize).sub(1), c"wild scan");
            Assert!(strstart <= u16::MAX as u32, c"strstart should fit in uint16_t");
            check_match(s, strstart, strstart - 1, match_len);

            bflush = zng_tr_tally_dist(s, 1, match_len - STD_MIN_MATCH);
            lookahead -= match_len;
            strstart += match_len;
        } else {
            /* No match, output a literal byte */
            bflush = zng_tr_tally_lit(s, *window.add(strstart as usize));
            lookahead -= 1;
            strstart += 1;
        }
        if bflush != 0 {
            (*s).lookahead = lookahead;
            (*s).strstart = strstart;
            FLUSH_BLOCK!(s, window, false);
        }
    }
    (*s).lookahead = lookahead;
    (*s).strstart = strstart;
    (*s).insert = 0;
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, window, true);
        return finish_done;
    }
    if (*s).sym_next != 0 {
        FLUSH_BLOCK!(s, window, false);
    }
    block_done
}
