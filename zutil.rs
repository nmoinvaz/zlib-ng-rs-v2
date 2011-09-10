/* zutil.rs -- internal interface and configuration of the compression library
 * Copyright (C) 1995-2010 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* @(#) $Id$ */

use core::ffi::{CStr, c_char, c_int, c_uint, c_ulong};

pub use crate::zlib::*;

pub type uch = u8;
pub type uchf = uch;
pub type ush = u16;
pub type ushf = ush;
pub type ulg = c_ulong;

macro_rules! ERR_MSG {
    ($err:expr) => {
        $crate::zutil::z_errmsg[($crate::zlib::Z_NEED_DICT - ($err)) as usize].as_ptr()
    };
}

macro_rules! ERR_RETURN {
    ($strm:expr, $err:expr) => {{
        (*$strm).msg = ERR_MSG!($err).cast_mut();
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

pub const MIN_MATCH: uInt = 3;
pub const MAX_MATCH: uInt = 258;
/* The minimum and maximum match lengths */

pub const PRESET_DICT: uInt = 0x20; /* preset dictionary flag in zlib header */

        /* target dependencies */

#[cfg(target_vendor = "apple")]
pub const OS_CODE: c_int = 0x07;
#[cfg(target_vendor = "apple")]
pub fn fdopen<T>(_fd: c_int, _mode: *const c_char) -> *mut T {
    core::ptr::null_mut() /* No fdopen() */
}

#[cfg(windows)] /* Cygwin is Unix, not Win32 */
pub const OS_CODE: c_int = 0x0b;
        /* common defaults */

#[cfg(not(any(windows, target_vendor = "apple")))]
pub const OS_CODE: c_int = 0x03; /* assume Unix */

#[cfg(feature = "_largefile64_source")]
pub type z_off64_t = off64_t;
#[cfg(not(feature = "_largefile64_source"))]
pub type z_off64_t = z_off_t;

#[cfg(feature = "_largefile64_source")]
macro_rules! F_OPEN64 {
    ($name:expr, $mode:expr) => {
        fopen64($name, $mode)
    };
}
#[cfg(not(feature = "_largefile64_source"))]
macro_rules! F_OPEN64 {
    ($name:expr, $mode:expr) => {
        fopen($name, $mode)
    };
}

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

pub unsafe fn zseterrno(err: c_int) {
    *errno() = err;
}

pub unsafe fn zerrno() -> c_int {
    *errno()
}

pub unsafe fn zmemcpy(dest: *mut Byte, source: *const Byte, len: uInt) {
    core::ptr::copy_nonoverlapping(source, dest, len as usize);
}

pub unsafe fn zmemzero(dest: *mut Byte, len: uInt) {
    core::ptr::write_bytes(dest, 0, len as usize);
}

/* Diagnostic functions */

macro_rules! Assert {
    ($cond:expr, $msg:expr) => {
        #[cfg(feature = "debug")]
        if !$cond {
            $crate::zutil::z_error($msg);
        }
    };
}
macro_rules! Trace {
    ($($x:tt)*) => {
        #[cfg(feature = "debug")]
        if $crate::zutil::z_verbose >= 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracev {
    ($($x:tt)*) => {
        #[cfg(feature = "debug")]
        if $crate::zutil::z_verbose > 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracevv {
    ($($x:tt)*) => {
        #[cfg(feature = "debug")]
        if $crate::zutil::z_verbose > 1 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracec {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "debug")]
        if $crate::zutil::z_verbose > 0 && $c {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracecv {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "debug")]
        if $crate::zutil::z_verbose > 1 && $c {
            eprint!($($x)*);
        }
    };
}

macro_rules! ZALLOC {
    ($strm:expr, $items:expr, $size:expr) => {
        (*$strm).zalloc.unwrap()((*$strm).opaque, $items as $crate::zconf::uInt, $size as $crate::zconf::uInt)
    };
}
macro_rules! ZFREE {
    ($strm:expr, $addr:expr) => {
        (*$strm).zfree.unwrap()((*$strm).opaque, $addr as $crate::zconf::voidpf)
    };
}
macro_rules! TRY_FREE {
    ($s:expr, $p:expr) => {
        if !$p.is_null() {
            ZFREE!($s, $p);
        }
    };
}

/* zutil.rs -- target dependent utility functions for the compression library
 * Copyright (C) 1995-2005 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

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


#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlibVersion() -> *const c_char {
    ZLIB_VERSION.as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlibCompileFlags() -> uLong {
    let mut flags: uLong;

    flags = 0;
    match size_of::<uInt>() {
        2 => {}
        4 => flags += 1,
        8 => flags += 2,
        _ => flags += 3,
    }
    match size_of::<uLong>() {
        2 => {}
        4 => flags += 1 << 2,
        8 => flags += 2 << 2,
        _ => flags += 3 << 2,
    }
    match size_of::<voidpf>() {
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
    if cfg!(feature = "debug") {
        flags += 1 << 8;
    }
    if cfg!(feature = "buildfixed") {
        flags += 1 << 12;
    }
    if cfg!(feature = "dynamic_crc_table") {
        flags += 1 << 13;
    }
    if cfg!(feature = "no_gzcompress") {
        flags += 1 << 16;
    }
    if cfg!(feature = "no_gzip") {
        flags += 1 << 17;
    }
    if cfg!(feature = "pkzip_bug_workaround") {
        flags += 1 << 20;
    }
    if cfg!(feature = "fastest") {
        flags += 1 << 21;
    }
    if cfg!(feature = "no_vsnprintf") {
        flags += 1 << 25;
        if cfg!(feature = "has_vsprintf_void") {
            flags += 1 << 26;
        }
    } else if cfg!(feature = "has_vsnprintf_void") {
        flags += 1 << 26;
    }
    flags
}

#[cfg(feature = "debug")]
pub const verbose: c_int = 0;
#[cfg(feature = "debug")]
#[unsafe(no_mangle)]
pub static mut z_verbose: c_int = verbose;

#[cfg(feature = "debug")]
pub fn z_error(m: &CStr) -> ! {
    eprintln!("{}", m.to_string_lossy());
    std::process::exit(1);
}

/* exported to allow conversion of error code to string for compress() and
 * uncompress()
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zError(err: c_int) -> *const c_char {
    ERR_MSG!(err)
}


pub unsafe extern "C" fn zcalloc(opaque: voidpf, items: c_uint, size: c_uint) -> voidpf {
    unsafe extern "C" {
        fn malloc(size: usize) -> voidp;
        fn calloc(items: usize, size: usize) -> voidp;
    }
    if size_of::<uInt>() > 2 { malloc(items.wrapping_mul(size) as usize) } else { calloc(items as usize, size as usize) }
}

pub unsafe extern "C" fn zcfree(opaque: voidpf, ptr: voidpf) {
    unsafe extern "C" {
        fn free(ptr: voidp);
    }
    free(ptr);
}
