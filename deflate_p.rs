/* deflate_p.rs -- Private inline functions and macros shared with more than
 *                one deflate method
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::trees::*;
#[cfg(feature = "zlib_debug")]
use crate::zutil::{MAX_MATCH, MIN_MATCH};
use core::ffi::{c_int, c_uchar, c_uint};

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 * IN  assertion: all calls to to INSERT_STRING are made with consecutive
 *    input characters and the first MIN_MATCH bytes of str are valid
 *    (except for the last MIN_MATCH-1 bytes of the input file).
 */
pub unsafe fn insert_string_c(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos {
    let mut ret: Pos = 0;

    for idx in 0..count {
        UPDATE_HASH!(s, (*s).ins_h, str as c_uint + idx);

        let head: Pos = *(*s).head.add((*s).ins_h as usize);
        if head as c_uint != str as c_uint + idx {
            *(*s).prev.add(((str as c_uint + idx) & (*s).w_mask) as usize) = head;
            *(*s).head.add((*s).ins_h as usize) = (str as c_uint + idx) as Pos;
            if idx == count - 1 {
                ret = head;
            }
        } else if idx == count - 1 {
            ret = (str as c_uint + idx) as Pos;
        }
    }
    ret
}

/* ===========================================================================
 * Save the match info and tally the frequency counts. Return true if
 * the current block must be flushed.
 */

#[inline]
pub unsafe fn zng_tr_tally_lit(s: *mut deflate_state, c: c_uchar) -> c_int {
    /* c is the unmatched char */
    let sym_next = (*s).sym_next;
    (*s).sym_next += 1;
    *(*s).sym_buf.add(sym_next as usize) = 0;
    let sym_next = (*s).sym_next;
    (*s).sym_next += 1;
    *(*s).sym_buf.add(sym_next as usize) = 0;
    let sym_next = (*s).sym_next;
    (*s).sym_next += 1;
    *(*s).sym_buf.add(sym_next as usize) = c;
    (*s).dyn_ltree[c as usize].fc.freq += 1;
    Assert!(c as c_uint <= MAX_MATCH - MIN_MATCH, c"zng_tr_tally: bad literal");
    ((*s).sym_next == (*s).sym_end) as c_int
}

#[inline]
pub unsafe fn zng_tr_tally_dist(
    s: *mut deflate_state,
    mut dist: c_uint, /* distance of matched string */
    len: c_uchar,     /* match length-MIN_MATCH */
) -> c_int {
    let sym_next = (*s).sym_next;
    (*s).sym_next += 1;
    *(*s).sym_buf.add(sym_next as usize) = dist as c_uchar;
    let sym_next = (*s).sym_next;
    (*s).sym_next += 1;
    *(*s).sym_buf.add(sym_next as usize) = (dist >> 8) as c_uchar;
    let sym_next = (*s).sym_next;
    (*s).sym_next += 1;
    *(*s).sym_buf.add(sym_next as usize) = len;
    (*s).matches += 1;
    dist = dist.wrapping_sub(1);
    Assert!(
        (dist as u16) < MAX_DIST!(s) as u16 && (d_code!(dist) as u16) < D_CODES as u16,
        c"zng_tr_tally: bad match"
    );

    (*s).dyn_ltree[zng_length_code[len as usize] as usize + LITERALS + 1].fc.freq += 1;
    (*s).dyn_dtree[d_code!(dist) as usize].fc.freq += 1;
    ((*s).sym_next == (*s).sym_end) as c_int
}

/* ===========================================================================
 * Flush the current block, with given end-of-file flag.
 * IN assertion: strstart is set to the end of the current match.
 */
macro_rules! FLUSH_BLOCK_ONLY {
    ($s:expr, $last:expr) => {
        zng_tr_flush_block(
            $s,
            if (*$s).block_start >= 0 {
                (*$s).window.add((*$s).block_start as usize)
            } else {
                core::ptr::null_mut()
            },
            ((*$s).strstart as core::ffi::c_long - (*$s).block_start) as core::ffi::c_ulong,
            $last as core::ffi::c_int,
        );
        (*$s).block_start = (*$s).strstart as core::ffi::c_long;
        flush_pending((*$s).strm);
        Tracev!("[FLUSH]");
    };
}
pub(crate) use FLUSH_BLOCK_ONLY;

/* Same but force premature exit if necessary. */
macro_rules! FLUSH_BLOCK {
    ($s:expr, $last:expr) => {
        FLUSH_BLOCK_ONLY!($s, $last);
        if (*(*$s).strm).avail_out == 0 {
            return if $last { finish_started } else { need_more };
        }
    };
}
pub(crate) use FLUSH_BLOCK;

/* Maximum stored block length in deflate format (not including header). */
pub const MAX_STORED: c_uint = 65535;

/* Minimum of a and b. */
macro_rules! MIN {
    ($a:expr, $b:expr) => {
        if $a > $b { $b } else { $a }
    };
}
pub(crate) use MIN;
