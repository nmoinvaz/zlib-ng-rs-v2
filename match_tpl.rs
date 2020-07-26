#[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok"))]
pub type bestcmp_t = u64;
#[cfg(all(feature = "unaligned_ok", not(feature = "unaligned64_ok")))]
pub type bestcmp_t = u32;
#[cfg(not(feature = "unaligned_ok"))]
pub type bestcmp_t = u8;

macro_rules! match_tpl {
    ($(#[$attr:meta])* $LONGEST_MATCH:ident, $COMPARE256:ident, $COMPARE258:ident) => {
        /*
         * Set match_start to the longest match starting at the given string and
         * return its length. Matches shorter or equal to prev_length are discarded,
         * in which case the result is equal to prev_length and match_start is garbage.
         *
         * IN assertions: cur_match is the head of the hash chain for the current
         * string (strstart) and its distance is <= MAX_DIST, and prev_length >=1
         * OUT assertion: the match length is not greater than s->lookahead
         */
        $(#[$attr])*
        pub unsafe fn $LONGEST_MATCH(s: *mut deflate_state, mut cur_match: Pos) -> i32 {
            let strstart: c_uint = (*s).strstart;
            let wmask: c_uint = (*s).w_mask;
            let window: *mut c_uchar = (*s).window;
            let scan: *mut c_uchar = window.add(strstart as usize);
            let prev: *const Pos = (*s).prev;
            let limit: Pos;
            let (mut chain_length, nice_match, mut best_len, mut offset): (u32, u32, u32, u32);
            let mut scan_end: bestcmp_t;
            #[cfg(not(feature = "unaligned_ok"))]
            let mut scan_end0: bestcmp_t;
            #[cfg(feature = "unaligned_ok")]
            let scan_start: bestcmp_t;

            const EARLY_EXIT_TRIGGER_LEVEL: core::ffi::c_int = 5;

            macro_rules! RETURN_BEST_LEN {
                () => {
                    if best_len <= (*s).lookahead {
                        return best_len as i32;
                    }
                    return (*s).lookahead as i32;
                };
            }

            macro_rules! GOTO_NEXT_CHAIN {
                () => {
                    chain_length = chain_length.wrapping_sub(1);
                    if chain_length != 0 {
                        cur_match = *prev.add((cur_match as c_uint & wmask) as usize);
                        if cur_match > limit {
                            continue;
                        }
                    }
                    RETURN_BEST_LEN!();
                };
            }

            /*
             * The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple
             * of 16. It is easy to get rid of this optimization if necessary.
             */
            Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

            best_len = if (*s).prev_length != 0 { (*s).prev_length } else { 1 };

            /*
             * Calculate read offset which should only extend an extra byte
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

            scan_end = (scan.add(offset as usize) as *const bestcmp_t).read_unaligned();
            #[cfg(not(feature = "unaligned_ok"))]
            {
                scan_end0 = *scan.add(offset as usize + 1);
            }
            #[cfg(feature = "unaligned_ok")]
            {
                scan_start = (scan as *const bestcmp_t).read_unaligned();
            }

            /*
             * Do not waste too much time if we already have a good match
             */
            chain_length = (*s).max_chain_length;
            if best_len >= (*s).good_match {
                chain_length >>= 2;
            }

            /*
             * Do not look for matches beyond the end of the input. This is
             * necessary to make deflate deterministic
             */
            nice_match = if (*s).nice_match as u32 > (*s).lookahead { (*s).lookahead } else { (*s).nice_match as u32 };

            /*
             * Stop when cur_match becomes <= limit. To simplify the code,
             * we prevent matches with the string of window index 0
             */
            limit = if strstart > MAX_DIST!(s) { (strstart - MAX_DIST!(s)) as Pos } else { 0 };

            Assert!(strstart as core::ffi::c_ulong <= (*s).window_size - MIN_LOOKAHEAD as core::ffi::c_ulong, c"need lookahead");
            loop {
                let mut r#match: *mut c_uchar;
                let len: c_uint;
                if cur_match as c_uint >= strstart {
                    break;
                }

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
                #[cfg(feature = "unaligned_ok")]
                if (best_len as usize) < size_of::<u32>() {
                    loop {
                        r#match = window.add(cur_match as usize);
                        if UNLIKELY((r#match.add(offset as usize) as *const u16).read_unaligned() == scan_end as u16 &&
                                    (r#match as *const u16).read_unaligned() == scan_start as u16) {
                            break;
                        }
                        GOTO_NEXT_CHAIN!();
                    }
                } else if cfg!(feature = "unaligned64_ok") && best_len as usize >= size_of::<u64>() {
                    loop {
                        r#match = window.add(cur_match as usize);
                        if UNLIKELY((r#match.add(offset as usize) as *const u64).read_unaligned() == scan_end as u64 &&
                                    (r#match as *const u64).read_unaligned() == scan_start as u64) {
                            break;
                        }
                        GOTO_NEXT_CHAIN!();
                    }
                } else {
                    loop {
                        r#match = window.add(cur_match as usize);
                        if UNLIKELY((r#match.add(offset as usize) as *const u32).read_unaligned() == scan_end as u32 &&
                                    (r#match as *const u32).read_unaligned() == scan_start as u32) {
                            break;
                        }
                        GOTO_NEXT_CHAIN!();
                    }
                }
                #[cfg(not(feature = "unaligned_ok"))]
                loop {
                    r#match = window.add(cur_match as usize);
                    if UNLIKELY(*r#match.add(offset as usize) == scan_end && *r#match.add(offset as usize + 1) == scan_end0 &&
                                *r#match == *scan && *r#match.add(1) == *scan.add(1)) {
                        break;
                    }
                    GOTO_NEXT_CHAIN!();
                }
                len = ($COMPARE256(scan.add(2), r#match.add(2)) + 2) as c_uint;
                Assert!(scan.add(len as usize) <= window.add((*s).window_size as usize - 1), c"wild scan");

                if len > best_len {
                    (*s).match_start = cur_match as c_uint;
                    best_len = len;
                    if best_len >= nice_match {
                        break;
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
                    scan_end = (scan.add(offset as usize) as *const bestcmp_t).read_unaligned();
                    #[cfg(not(feature = "unaligned_ok"))]
                    {
                        scan_end0 = *scan.add(offset as usize + 1);
                    }
                } else {
                    /*
                     * The probability of finding a match later if we here
                     * is pretty low, so for performance it's best to
                     * outright stop here for the lower compression levels
                     */
                    if (*s).level < EARLY_EXIT_TRIGGER_LEVEL {
                        break;
                    }
                }
                GOTO_NEXT_CHAIN!();
            }

            RETURN_BEST_LEN!();
        }
    };
}
pub(crate) use match_tpl;
