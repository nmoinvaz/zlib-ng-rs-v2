/* deflate_fast.rs -- compress data using the fast strategy of deflation algorithm
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::functable::*;
use crate::insert_string_p::{insert_string_static, quick_insert_string, quick_insert_value};
use crate::trees::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar};

/* ===========================================================================
 * Compress as much as possible from the input stream, return the current
 * block state.
 * This function does not perform lazy evaluation of matches and inserts
 * new strings in the dictionary only for unmatched strings or for short
 * matches. It is used only for the fast compression options.
 */
pub unsafe fn deflate_fast(s: *mut deflate_state, flush: c_int) -> block_state {
    let window: *mut c_uchar = (*s).window;
    let mut bflush: c_int = 0; /* set if current block must be flushed */
    let mut match_len: u32 = 0;

    loop {
        let lc: u8;

        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need STD_MAX_MATCH bytes
         * for the next match, plus WANT_MIN_MATCH bytes to insert the
         * string following the next match.
         */
        if (*s).lookahead < MIN_LOOKAHEAD {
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
        if (*s).lookahead >= WANT_MIN_MATCH {
            let mut str_val: u32 = zng_memread_4(window.add((*s).strstart as usize));
            if cfg!(not(target_endian = "little")) {
                str_val = ZSWAP32!(str_val);
            }
            let hash_head: Pos = quick_insert_value(s, (*s).strstart, str_val);
            let dist: i64 = (*s).strstart as i64 - hash_head as i64;
            lc = str_val as u8;

            /* Find the longest match, discarding those <= prev_length.
             * At this point we have always match length < WANT_MIN_MATCH
             */
            if dist <= MAX_DIST!(s) as i64 && dist > 0 && hash_head != 0 {
                /* To simplify the code, we prevent matches with the string
                 * of window index 0 (in particular we have to avoid a match
                 * of the string with itself at the start of the input file).
                 */
                match_len = FUNCTABLE_CALL!(longest_match)(s, hash_head as u32);
                /* longest_match() sets match_start */
            }
        } else {
            lc = *window.add((*s).strstart as usize);
        }

        if match_len >= WANT_MIN_MATCH {
            Assert!((*s).strstart <= u16::MAX as u32, c"strstart should fit in uint16_t");
            Assert!((*s).match_start <= u16::MAX as u32, c"match_start should fit in uint16_t");
            check_match(s, (*s).strstart as Pos, (*s).match_start as Pos, match_len as c_int);

            bflush = zng_tr_tally_dist(s, (*s).strstart - (*s).match_start, match_len - STD_MIN_MATCH);

            (*s).lookahead -= match_len;

            /* Insert new strings in the hash table only if the match length
             * is not too large. This saves time but degrades compression.
             */
            if match_len <= (*s).max_insert_length() && (*s).lookahead >= WANT_MIN_MATCH {
                match_len -= 1; /* string at strstart already in table */
                (*s).strstart += 1;

                insert_string_static(s, (*s).strstart, match_len);
                (*s).strstart += match_len;
            } else {
                (*s).strstart += match_len;
                quick_insert_string(s, (*s).strstart + 2 - STD_MIN_MATCH);

                /* If lookahead < STD_MIN_MATCH, ins_h is garbage, but it does not
                 * matter since it will be recomputed at next deflate call.
                 */
            }
            match_len = 0;
        } else {
            /* No match, output a literal byte */
            bflush = zng_tr_tally_lit(s, lc);
            (*s).lookahead -= 1;
            (*s).strstart += 1;
        }
        if UNLIKELY(bflush != 0) {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = if (*s).strstart < STD_MIN_MATCH - 1 { (*s).strstart } else { STD_MIN_MATCH - 1 };

    if UNLIKELY(flush == Z_FINISH) {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if UNLIKELY((*s).sym_next != 0) {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}
