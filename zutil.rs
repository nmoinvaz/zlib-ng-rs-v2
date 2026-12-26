/* zutil.rs -- internal interface and configuration of the compression library
 * Copyright (C) 1995-2026 Jean-loup Gailly, Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

use core::ffi::{CStr, c_char, c_int, c_uint, c_ulong, c_void};
use core::ptr::null_mut;

pub use crate::zbuild::*;
pub use crate::zlib::*;
use crate::zutil_p::*;

pub type uch = u8; /* Included for compatibility with external code only */
pub type ush = u16; /* Included for compatibility with external code only */
pub type ulg = c_ulong;

macro_rules! ERR_MSG {
    ($err:expr) => {
        $crate::zutil::z_errmsg[if ($err) < -6 || ($err) > 2 { 9 } else { 2 - ($err) } as usize].as_ptr()
    };
}

macro_rules! ERR_RETURN {
    ($strm:expr, $err:expr) => {{
        (*$strm).msg = ERR_MSG!($err);
        return $err;
    }};
}
/* To be used only when the state is known to be valid */

        /* common constants */
const _: () = assert!(MAX_WBITS >= 9 && MAX_WBITS <= 15, "MAX_WBITS must be in 9..15");
pub const DEF_WBITS: c_int = MAX_WBITS;
/* default windowBits for decompression. MAX_WBITS is for compression only */

pub const MAX_BITS: usize = 15;
/* all codes must not exceed MAX_BITS bits */
pub const MAX_DIST_EXTRA_BITS: usize = 13;
/* maximum number of extra distance bits */
pub const MAX_LEN_ROOT_BITS: u32 = 11;
/* maximum number of index bits for the first-level length code table
   (the largest value assigned to state->lenbits) */

pub const DEF_MEM_LEVEL: c_int = if MAX_MEM_LEVEL >= 8 { 8 } else { MAX_MEM_LEVEL };
/* default memLevel */

pub const STORED_BLOCK: c_int = 0;
pub const STATIC_TREES: c_int = 1;
pub const DYN_TREES: c_int = 2;
/* The three kinds of block type */

pub const STD_MIN_MATCH: c_uint = 3;
pub const STD_MAX_MATCH: c_uint = 258;
/* The minimum and maximum match lengths mandated by the deflate standard */

pub const WANT_MIN_MATCH: c_uint = 4;
/* The minimum wanted match length, affects deflate_quick, deflate_fast, deflate_medium and deflate_slow  */

pub const PRESET_DICT: c_uint = 0x20; /* preset dictionary flag in zlib header */

pub const ADLER32_INITIAL_VALUE: u32 = 1; /* initial adler-32 hash value */
pub const CRC32_INITIAL_VALUE: u32 = 0; /* initial crc-32 hash value */

pub const ZLIB_WRAPLEN: u32 = 6;  /* zlib format overhead */
pub const GZIP_WRAPLEN: u32 = 18; /* gzip format overhead */

pub const DEFLATE_HEADER_BITS: u32 = 3;
pub const DEFLATE_EOBS_BITS: u32 = 15;
pub const DEFLATE_PAD_BITS: u32 = 6;
pub const DEFLATE_BLOCK_OVERHEAD: u32 = (DEFLATE_HEADER_BITS + DEFLATE_EOBS_BITS + DEFLATE_PAD_BITS) >> 3;
/* deflate block overhead: 3 bits for block start + 15 bits for block end + padding to nearest byte */

pub const DEFLATE_QUICK_LIT_MAX_BITS: u32 = 9;
macro_rules! DEFLATE_QUICK_OVERHEAD {
    ($x:expr) => { $x.wrapping_mul((DEFLATE_QUICK_LIT_MAX_BITS - 8) as _).wrapping_add(7) >> 3 };
}
/* deflate_quick worst-case overhead: 9 bits per literal, round up to next byte (+7) */


        /* target dependencies */

#[cfg(windows)]
pub const OS_CODE: c_int = 10;

#[cfg(target_vendor = "apple")]
pub const OS_CODE: c_int = 19;

        /* common defaults */

#[cfg(not(any(windows, target_vendor = "apple")))]
pub const OS_CODE: c_int = 3; /* assume Unix */


         /* macros */

macro_rules! CHECK_VER_STSIZE {
    ($ver:expr, $stsize:expr) => {
        $ver.is_null() || *$ver != *$crate::PREFIX2!(VERSION).as_ptr() || $stsize != size_of::<$crate::zlib::z_stream>() as i32
    };
}

         /* memory allocation functions */

pub unsafe fn errno() -> *mut c_int {
    unsafe extern "C" {
        #[cfg_attr(any(target_vendor = "apple", target_os = "freebsd"), link_name = "__error")]
        #[cfg_attr(any(target_os = "openbsd", target_os = "netbsd", target_os = "android", target_os = "cygwin"), link_name = "__errno")]
        #[cfg_attr(any(target_os = "linux", target_os = "dragonfly", target_os = "emscripten"), link_name = "__errno_location")]
        #[cfg_attr(windows, link_name = "_errno")]
        fn errno_location() -> *mut c_int;
    }
    errno_location()
}

pub type zng_calloc_func = unsafe extern "C" fn(opaque: *mut c_void, items: c_uint, size: c_uint) -> *mut c_void;
pub type zng_cfree_func = unsafe extern "C" fn(opaque: *mut c_void, ptr: *mut c_void);

