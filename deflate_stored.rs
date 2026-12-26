/* deflate_stored.rs -- store data without compression using deflation algorithm
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};
use core::ptr::{copy, copy_nonoverlapping};

/* ===========================================================================
 * Copy without compression as much as possible from the input stream, return
 * the current block state.
 *
 * deflate_stored() is written to minimize the number of times an input byte is
 * copied. It is most efficient with large input and output buffers, which
 * maximizes the opportunities to have a single copy from next_in to next_out.
 */
pub unsafe fn deflate_stored(s: *mut deflate_state, flush: c_int) -> block_state {
    let window: *mut c_uchar = (*s).window;
    /* Smallest worthy block size when not flushing or finishing. By default
     * this is 32K. This can be as small as 507 bytes for memLevel == 1. For
     * large input and output buffers, the stored block size will be larger.
     */
    let w_size: c_uint = (*s).w_size;
    let mut min_block: c_uint = MIN!((*s).pending_buf_size - 5, w_size);

    /* Copy as many min_block or larger stored blocks directly to next_out as
     * possible. If flushing, copy the remaining available input to next_out as
     * stored blocks, if there is enough space.
     */
    let mut len: c_uint;
    let mut left: c_uint;
    let mut have: c_uint;
    let mut last: c_int = 0;
    let mut all: c_int;
    let mut used: c_uint = (*(*s).strm).avail_in;
    loop {
        /* Set len to the maximum size block that we can copy directly with the
         * available input data and output space. Set left to how much of that
         * would be copied from what's left in the window.
         */
        len = MAX_STORED; /* maximum deflate stored block length */
        have = ((*s).bi_valid as c_uint + 42) >> 3; /* number of header bytes */
        if (*(*s).strm).avail_out < have { /* need room for header */
            break;
        }
            /* maximum stored block length that will fit in avail_out: */
        have = (*(*s).strm).avail_out - have;
        left = ((*s).strstart as c_int - (*s).block_start) as c_uint; /* bytes left in window */
        if left < len && (*(*s).strm).avail_in < len - left {
            len = left + (*(*s).strm).avail_in; /* limit len to the input */
        }
        len = MIN!(len, have); /* limit len to the output */

        /* all is true if len is all of the available input */
        all = (len >= left && len - left == (*(*s).strm).avail_in) as c_int;

        /* If the stored block would be less than min_block in length, or if
         * unable to copy all of the available input when flushing, then try
         * copying to the window and the pending buffer instead. Also don't
         * write an empty block when flushing -- deflate() does that.
         */
        if len < min_block && ((len == 0 && flush != Z_FINISH) || flush == Z_NO_FLUSH || all == 0) {
            break;
        }

        /* Make a dummy stored block in pending to get the header bytes,
         * including any pending bits. This also updates the debugging counts.
         */
        last = (flush == Z_FINISH && all != 0) as c_int;
        zng_tr_stored_block(s, core::ptr::null_mut(), 0, last);

        /* Replace the lengths in the dummy stored block with len. */
        (*s).pending -= 4;
        put_short(s, len as u16);
        put_short(s, !len as u16);

        /* Write the stored block header bytes. */
        flush_pending((*s).strm);

        /* Update debugging counts for the data about to be copied. */
        cmpr_bits_add!(s, len << 3);
        sent_bits_add!(s, len << 3);

        /* Copy uncompressed bytes from the window to next_out. */
        if left != 0 {
            left = MIN!(left, len);
            copy_nonoverlapping(window.offset((*s).block_start as isize), (*(*s).strm).next_out, left as usize);
            (*(*s).strm).next_out = (*(*s).strm).next_out.add(left as usize);
            (*(*s).strm).avail_out -= left;
            (*(*s).strm).total_out = ((*(*s).strm).total_out as u64 + left as u64) as _;
            (*s).block_start += left as c_int;
            len -= left;
        }

        /* Copy uncompressed bytes directly from next_in to next_out, updating
         * the check value.
         */
        if len != 0 {
            read_buf((*s).strm, (*(*s).strm).next_out, len);
            (*(*s).strm).next_out = (*(*s).strm).next_out.add(len as usize);
            (*(*s).strm).avail_out -= len;
            (*(*s).strm).total_out = ((*(*s).strm).total_out as u64 + len as u64) as _;
        }
        if last != 0 {
            break;
        }
    }

    /* Update the sliding window with the last s->w_size bytes of the copied
     * data, or append all of the copied data to the existing window if less
     * than s->w_size bytes were copied. Also update the number of bytes to
     * insert in the hash tables, in the event that deflateParams() switches to
     * a non-zero compression level. Skip the update when the last block was
     * written, since the window is never read after the stream is finished.
     */
    used -= (*(*s).strm).avail_in; /* number of input bytes directly copied */
    if used != 0 && last == 0 {
        /* If any input was used, then no unused input remains in the window,
         * therefore s->block_start == s->strstart.
         */
        if used >= w_size { /* supplant the previous history */
            copy_nonoverlapping((*(*s).strm).next_in.sub(w_size as usize), window, w_size as usize);
            (*s).strstart = w_size;
            (*s).insert = (*s).strstart;
        } else {
            if (*s).window_size - (*s).strstart <= used {
                /* Slide the window down, keeping w_size bytes of history. */
                let slide_len: u32 = (*s).strstart - w_size;
                (*s).strstart = w_size;
                copy(window.add(slide_len as usize), window, (*s).strstart as usize);
                (*s).insert = MIN!((*s).insert, (*s).strstart);
            }
            copy_nonoverlapping((*(*s).strm).next_in.sub(used as usize), window.add((*s).strstart as usize), used as usize);
            (*s).strstart += used;
            (*s).insert += MIN!(used, w_size - (*s).insert);
        }
        (*s).block_start = (*s).strstart as c_int;
    }
    (*s).high_water = MAX!((*s).high_water, (*s).strstart);

    /* If the last block was written to next_out, then done. */
    if last != 0 {
        (*s).bi_used = 8;
        return finish_done;
    }

    /* If flushing and all input has been consumed, then done. */
    if flush != Z_NO_FLUSH && flush != Z_FINISH && (*(*s).strm).avail_in == 0 && (*s).strstart as c_int == (*s).block_start {
        return block_done;
    }

    /* Fill the window with any remaining input. */
    have = (*s).window_size - (*s).strstart;
    if (*(*s).strm).avail_in > have && (*s).block_start >= w_size as c_int {
        /* Slide the window down as far as the unflushed block data and w_size
         * bytes of history allow. */
        let slide_len: u32 = MIN!((*s).block_start as u32, (*s).strstart - w_size);
        (*s).block_start -= slide_len as c_int;
        (*s).strstart -= slide_len;
        copy(window.add(slide_len as usize), window, (*s).strstart as usize);
        have += slide_len; /* more space now */
        (*s).insert = MIN!((*s).insert, (*s).strstart);
    }

    have = MIN!(have, (*(*s).strm).avail_in);
    if have != 0 {
        read_buf((*s).strm, window.add((*s).strstart as usize), have);
        (*s).strstart += have;
        (*s).insert += MIN!(have, w_size - (*s).insert);
    }
    (*s).high_water = MAX!((*s).high_water, (*s).strstart);

    /* There was not enough avail_out to write a complete worthy or flushed
     * stored block to next_out. Write a stored block to pending instead, if we
     * have enough input for a worthy block, or if flushing and there is enough
     * room for the remaining input as a stored block in the pending buffer.
     */
    have = ((*s).bi_valid as c_uint + 42) >> 3; /* number of header bytes */
        /* maximum stored block length that will fit in pending: */
    have = MIN!((*s).pending_buf_size - have, MAX_STORED);
    min_block = MIN!(have, w_size);
    left = ((*s).strstart as c_int - (*s).block_start) as c_uint;
    if left >= min_block || ((left != 0 || flush == Z_FINISH) && flush != Z_NO_FLUSH && (*(*s).strm).avail_in == 0 && left <= have) {
        len = MIN!(left, have);
        last = (flush == Z_FINISH && (*(*s).strm).avail_in == 0 && len == left) as c_int;
        zng_tr_stored_block(s, window.offset((*s).block_start as isize), len, last);
        (*s).block_start += len as c_int;
        flush_pending((*s).strm);
    }

    /* We've done all we can with the available input and output. */
    if last != 0 {
        (*s).bi_used = 8;
        return finish_started;
    }
    need_more
}
