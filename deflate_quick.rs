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
        (*$s).block_open = 1;
        (*$s).block_start = (*$s).strstart as core::ffi::c_long;
    };
}

macro_rules! QUICK_END_BLOCK {
    ($s:expr, $last:expr) => {
        if (*$s).block_open != 0 {
            zng_tr_emit_end_block($s, &raw const static_ltree as *const ct_data, $last);
            (*$s).block_open = 0;
            (*$s).block_start = (*$s).strstart as core::ffi::c_long;
        }
    };
}

pub unsafe fn deflate_quick(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut hash_head: Pos;
    let (mut dist, mut match_len): (c_uint, c_uint);
    let mut last: c_int;


    if (*s).block_open == 0 && (*s).lookahead > 0 {
        /* Start new block only when we have lookahead data, so that if no
           input data is given an empty block will not be written */
        last = if flush == Z_FINISH { 1 } else { 0 };
        QUICK_START_BLOCK!(s, last);
    }

    'main: loop {
        'next: {
            if (*s).pending as c_ulong + ((BIT_BUF_SIZE + 7) >> 3) as c_ulong >= (*s).pending_buf_size {
                flush_pending((*s).strm);
                if (*(*s).strm).avail_out == 0 && flush != Z_FINISH {
                    /* Break to emit end block and return need_more */
                    break 'main;
                }
            }

            if (*s).lookahead < MIN_LOOKAHEAD {
                fill_window(s);
                if (*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                    /* Always emit end block, in case next call is with Z_FINISH,
                       and we need to emit start of last block */
                    QUICK_END_BLOCK!(s, 0);
                    return need_more;
                }
                if (*s).lookahead == 0 {
                    break 'main;
                }

                if (*s).block_open == 0 {
                    /* Start new block when we have lookahead data, so that if no
                       input data is given an empty block will not be written */
                    last = if flush == Z_FINISH { 1 } else { 0 };
                    QUICK_START_BLOCK!(s, last);
                }
            }

            if (*s).lookahead >= MIN_MATCH {
                hash_head = (functable.get().quick_insert_string)(s, (*s).strstart as Pos);
                dist = (*s).strstart.wrapping_sub(hash_head as c_uint);

                if dist > 0 && dist < MAX_DIST!(s) {
                    match_len = (functable.get().compare258)((*s).window.add((*s).strstart as usize),
                                                             (*s).window.add(hash_head as usize)) as c_uint;

                    if match_len >= MIN_MATCH {
                        if match_len > (*s).lookahead {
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

    last = if flush == Z_FINISH { 1 } else { 0 };
    QUICK_END_BLOCK!(s, last);
    flush_pending((*s).strm);

    if last != 0 {
        if (*(*s).strm).avail_out == 0 {
            return if (*(*s).strm).avail_in == 0 { finish_started } else { need_more };
        } else {
            return finish_done;
        }
    }

    block_done
}
