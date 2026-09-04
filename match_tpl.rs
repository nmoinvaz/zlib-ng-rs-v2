/* match_tpl.rs -- find longest match template for compare256 variants
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Portions copyright (C) 2014-2021 Konstantin Nosov
 *  Fast-zlib optimized longest_match
 *  https://github.com/gildor2/fast_zlib
 */

use core::ffi::c_int;

pub const EARLY_EXIT_TRIGGER_LEVEL: c_int = 5;

macro_rules! match_tpl {
    ($(#[$attr:meta])* $LONGEST_MATCH:ident, $COMPARE256:ident, $LONGEST_MATCH_SLOW:literal, $LONGEST_MATCH_SLOW_ROLL:literal) => {
        /* Set match_start to the longest match starting at the given string and
         * return its length. Matches shorter or equal to prev_length are discarded,
         * in which case the result is equal to prev_length and match_start is garbage.
         *
         * IN assertions: cur_match is the head of the hash chain for the current
         * string (strstart) and its distance is <= MAX_DIST, and prev_length >=1
         * OUT assertion: the match length is not greater than s->lookahead
         */
        $(#[$attr])*
        pub unsafe fn $LONGEST_MATCH(s: *mut deflate_state, mut cur_match: u32) -> u32 {
            let wmask: c_uint = $crate::deflate::W_MASK!(s);
            let strstart: c_uint = (*s).strstart;
            let window: *const c_uchar = (*s).window;
            let prev: *const Pos = (*s).prev;
            let head: *const Pos = (*s).head;
            let scan: *const c_uchar;
            let mut mbase_start: *const c_uchar = window;
            let mut mbase_end: *const c_uchar;
            let (mut limit, limit_base): (u32, u32);
            let early_exit: bool;
            let mut chain_length: u32 = (*s).max_chain_length;
            let nice_match: u32 = (*s).nice_match as u32;
            let (mut best_len, mut offset): (u32, u32);
            let lookahead: u32 = (*s).lookahead;
            let mut match_offset: u32 = 0;
            let scan_start: u64;
            let mut scan_end: u64;

            macro_rules! GOTO_NEXT_CHAIN {
                () => {
                    chain_length = chain_length.wrapping_sub(1);
                    if chain_length != 0 {
                        cur_match = *prev.add((cur_match & wmask) as usize) as u32;
                        if cur_match > limit {
                            continue;
                        }
                    }
                    return best_len;
                };
            }

            /* The code is optimized for STD_MAX_MATCH-2 multiple of 16. */
            Assert!(STD_MAX_MATCH == 258, c"Code too clever");

            best_len = if (*s).prev_length != 0 { (*s).prev_length } else { STD_MIN_MATCH - 1 };
            if UNLIKELY(best_len >= lookahead) {
                return lookahead;
            }
            let offset_search: bool = if $LONGEST_MATCH_SLOW_ROLL {
                /* Rolling-hash variant always runs the post-match offset search; the
                 * compiler folds the constant away below.
                 */
                true
            } else {
                /* The post-match offset search only pays off when we entered with a
                 * prior best_len from lazy evaluation, so gate on it at function entry.
                 */
                $LONGEST_MATCH_SLOW && best_len >= STD_MIN_MATCH
            };

            /* Calculate read offset which should only extend an extra byte to find the
             * next best match length. When best_len is shorter than the read width, we
             * diff the mismatched bytes instead.
             */
            offset = if best_len as usize >= size_of::<u64>() { best_len - 7 } else { 0 };

            scan = window.add(strstart as usize);
            scan_start = zng_memread_8(scan);
            scan_end = zng_memread_8(scan.add(offset as usize));
            mbase_end = mbase_start.wrapping_add(offset as usize);

            /* Do not waste too much time if we already have a good match */
            if UNLIKELY(best_len >= (*s).good_match) {
                chain_length >>= 2;
            }

            /* Stop when cur_match becomes <= limit. To simplify the code,
             * we prevent matches with the string of window index 0
             */
            limit = if strstart > MAX_DIST!(s) { strstart - MAX_DIST!(s) } else { 0 };
            early_exit = !$LONGEST_MATCH_SLOW && (*s).level < EARLY_EXIT_TRIGGER_LEVEL;
            limit_base = limit;
            if $LONGEST_MATCH_SLOW && best_len >= STD_MIN_MATCH {
                /* We're continuing search (lazy evaluation). Find a most distant
                 * chain by hashing substrings within the match area. We cannot use
                 * s->prev[strstart+1,...] immediately because those strings are not
                 * yet inserted into the hash table.
                 */
                if $LONGEST_MATCH_SLOW_ROLL {
                    let mut hash: u32;
                    let mut pos: u32;

                    hash = $crate::insert_string_p::update_hash_roll(0, *scan.add(1) as u32);
                    hash = $crate::insert_string_p::update_hash_roll(hash, *scan.add(2) as u32);

                    for i in 3..=best_len {
                        hash = $crate::insert_string_p::update_hash_roll(hash, *scan.add(i as usize) as u32);
                        pos = *head.add(hash as usize) as u32;
                        if UNLIKELY(pos < cur_match) {
                            match_offset = i - 2;
                            cur_match = pos;
                        }
                    }
                } else { /* 4-byte Knuth hash, fresh lookup per offset */
                    let mut i: u32 = 1;
                    while i + (WANT_MIN_MATCH - 1) <= best_len {
                        let val: u32 = Z_U32_FROM_LE!($crate::zmemory::zng_memread_4(scan.add(i as usize)));
                        let hash: u32;
                        $crate::insert_string_p::UPDATE_HASH_KNUTH!(hash, val);
                        let pos: u32 = *head.add(hash as usize) as u32;
                        if pos < cur_match {
                            match_offset = i;
                            cur_match = pos;
                        }
                        i += 1;
                    }
                }

                /* Update offset-dependent variables */
                limit = limit_base + match_offset;
                if UNLIKELY(cur_match <= limit) {
                    return best_len;
                }
                mbase_start = mbase_start.wrapping_sub(match_offset as usize);
                mbase_end = mbase_end.wrapping_sub(match_offset as usize);
            }
            Assert!(strstart <= (*s).window_size - MIN_LOOKAHEAD, c"need lookahead");
            loop {
                if UNLIKELY(cur_match >= strstart) {
                    break;
                }

                /* Skip to next match if the match length cannot increase or if the match length is
                 * less than 2. Note that the checks below for insufficient lookahead only occur
                 * occasionally for performance reasons.
                 * Therefore uninitialized memory will be accessed and conditional jumps will be made
                 * that depend on those values. However the length of the match is limited to the
                 * lookahead, so the output of deflate is not affected by the uninitialized values.
                 */
                let len: u32;
                'short_match_accept: {
                    if (best_len as usize) < size_of::<u64>() {
                        let mut cand_start: u64 = zng_memread_8(mbase_start.wrapping_add(cur_match as usize));
                        if scan_start != cand_start {
                            /* Peel the first candidate out of the loop. A full 8-byte match falls straight
                             * through to compare256, and single-candidate chains (barely-compressible data)
                             * run with no loop overhead. */
                            let first_mask: u64 = $crate::fallback_builtins::zng_first_bytes_mask64(best_len + 1);
                            let mut diff: u64 = scan_start ^ cand_start;
                            /* A candidate beats best_len only when its first best_len+1 bytes match, i.e.
                             * those bytes of the XOR are zero. The masked test rejects without running ctz. */
                            if UNLIKELY((diff & first_mask) == 0) {
                                len = $crate::fallback_builtins::zng_first_diff_byte64(diff);
                                break 'short_match_accept;
                            }
                            chain_length = chain_length.wrapping_sub(1);
                            if chain_length == 0 {
                                return best_len;
                            }
                            cur_match = *prev.add((cur_match & wmask) as usize) as u32;
                            if cur_match <= limit {
                                return best_len;
                            }
                            cand_start = zng_memread_8(mbase_start.wrapping_add(cur_match as usize));
                            if scan_start != cand_start {
                                /* Walk the remaining candidates with the chain advance kept inline. */
                                loop {
                                    diff = scan_start ^ cand_start;
                                    if UNLIKELY((diff & first_mask) == 0) {
                                        len = $crate::fallback_builtins::zng_first_diff_byte64(diff);
                                        break 'short_match_accept;
                                    }
                                    chain_length = chain_length.wrapping_sub(1);
                                    if chain_length == 0 {
                                        return best_len;
                                    }
                                    cur_match = *prev.add((cur_match & wmask) as usize) as u32;
                                    if cur_match <= limit {
                                        return best_len;
                                    }
                                    cand_start = zng_memread_8(mbase_start.wrapping_add(cur_match as usize));
                                    if scan_start == cand_start {
                                        break;
                                    }
                                }
                            }
                        }
                        /* All 8 bytes match, fallthrough to compare256 for the tail. */
                    } else {
                        /* Pre-filter the candidate on the start and end sentinels before compare256 using
                         * simple 8-byte comparison since best_len >= 8. */
                        loop {
                            /* First check the end of the candidate at best_len+1 due to the higher
                             * likelihood of a mismatch. */
                            if zng_memcmp_8(mbase_end.wrapping_add(cur_match as usize), &raw const scan_end as *const u8) == 0 &&
                                zng_memcmp_8(mbase_start.wrapping_add(cur_match as usize), &raw const scan_start as *const u8) == 0 {
                                break;
                            }
                            GOTO_NEXT_CHAIN!();
                        }
                    }
                    len = $COMPARE256(scan.add(2), mbase_start.wrapping_add(cur_match as usize + 2)) + 2;
                    Assert!(scan.add(len as usize) <= window.add((*s).window_size as usize - 1), c"wild scan");
                }

                if len > best_len {
                    let match_start: u32 = cur_match - match_offset;
                    (*s).match_start = match_start;

                    /* Do not look for better matches if the current match reaches
                     * or exceeds the end of the input.
                     */
                    if UNLIKELY(len >= lookahead) {
                        return lookahead;
                    }
                    if UNLIKELY(len >= nice_match) {
                        return len;
                    }

                    best_len = len;

                    offset = if best_len as usize >= size_of::<u64>() { best_len - 7 } else { 0 };

                    scan_end = zng_memread_8(scan.add(offset as usize));

                    /* Look for a better string offset */
                    if $LONGEST_MATCH_SLOW && UNLIKELY(offset_search && len > STD_MIN_MATCH && match_start + len < strstart) {
                        let scan_endstr: *const c_uchar;
                        let mut hash: u32;
                        let (mut pos, mut next_pos): (u32, u32);

                        /* Go back to offset 0 */
                        cur_match -= match_offset;
                        match_offset = 0;
                        next_pos = cur_match;

                        /* Walk prev[] for positions inside the match. The bound keeps
                         * the hash window within the match, so we follow chains that
                         * share bytes with the current match, not data past its end.
                         */
                        /* 4-byte Knuth hash needs len - 4 bound */
                        for i in 0..=len - if $LONGEST_MATCH_SLOW_ROLL { STD_MIN_MATCH } else { WANT_MIN_MATCH } {
                            pos = *prev.add(((cur_match + i) & wmask) as usize) as u32;
                            if UNLIKELY(pos < next_pos) {
                                /* Hash chain is more distant, use it */
                                if UNLIKELY(pos <= limit_base + i) {
                                    return best_len;
                                }
                                next_pos = pos;
                                match_offset = i;
                            }
                        }
                        /* Switch cur_match to next_pos chain */
                        cur_match = next_pos;

                        /* Try hash head at a window covering the tail of the current
                         * match to find chains that extend farther back. The window
                         * width differs per variant: 3 bytes for rolling, 4 for Knuth.
                         */
                        if $LONGEST_MATCH_SLOW_ROLL {
                            scan_endstr = scan.add(len as usize).sub(STD_MIN_MATCH as usize - 1);

                            hash = $crate::insert_string_p::update_hash_roll(0, *scan_endstr as u32);
                            hash = $crate::insert_string_p::update_hash_roll(hash, *scan_endstr.add(1) as u32);
                            hash = $crate::insert_string_p::update_hash_roll(hash, *scan_endstr.add(2) as u32);

                            pos = *head.add(hash as usize) as u32;
                            if UNLIKELY(pos < cur_match) {
                                match_offset = len - (STD_MIN_MATCH - 1);
                                if pos <= limit_base + match_offset {
                                    return best_len;
                                }
                                cur_match = pos;
                            }
                        } else {
                            scan_endstr = scan.add(len as usize).sub(WANT_MIN_MATCH as usize);
                            let val: u32 = Z_U32_FROM_LE!($crate::zmemory::zng_memread_4(scan_endstr));
                            $crate::insert_string_p::UPDATE_HASH_KNUTH!(hash, val);

                            pos = *head.add(hash as usize) as u32;
                            if pos < cur_match {
                                match_offset = len - WANT_MIN_MATCH;
                                if pos <= limit_base + match_offset {
                                    return best_len;
                                }
                                cur_match = pos;
                            }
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
