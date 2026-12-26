/* chunkset.rs -- inline functions to copy small data chunks.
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
use core::ptr::copy_nonoverlapping;

type chunk_t = u64;

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let tmp: u32 = zng_memread_4(from);
    *chunk = tmp as chunk_t | ((tmp as chunk_t) << 32);
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    *chunk = zng_memread_8(from);
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    *chunk = zng_memread_8(s);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    zng_memwrite_8(out, *chunk);
}

chunkcopy_tpl!(chunkcopy_c);
chunkunroll_tpl!(chunkunroll_c);
get_chunk_mag_tpl!();
chunkset_tpl!(false, chunksize_c, chunkcopy_c, chunkmemset_c, chunkmemset_safe_c,
              [4 => chunkmemset_4, 8 => chunkmemset_8]);
inffast_tpl!($, false, false, false, pub inflate_fast_c, chunksize_c, chunkcopy_c, chunkunroll_c, chunkmemset_c);
inffast_tpl!($, false, true, false, pub inflate_fast_safe_c, chunksize_c, chunkcopy_c, chunkunroll_c, chunkmemset_c);
