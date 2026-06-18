/* slide_hash.rs -- slide hash table C implementation
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
#[cfg(feature = "not_tweak_compiler")]
use core::ffi::c_uint;

/* ===========================================================================
 * Slide the hash table when sliding the window down (could be avoided with 32
 * bit values at the expense of memory usage). We slide even when level == 0 to
 * keep the hash table consistent if we switch back to level > 0 later.
 */
#[inline]
unsafe fn slide_hash_c_chain(table: *mut Pos, entries: u32, wsize: u16) {
    #[cfg(feature = "not_tweak_compiler")]
    {
        let mut table: *mut Pos = table.add(entries as usize);
        let mut entries: u32 = entries;
        loop {
            table = table.sub(1);
            let m = *table as c_uint;
            *table = if m >= wsize as c_uint { (m - wsize as c_uint) as Pos } else { 0 };
            /* If entries is not on any hash chain, prev[entries] is garbage but
             * its value will never be used.
             */
            entries -= 1;
            if entries == 0 {
                break;
            }
        }
    }
    #[cfg(not(feature = "not_tweak_compiler"))]
    {
    /* As of I make this change, gcc (4.8.*) isn't able to vectorize
     * this hot loop using saturated-subtraction on x86-64 architecture.
     * To avoid this defect, we can change the loop such that
     *    o. the pointer advance forward, and
     *    o. demote the variable 'm' to be local to the loop, and
     *       choose type "Pos" (instead of 'unsigned int') for the
     *       variable to avoid unnecessary zero-extension.
     */
        let mut q: *mut Pos = table;
        for _ in 0..entries {
            let m: Pos = *q;
            let t: Pos = wsize as Pos;
            *q = if m >= t { m - t } else { 0 };
            q = q.add(1);
        }
    }
}

pub unsafe fn slide_hash_c(s: *mut deflate_state) {
    let wsize: u16 = (*s).w_size as u16;

    slide_hash_c_chain((*s).head, HASH_SIZE, wsize);
    slide_hash_c_chain((*s).prev, wsize as u32, wsize);
}

pub unsafe fn slide_hash_head_c(s: *mut deflate_state) {
    let wsize: u16 = (*s).w_size as u16;

    slide_hash_c_chain((*s).head, HASH_SIZE, wsize);
}
