/* deflate_rle.rs -- compress data using RLE strategy of deflation algorithm
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};

/* ===========================================================================
 * For Z_RLE, simply look for runs of bytes, generate matches only of distance
 * one.  Do not maintain a hash table.  (It will be regenerated if this run of
 * deflate switches away from Z_RLE.)
 */
pub unsafe fn deflate_rle(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut bflush: c_int = 0;  /* set if current block must be flushed */
    let mut prev: c_uint;       /* byte at distance one to match */
    let mut scan: *mut c_uchar;   /* scan goes up to strend for length of run */
    let mut strend: *mut c_uchar;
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
            prev = *scan as c_uint;
            macro_rules! next_equal {
                () => {{
                    scan = scan.add(1);
                    prev == *scan as c_uint
                }};
            }
            if next_equal!() && next_equal!() && next_equal!() {
                strend = (*s).window.add((*s).strstart as usize).add(STD_MAX_MATCH as usize);
                while next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    scan < strend {}
                match_len = STD_MAX_MATCH - strend.offset_from(scan) as c_uint;
                match_len = MIN!(match_len, (*s).lookahead);
                match_len = MIN!(match_len, STD_MAX_MATCH);
            }
            Assert!(scan <= (*s).window.add((*s).window_size as usize).sub(1), c"wild scan");
        }

        /* Emit match if have run of STD_MIN_MATCH or longer, else emit literal */
        if match_len >= STD_MIN_MATCH {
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
