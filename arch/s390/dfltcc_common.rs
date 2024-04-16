/* dfltcc_deflate.rs - IBM Z DEFLATE CONVERSION CALL general support. */

use crate::dfltcc_detail::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint, c_void};
use core::ptr::{copy_nonoverlapping, null_mut};

/*
   Parameter Block for Query Available Functions.
 */
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct dfltcc_qaf_param {
    pub fns: [u8; 16],
    pub reserved1: [u8; 8],
    pub fmts: [u8; 2],
    pub reserved2: [u8; 6],
}

/*
   Parameter Block for Generate Dynamic-Huffman Table, Compress and Expand.
 */
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct dfltcc_param_v0 {
    pub pbvn: u16,                     /* Parameter-Block-Version Number */
    pub mvn: u8,                       /* Model-Version Number */
    pub ribm: u8,                      /* Reserved for IBM use */
    pub word32: u32,                   /* cf */
    pub reserved64: [u8; 8],
    pub word128: u32,                  /* nt, cvt, htt, bcf, bcc, bhf, dhtgc, sbb, oesc */
    pub word160: u16,                  /* ifs */
    pub ifl: u16,                      /* Incomplete-Function Length */
    pub reserved192: [u8; 8],
    pub reserved256: [u8; 8],
    pub reserved320: [u8; 4],
    pub hl: u16,                       /* History Length */
    pub word368: u16,                  /* ho */
    pub cv: u32,                       /* Check Value */
    pub word416: u32,                  /* eobs, eobl */
    pub word448: u16,                  /* cdhtl */
    pub reserved464: [u8; 6],
    pub cdht: [u8; 288],               /* Compressed-Dynamic-Huffman Table */
    pub reserved: [u8; 24],
    pub ribm2: [u8; 8],                /* Reserved for IBM use */
    pub csb: [u8; 1152],               /* Continuation-State Buffer */
}

/* Bit fields of the words of dfltcc_param_v0. Bit 0 is the last one of a word. */
macro_rules! bit_field {
    ($t:ty, $word:ident, $first:expr, $width:expr, $get:ident, $set:ident) => {
        #[inline(always)]
        pub fn $get(&self) -> $t {
            (self.$word >> $first) & ((1 << $width) - 1)
        }
        #[inline(always)]
        pub fn $set(&mut self, value: $t) {
            let mask: $t = (1 << $width) - 1;
            self.$word = (self.$word & !(mask << $first)) | ((value & mask) << $first);
        }
    };
}

impl dfltcc_param_v0 {
    bit_field!(u32, word32, 0, 1, cf, set_cf);         /* Continuation Flag */
    bit_field!(u32, word128, 31, 1, nt, set_nt);       /* New Task */
    bit_field!(u32, word128, 29, 1, cvt, set_cvt);     /* Check Value Type */
    bit_field!(u32, word128, 27, 1, htt, set_htt);     /* Huffman-Table Type */
    bit_field!(u32, word128, 26, 1, bcf, set_bcf);     /* Block-Continuation Flag */
    bit_field!(u32, word128, 25, 1, bcc, set_bcc);     /* Block Closing Control */
    bit_field!(u32, word128, 24, 1, bhf, set_bhf);     /* Block Header Final */
    bit_field!(u32, word128, 21, 1, dhtgc, set_dhtgc); /* DHT Generation Control */
    bit_field!(u32, word128, 8, 3, sbb, set_sbb);      /* Sub-Byte Boundary */
    bit_field!(u32, word128, 0, 8, oesc, set_oesc);    /* Operation-Ending-Supplemental Code */
    bit_field!(u16, word160, 0, 4, ifs, set_ifs);      /* Incomplete-Function Status */
    bit_field!(u16, word368, 0, 15, ho, set_ho);       /* History Offset */
    bit_field!(u32, word416, 17, 15, eobs, set_eobs);  /* End-of-block Symbol */
    bit_field!(u32, word416, 12, 4, eobl, set_eobl);   /* End-of-block Length */
    bit_field!(u16, word448, 0, 12, cdhtl, set_cdhtl); /* Compressed-Dynamic-Huffman Table Length */
}

/*
   Extension of inflate_state and deflate_state.
 */
#[repr(C)]
#[derive(Clone, Copy)]
pub struct dfltcc_state {
    pub param: dfltcc_param_v0,        /* Parameter block. */
    pub af: dfltcc_qaf_param,          /* Available functions. */
    pub msg: [u8; 64],                 /* Buffer for strm->msg */
}

#[repr(C)]
pub struct arch_deflate_state {
    pub common: dfltcc_state,
    pub level_mask: u16,               /* Levels on which to use DFLTCC */
    pub block_size: u32,               /* New block each X bytes */
    pub block_threshold: usize,        /* New block after total_in > X */
    pub dht_threshold: u32,            /* New block only if avail_in >= X */
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct arch_inflate_state {
    pub common: dfltcc_state,
}

macro_rules! ZALLOC_WINDOW {
    ($strm:expr, $items:expr, $size:expr) => { dfltcc_alloc_window($strm, $items as c_uint, $size as c_uint) };
}
#[allow(unused_imports)]
pub(crate) use ZALLOC_WINDOW;

macro_rules! ZCOPY_WINDOW {
    ($dest:expr, $src:expr, $n:expr) => { dfltcc_copy_window($dest as *mut core::ffi::c_void, $src as *const core::ffi::c_void, $n as usize) };
}
#[allow(unused_imports)]
pub(crate) use ZCOPY_WINDOW;

macro_rules! ZFREE_WINDOW {
    ($strm:expr, $addr:expr) => { dfltcc_free_window($strm, $addr as *mut core::ffi::c_void) };
}
#[allow(unused_imports)]
pub(crate) use ZFREE_WINDOW;

macro_rules! TRY_FREE_WINDOW {
    ($strm:expr, $addr:expr) => { dfltcc_free_window($strm, $addr as *mut core::ffi::c_void) };
}
#[allow(unused_imports)]
pub(crate) use TRY_FREE_WINDOW;

/*
   History buffer size.
 */
pub const HB_BITS: u32 = 15;
pub const HB_SIZE: usize = 1 << HB_BITS;

/*
   Sizes of deflate block parts.
 */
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
