/* insert_string_sse -- insert_string variant using SSE4.2's CRC instructions
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
use crate::zutil::*;
#[cfg(all(feature = "x86_sse4_2_crc_intrin", target_arch = "x86"))]
use core::arch::x86::_mm_crc32_u32;
#[cfg(all(feature = "x86_sse4_2_crc_intrin", target_arch = "x86_64"))]
use core::arch::x86_64::_mm_crc32_u32;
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

        #[cfg(feature = "x86_sse4_2_crc_intrin")]
        {
            h = _mm_crc32_u32(h, val);
        }
        #[cfg(not(feature = "x86_sse4_2_crc_intrin"))]
        core::arch::asm!("crc32 {0:e}, {1:e}", inout(reg) h, in(reg) val, options(nomem, nostack));

        let head: Pos = *(*s).head.add((h & (*s).hash_mask) as usize);
        if head as uInt != str as uInt + idx {
            *(*s).prev.add(((str as uInt + idx) & (*s).w_mask) as usize) = head;
            *(*s).head.add((h & (*s).hash_mask) as usize) = (str as uInt + idx) as Pos;
            if idx == count - 1 {
                ret = head;
            }
        } else if idx == count - 1 {
            ret = (str as uInt + idx) as Pos;
        }
    }
    ret
}
