/*
 * Set match_start to the longest match starting at the given string and
 * return its length. Matches shorter or equal to prev_length are discarded,
 * in which case the result is equal to prev_length and match_start is garbage.
 *
 * IN assertions: cur_match is the head of the hash chain for the current
 * string (strstart) and its distance is <= MAX_DIST, and prev_length >=1
 * OUT assertion: the match length is not greater than s->lookahead
 */

use crate::compare258::*;
use crate::deflate::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};

/*
 * Standard longest_match
 *
 */
#[cfg(not(feature = "unaligned_ok"))]
#[inline]
pub unsafe fn longest_match(s: *mut deflate_state, mut cur_match: IPos) -> c_uint {
    let wmask: c_uint = (*s).w_mask;
    let prev: *const Pos = (*s).prev;

    let mut chain_length: c_uint;
    let limit: IPos;
    let (mut len, mut best_len, nice_match): (c_uint, c_uint, c_uint);
    let scan: *mut c_uchar;
    let mut r#match: *mut c_uchar;
    let strend: *mut c_uchar;
    let (mut scan_end, mut scan_end1): (c_uchar, c_uchar);

    /*
     * The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple
     * of 16. It is easy to get rid of this optimization if necessary.
     */
    Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

    /*
     * Do not waste too much time if we already have a good match
     */
    best_len = if (*s).prev_length != 0 { (*s).prev_length } else { 1 };
    chain_length = (*s).max_chain_length;
    if best_len >= (*s).good_match {
        chain_length >>= 2;
    }

    /*
     * Do not looks for matches beyond the end of the input. This is
     * necessary to make deflate deterministic
     */
    nice_match = if (*s).nice_match as c_uint > (*s).lookahead {
        (*s).lookahead
    } else {
        (*s).nice_match as c_uint
    };

    /*
     * Stop when cur_match becomes <= limit. To simplify the code,
     * we prevent matches with the string of window index 0
     */
    limit = if (*s).strstart > MAX_DIST!(s) {
        (*s).strstart - MAX_DIST!(s)
    } else {
        0
    };

    scan = (*s).window.add((*s).strstart as usize);
    strend = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize);
    scan_end1 = *scan.add(best_len.wrapping_sub(1) as usize);
    scan_end = *scan.add(best_len as usize);

    Assert!((*s).strstart as core::ffi::c_ulong <= (*s).window_size - MIN_LOOKAHEAD as core::ffi::c_ulong,
            c"need lookahead");
    'search: loop {
        'next: {
            if cur_match >= (*s).strstart {
                break 'search;
            }
            r#match = (*s).window.add(cur_match as usize);

            /*
             * Skip to next match if the match length cannot increase
             * or if the match length is less than 2. Note that the checks
             * below for insufficient lookahead only occur occasionally
             * for performance reasons. Therefore uninitialized memory
             * will be accessed and conditional jumps will be made that
             * depend on those values. However the length of the match
             * is limited to the lookahead, so the output of deflate is not
             * affected by the uninitialized values.
             */
            if *r#match.add(best_len as usize) != scan_end ||
                *r#match.add(best_len.wrapping_sub(1) as usize) != scan_end1 ||
                *r#match != *scan ||
                *r#match.add(1) != *scan.add(1) {
                break 'next;
            }

            len = compare258_c(scan, r#match) as c_uint;
            Assert!(scan.add(len as usize) <= window.add((*s).window_size as usize - 1), c"wild scan");

            if len > best_len {
                (*s).match_start = cur_match;
                best_len = len;
                if len >= nice_match {
                    break 'search;
                }
                scan_end1 = *scan.add(best_len.wrapping_sub(1) as usize);
                scan_end = *scan.add(best_len as usize);
            } else {
                /*
                 * The probability of finding a match later if we here
                 * is pretty low, so for performance it's best to
                 * outright stop here for the lower compression levels
                 */
                if (*s).level < TRIGGER_LEVEL {
                    break 'search;
                }
            }
        }
        cur_match = *prev.add((cur_match & wmask) as usize) as IPos;
        if cur_match <= limit {
            break;
        }
        chain_length = chain_length.wrapping_sub(1);
        if chain_length == 0 {
            break;
        }
    }

    if best_len <= (*s).lookahead {
        return best_len;
    }
    (*s).lookahead
}

