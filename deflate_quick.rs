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
use crate::deflate_p::{FLUSH_BLOCK_ONLY, check_match, max_match_continues, zng_tr_tally_dist, zng_tr_tally_lit};
use crate::functable::*;
use crate::insert_string_p::insert_knuth_val_head;
use crate::trees::zng_tr_flush_block;
use crate::trees_emit::*;
use crate::trees_tbl::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};

/* Returns non-zero when the output buffer is full after closing the block. */
#[inline(always)]
unsafe fn quick_end_block<const static_emit: bool>(s: *mut deflate_state, strstart: u32, last: c_int) -> bool {
    if !static_emit {
        /* Tallied symbols are coded by the flush, with trees built for the block */
        if last != 0 || (*s).sym_next != 0 {
            FLUSH_BLOCK_ONLY!(s, (*s).window, last);
            return (*(*s).strm).avail_out == 0;
        }
        return false;
    }
    if (*s).block_open != 0 {
        zng_tr_emit_end_block(s, &raw const static_ltree as *const ct_data, last);
        (*s).block_open = 0;
        (*s).block_start = strstart as c_int;
        flush_pending((*s).strm);
        return (*(*s).strm).avail_out == 0;
    }
    false
}

/* Returns non-zero when the output buffer is full before the block could start. */
#[inline(always)]
unsafe fn quick_start_block<const static_emit: bool>(s: *mut deflate_state, strstart: u32, lookahead: u32, last: c_int) -> bool {
    /* Tallied blocks get their header from the flush */
    if !static_emit {
        return false;
    }
    if UNLIKELY(last != 0 && (*s).block_open == 1) {
        /* Emit end of previous block so the last block can carry the final bit */
        if quick_end_block::<static_emit>(s, strstart, 0) {
            return true;
        }
    }
    /* Start new block only when we have lookahead data or it is the last block,
       so that if no input data is given an empty block will not be written */
    if UNLIKELY((*s).block_open == 0 && (last != 0 || lookahead > 0)) {
        zng_tr_emit_tree(s, STATIC_TREES, last);
        (*s).block_open = 1 + last as c_uint;
        (*s).block_start = strstart as c_int;
    }
    false
}

/* Direct emission writes into the pending buffer, so room is made before each
   symbol. Returns non-zero when the output buffer is full. */
#[inline(always)]
unsafe fn quick_flush_pending<const static_emit: bool>(s: *mut deflate_state) -> bool {
    /* Tallied symbols reach the pending buffer only at the block flush */
    if !static_emit {
        return false;
    }
    if UNLIKELY((*s).pending + ((BIT_BUF_SIZE + 7) >> 3) >= (*s).pending_buf_size) {
        flush_pending((*s).strm);
        return (*(*s).strm).avail_out == 0;
    }
    false
}

/* Returns non-zero when the output buffer is full after a block flush. */
#[inline(always)]
unsafe fn quick_emit_lit<const static_emit: bool>(s: *mut deflate_state, lit: u8, strstart: &mut u32, lookahead: &mut u32) -> bool {
    if static_emit {
        zng_tr_emit_lit(s, &raw const static_ltree as *const ct_data, lit as c_uint);
        *strstart += 1;
        *lookahead -= 1;
        return false;
    }
    let bflush: c_int = zng_tr_tally_lit(s, lit);
    *strstart += 1;
    *lookahead -= 1;
    if UNLIKELY(bflush != 0) {
        (*s).strstart = *strstart;
        (*s).lookahead = *lookahead;
        return quick_end_block::<static_emit>(s, *strstart, 0);
    }
    false
}

