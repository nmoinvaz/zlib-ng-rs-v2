#[cfg(feature = "unaligned_ok")]
pub type bestcmp_t = u16;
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
            let mut chain_length: c_uint;
            let limit: Pos;
            let (mut best_len, nice_match): (c_uint, c_uint);
            let (mut scan_end, scan_start): (bestcmp_t, bestcmp_t);

            /*
             * The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple
             * of 16. It is easy to get rid of this optimization if necessary.
             */
            Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

            /*
             * Do not waste too much time if we already have a good match
             */
            best_len = (*s).prev_length;
            if best_len == 0 {
                best_len = 1;
            }
            chain_length = (*s).max_chain_length;
            if best_len >= (*s).good_match {
                chain_length >>= 2;
            }

            /*
             * Do not look for matches beyond the end of the input. This is
             * necessary to make deflate deterministic
             */
            nice_match = if (*s).nice_match as c_uint > (*s).lookahead { (*s).lookahead } else { (*s).nice_match as c_uint };

            /*
             * Stop when cur_match becomes <= limit. To simplify the code,
             * we prevent matches with the string of window index 0
             */
            limit = if strstart > MAX_DIST!(s) { (strstart - MAX_DIST!(s)) as Pos } else { 0 };

            scan_start = (scan as *const bestcmp_t).read_unaligned();
            scan_end = (scan.add(best_len as usize).sub(1) as *const bestcmp_t).read_unaligned();

            Assert!(strstart as core::ffi::c_ulong <= (*s).window_size - MIN_LOOKAHEAD as core::ffi::c_ulong, c"need lookahead");
            'search: loop {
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
                loop {
                    r#match = window.add(cur_match as usize);
                    if LIKELY((r#match.add(best_len as usize).sub(1) as *const bestcmp_t).read_unaligned() != scan_end ||
                              (r#match as *const bestcmp_t).read_unaligned() != scan_start) {
                        cur_match = *prev.add((cur_match as c_uint & wmask) as usize);
                        if cur_match > limit {
                            chain_length = chain_length.wrapping_sub(1);
                            if chain_length != 0 {
                                continue;
                            }
                        }
                        break 'search;
                    }
                    break;
                }

                #[cfg(feature = "unaligned_ok")]
                {
                    len = ($COMPARE256(scan.add(2), r#match.add(2)) + 2) as c_uint;
                }
                #[cfg(not(feature = "unaligned_ok"))]
                {
                    len = $COMPARE258(scan, r#match) as c_uint;
                }

                Assert!(scan.add(len as usize) <= window.add((*s).window_size as usize - 1), c"wild scan");

                if len > best_len {
                    (*s).match_start = cur_match as c_uint;
                    best_len = len;
                    if len >= nice_match {
                        break;
                    }
                    scan_end = (scan.add(best_len as usize).sub(1) as *const bestcmp_t).read_unaligned();
                } else {
                    /*
                     * The probability of finding a match later if we here
                     * is pretty low, so for performance it's best to
                     * outright stop here for the lower compression levels
                     */
                    if (*s).level < TRIGGER_LEVEL {
                        break;
                    }
                }
                cur_match = *prev.add((cur_match as c_uint & wmask) as usize);
                if cur_match <= limit {
                    break;
                }
                chain_length = chain_length.wrapping_sub(1);
                if chain_length == 0 {
                    break;
                }
            }

            if best_len <= (*s).lookahead {
                return best_len as i32;
            }
            (*s).lookahead as i32
        }
    };
}
pub(crate) use match_tpl;
