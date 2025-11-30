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
use crate::deflate_p::check_match;
use crate::functable::*;
use crate::insert_string_p::quick_insert_value;
use crate::trees_emit::*;
use crate::trees_tbl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uint};

macro_rules! QUICK_START_BLOCK {
    ($s:expr, $last:expr) => {
        zng_tr_emit_tree($s, STATIC_TREES, $last as c_int);
        (*$s).block_open = 1 + $last;
        (*$s).block_start = (*$s).strstart as c_int;
    };
}

macro_rules! QUICK_END_BLOCK {
    ($s:expr, $last:expr) => {
        if (*$s).block_open != 0 {
            zng_tr_emit_end_block($s, &raw const static_ltree as *const ct_data, $last as c_int);
            (*$s).block_open = 0;
            (*$s).block_start = (*$s).strstart as c_int;
            flush_pending((*$s).strm);
            if (*(*$s).strm).avail_out == 0 {
                return if $last != 0 { finish_started } else { need_more };
            }
        }
    };
}

pub unsafe fn deflate_quick(s: *mut deflate_state, flush: c_int) -> block_state {
    let last: c_uint = if flush == Z_FINISH { 1 } else { 0 };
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
        let lc: u8;

        'next: {
            if UNLIKELY((*s).pending + ((BIT_BUF_SIZE + 7) >> 3) >= (*s).pending_buf_size) {
                flush_pending((*s).strm);
                if (*(*s).strm).avail_out == 0 {
                    return if last != 0 && (*(*s).strm).avail_in == 0 && (*s).bi_valid == 0 && (*s).block_open == 0 {
                        finish_started
                    } else {
                        need_more
                    };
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

            if LIKELY((*s).lookahead >= WANT_MIN_MATCH) {
                let mut str_val: u32 = zng_memread_4((*s).window.add((*s).strstart as usize));
                if cfg!(not(target_endian = "little")) {
                    str_val = ZSWAP32!(str_val);
                }
                let hash_head: Pos = quick_insert_value(s, (*s).strstart, str_val);
                let dist: i64 = (*s).strstart as i64 - hash_head as i64;
                lc = str_val as u8;

                if dist <= MAX_DIST!(s) as i64 && dist > 0 {
                    let match_start: *const u8 = (*s).window.add(hash_head as usize);
                    let mut match_val: u32 = zng_memread_4(match_start);
                    if cfg!(not(target_endian = "little")) {
                        match_val = ZSWAP32!(match_val);
                    }

                    if str_val == match_val {
                        let str_start: *const u8 = (*s).window.add((*s).strstart as usize);
                        let mut match_len: u32 = FUNCTABLE_CALL!(compare256)(str_start.add(2), match_start.add(2)) + 2;

                        if match_len >= WANT_MIN_MATCH {
                            if UNLIKELY(match_len > (*s).lookahead) {
                                match_len = (*s).lookahead;
                            }
                            if UNLIKELY(match_len > STD_MAX_MATCH) {
                                match_len = STD_MAX_MATCH;
                            }

                            Assert!((*s).strstart <= u16::MAX as u32, c"strstart should fit in uint16_t");
                            check_match(s, (*s).strstart as Pos, hash_head, match_len as c_int);

                            zng_tr_emit_dist(s, &raw const static_ltree as *const ct_data, &raw const static_dtree as *const ct_data,
                                             match_len - STD_MIN_MATCH, dist as u32);
                            (*s).lookahead -= match_len;
                            (*s).strstart += match_len;
                            break 'next;
                        }
                    }
                }
            } else {
                lc = *(*s).window.add((*s).strstart as usize);
            }
            zng_tr_emit_lit(s, &raw const static_ltree as *const ct_data, lc as c_uint);
            (*s).strstart += 1;
            (*s).lookahead -= 1;
        }
    }

    (*s).insert = if (*s).strstart < STD_MIN_MATCH - 1 { (*s).strstart } else { STD_MIN_MATCH - 1 };
    if UNLIKELY(last != 0) {
        QUICK_END_BLOCK!(s, 1);
        return finish_done;
    }

    QUICK_END_BLOCK!(s, 0);
    block_done
}