/*
 * UNALIGNED_OK longest_match
 *
 */
/* ARM 32-bit builds perform better, on average, with std2. */
#[cfg(all(
    feature = "unaligned_ok",
    not(any(all(any(feature = "have_builtin_ctz", feature = "have_builtin_ctzll"), target_endian = "little", not(target_arch = "arm")), target_env = "msvc"))
))]
#[inline]
pub unsafe fn longest_match(s: *mut deflate_state, mut cur_match: IPos) -> c_uint {
    let wmask: c_uint = (*s).w_mask;
    let prev: *const Pos = (*s).prev;

    let mut chain_length: c_uint;
    let limit: IPos;
    let (mut len, mut best_len, nice_match): (c_uint, c_uint, c_uint);
    let scan: *mut c_uchar;
    let strend: *mut c_uchar;
    let (scan_start, mut scan_end): (u16, u16);

    macro_rules! ushort {
        ($p:expr) => {
            ($p as *const u16).read_unaligned()
        };
    }

    /*
     * The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple
     * of 16. It is easy to get rid of this optimization if necessary.
     */
    Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

    /*
     * Do not waste too much time if we already have a good match
     */
    best_len = if (*s).prev_length != 0 { (*s).prev_length } else { 1 };
    chain_length = (*s).max_chain_length;
    if best_len >= (*s).good_match {
        chain_length >>= 2;
    }

    /*
     * Do not looks for matches beyond the end of the input. This is
     * necessary to make deflate deterministic
     */
    nice_match = if (*s).nice_match as c_uint > (*s).lookahead {
        (*s).lookahead
    } else {
        (*s).nice_match as c_uint
    };

    /*
     * Stop when cur_match becomes <= limit. To simplify the code,
     * we prevent matches with the string of window index 0
     */
    limit = if (*s).strstart > MAX_DIST!(s) {
        (*s).strstart - MAX_DIST!(s)
    } else {
        0
    };

    scan = (*s).window.add((*s).strstart as usize);
    strend = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize - 1);
    scan_start = ushort!(scan);
    scan_end = ushort!(scan.add(best_len as usize).sub(1));

    Assert!((*s).strstart as core::ffi::c_ulong <= (*s).window_size - MIN_LOOKAHEAD as core::ffi::c_ulong,
            c"need lookahead");
    'search: loop {
        'next: {
            let r#match: *mut c_uchar;
            if cur_match >= (*s).strstart {
                break 'search;
            }
            r#match = (*s).window.add(cur_match as usize);

            /*
             * Skip to next match if the match length cannot increase
             * or if the match length is less than 2. Note that the checks
             * below for insufficient lookahead only occur occasionally
             * for performance reasons. Therefore uninitialized memory
             * will be accessed and conditional jumps will be made that
             * depend on those values. However the length of the match
             * is limited to the lookahead, so the output of deflate is not
             * affected by the uninitialized values.
             */
            if LIKELY(ushort!(r#match.add(best_len as usize).sub(1)) != scan_end) {
                break 'next;
            }
            if ushort!(r#match) != scan_start {
                break 'next;
            }

            len = compare258_unaligned_16(scan, r#match) as c_uint;
            Assert!(scan.add(len as usize) <= window.add((*s).window_size as usize - 1), c"wild scan");

            if len > best_len {
                (*s).match_start = cur_match;
                best_len = len;
                if len >= nice_match {
                    break 'search;
                }
                scan_end = ushort!(scan.add(best_len as usize).sub(1));
            } else {
                /*
                 * The probability of finding a match later if we here
                 * is pretty low, so for performance it's best to
                 * outright stop here for the lower compression levels
                 */
                if (*s).level < TRIGGER_LEVEL {
                    break 'search;
                }
            }
        }
        chain_length = chain_length.wrapping_sub(1);
        if chain_length == 0 {
            break;
        }
        cur_match = *prev.add((cur_match & wmask) as usize) as IPos;
        if cur_match <= limit {
            break;
        }
    }

    if best_len <= (*s).lookahead {
        return best_len;
    }
    (*s).lookahead
}

