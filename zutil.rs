/* zutil.rs -- internal interface and configuration of the compression library
 * Copyright (C) 1995-2016 Jean-loup Gailly, Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

use core::ffi::{CStr, c_char, c_int, c_uint, c_ulong, c_void};

pub use crate::zlib::*;

pub type uch = u8; /* Included for compatibility with external code only */
pub type ush = u16; /* Included for compatibility with external code only */
pub type ulg = c_ulong;

macro_rules! ERR_MSG {
    ($err:expr) => {
        $crate::zutil::zng_errmsg[($crate::zlib::Z_NEED_DICT - ($err)) as usize].as_ptr()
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

pub const DEF_WBITS: c_int = MAX_WBITS;
/* default windowBits for decompression. MAX_WBITS is for compression only */

pub const DEF_MEM_LEVEL: c_int = if MAX_MEM_LEVEL >= 8 { 8 } else { MAX_MEM_LEVEL };
/* default memLevel */

pub const STORED_BLOCK: c_int = 0;
pub const STATIC_TREES: c_int = 1;
pub const DYN_TREES: c_int = 2;
/* The three kinds of block type */

pub const MIN_MATCH: c_uint = 3;
pub const MAX_MATCH: c_uint = 258;
/* The minimum and maximum match lengths */

pub const PRESET_DICT: c_uint = 0x20; /* preset dictionary flag in zlib header */

pub const ADLER32_INITIAL_VALUE: u32 = 1; /* initial adler-32 hash value */

        /* target dependencies */

#[cfg(windows)]
pub const OS_CODE: c_int = 10;

#[cfg(target_vendor = "apple")]
pub const OS_CODE: c_int = 19;

        /* common defaults */

#[cfg(not(any(windows, target_vendor = "apple")))]
pub const OS_CODE: c_int = 3; /* assume Unix */

         /* functions */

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

/* Diagnostic functions */

#[macro_export]
macro_rules! Assert {
    ($cond:expr, $msg:expr) => {
        #[cfg(feature = "zlib_debug")]
        if !$cond {
            $crate::zutil::z_error($msg);
        }
    };
}
macro_rules! Trace {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose >= 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracev {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracevv {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 1 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracec {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 0 && $c {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracecv {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 1 && $c {
            eprint!($($x)*);
        }
    };
}

macro_rules! ZALLOC {
    ($strm:expr, $items:expr, $size:expr) => {
        (*$strm).zalloc.unwrap()((*$strm).opaque, $items as core::ffi::c_uint, $size as core::ffi::c_uint)
    };
}
macro_rules! ZFREE {
    ($strm:expr, $addr:expr) => {
        (*$strm).zfree.unwrap()((*$strm).opaque, $addr as *mut core::ffi::c_void)
    };
}
macro_rules! TRY_FREE {
    ($s:expr, $p:expr) => {
        if !$p.is_null() {
            ZFREE!($s, $p);
        }
    };
}

/* Reverse the bytes in a value. Use compiler intrinsics when
   possible to take advantage of hardware implementations. */
macro_rules! ZSWAP16 {
    ($q:expr) => {
        (($q) as u16).swap_bytes()
    };
}
#[macro_export]
macro_rules! ZSWAP32 {
    ($q:expr) => {
        (($q) as u32).swap_bytes()
    };
}
macro_rules! ZSWAP64 {
    ($q:expr) => {
        (($q) as u64).swap_bytes()
    };
}

/* zutil.rs -- target dependent utility functions for the compression library
 * Copyright (C) 1995-2017 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub static zng_errmsg: [&CStr; 10] = [ /* indexed by 2-zlib_error */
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

#[unsafe(no_mangle)]
pub static zlibng_string: [u8; 40] = *b" zlib-ng 1.9.9 forked from zlib 1.2.11 \0";

#[cfg(feature = "zlib_compat")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlibVersion() -> *const c_char {
    ZLIB_VERSION.as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlibng_version() -> *const c_char {
    ZLIBNG_VERSION.as_ptr()
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_zlibCompileFlags"))]
pub unsafe extern "C" fn zlibCompileFlags() -> c_ulong {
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
pub fn z_error(m: &CStr) -> ! {
    eprintln!("{}", m.to_string_lossy());
    std::process::exit(1);
}

/* exported to allow conversion of error code to string for compress() and
 * uncompress()
 */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_zError"))]
pub unsafe extern "C" fn zError(err: c_int) -> *const c_char {
    ERR_MSG!(err)
}


#[cfg(all(not(feature = "unaligned_ok"), windows))]
unsafe fn zng_align_alloc(align: usize, size: usize) -> *mut c_void {
    unsafe extern "C" {
        fn _aligned_malloc(size: usize, align: usize) -> *mut c_void;
    }
    _aligned_malloc(size, align)
}
#[cfg(all(not(feature = "unaligned_ok"), windows))]
unsafe fn zng_align_free(ptr: *mut c_void) {
    unsafe extern "C" {
        fn _aligned_free(ptr: *mut c_void);
    }
    _aligned_free(ptr);
}
#[cfg(all(not(feature = "unaligned_ok"), not(any(windows, target_vendor = "apple"))))]
unsafe extern "C" {
    #[link_name = "memalign"]
    fn zng_align_alloc(align: usize, size: usize) -> *mut c_void;
}
/* macOS has no memalign, but its malloc aligns to 16 bytes. */
#[cfg(all(not(feature = "unaligned_ok"), target_vendor = "apple"))]
unsafe fn zng_align_alloc(align: usize, size: usize) -> *mut c_void {
    unsafe extern "C" {
        fn malloc(size: usize) -> *mut c_void;
    }
    malloc(size)
}
#[cfg(any(feature = "unaligned_ok", not(windows)))]
unsafe extern "C" {
    fn free(ptr: *mut c_void);
}
#[cfg(all(not(feature = "unaligned_ok"), not(windows)))]
unsafe fn zng_align_free(ptr: *mut c_void) {
    free(ptr);
}

pub unsafe extern "C" fn zng_calloc(opaque: *mut c_void, items: c_uint, size: c_uint) -> *mut c_void {
    #[cfg(not(feature = "unaligned_ok"))]
    {
        zng_align_alloc(16, items.wrapping_mul(size) as usize)
    }
    #[cfg(feature = "unaligned_ok")]
    {
        unsafe extern "C" {
            fn malloc(size: usize) -> *mut c_void;
            fn calloc(items: usize, size: usize) -> *mut c_void;
        }
        if size_of::<c_uint>() > 2 { malloc(items.wrapping_mul(size) as usize) } else { calloc(items as usize, size as usize) }
    }
}

pub unsafe extern "C" fn zng_cfree(opaque: *mut c_void, ptr: *mut c_void) {
    #[cfg(not(feature = "unaligned_ok"))]
    zng_align_free(ptr);
    #[cfg(feature = "unaligned_ok")]
    free(ptr);
}

#[cold]
fn cold() {}

pub fn LIKELY_NULL(x: *const c_void) -> bool {
    UNLIKELY(!x.is_null())
}

pub fn LIKELY(x: bool) -> bool {
    if !x {
        cold();
    }
    x
}

pub fn UNLIKELY(x: bool) -> bool {
    if x {
        cold();
    }
    x
}

macro_rules! prefetch {
    ($name:ident, $hint:ident, $prfm:literal) => {
        #[inline(always)]
        pub unsafe fn $name(addr: *const c_void) {
            #[cfg(target_arch = "x86")]
            core::arch::x86::_mm_prefetch(addr as *const i8, core::arch::x86::$hint);
            #[cfg(target_arch = "x86_64")]
            core::arch::x86_64::_mm_prefetch(addr as *const i8, core::arch::x86_64::$hint);
            #[cfg(target_arch = "aarch64")]
            core::arch::asm!(concat!("prfm ", $prfm, ", [{0}]"), in(reg) addr, options(nostack, preserves_flags));
            #[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
            let _ = addr;
        }
    };
}
prefetch!(PREFETCH_L1, _MM_HINT_T0, "pldl1keep");
prefetch!(PREFETCH_L2, _MM_HINT_T1, "pldl2keep");
prefetch!(PREFETCH_RW, _MM_HINT_ET1, "pstl2keep");
