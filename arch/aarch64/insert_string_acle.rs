/* insert_string_acle.rs -- insert_string variant using ACLE's CRC instructions
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::zutil::*;
use core::arch::aarch64::__crc32w;
use core::ffi::c_uint;

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 * IN  assertion: all calls to to INSERT_STRING are made with consecutive
 *    input characters and the first MIN_MATCH bytes of str are valid
 *    (except for the last MIN_MATCH-1 bytes of the input file).
 */
pub unsafe fn insert_string_acle(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos {
    let mut p: Pos;
    let lp: Pos;
    let mut ret: Pos;

    if unlikely(count == 0) {
        return *(*s).prev.add((str as c_uint & (*s).w_mask) as usize);
    }

    ret = 0;
    lp = (str as c_uint + count - 1) as Pos; /* last position */

    p = str;
    while p <= lp {
        let ip: *const c_uint = (*s).window.add(p as usize) as *const c_uint;
        let mut val: c_uint = ip.read_unaligned();

        if (*s).level >= TRIGGER_LEVEL {
            val &= 0xFFFFFF;
        }

        let h: c_uint = __crc32w(0, val);
        let hm: usize = (h & (*s).hash_mask) as usize;

        let head: Pos = *(*s).head.add(hm);
        if head != p {
            *(*s).prev.add((p as c_uint & (*s).w_mask) as usize) = head;
            *(*s).head.add(hm) = p;
            if p == lp {
                ret = head;
            }
        } else if p == lp {
            ret = p;
        }
        p += 1;
    }
    ret
}
