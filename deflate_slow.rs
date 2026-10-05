/* deflate_slow.rs -- compress data using the slow strategy of deflation algorithm
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::insert_string_p::{insert_knuth, insert_roll, update_hash_roll};
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};
use core::ptr::write_bytes;

/* ===========================================================================
 * Same as deflate_medium, but achieves better compression. We use a lazy
 * evaluation for matches: a match is finally adopted only if there is
 * no better match at the next window position.
 */
pub unsafe fn deflate_slow(s: *mut deflate_state, flush: c_int) -> block_state {
    let longest_match: longest_match_func = (*s).longest_match;
    let insert_batch: insert_batch_func = (*s).insert_batch;
    let window: *mut c_uchar = (*s).window;
    let mut bflush: c_int; /* set if current block must be flushed */
    let level: c_int = (*s).level;

    /* Matches this long or shorter are discarded. Z_FILTERED ignores lengths up to 5, other
     * strategies discard nothing. */
    let match_discard: u32 = if (*s).strategy == Z_FILTERED { 5 } else { 0 };
    /* Same floor for longest_match, kept below good_match. */
    let match_floor: u32 = MIN!(match_discard, (*s).good_match.wrapping_sub(1));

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
            if level >= MIN_ROLL_LEVEL {
                hash_head = insert_roll(s, window, (*s).strstart);
            } else {
                hash_head = insert_knuth(s, window, (*s).strstart);
            }
        }

        /* Find the longest match, discarding those <= prev_length.
         */
        (*s).prev_match = (*s).match_start;
        let prev_length: u32 = (*s).prev_length;
        let mut match_len: u32 = STD_MIN_MATCH - 1;
        let dist: i64 = (*s).strstart as i64 - hash_head as i64;

        if dist <= MAX_DIST!(s) as i64 && dist > 0 && prev_length < (*s).max_lazy_match && hash_head != 0 {
            /* To simplify the code, we prevent matches with the string
             * of window index 0 (in particular we have to avoid a match
             * of the string with itself at the start of the input file).
             */

            /* longest_match only looks for matches longer than s->prev_length. */
            (*s).prev_length = MAX!(prev_length, match_floor);
            match_len = longest_match(s, hash_head);
            /* Restore the real previous length, the lazy evaluation below relies on it. */
            (*s).prev_length = prev_length;
            /* longest_match() sets match_start */

            if match_len <= match_discard {
                /* Match not long enough, treat it as no match found, which makes a garbage
                 * match_start that is harmless. */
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
            check_match(s, (*s).strstart - 1, (*s).prev_match, (*s).prev_length);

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
                let mut insert_from: c_uint = (*s).strstart + 1;
                if UNLIKELY(insert_cnt > max_insert - (*s).strstart) {
                    insert_cnt = max_insert - (*s).strstart;
                }
                /* A match longer than its distance repeats a pattern, so its
                 * interior strings duplicate ones one period earlier in the same
                 * hash chains. Insert only the tail, which spans at least one
                 * period so every phase of the pattern keeps a recent entry.
                 */
                let match_dist: u32 = ((*s).strstart - 1).wrapping_sub((*s).prev_match);
                /* A tail of 64 strings keeps matches that begin near the end of the pattern. */
                let tail_cnt: u32 = MAX!(match_dist + 2, 64);
                if UNLIKELY(tail_cnt < insert_cnt) {
                    let skip_cnt: u32 = insert_cnt - tail_cnt;
                    let skip_idx: u32 = insert_from & W_MASK!(s);
                    /* The skipped range wraps around the end of prev at most once. */
                    let skip_first: u32 = MIN!(skip_cnt, (*s).w_size - skip_idx);
                    /* longest_match reads prev for every position inside a candidate match,
                     * so each skipped string is marked as the end of its chain. */
                    write_bytes((*s).prev.add(skip_idx as usize), 0, skip_first as usize);
                    write_bytes((*s).prev, 0, (skip_cnt - skip_first) as usize);
                    insert_from += skip_cnt;
                    insert_cnt = tail_cnt;
                    /* Seed the rolling hash with two bytes, the insert feeds the third. */
                    if level >= MIN_ROLL_LEVEL {
                        (*s).ins_h = update_hash_roll(*window.add(insert_from as usize) as u32, *window.add(insert_from as usize + 1) as u32);
                    }
                }
                insert_batch(s, window, insert_from, insert_cnt);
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
