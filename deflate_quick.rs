/*
 * The deflate_quick deflate strategy, designed to be used when cycles are
 * at a premium.
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Authors:
 *  Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *  Jim Guilford    <james.guilford@intel.com>
 *  Vinodh Gopal    <vinodh.gopal@intel.com>
 *     Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *  Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * Portions are Copyright (C) 2016 12Sided Technology, LLC.
 * Author:
 *  Phil Vachon     <pvachon@12sidedtech.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::{check_match, max_match_continues};
use crate::functable::*;
use crate::insert_string_p::insert_knuth_val_head;
use crate::trees_emit::*;
use crate::trees_tbl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};

#[inline(always)]
unsafe fn quick_end_block(s: *mut deflate_state, strstart: u32, last: c_int) -> bool {
    if (*s).block_open != 0 {
        zng_tr_emit_end_block(s, &raw const static_ltree as *const ct_data, last);
        (*s).block_open = 0;
        (*s).block_start = strstart as c_int;
        flush_pending((*s).strm);
        return (*(*s).strm).avail_out == 0;
    }
    false
}

#[inline(always)]
unsafe fn quick_start_block(s: *mut deflate_state, strstart: u32, last: c_int) {
    zng_tr_emit_tree(s, STATIC_TREES, last);
    (*s).block_open = 1 + last as c_uint;
    (*s).block_start = strstart as c_int;
}

#[inline(always)]
unsafe fn deflate_quick_impl(s: *mut deflate_state, flush: c_int, mut strstart: u32, mut lookahead: u32) -> block_state {
    let window: *mut c_uchar;
    let last: c_uint = if flush == Z_FINISH { 1 } else { 0 };

    if UNLIKELY(last != 0 && (*s).block_open != 2) {
        /* Emit end of previous block */
        if quick_end_block(s, strstart, 0) {
            return need_more;
        }
        /* Emit start of last block */
        quick_start_block(s, strstart, last as c_int);
    } else if UNLIKELY((*s).block_open == 0 && lookahead > 0) {
        /* Start new block only when we have lookahead data, so that if no
           input data is given an empty block will not be written */
        quick_start_block(s, strstart, last as c_int);
    }

    window = (*s).window;

    'main: loop {
        'next: {
            if UNLIKELY((*s).pending + ((BIT_BUF_SIZE + 7) >> 3) >= (*s).pending_buf_size) {
                flush_pending((*s).strm);
                if (*(*s).strm).avail_out == 0 {
                    (*s).lookahead = lookahead;
                    (*s).strstart = strstart;
                    return if last != 0 && (*(*s).strm).avail_in == 0 && (*s).bi_valid == 0 && (*s).block_open == 0 {
                        finish_started
                    } else {
                        need_more
                    };
                }
            }

            if UNLIKELY(lookahead < MIN_LOOKAHEAD) {
                (*s).lookahead = lookahead;
                (*s).strstart = strstart;
                fill_window(s);
                lookahead = (*s).lookahead;
                strstart = (*s).strstart;
                if UNLIKELY(lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH) {
                    return need_more;
                }
                if UNLIKELY(lookahead == 0) {
                    break 'main;
                }

                if UNLIKELY((*s).block_open == 0) {
                    /* Start new block when we have lookahead data, so that if no
                       input data is given an empty block will not be written */
                    quick_start_block(s, strstart, last as c_int);
                }
            }

            let str_val: u32 = Z_U32_FROM_LE!(zng_memread_4(window.add(strstart as usize)));

            if LIKELY(lookahead >= WANT_MIN_MATCH) {
                let hash_head: u32 = insert_knuth_val_head(s, strstart, str_val);
                let dist: i64 = strstart as i64 - hash_head as i64;

                if dist <= MAX_DIST!(s) as i64 && dist > 0 {
                    let match_start: *const u8 = window.add(hash_head as usize);
                    let match_val: u32 = Z_U32_FROM_LE!(zng_memread_4(match_start));

                    if str_val == match_val {
                        let scan_start: *const u8 = window.add(strstart as usize);
                        let mut match_len: u32 = FUNCTABLE_CALL!(compare256)(scan_start.add(2), match_start.add(2)) + 2;

                        if match_len >= WANT_MIN_MATCH {
                            if UNLIKELY(match_len > lookahead) {
                                match_len = lookahead;
                            }

                            Assert!(match_len <= STD_MAX_MATCH, c"match too long");
                            Assert!(strstart <= u16::MAX as u32, c"strstart should fit in uint16_t");
                            check_match(s, strstart, hash_head, match_len);

                            zng_tr_emit_dist(s, &raw const static_ltree as *const ct_data, &raw const static_dtree as *const ct_data,
                                             match_len - STD_MIN_MATCH, dist as u32);
                            lookahead -= match_len;
                            strstart += match_len;

                            /* A max-length match might continue: keep emitting continuations at the
                             * same distance without a hash lookup as long as possible. */
                            if UNLIKELY(match_len == STD_MAX_MATCH && lookahead >= MIN_LOOKAHEAD) {
                                let cont_dist: u32 = dist as u32;
                                loop {
                                    if UNLIKELY((*s).pending + ((BIT_BUF_SIZE + 7) >> 3) >= (*s).pending_buf_size) {
                                        break; /* pending is full, let the main loop handle it */
                                    }

                                    // Check for continuing match
                                    let cont_len: u32 = max_match_continues(window, strstart, cont_dist);
                                    if UNLIKELY(cont_len < 8) {
                                        break;
                                    }

                                    check_match(s, strstart, strstart - cont_dist, cont_len);

                                    // Emit match
                                    zng_tr_emit_dist(s, &raw const static_ltree as *const ct_data, &raw const static_dtree as *const ct_data,
                                                     cont_len - STD_MIN_MATCH, cont_dist);
                                    lookahead -= cont_len;
                                    strstart += cont_len;

                                    if UNLIKELY(lookahead < MIN_LOOKAHEAD) {
                                        break; /* not enough lookahead, return to the main loop */
                                    }
                                }
                            }

                            break 'next;
                        }
                    }
                }
            }

            zng_tr_emit_lit(s, &raw const static_ltree as *const ct_data, str_val as u8 as c_uint);
            strstart += 1;
            lookahead -= 1;
        }
    }

    (*s).lookahead = lookahead;
    (*s).strstart = strstart;
    (*s).insert = if strstart < STD_MIN_MATCH - 1 { strstart } else { STD_MIN_MATCH - 1 };
    if UNLIKELY(last != 0) {
        if quick_end_block(s, strstart, 1) {
            return finish_started;
        }
        return finish_done;
    }

    if quick_end_block(s, strstart, 0) {
        return need_more;
    }
    block_done
}

pub unsafe fn deflate_quick(s: *mut deflate_state, flush: c_int) -> block_state {
    deflate_quick_impl(s, flush, (*s).strstart, (*s).lookahead)
}
