/* match_tpl.rs -- find longest match template for compare256 variants
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Portions copyright (C) 2014-2021 Konstantin Nosov
 *  Fast-zlib optimized longest_match
 *  https://github.com/gildor2/fast_zlib
 */

use core::ffi::c_int;

pub const EARLY_EXIT_TRIGGER_LEVEL: c_int = 5;

macro_rules! match_tpl {
    ($(#[$attr:meta])* $LONGEST_MATCH:ident, $COMPARE256:ident, $LONGEST_MATCH_SLOW:literal) => {
        /* Set match_start to the longest match starting at the given string and
         * return its length. Matches shorter or equal to prev_length are discarded,
         * in which case the result is equal to prev_length and match_start is garbage.
         *
         * IN assertions: cur_match is the head of the hash chain for the current
         * string (strstart) and its distance is <= MAX_DIST, and prev_length >=1
         * OUT assertion: the match length is not greater than s->lookahead
         */
        $(#[$attr])*
        pub unsafe fn $LONGEST_MATCH(s: *mut deflate_state, mut cur_match: Pos) -> u32 {
            let strstart: c_uint = (*s).strstart;
            let wmask: c_uint = (*s).w_mask;
            let window: *mut c_uchar = (*s).window;
            let scan: *mut c_uchar = window.add(strstart as usize);
            let mut mbase_start: *mut c_uchar = window;
            let mut mbase_end: *mut c_uchar;
            let prev: *const Pos = (*s).prev;
            let (mut limit, limit_base): (Pos, Pos);
            let early_exit: bool;
            let (mut chain_length, nice_match, mut best_len, mut offset): (u32, u32, u32, u32);
            let lookahead: u32 = (*s).lookahead;
            let mut match_offset: Pos = 0;
            #[cfg(feature = "unaligned_ok")]
            let mut scan_start: [u8; 8] = [0; 8];
            let mut scan_end: [u8; 8] = [0; 8];

            macro_rules! GOTO_NEXT_CHAIN {
                () => {
                    chain_length = chain_length.wrapping_sub(1);
                    if chain_length != 0 {
                        cur_match = *prev.add((cur_match as c_uint & wmask) as usize);
                        if cur_match > limit {
                            continue;
                        }
                    }
                    return best_len;
                };
            }

            macro_rules! BREAK_MATCHING {
                () => {
                    if best_len < (*s).lookahead {
                        return best_len;
                    }

                    return (*s).lookahead;
                };
            }

            /* The code is optimized for STD_MAX_MATCH-2 multiple of 16. */
            Assert!(STD_MAX_MATCH == 258, c"Code too clever");

            best_len = if (*s).prev_length != 0 { (*s).prev_length } else { STD_MIN_MATCH - 1 };

            /* Calculate read offset which should only extend an extra byte
             * to find the next best match length.
             */
            offset = best_len - 1;
            #[cfg(feature = "unaligned_ok")]
            if best_len as usize >= size_of::<u32>() {
                offset -= 2;
                #[cfg(feature = "unaligned64_ok")]
                if best_len as usize >= size_of::<u64>() {
                    offset -= 4;
                }
            }

            #[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok"))]
            {
                copy_nonoverlapping(scan, scan_start.as_mut_ptr(), size_of::<u64>());
                copy_nonoverlapping(scan.add(offset as usize), scan_end.as_mut_ptr(), size_of::<u64>());
            }
            #[cfg(all(feature = "unaligned_ok", not(feature = "unaligned64_ok")))]
            {
                copy_nonoverlapping(scan, scan_start.as_mut_ptr(), size_of::<u32>());
                copy_nonoverlapping(scan.add(offset as usize), scan_end.as_mut_ptr(), size_of::<u32>());
            }
            #[cfg(not(feature = "unaligned_ok"))]
            {
                scan_end[0] = *scan.add(offset as usize);
                scan_end[1] = *scan.add(offset as usize + 1);
            }
            mbase_end = mbase_start.wrapping_add(offset as usize);

            /* Do not waste too much time if we already have a good match */
            chain_length = (*s).max_chain_length;
            if best_len >= (*s).good_match {
                chain_length >>= 2;
            }
            nice_match = (*s).nice_match as u32;

            /* Stop when cur_match becomes <= limit. To simplify the code,
             * we prevent matches with the string of window index 0
             */
            limit = if strstart > MAX_DIST!(s) { (strstart - MAX_DIST!(s)) as Pos } else { 0 };
            limit_base = limit;
            if $LONGEST_MATCH_SLOW && best_len >= STD_MIN_MATCH {
                /* We're continuing search (lazy evaluation). */
                let mut hash: u32;
                let mut pos: Pos;

                /* Find a most distant chain starting from scan with index=1 (index=0 corresponds
                 * to cur_match). We cannot use s->prev[strstart+1,...] immediately, because
                 * these strings are not yet inserted into the hash table.
                 */
                hash = ((*s).update_hash)(s, 0, *scan.add(1) as u32);
                hash = ((*s).update_hash)(s, hash, *scan.add(2) as u32);

                for i in 3..=best_len {
                    hash = ((*s).update_hash)(s, hash, *scan.add(i as usize) as u32);

                    /* If we're starting with best_len >= 3, we can use offset search. */
                    pos = *(*s).head.add(hash as usize);
                    if pos < cur_match {
                        match_offset = (i - 2) as Pos;
                        cur_match = pos;
                    }
                }

                /* Update offset-dependent variables */
                limit = limit_base + match_offset;
                if cur_match <= limit {
                    BREAK_MATCHING!();
                }
                mbase_start = mbase_start.wrapping_sub(match_offset as usize);
                mbase_end = mbase_end.wrapping_sub(match_offset as usize);
            }
            early_exit = !$LONGEST_MATCH_SLOW && (*s).level < EARLY_EXIT_TRIGGER_LEVEL;
            Assert!(strstart <= (*s).window_size - MIN_LOOKAHEAD, c"need lookahead");
            loop {
                if cur_match as c_uint >= strstart {
                    break;
                }

                /* Skip to next match if the match length cannot increase or if the match length is
                 * less than 2. Note that the checks below for insufficient lookahead only occur
                 * occasionally for performance reasons.
                 * Therefore uninitialized memory will be accessed and conditional jumps will be made
                 * that depend on those values. However the length of the match is limited to the
                 * lookahead, so the output of deflate is not affected by the uninitialized values.
                 */
                #[cfg(feature = "unaligned_ok")]
                if (best_len as usize) < size_of::<u32>() {
                    loop {
                        if (mbase_end.wrapping_add(cur_match as usize) as *const u16).read_unaligned() == (scan_end.as_ptr() as *const u16).read_unaligned() &&
                            (mbase_start.wrapping_add(cur_match as usize) as *const u16).read_unaligned() == (scan_start.as_ptr() as *const u16).read_unaligned() {
                            break;
                        }
                        GOTO_NEXT_CHAIN!();
                    }
                } else if cfg!(feature = "unaligned64_ok") && best_len as usize >= size_of::<u64>() {
                    loop {
                        if (mbase_end.wrapping_add(cur_match as usize) as *const u64).read_unaligned() == (scan_end.as_ptr() as *const u64).read_unaligned() &&
                            (mbase_start.wrapping_add(cur_match as usize) as *const u64).read_unaligned() == (scan_start.as_ptr() as *const u64).read_unaligned() {
                            break;
                        }
                        GOTO_NEXT_CHAIN!();
                    }
                } else {
                    loop {
                        if (mbase_end.wrapping_add(cur_match as usize) as *const u32).read_unaligned() == (scan_end.as_ptr() as *const u32).read_unaligned() &&
                            (mbase_start.wrapping_add(cur_match as usize) as *const u32).read_unaligned() == (scan_start.as_ptr() as *const u32).read_unaligned() {
                            break;
                        }
                        GOTO_NEXT_CHAIN!();
                    }
                }
                #[cfg(not(feature = "unaligned_ok"))]
                loop {
                    if *mbase_end.wrapping_add(cur_match as usize) == scan_end[0] && *mbase_end.wrapping_add(cur_match as usize + 1) == scan_end[1] &&
                        *mbase_start.wrapping_add(cur_match as usize) == *scan && *mbase_start.wrapping_add(cur_match as usize + 1) == *scan.add(1) {
                        break;
                    }
                    GOTO_NEXT_CHAIN!();
                }
                let len: u32 = $COMPARE256(scan.add(2), mbase_start.wrapping_add(cur_match as usize + 2)) + 2;
                Assert!(scan.add(len as usize) <= window.add((*s).window_size as usize - 1), c"wild scan");

                if len > best_len {
                    let match_start: u32 = (cur_match - match_offset) as u32;
                    (*s).match_start = match_start;

                    /* Do not look for matches beyond the end of the input. */
                    if len > lookahead {
                        return lookahead;
                    }
                    best_len = len;
                    if best_len >= nice_match {
                        return best_len;
                    }

                    offset = best_len - 1;
                    #[cfg(feature = "unaligned_ok")]
                    if best_len as usize >= size_of::<u32>() {
                        offset -= 2;
                        #[cfg(feature = "unaligned64_ok")]
                        if best_len as usize >= size_of::<u64>() {
                            offset -= 4;
                        }
                    }

                    #[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok"))]
                    {
                        copy_nonoverlapping(scan.add(offset as usize), scan_end.as_mut_ptr(), size_of::<u64>());
                    }
                    #[cfg(all(feature = "unaligned_ok", not(feature = "unaligned64_ok")))]
                    {
                        copy_nonoverlapping(scan.add(offset as usize), scan_end.as_mut_ptr(), size_of::<u32>());
                    }
                    #[cfg(not(feature = "unaligned_ok"))]
                    {
                        scan_end[0] = *scan.add(offset as usize);
                        scan_end[1] = *scan.add(offset as usize + 1);
                    }

                    /* Look for a better string offset */
                    if $LONGEST_MATCH_SLOW && UNLIKELY(len > STD_MIN_MATCH && match_start + len < strstart) {
                        let (mut pos, mut next_pos): (Pos, Pos);
                        let mut hash: u32;
                        let scan_endstr: *mut c_uchar;

                        /* Go back to offset 0 */
                        cur_match -= match_offset;
                        match_offset = 0;
                        next_pos = cur_match;
                        for i in 0..=len - STD_MIN_MATCH {
                            pos = *prev.add(((cur_match as c_uint + i) & wmask) as usize);
                            if pos < next_pos {
                                /* Hash chain is more distant, use it */
                                if pos as u32 <= limit_base as u32 + i {
                                    BREAK_MATCHING!();
                                }
                                next_pos = pos;
                                match_offset = i as Pos;
                            }
                        }
                        /* Switch cur_match to next_pos chain */
                        cur_match = next_pos;

                        /* Try hash head at len-(STD_MIN_MATCH-1) position to see if we could get
                         * a better cur_match at the end of string. Using (STD_MIN_MATCH-1) lets
                         * us include one more byte into hash - the byte which will be checked
                         * in main loop now, and which allows to grow match by 1.
                         */
                        scan_endstr = scan.add(len as usize).sub(STD_MIN_MATCH as usize + 1);

                        hash = ((*s).update_hash)(s, 0, *scan_endstr as u32);
                        hash = ((*s).update_hash)(s, hash, *scan_endstr.add(1) as u32);
                        hash = ((*s).update_hash)(s, hash, *scan_endstr.add(2) as u32);

                        pos = *(*s).head.add(hash as usize);
                        if pos < cur_match {
                            match_offset = (len - (STD_MIN_MATCH + 1)) as Pos;
                            if pos <= limit_base + match_offset {
                                BREAK_MATCHING!();
                            }
                            cur_match = pos;
                        }

                        /* Update offset-dependent variables */
                        limit = limit_base + match_offset;
                        mbase_start = window.wrapping_sub(match_offset as usize);
                        mbase_end = mbase_start.wrapping_add(offset as usize);
                        continue;
                    }
                    mbase_end = mbase_start.wrapping_add(offset as usize);
                } else if UNLIKELY(early_exit) {
                    /* The probability of finding a match later if we here is pretty low, so for
                     * performance it's best to outright stop here for the lower compression levels
                     */
                    break;
                }
                GOTO_NEXT_CHAIN!();
            }

            best_len
        }
    };
}
pub(crate) use match_tpl;
