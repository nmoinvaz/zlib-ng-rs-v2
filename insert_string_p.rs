/* insert_string_p.rs -- static single and batch hash insert functions
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};
use core::ptr::write_bytes;

pub const KNUTH_SHIFT: u32 = 32 - HASH_BITS;
macro_rules! UPDATE_HASH_KNUTH {
    ($h:ident, $val:expr) => {
        $h = $val.wrapping_mul(2654435761) >> $crate::insert_string_p::KNUTH_SHIFT
    };
}
pub(crate) use UPDATE_HASH_KNUTH;

pub const ROLL_HASH_SIZE: u32 = if HASH_SIZE > 65536 { 65536 } else { HASH_SIZE };
const ROLL_MASK: u32 = (HASH_SIZE / 2) - 1;
macro_rules! UPDATE_HASH_ROLL {
    ($h:ident, $val:expr) => {
        $h = (($h << 5) ^ $val as u8 as u32) & ROLL_MASK
    };
}

/* ===========================================================================
 * Update a hash value with the given input byte
 * IN  assertion: all calls to UPDATE_HASH are made with consecutive
 *    input characters, so that a running hash key can be computed from the
 *    previous key instead of complete recalculation each time.
 */
#[inline(always)]
pub unsafe fn update_hash_roll(mut h: u32, val: u32) -> u32 {
    UPDATE_HASH_ROLL!(h, val);
    h
}

/* ===========================================================================
 * Insert string str in the dictionary using a pre-read value and set match_head
 * to the previous head of the hash chain (the most recent string with same hash key).
 * Return the previous length of the hash chain.
 */
#[inline(always)]
pub unsafe fn insert_knuth_val(s: *mut deflate_state, str: u32, val: u32) -> u32 {
    let (h, head): (u32, u32);

    UPDATE_HASH_KNUTH!(h, val);

    head = *(*s).head.add(h as usize) as u32;
    if LIKELY(head != str) {
        *(*s).prev.add((str & W_MASK!(s)) as usize) = head as Pos;
        *(*s).head.add(h as usize) = str as Pos;
    }
    head
}

/* ===========================================================================
 * Insert string str using a pre-read value, returning the previous head of the
 * hash chain. The prev link is left untouched since deflate_quick only inspects
 * the chain head and never walks the chain.
 */
#[inline(always)]
pub unsafe fn insert_knuth_val_head(s: *mut deflate_state, str: u32, val: u32) -> u32 {
    let (h, head): (u32, u32);

    UPDATE_HASH_KNUTH!(h, val);

    head = *(*s).head.add(h as usize) as u32;
    *(*s).head.add(h as usize) = str as Pos;
    head
}

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 */
#[inline(always)]
pub unsafe fn insert_knuth(s: *mut deflate_state, window: *mut c_uchar, str: u32) -> u32 {
    let strstart: *mut u8 = window.add(str as usize);
    let val: u32;
    let (h, head): (u32, u32);

    val = Z_U32_FROM_LE!(zng_memread_4(strstart));
    UPDATE_HASH_KNUTH!(h, val);

    head = *(*s).head.add(h as usize) as u32;
    if LIKELY(head != str) {
        *(*s).prev.add((str & W_MASK!(s)) as usize) = head as Pos;
        *(*s).head.add(h as usize) = str as Pos;
    }
    head
}

/* ===========================================================================
 * Insert string str read from the window, returning the previous head of the
 * hash chain. Like insert_knuth but leaves the prev link untouched for
 * deflate_quick, which only inspects the chain head.
 */
#[inline(always)]
pub unsafe fn insert_knuth_head(s: *mut deflate_state, window: *mut c_uchar, str: u32) -> u32 {
    let strstart: *mut u8 = window.add(str as usize);
    let val: u32;
    let (h, head): (u32, u32);

    val = Z_U32_FROM_LE!(zng_memread_4(strstart));
    UPDATE_HASH_KNUTH!(h, val);

    head = *(*s).head.add(h as usize) as u32;
    *(*s).head.add(h as usize) = str as Pos;
    head
}

/* ===========================================================================
 * Insert a single position into the dictionary using passed table pointers.
 */
