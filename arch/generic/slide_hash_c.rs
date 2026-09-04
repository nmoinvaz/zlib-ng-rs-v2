/* slide_hash.rs -- slide hash table C implementation
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;

/* ===========================================================================
 * Slide the hash table when sliding the window down
 */
#[inline]
unsafe fn slide_hash_c_chain(table: *mut Pos, entries: u32, wsize: Pos) {
    let mut q: *mut Pos = table;
    for _ in 0..entries {
        let m: Pos = *q;
        *q = if m >= wsize { m - wsize } else { 0 };
        q = q.add(1);
    }
    /* If entries is not on any hash chain, prev[entries] is garbage but
     * its value will never be used.
     */
}

pub unsafe fn slide_hash_c(s: *mut deflate_state) {
    let slide: Pos = (*s).slide_len as Pos;

    slide_hash_c_chain((*s).head, HASH_SIZE, slide);
    slide_hash_c_chain((*s).prev, (*s).w_size, slide);
}

pub unsafe fn slide_hash_head_c(s: *mut deflate_state) {
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_c_chain((*s).head, HASH_SIZE, slide);
}
