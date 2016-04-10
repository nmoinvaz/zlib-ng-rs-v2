/* fill_window_arm.rs -- Optimized hash table shifting for ARM with support for NEON instructions
 * Copyright (C) 2017 Mika T. Lindqvist
 *
 * Authors:
 * Mika T. Lindqvist <postmaster@raasu.org>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::deflate::*;
use crate::deflate_p::*;
use crate::zutil::*;
#[cfg(target_feature = "neon")]
use core::arch::aarch64::*;
use core::ffi::{c_long, c_uint, c_ulong};
use core::ptr::{copy_nonoverlapping, write_bytes};

pub unsafe fn fill_window_arm(s: *mut deflate_state) {
    let mut n: c_uint;
    let mut more: c_ulong; /* Amount of free space at the end of the window. */
    let wsize: c_uint = (*s).w_size;

    Assert!((*s).lookahead < MIN_LOOKAHEAD, c"already enough lookahead");

    loop {
        more = (*s).window_size - (*s).lookahead as c_ulong - (*s).strstart as c_ulong;

        /* If the window is almost full and there is insufficient lookahead,
         * move the upper half to the lower one to make room in the upper half.
         */
        if (*s).strstart >= wsize + MAX_DIST!(s) {
            copy_nonoverlapping((*s).window.add(wsize as usize), (*s).window, wsize as usize);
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
            #[cfg(target_feature = "neon")]
            {
                let neon_wsize: uint16x8_t = vdupq_n_u16(wsize as u16);
                let mut p: *mut u16 = (*s).head;
                for _ in (0..n).step_by(8) {
                    let h: uint16x8_t = vld1q_u16(p);
                    vst1q_u16(p, vqsubq_u16(h, neon_wsize));
                    p = p.add(8);
                }

                p = (*s).prev;
                for _ in (0..wsize).step_by(8) {
                    let h: uint16x8_t = vld1q_u16(p);
                    vst1q_u16(p, vqsubq_u16(h, neon_wsize));
                    p = p.add(8);
                }
            }
            #[cfg(not(target_feature = "neon"))]
            {
                for i in 0..n as usize {
                    if *(*s).head.add(i) as c_uint >= wsize {
                        *(*s).head.add(i) -= wsize as Pos;
                    } else {
                        *(*s).head.add(i) = NIL as Pos;
                    }
                }

                for i in 0..wsize as usize {
                    if *(*s).prev.add(i) as c_uint >= wsize {
                        *(*s).prev.add(i) -= wsize as Pos;
                    } else {
                        *(*s).prev.add(i) = NIL as Pos;
                    }
                }
            }
            more += wsize as c_ulong;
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
            more as c_uint,
        );
        (*s).lookahead += n;

        /* Initialize the hash value now that we have some input: */
        if (*s).lookahead + (*s).insert >= MIN_MATCH {
            let mut str: c_uint = (*s).strstart - (*s).insert;
            let mut insert_cnt: c_uint = (*s).insert;
            let slen: c_uint;

            (*s).ins_h = *(*s).window.add(str as usize) as c_uint;

            if unlikely((*s).lookahead < MIN_MATCH) {
                insert_cnt = insert_cnt + (*s).lookahead - MIN_MATCH;
            }
            slen = insert_cnt;
            if str >= MIN_MATCH - 2 {
                str = str + 2 - MIN_MATCH;
                insert_cnt += MIN_MATCH - 2;
            }
            if insert_cnt > 0 {
                insert_string(s, str as Pos, insert_cnt);
                (*s).insert -= slen;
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
        let curr: c_ulong = (*s).strstart as c_ulong + (*s).lookahead as c_ulong;
        let mut init: c_ulong;

        if (*s).high_water < curr {
            /* Previous high water mark below current data -- zero WIN_INIT
             * bytes or up to end of window, whichever is less.
             */
            init = (*s).window_size - curr;
            if init > WIN_INIT as c_ulong {
                init = WIN_INIT as c_ulong;
            }
            write_bytes((*s).window.add(curr as usize), 0, init as usize);
            (*s).high_water = curr + init;
        } else if (*s).high_water < curr + WIN_INIT as c_ulong {
            /* High water mark at or above current data, but below current data
             * plus WIN_INIT -- zero out to current data plus WIN_INIT, or up
             * to end of window, whichever is less.
             */
            init = curr + WIN_INIT as c_ulong;
            if init > (*s).window_size {
                init = (*s).window_size;
            }
            init -= (*s).high_water;
            write_bytes((*s).window.add((*s).high_water as usize), 0, init as usize);
            (*s).high_water += init;
        }
    }

    Assert!((*s).strstart as c_ulong <= (*s).window_size - MIN_LOOKAHEAD as c_ulong,
            c"not enough room for search");
}