#[inline(always)]
pub unsafe fn insert_knuth_one(headp: *mut Pos, prevp: *mut Pos, w_mask: c_uint, window: *const c_uchar, idx: u32) {
    let val: u32;
    let (h, head): (u32, u32);

    val = Z_U32_FROM_LE!(zng_memread_4(window.add(idx as usize)));
    UPDATE_HASH_KNUTH!(h, val);

    head = *headp.add(h as usize) as u32;
    if LIKELY(head != idx) {
        *prevp.add((idx & w_mask) as usize) = head as Pos;
        *headp.add(h as usize) = idx as Pos;
    }
}

#[inline(always)]
pub unsafe fn insert_roll(s: *mut deflate_state, window: *mut c_uchar, str: u32) -> u32 {
    let strstart: *mut u8 = window.add(str as usize + STD_MIN_MATCH as usize - 1);
    let (mut h, head): (u32, u32);

    h = (*s).ins_h;
    UPDATE_HASH_ROLL!(h, *strstart);
    (*s).ins_h = h;

    head = *(*s).head.add(h as usize) as u32;
    if LIKELY(head != str) {
        *(*s).prev.add((str & W_MASK!(s)) as usize) = head as Pos;
        *(*s).head.add(h as usize) = str as Pos;
    }
    head
}

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 * IN  assertion: all calls to insert_knuth_batch are made with consecutive
 *    input characters and the first STD_MIN_MATCH bytes of str are valid
 *    (except for the last STD_MIN_MATCH-1 bytes of the input file).
 */
#[inline(always)]
pub unsafe fn insert_knuth_batch_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    let mut strstart: *mut u8 = window.add(str as usize);
    let strend: *mut u8 = strstart.add(count as usize);

    /* Local pointers to avoid indirection */
    let headp: *mut Pos = (*s).head;
    let prevp: *mut Pos = (*s).prev;
    let w_mask: c_uint = W_MASK!(s);

    let mut idx: u32 = str;
    while strstart < strend {
        let val: u32;
        let (h, head): (u32, u32);

        val = Z_U32_FROM_LE!(zng_memread_4(strstart));
        UPDATE_HASH_KNUTH!(h, val);

        head = *headp.add(h as usize) as u32;
        if LIKELY(head != idx) {
            *prevp.add((idx & w_mask) as usize) = head as Pos;
            *headp.add(h as usize) = idx as Pos;
        }
        idx += 1;
        strstart = strstart.add(1);
    }
}

/* ===========================================================================
 * Like insert_knuth_batch_static(), except this spreads out max_inserts hashes over
 * the length of count. Also ensures that both the first and last entry gets hashed.
 * This assumes both count and max_inserts are 258 or less.
 */
#[inline(always)]
pub unsafe fn insert_knuth_stepped_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32, max_inserts: u32) {
    Assert!(count >= 3, c"Insert count too low");
    Assert!(max_inserts >= 2, c"max_inserts too low");

    /* Local pointers to avoid indirection */
    let headp: *mut Pos = (*s).head;
    let prevp: *mut Pos = (*s).prev;
    let w_mask: c_uint = W_MASK!(s);

    let inserts: u32 = if count < max_inserts { count } else { max_inserts };
    let intervals: u32 = inserts.wrapping_sub(1);

    /*
     * Calculate a 32-bit Fixed-Point Scale with a 16-bit fraction.
     * Safe from overflow since (count - 1) <= 257, meaning ((257 << 16) + 256) fits easily in 32 bits.
     * The rounding bias guarantees hitting the exact tail end ('str + count - 1') smoothly.
     */
    let inc_fp: u32 = ((count - 1) << 16).wrapping_add(intervals.wrapping_sub(1)) / intervals;

    /* Initialize the fixed-point index tracking register */
    let mut idx_fp: u32 = str << 16;

    for _ in 0..inserts {
        let val: u32;
        let (h, head, idx): (u32, u32, u32);

        /* Extract the real window index by shifting out the fractional bits */
        idx = idx_fp >> 16;

        /* Increment offset for next iteration */
        idx_fp = idx_fp.wrapping_add(inc_fp);

        val = Z_U32_FROM_LE!(zng_memread_4(window.add(idx as usize)));
        UPDATE_HASH_KNUTH!(h, val);

        head = *headp.add(h as usize) as u32;
        if LIKELY(head != idx) {
            *prevp.add((idx & w_mask) as usize) = head as Pos;
            *headp.add(h as usize) = idx as Pos;
        }
    }
}

/* ===========================================================================
 * Like insert_knuth_stepped_static(), except optimized for small max_inserts (deflate_fast levels)
 * The first and last position are always hashed, and an approximate middle position as well.
 * Larger max_inserts fall back to insert_knuth_stepped_static().
 */