/* zutil.rs -- target dependent utility functions for the compression library
 * Copyright (C) 1995-2026 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub static z_errmsg: [&CStr; 10] = [ /* indexed by 2-zlib_error */
    c"need dictionary",      /* Z_NEED_DICT       2  */
    c"stream end",           /* Z_STREAM_END      1  */
    c"",                     /* Z_OK              0  */
    c"file error",           /* Z_ERRNO         (-1) */
    c"stream error",         /* Z_STREAM_ERROR  (-2) */
    c"data error",           /* Z_DATA_ERROR    (-3) */
    c"insufficient memory",  /* Z_MEM_ERROR     (-4) */
    c"buffer error",         /* Z_BUF_ERROR     (-5) */
    c"incompatible version", /* Z_VERSION_ERROR (-6) */
    c"",
];

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("z_vstring")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_vstring")))]
pub static vstring: [u8; 19] = *b" zlib-ng 2.4.0 RC1\0";

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("zlibVersion"))]
pub extern "C" fn zlibVersion() -> *const c_char {
    ZLIB_VERSION.as_ptr()
}

#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zlibng_version"))]
pub extern "C" fn zlibng_version() -> *const c_char {
    ZLIBNG_VERSION.as_ptr()
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("zlibCompileFlags")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_zlibCompileFlags")))]
pub extern "C" fn zlibCompileFlags() -> c_ulong {
    let mut flags: c_ulong;

    flags = 0;
    match size_of::<c_uint>() {
        2 => {}
        4 => flags += 1,
        8 => flags += 2,
        _ => flags += 3,
    }
    match size_of::<c_ulong>() {
        2 => {}
        4 => flags += 1 << 2,
        8 => flags += 2 << 2,
        _ => flags += 3 << 2,
    }
    match size_of::<*mut c_void>() {
        2 => {}
        4 => flags += 1 << 4,
        8 => flags += 2 << 4,
        _ => flags += 3 << 4,
    }
    match size_of::<z_off_t>() {
        2 => {}
        4 => flags += 1 << 6,
        8 => flags += 2 << 6,
        _ => flags += 3 << 6,
    }
    if cfg!(feature = "zlib_debug") {
        flags += 1 << 8;
    }
    /* Bit 13 reserved for DYNAMIC_CRC_TABLE */
    if cfg!(feature = "no_gzcompress") {
        flags += 1 << 16;
    }
    if cfg!(feature = "no_gzip") {
        flags += 1 << 17;
    }
    if cfg!(feature = "pkzip_bug_workaround") {
        flags += 1 << 20;
    }
    flags
}

#[cfg(feature = "zlib_debug")]
pub const verbose: c_int = 0;
#[cfg(feature = "zlib_debug")]
pub static mut z_verbose: c_int = verbose;
#[cfg(feature = "zlib_debug")]
pub fn trace_level() -> c_int {
    unsafe { z_verbose }
}

#[cfg(feature = "zlib_debug")]
pub fn z_error(m: &CStr) -> ! {
    eprintln!("{}", m.to_string_lossy());
    std::process::exit(1);
}

/* exported to allow conversion of error code to string for compress() and
 * uncompress()
 */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("zError")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_zError")))]
pub extern "C" fn zError(err: c_int) -> *const c_char {
    ERR_MSG!(err)
}

// Zlib-ng's default alloc/free implementation, used unless
// application supplies its own alloc/free functions.
pub unsafe extern "C" fn zcalloc(opaque: *mut c_void, items: c_uint, size: c_uint) -> *mut c_void {
    zng_alloc(items as usize * size as usize)
}

pub unsafe extern "C" fn zcfree(opaque: *mut c_void, ptr: *mut c_void) {
    zng_free(ptr);
}

/* Provide aligned allocations, only used by gz* code */
pub unsafe fn zng_alloc_aligned(size: c_uint, align: c_uint) -> *mut c_void {
    let mut return_ptr: usize;
    let original_ptr: usize;
    let align_diff: usize;
    let alloc_size: u32;
    let ptr: *mut c_void;

    /* Allocate enough memory for proper alignment and to store the original memory pointer */
    alloc_size = (size_of::<*mut c_void>() + size as usize + align as usize) as u32;
    ptr = zng_alloc(alloc_size as usize);
    if ptr.is_null() {
        return null_mut();
    }

    /* Calculate return pointer address with space enough to store original pointer */
    align_diff = ALIGN_DIFF!(ptr, align);
    return_ptr = ptr as usize + align_diff;
    if align_diff < size_of::<*mut c_void>() {
        return_ptr += align as usize;
    }

    /* Store the original pointer for free() */
    original_ptr = return_ptr - size_of::<*mut c_void>();
    (original_ptr as *mut *mut c_void).write_unaligned(ptr);

    /* Return properly aligned pointer in allocation */
    return_ptr as *mut c_void
}

pub unsafe fn zng_free_aligned(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }

    /* Calculate offset to original memory allocation pointer */
    let original_ptr = (ptr as usize - size_of::<*mut c_void>()) as *mut c_void;
    let free_ptr: *mut c_void = *(original_ptr as *mut *mut c_void);

    /* Free original memory allocation */
    zng_free(free_ptr);
}