/* longest_match() with minor change to improve performance (in terms of
 * execution time).
 *
 * The pristine longest_match() function is sketched below (strip the
 * then-clause of the "#ifdef UNALIGNED_OK"-directive)
 *
 * ------------------------------------------------------------
 * unsigned int longest_match(...) {
 *    ...
 *    do {
 *        match = s->window + cur_match;                //s0
 *        if (*(ushf*)(match+best_len-1) != scan_end || //s1
 *            *(ushf*)match != scan_start) continue;    //s2
 *        ...
 *
 *        do {
 *        } while (*(ushf*)(scan+=2) == *(ushf*)(match+=2) &&
 *                 *(ushf*)(scan+=2) == *(ushf*)(match+=2) &&
 *                 *(ushf*)(scan+=2) == *(ushf*)(match+=2) &&
 *                 *(ushf*)(scan+=2) == *(ushf*)(match+=2) &&
 *                 scan < strend); //s3
 *
 *        ...
 *    } while(cond); //s4
 *
 * -------------------------------------------------------------
 *
 * The change include:
 *
 *  1) The hottest statements of the function is: s0, s1 and s4. Pull them
 *     together to form a new loop. The benefit is two-fold:
 *
 *    o. Ease the compiler to yield good code layout: the conditional-branch
 *       corresponding to s1 and its biased target s4 become very close (likely,
 *       fit in the same cache-line), hence improving instruction-fetching
 *       efficiency.
 *
 *    o. Ease the compiler to promote "s->window" into register. "s->window"
 *       is loop-invariant; it is supposed to be promoted into register and keep
 *       the value throughout the entire loop. However, there are many such
 *       loop-invariant, and x86-family has small register file; "s->window" is
 *       likely to be chosen as register-allocation victim such that its value
 *       is reloaded from memory in every single iteration. By forming a new loop,
 *       "s->window" is loop-invariant of that newly created tight loop. It is
 *       lot easier for compiler to promote this quantity to register and keep
 *       its value throughout the entire small loop.
 *
 * 2) Transfrom s3 such that it examines sizeof(long)-byte-match at a time.
 *    This is done by:
 *        ------------------------------------------------
 *        v1 = load from "scan" by sizeof(long) bytes
 *        v2 = load from "match" by sizeof(lnog) bytes
 *        v3 = v1 xor v2
 *        match-bit = little-endian-machine(yes-for-x86) ?
 *                     count-trailing-zero(v3) :
 *                     count-leading-zero(v3);
 *
 *        match-byte = match-bit/8
 *
 *        "scan" and "match" advance if necessary
 *       -------------------------------------------------
 */

