/* deflate_huff.rs -- compress data using huffman encoding only strategy
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_p::*;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::c_int;

/* ===========================================================================
 * For Z_HUFFMAN_ONLY, do not look for matches.  Do not maintain a hash table.
 * (It will be regenerated if this run of deflate switches away from Huffman.)
 */
pub unsafe fn deflate_huff(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut bflush: c_int = 0;  /* set if current block must be flushed */

    loop {
        /* Make sure that we have a literal to write. */
        if (*s).lookahead == 0 {
            fill_window(s);
            if (*s).lookahead == 0 {
                if flush == Z_NO_FLUSH {
                    return need_more;
                }
                break;          /* flush the current block */
            }
        }

        /* Output a literal byte */
        bflush = zng_tr_tally_lit(s, *(*s).window.add((*s).strstart as usize));
        (*s).lookahead -= 1;
        (*s).strstart += 1;
        if bflush != 0 {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = 0;
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).sym_next != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}
