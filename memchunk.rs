/* memchunk.rs -- inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::memchunk_tpl::memchunk_tpl;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

#[cfg(feature = "unaligned_ok")]
type memchunk_t = u64;
#[cfg(not(feature = "unaligned_ok"))]
type memchunk_t = [u8; 8];

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut memchunk_t) {
    #[cfg(feature = "unaligned_ok")]
    {
        *chunk = 0x0101010101010101 * *from as u64;
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        *chunk = [*from; size_of::<memchunk_t>()];
    }
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut memchunk_t) {
    #[cfg(feature = "unaligned_ok")]
    {
        let half_chunk: u32;
        half_chunk = (from as *const u32).read_unaligned();
        *chunk = 0x0000000100000001 * half_chunk as u64;
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        let chunkptr: *mut u8 = chunk as *mut memchunk_t as *mut u8;
        copy_nonoverlapping(from, chunkptr, 4);
        copy_nonoverlapping(from, chunkptr.add(4), 4);
    }
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut memchunk_t) {
    #[cfg(feature = "unaligned_ok")]
    {
        *chunk = (from as *const u64).read_unaligned();
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        *chunk = *(from as *const memchunk_t);
    }
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut memchunk_t) {
    chunkmemset_8(s as *mut u8, chunk);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut memchunk_t) {
    #[cfg(feature = "unaligned_ok")]
    {
        (out as *mut u64).write_unaligned(*chunk);
    }
    #[cfg(all(not(feature = "unaligned_ok"), target_env = "msvc"))]
    {
        /* Cast to memchunk_t pointer to avoid compiler error on MSVC ARM */
        let chunk: *mut memchunk_t = chunk;
        let target: *mut memchunk_t = chunk;
        copy_nonoverlapping(&raw const chunk as *const u8, target as *mut u8, size_of_val(&chunk));
    }
    #[cfg(all(not(feature = "unaligned_ok"), not(target_env = "msvc")))]
    {
        *(out as *mut memchunk_t) = *chunk;
    }
}

memchunk_tpl!(chunksize_c, chunkcopy_c, chunkcopy_safe_c, chunkunroll_c, chunkmemset_c, chunkmemset_safe_c,
              [1 => chunkmemset_1, 4 => chunkmemset_4, 8 => chunkmemset_8], []);
