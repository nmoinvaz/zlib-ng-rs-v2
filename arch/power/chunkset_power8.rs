/* chunkset_power8.rs -- VSX inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_buffers::*;
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};
use core::mem::transmute;
use core::ptr::copy_nonoverlapping;

/* The intrinsics of core::arch::powerpc64 are not stable yet, so this leaves the vectors to the compiler. */
type chunk_t = [u8; 16];

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_2(from); 8]);
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_4(from); 4]);
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = transmute([zng_memread_8(from); 2]);
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = *(s as *const chunk_t);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    *(out as *mut chunk_t) = *chunk;
}

chunkcopy_tpl!(chunkcopy_power8);
chunkunroll_tpl!(chunkunroll_power8);
get_chunk_mag_tpl!();
doublechunkcopy_tpl!(DOUBLECHUNKCOPY);
chunkset_tpl!(false, chunksize_power8, chunkcopy_power8, chunkmemset_power8, chunkmemset_safe_power8,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, false, true, inflate_fast_wide_power8, chunksize_power8, chunkcopy_power8, chunkunroll_power8, chunkmemset_power8);
inffast_tpl!($, false, false, false, pub inflate_fast_power8, chunksize_power8, chunkcopy_power8, chunkunroll_power8, chunkmemset_power8, inflate_fast_wide_power8);
inffast_tpl!($, false, true, false, pub inflate_fast_safe_power8, chunksize_power8, chunkcopy_power8, chunkunroll_power8, chunkmemset_power8);