/* The count of trailing zeros only gives the first different byte on little endian machines. */
#[cfg(all(
    feature = "unaligned_ok",
    any(all(any(feature = "have_builtin_ctz", feature = "have_builtin_ctzll"), target_endian = "little", not(target_arch = "arm")), target_env = "msvc")
))]
#[inline]
pub unsafe fn longest_match(s: *mut deflate_state, mut cur_match: IPos) -> c_uint {
    macro_rules! ushort {
        ($p:expr) => {
            ($p as *const u16).read_unaligned()
        };
    }
    let strstart: c_uint = (*s).strstart;
    let mut chain_length: c_uint = (*s).max_chain_length; /* max hash chain length */
    let window: *mut c_uchar = (*s).window;
    let scan: *mut c_uchar = window.add(strstart as usize); /* current string */
    let mut r#match: *mut c_uchar;                       /* matched string */
    let mut len: c_uint;                              /* length of current match */
    let mut best_len: c_uint = if (*s).prev_length != 0 { (*s).prev_length } else { 1 };     /* best match length so far */
    let mut nice_match: c_uint = (*s).nice_match as c_uint; /* stop if match long enough */
    let limit: IPos = if strstart > MAX_DIST!(s) {
        strstart - MAX_DIST!(s)
    } else {
        NIL
    };
    /* Stop when cur_match becomes <= limit. To simplify the code,
     * we prevent matches with the string of window index 0.
     */
    let prev: *mut Pos = (*s).prev;
    let wmask: c_uint = (*s).w_mask;

    let strend: *mut c_uchar = window.add(strstart as usize).add(MAX_MATCH as usize);
    let scan_start: u16 = ushort!(scan);
    let mut scan_end: u16 = ushort!(scan.add(best_len as usize).sub(1));

    /* The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple of 16.
     * It is easy to get rid of this optimization if necessary.
     */
    Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

    /* Do not waste too much time if we already have a good match: */
    if (*s).prev_length >= (*s).good_match {
        chain_length >>= 2;
    }
    /* Do not look for matches beyond the end of the input. This is necessary
     * to make deflate deterministic.
     */
    if nice_match > (*s).lookahead {
        nice_match = (*s).lookahead;
    }

    Assert!(strstart as core::ffi::c_ulong <= (*s).window_size - MIN_LOOKAHEAD as core::ffi::c_ulong, c"need lookahead");

    'search: loop {
        if cur_match >= strstart {
            break 'search;
        }

        /* Skip to next match if the match length cannot increase
         * or if the match length is less than 2.  Note that the checks below
         * for insufficient lookahead only occur occasionally for performance
         * reasons.  Therefore uninitialized memory will be accessed, and
         * conditional jumps will be made that depend on those values.
         * However the length of the match is limited to the lookahead, so
         * the output of deflate is not affected by the uninitialized values.
         */
        loop {
            r#match = window.add(cur_match as usize);
            if LIKELY(ushort!(r#match.add(best_len as usize).sub(1)) != scan_end
                || ushort!(r#match) != scan_start) {
                cur_match = *prev.add((cur_match & wmask) as usize) as IPos;
                if cur_match <= limit {
                    break 'search;
                }
                chain_length = chain_length.wrapping_sub(1);
                if chain_length == 0 {
                    break 'search;
                }
                continue;
            }
            break;
        }

        #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
        {
            len = compare258_unaligned_64(scan, r#match) as c_uint;
        }
        #[cfg(all(any(feature = "have_builtin_ctz", target_env = "msvc"), not(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))))]
        {
            len = compare258_unaligned_32(scan, r#match) as c_uint;
        }

        Assert!(scan.add(len as usize) <= window.add((*s).window_size as usize - 1), c"wild scan");

        if len > best_len {
            (*s).match_start = cur_match;
            best_len = len;
            if len >= nice_match {
                break 'search;
            }
            scan_end = ushort!(scan.add(best_len as usize).sub(1));
        } else {
            /*
             * The probability of finding a match later if we here
             * is pretty low, so for performance it's best to
             * outright stop here for the lower compression levels
             */
            if (*s).level < TRIGGER_LEVEL {
                break 'search;
            }
        }
        cur_match = *prev.add((cur_match & wmask) as usize) as IPos;
        if cur_match <= limit {
            break;
        }
        chain_length = chain_length.wrapping_sub(1);
        if chain_length == 0 {
            break;
        }
    }

    if best_len <= (*s).lookahead {
        return best_len;
    }
    (*s).lookahead
}
