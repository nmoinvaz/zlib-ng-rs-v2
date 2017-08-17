/* insert_string_sse -- insert_string variant using SSE4.2's CRC instructions
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::zutil::*;
use core::ffi::c_uint;

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 * IN  assertion: all calls to to INSERT_STRING are made with consecutive
 *    input characters and the first MIN_MATCH bytes of str are valid
 *    (except for the last MIN_MATCH-1 bytes of the input file).
 */
pub unsafe fn insert_string_sse(s: *mut deflate_state, str: Pos, count: uInt) -> Pos {
    let mut ret: Pos = 0;
    let mut ip: *const c_uint;
    let mut val: c_uint;
    let mut h: c_uint;

    for idx in 0..count {
        ip = (*s).window.add((str as uInt + idx) as usize) as *const c_uint;
        val = ip.read_unaligned();
        h = 0;

        if (*s).level >= TRIGGER_LEVEL {
            val &= 0xFFFFFF;
        }

        core::arch::asm!("crc32 {0:e}, {1:e}", inout(reg) h, in(reg) val, options(nomem, nostack));

        if *(*s).head.add((h & (*s).hash_mask) as usize) as uInt != str as uInt + idx {
            *(*s).prev.add(((str as uInt + idx) & (*s).w_mask) as usize) = *(*s).head.add((h & (*s).hash_mask) as usize);
            *(*s).head.add((h & (*s).hash_mask) as usize) = (str as uInt + idx) as Pos;
            if idx == count - 1 {
                ret = *(*s).prev.add(((str as uInt + idx) & (*s).w_mask) as usize);
            }
        }
    }
    ret
}
