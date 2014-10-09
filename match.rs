/*
 * Set match_start to the longest match starting at the given string and
 * return its length. Matches shorter or equal to prev_length are discarded,
 * in which case the result is equal to prev_length and match_start is garbage.
 *
 * IN assertions: cur_match is the head of the hash chain for the current
 *      string (strstart) and its distance is <= MAX_DIST, and prev_length >=1
 * OUT assertion: the match length is not greater than s->lookahead
 */

#[cfg(not(any(feature = "unaligned_ok", feature = "fastest")))]
use std1_longest_match as longest_match;

/*
 * Standard longest_match
 *
 */
#[cfg(not(any(feature = "unaligned_ok", feature = "fastest")))]
unsafe fn std1_longest_match(s: *mut deflate_state, mut cur_match: IPos) -> c_uint {
    let wmask: c_uint = (*s).w_mask;
    let prev: *const Posf = (*s).prev;

    let mut chain_length: c_uint;
    let limit: IPos;
    let (mut len, mut best_len, nice_match): (c_int, c_int, c_int);
    let mut scan: *mut c_uchar;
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
    best_len = (*s).prev_length as c_int;
    chain_length = (*s).max_chain_length;
    if best_len as uInt >= (*s).good_match {
        chain_length >>= 2;
    }

    /*
     * Do not looks for matches beyond the end of the input. This is
     * necessary to make deflate deterministic
     */
    nice_match = if (*s).nice_match as uInt > (*s).lookahead {
        (*s).lookahead as c_int
    } else {
        (*s).nice_match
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
    scan_end1 = *scan.offset(best_len as isize - 1);
    scan_end = *scan.offset(best_len as isize);

    Assert!((*s).strstart as ulg <= (*s).window_size - MIN_LOOKAHEAD as ulg,
            c"need lookahead");
    'search: loop {
        'next: {
            Assert!(cur_match < (*s).strstart, c"no future");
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
            if *r#match.offset(best_len as isize) != scan_end ||
                *r#match.offset(best_len as isize - 1) != scan_end1 ||
                *r#match != *scan {
                break 'next;
            }
            r#match = r#match.add(1);
            if *r#match != *scan.add(1) {
                break 'next;
            }

            /*
             * The check at best_len-1 can be removed because it will
             * be made again later. (This heuristic is not always a win.)
             * It is not necessary to compare scan[2] and match[2] since
             * they are always equal when the other bytes match, given
             * that the hash keys are equal and that HASH_BITS >= 8.
             */
            macro_rules! next_equal {
                () => {{
                    scan = scan.add(1);
                    r#match = r#match.add(1);
                    *scan == *r#match
                }};
            }
            scan = scan.add(2);
            r#match = r#match.add(1);
            Assert!(*scan == *r#match, c"match[2]?");

            /*
             * We check for insufficient lookahead only every 8th
             * comparision; the 256th check will be made at strstart + 258.
             */
            while next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
                next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
                scan < strend {}

            Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");

            len = MAX_MATCH as c_int - strend.offset_from(scan) as c_int;
            scan = strend.sub(MAX_MATCH as usize);

            if len > best_len {
                (*s).match_start = cur_match;
                best_len = len;
                if len >= nice_match {
                    break 'search;
                }
                scan_end1 = *scan.offset(best_len as isize - 1);
                scan_end = *scan.offset(best_len as isize);
            } else {
                /*
                 * The probability of finding a match later if we here
                 * is pretty low, so for performance it's best to
                 * outright stop here for the lower compression levels
                 */
                if (*s).level < 6 {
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

    if best_len as c_uint <= (*s).lookahead {
        return best_len as c_uint;
    }
    (*s).lookahead
}

#[cfg(all(feature = "unaligned_ok", not(feature = "fastest")))]
use std2_longest_match as longest_match;

/*
 * UNALIGNED_OK longest_match
 *
 */
#[cfg(all(feature = "unaligned_ok", not(feature = "fastest")))]
unsafe fn std2_longest_match(s: *mut deflate_state, mut cur_match: IPos) -> c_uint {
    let wmask: c_uint = (*s).w_mask;
    let prev: *const Posf = (*s).prev;

    let mut chain_length: c_uint;
    let limit: IPos;
    let (mut len, mut best_len, nice_match): (c_int, c_int, c_int);
    let mut scan: *mut c_uchar;
    let strend: *mut c_uchar;
    let (scan_start, mut scan_end): (ush, ush);

    macro_rules! ushort {
        ($p:expr) => {
            ($p as *const ush).read_unaligned()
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
    best_len = (*s).prev_length as c_int;
    chain_length = (*s).max_chain_length;
    if best_len as uInt >= (*s).good_match {
        chain_length >>= 2;
    }

    /*
     * Do not looks for matches beyond the end of the input. This is
     * necessary to make deflate deterministic
     */
    nice_match = if (*s).nice_match as uInt > (*s).lookahead {
        (*s).lookahead as c_int
    } else {
        (*s).nice_match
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
    scan_end = ushort!(scan.offset(best_len as isize - 1));

    Assert!((*s).strstart as ulg <= (*s).window_size - MIN_LOOKAHEAD as ulg,
            c"need lookahead");
    'search: loop {
        'next: {
            let mut r#match: *mut c_uchar;
            Assert!(cur_match < (*s).strstart, c"no future");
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
            if zlikely(ushort!(r#match.offset(best_len as isize - 1)) != scan_end) {
                break 'next;
            }
            if ushort!(r#match) != scan_start {
                break 'next;
            }

            /* It is not necessary to compare scan[2] and match[2] since
             * they are always equal when the other bytes match, given that
             * the hash keys are equal and that HASH_BITS >= 8. Compare 2
             * bytes at a time at strstart+3, +5, ... up to strstart+257.
             * We check for insufficient lookahead only every 4th
             * comparison; the 128th check will be made at strstart+257.
             * If MAX_MATCH-2 is not a multiple of 8, it is necessary to
             * put more guard bytes at the end of the window, or to check
             * more often for insufficient lookahead.
             */
            macro_rules! next2_equal {
                () => {{
                    scan = scan.add(2);
                    r#match = r#match.add(2);
                    ushort!(scan) == ushort!(r#match)
                }};
            }
            Assert!(*scan.add(2) == *r#match.add(2), c"scan[2]?");
            scan = scan.add(1);
            r#match = r#match.add(1);

            while next2_equal!() && next2_equal!() && next2_equal!() && next2_equal!() &&
                scan < strend {}

            /*
             * Here, scan <= window + strstart + 257
             */
            Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");
            if *scan == *r#match {
                scan = scan.add(1);
            }

            len = (MAX_MATCH - 1) as c_int - strend.offset_from(scan) as c_int;
            scan = strend.sub(MAX_MATCH as usize - 1);

            if len > best_len {
                (*s).match_start = cur_match;
                best_len = len;
                if len >= nice_match {
                    break 'search;
                }
                scan_end = ushort!(scan.offset(best_len as isize - 1));
            } else {
                /*
                 * The probability of finding a match later if we here
                 * is pretty low, so for performance it's best to
                 * outright stop here for the lower compression levels
                 */
                if (*s).level < 6 {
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

    if best_len as c_uint <= (*s).lookahead {
        return best_len as c_uint;
    }
    (*s).lookahead
}

#[cfg(feature = "fastest")]
use fastest_longest_match as longest_match;

/*
 * FASTEST-only longest_match
 *
 */
#[cfg(feature = "fastest")]
unsafe fn fastest_longest_match(s: *mut deflate_state, cur_match: IPos) -> c_uint {
    let (mut scan, mut r#match): (*mut c_uchar, *mut c_uchar);
    let strend: *mut c_uchar;
    let len: c_int;

    /*
     * The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple
     * of 16. It is easy to get rid of this optimization if necessary
     */
    Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

    Assert!((*s).strstart as ulg <= (*s).window_size - MIN_LOOKAHEAD as ulg,
            c"need lookahead");

    Assert!(cur_match < (*s).strstart, c"no future");

    r#match = (*s).window.add(cur_match as usize);
    scan = (*s).window.add((*s).strstart as usize);
    strend = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize);

    macro_rules! differs {
        () => {{
            let differs = *r#match != *scan;
            r#match = r#match.add(1);
            scan = scan.add(1);
            differs
        }};
    }
    if differs!() || differs!() {
        return MIN_MATCH - 1;
    }

    /*
     * The check at best_len-1 can be removed because it will be made
     * again later. (This heuristic is not always a win.) It is not
     * necessary to compare scan[2] and match[2] since they are always
     * equal when the other bytes match, given that the hash keys are equal
     * and that HASH_BITS >= 8.
     */
    macro_rules! next_equal {
        () => {{
            scan = scan.add(1);
            r#match = r#match.add(1);
            *scan == *r#match
        }};
    }
    Assert!(*scan == *r#match, c"match[2]?");

    while next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
        next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
        scan < strend {}

    Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");

    len = MAX_MATCH as c_int - strend.offset_from(scan) as c_int;
    if len < MIN_MATCH as c_int {
        return MIN_MATCH - 1;
    }

    (*s).match_start = cur_match;
    if len as uInt <= (*s).lookahead { len as c_uint } else { (*s).lookahead }
}