#[inline(always)]
pub unsafe fn insert_knuth_spread_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32, max_inserts: u32) {
    Assert!(count >= 3, c"Insert count too low");
    Assert!(max_inserts >= 2, c"max_inserts too low");

    if UNLIKELY(max_inserts > 3) {
        /* In case count is bigger than 3: tuned deflate_fast level params, or NO_MEDIUM_STRATEGY */
        insert_knuth_stepped(s, window, str, count, max_inserts);
        return;
    }

    /* Local pointers to avoid indirection */
    let headp: *mut Pos = (*s).head;
    let prevp: *mut Pos = (*s).prev;
    let w_mask: c_uint = W_MASK!(s);

    /* Insert head and tail, and middle if needed */
    insert_knuth_one(headp, prevp, w_mask, window, str);
    if max_inserts == 3 {
        insert_knuth_one(headp, prevp, w_mask, window, str + ((count - 1) >> 1));
    }
    insert_knuth_one(headp, prevp, w_mask, window, str + count - 1);
}

/* ===========================================================================
 * Insert count strings read from the window, leaving the prev links untouched.
 * Used by fill_window during deflate_quick, which only inspects the chain head.
 */
#[inline(always)]
pub unsafe fn insert_knuth_batch_head_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    let mut strstart: *mut u8 = window.add(str as usize);
    let strend: *mut u8 = strstart.add(count as usize);
    let headp: *mut Pos = (*s).head;

    let mut idx: u32 = str;
    while strstart < strend {
        let val: u32;
        let h: u32;

        val = Z_U32_FROM_LE!(zng_memread_4(strstart));
        UPDATE_HASH_KNUTH!(h, val);

        *headp.add(h as usize) = idx as Pos;
        idx += 1;
        strstart = strstart.add(1);
    }
}

#[inline(always)]
pub unsafe fn insert_roll_batch_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    let mut strstart: *mut u8 = window.add(str as usize + STD_MIN_MATCH as usize - 1);
    let strend: *mut u8 = strstart.add(count as usize);

    /* Local pointers to avoid indirection */
    let headp: *mut Pos = (*s).head;
    let prevp: *mut Pos = (*s).prev;
    let mut h: u32 = (*s).ins_h;
    let w_mask: c_uint = W_MASK!(s);

    let mut idx: u32 = str;
    while strstart < strend {
        let head: u32;

        UPDATE_HASH_ROLL!(h, *strstart);

        head = *headp.add(h as usize) as u32;
        if LIKELY(head != idx) {
            *prevp.add((idx & w_mask) as usize) = head as Pos;
            *headp.add(h as usize) = idx as Pos;
        }
        idx += 1;
        strstart = strstart.add(1);
    }
    (*s).ins_h = h;
}

/* ===========================================================================
 * Mark count strings as the end of their hash chain without inserting them.
 * longest_match reads prev for every position inside a candidate match, so a
 * skipped string must not keep a link from earlier input.
 */
#[inline(always)]
unsafe fn insert_skip(s: *mut deflate_state, str: u32, count: u32) {
    let idx: u32 = str & W_MASK!(s);
    /* The range wraps around the end of prev at most once. */
    let first: u32 = MIN!(count, (*s).w_size - idx);

    write_bytes((*s).prev.add(idx as usize), 0, first as usize);
    write_bytes((*s).prev, 0, (count - first) as usize);
}

/* ===========================================================================
 * Insert only the last tail strings of a batch and end the chains of the rest.
 * IN  assertion: tail < count.
 */
#[inline(always)]
pub unsafe fn insert_knuth_batch_tail_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32, tail: u32) {
    let skip: u32 = count - tail;

    insert_skip(s, str, skip);
    insert_knuth_batch_static(s, window, str + skip, tail);
}

#[inline(always)]
pub unsafe fn insert_roll_batch_tail_static(s: *mut deflate_state, window: *mut c_uchar, mut str: u32, count: u32, tail: u32) {
    let skip: u32 = count - tail;

    insert_skip(s, str, skip);
    str += skip;
    /* Seed the rolling hash with two bytes, the insert feeds the third. */
    (*s).ins_h = update_hash_roll(*window.add(str as usize) as u32, *window.add(str as usize + 1) as u32);
    insert_roll_batch_static(s, window, str, tail);
}
