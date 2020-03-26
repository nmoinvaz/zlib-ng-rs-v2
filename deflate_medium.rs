/* deflate_medium.rs -- The deflate_medium deflate strategy
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Authors:
 *  Arjan van de Ven    <arjan@linux.intel.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::functable::*;
use crate::match_p::longest_match;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint, c_ulong};

#[derive(Clone, Copy, Default)]
struct r#match {
    match_start: u16,
    match_length: u16,
    strstart: u16,
    orgstart: u16,
}

unsafe fn emit_match(s: *mut deflate_state, mut r#match: r#match) -> c_int {
    let mut bflush: c_int = 0;

    /* matches that are not long enough we need to emit as literals */
    if (r#match.match_length as c_uint) < MIN_MATCH {
        while r#match.match_length != 0 {
            bflush += zng_tr_tally_lit(s, *(*s).window.add(r#match.strstart as usize));
            (*s).lookahead -= 1;
            r#match.strstart += 1;
            r#match.match_length -= 1;
        }
        return bflush;
    }

    check_match(s, r#match.strstart as IPos, r#match.match_start as IPos, r#match.match_length as c_int);

    bflush += zng_tr_tally_dist(s, (r#match.strstart - r#match.match_start) as c_uint, (r#match.match_length as c_uint - MIN_MATCH) as c_uchar);

    (*s).lookahead -= r#match.match_length as c_uint;
    bflush
}

unsafe fn insert_match(s: *mut deflate_state, mut r#match: r#match) {
    if UNLIKELY((*s).lookahead <= r#match.match_length as c_uint + MIN_MATCH) {
        return;
    }

    /* matches that are not long enough we need to emit as literals */
    if (r#match.match_length as c_uint) < MIN_MATCH {
        #[cfg(feature = "not_tweak_compiler")]
        while r#match.match_length != 0 {
            r#match.strstart += 1;
            r#match.match_length -= 1;

            if r#match.match_length != 0 {
                if r#match.strstart >= r#match.orgstart {
                    (functable.get().quick_insert_string)(s, r#match.strstart as Pos);
                }
            }
        }
        #[cfg(not(feature = "not_tweak_compiler"))]
        {
            r#match.strstart += 1;
            r#match.match_length -= 1;
            if r#match.match_length > 0 {
                if r#match.strstart >= r#match.orgstart {
                    if r#match.strstart + r#match.match_length - 1 >= r#match.orgstart {
                        (functable.get().insert_string)(s, r#match.strstart as Pos, r#match.match_length as c_uint);
                    } else {
                        (functable.get().insert_string)(s, r#match.strstart as Pos, (r#match.orgstart - r#match.strstart + 1) as c_uint);
                    }
                    r#match.strstart += r#match.match_length;
                    r#match.match_length = 0;
                }
            }
        }
        return;
    }

    /* Insert new strings in the hash table only if the match length
     * is not too large. This saves time but degrades compression.
     */
    if r#match.match_length as c_uint <= 16 * (*s).max_insert_length() &&
        (*s).lookahead >= MIN_MATCH {
        r#match.match_length -= 1; /* string at strstart already in table */
        r#match.strstart += 1;
        #[cfg(feature = "not_tweak_compiler")]
        loop {
            if LIKELY(r#match.strstart >= r#match.orgstart) {
                (functable.get().quick_insert_string)(s, r#match.strstart as Pos);
            }
            r#match.strstart += 1;
            /* strstart never exceeds WSIZE-MAX_MATCH, so there are
             * always MIN_MATCH bytes ahead.
             */
            r#match.match_length -= 1;
            if r#match.match_length == 0 {
                break;
            }
        }
        #[cfg(not(feature = "not_tweak_compiler"))]
        {
            if LIKELY(r#match.strstart >= r#match.orgstart) {
                if LIKELY(r#match.strstart + r#match.match_length - 1 >= r#match.orgstart) {
                    (functable.get().insert_string)(s, r#match.strstart as Pos, r#match.match_length as c_uint);
                } else {
                    (functable.get().insert_string)(s, r#match.strstart as Pos, (r#match.orgstart - r#match.strstart + 1) as c_uint);
                }
            } else if r#match.orgstart < r#match.strstart + r#match.match_length {
                (functable.get().insert_string)(s, r#match.orgstart as Pos, (r#match.strstart + r#match.match_length - r#match.orgstart) as c_uint);
            }
            r#match.strstart += r#match.match_length;
            r#match.match_length = 0;
        }
    } else {
        r#match.strstart += r#match.match_length;
        r#match.match_length = 0;
        (*s).ins_h = *(*s).window.add(r#match.strstart as usize) as c_uint;
        if r#match.strstart as c_uint >= MIN_MATCH - 2 {
            #[cfg(not(feature = "not_tweak_compiler"))]
            (functable.get().insert_string)(s, (r#match.strstart as c_uint + 2 - MIN_MATCH) as Pos, MIN_MATCH - 2);
            #[cfg(feature = "not_tweak_compiler")]
            (functable.get().quick_insert_string)(s, (r#match.strstart as c_uint + 2 - MIN_MATCH) as Pos);
        }
        #[cfg(feature = "not_tweak_compiler")]
        const _: () = assert!(MIN_MATCH == 3, "Call insert_string() MIN_MATCH-3 more times");
            /* If lookahead < MIN_MATCH, ins_h is garbage, but it does not
             * matter since it will be recomputed at next deflate call.
             */
    }
}

unsafe fn fizzle_matches(s: *mut deflate_state, current: &mut r#match, next: &mut r#match) {
    let limit: IPos;
    let (mut r#match, mut orig): (*mut c_uchar, *mut c_uchar);
    let mut changed: c_int = 0;
    let (mut c, mut n): (r#match, r#match);
    /* step zero: sanity checks */

    if current.match_length <= 1 {
        return;
    }

    if UNLIKELY(current.match_length > 1 + next.match_start) {
        return;
    }

    if UNLIKELY(current.match_length > 1 + next.strstart) {
        return;
    }

    r#match = (*s).window.wrapping_sub(current.match_length as usize).wrapping_add(1 + next.match_start as usize);
    orig = (*s).window.wrapping_sub(current.match_length as usize).wrapping_add(1 + next.strstart as usize);

    /* quick exit check.. if this fails then don't bother with anything else */
    if LIKELY(*r#match != *orig) {
        return;
    }

    c = *current;
    n = *next;

    /* step one: try to move the "next" match to the left as much as possible */
    limit = if next.strstart as c_uint > MAX_DIST!(s) { next.strstart as c_uint - MAX_DIST!(s) } else { 0 };

    r#match = (*s).window.add(n.match_start as usize).wrapping_sub(1);
    orig = (*s).window.add(n.strstart as usize).wrapping_sub(1);

    while *r#match == *orig {
        if c.match_length < 1 {
            break;
        }
        if n.strstart as IPos <= limit {
            break;
        }
        if n.match_length >= 256 {
            break;
        }
        if n.match_start <= 1 {
            break;
        }

        n.strstart -= 1;
        n.match_start -= 1;
        n.match_length += 1;
        c.match_length -= 1;
        r#match = r#match.wrapping_sub(1);
        orig = orig.wrapping_sub(1);
        changed += 1;
    }

    if changed == 0 {
        return;
    }

    if c.match_length <= 1 && n.match_length != 2 {
        n.orgstart += 1;
        *current = c;
        *next = n;
    } else {
        return;
    }
}

pub unsafe fn deflate_medium(s: *mut deflate_state, flush: c_int) -> block_state {
    /* Align the first struct to start on a new cacheline, this allows us to fit both structs in one cacheline */
    #[derive(Default)]
    #[repr(C, align(16))]
    struct matches {
        current_match: r#match,
        next_match: r#match,
    }
    let matches { current_match, next_match } = &mut matches::default();

    loop {
        let mut hash_head: IPos = 0; /* head of the hash chain */
        let mut bflush: c_int = 0;   /* set if current block must be flushed */

        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need MAX_MATCH bytes
         * for the next match, plus MIN_MATCH bytes to insert the
         * string following the next current_match.
         */
        if (*s).lookahead < MIN_LOOKAHEAD {
            (functable.get().fill_window)(s);
            if (*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                return need_more;
            }
            if (*s).lookahead == 0 {
                break; /* flush the current block */
            }
            next_match.match_length = 0;
        }
        (*s).prev_length = 2;

        /* Insert the string window[strstart .. strstart+2] in the
         * dictionary, and set hash_head to the head of the hash chain:
         */

        /* If we already have a future match from a previous round, just use that */
        if next_match.match_length > 0 {
            *current_match = *next_match;
            next_match.match_length = 0;

        } else {
            hash_head = 0;
            if (*s).lookahead >= MIN_MATCH {
                hash_head = (functable.get().quick_insert_string)(s, (*s).strstart as Pos) as IPos;
            }

            /* set up the initial match to be a 1 byte literal */
            current_match.match_start = 0;
            current_match.match_length = 1;
            current_match.strstart = (*s).strstart as u16;
            current_match.orgstart = current_match.strstart;

            /* Find the longest match, discarding those <= prev_length.
             * At this point we have always match_length < MIN_MATCH
             */

            if hash_head != 0 && (*s).strstart.wrapping_sub(hash_head) <= MAX_DIST!(s) {
                /* To simplify the code, we prevent matches with the string
                 * of window index 0 (in particular we have to avoid a match
                 * of the string with itself at the start of the input file).
                 */
                current_match.match_length = longest_match(s, hash_head) as u16;
                current_match.match_start = (*s).match_start as u16;
                if (current_match.match_length as c_uint) < MIN_MATCH {
                    current_match.match_length = 1;
                }
                if current_match.match_start >= current_match.strstart {
                    /* this can happen due to some restarts */
                    current_match.match_length = 1;
                }
            }
        }

        insert_match(s, *current_match);

        /* now, look ahead one */
        if (*s).lookahead > MIN_LOOKAHEAD &&
            ((current_match.strstart as c_uint + current_match.match_length as c_uint) as c_ulong) < (*s).window_size - MIN_LOOKAHEAD as c_ulong {
            (*s).strstart = current_match.strstart as c_uint + current_match.match_length as c_uint;
            hash_head = (functable.get().quick_insert_string)(s, (*s).strstart as Pos) as IPos;

            /* set up the initial match to be a 1 byte literal */
            next_match.match_start = 0;
            next_match.match_length = 1;
            next_match.strstart = (*s).strstart as u16;
            next_match.orgstart = next_match.strstart;

            /* Find the longest match, discarding those <= prev_length.
             * At this point we have always match_length < MIN_MATCH
             */
            if hash_head != 0 && (*s).strstart.wrapping_sub(hash_head) <= MAX_DIST!(s) {
                /* To simplify the code, we prevent matches with the string
                 * of window index 0 (in particular we have to avoid a match
                 * of the string with itself at the start of the input file).
                 */
                next_match.match_length = longest_match(s, hash_head) as u16;
                next_match.match_start = (*s).match_start as u16;
                if next_match.match_start >= next_match.strstart {
                    /* this can happen due to some restarts */
                    next_match.match_length = 1;
                }
                if (next_match.match_length as c_uint) < MIN_MATCH {
                    next_match.match_length = 1;
                } else {
                    fizzle_matches(s, current_match, next_match);
                }
            }

            /* short matches with a very long distance are rarely a good idea encoding wise */
            /* distances 8193–16384 take 12 extra bits, distances 16385–32768 take 13 extra bits */
            if next_match.match_length == 3 &&
                (next_match.strstart - next_match.match_start) > 12000 {
                next_match.match_length = 1;
            }
            (*s).strstart = current_match.strstart as c_uint;

        } else {
            next_match.match_length = 0;
        }

        /* now emit the current match */
        bflush = emit_match(s, *current_match);

        /* move the "cursor" forward */
        (*s).strstart += current_match.match_length as c_uint;

        if bflush != 0 {
            FLUSH_BLOCK!(s, false);
        }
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
