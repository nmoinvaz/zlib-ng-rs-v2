/* chunkset_power8.rs -- VSX inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint, c_void};
use core::mem::transmute;
use core::ptr::copy_nonoverlapping;

/* The intrinsics of core::arch::powerpc64 are not stable yet, so this leaves the vectors to the compiler. */
type chunk_t = [u8; 16];

const CHUNK_SIZE: usize = 16;

#[inline(always)]
unsafe fn chunkmemset_2(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: u16 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = transmute([tmp; 8]);
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: u32 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = transmute([tmp; 4]);
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    let mut tmp: u64 = 0;
    copy_nonoverlapping(from, &raw mut tmp as *mut u8, size_of_val(&tmp));
    *chunk = transmute([tmp; 2]);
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
chunkset_tpl!(chunksize_power8, chunkcopy_power8, chunkmemset_power8, chunkmemset_safe_power8,
              [2 => chunkmemset_2, 4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, inflate_fast_power8, chunkcopy_power8, chunkunroll_power8, chunkmemset_power8, chunkmemset_safe_power8);
