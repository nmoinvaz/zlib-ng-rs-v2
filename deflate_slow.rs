/* deflate_slow.rs -- compress data using the slow strategy of deflation algorithm
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::functable::*;
use crate::match_p::longest_match;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uint};

/* ===========================================================================
 * Local data
 */

const TOO_FAR: c_uint = 4096;
/* Matches of length 3 are discarded if their distance exceeds TOO_FAR */

/* ===========================================================================
 * Same as deflate_medium, but achieves better compression. We use a lazy
 * evaluation for matches: a match is finally adopted only if there is
 * no better match at the next window position.
 */
pub unsafe fn deflate_slow(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut hash_head: IPos;    /* head of hash chain */
    let mut bflush: c_int;       /* set if current block must be flushed */

    /* Process the input block. */
    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need MAX_MATCH bytes
         * for the next match, plus MIN_MATCH bytes to insert the
         * string following the next match.
         */
        if (*s).lookahead < MIN_LOOKAHEAD {
            (functable.get().fill_window)(s);
            if (*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                return need_more;
            }
            if (*s).lookahead == 0 {
                break; /* flush the current block */
            }
        }

        /* Insert the string window[strstart .. strstart+2] in the
         * dictionary, and set hash_head to the head of the hash chain:
         */
        hash_head = NIL;
        if (*s).lookahead >= MIN_MATCH {
            hash_head = (functable.get().insert_string)(s, (*s).strstart as Pos, 1) as IPos;
        }

        /* Find the longest match, discarding those <= prev_length.
         */
        (*s).prev_length = (*s).match_length;
        (*s).prev_match = (*s).match_start;
        (*s).match_length = MIN_MATCH - 1;

        if hash_head != NIL && (*s).prev_length < (*s).max_lazy_match &&
            (*s).strstart.wrapping_sub(hash_head) <= MAX_DIST!(s) {
            /* To simplify the code, we prevent matches with the string
             * of window index 0 (in particular we have to avoid a match
             * of the string with itself at the start of the input file).
             */
            (*s).match_length = longest_match(s, hash_head);
            /* longest_match() sets match_start */

            if (*s).match_length <= 5 && ((*s).strategy == Z_FILTERED ||
                (TOO_FAR <= 32767 && (*s).match_length == MIN_MATCH &&
                    (*s).strstart.wrapping_sub((*s).match_start) > TOO_FAR)) {

                /* If prev_match is also MIN_MATCH, match_start is garbage
                 * but we will ignore the current match anyway.
                 */
                (*s).match_length = MIN_MATCH - 1;
            }
        }
        /* If there was a match at the previous step and the current
         * match is not better, output the previous match:
         */
        if (*s).prev_length >= MIN_MATCH && (*s).match_length <= (*s).prev_length {
            let max_insert: c_uint = (*s).strstart + (*s).lookahead - MIN_MATCH;
            /* Do not insert strings in hash table beyond this. */

            check_match(s, (*s).strstart - 1, (*s).prev_match, (*s).prev_length as c_int);

            zng_tr_tally_dist!(
                s,
                ((*s).strstart - 1).wrapping_sub((*s).prev_match),
                (*s).prev_length - MIN_MATCH,
                bflush
            );

            /* Insert in hash table all strings up to the end of the match.
             * strstart-1 and strstart are already inserted. If there is not
             * enough lookahead, the last two strings are not inserted in
             * the hash table.
             */
            (*s).lookahead -= (*s).prev_length - 1;

            #[cfg(feature = "not_tweak_compiler")]
            {
                (*s).prev_length -= 2;
                loop {
                    (*s).strstart += 1;
                    if (*s).strstart <= max_insert {
                        (functable.get().insert_string)(s, (*s).strstart as Pos, 1);
                    }
                    (*s).prev_length -= 1;
                    if (*s).prev_length == 0 {
                        break;
                    }
                }
                (*s).match_available = 0;
                (*s).match_length = MIN_MATCH - 1;
                (*s).strstart += 1;
            }
            #[cfg(not(feature = "not_tweak_compiler"))]
            {
                let mov_fwd: c_uint = (*s).prev_length - 2;
                if max_insert > (*s).strstart {
                    let mut insert_cnt: c_uint = mov_fwd;
                    if unlikely(insert_cnt > max_insert - (*s).strstart) {
                        insert_cnt = max_insert - (*s).strstart;
                    }

                    (functable.get().insert_string)(s, ((*s).strstart + 1) as Pos, insert_cnt);
                }
                (*s).prev_length = 0;
                (*s).match_available = 0;
                (*s).match_length = MIN_MATCH - 1;
                (*s).strstart += mov_fwd + 1;
            }

            if bflush != 0 {
                FLUSH_BLOCK!(s, false);
            }

        } else if (*s).match_available != 0 {
            /* If there was no match at the previous position, output a
             * single literal. If there was a match but the current match
             * is longer, truncate the previous match to a single literal.
             */
            Tracevv!("{}", *(*s).window.add((*s).strstart as usize - 1) as char);
            zng_tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize - 1), bflush);
            if bflush != 0 {
                FLUSH_BLOCK_ONLY!(s, 0);
            }
            (*s).strstart += 1;
            (*s).lookahead -= 1;
            if (*(*s).strm).avail_out == 0 {
                return need_more;
            }
        } else {
            /* There is no previous match to compare with, wait for
             * the next step to decide.
             */
            (*s).match_available = 1;
            (*s).strstart += 1;
            (*s).lookahead -= 1;
        }
    }
    Assert!(flush != Z_NO_FLUSH, c"no flush?");
    if (*s).match_available != 0 {
        Tracevv!("{}", *(*s).window.add((*s).strstart as usize - 1) as char);
        zng_tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize - 1), bflush);
        (*s).match_available = 0;
    }
    (*s).insert = if (*s).strstart < MIN_MATCH - 1 { (*s).strstart } else { MIN_MATCH - 1 };
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).sym_next != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}
