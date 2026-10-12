/* deflate_p.rs -- Private inline functions and macros shared with more than
 *                one deflate method
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

#[cfg(not(feature = "s390_dfltcc_deflate"))]
use crate::deflate::hooks::DEFLATE_NEED_CHECKSUM;
use crate::deflate::*;
#[cfg(feature = "s390_dfltcc_deflate")]
use crate::dfltcc_deflate::{DEFLATE_NEED_CHECKSUM, dfltcc_can_deflate};
use crate::fallback_builtins::zng_bitreverse16;
use crate::functable::*;
use crate::trees::zng_tr_flush_bits;
use crate::trees_tbl::*;
use crate::zbuild::*;
use crate::zmemory::*;
#[cfg(feature = "zlib_debug")]
use crate::zutil::{STD_MAX_MATCH, STD_MIN_MATCH, z_error, z_verbose};
use crate::zlib::z_stream;
use core::ffi::{c_int, c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

/* ===========================================================================
 * Check that the match at match_start is indeed a match.
 */
#[cfg(feature = "zlib_debug")]
#[inline]
pub unsafe fn check_match(s: *mut deflate_state, mut start: u32, mut r#match: u32, mut length: u32) {
    /* check that the match length is valid*/
    if length < STD_MIN_MATCH || length > STD_MAX_MATCH {
        eprintln!(" start {}, match {}, length {}", start, r#match, length);
        z_error(c"invalid match length");
    }
    /* check that the match isn't at the same position as the start string */
    if r#match == start {
        eprintln!(" start {}, match {}, length {}", start, r#match, length);
        z_error(c"invalid match position");
    }
    /* check that the match is indeed a match */
    if core::slice::from_raw_parts((*s).window.add(r#match as usize), length as usize) !=
        core::slice::from_raw_parts((*s).window.add(start as usize), length as usize) {
        let mut i: i32 = 0;
        eprintln!(" start {}, match {}, length {}", start, r#match, length);
        loop {
            eprintln!("  {:03}: match [{:02x}] start [{:02x}]", i, *(*s).window.add(r#match as usize), *(*s).window.add(start as usize));
            i += 1;
            r#match += 1;
            start += 1;
            length -= 1;
            if length == 0 {
                break;
            }
        }
        z_error(c"invalid match");
    }
    if z_verbose > 1 {
        eprint!("\\[{},{}]", start - r#match, length);
        while length != 0 {
            eprint!("{}", *(*s).window.add(start as usize) as char);
            start += 1;
            length -= 1;
        }
    }
}
#[cfg(not(feature = "zlib_debug"))]
#[inline]
pub unsafe fn check_match(s: *mut deflate_state, start: u32, r#match: u32, length: u32) {}

/* ===========================================================================
 * Save the match info and tally the frequency counts. Return true if
 * the current block must be flushed.
 */

#[inline]
pub unsafe fn zng_tr_tally_lit(s: *mut deflate_state, c: c_uchar) -> c_int {
    /* c is the unmatched char */
    let sym_next: c_uint = (*s).sym_next;
    #[cfg(feature = "lit_mem")]
    {
        *(*s).d_buf.add(sym_next as usize) = 0;
        *(*s).l_buf.add(sym_next as usize) = c;
        (*s).sym_next = sym_next + 1;
    }
    #[cfg(not(feature = "lit_mem"))]
    {
        if OPTIMAL_CMP >= 32 {
            zng_memwrite_4((*s).sym_buf.add(sym_next as usize), Z_U32_TO_LE!((c as u32) << 16));
        } else {
            *(*s).sym_buf.add(sym_next as usize) = 0;
            *(*s).sym_buf.add(sym_next as usize + 1) = 0;
            *(*s).sym_buf.add(sym_next as usize + 2) = c;
        }
        (*s).sym_next = sym_next + 3;
    }
    (*s).dyn_ltree[c as usize].fc.freq += 1;
    Tracevv!("{}", c as char);
    Assert!(c as c_uint <= STD_MAX_MATCH - STD_MIN_MATCH, c"zng_tr_tally: bad literal");
    ((*s).sym_next == (*s).sym_end) as c_int
}

#[inline]
pub unsafe fn zng_tr_tally_dist(
    s: *mut deflate_state,
    mut dist: u32, /* distance of matched string */
    len: u32,      /* match length-STD_MIN_MATCH */
) -> c_int {
    let sym_next: c_uint = (*s).sym_next;
    #[cfg(feature = "lit_mem")]
    {
        Assert!(dist <= u16::MAX as u32, c"dist should fit in uint16_t");
        Assert!(len <= u8::MAX as u32, c"len should fit in uint8_t");
        *(*s).d_buf.add(sym_next as usize) = dist as u16;
        *(*s).l_buf.add(sym_next as usize) = len as c_uchar;
        (*s).sym_next = sym_next + 1;
    }
    #[cfg(not(feature = "lit_mem"))]
    {
        if OPTIMAL_CMP >= 32 {
            zng_memwrite_4((*s).sym_buf.add(sym_next as usize), Z_U32_TO_LE!(dist | (len << 16)));
        } else {
            *(*s).sym_buf.add(sym_next as usize) = dist as c_uchar;
            *(*s).sym_buf.add(sym_next as usize + 1) = (dist >> 8) as c_uchar;
            *(*s).sym_buf.add(sym_next as usize + 2) = len as c_uchar;
        }
        (*s).sym_next = sym_next + 3;
    }
    dist = dist.wrapping_sub(1);
    Assert!(
        dist < MAX_DIST!(s) && (d_code!(dist) as u16) < D_CODES as u16,
        c"zng_tr_tally: bad match"
    );

    (*s).dyn_ltree[zng_length_code[len as usize] as usize + LITERALS + 1].fc.freq += 1;
    (*s).dyn_dtree[d_code!(dist) as usize].fc.freq += 1;
    ((*s).sym_next == (*s).sym_end) as c_int
}

/* =========================================================================
 * Flush as much pending output as possible. All deflate() output, except for some
 * deflate_stored() output, goes through this function so some applications may wish to
 * modify it to avoid allocating a large strm->next_out buffer and copying into it.
 * See also read_buf().
 */
#[inline(always)]
pub unsafe fn flush_pending_inline(strm: *mut z_stream) {
    let len: u32;
    let s = (*strm).state as *mut deflate_state;

    zng_tr_flush_bits(s);
    len = MIN!((*s).pending, (*strm).avail_out);
    if len == 0 {
        return;
    }

    Tracev!("[FLUSH]");
    copy_nonoverlapping((*s).pending_out, (*strm).next_out, len as usize);
    (*strm).next_out = (*strm).next_out.add(len as usize);
    (*s).pending_out = (*s).pending_out.add(len as usize);
    (*strm).total_out = ((*strm).total_out as u64 + len as u64) as _;
    (*strm).avail_out -= len;
    (*s).pending -= len;
    if (*s).pending == 0 {
        (*s).pending_out = (*s).pending_buf;
    }
}

/* ===========================================================================
 * Reverse the first len bits of a code using bit manipulation
 */
#[inline(always)]
pub unsafe fn bi_reverse(
    code: u16,  /* the value to invert */
    len: c_int, /* its bit length */
) -> u16 {
    Assert!(len >= 1 && len <= 15, c"code length must be 1-15");
    zng_bitreverse16(code) >> (16 - len)
}

/* ===========================================================================
 * Read a new buffer from the current input stream, update the adler32 and total number of
 * bytes read.  All deflate() input goes through this function so some applications may wish
 * to modify it to avoid allocating a large strm->next_in buffer and copying from it.
 * See also flush_pending_inline().
 */
#[inline(always)]
pub unsafe fn read_buf(strm: *mut z_stream, buf: *mut c_uchar, size: c_uint) -> c_uint {
    let s = (*strm).state as *mut deflate_state;
    let len: u32 = MIN!((*strm).avail_in, size);

    if len == 0 {
        return 0;
    }

    if !DEFLATE_NEED_CHECKSUM!(strm) {
        copy_nonoverlapping((*strm).next_in, buf, len as usize);
    } else if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
        (*strm).adler = FUNCTABLE_CALL!(crc32_copy)((*strm).adler as u32, buf, (*strm).next_in, len as usize) as _;
    } else if (*s).wrap == 1 {
        (*strm).adler = FUNCTABLE_CALL!(adler32_copy)((*strm).adler as u32, buf, (*strm).next_in, len as usize) as _;
    } else {
        copy_nonoverlapping((*strm).next_in, buf, len as usize);
    }

    (*strm).avail_in -= len;
    (*strm).next_in = (*strm).next_in.add(len as usize);
    (*strm).total_in = ((*strm).total_in as u64 + len as u64) as _;
    len
}

/* ===========================================================================
 * Check whether a max-length match just emitted continues at s->strstart.
 * Minimum length 8 is chosen to avoid compression losses from skipping the search for a better match elsewhere.
 * The caller must ensure s->lookahead >= MIN_LOOKAHEAD and that s->strstart + STD_MAX_MATCH fits in the window.
 * Returns 0 for no match, or a match length between 8-258.
 */
#[inline(always)]
pub unsafe fn max_match_continues(window: *const c_uchar, strstart: c_uint, dist: u32) -> u32 {
    let scan: *const u8 = window.add(strstart as usize);

    if LIKELY(zng_memread_8(scan) != zng_memread_8(scan.sub(dist as usize))) {
        return 0;
    }

    FUNCTABLE_CALL!(compare256)(scan.add(2), scan.sub(dist as usize).add(2)) + 2
}

/* ===========================================================================
 * Flush the current block, with given end-of-file flag.
 * IN assertion: strstart is set to the end of the current match.
 */
macro_rules! FLUSH_BLOCK_ONLY {
    ($s:expr, $window:expr, $last:expr) => {
        let block_start: core::ffi::c_int = (*$s).block_start;
        zng_tr_flush_block(
            $s,
            if block_start >= 0 {
                $window.add(block_start as usize)
            } else {
                core::ptr::null_mut()
            },
            ((*$s).strstart as core::ffi::c_int - block_start) as u32,
            $last as core::ffi::c_int,
        );
        (*$s).block_start = (*$s).strstart as core::ffi::c_int;
        flush_pending((*$s).strm);
    };
}
pub(crate) use FLUSH_BLOCK_ONLY;

/* Same but force premature exit if necessary. */
macro_rules! FLUSH_BLOCK {
    ($s:expr, $window:expr, $last:expr) => {
        FLUSH_BLOCK_ONLY!($s, $window, $last);
        if (*(*$s).strm).avail_out == 0 {
            return if $last { finish_started } else { need_more };
        }
    };
}
pub(crate) use FLUSH_BLOCK;

/* Maximum stored block length in deflate format (not including header). */
pub const MAX_STORED: c_uint = 65535;

/* Compression function. Returns the block state after the call. */
pub type compress_func = unsafe fn(s: *mut deflate_state, flush: c_int) -> block_state;
