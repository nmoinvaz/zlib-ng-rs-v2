/* deflate_medium_tpl.rs -- The deflate_medium deflate strategy
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Authors:
 *  Arjan van de Ven    <arjan@linux.intel.com>
 *
 * Copyright (C) 2026 Hans Kristian Rosbach
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

macro_rules! deflate_medium_tpl {
    ($deflate_medium:ident, $insert_match:ident, $find_best_match:ident, $USE_FIZZLE:tt) => {
        /* insert_match assumes:
         * - s->lookahead > match.match_length + WANT_MIN_MATCH
         * - match_len >= WANT_MIN_MATCH
         */
        #[inline(always)]
        unsafe fn $insert_match(s: *mut deflate_state, window: *mut c_uchar, r#match: r#match, max_insert_count: u32) {
            let mut strstart: u32 = r#match.strstart + 1;      // string at strstart already in table
            let mut match_len: u32 = r#match.match_length - 1;
            let max_len: u32 = 2 * max_insert_count;           // Normally 32, 56, 96 and 112 for levels 3-6

            /* Don't re-hash positions hashed as literals (see fizzle_matches).
             * Also don't hash overlapping positions (see find_best_match). */
            if UNLIKELY(strstart < r#match.orgstart) {
                let end: u32 = strstart + match_len;

                strstart = r#match.orgstart;
                match_len = end - strstart;
                if match_len == 0 {
                    /* Hash only the tail position */
                    insert_knuth(s, window, end - 1);
                    return;
                }
            }

            /* Shorter matches insert every position, which needs no step and no division. */
            if LIKELY(match_len <= max_len) {
                insert_knuth_batch(s, window, strstart, match_len);
                return;
            }
            insert_knuth_stepped(s, window, strstart, match_len, max_insert_count);
        }

        #[inline(always)]
        unsafe fn $find_best_match(s: *mut deflate_state, hash_head: u32, max_dist: i32) -> r#match {
            let mut m: r#match = r#match::default();
            let dist: i32;

            /* Initialize the match to be a 1 byte literal */
            m.match_start = 0;
            m.match_length = 1;
            m.strstart = (*s).strstart;
            m.orgstart = m.strstart;

            dist = (*s).strstart as i32 - hash_head as i32;
            if dist <= max_dist && dist > 0 && hash_head != 0 {
                /* To simplify the code, we prevent matches with the string
                 * of window index 0 (in particular we have to avoid a match
                 * of the string with itself at the start of the input file).
                 */
                let match_len: u32 = FUNCTABLE_CALL!(longest_match)(s, hash_head);
                m.match_start = (*s).match_start;
                if UNLIKELY(match_len < WANT_MIN_MATCH) {
                    return m;
                }
                if UNLIKELY(m.match_start >= m.strstart) {
                    /* this can happen due to some restarts */
                    return m;
                }
                m.match_length = match_len;

                /* We want to skip hashing overlapping positions when dist < match_length,
                 * encode this into orgstart, fizzle_matches might re-introduce some
                 * overlapping positions, but the simplification is worth it.
                 *
                 * If dist < match_length, the first (match_length - dist) positions
                 * are byte-identical to data `dist` bytes earlier (already in table).
                 */
                let match_dist: u32 = m.strstart - m.match_start;
                if match_dist < match_len {
                    m.orgstart += match_len - match_dist;
                }
            }
            m
        }

        /* fizzle_matches investigates whether next_match (which starts after current_match) can grow backwards
         * to absorb current_match entirely, or reduce it to a single literal.
         * This occurs because next_match points to a different historical dictionary position, allowing it to discover
         * a better matching alignment that current_match bypassed due to the medium-strategy skipping positions.
         *
         * fizzle_matches assumes:
         * - current_match.match_length > 1
         * - current_match.match_length - 1 <= next->match_start
         * - current_match.match_length - 1 <= next->strstart
         * - next_match.match_length >= WANT_MIN_MATCH
         *
         * fizzle_matches returns:
         * - If successful, current and next are returned modified.
         *   - current_match.match_length is then either 0, 1
         */
        #[cfg($USE_FIZZLE)]
        unsafe fn fizzle_matches(window: *mut c_uchar, current: &mut r#match, next: &mut r#match, max_dist: i32) {
            let mut r#match: *mut c_uchar = window.add(next.match_start as usize + 1).sub(current.match_length as usize);
            let mut orig: *mut c_uchar = window.add(next.strstart as usize + 1).sub(current.match_length as usize);

            /* quick exit check.. if this fails then don't bother with anything else */
            if LIKELY(*r#match != *orig) {
                return;
            }

            let limit: i32 = if next.strstart as i32 > max_dist { next.strstart as i32 - max_dist } else { 0 };

            // Steps needed to successfully fizzle match
            let need: u32 = current.match_length - 1;

            // Protect next->strstart from moving past maximum distance
            let max_steps_to_limit: i32 = next.strstart as i32 - limit;

            // Protect next->match_length from exceeding STD_MAX_MATCH
            let max_growth_allowed: i32 = STD_MAX_MATCH as i32 - next.match_length as i32;

            // Protect next->match_start from going too far back
            let max_steps_to_history: i32 = next.match_start as i32 - 1;

            // steps is the max number of backward steps allowed for each limitation
            let steps1: i32 = MIN!(current.match_length as i32, max_steps_to_limit);
            let steps2: i32 = MIN!(max_growth_allowed, max_steps_to_history);
            let steps: i32 = MIN!(steps1, steps2);

            // If we can't possibly fizzle the current match out, return early
            if LIKELY(steps < need as i32) {
                return;
            }

            // The quick exit above already checked the first byte of the range.
            // Compare the whole range here; small ranges inline as a single masked
            // 8-byte XOR to avoid the memcmp call.
            if LIKELY(need <= size_of::<u64>() as u32) {
                let diff: u64 = zng_memread_8(r#match) ^ zng_memread_8(orig);
                if LIKELY(diff & zng_first_bytes_mask64(need) != 0) {
                    return;
                }
            } else if LIKELY(from_raw_parts(r#match, need as usize) != from_raw_parts(orig, need as usize)) {
                return;
            }

            // Check whether the final extra backward byte is also possible.
            // This decides whether the current match becomes length 1 or 0.
            let extra_byte_ok: bool = steps == current.match_length as i32;

            // Update variables, reduces current->match_length to 1.
            next.match_start = next.match_start - need;
            next.strstart = next.strstart - need;
            next.match_length = next.match_length + need;
            next.orgstart += 1;
            current.match_length = 1;

            // If every constraint allowed one more backward byte, test it.
            // If it matches, the current match is fully absorbed and becomes length 0.
            if extra_byte_ok {
                r#match = window.add(next.match_start as usize - 1);
                orig = window.add(next.strstart as usize - 1);

                if *r#match == *orig {
                    next.match_start -= 1;
                    next.strstart -= 1;
                    next.match_length += 1;
                    current.match_length = 0;
                }
            }
        }

        pub unsafe fn $deflate_medium(s: *mut deflate_state, flush: c_int) -> block_state {
            #[derive(Default)]
            #[repr(C, align(16))]
            struct matches {
                current_match: r#match,
                #[cfg($USE_FIZZLE)]
                next_match: r#match,
            }
            let mut matches = matches::default();
            let current_match: &mut r#match = &mut matches.current_match;
            #[cfg($USE_FIZZLE)]
            let next_match: &mut r#match = &mut matches.next_match;
            let window: *mut c_uchar = (*s).window;
            let max_insert_count: u32 = MAX!(2, (*s).max_insert_count()); // stepped insert requires min 2
            let max_dist: i32 = MAX_DIST!(s) as i32;

            loop {
                let mut bflush: c_int = 0;   /* set if current block must be flushed */
                #[allow(unused_mut)]
                let mut curr_match_len: u32;

                /* Make sure that we always have enough lookahead, except
                 * at the end of the input file. We need STD_MAX_MATCH bytes
                 * for the next match, plus WANT_MIN_MATCH bytes to insert the
                 * string following the next current_match.
                 */
                if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD) {
                    fill_window(s);
                    if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH) {
                        return need_more;
                    }
                    if UNLIKELY((*s).lookahead == 0) {
                        break; /* flush the current block */
                    }
                    #[cfg($USE_FIZZLE)]
                    {
                        next_match.match_length = 0;
                    }
                }

                /* Insert the string window[strstart .. strstart+2] in the
                 * dictionary, and set hash_head to the head of the hash chain:
                 */

                #[cfg($USE_FIZZLE)]
                {
                    /* If we already have a future match from a previous round, just use that */
                    if next_match.match_length > 0 {
                        *current_match = *next_match;
                        next_match.match_length = 0;
                    } else {
                        let mut hash_head: u32 = 0; /* head of the hash chain */
                        if LIKELY((*s).lookahead >= WANT_MIN_MATCH) {
                            hash_head = insert_knuth(s, window, (*s).strstart);
                        }

                        *current_match = $find_best_match(s, hash_head, max_dist);
                    }
                    curr_match_len = current_match.match_length;

                    if curr_match_len >= WANT_MIN_MATCH && (*s).lookahead > curr_match_len + WANT_MIN_MATCH {
                        $insert_match(s, window, *current_match, max_insert_count);
                    }

                    if UNLIKELY(curr_match_len == STD_MAX_MATCH) {
                        /* A max-length match cannot be extended by fizzle without truncating it,
                         * skip fizzle and instead check for continuation after emitting current match. */
                        next_match.match_length = 0;
                    } else if LIKELY(((*s).lookahead > MIN_LOOKAHEAD) &
                                     ((current_match.strstart + curr_match_len) < (*s).fill_end)) {
                        /* now, look ahead one */
                        /* Spelled without short-circuit so both loads issue before the compare, which keeps
                         * the two tests fused into one branch. */
                        (*s).strstart = current_match.strstart + curr_match_len;
                        let hash_head: u32 = insert_knuth(s, window, (*s).strstart);

                        *next_match = $find_best_match(s, hash_head, max_dist);

                        let tmp_cmatch_len_sub: u32 = curr_match_len - 1;
                        if tmp_cmatch_len_sub != 0 &&
                           next_match.match_length >= WANT_MIN_MATCH &&
                           tmp_cmatch_len_sub <= next_match.match_start {
                            fizzle_matches(window, current_match, next_match, max_dist);
                            curr_match_len = current_match.match_length;
                        }

                        (*s).strstart = current_match.strstart;
                        if curr_match_len == 0 {
                            /* If current match fizzled out, jump to next loop iteration */
                            continue;
                        }
                    } else {
                        next_match.match_length = 0;
                    }
                }
                #[cfg(not($USE_FIZZLE))]
                {
                    // WITHOUT_FIZZLE: We don't look for future matches, so code is much simplified
                    let mut hash_head: u32 = 0; /* head of the hash chain */
                    if LIKELY((*s).lookahead >= WANT_MIN_MATCH) {
                        hash_head = insert_knuth(s, window, (*s).strstart);
                    }

                    *current_match = $find_best_match(s, hash_head, max_dist);
                    curr_match_len = current_match.match_length;

                    if curr_match_len >= WANT_MIN_MATCH && (*s).lookahead > curr_match_len + WANT_MIN_MATCH {
                        $insert_match(s, window, *current_match, max_insert_count);
                    }
                }

                /* now emit the current match */
                (*s).lookahead -= curr_match_len;
                if LIKELY(curr_match_len == 1) {
                    /* matches shorter than WANT_MIN_MATCH are set to 1, we need to emit these as literals */
                    bflush = zng_tr_tally_lit(s, *window.add(current_match.strstart as usize));
                } else {
                    check_match(s, current_match.strstart, current_match.match_start, curr_match_len);
                    bflush = zng_tr_tally_dist(s, current_match.strstart - current_match.match_start, curr_match_len - STD_MIN_MATCH);
                }

                /* move the "cursor" forward */
                (*s).strstart += curr_match_len;

                /* A max-length match might continue: keep emitting continuations at the same
                 * distance without a full search as long as possible. */
                if UNLIKELY(curr_match_len == STD_MAX_MATCH && (*s).lookahead >= MIN_LOOKAHEAD) {
                    let cont_dist: u32 = current_match.strstart - current_match.match_start;
                    loop {
                        let mut cont_match: r#match = r#match::default();

                        // Check for continuing match
                        let cont_len: u32 = max_match_continues(window, (*s).strstart, cont_dist);
                        if UNLIKELY(cont_len < 8) {
                            break;
                        }

                        // Set up continuation match
                        cont_match.match_start = (*s).strstart - cont_dist;
                        cont_match.match_length = cont_len;
                        cont_match.strstart = (*s).strstart;

                        check_match(s, cont_match.strstart, cont_match.match_start, cont_len);

                        // Skip hashing positions that overlap the match (see find_best_match).
                        cont_match.orgstart = if cont_dist < cont_len { cont_match.strstart + cont_len - cont_dist } else { cont_match.strstart };

                        // Insert match
                        insert_knuth(s, window, (*s).strstart);
                        $insert_match(s, window, cont_match, max_insert_count);

                        // Emit match
                        (*s).lookahead -= cont_len;
                        bflush |= zng_tr_tally_dist(s, cont_dist, cont_len - STD_MIN_MATCH);
                        (*s).strstart += cont_len;

                        if UNLIKELY(bflush != 0) {
                            FLUSH_BLOCK!(s, window, false);
                            bflush = 0;
                        }
                        if UNLIKELY((*s).lookahead < MIN_LOOKAHEAD) {
                            break; /* not enough lookahead, return to the main loop */
                        }
                    }
                }

                if UNLIKELY(bflush != 0) {
                    FLUSH_BLOCK!(s, window, false);
                }
            }

            (*s).insert = if (*s).strstart < STD_MIN_MATCH - 1 { (*s).strstart } else { STD_MIN_MATCH - 1 };
            if flush == Z_FINISH {
                FLUSH_BLOCK!(s, window, true);
                return finish_done;
            }
            if UNLIKELY((*s).sym_next != 0) {
                FLUSH_BLOCK!(s, window, false);
            }

            block_done
        }
    };
}
pub(crate) use deflate_medium_tpl;
