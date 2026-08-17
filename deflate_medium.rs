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
use crate::insert_string_p::insert_knuth;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};

#[derive(Clone, Copy, Default)]
struct r#match {
    match_start: u16,
    match_length: u16,
    strstart: u16,
    orgstart: u16,
}

unsafe fn emit_match(s: *mut deflate_state, window: *mut c_uchar, mut r#match: r#match) -> c_int {
    let mut bflush: c_int = 0;
    let mut match_len: u32 = r#match.match_length as u32;

    /* None of the below functions care about s->lookahead, so decrement it early */
    (*s).lookahead -= match_len;

    /* matches that are not long enough we need to emit as literals */
    if match_len < WANT_MIN_MATCH {
        while match_len != 0 {
            bflush += zng_tr_tally_lit(s, *window.add(r#match.strstart as usize));
            match_len -= 1;
            r#match.strstart += 1;
        }
        return bflush;
    }

    check_match(s, r#match.strstart as u32, r#match.match_start as u32, match_len);

    bflush += zng_tr_tally_dist(s, (r#match.strstart - r#match.match_start) as c_uint, match_len - STD_MIN_MATCH);
    bflush
}

/* insert_match assumes: s->lookahead > match.match_length + WANT_MIN_MATCH */
unsafe fn insert_match(s: *mut deflate_state, window: *mut c_uchar, r#match: r#match, max_len: u32) {
    let mut match_len: u32 = r#match.match_length as u32;
    let mut strstart: u32 = r#match.strstart as u32;

    /* matches that are not long enough we need to emit as literals */
    if LIKELY(match_len < WANT_MIN_MATCH) {
        strstart += 1;
        match_len -= 1;
        if UNLIKELY(match_len > 0) {
            if strstart >= r#match.orgstart as u32 {
                if strstart + match_len - 1 >= r#match.orgstart as u32 {
                    insert_knuth_batch(s, window, strstart, match_len);
                } else {
                    insert_knuth_batch(s, window, strstart, r#match.orgstart as u32 - strstart + 1);
                }
            }
        }
        return;
    }

    /* Insert new strings in the hash table only if the match length
     * is not too large. This saves time but degrades compression.
     */
    if match_len <= max_len {
        match_len -= 1; /* string at strstart already in table */
        strstart += 1;

        if LIKELY(strstart >= r#match.orgstart as u32) {
            if LIKELY(strstart + match_len - 1 >= r#match.orgstart as u32) {
                insert_knuth_batch(s, window, strstart, match_len);
            } else {
                insert_knuth_batch(s, window, strstart, r#match.orgstart as u32 - strstart + 1);
            }
        } else if (r#match.orgstart as u32) < strstart + match_len {
            insert_knuth_batch(s, window, r#match.orgstart as u32, strstart + match_len - r#match.orgstart as u32);
        }
    } else {
        strstart += match_len;
        insert_knuth(s, window, strstart + 2 - STD_MIN_MATCH);
    }
}

#[inline(always)]
unsafe fn find_best_match(s: *mut deflate_state, hash_head: u32) -> r#match {
    let mut m: r#match = r#match::default();
    let dist: i32;

    m.strstart = (*s).strstart as u16;
    m.orgstart = m.strstart;

    dist = (*s).strstart as i32 - hash_head as i32;
    if dist <= MAX_DIST!(s) as i32 && dist > 0 && hash_head != 0 {
        /* To simplify the code, we prevent matches with the string
         * of window index 0 (in particular we have to avoid a match
         * of the string with itself at the start of the input file).
         */
        m.match_length = FUNCTABLE_CALL!(longest_match)(s, hash_head) as u16;
        m.match_start = (*s).match_start as u16;
        if UNLIKELY((m.match_length as c_uint) < WANT_MIN_MATCH) {
            m.match_length = 1;
        }
        if UNLIKELY(m.match_start >= m.strstart) {
            /* this can happen due to some restarts */
            m.match_length = 1;
        }
    } else {
        /* Set up the match to be a 1 byte literal */
        m.match_start = 0;
        m.match_length = 1;
    }

    m
}

/* fizzle_matches assumes:
 * - current->match_length > 1
 * - (current->match_length - 1) <= next->match_start
 * - (current->match_length - 1) <= next->strstart
 */
unsafe fn fizzle_matches(s: *mut deflate_state, window: *mut c_uchar, current: &mut r#match, next: &mut r#match) {
    let (mut r#match, mut orig): (*mut c_uchar, *mut c_uchar);
    let (mut c, mut n): (r#match, r#match);
    let mut changed: c_int = 0;
    let limit: Pos;

    r#match = window.wrapping_sub(current.match_length as usize).wrapping_add(1 + next.match_start as usize);
    orig = window.wrapping_sub(current.match_length as usize).wrapping_add(1 + next.strstart as usize);

    /* quick exit check.. if this fails then don't bother with anything else */
    if LIKELY(*r#match != *orig) {
        return;
    }

    c = *current;
    n = *next;

    /* step one: try to move the "next" match to the left as much as possible */
    limit = if next.strstart as c_uint > MAX_DIST!(s) { (next.strstart as c_uint - MAX_DIST!(s)) as Pos } else { 0 };

    r#match = window.add(n.match_start as usize).wrapping_sub(1);
    orig = window.add(n.strstart as usize).wrapping_sub(1);

    while *r#match == *orig {
        if UNLIKELY(c.match_length < 1) {
            break;
        }
        if UNLIKELY(n.strstart <= limit) {
            break;
        }
        if UNLIKELY(n.match_length >= 256) {
            break;
        }
        if UNLIKELY(n.match_start <= 1) {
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

    if changed != 0 && c.match_length <= 1 && n.match_length != 2 {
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
    /* For levels below 5, don't check the next position for a better match */
    let early_exit: bool = (*s).level < 5;

    let matches { current_match, next_match } = &mut matches::default();
    let window: *mut c_uchar = (*s).window;
    let window_end: u32 = (*s).window_size - MIN_LOOKAHEAD;
    let max_len: u32 = 16 * (*s).max_insert_length();

    loop {
        let mut bflush: c_int = 0;   /* set if current block must be flushed */
        let mut curr_match_len: u32;

        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need STD_MAX_MATCH bytes
         * for the next match, plus WANT_MIN_MATCH bytes to insert the
         * string following the next current_match.
         */
        if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD) {
            fill_window(s);
            if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH) {
                return need_more;
            }
            if UNLIKELY((*s).lookahead == 0) {
                break; /* flush the current block */
            }
            next_match.match_length = 0;
        }

        /* Insert the string window[strstart .. strstart+2] in the
         * dictionary, and set hash_head to the head of the hash chain:
         */

        /* If we already have a future match from a previous round, just use that */
        if !early_exit && next_match.match_length > 0 {
            *current_match = *next_match;
            next_match.match_length = 0;
        } else {
            let mut hash_head: u32 = 0; /* head of the hash chain */
            if LIKELY((*s).lookahead >= WANT_MIN_MATCH) {
                hash_head = insert_knuth(s, window, (*s).strstart);
            }

            *current_match = find_best_match(s, hash_head);
        }
        curr_match_len = current_match.match_length as u32;

        if LIKELY((*s).lookahead > curr_match_len + WANT_MIN_MATCH) {
            insert_match(s, window, *current_match, max_len);
        }

        /* now, look ahead one */
        if LIKELY(!early_exit && (*s).lookahead > MIN_LOOKAHEAD &&
                  (current_match.strstart as u32 + curr_match_len) < window_end) {
            (*s).strstart = current_match.strstart as c_uint + curr_match_len;
            let hash_head: u32 = insert_knuth(s, window, (*s).strstart);

            *next_match = find_best_match(s, hash_head);

            let tmp_cmatch_len_sub: u32 = curr_match_len - 1;
            if tmp_cmatch_len_sub != 0 &&
               next_match.match_length as c_uint >= WANT_MIN_MATCH &&
               tmp_cmatch_len_sub <= next_match.match_start as u32 &&
               tmp_cmatch_len_sub <= next_match.strstart as u32 {
                fizzle_matches(s, window, current_match, next_match);
                curr_match_len = current_match.match_length as u32;
            }

            (*s).strstart = current_match.strstart as c_uint;
            if curr_match_len == 0 {
                /* If current match fizzled out, jump to next loop iteration */
                continue;
            }
        } else {
            next_match.match_length = 0;
        }

        /* now emit the current match */
        bflush = emit_match(s, window, *current_match);

        /* move the "cursor" forward */
        (*s).strstart += curr_match_len;

        if UNLIKELY(bflush != 0) {
            FLUSH_BLOCK!(s, window, false);
        }
    }
    (*s).insert = if (*s).strstart < STD_MIN_MATCH - 1 { (*s).strstart } else { STD_MIN_MATCH - 1 };
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, window, true);
        return finish_done;
    }
    if UNLIKELY((*s).sym_next != 0) {
        FLUSH_BLOCK!(s, window, false);
    }
    block_done
}
