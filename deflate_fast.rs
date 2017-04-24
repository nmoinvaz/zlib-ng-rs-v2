/* deflate_fast.rs -- compress data using the fast strategy of deflation algorithm
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::functable::*;
use crate::r#match::longest_match;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uint};

/* ===========================================================================
 * Compress as much as possible from the input stream, return the current
 * block state.
 * This function does not perform lazy evaluation of matches and inserts
 * new strings in the dictionary only for unmatched strings or for short
 * matches. It is used only for the fast compression options.
 */
pub unsafe fn deflate_fast(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut hash_head: IPos;       /* head of the hash chain */
    let mut bflush: c_int;       /* set if current block must be flushed */

    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need MAX_MATCH bytes
         * for the next match, plus MIN_MATCH bytes to insert the
         * string following the next match.
         */
        if (*s).lookahead < MIN_LOOKAHEAD {
            (functable.fill_window.unwrap())(s);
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
            hash_head = (functable.insert_string.unwrap())(s, (*s).strstart as Pos, 1) as IPos;
        }

        /* Find the longest match, discarding those <= prev_length.
         * At this point we have always match_length < MIN_MATCH
         */
        if hash_head != NIL && (*s).strstart.wrapping_sub(hash_head) <= MAX_DIST!(s) {
            /* To simplify the code, we prevent matches with the string
             * of window index 0 (in particular we have to avoid a match
             * of the string with itself at the start of the input file).
             */
            (*s).match_length = longest_match(s, hash_head);
            /* longest_match() sets match_start */
        }
        if (*s).match_length >= MIN_MATCH {
            check_match(s, (*s).strstart, (*s).match_start, (*s).match_length as c_int);

            _tr_tally_dist!(
                s,
                (*s).strstart - (*s).match_start,
                (*s).match_length - MIN_MATCH,
                bflush
            );

            (*s).lookahead -= (*s).match_length;

            /* Insert new strings in the hash table only if the match length
             * is not too large. This saves time but degrades compression.
             */
            if (*s).match_length <= (*s).max_insert_length() && (*s).lookahead >= MIN_MATCH {
                (*s).match_length -= 1; /* string at strstart already in table */
                (*s).strstart += 1;
                #[cfg(feature = "not_tweak_compiler")]
                loop {
                    (functable.insert_string.unwrap())(s, (*s).strstart as Pos, 1);
                    (*s).strstart += 1;
                    /* strstart never exceeds WSIZE-MAX_MATCH, so there are
                     * always MIN_MATCH bytes ahead.
                     */
                    (*s).match_length -= 1;
                    if (*s).match_length == 0 {
                        break;
                    }
                }
                #[cfg(not(feature = "not_tweak_compiler"))]
                {
                    (functable.insert_string.unwrap())(s, (*s).strstart as Pos, (*s).match_length);
                    (*s).strstart += (*s).match_length;
                    (*s).match_length = 0;
                }
            } else {
                (*s).strstart += (*s).match_length;
                (*s).match_length = 0;
                (*s).ins_h = *(*s).window.add((*s).strstart as usize) as c_uint;
                #[cfg(not(feature = "not_tweak_compiler"))]
                (functable.insert_string.unwrap())(s, ((*s).strstart + 2 - MIN_MATCH) as Pos, MIN_MATCH - 2);
                #[cfg(feature = "not_tweak_compiler")]
                (functable.insert_string.unwrap())(s, ((*s).strstart + 2 - MIN_MATCH) as Pos, 1);
                #[cfg(feature = "not_tweak_compiler")]
                const _: () = assert!(MIN_MATCH == 3, "Call insert_string() MIN_MATCH-3 more times");
                /* If lookahead < MIN_MATCH, ins_h is garbage, but it does not
                 * matter since it will be recomputed at next deflate call.
                 */
            }
        } else {
            /* No match, output a literal byte */
            Tracevv!("{}", *(*s).window.add((*s).strstart as usize) as char);
            _tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize), bflush);
            (*s).lookahead -= 1;
            (*s).strstart += 1;
        }
        if bflush != 0 {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = if (*s).strstart < MIN_MATCH - 1 { (*s).strstart } else { MIN_MATCH - 1 };
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).last_lit != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}
