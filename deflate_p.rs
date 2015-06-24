/* deflate_p.rs -- Private inline functions and macros shared with more than
 *                one deflate method
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::*;
#[cfg(feature = "x86_sse4_2_crc_hash")]
use crate::x86::x86_cpu_has_sse42;
use crate::zutil::*;
#[cfg(feature = "x86_sse4_2_crc_hash")]
use core::ffi::c_uint;

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 * IN  assertion: all calls to to INSERT_STRING are made with consecutive
 *    input characters and the first MIN_MATCH bytes of str are valid
 *    (except for the last MIN_MATCH-1 bytes of the input file).
 */
#[cfg(feature = "x86_sse4_2_crc_hash")]
unsafe fn insert_string_sse(s: *mut deflate_state, str: Pos, count: uInt) -> Pos {
    let mut ret: Pos = 0;
    let mut ip: *const c_uint;
    let mut val: c_uint;
    let mut h: c_uint;

    for idx in 0..count {
        ip = (*s).window.add((str as uInt + idx) as usize) as *const c_uint;
        val = ip.read_unaligned();
        h = 0;

        if (*s).level >= 6 {
            val &= 0xFFFFFF;
        }

        core::arch::asm!("crc32 {0:e}, {1:e}", inout(reg) h, in(reg) val, options(nomem, nostack));

        ret = *(*s).head.add((h & (*s).hash_mask) as usize);
        *(*s).head.add((h & (*s).hash_mask) as usize) = (str as uInt + idx) as Pos;
        *(*s).prev.add(((str as uInt + idx) & (*s).w_mask) as usize) = ret;
    }
    ret
}

unsafe fn insert_string_c(s: *mut deflate_state, str: Pos, count: uInt) -> Pos {
    let mut ret: Pos = 0;

    for idx in 0..count {
        UPDATE_HASH!(s, (*s).ins_h, str as uInt + idx);
        ret = *(*s).head.add((*s).ins_h as usize);
        *(*s).prev.add(((str as uInt + idx) & (*s).w_mask) as usize) = ret;
        *(*s).head.add((*s).ins_h as usize) = (str as uInt + idx) as Pos;
    }
    ret
}

pub unsafe fn insert_string(s: *mut deflate_state, str: Pos) -> Pos {
    #[cfg(feature = "x86_sse4_2_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        return insert_string_sse(s, str, 1);
    }
    insert_string_c(s, str, 1)
}

#[cfg(not(feature = "not_tweak_compiler"))]
#[inline]
pub unsafe fn bulk_insert_str(s: *mut deflate_state, startpos: Pos, count: uInt) {
    #[cfg(feature = "x86_sse4_2_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        insert_string_sse(s, startpos, count);
        return;
    }
    insert_string_c(s, startpos, count);
}

/* ===========================================================================
 * Flush the current block, with given end-of-file flag.
 * IN assertion: strstart is set to the end of the current match.
 */
macro_rules! FLUSH_BLOCK_ONLY {
    ($s:expr, $last:expr) => {
        _tr_flush_block(
            $s,
            if (*$s).block_start >= 0 {
                (*$s).window.add((*$s).block_start as usize)
            } else {
                core::ptr::null_mut()
            },
            ((*$s).strstart as core::ffi::c_long - (*$s).block_start) as ulg,
            $last as core::ffi::c_int,
        );
        (*$s).block_start = (*$s).strstart as core::ffi::c_long;
        flush_pending((*$s).strm);
        Tracev!("[FLUSH]");
    };
}
pub(crate) use FLUSH_BLOCK_ONLY;

/* Same but force premature exit if necessary. */
macro_rules! FLUSH_BLOCK {
    ($s:expr, $last:expr) => {
        FLUSH_BLOCK_ONLY!($s, $last);
        if (*(*$s).strm).avail_out == 0 {
            return if $last { finish_started } else { need_more };
        }
    };
}
pub(crate) use FLUSH_BLOCK;
