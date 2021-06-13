/* chunkset.rs -- inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::chunkset_tpl::chunkset_tpl;
use crate::zbuild::MIN;
use core::ffi::{c_uchar, c_uint};
use core::ptr::copy_nonoverlapping;

// We need sizeof(chunk_t) to be 8, no matter what.
#[cfg(feature = "unaligned64_ok")]
type chunk_t = u64;
#[cfg(all(not(feature = "unaligned64_ok"), feature = "unaligned_ok"))]
#[derive(Clone, Copy)]
#[repr(C)]
struct chunk_t {
    u32: [u32; 2],
}
#[cfg(not(any(feature = "unaligned64_ok", feature = "unaligned_ok")))]
#[derive(Clone, Copy)]
#[repr(C)]
struct chunk_t {
    u8: [u8; 8],
}

const CHUNK_SIZE: usize = 8;

#[inline(always)]
unsafe fn chunkmemset_1(from: *mut u8, chunk: &mut chunk_t) {
    #[cfg(feature = "unaligned64_ok")]
    {
        *chunk = 0x0101010101010101 * *from as u64;
    }
    #[cfg(all(not(feature = "unaligned64_ok"), feature = "unaligned_ok"))]
    {
        chunk.u32[0] = 0x01010101 * *from as u32;
        chunk.u32[1] = chunk.u32[0];
    }
    #[cfg(not(any(feature = "unaligned64_ok", feature = "unaligned_ok")))]
    {
        chunk.u8 = [*from; size_of::<chunk_t>()];
    }
}

#[inline(always)]
unsafe fn chunkmemset_4(from: *mut u8, chunk: &mut chunk_t) {
    #[cfg(feature = "unaligned64_ok")]
    {
        let half_chunk: u32;
        half_chunk = (from as *const u32).read_unaligned();
        *chunk = 0x0000000100000001 * half_chunk as u64;
    }
    #[cfg(all(not(feature = "unaligned64_ok"), feature = "unaligned_ok"))]
    {
        chunk.u32[0] = (from as *const u32).read_unaligned();
        chunk.u32[1] = chunk.u32[0];
    }
    #[cfg(not(any(feature = "unaligned64_ok", feature = "unaligned_ok")))]
    {
        let chunkptr: *mut u8 = chunk as *mut chunk_t as *mut u8;
        copy_nonoverlapping(from, chunkptr, 4);
        copy_nonoverlapping(from, chunkptr.add(4), 4);
    }
}

#[inline(always)]
unsafe fn chunkmemset_8(from: *mut u8, chunk: &mut chunk_t) {
    #[cfg(feature = "unaligned64_ok")]
    {
        *chunk = (from as *const u64).read_unaligned();
    }
    #[cfg(all(not(feature = "unaligned64_ok"), feature = "unaligned_ok"))]
    {
        let p: *const u32 = from as *const u32;
        chunk.u32[0] = p.read_unaligned();
        chunk.u32[1] = p.add(1).read_unaligned();
    }
    #[cfg(not(any(feature = "unaligned64_ok", feature = "unaligned_ok")))]
    {
        *chunk = *(from as *const chunk_t);
    }
}

#[inline(always)]
unsafe fn loadchunk(s: *const u8, chunk: &mut chunk_t) {
    chunkmemset_8(s as *mut u8, chunk);
}

#[inline(always)]
unsafe fn storechunk(out: *mut u8, chunk: &mut chunk_t) {
    #[cfg(feature = "unaligned64_ok")]
    {
        (out as *mut u64).write_unaligned(*chunk);
    }
    #[cfg(all(not(feature = "unaligned64_ok"), feature = "unaligned_ok"))]
    {
        (out as *mut u32).write_unaligned(chunk.u32[0]);
        (out as *mut u32).add(1).write_unaligned(chunk.u32[1]);
    }
    #[cfg(not(any(feature = "unaligned64_ok", feature = "unaligned_ok")))]
    {
        *(out as *mut chunk_t) = *chunk;
    }
}

chunkset_tpl!(chunksize_c, chunkcopy_c, chunkcopy_safe_c, chunkunroll_c, chunkmemset_c, chunkmemset_safe_c,
              [1 => chunkmemset_1, 4 => chunkmemset_4, 8 => chunkmemset_8]);
