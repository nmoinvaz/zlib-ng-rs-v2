/* chunkset.rs -- inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::chunkset_tpl;
use core::ffi::{c_uchar, c_uint};
use core::ptr::{copy_nonoverlapping, write_bytes};

type chunk_t = u64;

const CHUNK_SIZE: usize = 8;

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    write_bytes(chunk as *mut chunk_t as *mut u8, *from, size_of::<chunk_t>());
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    let dest: *mut u8 = chunk as *mut chunk_t as *mut u8;
    zmemcpy_4!(dest, from);
    #[cfg(feature = "unaligned_ok")]
    zmemcpy_4!((dest as *mut u32).add(4), from);
    #[cfg(not(feature = "unaligned_ok"))]
    zmemcpy_4!(dest.add(4), from);
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    zmemcpy_8!(chunk, from);
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    zmemcpy_8!(chunk, s);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    zmemcpy_8!(out, chunk as *const chunk_t);
}

chunkset_tpl!(chunksize_c, chunkcopy_c, chunkcopy_safe_c, chunkunroll_c, chunkmemset_c, chunkmemset_safe_c,
              [1 => chunkmemset_1, 4 => chunkmemset_4, 8 => chunkmemset_8]);
