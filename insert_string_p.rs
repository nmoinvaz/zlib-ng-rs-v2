/* insert_string_p.rs -- static insert_string and insert_string_roll functions
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};

/* ===========================================================================
 * Update a hash value with the given input byte
 * IN  assertion: all calls to UPDATE_HASH are made with consecutive
 *    input characters, so that a running hash key can be computed from the
 *    previous key instead of complete recalculation each time.
 */
#[inline(always)]
pub unsafe fn update_hash(mut h: u32, val: u32) -> u32 {
    h = val.wrapping_mul(2654435761) >> 16;
    h & HASH_MASK
}

#[inline(always)]
pub unsafe fn update_hash_roll(mut h: u32, val: u32) -> u32 {
    h = (h << 5) ^ val as u8 as u32;
    h & (32768 - 1)
}

/* ===========================================================================
 * Quick insert string str in the dictionary using a pre-read value and set match_head
 * to the previous head of the hash chain (the most recent string with same hash key).
 * Return the previous length of the hash chain.
 */
#[inline(always)]
pub unsafe fn quick_insert_value(s: *mut deflate_state, str: u32, val: u32) -> u32 {
    let (mut h, hm, head): (u32, u32, u32);

    h = val.wrapping_mul(2654435761) >> 16;
    h &= HASH_MASK;
    hm = h;

    head = *(*s).head.add(hm as usize) as u32;
    if LIKELY(head != str) {
        *(*s).prev.add((str & W_MASK!(s)) as usize) = head as Pos;
        *(*s).head.add(hm as usize) = str as Pos;
    }
    head
}

#[inline(always)]
pub unsafe fn quick_insert_value_roll(s: *mut deflate_state, str: u32, val: u32) -> u32 {
    let (hm, head): (u32, u32);

    (*s).ins_h = ((*s).ins_h << 5) ^ val as u8 as u32;
    (*s).ins_h &= 32768 - 1;
    hm = (*s).ins_h;

    head = *(*s).head.add(hm as usize) as u32;
    if LIKELY(head != str) {
        *(*s).prev.add((str & W_MASK!(s)) as usize) = head as Pos;
        *(*s).head.add(hm as usize) = str as Pos;
    }
    head
}

/* ===========================================================================
 * Quick insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 */
#[inline(always)]
pub unsafe fn quick_insert_string(s: *mut deflate_state, window: *mut c_uchar, str: u32) -> u32 {
    let strstart: *mut u8 = window.add(str as usize);
    let val: u32;
    let (mut h, hm, head): (u32, u32, u32);

    val = Z_U32_FROM_LE!(zng_memread_4(strstart));
    h = val.wrapping_mul(2654435761) >> 16;
    h &= HASH_MASK;
    hm = h;

    head = *(*s).head.add(hm as usize) as u32;
    if LIKELY(head != str) {
        *(*s).prev.add((str & W_MASK!(s)) as usize) = head as Pos;
        *(*s).head.add(hm as usize) = str as Pos;
    }
    head
}

#[inline(always)]
pub unsafe fn quick_insert_string_roll(s: *mut deflate_state, window: *mut c_uchar, str: u32) -> u32 {
    let strstart: *mut u8 = window.add(str as usize + STD_MIN_MATCH as usize - 1);
    let val: u32;
    let (hm, head): (u32, u32);

    val = *strstart as u32;
    (*s).ins_h = ((*s).ins_h << 5) ^ val as u8 as u32;
    (*s).ins_h &= 32768 - 1;
    hm = (*s).ins_h;

    head = *(*s).head.add(hm as usize) as u32;
    if LIKELY(head != str) {
        *(*s).prev.add((str & W_MASK!(s)) as usize) = head as Pos;
        *(*s).head.add(hm as usize) = str as Pos;
    }
    head
}

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 * IN  assertion: all calls to INSERT_STRING are made with consecutive
 *    input characters and the first STD_MIN_MATCH bytes of str are valid
 *    (except for the last STD_MIN_MATCH-1 bytes of the input file).
 */
#[inline(always)]
pub unsafe fn insert_string_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    let mut strstart: *mut u8 = window.add(str as usize);
    let strend: *mut u8 = strstart.add(count as usize);

    /* Local pointers to avoid indirection */
    let headp: *mut Pos = (*s).head;
    let prevp: *mut Pos = (*s).prev;
    let w_mask: c_uint = W_MASK!(s);

    let mut idx: u32 = str;
    while strstart < strend {
        let val: u32;
        let (mut h, hm, head): (u32, u32, u32);

        val = Z_U32_FROM_LE!(zng_memread_4(strstart));
        h = val.wrapping_mul(2654435761) >> 16;
        h &= HASH_MASK;
        hm = h;

        head = *headp.add(hm as usize) as u32;
        if LIKELY(head != idx) {
            *prevp.add((idx & w_mask) as usize) = head as Pos;
            *headp.add(hm as usize) = idx as Pos;
        }
        idx += 1;
        strstart = strstart.add(1);
    }
}

#[inline(always)]
pub unsafe fn insert_string_roll_static(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32) {
    let mut strstart: *mut u8 = window.add(str as usize + STD_MIN_MATCH as usize - 1);
    let strend: *mut u8 = strstart.add(count as usize);

    /* Local pointers to avoid indirection */
    let headp: *mut Pos = (*s).head;
    let prevp: *mut Pos = (*s).prev;
    let w_mask: c_uint = W_MASK!(s);

    let mut idx: u32 = str;
    while strstart < strend {
        let val: u32;
        let (hm, head): (u32, u32);

        val = *strstart as u32;
        (*s).ins_h = ((*s).ins_h << 5) ^ val as u8 as u32;
        (*s).ins_h &= 32768 - 1;
        hm = (*s).ins_h;

        head = *headp.add(hm as usize) as u32;
        if LIKELY(head != idx) {
            *prevp.add((idx & w_mask) as usize) = head as Pos;
            *headp.add(hm as usize) = idx as Pos;
        }
        idx += 1;
        strstart = strstart.add(1);
    }
}
