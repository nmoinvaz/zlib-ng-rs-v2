/* dfltcc_deflate.rs - IBM Z DEFLATE CONVERSION CALL general support. */

use crate::dfltcc_detail::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint, c_void};
use core::mem::zeroed;
use core::ptr::{copy, copy_nonoverlapping, null_mut};

macro_rules! ZALLOC_STATE {
    ($strm:expr, $items:expr, $size:expr) => { dfltcc_alloc_state($strm, $items as c_uint, $size as c_uint) };
}
pub(crate) use ZALLOC_STATE;

macro_rules! ZFREE_STATE {
    ($strm:expr, $addr:expr) => { ZFREE!($strm, $addr) };
}
pub(crate) use ZFREE_STATE;

macro_rules! ZCOPY_STATE {
    ($dst:expr, $src:expr, $size:expr) => {
        dfltcc_copy_state($dst as *mut core::ffi::c_void, $src as *const core::ffi::c_void, $size as c_uint)
    };
}
pub(crate) use ZCOPY_STATE;

macro_rules! ZALLOC_WINDOW {
    ($strm:expr, $items:expr, $size:expr) => { dfltcc_alloc_window($strm, $items as c_uint, $size as c_uint) };
}
pub(crate) use ZALLOC_WINDOW;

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
#[inline]
unsafe fn is_dfltcc_enabled() -> bool {
    let mut facilities = [0u64; (DFLTCC_FACILITY / 64) as usize + 1];

    /* STFLE is supported since z9-109 and only in z/Architecture mode. When
     * compiling with -m31, gcc defaults to ESA mode, however, since the kernel
     * is 64-bit, it's always z/Architecture mode at runtime.
     */
    asm!("stfle 0({facilities})",
         facilities = in(reg_addr) facilities.as_mut_ptr(),
         inout("r0") facilities.len() - 1 => _);
    is_bit_set(facilities.as_ptr() as *const u8, DFLTCC_FACILITY)
}

pub unsafe fn dfltcc_reset(strm: *mut z_stream, size: c_uint) {
    let dfltcc_state = ((*strm).state as *mut c_uchar).add(ALIGN_UP!(size, 8)) as *mut dfltcc_state;
    let param = &raw mut (*dfltcc_state).param as *mut dfltcc_qaf_param;

    /* Initialize available functions */
    if is_dfltcc_enabled() {
        dfltcc(DFLTCC_QAF, param as *mut c_void, null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        copy(param, &raw mut (*dfltcc_state).af, 1);
    } else {
        (*dfltcc_state).af = zeroed();
    }

    /* Initialize parameter block */
    (*dfltcc_state).param = zeroed();
    (*dfltcc_state).param.set_nt(1);

    /* Initialize tuning parameters */
    (*dfltcc_state).level_mask = DFLTCC_LEVEL_MASK;
    (*dfltcc_state).block_size = DFLTCC_BLOCK_SIZE;
    (*dfltcc_state).block_threshold = DFLTCC_FIRST_FHT_BLOCK_SIZE;
    (*dfltcc_state).dht_threshold = DFLTCC_DHT_MIN_SAMPLE_SIZE;
    (*dfltcc_state).param.ribm = DFLTCC_RIBM;
}

pub unsafe fn dfltcc_alloc_state(strm: *mut z_stream, items: c_uint, size: c_uint) -> *mut c_void {
    ZALLOC!(strm, ALIGN_UP!(items * size, 8) + size_of::<dfltcc_state>(), size_of::<c_uchar>())
}

pub unsafe fn dfltcc_copy_state(dst: *mut c_void, src: *const c_void, size: c_uint) {
    copy_nonoverlapping(src as *const u8, dst as *mut u8, ALIGN_UP!(size, 8) + size_of::<dfltcc_state>());
}

const PAGE_ALIGN: usize = 0x1000;

pub unsafe fn dfltcc_alloc_window(strm: *mut z_stream, items: c_uint, size: c_uint) -> *mut c_void {
    let p: *mut c_void;
    let w: *mut c_void;

    /* To simplify freeing, we store the pointer to the allocated buffer right
     * before the window.
     */
    p = ZALLOC!(strm, size_of::<*mut c_void>() + (items * size) as usize + PAGE_ALIGN, size_of::<c_uchar>());
    if p.is_null() {
        return null_mut();
    }
    w = ALIGN_UP!(p as usize + size_of::<*mut c_void>(), PAGE_ALIGN) as *mut c_void;
    *(w as *mut *mut c_void).sub(1) = p;
    w
}

pub unsafe fn dfltcc_free_window(strm: *mut z_stream, w: *mut c_void) {
    if !w.is_null() {
        ZFREE!(strm, *(w as *mut *mut c_void).sub(1));
    }
}