/* Returns non-zero when the output buffer is full after a block flush. */
#[inline(always)]
unsafe fn quick_emit_dist<const static_emit: bool>(s: *mut deflate_state, match_len: u32, dist: u32, strstart: &mut u32, lookahead: &mut u32) -> bool {
    if static_emit {
        zng_tr_emit_dist(s, &raw const static_ltree as *const ct_data, &raw const static_dtree as *const ct_data,
                         match_len - STD_MIN_MATCH, dist);
        *lookahead -= match_len;
        *strstart += match_len;
        return false;
    }
    let bflush: c_int = zng_tr_tally_dist(s, dist, match_len - STD_MIN_MATCH);
    *lookahead -= match_len;
    *strstart += match_len;
    if UNLIKELY(bflush != 0) {
        (*s).strstart = *strstart;
        (*s).lookahead = *lookahead;
        return quick_end_block::<static_emit>(s, *strstart, 0);
    }
    false
}

/* static_emit is a compile-time constant, so each instantiation keeps only its own mode. */
#[inline(always)]
unsafe fn deflate_quick_impl<const static_emit: bool>(s: *mut deflate_state, flush: c_int) -> block_state {
    let window: *mut c_uchar;
    /* Carrying the scan state in locals keeps it in callee-saved registers
       across the compare256 and flush calls, instead of a load and store
       pair through the state on every symbol. */
    let mut strstart: u32 = (*s).strstart;
    let mut lookahead: u32 = (*s).lookahead;
    let last: c_uint = if flush == Z_FINISH { 1 } else { 0 };

    if quick_start_block::<static_emit>(s, strstart, lookahead, last as c_int) {
        return need_more;
    }

    window = (*s).window;

    'main: loop {
        'next: {
            if quick_flush_pending::<static_emit>(s) {
                (*s).lookahead = lookahead;
                (*s).strstart = strstart;
                return if last != 0 && (*(*s).strm).avail_in == 0 && (*s).bi_valid == 0 && (*s).block_open == 0 {
                    finish_started
                } else {
                    need_more
                };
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
                    quick_start_block::<static_emit>(s, strstart, lookahead, last as c_int);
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

                            if quick_emit_dist::<static_emit>(s, match_len, dist as u32, &mut strstart, &mut lookahead) {
                                return need_more;
                            }

                            /* A max-length match might continue: keep emitting continuations at the
                             * same distance without a hash lookup as long as possible. */
                            if UNLIKELY(match_len == STD_MAX_MATCH && lookahead >= MIN_LOOKAHEAD) {
                                let cont_dist: u32 = dist as u32;
                                loop {
                                    /* Direct emission needs room, let the main loop flush pending */
                                    if static_emit && UNLIKELY((*s).pending + ((BIT_BUF_SIZE + 7) >> 3) >= (*s).pending_buf_size) {
                                        break;
                                    }

                                    // Check for continuing match
                                    let cont_len: u32 = max_match_continues(window, strstart, cont_dist);
                                    if UNLIKELY(cont_len < 8) {
                                        break;
                                    }

                                    check_match(s, strstart, strstart - cont_dist, cont_len);

                                    // Emit match
                                    if quick_emit_dist::<static_emit>(s, cont_len, cont_dist, &mut strstart, &mut lookahead) {
                                        return need_more;
                                    }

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

            if quick_emit_lit::<static_emit>(s, str_val as u8, &mut strstart, &mut lookahead) {
                return need_more;
            }
        }
    }

    (*s).lookahead = lookahead;
    (*s).strstart = strstart;
    (*s).insert = if strstart < STD_MIN_MATCH - 1 { strstart } else { STD_MIN_MATCH - 1 };
    if UNLIKELY(last != 0) {
        if quick_end_block::<static_emit>(s, strstart, 1) && ((*s).pending != 0 || (*s).wrap != 0) {
            return finish_started;
        }
        return finish_done;
    }

    if quick_end_block::<static_emit>(s, strstart, 0) {
        return need_more;
    }
    block_done
}

pub unsafe fn deflate_quick(s: *mut deflate_state, flush: c_int) -> block_state {
    /* Z_FIXED path: every symbol goes straight through the static tables. */
    if UNLIKELY((*s).strategy == Z_FIXED) {
        return deflate_quick_impl::<true>(s, flush);
    }
    /* Default path: symbols are tallied so the flush builds per-block trees. */
    deflate_quick_impl::<false>(s, flush)
}
