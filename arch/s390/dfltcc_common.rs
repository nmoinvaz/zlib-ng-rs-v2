/* dfltcc_deflate.rs - IBM Z DEFLATE CONVERSION CALL general support. */

use crate::dfltcc_detail::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint, c_void};
use core::ptr::{copy_nonoverlapping, null_mut};

macro_rules! ZFREE_STATE {
    ($strm:expr, $addr:expr) => { ZFREE!($strm, $addr) };
}
pub(crate) use ZFREE_STATE;

macro_rules! ZALLOC_WINDOW {
    ($strm:expr, $items:expr, $size:expr) => { dfltcc_alloc_window($strm, $items as c_uint, $size as c_uint) };
}
pub(crate) use ZALLOC_WINDOW;

macro_rules! ZCOPY_WINDOW {
    ($dest:expr, $src:expr, $n:expr) => { dfltcc_copy_window($dest as *mut core::ffi::c_void, $src as *const core::ffi::c_void, $n as usize) };
}
pub(crate) use ZCOPY_WINDOW;

macro_rules! ZFREE_WINDOW {
    ($strm:expr, $addr:expr) => { dfltcc_free_window($strm, $addr as *mut core::ffi::c_void) };
}
pub(crate) use ZFREE_WINDOW;

macro_rules! TRY_FREE_WINDOW {
    ($strm:expr, $addr:expr) => { dfltcc_free_window($strm, $addr as *mut core::ffi::c_void) };
}
pub(crate) use TRY_FREE_WINDOW;

pub const DFLTCC_BLOCK_HEADER_BITS: u32 = 3;
pub const DFLTCC_HLITS_COUNT_BITS: u32 = 5;
pub const DFLTCC_HDISTS_COUNT_BITS: u32 = 5;
pub const DFLTCC_HCLENS_COUNT_BITS: u32 = 4;
pub const DFLTCC_MAX_HCLENS: u32 = 19;
pub const DFLTCC_HCLEN_BITS: u32 = 3;
pub const DFLTCC_MAX_HLITS: u32 = 286;
pub const DFLTCC_MAX_HDISTS: u32 = 30;
pub const DFLTCC_MAX_HLIT_HDIST_BITS: u32 = 7;
pub const DFLTCC_MAX_SYMBOL_BITS: u32 = 16;
pub const DFLTCC_MAX_EOBS_BITS: u32 = 15;
pub const DFLTCC_MAX_PADDING_BITS: u32 = 7;

macro_rules! DEFLATE_BOUND_COMPLEN {
    ($source_len:expr) => {
        $source_len.wrapping_mul(DFLTCC_MAX_SYMBOL_BITS as _).wrapping_add(
            (DFLTCC_BLOCK_HEADER_BITS +
             DFLTCC_HLITS_COUNT_BITS +
             DFLTCC_HDISTS_COUNT_BITS +
             DFLTCC_HCLENS_COUNT_BITS +
             DFLTCC_MAX_HCLENS * DFLTCC_HCLEN_BITS +
             (DFLTCC_MAX_HLITS + DFLTCC_MAX_HDISTS) * DFLTCC_MAX_HLIT_HDIST_BITS +
             DFLTCC_MAX_EOBS_BITS +
             DFLTCC_MAX_PADDING_BITS) as _) >> 3
    };
}
pub(crate) use DEFLATE_BOUND_COMPLEN;

/*
   Memory management.

   DFLTCC requires parameter blocks and window to be aligned. zlib-ng allows
   users to specify their own allocation functions, so using e.g.
   `posix_memalign' is not an option. Thus, we overallocate and take the
   aligned portion of the buffer.
*/

const PAGE_ALIGN: usize = 0x1000;

pub unsafe fn dfltcc_alloc_window(strm: *mut z_stream, items: c_uint, size: c_uint) -> *mut c_void {
    let p: *mut c_void;
    let w: *mut c_void;

    /* To simplify freeing, we store the pointer to the allocated buffer right
     * before the window. Note that DFLTCC always uses HB_SIZE bytes.
     */
    p = ZALLOC!(strm, size_of::<*mut c_void>() + MAX!((items * size) as usize, HB_SIZE) + PAGE_ALIGN, size_of::<c_uchar>());
    if p.is_null() {
        return null_mut();
    }
    w = ALIGN_UP!(p as usize + size_of::<*mut c_void>(), PAGE_ALIGN) as *mut c_void;
    *(w as *mut *mut c_void).sub(1) = p;
    w
}

pub unsafe fn dfltcc_copy_window(dest: *mut c_void, src: *const c_void, n: usize) {
    copy_nonoverlapping(src as *const u8, dest as *mut u8, MAX!(n, HB_SIZE));
}

pub unsafe fn dfltcc_free_window(strm: *mut z_stream, w: *mut c_void) {
    if !w.is_null() {
        ZFREE!(strm, *(w as *mut *mut c_void).sub(1));
    }
}
