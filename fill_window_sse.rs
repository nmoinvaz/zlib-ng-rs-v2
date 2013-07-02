/*
 * Fill Window with SSE2-optimized hash shifting
 *
 * Copyright (C) 2013 Intel Corporation
 * Authors:
 *  Arjan van de Ven    <arjan@linux.intel.com>
 *  Jim Kukunas         <james.t.kukunas@linux.intel.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_long, c_uint};

#[target_feature(enable = "sse2")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fill_window_sse(s: *mut deflate_state) {
    let xmm_wsize: __m128i = _mm_set1_epi16((*s).w_size as i16);

    let mut n: c_uint;
    let mut p: *mut Posf;
    let mut more: c_uint; /* Amount of free space at the end of the window. */
    let wsize: uInt = (*s).w_size;

    Assert!((*s).lookahead < MIN_LOOKAHEAD, c"already enough lookahead");

    loop {
        more = ((*s).window_size - (*s).lookahead as ulg - (*s).strstart as ulg) as c_uint;

        /* Deal with !@#$% 64K limit: */
        if size_of::<c_int>() <= 2 {
            if more == 0 && (*s).strstart == 0 && (*s).lookahead == 0 {
                more = wsize;

            } else if more == c_uint::MAX {
                /* Very unlikely, but possible on 16 bit machine if
                 * strstart == 0 && lookahead == 1 (input done a byte at time)
                 */
                more -= 1;
            }
        }

        /* If the window is almost full and there is insufficient lookahead,
         * move the upper half to the lower one to make room in the upper half.
         */
        if (*s).strstart >= wsize + MAX_DIST!(s) {

            zmemcpy((*s).window, (*s).window.add(wsize as usize), wsize);
            (*s).match_start = (*s).match_start.wrapping_sub(wsize);
            (*s).strstart -= wsize; /* we now have strstart >= MAX_DIST */

            (*s).block_start -= wsize as c_long;

            /* Slide the hash table (could be avoided with 32 bit values
               at the expense of memory usage). We slide even when level == 0
               to keep the hash table consistent if we switch back to level > 0
               later. (Using level 0 permanently is not an optimal usage of
               zlib, so we don't care about this pathological case.)
             */
            n = (*s).hash_size;
            p = (*s).head.add(n as usize);
            p = p.wrapping_sub(8);
            loop {
                let (value, result): (__m128i, __m128i);

                value = _mm_loadu_si128(p as *const __m128i);
                result = _mm_subs_epu16(value, xmm_wsize);
                _mm_storeu_si128(p as *mut __m128i, result);

                p = p.wrapping_sub(8);
                n -= 8;
                if n == 0 {
                    break;
                }
            }

            n = wsize;
            #[cfg(not(feature = "fastest"))]
            {
                p = (*s).prev.add(n as usize);
                p = p.wrapping_sub(8);
                loop {
                    let (value, result): (__m128i, __m128i);

                    value = _mm_loadu_si128(p as *const __m128i);
                    result = _mm_subs_epu16(value, xmm_wsize);
                    _mm_storeu_si128(p as *mut __m128i, result);

                    p = p.wrapping_sub(8);
                    n -= 8;
                    if n == 0 {
                        break;
                    }
                }
            }

            more += wsize;
        }
        if (*(*s).strm).avail_in == 0 {
            break;
        }

        /* If there was no sliding:
         *    strstart <= WSIZE+MAX_DIST-1 && lookahead <= MIN_LOOKAHEAD - 1 &&
         *    more == window_size - lookahead - strstart
         * => more >= window_size - (MIN_LOOKAHEAD-1 + WSIZE + MAX_DIST-1)
         * => more >= window_size - 2*WSIZE + 2
         * In the BIG_MEM or MMAP case (not yet supported),
         *   window_size == input_size + MIN_LOOKAHEAD  &&
         *   strstart + s->lookahead <= input_size => more >= MIN_LOOKAHEAD.
         * Otherwise, window_size == 2*WSIZE so more >= 2.
         * If there was sliding, more >= WSIZE. So in all cases, more >= 2.
         */
        Assert!(more >= 2, c"more < 2");

        n = read_buf(
            (*s).strm,
            (*s).window.add((*s).strstart as usize + (*s).lookahead as usize),
            more,
        ) as c_uint;
        (*s).lookahead += n;

        /* Initialize the hash value now that we have some input: */
        if (*s).lookahead + (*s).insert >= MIN_MATCH {
            let mut str: uInt = (*s).strstart - (*s).insert;
            (*s).ins_h = *(*s).window.add(str as usize) as uInt;
            if str >= 1 {
                UPDATE_HASH!(s, (*s).ins_h, str + 1 - (MIN_MATCH - 1));
            }
            const _: () = assert!(MIN_MATCH == 3, "Call UPDATE_HASH() MIN_MATCH-3 more times");
            while (*s).insert != 0 {
                UPDATE_HASH!(s, (*s).ins_h, str);
                #[cfg(not(feature = "fastest"))]
                {
                    *(*s).prev.add((str & (*s).w_mask) as usize) = *(*s).head.add((*s).ins_h as usize);
                }
                *(*s).head.add((*s).ins_h as usize) = str as Pos;
                str += 1;
                (*s).insert -= 1;
                if (*s).lookahead + (*s).insert < MIN_MATCH {
                    break;
                }
            }
        }
        /* If the whole input has less than MIN_MATCH bytes, ins_h is garbage,
         * but this is not important since only literal bytes will be emitted.
         */

        if !((*s).lookahead < MIN_LOOKAHEAD && (*(*s).strm).avail_in != 0) {
            break;
        }
    }

    /* If the WIN_INIT bytes after the end of the current data have never been
     * written, then zero those bytes in order to avoid memory check reports of
     * the use of uninitialized (or uninitialised as Julian writes) bytes by
     * the longest match routines.  Update the high water mark for the next
     * time through here.  WIN_INIT is set to MAX_MATCH since the longest match
     * routines allow scanning to strstart + MAX_MATCH, ignoring lookahead.
     */
    if (*s).high_water < (*s).window_size {
        let curr: ulg = (*s).strstart as ulg + (*s).lookahead as ulg;
        let mut init: ulg;

        if (*s).high_water < curr {
            /* Previous high water mark below current data -- zero WIN_INIT
             * bytes or up to end of window, whichever is less.
             */
            init = (*s).window_size - curr;
            if init > WIN_INIT as ulg {
                init = WIN_INIT as ulg;
            }
            zmemzero((*s).window.add(curr as usize), init as c_uint);
            (*s).high_water = curr + init;
        } else if (*s).high_water < curr + WIN_INIT as ulg {
            /* High water mark at or above current data, but below current data
             * plus WIN_INIT -- zero out to current data plus WIN_INIT, or up
             * to end of window, whichever is less.
             */
            init = curr + WIN_INIT as ulg - (*s).high_water;
            if init > (*s).window_size - (*s).high_water {
                init = (*s).window_size - (*s).high_water;
            }
            zmemzero((*s).window.add((*s).high_water as usize), init as c_uint);
            (*s).high_water += init;
        }
    }

    Assert!((*s).strstart as ulg <= (*s).window_size - MIN_LOOKAHEAD as ulg,
            c"not enough room for search");
}
