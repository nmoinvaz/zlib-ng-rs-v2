/* deflate_p.rs -- Private inline functions and macros shared with more than
 *                one deflate method
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use core::ffi::c_uint;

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
