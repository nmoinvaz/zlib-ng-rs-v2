/* deflate_slow.rs -- compress data using the slow strategy of deflation algorithm
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::functable::*;
use crate::insert_string_p::{quick_insert_string, quick_insert_string_roll};
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};

/* ===========================================================================
 * Same as deflate_medium, but achieves better compression. We use a lazy
 * evaluation for matches: a match is finally adopted only if there is
 * no better match at the next window position.
 */
pub unsafe fn deflate_slow(s: *mut deflate_state, flush: c_int) -> block_state {
    let longest_match: match_func;
    let insert_string_func: insert_string_cb;
    let window: *mut c_uchar = (*s).window;
    let mut bflush: c_int; /* set if current block must be flushed */
    let level: c_int = (*s).level;

    if level >= 9 {
        longest_match = FUNCTABLE_FPTR!(longest_match_roll);
        insert_string_func = insert_string_roll;
    } else {
        longest_match = FUNCTABLE_FPTR!(longest_match);
        insert_string_func = insert_string;
    }

    /* Process the input block. */
    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need STD_MAX_MATCH bytes
         * for the next match, plus WANT_MIN_MATCH bytes to insert the
         * string following the next match.
         */
        if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD) {
            fill_window(s);
            if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH) {
                return need_more;
            }
            if UNLIKELY((*s).lookahead == 0) {
                break; /* flush the current block */
            }
        }

        /* Insert the string window[strstart .. strstart+2] in the
         * dictionary, and set hash_head to the head of the hash chain:
         */
        let mut hash_head: u32 = 0;
        if LIKELY((*s).lookahead >= WANT_MIN_MATCH) {
            if level >= 9 {
                hash_head = quick_insert_string_roll(s, window, (*s).strstart);
            } else {
                hash_head = quick_insert_string(s, window, (*s).strstart);
            }
        }

        /* Find the longest match, discarding those <= prev_length.
         */
        (*s).prev_match = (*s).match_start;
        let mut match_len: u32 = STD_MIN_MATCH - 1;
        let dist: i64 = (*s).strstart as i64 - hash_head as i64;

        if dist <= MAX_DIST!(s) as i64 && dist > 0 && (*s).prev_length < (*s).max_lazy_match && hash_head != 0 {
            /* To simplify the code, we prevent matches with the string
             * of window index 0 (in particular we have to avoid a match
             * of the string with itself at the start of the input file).
             */
            match_len = longest_match(s, hash_head);
            /* longest_match() sets match_start */

            if match_len <= 5 && (*s).strategy == Z_FILTERED {
                /* If prev_match is also WANT_MIN_MATCH, match_start is garbage
                 * but we will ignore the current match anyway.
                 */
                match_len = STD_MIN_MATCH - 1;
            }
        }
        /* If there was a match at the previous step and the current
         * match is not better, output the previous match:
         */
        if (*s).prev_length >= STD_MIN_MATCH && match_len <= (*s).prev_length {
            let max_insert: c_uint = (*s).strstart + (*s).lookahead - STD_MIN_MATCH;
            /* Do not insert strings in hash table beyond this. */

            Assert!(((*s).strstart - 1) <= u16::MAX as u32, c"strstart-1 should fit in uint16_t");
            check_match(s, (*s).strstart - 1, (*s).prev_match, (*s).prev_length as c_int);

            bflush = zng_tr_tally_dist(s, ((*s).strstart - 1).wrapping_sub((*s).prev_match), (*s).prev_length - STD_MIN_MATCH);

            /* Insert in hash table all strings up to the end of the match.
             * strstart-1 and strstart are already inserted. If there is not
             * enough lookahead, the last two strings are not inserted in
             * the hash table.
             */
            (*s).prev_length -= 1;
            (*s).lookahead -= (*s).prev_length;

            let mov_fwd: c_uint = (*s).prev_length - 1;
            if max_insert > (*s).strstart {
                let mut insert_cnt: c_uint = mov_fwd;
                if UNLIKELY(insert_cnt > max_insert - (*s).strstart) {
                    insert_cnt = max_insert - (*s).strstart;
                }
                insert_string_func(s, window, (*s).strstart + 1, insert_cnt);
            }
            (*s).prev_length = 0;
            (*s).match_available = 0;
            (*s).strstart += mov_fwd + 1;

            if UNLIKELY(bflush != 0) {
                FLUSH_BLOCK!(s, window, false);
            }

        } else if (*s).match_available != 0 {
            /* If there was no match at the previous position, output a
             * single literal. If there was a match but the current match
             * is longer, truncate the previous match to a single literal.
             */
            bflush = zng_tr_tally_lit(s, *window.add((*s).strstart as usize - 1));
            if UNLIKELY(bflush != 0) {
                FLUSH_BLOCK_ONLY!(s, window, 0);
            }
            (*s).prev_length = match_len;
            (*s).strstart += 1;
            (*s).lookahead -= 1;
            if UNLIKELY((*(*s).strm).avail_out == 0) {
                return need_more;
            }
        } else {
            /* There is no previous match to compare with, wait for
             * the next step to decide.
             */
            (*s).prev_length = match_len;
            (*s).match_available = 1;
            (*s).strstart += 1;
            (*s).lookahead -= 1;
        }
    }
    Assert!(flush != Z_NO_FLUSH, c"no flush?");
    if UNLIKELY((*s).match_available != 0) {
        let _ = zng_tr_tally_lit(s, *window.add((*s).strstart as usize - 1));
        (*s).match_available = 0;
    }
    (*s).insert = if (*s).strstart < STD_MIN_MATCH - 1 { (*s).strstart } else { STD_MIN_MATCH - 1 };
    if UNLIKELY(flush == Z_FINISH) {
        FLUSH_BLOCK!(s, window, true);
        return finish_done;
    }
    if UNLIKELY((*s).sym_next != 0) {
        FLUSH_BLOCK!(s, window, false);
    }
    block_done
}
