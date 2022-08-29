/* chunkset.rs -- inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::*;
use crate::inffast_tpl::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_p::*;
use crate::inftrees::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint, c_void};
use core::ptr::copy_nonoverlapping;

type chunk_t = u64;

const CHUNK_SIZE: usize = 8;

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let dest: *mut u8 = chunk as *mut chunk_t as *mut u8;
    copy_nonoverlapping(from, dest, size_of::<u32>());
    copy_nonoverlapping(from, dest.add(4), size_of::<u32>());
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(from, chunk as *mut chunk_t as *mut u8, size_of::<u64>());
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(s, chunk as *mut chunk_t as *mut u8, size_of::<u64>());
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    copy_nonoverlapping(chunk as *const chunk_t as *const u8, out, size_of::<u64>());
}

chunkcopy_tpl!(chunkcopy_c);
chunkunroll_tpl!(chunkunroll_c);
get_chunk_mag_tpl!();
chunkset_tpl!(chunksize_c, chunkcopy_c, chunkmemset_c, chunkmemset_safe_c,
              [4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, inflate_fast_c, chunkcopy_c, chunkunroll_c, chunkmemset_c, chunkmemset_safe_c);
