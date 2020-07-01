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
use crate::functable::*;
use crate::trees::*;
use crate::trees_emit::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uint, c_ulong};

macro_rules! QUICK_START_BLOCK {
    ($s:expr, $last:expr) => {
        zng_tr_emit_tree($s, STATIC_TREES, $last);
        (*$s).block_open = 1 + $last;
        (*$s).block_start = (*$s).strstart as core::ffi::c_long;
    };
}

macro_rules! QUICK_END_BLOCK {
    ($s:expr, $last:expr) => {
        if (*$s).block_open != 0 {
            zng_tr_emit_end_block($s, &raw const static_ltree as *const ct_data, $last);
            (*$s).block_open = 0;
            (*$s).block_start = (*$s).strstart as core::ffi::c_long;
            flush_pending((*$s).strm);
        }
    };
}

pub unsafe fn deflate_quick(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut hash_head: Pos;
    let (mut dist, mut match_len): (c_uint, c_uint);
    let last: c_int;


    last = if flush == Z_FINISH { 1 } else { 0 };
    if UNLIKELY(last != 0 && (*s).block_open != 2) {
        /* Emit end of previous block */
        QUICK_END_BLOCK!(s, 0);
        /* Emit start of last block */
        QUICK_START_BLOCK!(s, last);
    } else if UNLIKELY((*s).block_open == 0 && (*s).lookahead > 0) {
        /* Start new block only when we have lookahead data, so that if no
           input data is given an empty block will not be written */
        QUICK_START_BLOCK!(s, last);
    }

    'main: loop {
        'next: {
            if UNLIKELY((*s).pending as c_ulong + ((BIT_BUF_SIZE + 7) >> 3) as c_ulong >= (*s).pending_buf_size) {
                flush_pending((*s).strm);
                if (*(*s).strm).avail_out == 0 && flush != Z_FINISH {
                    return need_more;
                }
            }

            if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD) {
                fill_window(s);
                if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH) {
                    return need_more;
                }
                if UNLIKELY((*s).lookahead == 0) {
                    break 'main;
                }

                if UNLIKELY((*s).block_open == 0) {
                    /* Start new block when we have lookahead data, so that if no
                       input data is given an empty block will not be written */
                    QUICK_START_BLOCK!(s, last);
                }
            }

            if LIKELY((*s).lookahead >= MIN_MATCH) {
                hash_head = (functable.get().quick_insert_string)(s, (*s).strstart as Pos);
                dist = (*s).strstart.wrapping_sub(hash_head as c_uint);

                if dist > 0 && dist < MAX_DIST!(s) {
                    match_len = (functable.get().compare258)((*s).window.add((*s).strstart as usize),
                                                             (*s).window.add(hash_head as usize)) as c_uint;

                    if match_len >= MIN_MATCH {
                        if UNLIKELY(match_len > (*s).lookahead) {
                            match_len = (*s).lookahead;
                        }

                        check_match(s, (*s).strstart as Pos, hash_head, match_len as c_int);

                        zng_tr_emit_dist(s, &raw const static_ltree as *const ct_data, &raw const static_dtree as *const ct_data,
                                         match_len - MIN_MATCH, dist);
                        (*s).lookahead -= match_len;
                        (*s).strstart += match_len;
                        break 'next;
                    }
                }
            }

            zng_tr_emit_lit(s, &raw const static_ltree as *const ct_data, *(*s).window.add((*s).strstart as usize) as c_uint);
            (*s).strstart += 1;
            (*s).lookahead -= 1;
        }
        if (*(*s).strm).avail_out == 0 {
            break;
        }
    }

    (*s).insert = if (*s).strstart < MIN_MATCH - 1 { (*s).strstart } else { MIN_MATCH - 1 };

    if UNLIKELY(last != 0) {
        if (*(*s).strm).avail_out == 0 {
            return if (*(*s).strm).avail_in == 0 { finish_started } else { need_more };
        }

        QUICK_END_BLOCK!(s, 1);
        return finish_done;
    }

    QUICK_END_BLOCK!(s, 0);
    block_done
}
